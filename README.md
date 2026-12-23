# Serial Experiments Shell

[简体中文](README.zh-CN.md) · [Quick start](#quick-start) · [Gallery](manual/gallery.md) · [Configuration](manual/configuration/README.md)

SES is a native Wayland bar and desktop shell for Linux, written in Rust. Run a clock on its own, open panels from compositor shortcuts or add an application launcher, media controls, notifications, tray and clipboard history. The compositor still owns shortcuts, outputs and window management.

![SES on a private Sway display with the launcher, a notification and the volume indicator](assets/screenshots/desktop.png)

Captured on headless Sway with synthetic applications and device data. [See the panels and ten color palettes](manual/gallery.md).

## Quick start

From a checkout with Rust 1.92 or newer, a C linker, pkg-config, Fontconfig, installed fonts and development files for libxkbcommon, libdbus and libpulse, run the following commands. They validate a sample and render a PNG without connecting to your desktop.

```sh
cargo build --release --locked
export PATH="$PWD/target/release:$PATH"
ses check-config --config examples/standalone.toml
ses render hub --out hub.png
```

Using Nix flakes? Run `nix build` and `export PATH="$PWD/result/bin:$PATH"` instead of the first two lines. Both [NixOS and Home Manager modules](manual/integration/nix.md) are available. See [installation and removal](manual/getting-started/README.md) for fonts, optional services and startup.

For a live trial, use a Wayland session with layer-shell support and no other SES instance on this display. This example has no bar and leaves notification and tray ownership alone. Keep it running in the foreground.

```sh
ses daemon --read-only --config examples/standalone.toml
```

In another terminal with the same PATH and display, try the audio panel, inspect the running instance and then stop SES. The panel takes keyboard focus. If entering commands one at a time, press Esc to return to the terminal before continuing.

```sh
ses open audio
ses stats
ses close
ses quit
```

## Configure a bar

Put this in `bar.toml` and run `ses daemon --config bar.toml`. A second bar may reserve additional screen space. The clock opens the hub. Edit the file in place or use `ses reload`.

```toml
[bar]
left = []
center = ["clock"]
right = []
```

Try the [workstation](examples/configs/workstation.toml) or [laptop](examples/configs/laptop.toml) layout next. Read the [migration guide](manual/getting-started/migration.md) before starting [the daily desktop](examples/daily.toml). It enables controls and background roles including in-memory clipboard history. Keep your existing locker and authentication agents.

## Status and support

SES is in development. Most interface labels are in Simplified Chinese. The default look uses an opaque black, square-edged bar with cyan selection and compact panels. Rust and the CPU renderer are shared across outputs. There is no graphical settings application.

- Headless Sway and nested niri are tested. Workspaces, titles and clipboard support depend on the available protocols. Hyprland integration is unverified. See the [capability matrix and bindings](manual/integration/compositors.md).
- Audio uses PulseAudio or a compatible PipeWire server. The battery, backlight and radios need corresponding system services or hardware. External monitor brightness via DDC/CI is unavailable.
- **Performance**. On headless Sway with simulated services, median idle PSS across three 5-minute runs was 8.3 MiB for the clock and 11.1 MiB for the daily desktop. [Measurements and limitations](manual/performance/README.md).
- Physical suspend cycles, device interoperability and a prolonged login-session trial still need validation. Keep a working fallback desktop.

## Documentation

| Task | Guide |
|---|---|
| Install, migrate or diagnose a problem | [Start](manual/getting-started/README.md) · [Migration](manual/getting-started/migration.md) · [Troubleshooting](manual/getting-started/troubleshooting.md) |
| Build a personal layout | [Manual and recipes](manual/configuration/README.md) · [Field index](manual/configuration/fields.md) · [Themes and export](manual/integration/themes.md) |
| Integrate with a session | [CLI and IPC](manual/integration/cli.md) · [Compositors](manual/integration/compositors.md) · [Nix](manual/integration/nix.md) |
| Develop and test | [Architecture](manual/development/architecture.md) · [Developer guide](manual/development/README.md) · [Contributing](CONTRIBUTING.md) · [Changes](CHANGELOG.md) |

The owner has not selected a project license. Do not assume permission to redistribute SES. [Sources and third-party notices](manual/development/provenance.md).
