# Serial Experiments Shell

[简体中文](README.zh-CN.md) · [Wiki](https://github.com/W-874/Serial-Experiments-Shell/wiki) · [Quick start](#quick-start) · [Gallery](manual/gallery.md) · [Configuration](manual/configuration/README.md) · [Releases](https://github.com/W-874/Serial-Experiments-Shell/releases)

Serial Experiments Shell (SES) is a modular Wayland bar and desktop shell for Linux, written in Rust. Run a single clock on a top bar, invoke standalone panels from compositor shortcuts, or enable an application launcher, media controls, notifications, system tray, wallpaper, OSD and in-memory clipboard history. Window management, monitor placement and global shortcuts stay with the compositor.

![SES on a private Sway display with the launcher, a notification and the volume indicator](assets/screenshots/desktop.png)

Captured on headless Sway with synthetic applications and device data. [See all panels and ten palettes](manual/gallery.md). Icon, font and logo attributions are listed in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

## Design and scope

- **Modular and on-demand**: Choose a clock-only bar, bar-less panels, or a fuller desktop in TOML or Nix. Disabled modules stay inactive, and service subscriptions track enabled features and active consumers.
- **Single foreground process**: One Rust process drives the bar, panels, overlays and local IPC across outputs using a CPU renderer. There is no graphical settings center.
- **Compositor-independent core**: Generic Wayland layer-shell and desktop protocols work across compositors, with optional niri IPC when available. Window rules, keybindings and output arrangement remain in your compositor.
- **Declarative and scriptable**: Edit TOML with live reload, manage hosts with NixOS or Home Manager modules, and script panels, state queries and hardware keys through `ses` CLI subcommands.

## Quick start

From a source checkout with Rust 1.92 or newer, Cargo, a C linker, `pkg-config`, Fontconfig, installed fonts and development files for `libxkbcommon`, `libdbus` and `libpulse`, build SES and verify a sample without connecting to your desktop:

```sh
cargo build --release --locked
export PATH="$PWD/target/release:$PATH"
ses --version
ses check-config --config examples/standalone.toml
ses render hub --out hub.png
```

Using Nix flakes? Run `nix build` and `export PATH="$PWD/result/bin:$PATH"` instead of the first two lines. Ready-to-evaluate NixOS and Home Manager flakes live under [examples/nix](examples/nix/) and are documented in [the Nix integration guide](manual/integration/nix.md). See [installation and removal](manual/getting-started/README.md) for fonts, optional system services and startup.

For a safe live trial, use a Wayland session with layer-shell support and no other SES instance on the same display. This standalone example draws no bar and leaves notification and tray ownership untouched. Keep it running in the foreground:

```sh
ses daemon --read-only --config examples/standalone.toml
```

In a second terminal with the same `PATH` and Wayland display, open a panel, inspect the running daemon and shut it down cleanly. Panels request keyboard focus; when entering commands one at a time, press `Esc` to return focus to the terminal before continuing:

```sh
ses open audio
ses stats
ses close
ses quit
```

## Minimal bar configuration

Save this as `bar.toml` and run `ses daemon --config bar.toml`. Running a second bar alongside an existing one may reserve extra top screen space. Clicking the clock opens the hub. Editing the file reloads it automatically, or run `ses reload`.

```toml
[bar]
left = []
center = ["clock"]
right = []
```

Next, explore the [workstation](examples/configs/workstation.toml) or [laptop](examples/configs/laptop.toml) layouts, or walk through the [first-session tutorial](manual/getting-started/tutorial.md). Read the [migration guide](manual/getting-started/migration.md) and [security and privacy notes](manual/security.md) before enabling [the daily desktop](examples/daily.toml), which turns on writable device controls, notifications, tray and in-memory clipboard history. Keep your external screen locker and authentication agents.

## Status, benchmarks and known limitations

SES **v0.1.0** is an early public source release. Most UI labels are in Simplified Chinese; TOML keys, CLI commands and both manuals use exact English identifiers. The default look uses an opaque black, square-edged bar with cyan selection and compact panels.

- **Compositors**: Headless Sway and nested niri are verified in automated tests. Workspaces, window titles and clipboard support depend on the protocols exposed by the compositor. Hyprland and River integration are unverified. See the [protocol matrix and bindings](manual/integration/compositors.md).
- **Hardware and services**: Audio uses PulseAudio or a PipeWire-compatible server. Battery, backlight, Wi-Fi, Bluetooth and power profiles require corresponding hardware and system services (UPower, logind, NetworkManager, BlueZ, `power-profiles-daemon`). External monitor brightness via DDC/CI is not supported.
- **Scoped performance**: On headless Sway with simulated services (three 5-minute runs each), median idle PSS was 8.3 MiB for a clock-only bar and 11.1 MiB for the daily desktop layout. See [methodology, hardware and limits](manual/performance/README.md); numbers depend on hardware, outputs, fonts and wallpapers.
- **Unverified areas**: Physical suspend/resume cycles, broad Bluetooth/Wi-Fi hardware interoperability, AArch64 hardware and prolonged real-session desktop replacement still require live validation. Keep a working fallback shell.

## Documentation

The full bilingual handbook is maintained in `manual/` and published to the [GitHub Wiki](https://github.com/W-874/Serial-Experiments-Shell/wiki) ([中文 Wiki](https://github.com/W-874/Serial-Experiments-Shell/wiki/Home-zh-CN)).

| Task | Guide |
|---|---|
| Understand SES and start safely | [Manual home](manual/README.md) · [Overview & FAQ](manual/overview.md) · [Installation](manual/getting-started/README.md) · [First session](manual/getting-started/tutorial.md) |
| Migrate or diagnose issues | [Migration](manual/getting-started/migration.md) · [Troubleshooting](manual/getting-started/troubleshooting.md) · [Security & privacy](manual/security.md) |
| Configure layout, modules and themes | [Configuration](manual/configuration/README.md) · [All 108 fields](manual/configuration/fields.md) · [Modules](manual/modules/README.md) · [Themes & export](manual/integration/themes.md) |
| Integrate with your desktop | [CLI & IPC](manual/integration/cli.md) · [Compositors](manual/integration/compositors.md) · [NixOS & Home Manager](manual/integration/nix.md) |
| Develop, release and contribute | [Development](manual/development/README.md) · [Architecture](manual/development/architecture.md) · [Wiki maintenance](manual/wiki.md) · [Release policy](manual/release.md) · [Changelog](CHANGELOG.md) · [Contributing](CONTRIBUTING.md) |

## License and notices

SES source code and documentation are licensed under the **GNU General Public License v3.0 or later** ([GPL-3.0-or-later](LICENSE)). Workspace crates keep `publish = false`. Third-party palettes, icon glyphs, fonts and references retain their own terms; see [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) and [source and asset provenance](manual/development/provenance.md).
