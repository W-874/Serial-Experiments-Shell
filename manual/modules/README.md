# Features and modules

[简体中文](README.zh-CN.md) · [Manual](../README.md) · [Bar layout](bar.md) · [Panel controls](panels.md) · [Shortcuts](../integration/compositors.md)

Start with the [default bar](../gallery.md), a [clock and calendar](../../examples/configs/clock.toml) or [panels alongside another bar](../../examples/standalone.toml).

Module IDs work in `layout` and `modules`. Set `modules.audio.enable = false` to disable audio or enable it and use `layout.hidden = ["audio"]` to keep the panel on a shortcut. The following defaults apply when no file is present.

The **panel** column gives the names for `ses open` and `ses toggle`. **Topic** lists the names you can use with `ses get` and `ses subscribe`. A dash means there's no separate command of that kind.

## Enabled by default

These locations describe the [default layout](../../examples/configs/defaults.toml). Available devices and screen width affect which buttons fit. In your own layout, place the buttons you want under `layout.left`, `layout.center`, `layout.right` or `layout.control-center`.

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

### When a device is missing

A desktop with a USB Ethernet adapter and a laptop can use the same file. SES hides battery, brightness and Bluetooth controls when it detects no matching hardware. Switching off an adapter keeps the power control accessible. A missing microphone hides its mute control. Power profiles depend on the system service and can appear without a battery.

Check `ses config show --module bluetooth` for the configuration and `ses get bluetooth --json` for live status. `unsupported` means there is no supported device. `unavailable` can indicate a service interruption. In `ses stats`, a feedback value of `noOwner` means the service is stopped or missing. A denied action can leave readings visible. See [troubleshooting](../getting-started/troubleshooting.md).

## Optional features

The [daily desktop example](../../examples/daily.toml) brings several of these together. If another program already handles notifications, the clipboard or the desktop background, pick the parts you want from the individual guides. Turning off the bar leaves enabled services running.

| Feature | Module ID | Where to find it | Panel | Topic |
| --- | --- | --- | --- | --- |
| [Notifications and history](notifications.md) | `notifications` | Bar, control center, hub and popups | `notifications` | `notifications` |
| [System tray](tray.md) | `tray` | Right or control center | `tray` | `tray` |
| [Clipboard history](clipboard.md) | `clipboard` | Right or control center | `clipboard` | — |
| [Power profiles](power.md) | `power-profiles` | Bar, control center or battery panel | `power-profiles` | `power-profiles` |
| [Wallpaper](display.md) | `wallpaper` | Desktop background | — | — |
| [On-screen display](display.md) | `osd` | Volume or brightness change | — | — |

[Choosing what runs in the background](../configuration/cookbook.md) · [All configuration fields](../configuration/fields.md) · [Command line](../integration/cli.md)
