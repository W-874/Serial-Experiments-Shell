# 模块

[English](README.md) · [手册首页](../README.zh-CN.md) · [配置](../configuration/README.zh-CN.md) · [CLI 与 IPC](../integration/cli.zh-CN.md)

轻量顶栏可以从[时钟与日历](../../examples/configs/clock.toml)开始。想保留原有顶栏，可以用[独立面板](../../examples/standalone.toml)。试用完整 Shell 时，可参考[日用桌面](../../examples/daily.toml)。日用配置会启用剪贴板历史、通知、托盘和壁纸，启动前请先核对现有桌面中哪些程序已经承担了这些职责。

## 按模块查找

在 `[modules]` 中使用表里的标识。**默认状态**指配置的初始值，实际可用性还取决于后端、设备和权限。**面板**列是 `ses open` 或 `ses toggle` 的参数，**主题**列是 `ses get` 或 `ses subscribe` 的参数。横线表示没有对应接口。

| 指南与标识 | 默认状态 | 入口 | 面板 | 主题 |
|---|---|---|---|---|
| [应用启动器](launcher.zh-CN.md)与[桌面操作](launcher.zh-CN.md#桌面操作desktop-actions) · `launcher` | 开启 | 左侧 | `launcher` | — |
| [工作区](bar.zh-CN.md#工作区) · `workspaces` | 开启 | 左侧 | — | — |
| [窗口标题](bar.zh-CN.md#窗口标题) · `window-title` | 开启 | 左侧 | — | — |
| [时钟](bar.zh-CN.md#时钟)与[信息中心](panels.zh-CN.md#信息中心) · `clock` | 开启 | 中间 | `clock` 或 `hub` | — |
| [日历](panels.zh-CN.md#日历) · `calendar` | 开启 | 信息中心 | `calendar` | — |
| [媒体与 MPRIS](media.zh-CN.md) · `media` | 开启 | 信息中心 | `media` | `media` |
| [通知](notifications.zh-CN.md)、[历史](notifications.zh-CN.md#通知历史)与[勿扰](notifications.zh-CN.md#勿扰模式与弹窗时间) · `notifications` | 关闭 | 信息中心与弹窗 | `notifications` | `notifications` |
| [蓝牙](radios.zh-CN.md#蓝牙) · `bluetooth` | 开启 | 右侧 | `bluetooth` | `bluetooth` |
| [网络](radios.zh-CN.md#网络) · `network` | 开启 | 右侧 | `network` | `network` |
| [音频](audio.zh-CN.md)与[应用音量](audio.zh-CN.md#应用音量) · `audio` | 开启 | 右侧 | `audio` | `audio` |
| [麦克风](audio.zh-CN.md#麦克风) · `microphone` | 开启 | 控制中心 | `microphone` | `microphone` |
| [亮度](power.zh-CN.md#亮度) · `brightness` | 开启 | 右侧 | `brightness` | `brightness` |
| [电池](power.zh-CN.md#电池) · `battery` | 开启 | 右侧 | `battery` | `battery` |
| [电源模式](power.zh-CN.md#电源模式) · `power-profiles` | 关闭 | 电池面板 | `power-profiles` | `power-profiles` |
| [控制中心](panels.zh-CN.md#控制中心) · `control-center` | 开启 | 右侧 | `control-center` | — |
| [会话菜单](session.zh-CN.md#会话菜单) · `power` | 开启 | 右侧 | `power` 或 `session` | `session` |
| [请求锁屏](session.zh-CN.md#锁屏请求) · `lock` | 开启 | 控制中心与会话菜单 | `lock` | — |
| [显示器提示](panels.zh-CN.md#显示与键盘提示) · `display` | 开启 | 控制中心 | — | — |
| [键盘提示](panels.zh-CN.md#显示与键盘提示) · `keyboard` | 开启 | 控制中心 | — | — |
| [模拟夜间色温](panels.zh-CN.md#模拟夜间色温) · `night-light` | 开启，仅模拟后端可用 | 控制中心与亮度面板 | — | — |
| [附近分享演示](panels.zh-CN.md#附近分享演示) · `nearby` | 扩展关闭 | 启用后可在控制中心显示 | `nearby` | — |
| [系统托盘](tray.zh-CN.md) · `tray` | 关闭 | 右侧或控制中心 | `tray` | `tray` |
| [剪贴板历史](clipboard.zh-CN.md)与[隐私](clipboard.zh-CN.md#剪贴板隐私) · `clipboard` | 关闭 | 右侧或控制中心 | `clipboard` | — |
| [屏幕提示](display.zh-CN.md#屏幕提示) · `osd` | 关闭 | 音量或亮度等变化时 | — | — |
| [壁纸](display.zh-CN.md#壁纸) · `wallpaper` | 关闭 | 背景层 | — | — |

[顶栏](bar.zh-CN.md#排列顶栏)有单独的 `[bar]` 表。[多显示器](display.zh-CN.md)按输出名称配置 `[outputs]` 下的各项。[信息中心与控制中心](panels.zh-CN.md)各有用途。点时间查看日历、播放器和通知，打开控制中心操作设备或使用快捷入口。

## 显示、隐藏与禁用

- 从 `bar.right` 移除 `audio` 后仍可打开音频面板。自动收集功能可能让它出现在控制中心。即使在控制中心排除它，也能用 `ses open audio` 打开。
- 设置 `modules.audio = false` 会在所有位置禁用音频模块。虽然麦克风共用同一音频服务，`microphone` 仍有独立开关。
- 设置 `bar.enable = false` 会保留独立面板和已启用的后台功能。隐藏图标不会停止剪贴板收集，也不会释放通知服务名。
- 模块启用后可以一直空闲，直到某个输出、面板、屏幕提示或 IPC 客户端需要数据。用 `ses stats` 查看当前实例，配置文件选择与重载规则见[配置指南](../configuration/README.zh-CN.md)。

本章各个 TOML 代码块都能单独保存为配置文件。组合示例时，请把所需的键合并到现有表中，并保留必要的素材设置。建议在独立的 Wayland 会话中试用陌生配置。`--mock` 模拟设备，但仍会创建真实的 Wayland 界面。`--read-only` 限制原生操作，仍可能显示含隐私的标题、壁纸及音量或亮度变化。
