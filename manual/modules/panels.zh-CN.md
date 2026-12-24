# 面板、日历与控制中心

[English](panels.md) · [手册首页](../README.zh-CN.md) · [模块索引](README.zh-CN.md) · [顶栏](bar.zh-CN.md) · [快捷键](../integration/compositors.zh-CN.md)

点击时间打开**信息中心**，查看日历、媒体和最近的通知。调节设备、使用快捷按钮则打开**控制中心**。关闭顶栏后，两个面板仍然可以用命令打开。

## 打开和关闭面板

`ses open hub` 打开信息中心。在同一屏幕上重复运行，面板会保持打开。如果想用一个快捷键开关面板，用 `ses toggle hub`。打开其他面板时，原面板会关闭，即使两个面板分属不同的显示器。可以加上 `--output DP-1` 指定[显示器](display.zh-CN.md)。

点击面板外部通常可以关闭面板。Esc 返回上一级，在最外层按 Esc 可以关闭面板。`ses close` 可以直接关闭任意层级的面板。

用鼠标打开的面板如果还没有键盘焦点，先在面板内点一下。用快捷键打开时会立即请求焦点。在一般的列表里，按 Tab 和 Shift+Tab 或上下方向键移动焦点，Home 和 End 跳到首尾，Enter 或空格执行操作。没有选中项时，第一次按 Enter 会先选中一个控件。较长的列表可以用滚轮或 Page Up、Page Down 翻动。在滑块上滚动会调节数值，在通知上滚动会浏览历史记录。[应用启动器](launcher.zh-CN.md)有自己的搜索快捷键。

## 信息中心

`ses open clock` 和 `ses open hub` 打开同一个面板，由 `modules.clock` 控制。把它关掉以后，仍然可以单独打开各个已启用的部分。

- **日历**显示当月的月历。
- 会话总线上的[播放器](media.zh-CN.md)提供曲目信息时，会出现播放控件。播放器提供当前位置时，进度条会跟着更新。
- [通知历史](notifications.zh-CN.md)默认关闭。由 SES 接收通知时，播放器下方最多显示两条，没有播放器时最多显示四条。只读模式下不显示这部分。

宽度达到 720 个逻辑像素时，日历和其他内容并排显示。屏幕较窄时改成上下排列。没有播放器时，面板可能提示暂无播放内容。如果日历和媒体都已关闭，通知也不可用，时钟仍然走时，但无法打开信息中心。

想让 SES 接收通知、保留历史，又不希望弹窗打断工作，可以把下面的设置合并到现有配置。关掉信息中心后，SES 仍会记录通知。想继续用原来的通知程序，就保持通知模块关闭。

```toml
version = 2
modules.notifications.enable = true
modules.notifications.popups = false
modules.notifications.historyLimit = 12
layout.center = ["clock"]
```

## 日历

`ses toggle calendar` 只打开月历，适合共享屏幕时使用。默认从周一开始，设 `modules.calendar.weekStart = "sunday"` 可以改为从周日开始。今天的日期会高亮。跨六周的月份也能完整显示。

点击箭头或按左右方向键切换月份。如果焦点还在媒体进度条上，左右键会调整播放位置。点击年月标题可以回到当月，也可以用 Tab 选中标题再按 Enter。日期取自本机时间，日历不支持编辑日程或同步账户。

只想用快捷键打开月历，不需要时钟按钮和信息中心，可以这样设置。

```toml
version = 2
modules.clock.enable = false
modules.calendar.enable = true
```

## 控制中心

点控制中心或运行 `ses toggle control-center`。省略 `layout.control-center` 可以让控制中心自动收纳顶栏放不下的控件。想自己安排，就按显示顺序列出按钮。写 `[]` 就能清空列表。显式关闭的模块不会重新出现。没有可用按钮时入口会隐藏。如果明确写了 `layout.right`，请把 `"control-center"` 加到右侧或其他顶栏区域，才能看到这个按钮。下面的示例会启用剪贴板历史。如果不想记录，删去 `"clipboard"`。

```toml
version = 2
[layout]
right = ["audio", "network", "control-center"]
control-center = ["microphone", "brightness", "clipboard", "power-profiles"]
```

## 显示器和键盘提示

显示器排列、工作区策略和键盘布局都在合成器里设置，相关快捷键也由合成器处理。
