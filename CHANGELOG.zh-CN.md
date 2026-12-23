# 更新日志

[English](CHANGELOG.md) · [版本与发布策略](manual/release.zh-CN.md) · [手册首页](manual/README.zh-CN.md) · [项目源码](README.zh-CN.md)

本文件记录 Serial Experiments Shell（SES）所有对用户可见的重要变更。SES 采用语义化版本号，`0.x` 阶段的兼容性约定见[版本与发布策略](manual/release.zh-CN.md)。

## [0.1.0] - 2026-12-23

Serial Experiments Shell 首个公开源码版本。

### 新增

- **模块化 Wayland 顶栏与面板**：单前台 Rust 进程配合 CPU 渲染器，提供可配置顶栏、信息中心（时钟、日历、媒体、通知）、控制中心、应用启动器、音频与麦克风、亮度/电池/电源模式、Wi-Fi、蓝牙、会话电源菜单、系统托盘、OSD 浮层及壁纸图层。
- **声明式 TOML 配置与热重载**：覆盖顶栏槽位、逐屏覆盖、模块开关、只读保护、隐私过滤和主题设置的 108 条配置路径，附带 14 份可运行配置示例，并支持配置热重载。
- **CLI 与本地 IPC**：提供 `ses daemon`、`ses open`/`close`/`toggle`、`ses reload`、`ses quit`、`ses stats`、`ses get`/`subscribe`、硬件按键 `ses key`、离线 `ses check-config`、`ses render` 预览、`ses theme` 检查/导出以及 `ses --version`。
- **合成器支持**：支持通用 Wayland 协议（`wlr-layer-shell`、`ext-workspace`、foreign toplevel、`wlr-data-control`），并内置可选的 niri IPC 适配器，支持自动降级、延迟输出名和多屏热插拔同步。
- **配色方案与外部导出**：内置十套调色板（`ses`、Material 3、四套 Catppuccin 与四套 Tokyo Night），支持对比度校验、语义色覆盖及 JSON/CSS/模板导出（`ses theme export`、`ses theme licenses`）。
- **Nix flake 与模块**：提供可复现的 Nix 包、NixOS 与 Home Manager 模块（`programs.ses`）、主题导出辅助函数（`lib.exportTheme`），以及位于 `examples/nix/` 下的六份经求值验证的使用示例。
- **许可证与文档体系**：源码、文档和 Nix 元数据统一采用 **GPL-3.0-or-later**，补充第三方声明、`manual/` 下的中英双语手册以及带安全校验的单源 GitHub Wiki 生成工具。

### 0.1.0 已包含的可靠性与效率改进

- 按需服务生命周期：禁用模块保持静默，最后一个消费者退出后释放相应订阅。
- 在 systemd 用户服务下启动应用时创建独立的瞬态单元（需要 systemd 254+），同时保留原有 D-Bus 激活路径。
- 搜索、输入法光标定位、悬浮提示和通知换行统一采用文本整形测量；敏感文本不进入共享标签缓存。
- 指针在同一控件内移动时复用命中目标；壁纸场景未变化时跳过重绘；文本、字形和应用图标缓存均为有界缓存并支持分批淘汰。
- 改进重复定时取消后的服务恢复，区分蓝牙服务发现中与已确认连接状态，显式重载可识别原地覆盖的壁纸文件，仅含正文的通知弹窗紧凑排版。
- 通知、剪贴板历史、托盘、OSD、壁纸和电源模式默认关闭；剪贴板历史仅存于内存并支持敏感内容过滤。

### 已知限制

- 界面文字目前以简体中文为主。
- 自动化测试覆盖 x86-64 Linux 上的无头 Sway、嵌套 niri 与模拟服务；Hyprland、River、AArch64 实机、真实物理休眠恢复、多样化无线/蓝牙外设互操作以及长时间完整替换日用桌面仍待实机验证。
- 暂不支持通过 DDC/CI 调节外接显示器亮度。
- 外部锁屏器与认证代理仍由用户自行配置和维护。
