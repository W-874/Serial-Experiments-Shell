# Hub, calendar and control center

[简体中文](panels.zh-CN.md) · [Modules](README.md) · [Bar and clock](bar.md) · [Configuration](../configuration/README.md)

Use the **hub** for the calendar, current media and notifications. Use the **control center** for device controls and shortcuts. Both open on demand in the same Wayland daemon and work without a bar. They need the [layer-shell interfaces](../integration/compositors.md) and access to your session's input seat for interaction. The contents determine which other services and permissions are needed.

## Moving around a panel

- Click the time or run `ses open hub`. A second `open` on the same output keeps that panel open. `ses toggle hub` closes it if open there. Opening a different panel replaces the previous one, even across outputs. Use `--output` with a name from `ses stats` to select a screen explicitly.
- Click a row or icon to activate it. Wheel over a long panel to scroll, over a slider to adjust it, or over notification rows to move through history. Outside clicks normally close the panel. Use Esc to go back one level or close the root panel. `ses close` closes the entire panel.
- The panel requests exclusive keyboard focus. In ordinary lists, Tab and Shift+Tab or Up and Down move focus, Home and End reach the first and last target, and Enter or Space activates the focused target. With no selection, Enter first focuses a target. Page Up and Page Down scroll long panels. Search fields and special controls have [their own keys](launcher.md).
- If keys stay in the terminal, check `keyboardFocus` and `panelOutput` in `ses stats`. If typing in the terminal stops, return focus with Esc. Configure global bindings in your compositor. The `keyboard` entry below has no effect on input focus.

## Hub

The hub uses `modules.clock`, enabled by default. It has no separate `modules.hub` switch. Click the time or run `ses open clock` or `ses open hub`. An enabled calendar, media module or available notification module gives the hub something to open. If none qualify, the clock can still show the time and `ses open hub` returns `unavailable`. Disabling `clock` disables the hub, while direct section commands continue to work.

This standalone hub shows the calendar and any current player, without taking over notification delivery.

```toml
[bar]
enable = false

[modules]
notifications = false
```

The following variant enables all three sections and keeps notification popups off. **Use it only if you want SES to host notifications.** The host can acquire the service name when it becomes free. Turning off popups leaves history enabled.

```toml
[bar]
enable = false

[modules]
clock = true
calendar = true
media = true
notifications = true

[notifications]
popups = false
historyLimit = 12
```

| Section | Appearance and cost | If it is missing |
|---|---|---|
| [Media](media.md) | On by default. Reads MPRIS on the session bus while the hub needs it. A ready track adds playback controls. A playing track with position data can schedule progress updates. | Run `ses open media` to isolate the player. A player with no track leaves the hub section empty. |
| [Notifications](notifications.md) | Off by default. Hosting and history can stay active with the panel closed. A ready host shows up to two entries below a player or four without one. | Check `ses open notifications` and service ownership. The hub omits this section in read-only mode or when the host is unavailable. |
| Calendar | On by default. Uses the system date locally. | Check `modules.calendar` and try `ses open calendar`. |

When the calendar shares the hub with other content, the sections sit side by side at 720 logical pixels or wider and stack at smaller widths. Use Page Up or Page Down to reach clipped content. With no content visible the hub can show an empty-player or service message. The combined panel can expose media titles and recent messages on a shared display. Use the calendar alone when presenting.

## Calendar

Use `ses toggle calendar` for the month grid without the player or notification list. This configuration keeps that direct panel but removes the clock button and hub.

```toml
[modules]
clock = false
calendar = true
```

The grid starts on Monday, highlights today and fits six-week months. Click the arrows or press Left and Right for the previous or next month. With a media seek bar focused, those keys seek instead. Click the year/month heading to return to the current month. Keyboard users can focus that heading with Tab and press Enter. The date cells are informational. There is no event editor, account sync, network dependency or IPC date topic.

The clock and calendar share the minute timer. Open the calendar and check `timers.minute` in `ses stats` if the current day looks wrong. Verify local time and check for `--fixed-time`. The [clock guide](bar.md#clock) shows how to make the calendar the only hub section.

## Control center

`modules.control-center` is on by default. The following bar gives all the right-hand space to a single button. Click it or run `ses toggle control-center`. Its contents are computed separately for each output using the entries that actually fit.

```toml
[bar]
right = ["control-center"]
```

The next layout keeps network and audio on the bar, lists brightness and battery first among collected controls and gives the microphone and lock fixed buttons.

```toml
[bar]
right = ["network", "audio", "control-center"]

[controlCenter]
autoCollect = true
pinned = ["microphone", "lock"]
order = ["brightness", "battery"]
exclude = ["display", "keyboard", "night-light"]
```

| `[controlCenter]` field | Default and effect |
|---|---|
| `pinned` | `["microphone", "night-light", "display", "keyboard", "lock"]`. Eligible items appear as fixed icons, including ones also on the bar. A visible tray is never duplicated. |
| `autoCollect` | `true`. Adds eligible controls missing from the visible bar as rows above the pinned icons. With `false` only pinned icons remain. |
| `order` | `[]`. Puts named automatic rows first. Remaining items follow the order below. |
| `exclude` | `[]`. Omits entries from this panel only. An ID in both `pinned` and `exclude` rejects the configuration. |

The three lists accept these IDs in any order. Their fallback order is `bluetooth`, `network`, `audio`, `brightness`, `battery`, `power`, `nearby`, `microphone`, `night-light`, `display`, `keyboard`, `lock`, `tray` and `clipboard`. Repeated candidates appear once. Disabled modules are skipped. An empty collection hides the button, and opening the panel by command can show `暂无可用操作`. Check visibility, `pinned`, `autoCollect` and the module switches before diagnosing a service failure.

Opening the panel requests the observations its rows and icons need. A missing service can leave a status row. Read-only mode limits actions. An inactive radio can still have an entry. Network and device labels may be private. To avoid showing them, disable automatic collection and pin only the desired shortcuts.

- On a collected audio or brightness row, click the leading icon for details or drag the track. The wheel or Left and Right on a focused slider request two-point steps. The microphone shortcut toggles mute when available.
- Select a device row to open its details when available. Use the back arrow or Esc to return. Lock leads to [confirmation](session.md). Each underlying service enforces its own permissions. The control center has no aggregate IPC topic.

## Display and keyboard hints

`modules.display` and `modules.keyboard` default to `true` and are pinned. Put them on the right for direct access or keep them inside `ses open control-center`. Click an entry or focus it in the control center and press Enter. Use Esc to return.

```toml
[bar]
right = ["display", "keyboard"]
```

- **Display** opens a message directing you to the compositor for monitor arrangement. For different bars, backgrounds or overlays, use [per-output settings](display.md).
- **Keyboard** opens a message directing you to the compositor for layout settings. For input method support in text fields, see the [launcher](launcher.md).

These entries display static guidance. They do not query devices, capture keystrokes outside a panel, change layouts or open settings applications. They add no device service, permission or ongoing subscription. Neither is a CLI panel or an observation topic. If you expected a settings screen, use your compositor's configuration. Disable these IDs globally to remove both hints, including from automatic collection.

## Night light simulation

`modules.night-light` defaults to `true`, but only a writable `--mock` daemon provides a toggle. The native backend and read-only mode hide it. There is no gamma protocol, color temperature schedule, hardware change, dedicated IPC topic or direct night-light panel. Use your compositor or a separate color temperature tool for real adjustments.

This mock layout puts the toggle on the bar. Click it to change the simulated state. You can also focus the night light in `ses open brightness` or `ses open control-center` and press Enter. The state is local to the simulation. It needs no additional service, permission or timer.

```toml
[bar]
right = ["night-light", "brightness", "control-center"]
```

To keep these three controls only in the control center and test it without any bar, use this variant with `--mock`. If the moon icon is missing, check `services.mode` in `ses stats` and verify that read-only mode is off.

```toml
[bar]
enable = false

[controlCenter]
autoCollect = false
pinned = ["display", "keyboard", "night-light"]
```

## Nearby demo

`nearby` is an in-process list demonstration. The extension is off by default. Enabling `modules.nearby` alone has no effect. Start from the [working example](../../examples/nearby.toml) and its [sample snapshot](../../fixtures/nearby.json). Run these commands from the checkout to check the inputs and preview a selection without starting the daemon. Choose an unused PNG filename.

```sh
ses check-config --config examples/nearby.toml
ses render nearby-select --config examples/nearby.toml --out nearby-preview.png
```

For the smallest setup, keep just the `[extensions.nearby]` table from the example. In a file under `examples/`, use `enable = true` and `snapshot = "../fixtures/nearby.json"`. The path is relative to the selected TOML. The full example adds a bar button. To show the demo as a fixed shortcut instead, replace that example's `[bar]` table with the following tables and retain the extension settings.

```toml
[bar]
right = ["control-center"]

[controlCenter]
autoCollect = false
pinned = ["nearby"]
```

Use `ses open nearby` with a daemon running that configuration. Click a row or select it with Tab and Enter. Enabling the sample visibility toggle changes the shared in-memory state for ten minutes. Choosing a device opens a simulated confirmation with a five-second deadline. Esc cancels. If it times out, choose the row again. Closing the panel cancels a pending selection.

SES reads a local, readable [component snapshot](../../crates/components/src/lib.rs) with `v = 1`, `type = "snapshot"`, `id = "nearby"`, a positive `rev` and unique item actions. The file is limited to 16 KiB and 32 items. It can expose any labels you put in it. Use synthetic names. No devices are discovered and no files are sent. There is no transport daemon, network permission or observation topic. All outputs share one session.

For a rejected load, check the path, size, JSON and action IDs with `ses check-config`. The retry control on an invalid live snapshot restores the loaded sample. Use `ses reload` after editing the snapshot file on disk. `modules.nearby = false` suppresses the extension even with a snapshot configured.
