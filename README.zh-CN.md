# Serial Experiments Shell

[English](README.md) · [中文 Wiki](https://github.com/W-874/Serial-Experiments-Shell/wiki/Home-zh-CN) · [快速开始](#快速开始) · [截图](manual/gallery.zh-CN.md) · [配置](manual/configuration/README.zh-CN.md) · [发布版本](https://github.com/W-874/Serial-Experiments-Shell/releases)

Serial Experiments Shell（SES）是用 Rust 编写的 Linux 原生模块化 Wayland 顶栏与桌面 Shell。你可以只显示一个顶栏时钟，用合成器快捷键按需唤出独立面板，也可以逐步启用应用启动器、媒体控制、通知、系统托盘、壁纸、OSD 和内存剪贴板历史。窗口管理、显示器布局和全局快捷键始终交由合成器负责。

![隔离 Sway 中的 SES 启动器、通知和音量提示](assets/screenshots/desktop.png)

截图来自无头 Sway，应用与设备数据均由测试程序生成。[查看全部面板和十套调色板](manual/gallery.zh-CN.md)。图标、字体与标志署名详见 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)。

## 设计与定位

- **模块化与按需运行**：通过 TOML 或 Nix 自由组合纯时钟顶栏、无顶栏面板或完整桌面。禁用模块不产生后台活动，系统服务订阅跟随已启用功能与活跃消费者。
- **单前台进程**：多个显示器共用同一个 Rust 进程和 CPU 渲染器，统一处理顶栏、面板、浮层与本地 IPC。项目不提供图形设置中心。
- **合成器无关核心**：通用 Wayland layer-shell 及桌面协议可跨合成器运行，检测到 niri 时可选接入 niri IPC。窗口规则、快捷键和屏幕排列仍留在合成器中配置。
- **声明式与可脚本化**：支持 TOML 热重载、NixOS 与 Home Manager 模块，以及用于控制面板、状态查询和硬件按键的 `ses` 命令行接口。

## 快速开始

准备 Rust 1.92 或更高版本、Cargo、C 链接器、`pkg-config`、Fontconfig、已安装的字体，以及 `libxkbcommon`、`libdbus` 和 `libpulse` 开发文件。在源码根目录执行以下命令即可构建、检查示例配置并离线渲染 PNG，全程不连接当前桌面：

```sh
cargo build --release --locked
export PATH="$PWD/target/release:$PATH"
ses --version
ses check-config --config examples/standalone.toml
ses render hub --out hub.png
```

使用 Nix flake 时，可将前两行替换为 `nix build` 与 `export PATH="$PWD/result/bin:$PATH"`。可直接求值的 NixOS 和 Home Manager 示例位于 [examples/nix](examples/nix/)，用法见 [Nix 集成指南](manual/integration/nix.zh-CN.md)。字体、可选系统服务与启动方式详见[安装与卸载](manual/getting-started/README.zh-CN.md)。

如需在当前桌面安全试用，请确认 Wayland 会话支持 layer-shell，且同一显示上没有其他 SES 实例。以下独立示例不显示顶栏，也不接管通知和托盘。请让进程保持在前台运行：

```sh
ses daemon --read-only --config examples/standalone.toml
```

在同一会话的另一个终端中设置相同的 `PATH` 并打开面板、查看状态，最后干净退出。面板打开后会请求键盘焦点；逐行输入命令时，按 `Esc` 将焦点归还终端再继续：

```sh
ses open audio
ses stats
ses close
ses quit
```

## 最小顶栏配置

将以下内容保存为 `bar.toml`，然后运行 `ses daemon --config bar.toml`。与现有顶栏同时运行可能会额外占用顶部屏幕空间。点击时钟可打开信息中心。直接修改配置文件会自动热重载，也可执行 `ses reload`。

```toml
[bar]
left = []
center = ["clock"]
right = []
```

接下来可以尝试[台式工作站](examples/configs/workstation.toml)或[笔记本](examples/configs/laptop.toml)布局，或按[初次使用教程](manual/getting-started/tutorial.zh-CN.md)逐步体验。启用[日用桌面](examples/daily.toml)前，请先阅读[迁移指南](manual/getting-started/migration.zh-CN.md)与[安全与隐私说明](manual/security.zh-CN.md)——该配置会开启可写设备控制、通知、托盘与内存剪贴板历史。请继续保留外部锁屏器和认证代理。

## 当前状态、性能与已知限制

SES **v0.1.0** 是首个公开源码版本。界面文字以简体中文为主，TOML 键名、CLI 命令和两版手册均保留准确英文标识。默认外观采用不透明纯黑直角顶栏、青蓝选中色和紧凑面板。

- **合成器支持**：自动化测试已覆盖无头 Sway 与嵌套 niri。工作区、窗口标题与剪贴板能力取决于合成器暴露的协议。Hyprland 与 River 尚未实测。详见[协议矩阵与快捷键](manual/integration/compositors.zh-CN.md)。
- **硬件与系统服务**：音频依赖 PulseAudio 或 PipeWire 兼容服务；电池、背光、Wi-Fi、蓝牙和电源模式分别依赖对应硬件与系统服务（UPower、logind、NetworkManager、BlueZ、`power-profiles-daemon`）。暂不支持通过 DDC/CI 调节外接显示器亮度。
- **限定范围的性能数据**：在无头 Sway 与模拟服务下（每组三轮、每轮 5 分钟），纯时钟顶栏空闲 PSS 中位数为 8.3 MiB，日用桌面布局为 11.1 MiB。详见[测量方法、环境与局限](manual/performance/README.zh-CN.md)；实际开销受硬件、输出数量、字体与壁纸影响。
- **尚未验证的场景**：真实物理休眠与恢复、多样化蓝牙/Wi-Fi 实机外设互操作、AArch64 实机以及长时间完整替换现有日用桌面仍需实机验证。请保留可随时回退的原桌面环境。

## 文档索引

完整的双语手册维护在 `manual/` 目录，并同步发布至 [GitHub Wiki（中文首页）](https://github.com/W-874/Serial-Experiments-Shell/wiki/Home-zh-CN)（[English Wiki](https://github.com/W-874/Serial-Experiments-Shell/wiki)）。

| 目标 | 指南 |
|---|---|
| 了解 SES 并安全开始 | [手册首页](manual/README.zh-CN.md) · [概览与常见问题](manual/overview.zh-CN.md) · [安装与卸载](manual/getting-started/README.zh-CN.md) · [初次使用](manual/getting-started/tutorial.zh-CN.md) |
| 迁移与问题排查 | [迁移指南](manual/getting-started/migration.zh-CN.md) · [故障排查](manual/getting-started/troubleshooting.zh-CN.md) · [安全与隐私](manual/security.zh-CN.md) |
| 配置布局、模块与主题 | [配置指南](manual/configuration/README.zh-CN.md) · [全部 108 个字段](manual/configuration/fields.zh-CN.md) · [模块索引](manual/modules/README.zh-CN.md) · [外观与导出](manual/integration/themes.zh-CN.md) |
| 集成桌面会话 | [CLI 与 IPC](manual/integration/cli.zh-CN.md) · [合成器](manual/integration/compositors.zh-CN.md) · [NixOS 与 Home Manager](manual/integration/nix.zh-CN.md) |
| 开发、发布与贡献 | [开发指南](manual/development/README.zh-CN.md) · [架构说明](manual/development/architecture.zh-CN.md) · [Wiki 维护](manual/wiki.zh-CN.md) · [版本与发布](manual/release.zh-CN.md) · [更新日志](CHANGELOG.zh-CN.md) · [参与贡献](CONTRIBUTING.zh-CN.md) |

## 许可证与第三方声明

SES 自有源码与文档采用 **GNU 通用公共许可证第 3 版或任何后续版本**（[GPL-3.0-or-later](LICENSE)）。工作区 crate 保持 `publish = false`。第三方调色板、图标字形、字体与参考项目保留各自条款，详见 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) 与[源码、素材与第三方授权](manual/development/provenance.zh-CN.md)。
