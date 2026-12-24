# Install SES on Linux

[简体中文](README.zh-CN.md) · [Manual](../README.md) · [Quick start](tutorial.md) · [NixOS and Home Manager](../integration/nix.md) · [Autostart](autostart.md)

If `ses` is already on your PATH, go to the [quick start](tutorial.md). SES runs inside a Wayland session that supports layer-shell, such as niri or Sway. Use your regular account. An X11 session alone cannot display the bar.

The [Nix](#nix) and [Cargo](#cargo) commands below build the development branch with version 2 configuration and Nix presets. For the tagged release, use the [v0.1.0 installation guide](https://github.com/W-874/Serial-Experiments-Shell/blob/v0.1.0/manual/getting-started/README.md).

Most panel labels are in Simplified Chinese. Install a [CJK font](#fonts) before starting SES. Run `fc-match 'Noto Sans CJK SC'` to see which font your system will use.

## Nix

With `nix-command` and `flakes` enabled, [nix run](https://nix.dev/manual/nix/latest/command-ref/new-cli/nix3-run) fetches the source, builds the package if necessary and starts SES.

```sh
nix run github:W-874/Serial-Experiments-Shell/feat/m6-3-desktop-usability -- daemon
```

To use `ses` repeatedly in a terminal, start a temporary shell instead.

```sh
nix shell github:W-874/Serial-Experiments-Shell/feat/m6-3-desktop-usability
ses daemon
```

Another terminal can send `nix run github:W-874/Serial-Experiments-Shell/feat/m6-3-desktop-usability -- quit`. For a permanent installation, add the [NixOS or Home Manager module](../integration/nix.md). The flake provides `x86_64-linux` and `aarch64-linux` packages. It leaves [fonts](#fonts) to your system.

Already working in a checkout? [Build the local package](https://nix.dev/manual/nix/latest/command-ref/new-cli/nix3-build) and run it through the `result` link.

```sh
nix build
./result/bin/ses daemon
```

## Cargo

You need Git, [Rust and Cargo](https://rust-lang.org/tools/install/) 1.92 or later, a C compiler and linker, `pkg-config` and the development files for libxkbcommon, D-Bus and libpulse. Install [the packages for your distribution](#build-dependencies) first.

```sh
cargo install --locked --git https://github.com/W-874/Serial-Experiments-Shell --branch feat/m6-3-desktop-usability ses
ses daemon
```

[Cargo](https://doc.rust-lang.org/cargo/commands/cargo-install.html) normally installs `ses` in `~/.cargo/bin`. If your terminal cannot find it, try `~/.cargo/bin/ses daemon` and add the directory to your login PATH. A compositor may have a different PATH from an interactive shell.

### Build dependencies

These package names come from distribution catalogs. The installation commands require administrator privileges and assume Rust and Git are already installed. Release names and package splits can vary. Native desktop installations on these four distributions have yet to be tested.

**Arch Linux**

```sh
sudo pacman -S --needed base-devel libxkbcommon dbus libpulse fontconfig
```

**Fedora with DNF5**

```sh
sudo dnf5 install gcc pkgconf-pkg-config libxkbcommon-devel dbus-devel pulseaudio-libs-devel fontconfig
```

**Debian and Ubuntu**

```sh
sudo apt install build-essential pkg-config libxkbcommon-dev libdbus-1-dev libpulse-dev fontconfig
```

| Package catalog | Build tools | Development files | Font lookup |
| --- | --- | --- | --- |
| Arch Linux, x86-64 | [base-devel](https://archlinux.org/packages/core/any/base-devel/) | [libxkbcommon](https://archlinux.org/packages/extra/x86_64/libxkbcommon/) · [dbus](https://archlinux.org/packages/core/x86_64/dbus/files/) · [libpulse](https://archlinux.org/packages/extra/x86_64/libpulse/) | [fontconfig](https://archlinux.org/packages/extra/x86_64/fontconfig/) |
| Fedora | [gcc](https://packages.fedoraproject.org/pkgs/gcc/gcc/) · [pkgconf-pkg-config](https://packages.fedoraproject.org/pkgs/pkgconf/pkgconf-pkg-config/) | [libxkbcommon-devel](https://packages.fedoraproject.org/pkgs/libxkbcommon/libxkbcommon-devel/) · [dbus-devel](https://packages.fedoraproject.org/pkgs/dbus/dbus-devel/) · [pulseaudio-libs-devel](https://packages.fedoraproject.org/pkgs/pulseaudio/pulseaudio-libs-devel/) | [fontconfig](https://packages.fedoraproject.org/pkgs/fontconfig/fontconfig/) |
| Debian trixie | [build-essential](https://packages.debian.org/trixie/build-essential) · [pkg-config](https://packages.debian.org/trixie/pkg-config) | [libxkbcommon-dev](https://packages.debian.org/trixie/libxkbcommon-dev) · [libdbus-1-dev](https://packages.debian.org/trixie/libdbus-1-dev) · [libpulse-dev](https://packages.debian.org/trixie/libpulse-dev) | [fontconfig](https://packages.debian.org/trixie/fontconfig) |
| Ubuntu 24.04, amd64 | [build-essential](https://packages.ubuntu.com/noble/build-essential) · [pkg-config](https://packages.ubuntu.com/noble/pkg-config) | [libxkbcommon-dev](https://packages.ubuntu.com/noble/amd64/libxkbcommon-dev/filelist) · [libdbus-1-dev](https://packages.ubuntu.com/noble/libdbus-1-dev) · [libpulse-dev](https://packages.ubuntu.com/noble/amd64/libpulse-dev) | [fontconfig](https://packages.ubuntu.com/noble/fontconfig) |

Elsewhere, look for `xkbcommon.pc`, `dbus-1.pc` and `libpulse.pc`. If Cargo cannot find a library, try `pkg-config --modversion xkbcommon dbus-1 libpulse`. The compiled executable also needs the corresponding shared libraries, even when you turn off a module.

### Build from a checkout or archive

Clone this branch with Git. If you already have the matching source, change to the directory containing `Cargo.lock`.

```sh
git clone --branch feat/m6-3-desktop-usability --depth 1 https://github.com/W-874/Serial-Experiments-Shell.git
cd Serial-Experiments-Shell
```

To run without installing, use the local binary. You can also use `nix develop` for a compiler and the required libraries.

```sh
cargo build --release --locked
./target/release/ses daemon
```

Install the local checkout with `cargo install --locked --path .` from the repository root.

## Fonts

SES uses Fontconfig’s `fc-match` to find text, CJK and icon fonts. It ships no fonts. The defaults are JetBrains Mono, Noto Sans CJK SC and JetBrainsMono Nerd Font. Most labels are in Simplified Chinese. If you see squares or letters in place of icons, see [fonts and icons](../integration/themes.md) for alternatives, including font file paths.

## Desktop services

A clock needs only a working Wayland display and fonts. Add the services you use.

| Feature | Required components |
| --- | --- |
| [Bar](../modules/bar.md) | A usable output, `wl_compositor`, `wl_shm` and `zwlr_layer_shell_v1`. [Additional protocols](../integration/compositors.md) provide workspaces, window titles, fractional scaling and text input. |
| [Audio](../modules/audio.md) | PulseAudio or a compatible server such as PipeWire with its Pulse service |
| [Battery and brightness](../modules/power.md) | UPower for battery data, a Linux backlight for brightness and logind to change it. Power profiles use a separate service. |
| [Wi-Fi and Bluetooth](../modules/radios.md) | NetworkManager and BlueZ on the system bus, plus authentication for protected operations |
| [Media](../modules/media.md), [notifications](../modules/notifications.md), [tray](../modules/tray.md) and D-Bus app activation | A session bus. Playback controls need an MPRIS player. |
| [Clipboard history](../modules/clipboard.md) | A named Wayland display and ext or wlr data control |
| [Lock and power menu](../modules/session.md) | logind, permission to perform the action and an external locker that handles lock requests |

## Update or remove SES

Back up the old file before upgrading. Version 1 configurations still work. If you use a personal TOML file, the new executable can write a version 2 copy for review. Run these commands in a directory where `ses-v2.toml` does not exist.

```sh
ses config migrate --config ~/.config/ses/config.toml > ses-v2.toml
ses check-config --config ses-v2.toml
```

Check the layout, image paths and services before replacing the original. If [Home Manager](../integration/nix.md) owns the file, edit your Nix settings instead. Restart SES after an upgrade to keep the client and daemon in sync. To roll back, reinstall the previous version and restore its configuration, or switch to the previous Nix generation.

To remove SES, [disable autostart](autostart.md) and stop the running instance. For Cargo, run `cargo uninstall ses` with the same install root. For NixOS or Home Manager, remove the module settings and apply the new generation. Temporary builds need only their PATH entries and links removed.

Keep the configuration if you may return. The launcher can leave a history file at `~/.local/state/ses/launcher.json` or under `XDG_STATE_HOME`. Clipboard and notification history disappear when SES exits.
