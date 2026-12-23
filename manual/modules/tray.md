# System tray

[简体中文](./tray.zh-CN.md) · [Modules](./README.md) · [Configuration](../configuration/README.md) · [CLI and IPC](../integration/cli.md)

The tray displays status icons and menus published by running applications. **It is off by default.** A native, writable daemon can host items. Read-only mode (`--read-only` or `services.readOnly = true`) and mock mode disable hosting. The tray is independent of [desktop notifications](./notifications.md).

## Enable and place the tray

For a minimal tray on the right of the bar, use the following configuration and open an app that provides a StatusNotifierItem. The tray occupies no space until there is an eligible item. Arrays replace the whole region, so include other buttons you want to keep.

```toml
[modules]
tray = true

[bar]
right = ["tray"]
```

The next example shows up to four application icons on the default bar. On `DP-1`, the control center collects the tray instead. Replace `DP-1` with an exact output name from `ses stats`.

```toml
[modules]
tray = true

[tray]
maxItems = 4

[bar]
right = ["tray", "audio", "control-center"]

[outputs."DP-1"]
right = ["audio", "control-center"]

[controlCenter]
autoCollect = true
order = ["tray"]
```

- `tray.maxItems` defaults to 64 (integer, 1–64). It limits visible app icons on each bar. Extra items go behind a right arrow labelled **更多应用**. With five items and the example above, a wide bar shows four icons plus the arrow.
- Each cell takes 28 logical pixels. A narrow bar can fold more icons, show just the arrow or drop the tray entirely. The control center can collect a missing tray unless excluded. A visible tray is skipped there even if pinned. Each output computes its own layout.
- Enabling the module starts the background host even when the bar is hidden. Use `modules.tray = false` to release it.

## Session bus and coexistence

SES needs access to your session D-Bus, permission to own a host name, register it and call the publishing applications. No root access is needed. SES accepts a single local `unix:` address in `DBUS_SESSION_BUS_ADDRESS`, or tries `$XDG_RUNTIME_DIR/bus` if it is unset. SES looks for `org.kde.StatusNotifierWatcher` first, then `org.freedesktop.StatusNotifierWatcher` at `/StatusNotifierWatcher`. It registers with the first existing watcher. When neither exists, it tries to provide both names without replacing another owner.

Multiple hosts can show the same apps. Keep the module off if another panel should be the only host. If SES is the watcher, disabling it also releases the watcher names. Applications may need to register again. SES supports the KDE and freedesktop StatusNotifierItem interfaces and `com.canonical.dbusmenu` (DBusMenu). Legacy XEmbed-only icons need a separate solution.

## Using icons and menus

Hover over a bar icon to see its title. SES hides `Passive` items and underlines those reporting `NeedsAttention`. Without a usable image it falls back to the first non-space character of the title.

| Task | Interaction |
|---|---|
| Open a menu | Left- or right-click an icon with a DBusMenu. Click the same icon again to close. Click the overflow arrow for the remaining apps. |
| Use an item without a DBusMenu | Left-click sends `Activate` unless `ItemIsMenu` requests a context menu. Right-click sends `ContextMenu`. The app controls the result. SES sends coordinates (0, 0) because Wayland does not expose a global pointer position. |
| Send an app-specific command | Middle-click sends `SecondaryActivate`. The wheel over a tray item sends vertical `Scroll`, including over an overflow row. An app may ignore either request. |
| Navigate a panel | Use ↑/↓ or Tab/Shift+Tab to focus, Home/End to reach the ends and Enter or Space to activate. → requests a focused item's menu or opens a submenu. Click a labelled row to select it. Disabled rows cannot be activated. |
| Change or leave a menu | With a visible icon's menu open, Page Up/Down cycle among visible icons with menus if there are several. ← or Esc backs out one level, returns to overflow for a folded item or closes the menu. Click the back heading when present. |

## CLI and IPC

```sh
ses get tray --json
ses open tray
ses close
```

When ready, `count` includes folded items and excludes `Passive` items. `attention` and `icons` count attention requests and available images. `menu`, `entries` and `canBack` describe the current DBusMenu. Use `ses subscribe tray --json` to follow changes. These reports omit titles and menu labels. IPC offers no command to invoke an arbitrary menu item.

`ses open tray` opens overflow if there are hidden items on that output. Otherwise it prefers the first app with a DBusMenu. If none has one, SES requests the first app's context menu, which can leave the SES panel closed. With no items, opening returns `unavailable`. Bind `ses toggle tray` to a compositor shortcut or add `--output DP-1` to target an output.

## Privacy, cost and troubleshooting

Titles, icons and menu labels come from applications and can expose activity on a shared screen. Menu selections are real commands sent to the app. SES ties each item to its bus owner and discards stale menu targets. It ignores application-provided theme paths. Apart from named theme icons and supplied pixmaps, only restricted user-owned PNG exports under `$XDG_RUNTIME_DIR/tray-icon/tray-icon-*.png` are accepted.

SES follows D-Bus signals, combines bursts of changes and tracks up to 64 registrations. It resolves named icons as needed. DBusMenu loads one level at a time, examining up to 128 children per level with a maximum of eight levels including the root. Closing releases the menu rows and their subscriptions.

| Symptom | Check and recover |
|---|---|
| No icons | Check `ses stats` for mode and `ses get tray --json` for readiness. Check session bus access. If the tray is ready with zero items, check for a StatusNotifierItem on the same bus and see whether the app reports `Passive`. Enable the app's tray option if available. |
| Count is positive but icons are absent | Compare `outputs[].trayVisible` in `ses stats` with `count`. Check `bar.right`, output overrides, overflow and control center exclusions. Use `ses open tray` to reach folded items. If letters appear, check the local icon theme or the app's exported image. |
| Empty or disappearing menu | An app may lack a menu, change its layout or lose its bus name. Reopen after it stabilizes. Unlabelled actions are hidden. After a timeout, check the app's state before repeating an action. |
