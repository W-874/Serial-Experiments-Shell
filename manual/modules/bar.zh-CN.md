# 顶栏、时钟与工作区

[English](bar.md) · [手册首页](../README.zh-CN.md) · [模块索引](README.zh-CN.md) · [控制中心](panels.zh-CN.md) · [多显示器](display.zh-CN.md)

顶栏位于每台显示器的上沿，默认占用 26 个逻辑像素。窗口最大化后，顶部刚好贴着顶栏下沿。只要没打开面板，键盘焦点就留在当前应用里。

![精简布局，左侧工作区，中间时钟，右侧音量](../../assets/screenshots/live-minimal.png)

## 调整布局

在 [config.toml](../configuration/README.zh-CN.md) 的 `[bar]` 下修改布局。每个列表会替换对应区域的全部内容。不写就沿用默认值，写 `[]` 就清空。三个区域合起来，同一个模块只能出现一次。

| 区域 | 默认顺序 | 可以放什么 |
| --- | --- | --- |
| `left` | `launcher`、`workspaces`、`window-title` | 从这三项中选择，顺序自定 |
| `center` | `clock` | 时钟或空列表 |
| `right` | `bluetooth`、`network`、`audio`、`brightness`、`battery`、`control-center`、`power` | 控制中心及其可收纳的[按钮](panels.zh-CN.md#控制中心) |

在笔记本上，可以保留电量百分比，让音量和网络只显示图标。下面的配置还把麦克风和锁屏固定在控制中心，把亮度和蓝牙排在收纳列表最前面。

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

`height` 的范围是 20–64 个逻辑像素。`iconOnly` 接受 `network`、`audio`、`brightness` 和 `battery`，每个名称只能写一次。把鼠标停在按钮上约半秒，可以看到说明或读数。

空间变窄时，时钟仍在屏幕正中。左侧先留出应用启动器和完整的工作区按钮，余下的宽度用来显示标题。右侧的托盘可以折叠，百分比从左到右依次隐藏，最后才会隐藏整个按钮。放不下的控件还可以在控制中心找到，或用[快捷键](../integration/compositors.zh-CN.md)打开对应面板。

在 `[bar]` 下写 `enable = false` 可以隐藏整条顶栏，释放它占用的空间。独立面板和其他已开启的功能仍然可用。

## 鼠标操作

- 再点一次同一屏幕上的面板按钮，或点击顶栏空白处，可以关闭面板。
- 在音量或亮度上滚动滚轮，每次调节两个百分点。中键点击音量可以切换静音。麦克风按钮用左键切换静音。
- 右键点击 Wi-Fi 或蓝牙，设备允许时会弹出开关确认框。

## 时钟

时钟按本地时间显示 24 小时制的 `HH:MM`。点击时钟或运行 `ses toggle hub`，可以查看[日历、播放器和通知](panels.zh-CN.md)。时钟或日历可见时，时间和日期会在每分钟开始时更新。

想让顶栏只显示时钟，点击时只打开日历，可以这样写。如果再把 `calendar` 关掉，顶栏仍然显示时间，点击时不会打开面板。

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

当前工作区用强调色标出。其他工作区里有窗口请求关注时，对应的标记会变成警告色。屏幕放不下所有标记时，可见范围会跟着当前工作区移动。

把鼠标停在可点击的标记上可以看到工作区名称。点击后，SES 会关闭面板并请求切换工作区，收到合成器的确认后才移动高亮。只读模式下，或合成器只提供状态时，标记只能查看。切换工作区的快捷键、移动窗口和创建工作区都在合成器中设置。

## 窗口标题

每台显示器上的标题来自合成器报告的活动窗口。标题为空时，SES 可以显示应用 ID。两者都没有就留空。悬停可以查看标题，点击标题不会切换窗口。

演示时，可以只在投影仪上隐藏标题和工作区名称。把 `HDMI-A-1` 换成 `ses stats` 中的显示器名称。想在所有屏幕隐藏标题，在 `[modules]` 下设 `window-title = false`。

```toml
[bar]
left = ["workspaces", "window-title"]

[outputs."HDMI-A-1"]
left = ["launcher"]
```

如果屏幕足够宽却看不到工作区或标题，可以查阅[合成器支持情况](../integration/compositors.zh-CN.md)。有些合成器只提供其中一项。具体判断方法见[故障排查](../getting-started/troubleshooting.zh-CN.md)。
