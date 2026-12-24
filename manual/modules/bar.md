# Bar, clock and workspaces

[简体中文](bar.zh-CN.md) · [Manual](../README.md) · [Modules](README.md) · [Control center](panels.md) · [Multiple monitors](display.md)

The bar sits at the top of each display. It normally reserves 26 logical pixels for itself, so maximized windows start just below it. The bar leaves keyboard focus with your application until you open a panel.

![Workspace, centered clock and volume on a short bar](../../assets/screenshots/live-minimal.png)

## Arrange the bar

Move items between `left`, `center` and `right`. Lists keep their order. Each item can appear once on the bar. An omitted region accepts default placements. An explicit `[]` keeps it empty. To hide an enabled button while keeping a shortcut, put it in `layout.hidden`. Hiding a name alone never starts a service.

```toml
version = 2
[modules.clock]
format = "%H:%M"

[layout]
height = 30
left = ["clock", "audio"]
center = ["workspaces"]
right = ["tray", "network", "power"]
iconOnly = ["network"]
```

On a narrow screen, SES can shorten text, hide percentages and fold tray icons into a menu. To always hide the network percentage, list `"network"` in `layout.iconOnly`. Use `layout.enable = false` to free the space above your windows.

## Mouse controls

- Click a panel button again on the same screen, or click empty space on the bar, to close the panel.
- Scroll over volume or brightness to change it by two points per step. Small trackpad motions accumulate on the current control. Middle-click volume or left-click the microphone to toggle mute.
- Right-click Wi-Fi or Bluetooth for the power prompt when the device allows it.

## Clock

This file shows a local 24-hour clock. Click it to open the calendar. Disable that view with `modules.calendar.enable = false`. Media and notifications each need their own declaration.

```toml
version = 2
[layout]
center = ["clock"]
```

Set `modules.clock.format` to `"%I:%M %p"` for 12-hour time, `"%H:%M:%S"` for seconds, or `"%F %a %H:%M"` for a date and weekday. A minute clock updates once per minute. A format with seconds, including `%T`, updates once per second. SES looks at `LC_ALL`, `LC_TIME` and `LANG`, in that order, for Chinese or English weekdays. Set `modules.calendar.weekStart = "sunday"` for a Sunday-first grid.

For a date and time in the center, with a Sunday-first calendar on click, use this layout.

```toml
version = 2
layout.center = ["clock"]
layout.hidden = ["calendar"]
modules.clock.format = "%F %a %I:%M %p"
modules.calendar.weekStart = "sunday"
```

## Workspaces

The accent color marks the active workspace. The warning color marks an urgent window on another workspace. If all the markers won't fit, the visible group follows the active workspace.

Hover over a clickable marker for its name. Click to close any panel and request a switch. The highlight moves when the compositor confirms it. The markers are passive in read-only mode and on compositors that only report workspace state. Set up keyboard switching, window moves and workspace creation in the compositor.

## Window title

The title follows the active window reported for each output. SES can use the application ID if the title is empty. With no usable label the space stays blank. Hover over a title to read it. Clicking it doesn't switch windows.

When presenting, you can hide both the title and workspace names on the projector. Replace `HDMI-A-1` with its name from `ses stats`. To hide titles everywhere, set `modules.window-title.enable = false`.

```toml
version = 2
layout.left = ["workspaces", "window-title"]
outputs.HDMI-A-1.layout.hidden = ["workspaces", "window-title"]
outputs.HDMI-A-1.layout.left = ["launcher"]
```

If either part is missing on a wide screen, see [compositor support](../integration/compositors.md). A compositor may provide only one of the two. The [troubleshooting guide](../getting-started/troubleshooting.md) explains how to tell.
