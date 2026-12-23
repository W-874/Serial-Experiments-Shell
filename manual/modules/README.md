# Features and modules

[简体中文](README.zh-CN.md) · [Manual](../README.md) · [Bar layout](bar.md) · [Panel controls](panels.md) · [Shortcuts](../integration/compositors.md)

Start with the [default bar](../gallery.md), a [clock and calendar](../../examples/configs/clock.toml) or [panels alongside another bar](../../examples/standalone.toml).

Use the **module ID** under `[modules]` in [config.toml](../configuration/README.md). For example, `audio = false` turns off playback controls everywhere. To keep the panel on a shortcut, leave audio enabled and remove it from `bar.right`.

The **panel** column gives the names for `ses open` and `ses toggle`. **Topic** lists the names you can use with `ses get` and `ses subscribe`. A dash means there's no separate command of that kind.

## Enabled by default

What you see depends on the compositor, available devices and the space on each display. Click the time to open the hub. The control center gathers shortcuts that don't fit on the bar.

| Feature | Module ID | Where to find it | Panel | Topic |
| --- | --- | --- | --- | --- |
| [Application launcher](launcher.md) | `launcher` | Left | `launcher` | — |
| [Workspaces](bar.md) | `workspaces` | Left | — | — |
| [Window title](bar.md) | `window-title` | Left | — | — |
| [Clock and hub](panels.md) | `clock` | Center | `clock` or `hub` | — |
| [Calendar](panels.md) | `calendar` | Hub | `calendar` | — |
| [Media player](media.md) | `media` | Hub | `media` | `media` |
| [Bluetooth](radios.md) | `bluetooth` | Right | `bluetooth` | `bluetooth` |
| [Network](radios.md) | `network` | Right | `network` | `network` |
| [Volume and playback streams](audio.md) | `audio` | Right | `audio` | `audio` |
| [Microphone](audio.md) | `microphone` | Control center | `microphone` | `microphone` |
| [Backlight](power.md) | `brightness` | Right | `brightness` | `brightness` |
| [Battery](power.md) | `battery` | Right | `battery` | `battery` |
| [Control center](panels.md) | `control-center` | Right | `control-center` | — |
| [Session menu](session.md) | `power` | Right | `power` or `session` | `session` |
| [Lock screen](session.md) | `lock` | Session menu and control center | `lock` | — |
| [Display settings hint](panels.md) | `display` | Control center | — | — |
| [Keyboard settings hint](panels.md) | `keyboard` | Control center | — | — |

## Optional features

The [daily desktop example](../../examples/daily.toml) brings several of these together. If another program already handles notifications, the clipboard or the desktop background, pick the parts you want from the individual guides. Turning off the bar leaves enabled services running.

| Feature | Module ID | Where to find it | Panel | Topic |
| --- | --- | --- | --- | --- |
| [Notifications and history](notifications.md) | `notifications` | Hub and popups | `notifications` | `notifications` |
| [System tray](tray.md) | `tray` | Right or control center | `tray` | `tray` |
| [Clipboard history](clipboard.md) | `clipboard` | Right or control center | `clipboard` | — |
| [Power profiles](power.md) | `power-profiles` | Battery panel | `power-profiles` | `power-profiles` |
| [Wallpaper](display.md) | `wallpaper` | Desktop background | — | — |
| [On-screen display](display.md) | `osd` | Volume or brightness change | — | — |

[Choosing what runs in the background](../configuration/cookbook.md) · [All configuration fields](../configuration/fields.md) · [Command line](../integration/cli.md)
