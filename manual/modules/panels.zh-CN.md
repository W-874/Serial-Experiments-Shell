# 信息中心、日历与控制中心

[English](panels.md) · [模块](README.zh-CN.md) · [顶栏与时钟](bar.zh-CN.md) · [配置](../configuration/README.zh-CN.md)

在**信息中心**查看日历、正在播放的媒体和通知。在**控制中心**操作设备或使用快捷入口。两者由同一个 Wayland 守护进程按需打开，隐藏顶栏后仍可使用。交互需要[相应的 layer-shell 接口](../integration/compositors.zh-CN.md)和当前会话的输入设备访问权。其他服务依赖和权限由面板的内容决定。

## 面板导航

- 点击时间或运行 `ses open hub`。在同一输出上再次执行 `open` 会保留当前面板，执行 `ses toggle hub` 则将它关闭。即使在不同输出上，新打开的面板也会取代原面板。可用 `--output` 指定 `ses stats` 中的屏幕名称。
- 点击行或图标执行相应操作。在长面板中滚动滚轮可以上下浏览，在滑块上滚动可调整数值，在通知列表上滚动可浏览历史。点击面板外部通常会关闭面板。按 Esc 返回上一级或关闭根面板。`ses close` 可关闭整个面板。
- 面板会请求独占键盘焦点。普通列表中，用 Tab 和 Shift+Tab 或上下方向键移动焦点，Home 和 End 跳到首尾，Enter 或空格激活焦点所在的控件。没有选中控件时，第一次按 Enter 只设置焦点。Page Up 和 Page Down 用于滚动长面板。搜索框等特殊控件有[各自的按键](launcher.zh-CN.md)。
- 如果按键仍传给终端，请查看 `ses stats` 中的 `keyboardFocus` 和 `panelOutput`。如果终端暂时无法输入，可用 Esc 退出面板。全局快捷键由合成器配置。下文的 `keyboard` 条目不影响输入焦点。

## 信息中心

信息中心使用默认开启的 `modules.clock`，没有单独的 `modules.hub` 开关。点击时间，或运行 `ses open clock`、`ses open hub` 即可打开。只要启用了日历或媒体，或有可用的通知模块，就能打开信息中心。如果都不满足，时钟仍可显示时间，`ses open hub` 会返回 `unavailable`。禁用 `clock` 同时关闭信息中心，各部分仍可独立打开。

下面的独立信息中心显示日历和当前播放器，不接管通知投递。

```toml
[bar]
enable = false

[modules]
notifications = false
```

下面的配置开启全部三个区域，同时关闭通知弹窗。**请确认希望由 SES 托管通知后再使用。** 当服务名空闲时，SES 可能取得该服务名。关闭弹窗后仍会保留历史。

```toml
[bar]
enable = false

[modules]
clock = true
calendar = true
media = true
notifications = true

[notifications]
popups = false
historyLimit = 12
```

| 区域 | 显示条件与开销 | 缺失时如何检查 |
|---|---|---|
| [媒体](media.zh-CN.md) | 默认开启。信息中心需要时通过会话总线读取 MPRIS。曲目就绪后显示播放控件。播放中的曲目有进度数据时可定时更新。 | 用 `ses open media` 单独查看播放器。没有曲目时，信息中心不显示此区域。 |
| [通知](notifications.zh-CN.md) | 默认关闭。关闭面板后，托管服务和历史记录仍可继续运行。服务就绪后，有播放器时在其下方最多显示两条，没有播放器时最多显示四条。 | 运行 `ses open notifications` 并核对服务名归属。只读模式或服务不可用时，信息中心会省略此区域。 |
| 日历 | 默认开启。使用本地系统日期。 | 检查 `modules.calendar`，试用 `ses open calendar`。 |

日历与其他内容同时显示时，输出宽度达到 720 逻辑像素则左右并排，更窄时改为上下排列。可用 Page Up 或 Page Down 浏览超出屏幕的内容。没有可见内容时，信息中心可能提示暂无媒体或显示服务状态。组合面板可能在共享屏幕上暴露曲名和最近的消息。演示时可单独打开日历。

## 日历

用 `ses toggle calendar` 单独查看月历，不加载播放器或通知列表。以下配置保留独立日历面板，移除时钟按钮和信息中心。

```toml
[modules]
clock = false
calendar = true
```

月历以周一为一周的开始，突出显示今天，也能容纳跨六周的月份。点击箭头或按左右方向键切换上月和下月。若焦点在媒体进度条上，左右键会调整播放进度。点击年月标题回到本月，也可以按 Tab 将焦点移到标题，再按 Enter。日期格仅供查看。日历没有日程编辑、账号同步、网络依赖或日期 IPC 主题。

时钟和日历共用分钟定时器。如果当前日期有误，打开日历后查看 `ses stats` 中的 `timers.minute`，核对本地时间及是否使用了 `--fixed-time`。[时钟指南](bar.zh-CN.md#时钟)中有让信息中心只显示日历的示例。

## 控制中心

`modules.control-center` 默认开启。下面的顶栏右侧只放一个按钮。点击它或运行 `ses toggle control-center` 即可打开。每个输出按顶栏实际放得下的条目分别计算面板内容。

```toml
[bar]
right = ["control-center"]
```

下面的布局在顶栏保留网络和音频，把亮度和电池排在自动收集列表的最前面，并固定麦克风与锁定按钮。

```toml
[bar]
right = ["network", "audio", "control-center"]

[controlCenter]
autoCollect = true
pinned = ["microphone", "lock"]
order = ["brightness", "battery"]
exclude = ["display", "keyboard", "night-light"]
```

| `[controlCenter]` 字段 | 默认值与效果 |
|---|---|
| `pinned` | `["microphone", "night-light", "display", "keyboard", "lock"]`。符合条件的条目会显示为固定图标，即使顶栏已显示它们。已显示的托盘不会重复出现。 |
| `autoCollect` | `true`。将顶栏没有显示且符合条件的控件收集成列表，放在固定图标上方。设为 `false` 时只保留固定图标。 |
| `order` | `[]`。让指定的自动收集项排在前面，其余项按下文顺序排列。 |
| `exclude` | `[]`。仅从此面板排除条目。同一标识同时出现在 `pinned` 和 `exclude` 中会导致配置被拒绝。 |

三个列表都可以按任意顺序填写以下标识。默认收集顺序为 `bluetooth`、`network`、`audio`、`brightness`、`battery`、`power`、`nearby`、`microphone`、`night-light`、`display`、`keyboard`、`lock`、`tray`、`clipboard`。重复项只显示一次，禁用的模块会被跳过。列表为空时，顶栏按钮会隐藏，通过命令打开面板可能出现“`暂无可用操作`”。排查服务故障前，先核对顶栏实际显示的条目、`pinned`、`autoCollect` 以及模块开关。

打开面板时，SES 会按列表和图标需要请求状态数据。缺少服务时，可能仍有一行状态提示。只读模式限制操作。无线设备即使已关闭，也可能保留入口。网络名和设备名称可能涉及隐私。若不想显示这些信息，可关闭自动收集并只固定所需的快捷入口。

- 对于自动收集的音频和亮度行，点击前面的图标查看详情，拖动滑块调整数值。在滑块上滚动或聚焦后按左右方向键，每次请求调整两个百分点。麦克风快捷入口可在条件允许时切换静音。
- 支持详情的设备行可点击进入，用返回箭头或 Esc 返回。锁定操作会进入[确认页](session.zh-CN.md)。各底层服务分别检查权限，控制中心没有汇总的 IPC 主题。

## 显示与键盘提示

`modules.display` 和 `modules.keyboard` 默认为 `true`，并且默认固定在控制中心。可把它们放在顶栏右侧直接访问，也可以通过 `ses open control-center` 查看。直接点击条目，或在控制中心中聚焦后按 Enter。按 Esc 返回。

```toml
[bar]
right = ["display", "keyboard"]
```

- **显示**打开提示，说明显示器排列由合成器管理。要为各屏配置不同的顶栏、背景或屏幕提示，参见[按输出设置](display.zh-CN.md)。
- **键盘**打开提示，说明键盘布局由合成器管理。文本输入框的输入法支持见[启动器](launcher.zh-CN.md)。

这两项只显示静态说明，不查询设备，不捕获面板外的按键，不修改布局，也不会打开设置应用。它们不增加设备服务、权限或持续订阅。两者都没有独立的 CLI 面板或观察主题。需要实际设置时请编辑合成器配置。全局禁用这两个标识即可从所有位置移除提示，包括自动收集列表。

## 模拟夜间色温

`modules.night-light` 默认为 `true`，但只有允许操作的 `--mock` 守护进程提供开关。原生后端和只读模式会隐藏它。此项不接入 Gamma 协议，没有定时调色、硬件操作、独立 IPC 主题或直接打开的面板。实际调色请使用合成器或独立的色温工具。

下面的模拟布局将开关放在顶栏上。点击即可切换模拟状态，也可以打开 `ses open brightness` 或 `ses open control-center`，将焦点移到夜间色温后按 Enter。状态只保存在这次模拟中，不额外需要服务、权限或定时器。

```toml
[bar]
right = ["night-light", "brightness", "control-center"]
```

若只想在控制中心保留上述三个控件，且不显示顶栏，可配合 `--mock` 使用以下配置。如果找不到月亮图标，请查看 `ses stats` 中的 `services.mode`，并确认没有启用只读模式。

```toml
[bar]
enable = false

[controlCenter]
autoCollect = false
pinned = ["display", "keyboard", "night-light"]
```

## 附近分享演示

`nearby` 演示进程内的列表组件，扩展默认关闭。仅启用 `modules.nearby` 不会生效。可从[可用配置](../../examples/nearby.toml)及配套的[快照样本](../../fixtures/nearby.json)开始。在源码根目录运行以下命令即可检查输入并预览选择界面，无需启动守护进程。请选用尚未占用的 PNG 文件名。

```sh
ses check-config --config examples/nearby.toml
ses render nearby-select --config examples/nearby.toml --out nearby-preview.png
```

最小配置只需保留示例的 `[extensions.nearby]` 表，在 `examples/` 下的配置文件中填写 `enable = true` 和 `snapshot = "../fixtures/nearby.json"`。路径相对于选中的 TOML 文件解析。完整示例还会在顶栏加入按钮。若希望将演示固定在控制中心，请保留扩展设置，将示例中的 `[bar]` 表换成以下两个表。

```toml
[bar]
right = ["control-center"]

[controlCenter]
autoCollect = false
pinned = ["nearby"]
```

守护进程使用这份配置运行时，可用 `ses open nearby` 打开演示。点击一行或用 Tab 和 Enter 选择。打开示例中的可见性开关后，内存中共享的模拟状态会保持十分钟。选择设备后进入模拟确认页，五秒内有效。按 Esc 取消。超时后可重新选择该行。关闭面板会取消待确认的选择。

SES 读取有访问权限的本地[组件快照](../../crates/components/src/lib.rs)。要求 `v = 1`、`type = "snapshot"`、`id = "nearby"`，`rev` 为正数，各条目的动作标识唯一。文件上限为 16 KiB，最多包含 32 项。写入的标签会出现在屏幕上，请使用虚构名称。演示不会发现设备或发送文件，无需传输守护进程或网络权限，也没有观察主题。所有输出共用同一个会话。

如果加载失败，请用 `ses check-config` 核对路径、大小、JSON 及动作标识。运行中快照失效时，重试按钮会恢复已加载的样本。修改磁盘上的快照文件后请运行 `ses reload`。即使已配置快照，设置 `modules.nearby = false` 仍会禁用扩展。
