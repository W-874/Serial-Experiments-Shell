# 将 SES 接入 Wayland 合成器

[English](compositors.md) · [CLI 与 IPC](cli.zh-CN.md)

合成器负责登录启动、全局快捷键、窗口放置和输出排列。SES 绘制桌面图层，处理有限的面板与设备请求。每个显示连接只用一种启动方式。若用户服务已启动 SES，保留示例中的按键绑定即可，去掉启动命令。

## 能力与验证范围

下表区分隔离测试和协议要求。无头 Sway 与嵌套 niri 使用虚拟显示器运行真实 Wayland 客户端。合成器公布协议后，还可能有策略限制。SES 没有专用 Hyprland 适配器，本项目尚未在 Hyprland 实测。

| 能力 | niri | Sway | Hyprland 和其他未实测的合成器 |
|---|---|---|---|
| 顶栏、面板、输入 | 嵌套会话实测 | 无头会话实测 | 需要 layer-shell，交互需要座席 |
| 工作区显示与切换 | niri IPC，通用模式显示也有实测 | 实测 ext-workspace 激活 | 需要 ext-workspace，切换还需目标工作区支持激活 |
| 标题与焦点屏 | 实测 niri 事件流 | 通过 wlroots 实测活动窗口 | 取决于激活状态与输出关联信息 |
| 输出识别和多屏 | 实测嵌套输出名，未验证多块物理屏 | 实测虚拟热插拔和混合缩放 | 需要可用的 wl_output 数据与图层放置能力 |
| 剪贴板历史 | 嵌套 niri 实测合成文本捕获 | 在独立会话中测试了两条协议路径 | 取决于数据控制权限 |
| 分数缩放 | 嵌套渲染实测 | 无头渲染实测 | 两个必要扩展缺一时回退到整数缩放 |

守护进程需要 `wl_compositor`、`wl_shm` 和 `zwlr_layer_shell_v1`，缺少 layer-shell 时无法启动。可用 `ses render hub` 离线预览。使用 wayland-utils 提供的 `wayland-info` 检查可选协议。其余命令在同一显示连接上启动 SES 后执行。

```sh
wayland-info | grep -E 'interface:.*(layer_shell|workspace|toplevel|data_control|text_input|viewporter|fractional_scale)'
ses stats
ses open control-center
ses close
```

- 分数缩放需要 `wp_viewporter` 和 `wp_fractional_scale_manager_v1`。`outputs[].bar.scale120` 除以 120 即顶栏的实际缩放倍率。SES 使用 Wayland 输出名，缺失时暂用 `wl-ID`。热插拔后先从 `outputs[].name` 读取名称，再调整[分屏规则](../../examples/multi-output.toml)。单屏 `enable = false` 仅关闭该屏顶栏，其他图层独立配置。
- 面板可请求独占图层键盘焦点，由合成器授予。查看 `ses stats` 中的 `keyboardFocus`，用 Esc 或 `ses close` 退出。启动器预编辑需要 `zwp_text_input_manager_v3` 和合成器接入的输入法。缺失时仅使用普通键盘输入。
- 剪贴板历史需要显式启用。SES 优先使用 `ext_data_control_manager_v1`，其次使用 `zwlr_data_control_manager_v1`。两者都没有时不支持捕获。请使用有名称的 Wayland 显示连接。历史跳过初始选择，在模拟和只读模式下不可用。

## 桌面数据源

```toml
[compositor]
adapter = "auto"
```

- `auto`（默认）在 `NIRI_SOCKET` 为绝对路径的套接字时选择 niri。首次连接失败或两秒内未完成握手，回退到 Wayland。确认过的 niri 连接断开后，按 1–60 秒退避重试。使用服务管理器时，确保守护进程继承合成器当前的显示连接和套接字环境变量。
- `niri` 在提供绝对套接字路径时选择 niri IPC，失败后重试。没有该路径时使用 Wayland。事件流提供工作区、标题和焦点。切换时复核当前输出与工作区 ID。
- `wayland` 忽略 niri IPC。[ext-workspace-v1](https://wayland.app/protocols/ext-workspace-v1) 提供分组及活动工作区。缺少 `activate` 能力时只能显示。[wlroots foreign-toplevel 协议](https://wayland.app/protocols/wlr-foreign-toplevel-management-unstable-v1) 提供已激活窗口和输出归属。仅凭窗口列表无法确定焦点。缺少工作区或标题协议时，对应模块没有数据。窗口和工作区事件按各自的协议提交边界生效。输出改名可独立更新已提交的关联。

修改 `adapter` 后用 `ses reload` 替换订阅。`--mock` 覆盖适配器选择。只读模式禁止激活工作区。查看 `ses stats` 返回的 `compositor` 对象。不需要工作区、标题或跟随焦点屏的 OSD 时，没有对应订阅属于正常现象。

## 快捷键和启动

这些片段要求合成器的 PATH 中有 `ses`，并使用正常查找的 SES 配置。只合并需要的按键，先解决冲突并保留可用的终端快捷键。[日用桌面示例](../../examples/daily.toml) 启用了所用的面板。如果自行配置并需要以下三项功能，将这些键合并到已有配置。先处理通知服务冲突，并确认是否希望在内存中保留复制内容。

```toml
[modules]
osd = true
notifications = true
clipboard = true

[osd]
output = "active"
position = "bottom"
```

OSD 跟踪音量、静音和背光变化，包括外部程序触发的调节。初次读取不弹出提示。没有 `ses open osd` 命令。`active` 模式依次尝试已确认的焦点屏、面板所在屏、最后一次指针交互屏和第一屏。

### niri

[niri 集成示例](../../examples/compositors/niri.kdl) 使用[分开的可执行文件和参数](https://github.com/niri-wm/niri/wiki/Configuration%3A-Key-Bindings)。将其保存为 niri 配置旁的 `ses.kdl` 并用 `include "ses.kdl"` 引入一次，或手工合并绑定。自启动在新会话中生效。

| 按键 | 效果 |
|---|---|
| Mod+D、C、I | 启动器、控制中心、信息中心 |
| Mod+N、V、M | 通知、剪贴板、媒体 |
| Mod+A、B、W | 音频、蓝牙、网络 |
| 音量、麦克风、亮度与播放硬件键 | 发送对应的 `ses key` 命令 |
| Mod+Shift+L、Mod+Shift+P | 锁屏确认、会话菜单 |

**保留直接调用锁屏器的快捷键。** 打开确认页时屏幕仍未锁定。确认后的操作依赖响应 logind 的可信外部锁屏器，请独立验证。可选的[样式文件](../../examples/compositors/style.kdl) 引入[壁纸规则](../../examples/compositors/wallpaper.kdl)。如需在工作区之间固定壁纸，请将两份文件放在一起。样式文件还会调整边框和间距。

### Sway

将 [Sway 片段](../../examples/compositors/sway.conf) 合入配置。`exec` 只启动一次，`bindsym --no-repeat` 防止长按连续切换。工作区能力取决于当前 Sway 公布的 Wayland 协议。SES 不使用 Sway 命令套接字。

下列命令解析配置片段，不改变当前桌面。示例在 niri 26.04 和 Sway 1.12 上通过了语法检查。还需检查合并后的文件。

```sh
niri validate -c examples/compositors/niri.kdl
niri validate -c examples/compositors/style.kdl
sway -C -c "$PWD/examples/compositors/sway.conf"
```

### Hyprland 和其他 layer-shell 合成器

使用 [Lua 片段](../../examples/compositors/hyprland.lua) 时参考[启动事件](https://wiki.hypr.land/configuring/core/autostart/)和 [Lua 按键绑定](https://wiki.hypr.land/0.55.0/configuring/basics/binds/)，或使用 [0.54 语法](https://wiki.hypr.land/0.54.0/configuring/binds/) 的[旧版片段](../../examples/compositors/hyprland.conf)。两者均基于文档编写，未在 Hyprland 实测。只选与本机匹配的语法。在其他合成器中将登录启动映射到 `ses daemon`，将不重复的快捷键映射到 `ses toggle launcher`。排查快捷键前先在终端运行 `ses open audio`。
