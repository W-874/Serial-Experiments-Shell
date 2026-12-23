# 在 Linux 上安装 SES

[English](README.md) · [手册](../README.zh-CN.md) · [首次试用](tutorial.zh-CN.md) · [迁移](migration.zh-CN.md) · [故障排查](troubleshooting.zh-CN.md)

初次体验可先在源码目录里构建，离屏生成一张 PNG。这一步无需先选好 Wayland 合成器。要显示真正的顶栏或面板，需要进入 Wayland 图形会话。SES 以当前登录用户的身份运行。窗口管理、显示器布局和全局快捷键仍由合成器负责。

- **已有可执行文件和示例？** 直接[开始试用](tutorial.zh-CN.md)。
- **已启用 Nix flake？** 获取源码后跳到 [Nix](#nix)。长期安装请看 [NixOS 和 Home Manager](../integration/nix.zh-CN.md)。
- **使用常规 Linux 发行版？** 走 Cargo 构建流程。安装后也建议保留源码目录，方便使用其中的示例。

## 获取源码

本文使用 [v0.1.0](https://github.com/W-874/Serial-Experiments-Shell/releases/tag/v0.1.0)。可在发布页下载 **Source code** 压缩包，解压后进入包含 `Cargo.lock` 的目录。也可以把对应标签克隆到新目录。

```sh
git clone --branch v0.1.0 --depth 1 https://github.com/W-874/Serial-Experiments-Shell.git ses-0.1.0
cd ses-0.1.0
```

检出标签后看到 detached HEAD 属于正常现象。若要参与开发，可省略 `--branch` 和 `--depth`，把[仓库](https://github.com/W-874/Serial-Experiments-Shell)另行克隆到其他目录。手册、锁文件和示例应来自同一版本。以下命令均从源码根目录运行。依赖未缓存时，首次构建需要联网。

## Cargo

准备 **Rust 1.92 或更新版本**及 Cargo、含链接器的 C 工具链、`pkg-config`，以及 libxkbcommon、D-Bus 和 PulseAudio 客户端库的开发文件。发行版自带的 Rust 过旧时，可按 [Rust 安装指南](https://rust-lang.org/tools/install/)安装，或进入仓库提供的 `nix develop` 环境。最低 Rust 版本见[工作区清单](../../Cargo.toml)。

### 查找开发包

表内链接指向各发行版的官方软件包目录。**尚未在这四个发行版上分别实测原生安装和桌面使用。** 安装前请核对本机的发行版版本、架构和已启用的软件源。表中列出从源码构建 SES 所需的依赖。另需安装 Rust 和适用的字体。

| 软件包目录 | 编译器和 pkg-config | 开发文件 | 字体查找 |
| --- | --- | --- | --- |
| Arch Linux, x86-64 | [base-devel](https://archlinux.org/packages/core/any/base-devel/) | [libxkbcommon](https://archlinux.org/packages/extra/x86_64/libxkbcommon/) · [dbus](https://archlinux.org/packages/core/x86_64/dbus/files/) · [libpulse](https://archlinux.org/packages/extra/x86_64/libpulse/) | [fontconfig](https://archlinux.org/packages/extra/x86_64/fontconfig/) |
| Fedora | [gcc](https://packages.fedoraproject.org/pkgs/gcc/gcc/) · [pkgconf-pkg-config](https://packages.fedoraproject.org/pkgs/pkgconf/pkgconf-pkg-config/) | [libxkbcommon-devel](https://packages.fedoraproject.org/pkgs/libxkbcommon/libxkbcommon-devel/) · [dbus-devel](https://packages.fedoraproject.org/pkgs/dbus/dbus-devel/) · [pulseaudio-libs-devel](https://packages.fedoraproject.org/pkgs/pulseaudio/pulseaudio-libs-devel/) | [fontconfig](https://packages.fedoraproject.org/pkgs/fontconfig/fontconfig/) |
| Debian trixie | [build-essential](https://packages.debian.org/trixie/build-essential) · [pkg-config](https://packages.debian.org/trixie/pkg-config) | [libxkbcommon-dev](https://packages.debian.org/trixie/libxkbcommon-dev) · [libdbus-1-dev](https://packages.debian.org/trixie/libdbus-1-dev) · [libpulse-dev](https://packages.debian.org/trixie/libpulse-dev) | [fontconfig](https://packages.debian.org/trixie/fontconfig) |
| Ubuntu 24.04, amd64 | [build-essential](https://packages.ubuntu.com/noble/build-essential) · [pkg-config](https://packages.ubuntu.com/noble/pkg-config) | [libxkbcommon-dev](https://packages.ubuntu.com/noble/amd64/libxkbcommon-dev/filelist) · [libdbus-1-dev](https://packages.ubuntu.com/noble/libdbus-1-dev) · [libpulse-dev](https://packages.ubuntu.com/noble/amd64/libpulse-dev) | [fontconfig](https://packages.ubuntu.com/noble/fontconfig) |

只运行**适用于本机的查询**。以下命令只查看软件包信息。确认本机软件源提供所需的包后，再用对应的安装命令加上同一组包名，按系统要求获得安装权限。确认前请检查包管理器给出的变更清单。

**Arch Linux** 使用 [pacman](https://man.archlinux.org/man/pacman.8.en) 查询，安装时用 `pacman -S`。

```sh
pacman -Si base-devel libxkbcommon dbus libpulse fontconfig
```

**使用 DNF5 的 Fedora** 可先[查询软件包](https://dnf5.readthedocs.io/en/latest/commands/info.8.html)，安装时用 [dnf5 install](https://dnf5.readthedocs.io/en/latest/commands/install.8.html)。

```sh
dnf5 info gcc pkgconf-pkg-config libxkbcommon-devel dbus-devel pulseaudio-libs-devel fontconfig
```

**Debian 和 Ubuntu** 可用 apt-cache 查询候选版本，安装时用 `apt install`。参见 [Debian 的 apt-cache 手册](https://manpages.debian.org/trixie/apt/apt-cache.8.en.html)和 [Ubuntu 的软件包管理指南](https://documentation.ubuntu.com/server/how-to/software/package-management/)。

```sh
apt-cache policy build-essential pkg-config libxkbcommon-dev libdbus-1-dev libpulse-dev fontconfig
```

### 检查构建环境

其他发行版可按 `xkbcommon.pc`、`dbus-1.pc`、`libpulse.pc` 和 `fc-match` 查找提供这些文件或命令的包。构建前确认能看到三个库的版本号。如果缺少某个库，即使对应服务已在运行，也要检查目标架构和开发文件。

```sh
rustc --version
cargo --version
cc --version
pkg-config --modversion xkbcommon dbus-1 libpulse
```

### 在源码目录中构建和运行

```sh
cargo build --release --locked
export PATH="$PWD/target/release:$PATH"
ses --version
ses check-config --config examples/standalone.toml
```

应看到 `ses 0.1.0` 和 `OK examples/standalone.toml`。上述命令使用 Cargo 的默认构建目录。更改过该目录时请调整路径。`export` 只影响当前终端。试用时请在第二个终端也进入源码根目录，重复该行。若版本不对，用 `command -v ses` 核对路径。

## Nix

启用 `nix-command` 和 `flakes` 后，可用 [nix run](https://nix.dev/manual/nix/latest/command-ref/new-cli/nix3-run) 执行一次检查，或用 [nix build](https://nix.dev/manual/nix/latest/command-ref/new-cli/nix3-build) 生成可反复使用的 `result` 链接。先确认源码目录中这个名称未被占用。

```sh
nix run . -- check-config --config examples/standalone.toml
nix build .#default
export PATH="$PWD/result/bin:$PATH"
ses --version
```

[Flake](../../flake.nix) 提供构建工具链和库，并声明了 `x86_64-linux` 和 `aarch64-linux` 两种输出。Nix 路径的验证范围包括 x86-64 Linux 上的包构建与模块检查。尚未验证 AArch64 实机和完整的 NixOS 登录环境切换。包中只安装可执行文件。试用的每个终端都要重复执行 `export`，使用期间请保留该链接。不要单独复制 Nix store 中的可执行文件到另一台机器上运行。

## 运行环境

使用动态链接的 Cargo 构建时，即使关闭对应模块，仍需要兼容的 libxkbcommon、libdbus 和 libpulse 共享库。纯时钟顶栏可以在没有音频服务或系统总线的环境中运行。按需准备服务即可。

| 用途 | 所需条件 |
| --- | --- |
| 离屏绘图与界面文字 | Fontconfig 的 `fc-match` 和已安装的字体，也可在主题中指定字体文件的绝对路径。SES 不附带字体。 |
| 顶栏和面板 | 合成器提供 `wl_compositor`、`wl_shm`、`zwlr_layer_shell_v1` 和可用输出。请在图形会话内运行，沿用会话中的 `WAYLAND_DISPLAY` 和绝对路径 `XDG_RUNTIME_DIR`。纯 X11 环境无法运行 SES 守护进程。 |
| 工作区、窗口标题、缩放和输入法 | 见[合成器与协议矩阵](../integration/compositors.zh-CN.md)。仅有 layer-shell 无法保证这些功能可用。 |
| 声音和麦克风 | PulseAudio 或兼容服务，例如 PipeWire 提供的 Pulse 服务。 |
| 电池、电源模式和内屏亮度 | 按需准备 UPower、电源模式服务、Linux 背光设备和写入背光所需的 logind。外接显示器的 DDC/CI 调节由其他工具负责。 |
| Wi-Fi 和蓝牙 | 系统总线上的 NetworkManager 和 BlueZ、相应硬件、权限，以及受保护操作所需的认证代理。 |
| 媒体、通知、托盘和 D-Bus 应用激活 | 会话总线。媒体还需要支持 MPRIS 的播放器。启用后台功能前请检查[服务冲突](migration.zh-CN.md)。 |
| 剪贴板历史 | 显式启用、具名 Wayland 显示，以及 ext 或 wlr 数据控制协议。 |
| 会话操作与锁屏 | logind、会话权限，以及能处理锁定请求的可信外部锁屏器。请保持锁屏器运行。 |

检查以下默认字体族实际匹配到的字体。面板文字以简体中文为主，替代字体可能缺少汉字或图标。可以给 `render` 或 `daemon` 加上 `--no-icons`，使用文字标签。

```sh
fc-match 'JetBrains Mono'
fc-match 'Noto Sans CJK SC'
fc-match 'JetBrainsMono Nerd Font'
```

配置检查不加载字体。更改登录启动项前，请先[离屏预览并试用](tutorial.zh-CN.md)。

## 长期安装

**用 Cargo 为单个用户安装。** 先检查是否已有安装。进入可信的源码目录，用 [cargo install](https://doc.rust-lang.org/cargo/commands/cargo-install.html) 构建并安装本地包。建议新开终端操作，避免优先使用试用时的 PATH。

```sh
cargo install --locked --path .
command -v ses
ses --version
```

按需把安装根目录下的 `bin` 加入登录环境的 PATH。通常是 `$HOME/.cargo/bin`。用普通用户身份运行 SES。

**NixOS 或 Home Manager。** 系统级安装导入 `ses.nixosModules.default`，个人安装导入 `ses.homeManagerModules.default`。设置 `programs.ses.enable` 为 true。NixOS 模块支持只安装程序包，Home Manager 还会管理用户配置文件。两者默认都不开启自启动。激活前请参考[经过求值的 Nix 示例](../integration/nix.zh-CN.md)。其他发行版需要系统级安装时，可按本发行版规范打包 Cargo 构建结果并声明运行时依赖。SES 无需以 root 身份运行系统级守护进程。

## 配置与自启动

手动配置时，先检查 `${XDG_CONFIG_HOME:-$HOME/.config}/ses/config.toml` 是否已有文件或受托管的链接。若路径未被占用，可创建父目录，把试用过的 TOML 复制到这里。受托管的文件请继续通过原工具维护。运行 `ses check-config` 并核对 `OK` 后的路径。默认文件缺失时，使用内置默认值也可能返回 `OK`。系统默认文件和显式路径的规则见[配置查找顺序](../configuration/README.zh-CN.md)。

**先退出试用实例**，再选一种启动方式。可以让合成器直接启动 `ses daemon`，必要时使用可执行文件的绝对路径。该进程在前台运行，无需 systemd 单元。参见[合成器示例](../integration/compositors.zh-CN.md)。使用 Nix 模块时也可选择 `programs.ses.systemd.enable`。

通过 Cargo 手动安装的用户可选用下方用户单元。它假设 Cargo 安装在常用路径，`systemd-run` 的位置与示例一致，且会话会启动 `graphical-session.target` 并将 `WAYLAND_DISPLAY` 传入用户管理器。先用 `command -v ses` 和 `command -v systemd-run` 核对路径。托管模式通过临时用户服务启动应用。启用前请检查[启动器要求](troubleshooting.zh-CN.md)。只有在该路径由自己管理且没有其他单元负责 SES 时，才将以下内容保存为 `~/.config/systemd/user/ses.service`。

```ini
[Unit]
Description=Serial Experiments Shell
After=graphical-session-pre.target
PartOf=graphical-session.target
ConditionEnvironment=WAYLAND_DISPLAY

[Service]
Type=exec
KillMode=control-group
Environment=SES_SYSTEMD_RUN=/usr/bin/systemd-run
ExecStart=%h/.cargo/bin/ses daemon
ExecReload=%h/.cargo/bin/ses reload
Restart=on-failure
RestartSec=3s

[Install]
WantedBy=graphical-session.target
```

以下命令仅用于上述手动创建的单元。检查所选配置后再操作。启用后 SES 会立即启动，以后也会随图形会话目标启动。

```sh
systemctl --user daemon-reload
systemctl --user enable --now ses.service
systemctl --user status ses.service
ses stats
```

若单元被跳过或显示不对，请先[检查会话环境](troubleshooting.zh-CN.md)再重试。同一账号同时使用多个独立显示时，建议由各自的合成器启动前台进程。

## 更新与回退

1. 记录 `command -v ses`、`ses --version` 的输出、启动命令和配置路径。将可用的 TOML 和引用的资源备份到私人目录。保留旧源码目录或 Nix 代际。阅读[变更记录](../../CHANGELOG.zh-CN.md)和[发布说明](https://github.com/W-874/Serial-Experiments-Shell/releases)。
2. 在**新目录**获取目标标签，沿用原方式构建。使用新可执行文件的完整路径运行 `--version`，再用 `check-config --config` 检查旧配置的副本。保持资源的相对位置不变。修复校验错误后再切换。
3. 只停止自己启动的实例。前台进程用 `ses quit`，上述单元用 `systemctl --user stop ses.service`。以[只读模式](tutorial.zh-CN.md)试用新版本。修改启动项前先退出试用实例。
4. 直接从源码目录运行时，让守护进程和 CLI 都指向新构建。使用 Cargo 时，在新目录执行本地安装。使用 Nix 时，按 [Nix 指南](../integration/nix.zh-CN.md)更新固定的输入并构建新配置。沿用原启动方式重启，核对 CLI 路径、版本和 `ses stats`。仅重载配置无法替换正在运行的程序。
5. **需要回退时**，先停止新实例，恢复原配置和启动路径，再启动旧版本。Cargo 降级可先[卸载](https://doc.rust-lang.org/cargo/commands/cargo-uninstall.html)新安装，再从保留的旧标签目录执行本地安装。使用 Nix 时恢复上一代及锁文件。再次检查顶栏、面板和原有桌面服务。

## 卸载

- 只清理自己添加的 SES 启动项和快捷键，退出前台进程。若手动创建了用户单元，运行 `systemctl --user disable --now ses.service`，移除该单元文件，然后运行 `systemctl --user daemon-reload`。
- Cargo 安装请在同一安装根目录下使用 `cargo uninstall ses`。临时构建可移除 PATH 中的对应项，再清理专用源码目录或 Nix 的 `result` 链接。NixOS、Home Manager 或发行版软件包请通过原管理工具撤销安装。
- 保留或归档配置，并单独检查 `${XDG_STATE_HOME:-$HOME/.local/state}/ses/launcher.json`。关闭启动器历史后，磁盘上仍会保留旧记录。SES 的通知和剪贴板历史会在退出时消失。
- [恢复原桌面](migration.zh-CN.md)，确认一切正常后再处理备份。
