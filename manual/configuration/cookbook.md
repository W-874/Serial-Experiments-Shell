# Configuration examples

[简体中文](cookbook.zh-CN.md) · [Manual](../README.md)

These files are independent. Copy one to `~/.config/ses/config.toml`. When combining them, keep a single `version = 2` at the top and edit each table in place. See [upgrade instructions](README.md#upgrade-an-existing-file) for older files.

## Show just the time

```toml
version = 2

[layout]
center = ["clock"]
```

## Show the weekday and seconds

```toml
version = 2

[layout]
center = ["clock"]
hidden = ["calendar"]

[modules.clock]
format = "%F %a %I:%M:%S %p"

[modules.calendar]
weekStart = "sunday"
```

For a 24-hour clock, use `%H:%M`. Add `:%S` for seconds. `%F` includes the date and `%a` shows a short weekday name. SES follows `LC_ALL`, then `LC_TIME`, then `LANG` for Chinese or English weekdays. Click the clock for a calendar. To start weeks on Monday, use `"monday"`.

## Change the height and order

```toml
version = 2

[layout]
height = 32
left = ["clock", "audio"]
center = ["workspaces", "window-title"]
right = ["network", "battery"]
iconOnly = ["audio"]
```

## Hide a button or stop a service

Keep `ses open bluetooth` available without a button. To stop Bluetooth integration, change `true` to `false`.

```toml
version = 2

modules.bluetooth.enable = true
layout.hidden = ["bluetooth"]
```

## Keep Waybar and use the launcher

```toml
version = 2

[modules.launcher]
enable = true

[layout]
hidden = ["launcher"]
```

Bind `ses toggle launcher` in your compositor.

## Keep the bar on one screen

```toml
version = 2
[outputs.DP-1.layout]
height = 30
center = ["clock"]
```

## Show the clipboard button only on your laptop screen

```toml
version = 2

[modules.clipboard]
enable = true
privacy = true

[layout]
hidden = ["clipboard"]

[outputs.eDP-1.layout]
hidden = []
control-center = ["clipboard"]
```

Replace `eDP-1` with the name from `ses stats`. Open the clipboard from the control center. Press F2 to start recording and use the back arrow to return. Hiding a button does not isolate clipboard data between monitors.

## Change fonts and colors

```toml
version = 2

[layout]
center = ["clock"]

[theme]
font = "JetBrains Mono"
cjkFont = "Noto Sans CJK SC"
iconFont = "JetBrainsMono Nerd Font"
preset = "tokyo-night"
```

Install the fonts first or substitute local families. Try `"catppuccin-mocha"` for a dark bar or `"catppuccin-latte"` for a light one. [Compare all ten](../integration/palettes.md), [override individual colors](../../examples/configs/palette.toml) or [export a terminal theme](../integration/themes.md). For Chinese input you also need the input method in your compositor. See [zh-CN.toml](../../examples/configs/zh-CN.toml) and [terminal settings](../../examples/configs/terminal.toml).

## Switch from another shell

Stop your previous notification service before applying this example. The [daily configuration](../../examples/declarative/daily.toml) also records clipboard history in memory.

```toml
version = 2

modules.notifications.enable = true
modules.tray.enable = true
layout.right = ["tray", "network", "audio", "notifications"]
```

## Use less memory

```toml
version = 2

[layout]
left = ["workspaces"]
center = ["clock"]
right = ["battery"]
```
