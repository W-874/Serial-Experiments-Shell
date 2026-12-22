# Serial Experiments Shell

[当前文档](docs/README.md) · [交付报告](docs/next/DELIVERY.md) · [代码复审](docs/next/REVIEW.md) · [复验方法](docs/next/PROGRESS.md#复验本版) · [合成器适配](docs/next/COMPOSITOR.md) · [模块开发](docs/next/MODULES.md)

SES 是面向 Wayland 的模块化桌面 Shell。默认顶栏高 26 个逻辑像素，点击时钟打开信息中心。通知和电源模式需显式启用。音量、亮度和无线设备可直接操作，也可把入口移到控制中心。单独的面板可以与 niri、DMS 等现有桌面组件共用。

![SES 独立会话，启动器、托盘、合成通知和音量提示](docs/screenshots/native/daily-desktop.png)

上图来自隔离 Wayland 会话，使用合成应用与设备。另见 [X280 实际电池读数](docs/screenshots/native/x280-battery-120.png)、[真实 mpv 播放器](docs/screenshots/native/mpv-playing.png)和[真实 Fcitx5 中文输入](docs/screenshots/native/fcitx-candidates.png)。所有截图都来自程序运行或离屏绘制。

[使用手册](docs/USAGE.md) · [NixOS / Home Manager](docs/phase3/NIX.md) · [M2/M3 验收](docs/phase2/VALIDATION.md) · [硬件报告](docs/phase2/X280.md) · [范围和限制](docs/phase2/KNOWN_ISSUES.md) · [开发交接](docs/phase2/PROGRESS.md)

## 保留现有桌面试用

在仓库根目录构建。先用只读模式，保持原有顶栏、输入法、通知、托盘、壁纸和剪贴板服务不变。前台进程默认不显示任何图层，直到打开面板。

```sh
nix build
./result/bin/ses daemon --read-only --config examples/standalone.toml
```

在同一 Wayland 会话的另一个终端按需执行。`quit` 结束本显示上的 SES，清理控制套接字，不结束桌面会话。

```sh
./result/bin/ses open battery
./result/bin/ses open audio
./result/bin/ses toggle hub
./result/bin/ses get brightness --json
./result/bin/ses stats
./result/bin/ses close
./result/bin/ses quit
```

去掉 `--read-only` 后，使用真实设备和播放器的控制按钮。只想用播放器，可运行 `./result/bin/ses daemon --config examples/media.toml`，然后 `./result/bin/ses open media`。换模式前先退出当前 SES 实例，保留已有 DMS 时建议继续用无顶栏示例。

## 配色与日用迁移

[十套实际渲染图](docs/next/GALLERY.md) · [配色、静态导出及应用模板](docs/next/THEMES.md) · [日用功能和迁移顺序](docs/next/DAILY.md)

```sh
ses theme list
ses theme export --preset tokyo-night-moon --format css
ses theme export --config examples/daily.toml --template examples/themes/foot.ini.tmpl
```

## 独立运行

`./result/bin/ses daemon` 按 XDG 顺序读取一份配置，未找到时用内置值。默认使用真实服务。没有对应服务的模块会显示缺失状态或隐藏。非 niri 合成器无工作区和窗口标题时，其他功能仍可用。

下面的[日用配置](examples/daily.toml)供准备独立使用 SES 的会话参考。它启用顶栏、纯色背景、启动器、OSD、托盘、通知、**内存剪贴板历史**、电源模式和真实控制。会话里已有通知服务时 SES 不抢占。示例沿用系统 Wi-Fi 代理。选择[蓝牙配对](docs/USAGE.md#蓝牙配对与连接)后，SES 临时处理本次认证。会话锁定依赖已有的[可信锁屏器](docs/phase3/SESSION.md)。

```sh
./result/bin/ses check-config --config examples/daily.toml
./result/bin/ses daemon --config examples/daily.toml
```

- 用 [Home Manager](docs/phase3/NIX.md) 的 `programs.ses.settings` 声明模块、输出、字体、素材及外部程序。SES 使用生成的 TOML，支持自动重载与 `ses reload`。无图形设置窗口。
- [壁纸、OSD 与 niri 硬件键](docs/phase3/DISPLAY.md) · [启动器与输入法](docs/phase3/LAUNCHER.md) · [剪贴板](docs/phase3/CLIPBOARD.md) · [通知](docs/phase3/NOTIFICATIONS.md) · [托盘](docs/phase3/TRAY.md) · [会话](docs/phase3/SESSION.md)
- [原布局](examples/full.toml) · [精简顶栏](examples/compact.toml) · [分屏布局](examples/multi-output.toml) · [只读顶栏](examples/read-only.toml) · [附近分享离线示例](examples/nearby.toml)
- 安装产物只有 `bin/ses`。字体、图标文件、壁纸和封面由用户提供。默认查找 JetBrains Mono、Noto Sans CJK SC 和 JetBrainsMono Nerd Font。可以改用其他字体族或绝对路径，缺少图标时退回简短文字。详见[字体与素材](docs/USAGE.md#系统字体和素材)。

## 模拟与离屏预览

要在 Wayland 上操作固定样本，运行 `./result/bin/ses daemon --mock --fixed-time --config examples/full.toml`。它会增加一条顶栏。设备、播放器和会话动作都使用模拟后端，不执行真实系统动作。不要在演示中输入真实口令。以下命令完全不连接桌面。

```sh
mkdir -p renders
nix run . -- render hub --out renders/hub.png
nix run . -- render review --out renders/review
nix run . -- render all --out renders/panels
```

在仓库根目录执行，以便附近分享示例能读取 `fixtures/nearby.json`。预览使用 2026-12-21 02:41，六行月历单独使用 2026-11-01。[六页原稿对照](docs/VALIDATION.md)保留了第一阶段的视觉基线。

## 开发与测试

```sh
nix develop .#test
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo build --locked --examples --bin ses
bash scripts/with-test-fonts.sh cargo test --locked --workspace
cargo build --release --locked
bash scripts/with-test-fonts.sh bash scripts/test-native.sh target/release/ses renders/private
```

非 Nix 环境需要 Linux、Rust 1.92 或更高版本、C 链接器、pkg-config、libxkbcommon、libdbus 和 libpulse 开发文件。测试环境提供一次性 Sway、嵌套 niri、D-Bus 和其他测试工具。精确像素检查核对本机已有字体，不下载字体。完整命令见[验收报告](docs/phase2/VALIDATION.md)。

[设计规范](DESIGN.md) · [渲染和组件](docs/ENGINEERING.md) · [系统服务架构](docs/phase2/ARCHITECTURE.md) · [既有性能记录与暂停范围](docs/phase2/PERFORMANCE.md) · [来源与许可证](docs/SOURCES.md) · [依赖清单](docs/DEPENDENCIES.md)

项目的发行许可证尚未确定。
