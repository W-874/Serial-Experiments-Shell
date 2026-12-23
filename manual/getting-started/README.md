# Install SES on Linux

[简体中文](README.zh-CN.md) · [Manual](../README.md) · [First session](tutorial.md) · [Migration](migration.md) · [Troubleshooting](troubleshooting.md)

For a first look, build in a checkout and render a PNG. You can do that before choosing a Wayland compositor. A live bar or panel needs a graphical Wayland session. SES runs as your login user and leaves window management, monitor layout and global shortcuts to the compositor.

- **Already have the executable and examples?** Go to [your first session](tutorial.md).
- **Have Nix with flakes?** Get the source and skip to [Nix](#nix). For a persistent installation, see [NixOS and Home Manager](../integration/nix.md).
- **Using a conventional Linux distribution?** Follow the Cargo route. Keep the checkout for its examples even if you install the executable.

## Get the source

This guide uses [v0.1.0](https://github.com/W-874/Serial-Experiments-Shell/releases/tag/v0.1.0). Choose the **Source code** archive on that page, unpack it and enter the directory containing `Cargo.lock`. Alternatively, clone that tag into a new directory.

```sh
git clone --branch v0.1.0 --depth 1 https://github.com/W-874/Serial-Experiments-Shell.git ses-0.1.0
cd ses-0.1.0
```

A detached HEAD is normal for a tag. For development, clone [the repository](https://github.com/W-874/Serial-Experiments-Shell) without `--branch` or `--depth` into another directory. Use the manual, lock files and examples from the same revision. Run the following commands from its root. The first build needs network access unless the dependencies are cached.

## Cargo

Use **Rust 1.92 or later** with Cargo, a C toolchain with a linker, `pkg-config` and development files for libxkbcommon, D-Bus and the PulseAudio client library. If your distribution's Rust is too old, follow the [Rust installation guide](https://rust-lang.org/tools/install/) or use the repository's `nix develop` shell. The [workspace manifest](../../Cargo.toml) declares the minimum Rust version.

### Find the development packages

The links below identify packages in the distributions' own catalogs. **Native installation and desktop use on these four distributions are unverified.** Match the release, architecture and enabled repositories on your machine before installing. These are dependencies for building SES from source. Install Rust and suitable fonts separately.

| Catalog | Compiler and pkg-config | Development files | Font lookup |
| --- | --- | --- | --- |
| Arch Linux, x86-64 | [base-devel](https://archlinux.org/packages/core/any/base-devel/) | [libxkbcommon](https://archlinux.org/packages/extra/x86_64/libxkbcommon/) · [dbus](https://archlinux.org/packages/core/x86_64/dbus/files/) · [libpulse](https://archlinux.org/packages/extra/x86_64/libpulse/) | [fontconfig](https://archlinux.org/packages/extra/x86_64/fontconfig/) |
| Fedora | [gcc](https://packages.fedoraproject.org/pkgs/gcc/gcc/) · [pkgconf-pkg-config](https://packages.fedoraproject.org/pkgs/pkgconf/pkgconf-pkg-config/) | [libxkbcommon-devel](https://packages.fedoraproject.org/pkgs/libxkbcommon/libxkbcommon-devel/) · [dbus-devel](https://packages.fedoraproject.org/pkgs/dbus/dbus-devel/) · [pulseaudio-libs-devel](https://packages.fedoraproject.org/pkgs/pulseaudio/pulseaudio-libs-devel/) | [fontconfig](https://packages.fedoraproject.org/pkgs/fontconfig/fontconfig/) |
| Debian trixie | [build-essential](https://packages.debian.org/trixie/build-essential) · [pkg-config](https://packages.debian.org/trixie/pkg-config) | [libxkbcommon-dev](https://packages.debian.org/trixie/libxkbcommon-dev) · [libdbus-1-dev](https://packages.debian.org/trixie/libdbus-1-dev) · [libpulse-dev](https://packages.debian.org/trixie/libpulse-dev) | [fontconfig](https://packages.debian.org/trixie/fontconfig) |
| Ubuntu 24.04, amd64 | [build-essential](https://packages.ubuntu.com/noble/build-essential) · [pkg-config](https://packages.ubuntu.com/noble/pkg-config) | [libxkbcommon-dev](https://packages.ubuntu.com/noble/amd64/libxkbcommon-dev/filelist) · [libdbus-1-dev](https://packages.ubuntu.com/noble/libdbus-1-dev) · [libpulse-dev](https://packages.ubuntu.com/noble/amd64/libpulse-dev) | [fontconfig](https://packages.ubuntu.com/noble/fontconfig) |

Run **only the query for your system**. These commands inspect package metadata. Once you have confirmed local availability, use the indicated install command with the same package names and your system's normal administrative privileges. Review the proposed transaction before accepting it.

**Arch Linux** uses [pacman](https://man.archlinux.org/man/pacman.8.en). Install with `pacman -S`.

```sh
pacman -Si base-devel libxkbcommon dbus libpulse fontconfig
```

On **Fedora with DNF5**, [inspect packages](https://dnf5.readthedocs.io/en/latest/commands/info.8.html) first, then use [dnf5 install](https://dnf5.readthedocs.io/en/latest/commands/install.8.html).

```sh
dnf5 info gcc pkgconf-pkg-config libxkbcommon-devel dbus-devel pulseaudio-libs-devel fontconfig
```

On **Debian and Ubuntu**, inspect the candidate versions with apt-cache and install with `apt install`. See the [Debian apt-cache manual](https://manpages.debian.org/trixie/apt/apt-cache.8.en.html) and [Ubuntu package guide](https://documentation.ubuntu.com/server/how-to/software/package-management/).

```sh
apt-cache policy build-essential pkg-config libxkbcommon-dev libdbus-1-dev libpulse-dev fontconfig
```

### Check the build environment

On other distributions, search for the files `xkbcommon.pc`, `dbus-1.pc` and `libpulse.pc`, plus a provider of `fc-match`. Verify all three library versions appear before building. If one is missing, check the target architecture and development files even if the corresponding daemon already runs.

```sh
rustc --version
cargo --version
cc --version
pkg-config --modversion xkbcommon dbus-1 libpulse
```

### Build and run from the checkout

```sh
cargo build --release --locked
export PATH="$PWD/target/release:$PATH"
ses --version
ses check-config --config examples/standalone.toml
```

Expect `ses 0.1.0` and `OK examples/standalone.toml`. This uses Cargo's default target directory. Adjust the path if you changed it. The export lasts for this shell. Repeat it from the checkout in a second terminal for the tutorial. Check `command -v ses` if the version differs.

## Nix

With `nix-command` and `flakes` enabled, use [nix run](https://nix.dev/manual/nix/latest/command-ref/new-cli/nix3-run) for a one-off check or [nix build](https://nix.dev/manual/nix/latest/command-ref/new-cli/nix3-build) for a reusable `result` link. Start from a checkout where that link name is free.

```sh
nix run . -- check-config --config examples/standalone.toml
nix build .#default
export PATH="$PWD/result/bin:$PATH"
ses --version
```

The [flake](../../flake.nix) supplies the toolchain and libraries. It declares `x86_64-linux` and `aarch64-linux` outputs. Package builds and module checks on x86-64 Linux cover the Nix route. AArch64 hardware and a complete NixOS login switch remain unverified. The package installs the executable alone. Repeat the export in each trial terminal and keep the link while using it. Avoid copying the executable out of the Nix store to another machine.

## Runtime requirements

A dynamically linked Cargo build still needs compatible libxkbcommon, libdbus and libpulse shared libraries even with the corresponding modules disabled. A working audio server or system bus is optional for a clock. Install only the services you need.

| What you want | What to provide |
| --- | --- |
| Offline PNGs and live text | Fontconfig's `fc-match` and installed fonts, or absolute font file paths in the theme. SES bundles no fonts. |
| Live bar and panels | A compositor exposing `wl_compositor`, `wl_shm`, `zwlr_layer_shell_v1` and a usable output. Run in the graphical login with its `WAYLAND_DISPLAY` and absolute `XDG_RUNTIME_DIR`. X11 alone cannot host SES. |
| Workspaces, window titles, scaling and input methods | See the [compositor and protocol matrix](../integration/compositors.md). Layer-shell support alone does not establish these capabilities. |
| Sound and microphone | PulseAudio or a compatible server such as PipeWire's Pulse service. |
| Battery, power profiles and internal brightness | UPower, a power profiles service, Linux backlight devices and logind for backlight writes, as applicable. External DDC/CI controls are outside SES. |
| Wi-Fi and Bluetooth | NetworkManager and BlueZ on the system bus, suitable hardware, permissions and authentication agents for protected operations. |
| Media, notifications, tray and D-Bus application activation | A session bus. Media also needs an MPRIS player. Review [ownership conflicts](migration.md) before enabling background roles. |
| Clipboard history | An explicit opt-in, a named Wayland display and ext or wlr data control. |
| Session actions and lock | logind, session permissions and a trusted external locker that handles lock requests. Keep that locker running. |

Check which fonts actually resolve. These are the default family names. Most panel labels are in Simplified Chinese. A substitute font may lack Chinese glyphs or icons. Use `--no-icons` on `render` or `daemon` for text labels.

```sh
fc-match 'JetBrains Mono'
fc-match 'Noto Sans CJK SC'
fc-match 'JetBrainsMono Nerd Font'
```

The configuration check does not load the fonts. [Render an offline preview and start a trial](tutorial.md) before changing any login files.

## Install for regular use

**One user with Cargo.** Check for an existing installation first. From a trusted source tree, [cargo install](https://doc.rust-lang.org/cargo/commands/cargo-install.html) can build and install the local package. Open a new terminal to avoid the trial PATH taking precedence.

```sh
cargo install --locked --path .
command -v ses
ses --version
```

Add the installation root's `bin` directory to your login PATH if needed. The usual location is `$HOME/.cargo/bin`. Run SES without elevated privileges.

**NixOS or Home Manager.** Import `ses.nixosModules.default` for a system installation or `ses.homeManagerModules.default` for one user. Set `programs.ses.enable` to true. The NixOS module supports package-only installation, while Home Manager also manages the user configuration file. Both leave autostart off by default. Follow the [evaluated Nix examples](../integration/nix.md) before activation. For other system-wide deployments, package the Cargo build through your distribution and specify its runtime dependencies. SES has no system-wide daemon to run as root.

## Configuration and startup

For a manual setup, check for a file or managed link at `${XDG_CONFIG_HOME:-$HOME/.config}/ses/config.toml`. If the path is unused, create the parent directory and copy your tested TOML there. Keep managed files under their original manager. Check with `ses check-config` and read the path after `OK`. A missing default file can also yield `OK` with built-in defaults. See [configuration lookup](../configuration/README.md) for system defaults and explicit paths.

Choose one startup route **after the trial has exited**. A compositor can start `ses daemon` directly, using an absolute executable path if needed. It stays in the foreground and requires no systemd unit. See the [compositor examples](../integration/compositors.md). The Nix modules offer `programs.ses.systemd.enable` as an alternative.

For a manual Cargo installation, the following optional user unit assumes the usual Cargo path, a matching `systemd-run` location and a session that starts `graphical-session.target` with `WAYLAND_DISPLAY` in the user manager. Verify both paths with `command -v ses` and `command -v systemd-run`. Managed application launches use transient user services. Check [launcher requirements](troubleshooting.md) before enabling the unit. Save it as `~/.config/systemd/user/ses.service` only if you own that path and no other unit manages SES.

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

Run these commands only for that manual unit, after reviewing the selected configuration. Enabling it starts SES immediately and again with the graphical target.

```sh
systemctl --user daemon-reload
systemctl --user enable --now ses.service
systemctl --user status ses.service
ses stats
```

If the unit is skipped or the display is wrong, [check the session environment](troubleshooting.md) before retrying. For several independent displays under one account, prefer a foreground process started by each compositor.

## Update and roll back

1. Record `command -v ses`, `ses --version`, the startup command and the configuration path. Save a private copy of the working TOML and referenced assets. Keep the old checkout or Nix generation. Read the [changelog](../../CHANGELOG.md) and [release notes](https://github.com/W-874/Serial-Experiments-Shell/releases).
2. Get the intended tag in a **new directory** and repeat the same build route. Run the new executable by its full path with `--version` and `check-config --config` against a copy of the old file. Keep relative assets beside it. Resolve validation errors before switching.
3. Stop only your instance, using `ses quit` for a foreground process or `systemctl --user stop ses.service` for the unit above. Test the new build in [read-only mode](tutorial.md). Quit that trial before changing startup.
4. For a checkout, point both the daemon and CLI at the new build. For Cargo, repeat the local install in the new tree. For Nix, update the pinned input and build the new configuration as described in the [Nix guide](../integration/nix.md). Restart through the original startup route. Verify the CLI path, version and `ses stats`. A reload does not replace a running executable.
5. **To undo the update**, stop the new instance, restore the old configuration and startup paths, then restart the previous build. For a Cargo downgrade, [uninstall](https://doc.rust-lang.org/cargo/commands/cargo-uninstall.html) the new Cargo installation and run the local install from the saved tag. For Nix, restore the previous generation and lock file. Recheck the bar, panels and original desktop services.

## Uninstall

- Remove only the SES startup entry and bindings you added. Quit the foreground process. For the manual user unit, run `systemctl --user disable --now ses.service`, remove that unit file and run `systemctl --user daemon-reload`.
- For Cargo, use `cargo uninstall ses` with the same installation root. For a temporary build, remove its PATH entry and retire the disposable checkout or Nix `result` link. For NixOS, Home Manager or a distribution package, reverse the installation through the same manager.
- Keep or archive your configuration. Review `${XDG_STATE_HOME:-$HOME/.local/state}/ses/launcher.json` separately. Disabling launcher history leaves old records on disk. SES notification and clipboard histories disappear at exit.
- [Restore the former desktop](migration.md) and verify it before discarding backups.
