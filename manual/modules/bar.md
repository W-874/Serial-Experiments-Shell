# Bar, clock and workspaces

[简体中文](bar.zh-CN.md) · [Manual](../README.md) · [Modules](README.md) · [Control center](panels.md) · [Multiple monitors](display.md)

The bar sits at the top of each display. It normally reserves 26 logical pixels for itself, so maximized windows start just below it. The bar leaves keyboard focus with your application until you open a panel.

![Workspace, centered clock and volume on a short bar](../../assets/screenshots/live-minimal.png)

## Arrange the bar

Move any bar item between `left`, `center` and `right`. Use each item once. Several items can share the center. Click targets and panels follow them. On narrow screens the title and media label shrink first. Extra tray items go into the tray menu. Use `iconOnly` to hide percentages and `layout.enable = false` to free the space above your windows.

```toml
[modules.clock]
format = "%H:%M"

[layout]
height = 30
left = ["clock", "audio"]
center = ["workspaces"]
right = ["tray", "network", "power"]
iconOnly = ["network"]
```

## Mouse controls

- Click a panel button again on the same screen, or click empty space on the bar, to close the panel.
- Scroll over volume or brightness to change it by two percentage points. Middle-click volume to mute or unmute. The microphone button switches mute on a single left click.
- Right-click Wi-Fi or Bluetooth for the power prompt when the device allows it.

## Clock

The clock uses local time. Set `modules.clock.format = "%H:%M:%S"` for seconds. The two lines below give you a clock that opens a local calendar on click. Set `modules.calendar.enable = false` to turn the calendar off. Media and notifications each need their own declaration.

```toml
[layout]
center = ["clock"]
```

## Workspaces

The accent color marks the active workspace. The warning color marks an urgent window on another workspace. If all the markers won't fit, the visible group follows the active workspace.

Hover over a clickable marker for its name. Click to close any panel and request a switch. The highlight moves when the compositor confirms it. The markers are passive in read-only mode and on compositors that only report workspace state. Set up keyboard switching, window moves and workspace creation in the compositor.

## Window title

The title follows the active window reported for each output. SES can use the application ID if the title is empty. With no usable label the space stays blank. Hover over a title to read it. Clicking it doesn't switch windows.

When presenting, you can hide both the title and workspace names on the projector. Replace `HDMI-A-1` with its name from `ses stats`. To hide titles everywhere, set `window-title = false` under `[modules]`.

```toml
layout.left = ["workspaces", "window-title"]
outputs.HDMI-A-1.layout.left = ["launcher"]
```

If either part is missing on a wide screen, see [compositor support](../integration/compositors.md). A compositor may provide only one of the two. The [troubleshooting guide](../getting-started/troubleshooting.md) explains how to tell.
