# Bar, clock and desktop information

[简体中文](bar.zh-CN.md) · [Modules](README.md) · [Configuration](../configuration/README.md) · [Multiple outputs](display.md)

## Start with the time

The bar is enabled by default. SES puts one top layer on each enabled output and asks the compositor to reserve its height. Run it as your session user with access to `wl_compositor`, `wl_shm` and `zwlr_layer_shell_v1`. Without layer-shell the daemon cannot start. An offline render still works.

Save this as `bar.toml` to show just the local time. This changes the visible entries. The [clock recipe](../../examples/configs/clock.toml) also disables all modules except the clock and calendar.

```toml
[bar]
left = []
center = ["clock"]
right = []
```

Check the file and preview the bar without connecting to your display. The preview uses simulated data and a fixed time. Choose an unused PNG filename.

```sh
ses check-config --config bar.toml
ses render bar --config bar.toml --out bar-preview.png
```

In a spare Wayland session, start `ses daemon --config bar.toml`. Expect the clock at the top center. A second bar can reserve additional space. Use `ses stats` from another terminal on the same display to check `outputs[].bar`. If the bar is absent, verify the output name, global and per-output `enable` settings and layer-shell support. `ses quit` stops this display's SES instance.

## Arrange the bar

| Field in `[bar]` | Default | Constraints |
|---|---|---|
| `enable` | `true` | `false` removes the bar and its reservation. Independent panels and background roles remain available. |
| `height` | `26` | 20–64 logical pixels. The bar stays on the top edge. |
| `left` | `launcher`, `workspaces`, `window-title` | Use any subset in your preferred order. |
| `center` | `clock` | `["clock"]` or `[]`. |
| `right` | `bluetooth`, `network`, `audio`, `brightness`, `battery`, `control-center`, `power` | Accepts `control-center` and [collectable IDs](panels.md#control-center). |
| `iconOnly` | `[]` | Suppresses percentages for `network`, `audio`, `brightness` or `battery`. Actions and hover hints remain. |

Lists replace defaults. Each entry can appear once across the three regions. The separate `iconOnly` list also rejects duplicates. For a laptop, keep battery percentage visible and let the [control center](panels.md#control-center) collect omitted controls.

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

SES measures each output separately. The clock keeps its center position. The title gets the remaining left-hand space after the launcher and whole workspace cells. On the right, the tray can fold into overflow, percentage labels disappear from left to right and then entire actions drop out. To recover a missing button, shorten `right` or use its direct panel command. An empty tray, an unsupported battery and unavailable desktop data can also leave gaps in your expected layout.

Hover over a target for about half a second for its hint. Left-click a panel button to open it or click it again on the same output to close it. A click on unused bar space closes the panel. Scrolling over volume or brightness requests a two-point adjustment, middle-clicking volume toggles mute and right-clicking a radio opens its power prompt when permitted. The [microphone](audio.md#microphone) button toggles mute directly. Review device and network names before taking screenshots.

The bar takes no keyboard focus. Bind panel commands in your [compositor](../integration/compositors.md). SES redraws on changes and reuses undamaged areas. Even a button lost to narrow-screen layout can still request data if it remains in the configured `right` list. Remove the ID from that list and check other consumers, including OSD and IPC subscriptions, to reduce work.

## Clock

`modules.clock` defaults to `true`. The fixed 24-hour `HH:MM` display uses the local system clock without a calendar service, network access or extra permission. SES schedules the next minute boundary while a bar needs the time or an open hub or calendar needs the date. If time appears frozen, check `timers.minute` in `ses stats`, the system time zone and whether the daemon started with `--fixed-time`.

Click the time or use `ses toggle hub`. The panel accepts `clock` and `hub` and reports `clock` in IPC replies. It can reveal track names and notifications. To keep the click limited to the calendar, use the following configuration. For a clock with no click action, also disable `calendar`. The time remains visible and opening the hub reports `unavailable`. See [calendar keys and hub sections](panels.md#hub).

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

`modules.workspaces` is on by default. With this small bar, each output shows its own workspace markers and title when available.

```toml
[bar]
left = ["workspaces", "window-title"]
center = []
right = []
```

The active marker uses the accent color. Urgent inactive workspaces use the warning color. When space is short, the visible set follows the active workspace. Hover over an actionable marker to see its name. Left-click requests activation, closes the open panel and waits for the compositor's state update. Read-only mode or a missing activation capability leaves the markers passive. SES provides no workspace management panel, IPC topic or keyboard cycling shortcut. Configure switching keys, workspace creation and window movement in the compositor.

## Window title

`modules.window-title` is also on by default. The title follows the active window on each output as reported by the adapter. An empty title can fall back to the application ID. On niri an active workspace without a usable label shows `Desktop`. On generic Wayland the entry disappears without a matching activated window. Hover for the title hint. There is no window action, keyboard command, panel or IPC topic for this entry.

Titles and workspace names can disclose documents, websites or project names. This example keeps both on the laptop and removes them from the presentation output. Replace the name with one from `ses stats`. Use `modules.window-title = false` to turn off title display everywhere.

```toml
[compositor]
adapter = "auto"

[bar]
left = ["workspaces", "window-title"]

[outputs."HDMI-A-1"]
left = ["launcher"]

[services]
readOnly = true
```

## Check the desktop source

Both entries use the same `compositor.adapter`. SES needs access to this session's Wayland globals or niri socket. The compositor decides which data and actions to expose.

- `"auto"` tries an absolute `NIRI_SOCKET` that points to a socket. An unsuccessful initial connection or handshake falls back to Wayland. A confirmed niri connection retries after disconnection.
- `"niri"` retries an absolute socket path even when it is temporarily unavailable. Without an absolute path SES uses Wayland. The niri adapter reads `EventStream` and sends `FocusWorkspace` by ID on a separate connection.
- `"wayland"` uses `ext_workspace_manager_v1` for workspace groups and `zwlr_foreign_toplevel_manager_v1` for activated windows. These capabilities are independent. A compositor can show workspaces without allowing activation or provide titles without workspaces.

Inspect `compositor`, `outputs[].workspaces`, `activeWorkspace` and `hasTitle` in `ses stats`. Check the protocol support and session environment if the entries stay empty on a wide output. The client subscribes on demand. An active-output OSD can also need focus data. Removing titles on only one output still leaves other consumers. With no title consumer SES discards window labels, although the niri event stream can still carry them.
