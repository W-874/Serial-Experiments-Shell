# 功能与模块索引

[English](README.md) · [手册首页](../README.zh-CN.md) · [顶栏布局](bar.zh-CN.md) · [面板操作](panels.zh-CN.md) · [快捷键](../integration/compositors.zh-CN.md)

可以从[默认顶栏](../gallery.zh-CN.md)开始，或只用[时钟和日历](../../examples/configs/clock.toml)。已有顶栏时，可以只用[独立面板](../../examples/standalone.toml)。

在 [config.toml](../configuration/README.zh-CN.md) 的 `[modules]` 下按**模块名**开关功能。例如，`audio = false` 会停用所有播放音量控件。如果还想用快捷键打开音量面板，只从 `bar.right` 删掉 `"audio"`，保留模块。

**面板**列的名称用于 `ses open` 和 `ses toggle`，**订阅主题**列的名称用于 `ses get` 和 `ses subscribe`。横线表示没有对应的独立命令。

## 默认开启

实际能看到哪些内容，取决于合成器、设备和各屏幕上的可用空间。点击时间打开信息中心。顶栏上放不下的按钮，一般能在控制中心找到。

| 功能 | 模块名 | 入口 | 面板 | 订阅主题 |
| --- | --- | --- | --- | --- |
| [应用启动器](launcher.zh-CN.md) | `launcher` | 左侧 | `launcher` | — |
| [工作区](bar.zh-CN.md) | `workspaces` | 左侧 | — | — |
| [窗口标题](bar.zh-CN.md) | `window-title` | 左侧 | — | — |
| [时钟与信息中心](panels.zh-CN.md) | `clock` | 中间 | `clock` 或 `hub` | — |
| [日历](panels.zh-CN.md) | `calendar` | 信息中心 | `calendar` | — |
| [媒体播放](media.zh-CN.md) | `media` | 信息中心 | `media` | `media` |
| [蓝牙](radios.zh-CN.md) | `bluetooth` | 右侧 | `bluetooth` | `bluetooth` |
| [网络](radios.zh-CN.md) | `network` | 右侧 | `network` | `network` |
| [音量与应用音频](audio.zh-CN.md) | `audio` | 右侧 | `audio` | `audio` |
| [麦克风](audio.zh-CN.md) | `microphone` | 控制中心 | `microphone` | `microphone` |
| [背光亮度](power.zh-CN.md) | `brightness` | 右侧 | `brightness` | `brightness` |
| [电池](power.zh-CN.md) | `battery` | 右侧 | `battery` | `battery` |
| [控制中心](panels.zh-CN.md) | `control-center` | 右侧 | `control-center` | — |
| [会话菜单](session.zh-CN.md) | `power` | 右侧 | `power` 或 `session` | `session` |
| [锁屏](session.zh-CN.md) | `lock` | 会话菜单与控制中心 | `lock` | — |
| [显示器设置提示](panels.zh-CN.md) | `display` | 控制中心 | — | — |
| [键盘布局提示](panels.zh-CN.md) | `keyboard` | 控制中心 | — | — |

## 按需开启

[日用配置](../../examples/daily.toml)组合了下列多项功能。如果已有程序负责通知、剪贴板或壁纸，可以从各篇指南里挑选需要的设置。关闭顶栏后，已经启用的后台服务仍会运行。

| 功能 | 模块名 | 入口 | 面板 | 订阅主题 |
| --- | --- | --- | --- | --- |
| [通知与历史记录](notifications.zh-CN.md) | `notifications` | 信息中心与弹窗 | `notifications` | `notifications` |
| [系统托盘](tray.zh-CN.md) | `tray` | 右侧或控制中心 | `tray` | `tray` |
| [剪贴板历史](clipboard.zh-CN.md) | `clipboard` | 右侧或控制中心 | `clipboard` | — |
| [电源模式](power.zh-CN.md) | `power-profiles` | 电池面板 | `power-profiles` | `power-profiles` |
| [壁纸](display.zh-CN.md) | `wallpaper` | 桌面背景 | — | — |
| [屏幕提示](display.zh-CN.md) | `osd` | 音量或亮度改变时 | — | — |

[选择后台功能](../configuration/cookbook.zh-CN.md) · [全部配置字段](../configuration/fields.zh-CN.md) · [命令行](../integration/cli.zh-CN.md)
