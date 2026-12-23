# Quick start

[简体中文](tutorial.zh-CN.md) · [Manual](../README.md) · [Installation](README.md) · [Keep Waybar](#keep-waybar) · [Troubleshooting](troubleshooting.md)

Open a terminal in your Wayland session. These commands work in sh, Bash, zsh and fish. If you already have a bar, skip to [Keep Waybar](#keep-waybar) to try a panel on its own.

## Start SES

Already see the SES bar? Click the clock to open the calendar, then [make the bar taller](#make-the-bar-taller).

With [SES installed](README.md), run

```sh
ses daemon
```

Or try the release with Nix flakes directly, without installing it first.

```sh
nix run github:W-874/Serial-Experiments-Shell/v0.1.0 -- daemon
```

Leave the terminal open. SES runs in the foreground and uses its built-in layout if you have no configuration file. Click the time to open the calendar. Press Esc to close it. The speaker opens the audio panel.

![The clock opens a calendar below the bar on Sway](../../assets/screenshots/live-calendar.png)

The bar reflects your session. A desktop PC might have no battery indicator. A dimmed sun means the backlight reading is unavailable. Most panel labels are in Simplified Chinese.

## Make the bar taller

Create `~/.config/ses/config.toml` in your editor. Create the directory if needed.

```sh
mkdir -p ~/.config/ses
```

Save the following in the file. If you already have a `[bar]` section, change just its `height` line.

```toml
[bar]
height = 32
```

The bar grows from 26 to 32 logical pixels as soon as you save. If you set `XDG_CONFIG_HOME`, use its `ses` directory. If SES started with a system file, restart it once to pick up your new [user file](../configuration/README.md). For [Home Manager](../integration/nix.md), edit `programs.ses.settings.bar.height` in Nix instead.

## Stop or start at login

In another terminal in the same session, run

```sh
ses quit
```

If you used `nix run` above, use the same prefix for other commands.

```sh
nix run github:W-874/Serial-Experiments-Shell/v0.1.0 -- quit
```

To keep SES, set up [autostart](autostart.md). You can also [rearrange the bar](../modules/bar.md), [try another color scheme](../integration/palettes.md) or [bind a shortcut](../integration/compositors.md).

## Keep Waybar

You can use SES panels alongside Waybar, DMS or Noctalia. If SES is already running, quit it before starting another instance on this display. Leave your existing bar running.

If you haven’t [installed SES](README.md), you can use Nix with flakes. In both terminals, replace `ses` at the start of each command with `nix run github:W-874/Serial-Experiments-Shell/v0.1.0 --`.

Save this as `~/.config/ses/panels.toml`, creating the directory if needed. The separate file leaves your normal layout alone.

```toml
[bar]
enable = false
```

Start SES with that file.

```sh
ses daemon --read-only --config ~/.config/ses/panels.toml
```

The desktop looks the same until you open a panel. In another terminal, try

```sh
ses open audio
```

Press Esc to close the panel. Read-only mode lets you browse devices and search for apps. To change the volume or launch an app, quit SES and start it again without `--read-only`. For a permanent setup, see [using SES alongside another shell](migration.md).
