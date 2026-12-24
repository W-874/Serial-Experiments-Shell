# 合成器与快捷键

[English](compositors.md) · [手册首页](../README.zh-CN.md) · [自动启动](../getting-started/autostart.zh-CN.md) · [命令行](cli.zh-CN.md) · [与其他顶栏共用](../getting-started/migration.zh-CN.md)

SES 运行时，先在终端试试 `ses toggle audio`。如果能打开音量面板，就可以把这条命令绑到快捷键上。全局快捷键、窗口布局、工作区和屏幕排列由合成器管理。已有[用户服务](nix.zh-CN.md)启动 SES 时，略去示例里的启动命令。

## niri

将下面的内容加入 [niri 配置](https://niri-wm.github.io/niri/Configuration%3A-Introduction.html)，通常是 `~/.config/niri/config.kdl`。如果已经有 `binds` 段，把需要的快捷键加进去，启动命令放在最外层。同一个按键已有绑定时，选择要保留的一项。

```kdl
spawn-at-startup "ses" "daemon"

binds {
    Mod+D repeat=false { spawn "ses" "toggle" "launcher"; }
    Mod+A repeat=false { spawn "ses" "toggle" "audio"; }
    XF86AudioRaiseVolume { spawn "ses" "key" "volume-up"; }
    XF86AudioLowerVolume { spawn "ses" "key" "volume-down"; }
}
```

[每个参数单独加引号](https://niri-wm.github.io/niri/Configuration%3A-Key-Bindings.html)。niri 找不到 `ses` 时，换成 `command -v ses` 输出的完整路径。自定义配置时，`"--config"` 后也用绝对路径。`repeat=false` 可以避免长按时反复开关面板。调节音量时可以保留连发。

用 `niri validate` 检查配置，自定义路径用 `niri validate -c FILE`。快捷键可以立即生效，[启动命令](https://niri-wm.github.io/niri/Configuration%3A-Miscellaneous.html)要等下次启动 niri 才会执行。想现在试用，如果 SES 还没启动，手动运行一次 `ses daemon` 就行。

### 更多 niri 快捷键

[完整示例](../../examples/compositors/niri.kdl)包含下表的绑定。niri 25.11 及以上版本可以把它保存为 `config.kdl` 旁边的 `ses.kdl`，再在最外层添加 `include "ses.kdl"`。[引入顺序](https://niri-wm.github.io/niri/Configuration%3A-Include.html)会影响结果，后面的绑定可能覆盖前面写的。精简版 [bindings.kdl](../../examples/compositors/bindings.kdl) 用 Mod+Space 打开启动器，需要另行启动 SES。两套选一套，保留打开终端和直接锁屏的快捷键。

| niri 按键 | 命令或效果 | 前提 |
|---|---|---|
| Mod+D | `ses toggle launcher` | 启动器已启用。 |
| Mod+C、Mod+I | 分别切换控制中心和信息中心 | 对应面板有可用的模块。 |
| Mod+N、Mod+V | 切换通知和剪贴板面板 | 需分别显式启用。剪贴板面板内按 F2 切换隐私模式，进入隐私模式时清空 SES 历史。 |
| Mod+M | `ses toggle media` | 实时控制需要会话中有 MPRIS 播放器。 |
| Mod+A、Mod+B、Mod+W | 切换音频、蓝牙和网络面板 | 相应服务可用。 |
| XF86AudioRaiseVolume、XF86AudioLowerVolume | `ses key volume-up`、`ses key volume-down` | 有可调的 PulseAudio 兼容音频输出。 |
| XF86AudioMute、XF86AudioMicMute | `ses key mute`、`ses key mic-mute` | 分别需要默认输出和麦克风。 |
| XF86MonBrightnessUp、XF86MonBrightnessDown | `ses key brightness-up`、`ses key brightness-down` | 有受支持的背光，且获准通过 logind 调节。 |
| XF86AudioPlay、XF86AudioPrev、XF86AudioNext | `ses key play-pause`、`ses key previous`、`ses key next` | 播放器需提供相应操作。 |
| Mod+Shift+L、Mod+Shift+P | `ses open lock`、`ses toggle session` | 只打开确认页或菜单。保留可用的可信外部锁屏器和直达快捷键。 |

如果原来的按键就能调节设备，保留一条调节命令即可。[屏幕提示](../modules/display.zh-CN.md)也可以跟随外部程序引起的变化。[日用配置](../../examples/daily.toml)会启用屏幕提示、通知、剪贴板历史、壁纸和托盘。切换这些功能前可以参考[迁移指南](../getting-started/migration.zh-CN.md)。

### 屏幕和工作区

对照 [`niri msg outputs`](https://niri-wm.github.io/niri/Configuration%3A-Outputs.html) 和 `ses stats` 里的 `outputs[].name`。在[显示器设置](../modules/display.zh-CN.md)以及 `ses open audio --output DP-1` 这类命令中，用 SES 列出的名称。不指定屏幕时会选有焦点的屏幕，无法判断时选第一块。拔掉显示器会关闭上面的面板。关闭某块屏幕的顶栏不会连带关闭壁纸和屏幕提示。

想让壁纸在滚动工作区时保持静止，可以用 [`ses-wallpaper` 图层规则](../../examples/compositors/wallpaper.kdl)。可选的 [style.kdl](../../examples/compositors/style.kdl) 会引入这个文件，还会修改窗口间距和边框。使用它时将两个文件放在一起。

## Sway

把下面的片段合并到 `~/.config/sway/config`。[`exec`](https://github.com/swaywm/sway/blob/master/sway/sway.5.scd) 在启动时执行，`--no-repeat` 让每次按键只触发一次。SES 通过 Wayland 读取工作区和标题，不需要 Sway 命令套接字。

```sway
exec ses daemon
bindsym --no-repeat Mod4+d exec ses toggle launcher
bindsym --no-repeat Mod4+a exec ses toggle audio
bindsym XF86AudioRaiseVolume exec ses key volume-up
bindsym XF86AudioLowerVolume exec ses key volume-down
```

[Sway 示例](../../examples/compositors/sway.conf)还包含麦克风、亮度、通知和剪贴板快捷键。合并后可以运行 `sway -C -c "$HOME/.config/sway/config"` 检查。本页 Shell 命令适用于 sh、Bash、zsh 和 fish。

## Hyprland 和 River

Hyprland 使用 [0.55 的 Lua 绑定](https://wiki.hypr.land/0.55.0/configuring/basics/binds/)和[启动事件](https://wiki.hypr.land/configuring/core/autostart/)时，参考 [Lua 示例](../../examples/compositors/hyprland.lua)。使用 [0.54 语法](https://wiki.hypr.land/0.54.0/configuring/binds/)时，参考 [hyprland.conf](../../examples/compositors/hyprland.conf)。两份示例都用 Super+D 打开启动器，依据上游文档编写，尚未在实际 Hyprland 会话中验证。

[River 0.4](https://isaacfreund.com/blog/river-window-management/) 把快捷键交给独立的窗口管理器。在那里绑定 `ses toggle launcher`，在会话启动时运行一次 `ses daemon`。[river-classic](https://isaacfreund.com/software/river/) 的配置方式不同。SES 不读取 River 特有的标签或 Hyprland IPC，两者都依赖下面的 Wayland 协议。River 也尚未实测。

## 工作区和窗口标题从哪里来

默认设置适用于 niri 和 Sway。需要切换数据来源时才在 `config.toml` 中指定 `adapter`。运行 `ses reload` 就会更新订阅。

```toml
version = 2
[compositor]
adapter = "auto"
```

- `auto` 发现 `NIRI_SOCKET` 是已存在的绝对套接字路径时，先尝试 niri。首次连接失败或两秒内没有完成握手时，改用 Wayland。成功连接过 niri 后再断开，会以 1–60 秒的间隔重连。
- `niri` 会持续尝试指定的绝对路径，即使套接字尚未就绪。没有绝对路径时使用 Wayland。事件流提供焦点、工作区和窗口标题，切换时核对当前屏幕和工作区编号。
- `wayland` 忽略 niri IPC。[ext-workspace](https://wayland.app/protocols/ext-workspace-v1) 提供分组和工作区，[外部窗口管理协议](https://wayland.app/protocols/wlr-foreign-toplevel-management-unstable-v1)提供活动窗口及其所在的屏幕。变化在协议提交时生效，显示器改名也能更新已有的关联。

只读模式可以显示工作区，不能切换。`ses stats` 的 `compositor` 中有当前连接信息。如果没有组件需要工作区、窗口标题或屏幕提示所在的活动屏幕，SES 可以停止相关订阅。

## Wayland 协议要求

SES 已在嵌套的 niri 26.04 和无头 Sway 1.12 中运行过，涵盖键盘焦点、工作区切换、窗口标题和分数缩放。Sway 还验证过虚拟屏幕热插拔和不同缩放比例。这些环境无法覆盖所有实体显示器和登录方式。只有 X11 的会话无法运行守护进程。

如果某项功能用不了，可以在同一会话中运行 wayland-utils 的 `wayland-info`。即使列出了接口，合成器也可能限制访问。

| 功能 | 所需接口或信息 |
| --- | --- |
| 启动 SES | `wl_compositor`、`wl_shm` 和 `zwlr_layer_shell_v1`。切换数据来源无法补上缺少的 layer-shell |
| 交互 | 可用的 `wl_output`、带输入设备的 `wl_seat` 和合成器授予的焦点。键盘没有反应时查看 `ses stats` 中的 `keyboardFocus` |
| 分数缩放 | 同时需要 `wp_viewporter` 和 `wp_fractional_scale_manager_v1`，否则使用整数缩放 |
| 通过 Wayland 获取工作区 | `ext_workspace_manager_v1` 提供工作区与屏幕的分组关系。切换还需要该工作区具有 `activate` 能力 |
| 通过 Wayland 获取标题和焦点 | `zwlr_foreign_toplevel_manager_v1` 提供活动状态。推断焦点时需要能将唯一的活动窗口对应到一块屏幕 |
| 在搜索框里使用输入法 | `zwp_text_input_manager_v3` 和可用的输入法。普通按键输入不依赖这两项 |
| 剪贴板历史 | `ext_data_control_manager_v1` 或 `zwlr_data_control_manager_v1`、有名称的显示和输入席位。连接时跳过已有内容，只读模式不记录 |

音频、通知、媒体、托盘等桌面服务的依赖见[模块索引](../modules/README.zh-CN.md)。
