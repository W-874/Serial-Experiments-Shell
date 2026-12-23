# Configuration examples

[简体中文](cookbook.zh-CN.md) · [Manual](../README.md)

These files are independent. Copy one to `~/.config/ses/config.toml`. When combining them, edit each table in place. See [upgrade instructions](README.md#upgrade-an-existing-file) for older files.

## Show just the time

```toml
[layout]
center = ["clock"]
```

## Change the height and order

```toml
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
modules.bluetooth.enable = true
layout.hidden = ["bluetooth"]
```

## Keep Waybar and use the launcher

```toml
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

Stop your previous notification service before applying this example. The [daily configuration](../../examples/declarative/daily.toml) also records clipboard history in memory.

```toml
modules.notifications.enable = true
modules.tray.enable = true
layout.right = ["tray", "network", "audio", "notifications"]
```

## Use less memory

```toml
[layout]
left = ["workspaces"]
center = ["clock"]
right = ["battery"]
```
