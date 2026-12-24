# Quick start

[简体中文](tutorial.zh-CN.md) · [Manual](../README.md) · [Installation](README.md) · [Keep Waybar](#keep-waybar) · [Troubleshooting](troubleshooting.md)

Open a terminal in your Wayland session. These commands work in sh, Bash, zsh and fish. If you already have a bar, skip to [Keep Waybar](#keep-waybar) to try a panel on its own.

## Start SES

Already see the SES bar? Click the clock to open the calendar, then [make the bar taller](#make-the-bar-taller).

With [SES installed](README.md), run

```sh
ses daemon
```

With Nix flakes, try the same development build without installing it.

```sh
nix run github:W-874/Serial-Experiments-Shell/feat/m6-3-desktop-usability -- daemon
```

Leave the terminal open. SES runs in the foreground and uses its built-in layout if you have no configuration file. Click the time to open the calendar. Press Esc to close it. The speaker opens the audio panel.

![The clock opens a calendar below the bar on Sway](../../assets/screenshots/live-calendar.png)

On a desktop PC without a system battery or backlight, both controls disappear. A USB Ethernet adapter can show a wired connection even with Wi-Fi off. Most panel labels are in Simplified Chinese.

## Make the bar taller

Start with the directory that holds `~/.config/ses/config.toml`. Create it if needed.

```sh
mkdir -p ~/.config/ses
```

To keep the default buttons, run `ses config init` before creating the file and edit `height` under `[layout]`. For a bar with just a clock, save this as `~/.config/ses/config.toml` instead.

```toml
version = 2
[layout]
height = 32
center = ["clock"]
```

Saving this file gives you a clock and a 32-pixel bar. For Home Manager, adjust `programs.ses.settings.layout.height` and apply your configuration.

## Stop or start at login

In another terminal in the same session, run

```sh
ses quit
```

If you used `nix run` above, use the same prefix for other commands.

```sh
nix run github:W-874/Serial-Experiments-Shell/feat/m6-3-desktop-usability -- quit
```

To keep SES, set up [autostart](autostart.md). You can also [rearrange the bar](../modules/bar.md), [try another color scheme](../integration/palettes.md) or [bind a shortcut](../integration/compositors.md).

## Keep Waybar

You can use SES panels alongside Waybar, DMS or Noctalia. If SES is already running, quit it before starting another instance on this display. Leave your existing bar running.

If you haven’t [installed SES](README.md), you can use Nix with flakes. In both terminals, replace `ses` at the start of each command with `nix run github:W-874/Serial-Experiments-Shell/feat/m6-3-desktop-usability --`.

Save this as `~/.config/ses/panels.toml`, creating the directory if needed. The separate file leaves your normal layout alone.

```toml
version = 2
modules.audio.enable = true
layout.enable = false
```

Start SES with that file.

```sh
ses daemon --read-only --config ~/.config/ses/panels.toml
```

The desktop looks the same until you open a panel. In another terminal, try

```sh
ses open audio
```

Press Esc to close the panel. To change the volume, run `ses quit` and start SES again without `--read-only`. See [using SES alongside another shell](migration.md) for a permanent setup.
