# Bar, clock and workspaces

[简体中文](bar.zh-CN.md) · [Manual](../README.md) · [Modules](README.md) · [Control center](panels.md) · [Multiple monitors](display.md)

The bar sits at the top of each display. It normally reserves 26 logical pixels for itself, so maximized windows start just below it. The bar leaves keyboard focus with your application until you open a panel.

![Workspace, centered clock and volume on a short bar](../../assets/screenshots/live-minimal.png)

## Arrange the bar

Edit `[bar]` in [config.toml](../configuration/README.md). Each list replaces that part of the layout. Leave out a list to keep its default, or set it to `[]` to clear it. A module can appear only once across the three regions.

| Region | Default order | What fits here |
| --- | --- | --- |
| `left` | `launcher`, `workspaces`, `window-title` | Any of these in any order |
| `center` | `clock` | The clock or an empty list |
| `right` | `bluetooth`, `network`, `audio`, `brightness`, `battery`, `control-center`, `power` | The control center and its [buttons](panels.md#control-center) |

On a laptop, you might want to see the battery percentage but only icons for sound and network. This gives the microphone and lock fixed places in the control center and puts brightness and Bluetooth first in its list.

```toml
[bar]
height = 30
left = ["launcher", "workspaces", "window-title"]
center = ["clock"]
right = ["network", "audio", "battery", "control-center"]
iconOnly = ["network", "audio"]

[controlCenter]
pinned = ["microphone", "lock"]
order = ["brightness", "bluetooth"]
```

`height` accepts 20–64 logical pixels. `iconOnly` accepts `network`, `audio`, `brightness` and `battery`, each at most once. Hover for about half a second to see a description or reading.

The clock stays centered when space gets tight. The title takes the space left after the launcher and whole workspace buttons. On the right, the tray can fold up and percentage labels disappear from left to right before SES drops whole buttons. A control that no longer fits can still be in the control center or opened from a [keyboard shortcut](../integration/compositors.md).

`enable = false` under `[bar]` removes the bar and frees the reserved space. It keeps standalone panels and other enabled features.

## Mouse controls

- Click a panel button again on the same screen, or click empty space on the bar, to close the panel.
- Scroll over volume or brightness to change it by two percentage points. Middle-click volume to mute or unmute. The microphone button switches mute on a single left click.
- Right-click Wi-Fi or Bluetooth for the power prompt when the device allows it.

## Clock

The clock uses local time in 24-hour `HH:MM` format. Click it or run `ses toggle hub` for the [calendar, player and notifications](panels.md). The time and date refresh on minute boundaries while visible.

To show only the clock and open just the calendar when clicked, use this layout. Turning off `calendar` here as well leaves the time with no panel to open.

```toml
[bar]
left = []
center = ["clock"]
right = []

[modules]
calendar = true
media = false
notifications = false
```

## Workspaces

The accent color marks the active workspace. The warning color marks an urgent window on another workspace. If all the markers won't fit, the visible group follows the active workspace.

Hover over a clickable marker for its name. Click to close any panel and request a switch. The highlight moves when the compositor confirms it. The markers are passive in read-only mode and on compositors that only report workspace state. Set up keyboard switching, window moves and workspace creation in the compositor.

## Window title

The title follows the active window reported for each output. SES can use the application ID if the title is empty. With no usable label the space stays blank. Hover over a title to read it. Clicking it doesn't switch windows.

When presenting, you can hide both the title and workspace names on the projector. Replace `HDMI-A-1` with its name from `ses stats`. To hide titles everywhere, set `window-title = false` under `[modules]`.

```toml
[bar]
left = ["workspaces", "window-title"]

[outputs."HDMI-A-1"]
left = ["launcher"]
```

If either part is missing on a wide screen, see [compositor support](../integration/compositors.md). A compositor may provide only one of the two. The [troubleshooting guide](../getting-started/troubleshooting.md) explains how to tell.
