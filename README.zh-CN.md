# Serial Experiments Shell

[English](README.md) · [快速开始](#快速开始) · [截图](manual/gallery.zh-CN.md) · [配置](manual/configuration/README.zh-CN.md)

SES 是用 Rust 编写的 Linux 原生 Wayland 顶栏与桌面 Shell。你可以只显示时钟，用合成器快捷键打开独立面板，或按需启用应用启动器、媒体控制、通知、托盘和剪贴板历史。全局快捷键、显示器布局和窗口管理仍由合成器负责。

![隔离 Sway 中的 SES 启动器、通知和音量提示](assets/screenshots/desktop.png)

截图来自无头 Sway，应用与设备数据均由测试程序生成。[查看面板和十种配色](manual/gallery.zh-CN.md)。

## 快速开始

准备 Rust 1.92 或更高版本、C 链接器、pkg-config、Fontconfig、已安装的字体及 libxkbcommon、libdbus 和 libpulse 开发文件。在源码根目录运行以下命令即可检查配置并离屏绘制 PNG，全程不连接桌面。

```sh
cargo build --release --locked
export PATH="$PWD/target/release:$PATH"
ses check-config --config examples/standalone.toml
ses render hub --out hub.png
```

使用 Nix flake 时，可把前两行换成 `nix build` 和 `export PATH="$PWD/result/bin:$PATH"`。项目提供 [NixOS 和 Home Manager 模块](manual/integration/nix.zh-CN.md)。字体、可选服务和自启动详见[安装与卸载](manual/getting-started/README.zh-CN.md)。

要在当前桌面试用，请先确认 Wayland 会话支持 layer-shell，且本显示上没有其他 SES 实例。以下示例不增加顶栏，也不接管通知和托盘。让进程在前台运行。

```sh
ses daemon --read-only --config examples/standalone.toml
```

在同一会话的另一个终端设置相同的 PATH，打开音频面板、查看状态并退出 SES。 面板会临时获取键盘焦点。逐行执行时，按 Esc 返回终端再输入下一条命令。

```sh
ses open audio
ses stats
ses close
ses quit
```

## 配置顶栏

把下面的内容保存为 `bar.toml`，运行 `ses daemon --config bar.toml`。多条顶栏可能额外占用屏幕空间。点击时钟打开信息中心。修改文件会触发重载，也可以运行 `ses reload`。

```toml
[bar]
left = []
center = ["clock"]
right = []
```

接下来可试用[台式工作站](examples/configs/workstation.toml)或[笔记本](examples/configs/laptop.toml)布局。启用[完整桌面](examples/daily.toml)前请阅读[迁移指南](manual/getting-started/migration.zh-CN.md)。该配置会开启设备控制和后台服务，包括内存剪贴板历史。请保留现有锁屏器和认证代理。

## 当前状态与限制

SES 仍在开发中，界面以简体中文为主。默认主题使用不透明纯黑直角顶栏、青蓝选中色和紧凑面板。多个显示器共用 Rust 进程和 CPU 渲染器。没有图形设置中心。

- 已测试无头 Sway 和嵌套 niri。工作区、标题及剪贴板能力取决于合成器提供的协议。Hyprland 集成尚未实测。参见[能力矩阵与快捷键](manual/integration/compositors.zh-CN.md)。
- 音频使用 PulseAudio 或 PipeWire 的兼容服务。电池、背光、无线设备需要相应的系统服务或硬件。暂不支持通过 DDC/CI 调节外接显示器亮度。
- **性能**。在无头 Sway 和模拟服务下，三轮各 5 分钟的空闲 PSS 中位数为纯时钟 8.3 MiB、日用桌面 11.1 MiB。 [数据和限制](manual/performance/README.zh-CN.md)。
- 多轮真实休眠恢复、外设兼容性和长时间登录会话仍待验证。请保留可恢复的原桌面。

## 文档

| 任务 | 指南 |
|---|---|
| 安装、迁移和排障 | [入门](manual/getting-started/README.zh-CN.md) · [迁移](manual/getting-started/migration.zh-CN.md) · [故障排查](manual/getting-started/troubleshooting.zh-CN.md) |
| 配置布局 | [手册与食谱](manual/configuration/README.zh-CN.md) · [字段索引](manual/configuration/fields.md) · [主题与导出](manual/integration/themes.zh-CN.md) |
| 集成桌面会话 | [CLI 与 IPC](manual/integration/cli.zh-CN.md) · [合成器](manual/integration/compositors.zh-CN.md) · [Nix](manual/integration/nix.zh-CN.md) |
| 开发与测试 | [架构](manual/development/architecture.md) · [开发指南](manual/development/README.md) · [贡献](CONTRIBUTING.md) · [变更记录](CHANGELOG.md) |

项目所有者尚未选定许可证，请勿据此假定拥有再分发许可。参见[来源与第三方声明](manual/development/provenance.md)。
