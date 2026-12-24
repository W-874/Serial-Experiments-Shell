# 功能与模块索引

[English](README.md) · [手册首页](../README.zh-CN.md) · [顶栏布局](bar.zh-CN.md) · [面板操作](panels.zh-CN.md) · [快捷键](../integration/compositors.zh-CN.md)

可以从[默认顶栏](../gallery.zh-CN.md)开始，或只用[时钟和日历](../../examples/configs/clock.toml)。已有顶栏时，可以只用[独立面板](../../examples/standalone.toml)。

模块 ID 可以写进 `layout` 和 `modules`。`modules.audio.enable = false` 会关闭音频功能。想保留快捷键，就启用音频并写 `layout.hidden = ["audio"]`。下表默认值对应没有配置文件的情况。

**面板**列的名称用于 `ses open` 和 `ses toggle`，**订阅主题**列的名称用于 `ses get` 和 `ses subscribe`。横线表示没有对应的独立命令。

## 默认开启

下表列出[默认布局](../../examples/configs/defaults.toml)中的位置。能看到哪些按钮还取决于硬件和屏幕宽度。自己排版时，用 `layout.left`、`layout.center`、`layout.right` 或 `layout.control-center` 安排入口。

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

### 设备不同时会显示什么

插 USB 有线网卡的台式机和笔记本可以共用一份配置。检测不到对应硬件时，SES 会隐藏电量、亮度或蓝牙按钮。只关掉蓝牙电源，按钮仍然保留，方便重新开启。没有麦克风时会隐藏麦克风静音按钮。只要系统提供相应服务，没有电池也能选择电源模式。

以蓝牙为例，`ses config show --module bluetooth` 查看配置，`ses get bluetooth --json` 查询实时状态。`unsupported` 表示没有受支持的设备，`unavailable` 可能是服务暂时中断。`ses stats` 里 `feedback` 为 `noOwner` 表示服务未启动或未安装。没有操作权限时仍有可能看到读数。详见[故障排查](../getting-started/troubleshooting.zh-CN.md)。

## 按需开启

[日用配置](../../examples/daily.toml)组合了下列多项功能。如果已有程序负责通知、剪贴板或壁纸，可以从各篇指南里挑选需要的设置。关闭顶栏后，已经启用的后台服务仍会运行。

| 功能 | 模块名 | 入口 | 面板 | 订阅主题 |
| --- | --- | --- | --- | --- |
| [通知与历史记录](notifications.zh-CN.md) | `notifications` | 顶栏、控制中心、信息中心与弹窗 | `notifications` | `notifications` |
| [系统托盘](tray.zh-CN.md) | `tray` | 右侧或控制中心 | `tray` | `tray` |
| [剪贴板历史](clipboard.zh-CN.md) | `clipboard` | 右侧或控制中心 | `clipboard` | — |
| [电源模式](power.zh-CN.md) | `power-profiles` | 顶栏、控制中心或电池面板 | `power-profiles` | `power-profiles` |
| [壁纸](display.zh-CN.md) | `wallpaper` | 桌面背景 | — | — |
| [屏幕提示](display.zh-CN.md) | `osd` | 音量或亮度改变时 | — | — |

[选择后台功能](../configuration/cookbook.zh-CN.md) · [全部配置字段](../configuration/fields.zh-CN.md) · [命令行](../integration/cli.zh-CN.md)
