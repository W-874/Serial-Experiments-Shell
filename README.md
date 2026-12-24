# Serial Experiments Shell

[简体中文](README.zh-CN.md) · [Wiki](https://github.com/W-874/Serial-Experiments-Shell/wiki) · [Installation](manual/getting-started/README.md) · [Quick start](manual/getting-started/tutorial.md) · [Configuration](manual/configuration/README.md) · [Releases](https://github.com/W-874/Serial-Experiments-Shell/releases)

[Optional Wayland lock and greetd login screen](manual/integration/authentication.md)

Serial Experiments Shell (SES) is a lightweight, modular Wayland desktop shell for Linux. Use it as your daily shell, put just a clock on the bar, or keep Waybar and call up an audio panel from a shortcut. Your compositor still manages windows, monitors and global keybindings.

![SES on Sway with the calendar open under the clock](assets/screenshots/live-calendar.png)

[See more layouts and panels](manual/gallery.md) · [Browse ten color schemes](manual/integration/palettes.md)

## Start SES

After [installing SES](manual/getting-started/README.md), open a terminal in a Wayland session with layer-shell support, such as niri or Sway.

```sh
ses daemon
```

Click the clock to open the calendar or the speaker to choose an audio device. Press Esc to close the panel. Leave the terminal open while SES is running. To stop it, run `ses quit` in another terminal in the same session.

With Nix flakes you can try the development version used in this guide.

```sh
nix run github:W-874/Serial-Experiments-Shell/feat/m6-3-desktop-usability -- daemon
```

For a permanent installation, see [NixOS and Home Manager](manual/integration/nix.md) or [building with Cargo](manual/getting-started/README.md). SES is written in Rust and draws its own interface on the CPU. It uses system fonts. Most panel labels are in Simplified Chinese, so install a CJK font alongside your text and icon fonts.

## Make it your own

This branch uses the new [declarative configuration](manual/configuration/README.md). The v0.1.0 release uses the previous syntax. Save this as `~/.config/ses/config.toml` for a compact desktop.

```toml
version = 2
[layout]
left = ["workspaces"]
center = ["clock"]
right = ["audio", "battery"]
```

For a full desktop, start with [daily.toml](examples/daily.toml) or the [Home Manager module](examples/nix/daily-shell/ses.nix) using `inputs.ses.presets.daily`. This preset handles notifications and tray icons, records clipboard history in memory and remembers app launches. Change the background with `ses wallpaper set ~/Pictures/lake.jpg`.

![A compact bar on a computer without a battery](assets/screenshots/live-minimal.png)

## Daily use

- [Set up autostart](manual/getting-started/autostart.md) and [bind keys in niri or Sway](manual/integration/compositors.md).
- [Launch apps](manual/modules/launcher.md), [switch audio devices](manual/modules/audio.md), [control playback](manual/modules/media.md) and [connect to Wi-Fi or Bluetooth](manual/modules/radios.md).
- Turn on [notifications](manual/modules/notifications.md), the [system tray](manual/modules/tray.md), [clipboard history](manual/modules/clipboard.md), [wallpaper and on-screen indicators](manual/modules/display.md) or [power profiles](manual/modules/power.md) when you want SES to handle them. All six start off.
- Look up a [TOML field](manual/configuration/fields.md), find a [configuration example](manual/configuration/cookbook.md), run a [command](manual/integration/cli.md) or [write a script](manual/integration/ipc.md).

The [manual](manual/README.md) matches this branch. The public Wiki may describe an earlier version. For the original release, see the [v0.1.0 manual](https://github.com/W-874/Serial-Experiments-Shell/tree/v0.1.0/manual). See [troubleshooting](manual/getting-started/troubleshooting.md) for missing buttons, fonts and session services.

## Project

[Development](manual/development/README.md) · [Contributing](CONTRIBUTING.md) · [Changes](CHANGELOG.md) · [Issues](https://github.com/W-874/Serial-Experiments-Shell/issues)

SES is licensed under [GPL-3.0-or-later](LICENSE). See the [third-party notices](THIRD_PARTY_NOTICES.md) for palette, icon and screenshot credits.
