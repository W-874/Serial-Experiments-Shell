# 将 SES 接入 Wayland 合成器

[English](compositors.md) · [CLI 与 IPC](cli.zh-CN.md) · [迁移](../getting-started/migration.zh-CN.md) · [安全与隐私](../security.zh-CN.md)

全局快捷键、窗口、工作区和屏幕排列由合成器或窗口管理器负责。SES 绘制图层并处理来自本机的面板和设备请求。每个显示连接只选一种启动方式。如果用户服务已启动 SES，请去掉下方的启动命令，保留按键绑定。

## 能力与验证范围

测试使用虚拟输出和真实 Wayland 客户端。表中的“实测”限于[图层和交互](../../scripts/test-wayland.py)、[桌面适配器](../../scripts/desktop/test_desktop.py)、[快捷键](../../scripts/desktop/test_bindings.py)和[隔离桌面](../../scripts/desktop/test_daily.py)覆盖的路径。真实设备、具体发行版和完整登录会话仍需单独验证。

| 环境 | 验证情况和限制 |
|---|---|
| niri 26.04，嵌套会话 | 实测图层、键盘焦点、输出名称、分数缩放、niri IPC 窗口标题与工作区切换、合成剪贴板文本及部分按键绑定。通用适配器也能显示工作区。未验证多块物理屏。 |
| Sway 1.12，无头会话 | 实测面板、键盘焦点、通过 ext-workspace 激活工作区、通过 wlroots 获取活动窗口、虚拟热插拔和混合缩放。[剪贴板测试](../../scripts/desktop/test_clipboard.py)覆盖了两条数据控制协议路径。 |
| Hyprland | 未实测。Lua 与旧版语法分别提供示例，仅使用通用协议。 |
| River 和 river-classic | 未实测。没有 River 专用的工作区、标签或窗口管理器适配器。请逐项核对下表。 |
| 其他 Wayland 会话 | 取决于协议。缺少可选协议时只有部分功能可用，缺少必要的全局接口则无法启动守护进程。 |
| 纯 X11 会话 | 不支持运行守护进程，仍可离线检查配置、渲染和使用主题命令。 |

### Wayland 协议

在目标会话中运行 wayland-utils 提供的 `wayland-info`。列出的接口只表示合成器向这个客户端公布了协议，实际使用还可能受策略限制。其余 SES 命令请在同一显示连接启动守护进程后执行。

```sh
wayland-info | grep -E 'interface:.*(wl_compositor|wl_shm|wl_output|wl_seat|layer_shell|workspace|toplevel|data_control|text_input|viewporter|fractional_scale)'
ses stats
ses open control-center
ses close
```

| 功能 | SES 所需条件 | 缺少时的行为 |
|---|---|---|
| 顶栏、面板、壁纸、通知弹窗、OSD | `wl_compositor`、`wl_shm` 和 `zwlr_layer_shell_v1` | 即使模拟模式也无法启动守护进程。可用 `ses render hub` 离线预览。 |
| 定位与交互 | 可用的 `wl_output` 信息、有相应输入设备的 `wl_seat`，以及合成器授予的焦点 | 没有输出时面板无处显示。已显示的图层也可能没有键盘焦点。可查 `ses stats` 的 `keyboardFocus`。 |
| 分数缩放 | 同时需要 `wp_viewporter` 和 `wp_fractional_scale_manager_v1` | 回退到整数缩放。顶栏存在时用 `outputs[].bar.scale120` 除以 120 得到倍率。 |
| 通用适配器的工作区 | `ext_workspace_manager_v1` 及输出分组关系 | 缺少时没有工作区数据。目标工作区未提供 `activate` 能力时只能显示。 |
| 通用适配器的标题与焦点 | `zwlr_foreign_toplevel_manager_v1`、激活状态和输出归属 | 仅凭窗口列表无法确定焦点。只有一个活动窗口且仅关联一个输出时，SES 才能推断焦点屏。 |
| 启动器和剪贴板搜索的预编辑 | `zwp_text_input_manager_v3` 及合成器已接入的输入法 | 只能使用普通键盘输入。 |
| 剪贴板历史 | `ext_data_control_manager_v1`，或回退到 `zwlr_data_control_manager_v1`，还需有名称的显示连接和座席 | 无法捕获。SES 跳过初始选择，模拟和只读模式下关闭历史记录。 |

设备控制、接管通知、托盘宿主与 MPRIS 还需要各自的[服务和权限](../modules/README.zh-CN.md)。顶栏正常显示只说明显示链路可用。

## 桌面数据源

```toml
[compositor]
adapter = "auto"
```

- `auto`（默认）在 `NIRI_SOCKET` 为绝对路径的套接字时选择 niri。首次连接失败或两秒内未完成握手，回退到 Wayland。确认过的 niri 连接断开后，按 1–60 秒退避重试。使用服务管理器时，确保守护进程继承合成器当前的显示连接和套接字环境变量。
- `niri` 在提供绝对套接字路径时选择 niri IPC，失败后重试。没有该路径时使用 Wayland。事件流提供工作区、标题和焦点。切换时复核当前输出与工作区 ID。
- `wayland` 忽略 niri IPC。[ext-workspace-v1](https://wayland.app/protocols/ext-workspace-v1) 提供分组及活动工作区。缺少 `activate` 能力时只能显示。[wlroots foreign-toplevel 协议](https://wayland.app/protocols/wlr-foreign-toplevel-management-unstable-v1) 提供已激活窗口和输出归属。仅凭窗口列表无法确定焦点。缺少工作区或标题协议时，对应模块没有数据。窗口和工作区事件按各自的协议提交边界生效。输出改名可独立更新已提交的关联。

修改 `adapter` 后用 `ses reload` 替换订阅。`--mock` 覆盖适配器选择。只读模式禁止激活工作区。查看 `ses stats` 返回的 `compositor` 对象。不需要工作区、标题或跟随焦点屏的 OSD 时，没有对应订阅属于正常现象。

## 接入 niri

### 1. 先试独立面板

将 `ses` 安装到 niri 能从 PATH 找到的位置。在目标 niri 会话中打开终端，进入 SES 源码目录。保留原来的顶栏、DMS 以及直接启动终端和锁屏器的快捷键。如果 `ses stats` 已能成功执行，请先确认现有实例的来源。若失败，应区分套接字不存在、显示连接不对和权限错误。

仅在没有 SES 的显示连接上运行以下前台试用命令。[独立面板配置](../../examples/standalone.toml)不绘制顶栏，通知仍由原桌面负责。只读参数禁止写入设备。

```sh
command -v ses
niri msg outputs
ses check-config --config examples/standalone.toml
ses daemon --read-only --config examples/standalone.toml
```

在同一显示连接的另一个终端中查看 `services.mode`（应为 `readOnly`）、`outputs[].name` 和 `panelOutput`。关闭顶栏后，空闲实例可能没有图层，也没有订阅 niri。打开控制中心应创建面板，其中的设备可能提示服务缺失。改变启动参数前，先退出这个试用实例。

```sh
ses open control-center
ses stats
ses close
ses quit
```

### 2. 选择要接管的功能

与现有 Shell 共用桌面时，可从 [coexist.toml](../../examples/configs/coexist.toml) 开始。若要使用下文全部绑定，请先审阅 [daily.toml](../../examples/daily.toml)。它会启用剪贴板捕获、通知服务、托盘、壁纸、OSD 和真实设备控制。备份原配置，将选定的设置写入 `$XDG_CONFIG_HOME/ses/config.toml`（通常为 `~/.config/ses/config.toml`），或使用对应的 [Home Manager 设置](nix.zh-CN.md)。

从 DMS 迁移时，保留原来的登录方式，逐项切换。先找出哪些 DMS 启动项、引入文件或用户服务提供现有快捷键。确保输入法、空闲管理、认证提示和可信锁屏器仍能独立工作。转交整个会话共享的功能前，请阅读[迁移与回退](../getting-started/migration.zh-CN.md)。

- 其他服务占用 `org.freedesktop.Notifications` 时，保持 `modules.notifications` 关闭。SES 会等待该名称释放，不能导入原服务的历史。
- 保留所需的托盘宿主，每个输出只保留一个壁纸提供方，避免图标重复或背景图层互相遮挡。
- 若要让其他工具继续保留复制内容，保持 `modules.clipboard` 关闭。两个工具各自维护历史，SES 的隐私开关只影响 SES。
- 每个音量、麦克风和亮度键只绑定一条调节命令。若已有命令能调节设备，可保留它，按需只启用 SES 的提示。

如需启用 OSD、通知和剪贴板历史，解决冲突后将相应字段合并到已有 TOML 表中。不要重复定义同一张表。

```toml
[modules]
osd = true
notifications = true
clipboard = true

[osd]
output = "active"
position = "bottom"
```

运行不带文件参数的 `ses check-config`，核实输出路径。手动启动一次 `ses daemon`，测试 `ses toggle control-center`。使用日用示例时，还可试 `ses toggle launcher`、`ses get notifications` 和 `ses get tray`，再检查 `ses stats` 中的 `clipboard.listening`。共存示例已主动关闭这四项功能。测试结束后运行 `ses quit` 退出手动实例。

### 3. 配置登录启动和快捷键

可直接合并的 [niri.kdl](../../examples/compositors/niri.kdl) 包含 `spawn-at-startup "ses" "daemon"` 和下表按键。这只是配置片段。保留已有的 niri 配置，尤其是终端和退出快捷键。使用 niri 25.11 或更新版本时，检查片段后将其另存为 `ses.kdl`，与[当前配置](https://niri-wm.github.io/niri/Configuration%3A-Introduction.html)放在一起，通常位于 `~/.config/niri/config.kdl` 旁。在顶层加入一次以下指令。旧版可将所需绑定合入已有 `binds` 段，并把启动命令放在顶层。

```kdl
include "ses.kdl"
```

[引入文件](https://niri-wm.github.io/niri/Configuration%3A-Include.html)按位置合并，后面的绑定可能覆盖前面的绑定。保存前解决重复按键，尤其是锁屏、导航和窗口管理快捷键。[启动命令](https://niri-wm.github.io/niri/Configuration%3A-Miscellaneous.html)在下次启动 niri 时生效，按键修改可能立即生效。若使用 SES 用户服务，删去 `spawn-at-startup`。若合成器找不到 `ses`，请在所有命令中使用其绝对路径。[spawn 的各参数需要分开](https://niri-wm.github.io/niri/Configuration%3A-Key-Bindings.html)，若添加 `"--config"`，请另传配置文件绝对路径。

在源码目录中检查示例片段，再检查当前使用的配置。最后一条命令检查 niri 默认配置。如果会话指定了其他配置文件，请用 `-c` 传入实际路径。

```sh
niri validate -c examples/compositors/niri.kdl
niri validate -c examples/compositors/style.kdl
niri validate
```

| niri 按键 | 命令或效果 | 前提 |
|---|---|---|
| Mod+D | `ses toggle launcher` | 启用启动器。可先试搜索，再启动应用。 |
| Mod+C、Mod+I | 分别切换控制中心和信息中心 | 对应面板有可用的模块。 |
| Mod+N、Mod+V | 切换通知和剪贴板面板 | 需分别显式启用。剪贴板面板内按 F2 切换隐私模式，进入隐私模式时清空 SES 历史。 |
| Mod+M | `ses toggle media` | 实时控制需要会话中有 MPRIS 播放器。 |
| Mod+A、Mod+B、Mod+W | 切换音频、蓝牙和网络面板 | 相应服务可用。 |
| XF86AudioRaiseVolume、XF86AudioLowerVolume | `ses key volume-up`、`ses key volume-down` | 有可调的 PulseAudio 兼容音频输出。 |
| XF86AudioMute、XF86AudioMicMute | `ses key mute`、`ses key mic-mute` | 分别需要默认输出和麦克风。 |
| XF86MonBrightnessUp、XF86MonBrightnessDown | `ses key brightness-up`、`ses key brightness-down` | 有受支持的背光，且获准通过 logind 调节。 |
| XF86AudioPlay、XF86AudioPrev、XF86AudioNext | `ses key play-pause`、`ses key previous`、`ses key next` | 播放器需提供相应操作。 |
| Mod+Shift+L、Mod+Shift+P | `ses open lock`、`ses toggle session` | 只打开确认页或菜单。保留可用的可信外部锁屏器和直达快捷键。 |

`repeat=false` 可避免长按按键反复开关面板。音量和亮度步进可以连发。OSD 根据实际观察到的音频、麦克风和背光变化显示，包括外部程序触发的变化。首次读取不弹出提示。OSD 没有面板命令。若操作失败，请在终端用 `ses get` 查询对应状态，查看 [CLI 错误](cli.zh-CN.md)后再调整快捷键。

已有启动方式时还可选择精简版 [bindings.kdl](../../examples/compositors/bindings.kdl)。该文件的键位不同，例如用 Mod+Space 打开启动器。嵌套会话自动按键测试使用精简版。完整的 `niri.kdl` 已通过语法检查和嵌套会话启动测试。实际硬件按键和真实登录仍需在本机检查。

### 4. 核对多显示器

将 [`niri msg outputs`](https://niri-wm.github.io/niri/Configuration%3A-Outputs.html) 与 `ses stats` 中的 `outputs[].name` 对照。在[分屏规则](../../examples/configs/displays.toml)和命令中准确使用 SES 所列名称。将 `DP-1` 换成已连接的输出。缺少 Wayland 名称时会暂用 `wl-ID`。

```sh
niri msg outputs
ses stats
ses open audio --output DP-1
ses stats
ses close
```

检查 `panelOutput`。未指定输出时，面板使用已确认的焦点屏，否则回退到第一屏。一次只能打开一个根面板。拔掉所在屏幕后面板关闭。跟随活动屏的 OSD 在回退到第一屏前还会尝试面板所在屏和最后一次指针交互屏。`outputs."DP-1".enable = false` 只关闭该屏的顶栏。壁纸和 OSD 有各自的分屏设置。

需要壁纸在 niri 工作区之间保持不动时，可用匹配 `ses-wallpaper` 命名空间的[壁纸规则](../../examples/compositors/wallpaper.kdl)。可选[样式](../../examples/compositors/style.kdl)已引入该规则，还会修改间距和边框。使用样式时请将两个文件放在一起。要保留原来的布局，可以跳过样式。

### 5. 验证登录或回退

下次登录后，运行一次 `ses stats`。若失败，确认 niri 能找到可执行文件，且传入的 `WAYLAND_DISPLAY` 和 `XDG_RUNTIME_DIR` 与终端相同。使用用户服务时还要检查服务环境和 `NIRI_SOCKET`。使用默认适配器并显示工作区或标题模块时，预期 `compositor.adapter` 为 `niri`，`compositor.connected` 为 true。若启用了启动器，按一次启动器快捷键，再按 Esc，检查焦点是否回到原应用。

要回退时，移除 SES 引入行或手工合入的绑定和启动项，恢复保存的 niri 和 Shell 配置并验证。手动或由合成器启动的实例可用 `ses quit` 退出。托管实例请停止具体的试用服务，在创建它的配置中取消自启动。恢复原顶栏、通知服务、托盘、壁纸、剪贴板和快捷键。单独检查锁屏器。退出 SES 无法撤销设备改动或恢复已丢弃的历史。

## Sway

检查冲突后，将 [Sway 片段](../../examples/compositors/sway.conf)合入已有配置。[Sway 的 `exec`](https://github.com/swaywm/sway/blob/master/sway/sway.5.scd) 只启动一次，`bindsym --no-repeat` 避免长按反复触发。已有服务启动 SES 时，请去掉 `exec`。先在终端试 `ses toggle launcher`，再按 Mod4+D。SES 通过 Wayland 协议读取工作区与标题数据，无需 Sway 命令套接字。

下列语法检查已在 Sway 1.12 通过。也请验证合并后的文件。

```sh
sway -C -c "$PWD/examples/compositors/sway.conf"
```

## Hyprland

按本机配置语法选择一种方案。使用 [Lua 片段](../../examples/compositors/hyprland.lua)时，参考 [Lua 绑定](https://wiki.hypr.land/0.55.0/configuring/basics/binds/)和[启动事件](https://wiki.hypr.land/configuring/core/autostart/)。使用 [0.54 语法](https://wiki.hypr.land/0.54.0/configuring/binds/)时，选择[旧版片段](../../examples/compositors/hyprland.conf)。两份示例均根据文档编写。建议先手动启动 SES，测试 `ses toggle launcher`，再绑定 Super+D。单独检查通用工作区和顶层窗口接口。SES 没有 Hyprland IPC 适配器。

## River 和其他 Wayland 合成器

[River 0.4](https://isaacfreund.com/blog/river-window-management/) 将按键和窗口管理交给独立的窗口管理器。请按所用窗口管理器的文档，将一个不连发的快捷键绑定到 `ses toggle launcher`，并安排会话启动一次 `ses daemon`。[river-classic 的配置方式不同](https://isaacfreund.com/software/river/)。SES 不能充当 River 的窗口管理器，也不读取 River 专用标签。

在未实测的会话中，先检查必需的全局接口，再按上文试用独立只读面板，跳过 niri 命令。面板能打开时检查焦点，按 Esc 或运行 `ses close` 退出。分别测试顶栏、工作区显示、缩放和剪贴板。不可用的功能继续保留原有工具。缺少 layer-shell 时，修改 `compositor.adapter` 也无法补齐这一协议。
