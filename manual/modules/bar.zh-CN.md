# 顶栏、时钟与工作区

[English](bar.md) · [手册首页](../README.zh-CN.md) · [模块索引](README.zh-CN.md) · [控制中心](panels.zh-CN.md) · [多显示器](display.zh-CN.md)

顶栏位于每台显示器的上沿，默认占用 26 个逻辑像素。窗口最大化后，顶部刚好贴着顶栏下沿。只要没打开面板，键盘焦点就留在当前应用里。

![精简布局，左侧工作区，中间时钟，右侧音量](../../assets/screenshots/live-minimal.png)

## 调整布局

用 `left`、`center`、`right` 安排顶栏，列表顺序就是显示顺序，同一个组件在顶栏上只能出现一次。省略某个区域时，SES 可以把已启用的组件放到它默认的位置。写了 `[]`，该区域就会留空。想隐藏按钮又保留快捷键，可将已启用的模块放进 `layout.hidden`。单写在隐藏列表里不会启动服务。

```toml
version = 2
[modules.clock]
format = "%H:%M"

[layout]
height = 30
left = ["clock", "audio"]
center = ["workspaces"]
right = ["tray", "network", "power"]
iconOnly = ["network"]
```

屏幕较窄时，SES 会缩短文字、隐藏部分百分比，把多余的托盘图标收进菜单。想一直隐藏网络百分比，把 `"network"` 加到 `layout.iconOnly` 里即可。`layout.enable = false` 会释放顶栏占用的空间。

## 鼠标操作

- 再点一次同一屏幕上的面板按钮，或点击顶栏空白处，可以关闭面板。
- 在音量或亮度上滚动，每格调节两个百分点。触控板的小幅滑动会在当前控件上累积。中键点音量或左键点麦克风可以切换静音。
- 右键点击 Wi-Fi 或蓝牙，设备允许时会弹出开关确认框。

## 时钟

下面的配置显示本地时间，默认使用 24 小时制，点击时钟打开日历。用 `modules.calendar.enable = false` 可以关掉日历。媒体和通知需要分别启用。

```toml
version = 2
[layout]
center = ["clock"]
```

用 `modules.clock.format` 调整显示方式。写 `"%I:%M %p"` 是 12 小时制，`"%H:%M:%S"` 显示秒，`"%F %a %H:%M"` 还会显示日期和星期。只显示时分时每分钟更新一次。包含秒的格式（例如 `%T`）每秒更新。星期名称按 `LC_ALL`、`LC_TIME`、`LANG` 的顺序选择中文或英文。要让月历从周日开始，设 `modules.calendar.weekStart = "sunday"`。

想在正中显示日期和时间，点开日历后每周从周日开始，可以这样写。

```toml
version = 2
layout.center = ["clock"]
layout.hidden = ["calendar"]
modules.clock.format = "%F %a %I:%M %p"
modules.calendar.weekStart = "sunday"
```

## 工作区

当前工作区用强调色标出。其他工作区里有窗口请求关注时，对应的标记会变成警告色。屏幕放不下所有标记时，可见范围会跟着当前工作区移动。

把鼠标停在可点击的标记上可以看到工作区名称。点击后，SES 会关闭面板并请求切换工作区，收到合成器的确认后才移动高亮。只读模式下，或合成器只提供状态时，标记只能查看。切换工作区的快捷键、移动窗口和创建工作区都在合成器中设置。

## 窗口标题

每台显示器上的标题来自合成器报告的活动窗口。标题为空时，SES 可以显示应用 ID。两者都没有就留空。悬停可以查看标题，点击标题不会切换窗口。

演示时，可以只在投影仪上隐藏标题和工作区名称。把 `HDMI-A-1` 换成 `ses stats` 中的显示器名称。想在所有屏幕隐藏标题，设 `modules.window-title.enable = false`。

```toml
version = 2
layout.left = ["workspaces", "window-title"]
outputs.HDMI-A-1.layout.hidden = ["workspaces", "window-title"]
outputs.HDMI-A-1.layout.left = ["launcher"]
```

如果屏幕足够宽却看不到工作区或标题，可以查阅[合成器支持情况](../integration/compositors.zh-CN.md)。有些合成器只提供其中一项。具体判断方法见[故障排查](../getting-started/troubleshooting.zh-CN.md)。
