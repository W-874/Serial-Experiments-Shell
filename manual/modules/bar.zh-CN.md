# 顶栏、时钟与桌面信息

[English](bar.md) · [模块](README.zh-CN.md) · [配置](../configuration/README.zh-CN.md) · [多显示器](display.zh-CN.md)

## 先显示时间

顶栏默认开启。SES 在每个启用顶栏的输出上创建一个顶部图层，并请求合成器预留相应高度。请用当前会话的用户运行，确保能访问 `wl_compositor`、`wl_shm` 和 `zwlr_layer_shell_v1`。缺少 layer-shell 时守护进程无法启动，仍可离线渲染。

把下面的内容保存为 `bar.toml`，顶栏上就只显示本地时间。这份配置只改变可见项。[时钟配方](../../examples/configs/clock.toml)还会禁用时钟和日历之外的所有模块。

```toml
[bar]
left = []
center = ["clock"]
right = []
```

以下命令检查文件并离线预览顶栏，不连接当前显示会话。预览使用模拟数据和固定时间。请选用尚未占用的 PNG 文件名。

```sh
ses check-config --config bar.toml
ses render bar --config bar.toml --out bar-preview.png
```

在独立的 Wayland 会话中运行 `ses daemon --config bar.toml`，应能看到顶部居中的时钟。第二个顶栏可能额外占用屏幕空间。在同一显示会话的另一个终端中运行 `ses stats`，查看 `outputs[].bar`。若未显示，请核对输出名称、全局及分屏的 `enable` 设置，还有合成器是否支持 layer-shell。`ses quit` 可退出当前显示会话的 SES 实例。

## 排列顶栏

| `[bar]` 中的字段 | 默认值 | 使用限制 |
|---|---|---|
| `enable` | `true` | `false` 移除顶栏并释放预留空间，独立面板和后台功能仍可用。 |
| `height` | `26` | 20–64 逻辑像素，位置固定在上边缘。 |
| `left` | `launcher`、`workspaces`、`window-title` | 可任选并调整顺序。 |
| `center` | `clock` | 可用 `["clock"]` 或 `[]`。 |
| `right` | `bluetooth`、`network`、`audio`、`brightness`、`battery`、`control-center`、`power` | 接受 `control-center` 和[可收集的模块](panels.zh-CN.md#控制中心)。 |
| `iconOnly` | `[]` | 可隐藏 `network`、`audio`、`brightness` 或 `battery` 的百分比，保留操作和悬停提示。 |

列表会替换原值。三个区域合计每个模块最多出现一次，独立的 `iconOnly` 列表内部也不能重复。下面的笔记本配置保留电量百分比，将未放在顶栏的控件交给[控制中心](panels.zh-CN.md#控制中心)收集。

```toml
[bar]
height = 30
left = ["launcher", "workspaces", "window-title"]
center = ["clock"]
right = ["network", "audio", "battery", "control-center"]
iconOnly = ["network", "audio"]

[controlCenter]
pinned = ["microphone", "lock"]
order = ["brightness", "bluetooth"]
```

SES 分别测量每个输出。时钟保持居中。左侧先安排启动器和放得下的完整工作区标记，剩余空间留给标题。右侧空间不足时，托盘可折叠为溢出入口，百分比从左到右依次隐藏，最后才移除整个按钮。找不到按钮时，可精简 `right` 或用命令直接打开对应面板。空托盘、不支持电池的设备或缺失的桌面信息也可能导致预期的条目没有显示。

在目标上悬停约半秒可查看提示。左击面板按钮打开面板，再次点击同一输出上的相同按钮即可关闭。点击顶栏空白处也能关闭。滚轮在音量或亮度上每次请求调整两个百分点，中键点击音量切换静音，右击网络或蓝牙按钮可在权限允许时打开开关确认页。[麦克风](audio.zh-CN.md#麦克风)按钮直接切换静音。截图前请检查是否露出设备名和网络名。

顶栏不获取键盘焦点。请在[合成器](../integration/compositors.zh-CN.md)中绑定面板命令。SES 按变化重绘，复用没有变化的区域。因屏幕过窄而消失的按钮只要仍在 `right` 列表中，就可能继续请求数据。要减少开销，可将它从列表移除，再检查屏幕提示和 IPC 订阅等其他数据使用方。

## 时钟

`modules.clock` 默认为 `true`。时钟以固定的 24 小时制 `HH:MM` 显示系统本地时间，无需日历服务、网络或额外权限。只要顶栏需要时间，或打开的信息中心、日历需要日期，SES 就会安排在下一分钟开始时更新。如果时间不走，请查看 `ses stats` 中的 `timers.minute`，并核对系统时区和守护进程是否带了 `--fixed-time` 参数。

点击时间或运行 `ses toggle hub`。这个面板接受 `clock` 和 `hub` 两个名称，IPC 返回 `clock`。面板可能显示曲名和通知。若希望点击时钟只看到日历，可使用以下配置。再禁用 `calendar`，就能得到点击无动作的时钟。此时时间仍会显示，打开信息中心会返回 `unavailable`。参见[日历按键与信息中心内容](panels.zh-CN.md#信息中心)。

```toml
[bar]
left = []
center = ["clock"]
right = []

[modules]
calendar = true
media = false
notifications = false
```

## 工作区

`modules.workspaces` 默认开启。使用下面的小型顶栏时，只要有对应数据，各输出就会显示自己的工作区标记和窗口标题。

```toml
[bar]
left = ["workspaces", "window-title"]
center = []
right = []
```

当前工作区使用强调色，其他有紧急状态的工作区使用警告色。空间不足时，可见范围会跟随当前工作区。将指针停在可操作的标记上可以查看名称。左击后，SES 会请求激活该工作区，关闭已打开的面板，并等待合成器更新状态。只读模式下或合成器不提供激活能力时，标记仅供查看。SES 没有工作区管理面板、IPC 主题或键盘轮换快捷键。请在合成器中配置切换按键、创建工作区和移动窗口。

## 窗口标题

`modules.window-title` 也默认开启。标题随适配器报告的各输出活动窗口变化。标题为空时可回退到应用 ID。在 niri 中，如果活动工作区没有可用的窗口名称，就显示 `Desktop`。使用通用 Wayland 适配器时，若没有对应的活动窗口，该项会消失。悬停可查看标题提示。此项不提供窗口操作、键盘命令、面板或 IPC 主题。

窗口标题和工作区名称可能泄露文档、网站或项目名。以下示例在笔记本内屏上保留两项，在演示用的输出上移除它们。请用 `ses stats` 报告的名称替换示例中的输出名。若所有屏幕都不需要标题，可设置 `modules.window-title = false`。

```toml
[compositor]
adapter = "auto"

[bar]
left = ["workspaces", "window-title"]

[outputs."HDMI-A-1"]
left = ["launcher"]

[services]
readOnly = true
```

## 核对桌面数据来源

这两项共用 `compositor.adapter`。需要能访问当前会话的 Wayland 全局接口或 niri 套接字。合成器决定开放哪些数据和操作。

- `"auto"` 会在 `NIRI_SOCKET` 是指向套接字的绝对路径时尝试 niri。首次连接或握手失败后回退到 Wayland。成功建立过的 niri 连接断开后会重试。
- `"niri"` 会持续重试给定的绝对套接字路径，即使路径暂时不可用。没有绝对路径时使用 Wayland。niri 适配器读取 `EventStream`，请求切换时另建连接并按 ID 发送 `FocusWorkspace`。
- `"wayland"` 使用 `ext_workspace_manager_v1` 获取工作区组，使用 `zwlr_foreign_toplevel_manager_v1` 获取活动窗口。两项能力相互独立。合成器可以只允许显示工作区而不允许切换，也可以只提供标题。

查看 `ses stats` 中的 `compositor`、`outputs[].workspaces`、`activeWorkspace` 和 `hasTitle`。如果在宽屏上仍看不到这些条目，请核对协议支持和会话环境。客户端按需订阅数据，跟随活动输出的屏幕提示也可能需要焦点信息。只在一个输出上移除标题时，其他输出仍可能需要它。没有任何地方需要标题时，SES 会丢弃窗口名称，但 niri 事件流仍可能传来这些数据。
