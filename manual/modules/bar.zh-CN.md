# 顶栏、时钟与工作区

[English](bar.md) · [手册首页](../README.zh-CN.md) · [模块索引](README.zh-CN.md) · [控制中心](panels.zh-CN.md) · [多显示器](display.zh-CN.md)

顶栏位于每台显示器的上沿，默认占用 26 个逻辑像素。窗口最大化后，顶部刚好贴着顶栏下沿。只要没打开面板，键盘焦点就留在当前应用里。

![精简布局，左侧工作区，中间时钟，右侧音量](../../assets/screenshots/live-minimal.png)

## 调整布局

顶栏组件可以放在 `left`、`center` 和 `right` 任一区域。中间可以放多个组件，每个组件在同一条栏上出现一次。点击区域和面板位置会跟着移动。宽度不足时优先压缩窗口和媒体标题，多余的托盘图标收进托盘菜单。`iconOnly` 隐藏百分比，`layout.enable = false` 释放顶栏占用的空间。

```toml
[modules.clock]
format = "%H:%M"

[layout]
height = 30
left = ["clock", "audio"]
center = ["workspaces"]
right = ["tray", "network", "power"]
iconOnly = ["network"]
```

## 鼠标操作

- 再点一次同一屏幕上的面板按钮，或点击顶栏空白处，可以关闭面板。
- 在音量或亮度上滚动滚轮，每次调节两个百分点。中键点击音量可以切换静音。麦克风按钮用左键切换静音。
- 右键点击 Wi-Fi 或蓝牙，设备允许时会弹出开关确认框。

## 时钟

默认显示本地时间。设 `modules.clock.format = "%H:%M:%S"` 可以显示秒。只写下面两行就有时钟，点击会打开本地日历。若不需要日历，显式设置 `modules.calendar.enable = false`。播放器和通知要分别启用。

```toml
[layout]
center = ["clock"]
```

## 工作区

当前工作区用强调色标出。其他工作区里有窗口请求关注时，对应的标记会变成警告色。屏幕放不下所有标记时，可见范围会跟着当前工作区移动。

把鼠标停在可点击的标记上可以看到工作区名称。点击后，SES 会关闭面板并请求切换工作区，收到合成器的确认后才移动高亮。只读模式下，或合成器只提供状态时，标记只能查看。切换工作区的快捷键、移动窗口和创建工作区都在合成器中设置。

## 窗口标题

每台显示器上的标题来自合成器报告的活动窗口。标题为空时，SES 可以显示应用 ID。两者都没有就留空。悬停可以查看标题，点击标题不会切换窗口。

演示时，可以只在投影仪上隐藏标题和工作区名称。把 `HDMI-A-1` 换成 `ses stats` 中的显示器名称。想在所有屏幕隐藏标题，在 `[modules]` 下设 `window-title = false`。

```toml
layout.left = ["workspaces", "window-title"]
outputs.HDMI-A-1.layout.left = ["launcher"]
```

如果屏幕足够宽却看不到工作区或标题，可以查阅[合成器支持情况](../integration/compositors.zh-CN.md)。有些合成器只提供其中一项。具体判断方法见[故障排查](../getting-started/troubleshooting.zh-CN.md)。
