# Configuration examples

[简体中文](cookbook.zh-CN.md) · [Manual](../README.md)

Each TOML block works on its own in `~/.config/ses/config.toml`. When combining examples, merge fields into existing tables and keep one copy of each key. An assignment to `left`, `center` or `right` replaces that entire list. [Home Manager](../integration/nix.md) users can put the same fields under `programs.ses.settings`.

## Show just the time

```toml
[bar]
left = []
center = ["clock"]
right = []
```

Click the clock for the calendar. To turn off the extra panels too, see [clock.toml](../../examples/configs/clock.toml). For a small bar with workspaces and sound, start with [minimal.toml](../../examples/configs/minimal.toml).

## Change the height and order

```toml
[bar]
height = 32
left = ["workspaces", "launcher"]
center = ["clock"]
right = ["network", "audio", "battery", "control-center"]
iconOnly = ["audio"]
```

The launcher now follows the workspaces. Volume is an icon without a number. Heights range from 20 to 64 logical pixels. [Laptop](../../examples/configs/laptop.toml), [desktop](../../examples/configs/desktop.toml) and [workstation](../../examples/configs/workstation.toml) layouts show different ways to use the space.

## Hide a button or stop a service

Removing `"bluetooth"` from the bar leaves `ses open bluetooth` available. The control center can collect it. To keep it out of both places while retaining the command, exclude it there too.

```toml
[bar]
right = ["network", "audio", "control-center"]

[controlCenter]
exclude = ["bluetooth"]
```

To disable Bluetooth in SES altogether, use `[modules]`. This also stops SES from requesting Bluetooth data. It leaves the radio and system BlueZ service alone. Clipboard, notification and tray services can continue running with no visible button. Turn them off here to stop them.

```toml
[modules]
bluetooth = false
clipboard = false
notifications = false
tray = false
```

## Keep Waybar and use the launcher

```toml
[bar]
enable = false

[modules]
launcher = true
```

Bind `ses toggle launcher` in the [compositor](../integration/compositors.md). This leaves only the launcher visible when requested. Other enabled panels still respond to commands. For a volume shortcut use `ses toggle audio`.

## Keep the bar on one screen

Use a name from `ses stats` in place of `DP-1`. The panel command `ses open audio --output DP-1` can also select a screen. [Wallpaper and on-screen indicators](../modules/display.md) have independent rules.

```toml
[bar]
enable = false

[outputs."DP-1"]
enable = true
height = 30
```

## Change fonts and colors

```toml
[theme]
font = "JetBrains Mono"
cjkFont = "Noto Sans CJK SC"
iconFont = "JetBrainsMono Nerd Font"
preset = "tokyo-night"
```

Install the fonts first or substitute local families. Try `"catppuccin-mocha"` for a dark bar or `"catppuccin-latte"` for a light one. [Compare all ten](../integration/palettes.md), [override individual colors](../../examples/configs/palette.toml) or [export a terminal theme](../integration/themes.md). For Chinese input you also need the input method in your compositor. See [zh-CN.toml](../../examples/configs/zh-CN.toml) and [terminal settings](../../examples/configs/terminal.toml).

## Switch from another shell

For a bar alone, remove the old bar startup once your layout works. To take over notifications and the tray too, stop the old notification server and remove its tray. Then merge the following into your file. To show the tray on the bar, add `"tray"` to `bar.right`. You can also reach it from the control center or with `ses open tray`.

```toml
[modules]
notifications = true
tray = true

[bar]
right = ["tray", "network", "audio", "control-center"]
```

[daily.toml](../../examples/daily.toml) adds wallpaper, indicators and in-memory clipboard history. [Migration](../getting-started/migration.md) covers trying panels first and switching back. Back up your working file before an upgrade. If an edit fails, use `ses check-config` and restore that file. A running SES keeps the previous valid settings.

## Use less memory

Start with this [light layout](../../examples/configs/low-memory.toml). It avoids title tracking, application indexing, artwork, extra backgrounds and history. For a script that reads sound levels without keeping a panel open, see [IPC](../integration/ipc.md). All shell commands on this page work in sh, Bash, zsh and fish.

```toml
[bar]
left = ["workspaces"]
right = ["audio", "battery"]
iconOnly = ["audio"]

[modules]
window-title = false
launcher = false
media = false
clipboard = false
notifications = false
tray = false
wallpaper = false
osd = false
control-center = false
```
