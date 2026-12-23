# 面板、日历与控制中心

[English](panels.md) · [手册首页](../README.zh-CN.md) · [模块索引](README.zh-CN.md) · [顶栏](bar.zh-CN.md) · [快捷键](../integration/compositors.zh-CN.md)

点击时间打开**信息中心**，查看日历、媒体和最近的通知。调节设备、使用快捷按钮则打开**控制中心**。关闭顶栏后，两个面板仍然可以用命令打开。

## 打开和关闭面板

`ses open hub` 打开信息中心。在同一屏幕上重复运行，面板会保持打开。如果想用一个快捷键开关面板，用 `ses toggle hub`。打开其他面板时，原面板会关闭，即使两个面板分属不同的显示器。可以加上 `--output DP-1` 指定[显示器](display.zh-CN.md)。

点击面板外部通常可以关闭面板。Esc 返回上一级，在最外层按 Esc 可以关闭面板。`ses close` 可以直接关闭任意层级的面板。

面板打开时会接收键盘输入。在一般的列表里，按 Tab 和 Shift+Tab 或上下方向键移动焦点，Home 和 End 跳到首尾，Enter 或空格执行操作。没有选中项时，第一次按 Enter 会先选中一个控件。较长的列表可以用滚轮或 Page Up、Page Down 翻动。在滑块上滚动会调节数值，在通知上滚动会浏览历史记录。[应用启动器](launcher.zh-CN.md)有自己的搜索快捷键。

## 信息中心

`ses open clock` 和 `ses open hub` 打开同一个面板，由 `modules.clock` 控制。把它关掉以后，仍然可以单独打开各个已启用的部分。

- **日历**显示当月的月历。
- 会话总线上的[播放器](media.zh-CN.md)提供曲目信息时，会出现播放控件。播放器提供当前位置时，进度条会跟着更新。
- [通知历史](notifications.zh-CN.md)默认关闭。由 SES 接收通知时，播放器下方最多显示两条，没有播放器时最多显示四条。只读模式下不显示这部分。

宽度达到 720 个逻辑像素时，日历和其他内容并排显示。屏幕较窄时改成上下排列。没有播放器时，面板可能提示暂无播放内容。如果日历和媒体都已关闭，通知也不可用，时钟仍然走时，但无法打开信息中心。

想让 SES 接收通知、保留历史，又不希望弹窗打断工作，可以把下面的设置合并到现有配置。关掉信息中心后，SES 仍会记录通知。想继续用原来的通知程序，就保持通知模块关闭。

```toml
[modules]
notifications = true

[notifications]
popups = false
historyLimit = 12
```

## 日历

`ses toggle calendar` 只打开月历，适合共享屏幕时使用。每周从星期一开始，今天的日期会高亮。跨六周的月份也能完整显示。

点击箭头或按左右方向键切换月份。如果焦点还在媒体进度条上，左右键会调整播放位置。点击年月标题可以回到当月，也可以用 Tab 选中标题再按 Enter。日期取自本机时间，日历不支持编辑日程或同步账户。

只想用快捷键打开月历，不需要时钟按钮和信息中心，可以这样设置。

```toml
[modules]
clock = false
calendar = true
```

## 控制中心

点击控制中心按钮，或运行 `ses toggle control-center`。默认情况下，每块屏幕的控制中心都会收纳该屏顶栏未显示的控件。想把右侧精简到只剩一个入口，在 `[bar]` 下写 `right = ["control-center"]`。

![控制中心固定了麦克风、剪贴板和锁屏按钮](../../assets/screenshots/controls.png)

下面的布局把网络和音量留在顶栏，亮度和电池排在收纳列表最前面，麦克风和锁屏固定在列表下方。

```toml
[bar]
right = ["network", "audio", "control-center"]

[controlCenter]
pinned = ["microphone", "lock"]
order = ["brightness", "battery"]
exclude = ["display", "keyboard"]
```

- `pinned` 固定按钮。即使顶栏上已有同名按钮，这里也会保留。系统托盘例外，已经显示时不会重复出现。
- `autoCollect` 默认开启，把已启用但顶栏没有显示的控件收纳到固定按钮上方。改为 `false` 后只保留固定按钮。
- `order` 指定哪些项目排在收纳列表前面，其余按下方的顺序排列。
- `exclude` 只从控制中心隐藏指定项目。同一项不能同时写进 `exclude` 和 `pinned`。

常用项目按收纳顺序依次为 `bluetooth`、`network`、`audio`、`brightness`、`battery`、`power`、`microphone`、`display`、`keyboard`、`lock`、`tray` 和 `clipboard`。已关闭的模块会跳过，面板内同一个控件只出现一次。收纳列表和固定按钮都为空时，顶栏上的控制中心按钮会隐藏，用命令仍然可以打开空面板。

点击一行查看详情，用返回箭头或 Esc 回到控制中心。音量和亮度可以点击左侧图标查看详情，也可以直接拖动滑块。滚动滚轮或在选中滑块后按左右方向键，每次调节两个百分点。麦克风按钮切换静音，锁屏操作需要[确认](session.zh-CN.md)。

## 显示器和键盘提示

默认可见的固定按钮包括麦克风、显示器、键盘和锁屏。点击显示器或键盘，会提示到合成器中调整显示器排列或键盘布局。这两个按钮不会打开设置程序，也不会修改设备。

如果不需要这两条提示，可以关掉对应模块。各屏幕的顶栏和壁纸设置见[多显示器](display.zh-CN.md)，搜索框中的输入法设置见[应用启动器](launcher.zh-CN.md)。

```toml
[modules]
display = false
keyboard = false
```
