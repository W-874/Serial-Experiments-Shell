# Modules

[简体中文](README.zh-CN.md) · [Manual](../README.md) · [Configuration](../configuration/README.md) · [CLI and IPC](../integration/cli.md)

Start with the [clock and calendar](../../examples/configs/clock.toml) for a small bar, [standalone panels](../../examples/standalone.toml) to keep your current bar, or the [daily desktop](../../examples/daily.toml) to try the full shell. The last example enables clipboard history, notifications, the tray and wallpaper. Check who already provides those roles before starting it.

## Find a module

Use the ID in `[modules]`. **Default** describes the configuration before checking the backend, devices and permissions. **Panel** gives the argument to `ses open` or `ses toggle`. **Topic** gives the argument to `ses get` or `ses subscribe`. A dash means that interface is absent.

| Guide and ID | Default | Entry point | Panel | Topic |
|---|---|---|---|---|
| [Launcher](launcher.md) and [desktop actions](launcher.md#desktop-actions) · `launcher` | On | Left | `launcher` | — |
| [Workspaces](bar.md#workspaces) · `workspaces` | On | Left | — | — |
| [Window title](bar.md#window-title) · `window-title` | On | Left | — | — |
| [Clock](bar.md#clock) and [hub](panels.md#hub) · `clock` | On | Center | `clock` or `hub` | — |
| [Calendar](panels.md#calendar) · `calendar` | On | Hub | `calendar` | — |
| [Media and MPRIS](media.md) · `media` | On | Hub | `media` | `media` |
| [Notifications](notifications.md), [history](notifications.md#notification-history) and [do not disturb](notifications.md#do-not-disturb-and-popup-timing) · `notifications` | Off | Hub and popups | `notifications` | `notifications` |
| [Bluetooth](radios.md#bluetooth) · `bluetooth` | On | Right | `bluetooth` | `bluetooth` |
| [Network](radios.md#network) · `network` | On | Right | `network` | `network` |
| [Audio](audio.md) and [per-app volume](audio.md#per-application-volume) · `audio` | On | Right | `audio` | `audio` |
| [Microphone](audio.md#microphone) · `microphone` | On | Control center | `microphone` | `microphone` |
| [Brightness](power.md#brightness) · `brightness` | On | Right | `brightness` | `brightness` |
| [Battery](power.md#battery) · `battery` | On | Right | `battery` | `battery` |
| [Power profiles](power.md#power-profiles) · `power-profiles` | Off | Battery panel | `power-profiles` | `power-profiles` |
| [Control center](panels.md#control-center) · `control-center` | On | Right | `control-center` | — |
| [Session menu](session.md#session-menu) · `power` | On | Right | `power` or `session` | `session` |
| [Lock request](session.md#lock-requests) · `lock` | On | Control center and session menu | `lock` | — |
| [Display hint](panels.md#display-and-keyboard-hints) · `display` | On | Control center | — | — |
| [Keyboard hint](panels.md#display-and-keyboard-hints) · `keyboard` | On | Control center | — | — |
| [Night light simulation](panels.md#night-light-simulation) · `night-light` | On, mock only | Control center and brightness panel | — | — |
| [Nearby demo](panels.md#nearby-demo) · `nearby` | Extension off | Control center if enabled | `nearby` | — |
| [System tray](tray.md) · `tray` | Off | Right or control center | `tray` | `tray` |
| [Clipboard history](clipboard.md) and [privacy](clipboard.md#clipboard-privacy) · `clipboard` | Off | Right or control center | `clipboard` | — |
| [On-screen display](display.md#on-screen-display) · `osd` | Off | Level changes | — | — |
| [Wallpaper](display.md#wallpaper) · `wallpaper` | Off | Background layer | — | — |

The [bar](bar.md#arrange-the-bar) has its own `[bar]` table. [Multiple outputs](display.md) use named `[outputs]` entries. The [hub and control center](panels.md) serve different purposes. Click the time for your calendar, player and notifications. Use the control center for device controls and shortcuts.

## Show, hide or disable

- Removing `audio` from `bar.right` leaves its panel available. Automatic collection can put it in the control center. Excluding it there still permits `ses open audio`.
- Setting `modules.audio = false` disables that module everywhere. `microphone` has its own switch, even though the two share a sound server.
- Setting `bar.enable = false` keeps independent panels and enabled background roles. A hidden icon does not stop clipboard collection or release a notification service name.
- A module can be idle until an output, panel, OSD or IPC client needs it. Check `ses stats` for the running instance and see the [configuration guide](../configuration/README.md) for file selection and reload rules.

Each TOML block is valid as a separate file. When combining examples, merge keys into existing tables and keep any required asset settings. When trying an unfamiliar setup, use a spare Wayland session. `--mock` simulates devices but still creates real Wayland surfaces. `--read-only` limits native actions but can still display private titles, wallpaper and level changes.
