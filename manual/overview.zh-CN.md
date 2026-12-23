# SES 是什么？

[English](overview.md) · [首页](README.zh-CN.md) · [安装](getting-started/README.zh-CN.md) · [截图](gallery.zh-CN.md)

Serial Experiments Shell（SES）是用 Rust 编写的 Wayland 客户端，负责绘制顶栏、面板和可选的桌面图层。一个前台进程就能只显示时钟，也能同时提供启动器、媒体控制、托盘、通知、壁纸和剪贴板历史。界面文字以简体中文为主，两版手册都保留 TOML 和命令行实际接受的英文名称。

## 选择运行内容

| 起点 | 效果 | 注意事项 |
|---|---|---|
| [时钟](../examples/configs/clock.toml) | 顶栏显示时间，点击打开日历 | 同时运行两个顶栏可能额外占用屏幕空间。 |
| [独立面板](../examples/standalone.toml) 加 `--read-only` | 按需打开面板，不显示顶栏 | 保留现有桌面服务。面板打开时会请求键盘焦点。 |
| [台式机](../examples/configs/workstation.toml)或[笔记本](../examples/configs/laptop.toml) | 根据设备选择常用控件 | 确认硬件和服务能否提供读数。 |
| [日用桌面](../examples/daily.toml) | 顶栏和后台服务，包括剪贴板历史 | 在允许 SES 处理个人数据、接管服务前，先读[迁移清单](getting-started/migration.zh-CN.md)。 |

可以直接改 TOML，也可以用 [Nix](integration/nix.zh-CN.md) 生成。布局决定显示哪些条目，模块开关决定功能是否可用。从顶栏移除音频后仍能单独调用音频面板。设置 `modules.audio = false` 会禁用音频模块。通知、剪贴板历史、托盘、OSD、壁纸和电源模式默认关闭。

SES 等待协议事件、用户输入和定时任务。时钟在整分钟更新，播放中的媒体进度可能刷新得更频繁。服务订阅取决于已启用的模块和当前使用它们的功能。内存有限的电脑可以先用时钟，每次添加一个控件，再[用相同负载测量](performance/README.zh-CN.md)。大幅壁纸和更多输出会增加缓冲区开销。

## 桌面环境需要提供什么

- **合成器**负责摆放窗口、管理工作区、驱动显示器和处理全局快捷键。请在合成器中绑定 `ses toggle launcher`。当合成器提供相应接口时，SES 可以请求切换工作区。显示器布局和输入设备规则也由合成器配置。
- 运行顶栏需要 **Linux Wayland 会话**、可用的输出、共享内存和 layer-shell。SES 用 CPU 绘制，不要求特定品牌的显卡。合成器可能另有硬件要求。仅有 X11 时无法运行守护进程。
- 安装能覆盖所需字符、中文和图标的字体，详见[构建和运行依赖](getting-started/README.zh-CN.md)。时钟无需音频服务，音量滑块则需要 PulseAudio 或兼容服务。Wi-Fi 和蓝牙分别依赖 NetworkManager 和 BlueZ。其他条件见[模块索引](modules/README.zh-CN.md)。
- 从终端或合成器启动 `ses daemon` 无需 systemd 用户服务。可选的托管服务、logind 控制和部分应用启动方式有[额外要求](modules/launcher.zh-CN.md)。请保留外部锁屏器和认证代理。使用 SES 无需 NixOS。

## 试用前的常见问题

**哪些环境已经验证？** 测试覆盖无头 Sway 和嵌套 niri 的虚拟输出，包括键盘焦点、IPC 和部分协议。Nix 包在 x86-64 Linux 构建。各项能力见[协议对照表](integration/compositors.zh-CN.md)。AArch64 实机、River、Hyprland、真实休眠和长时间替换日用桌面仍待验证。

**怎样安全试用？** `ses render hub` 用模拟数据生成 PNG。`--mock` 在真实 Wayland 会话中模拟设备。原生模式会读取桌面服务，也可执行修改。`--read-only` 会阻止多种操作，仍可能显示隐私信息。配置自启动前请先走一遍[试用教程](getting-started/tutorial.zh-CN.md)。

**为什么台式机上有灰色太阳图标？** 内核没有提供可用背光设备时，默认顶栏仍可能显示灰色亮度图标，但不显示百分比。SES 不支持 DDC/CI。可以直接用台式机示例，或在 `[modules]` 下设置 `brightness = false`。确认无电池时，电池图标会自动隐藏。详见[电源与亮度](modules/power.zh-CN.md)。

**能运行两个实例吗？** 每个 Wayland 显示会话运行一个守护进程。面板命令会连接客户端所在显示会话的实例。启动前先用 `ses stats` 检查。共用会话总线的多个显示会话仍可能争用通知和托盘服务。详见[故障排查](getting-started/troubleshooting.zh-CN.md)。

**会主动上传数据吗？** SES 没有遥测或内置更新检查。用户配置的音频服务可能在远端，启动的应用也有各自的联网行为。分享诊断信息前请读[安全与隐私](security.zh-CN.md)。

## 术语表

| 术语 | 在 SES 中的含义 |
|---|---|
| 输出（output） | 合成器公布的一个显示输出。名称以 `ses stats` 为准。 |
| 图层表面（layer surface） | 放在特定桌面图层上的绘制区域，例如普通窗口上方的顶栏。 |
| 信息中心（hub） | 点击时钟打开的面板，按可用性显示日历、媒体和通知。 |
| 控制中心（control center） | 提供设备控制、快捷操作和收纳条目的独立面板。 |
| 屏幕提示（OSD） | 音量等状态变化时短暂显示的浮层。 |
| 模块（module） | 可以配置的功能，有些模块没有顶栏入口。 |
| 后端（backend） | 在 SES 内部状态与系统服务或模拟设备之间转换数据的部分。 |
| 进程间通信（IPC）与主题（topic） | 本地进程间的通信，以及按名称查询或订阅的状态，如 `audio`。 |
