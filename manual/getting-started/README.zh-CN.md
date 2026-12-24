# 在 Linux 上安装 SES

[English](README.md) · [手册首页](../README.zh-CN.md) · [快速开始](tutorial.zh-CN.md) · [NixOS 与 Home Manager](../integration/nix.zh-CN.md) · [自启动](autostart.zh-CN.md)

如果终端已经能找到 `ses` 命令，直接看[快速开始](tutorial.zh-CN.md)。SES 需要支持 layer-shell 的 Wayland 合成器，例如 niri 或 Sway。用登录桌面的普通用户启动即可。纯 X11 会话无法显示顶栏。

下面的 [Nix](#nix) 和 [Cargo](#cargo) 命令安装支持第二版配置和 Nix 预设的开发分支。要安装正式版，请看 [v0.1.0 安装指南](https://github.com/W-874/Serial-Experiments-Shell/blob/v0.1.0/manual/getting-started/README.zh-CN.md)。

面板文字以简体中文为主。首次启动前，建议先装好[中文字体](#字体)。运行 `fc-match 'Noto Sans CJK SC'` 可以查看系统实际选用的字体。

## Nix

开启 `nix-command` 和 `flakes` 后，[nix run](https://nix.dev/manual/nix/latest/command-ref/new-cli/nix3-run) 会获取源码，按需构建并启动 SES。

```sh
nix run github:W-874/Serial-Experiments-Shell/feat/m6-3-desktop-usability -- daemon
```

如果还想在这个终端里反复用 `ses` 命令，可以改用临时 Shell。

```sh
nix shell github:W-874/Serial-Experiments-Shell/feat/m6-3-desktop-usability
ses daemon
```

另开终端运行 `nix run github:W-874/Serial-Experiments-Shell/feat/m6-3-desktop-usability -- quit` 即可退出 SES。长期使用建议通过 [NixOS 或 Home Manager 模块](../integration/nix.zh-CN.md)安装。flake 提供 `x86_64-linux` 和 `aarch64-linux` 两个平台的软件包，[字体](#字体)需要另行安装。

如果已经下载了源码，也可以在仓库根目录[构建本地包](https://nix.dev/manual/nix/latest/command-ref/new-cli/nix3-build)，通过 `result` 链接运行。

```sh
nix build
./result/bin/ses daemon
```

## Cargo

需要 Git、1.92 或更高版本的 [Rust 和 Cargo](https://rust-lang.org/tools/install/)、C 编译器和链接器、`pkg-config`，以及 libxkbcommon、D-Bus、libpulse 的开发文件。装好[构建依赖](#构建依赖)后运行

```sh
cargo install --locked --git https://github.com/W-874/Serial-Experiments-Shell --branch feat/m6-3-desktop-usability ses
ses daemon
```

[Cargo](https://doc.rust-lang.org/cargo/commands/cargo-install.html) 通常会把 `ses` 装到 `~/.cargo/bin`。如果提示找不到命令，可以先用 `~/.cargo/bin/ses daemon` 启动，再把这个目录加到登录环境的 PATH。合成器和交互式终端里的 PATH 可能不同。

### 构建依赖

下面按发行版列出软件包名称。安装依赖需要管理员权限，命令假定已经装好 Rust 和 Git。包名来自各发行版的软件包目录，不同版本可能有出入。这四种发行版的原生桌面安装尚未逐一实测。

**Arch Linux**

```sh
sudo pacman -S --needed base-devel libxkbcommon dbus libpulse fontconfig
```

**使用 DNF5 的 Fedora**

```sh
sudo dnf5 install gcc pkgconf-pkg-config libxkbcommon-devel dbus-devel pulseaudio-libs-devel fontconfig
```

**Debian 和 Ubuntu**

```sh
sudo apt install build-essential pkg-config libxkbcommon-dev libdbus-1-dev libpulse-dev fontconfig
```

| 软件包目录 | 构建工具 | 开发文件 | 字体查找 |
| --- | --- | --- | --- |
| Arch Linux, x86-64 | [base-devel](https://archlinux.org/packages/core/any/base-devel/) | [libxkbcommon](https://archlinux.org/packages/extra/x86_64/libxkbcommon/) · [dbus](https://archlinux.org/packages/core/x86_64/dbus/files/) · [libpulse](https://archlinux.org/packages/extra/x86_64/libpulse/) | [fontconfig](https://archlinux.org/packages/extra/x86_64/fontconfig/) |
| Fedora | [gcc](https://packages.fedoraproject.org/pkgs/gcc/gcc/) · [pkgconf-pkg-config](https://packages.fedoraproject.org/pkgs/pkgconf/pkgconf-pkg-config/) | [libxkbcommon-devel](https://packages.fedoraproject.org/pkgs/libxkbcommon/libxkbcommon-devel/) · [dbus-devel](https://packages.fedoraproject.org/pkgs/dbus/dbus-devel/) · [pulseaudio-libs-devel](https://packages.fedoraproject.org/pkgs/pulseaudio/pulseaudio-libs-devel/) | [fontconfig](https://packages.fedoraproject.org/pkgs/fontconfig/fontconfig/) |
| Debian trixie | [build-essential](https://packages.debian.org/trixie/build-essential) · [pkg-config](https://packages.debian.org/trixie/pkg-config) | [libxkbcommon-dev](https://packages.debian.org/trixie/libxkbcommon-dev) · [libdbus-1-dev](https://packages.debian.org/trixie/libdbus-1-dev) · [libpulse-dev](https://packages.debian.org/trixie/libpulse-dev) | [fontconfig](https://packages.debian.org/trixie/fontconfig) |
| Ubuntu 24.04, amd64 | [build-essential](https://packages.ubuntu.com/noble/build-essential) · [pkg-config](https://packages.ubuntu.com/noble/pkg-config) | [libxkbcommon-dev](https://packages.ubuntu.com/noble/amd64/libxkbcommon-dev/filelist) · [libdbus-1-dev](https://packages.ubuntu.com/noble/libdbus-1-dev) · [libpulse-dev](https://packages.ubuntu.com/noble/amd64/libpulse-dev) | [fontconfig](https://packages.ubuntu.com/noble/fontconfig) |

其他发行版可按文件名搜索 `xkbcommon.pc`、`dbus-1.pc` 和 `libpulse.pc`。如果 Cargo 找不到库，可以运行 `pkg-config --modversion xkbcommon dbus-1 libpulse` 看缺哪一项。程序运行时仍需要对应的动态库，即使相关模块已经关闭。

### 从本地源码构建

用 Git 克隆当前分支。已经下载对应源码的话，直接进入含 `Cargo.lock` 的目录。

```sh
git clone --branch feat/m6-3-desktop-usability --depth 1 https://github.com/W-874/Serial-Experiments-Shell.git
cd Serial-Experiments-Shell
```

只想在本地运行，可以直接使用构建出的程序。也可以用 `nix develop` 准备编译器和所需的库。

```sh
cargo build --release --locked
./target/release/ses daemon
```

要安装这份源码，在仓库根目录运行 `cargo install --locked --path .`。

## 字体

SES 通过 Fontconfig 的 `fc-match` 查找字体。软件包不含字体，默认使用 JetBrains Mono、Noto Sans CJK SC 和 JetBrainsMono Nerd Font，分别显示正文、中日韩文字和图标。面板文字目前以简体中文为主。如果中文显示为方框或图标变成字母，可以[更换字体或指定字体文件路径](../integration/themes.zh-CN.md)。

## 桌面服务

只显示时钟时，有可用的 Wayland 会话和字体就够了。其他服务按需安装。

| 功能 | 运行条件 |
| --- | --- |
| [顶栏](../modules/bar.zh-CN.md) | 可用的显示器、`wl_compositor`、`wl_shm` 和 `zwlr_layer_shell_v1`。工作区、窗口标题、分数缩放和输入法各自依赖[相应协议](../integration/compositors.zh-CN.md)。 |
| [音频](../modules/audio.zh-CN.md) | PulseAudio，或开启 Pulse 兼容服务的 PipeWire |
| [电池和亮度](../modules/power.zh-CN.md) | UPower 提供电量，Linux 背光设备提供亮度，调节亮度需要 logind。电源模式由单独的服务提供。 |
| [Wi-Fi 与蓝牙](../modules/radios.zh-CN.md) | 系统总线上的 NetworkManager、BlueZ，以及受保护操作需要的认证方式 |
| [媒体](../modules/media.zh-CN.md)、[通知](../modules/notifications.zh-CN.md)、[系统托盘](../modules/tray.zh-CN.md)和通过 D-Bus 启动应用 | 会话总线。媒体控制还需要支持 MPRIS 的播放器。 |
| [剪贴板历史](../modules/clipboard.zh-CN.md) | 有名称的 Wayland 显示连接，以及 ext 或 wlr 数据控制协议 |
| [锁屏和电源菜单](../modules/session.zh-CN.md) | logind、相应操作权限，以及能响应锁屏请求的外部锁屏器 |

## 更新与卸载

升级前先备份旧配置。新版仍能读取第一版配置。手写 TOML 的用户可以用新版命令生成一份第二版配置，和原文件对照。请在没有 `ses-v2.toml` 的目录里运行以下命令。

```sh
ses config migrate --config ~/.config/ses/config.toml > ses-v2.toml
ses check-config --config ses-v2.toml
```

核对布局、图片路径和后台服务后再替换原文件。文件由 [Home Manager](../integration/nix.zh-CN.md) 管理时，请在 Nix 配置中修改。升级后重启 SES，让命令行和后台使用同一版本。回退时恢复原来的程序和配置，或切回上一代 Nix 配置。

卸载时，先[取消自启动](autostart.zh-CN.md)并退出 SES。通过 Cargo 安装的用户，在相同的安装环境中运行 `cargo uninstall ses`。使用 NixOS 或 Home Manager 时，删除模块配置后重新应用。只在源码目录运行过的话，移除临时 PATH 设置和构建链接即可。

以后可能还会用到的配置文件可以保留。应用启动记录默认在 `~/.local/state/ses/launcher.json`，设置了 `XDG_STATE_HOME` 时则在对应目录下。退出 SES 后，剪贴板和通知历史随之清空。
