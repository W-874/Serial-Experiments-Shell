# Notifications, history and Do Not Disturb

[简体中文](./notifications.zh-CN.md) · [Modules](./README.md) · [Configuration](../configuration/README.md) · [CLI and IPC](../integration/cli.md)

## Notification service

**Off by default.** Enable this if SES should receive desktop notifications from applications in your session. It can run with the bar hidden. For the minimum setup, add the following to your configuration and reload SES.

```toml
[modules]
notifications = true
```

Use a native daemon with access to the session D-Bus. SES accepts a single local `unix:` address in `DBUS_SESSION_BUS_ADDRESS`, or tries `$XDG_RUNTIME_DIR/bus` if the variable is unset. SES needs permission to own `org.freedesktop.Notifications` and receive calls at `/org/freedesktop/Notifications`. It needs no root privileges. Read-only mode (`--read-only` or `services.readOnly = true`) prevents hosting. Mock mode uses sample notices.

Only one server can own this name on a session bus, even across displays. SES leaves an existing server in place, reports `unavailable` and watches for the name to become free. It can acquire the name later. Keep `modules.notifications = false` if another shell should always handle notifications. SES cannot import that server's history.

SES advertises the freedesktop Notifications 1.3 capabilities `body` and `actions`. Text is plain. SES ignores supplied icon paths, image data and URLs. The app name, summary and body are limited to 96, 256 and 512 characters. Treat names and buttons as claims made by the sending app. An action sends `ActionInvoked` back to that connection and can have real effects in the app. Only the originating connection may replace or withdraw an active ID. Identical messages without a replacement ID create separate entries.

### Check delivery

From the daemon's display, run `ses get notifications --json` and check for `mode` set to `native` and `status` set to `ready`. Close the hub. If you have libnotify's `notify-send` tool, try the following with the default settings. Expect a brief popup followed by a readable, expired entry in history.

```sh
notify-send -t 2000 'SES test' 'Open history after two seconds'
sleep 3
ses open notifications
```

Use `ses toggle notifications` for a compositor binding and `ses close` to close just the panel. `ses subscribe notifications --json` follows changes. When ready, `count` includes expired entries, `active` counts live ones, `quiet` reports Do Not Disturb and `popup` indicates a pending popup. That flag does not guarantee it fits on screen. The local IPC topic omits message contents and action keys. There are no CLI commands to invoke actions, clear history or toggle quiet mode.

## Notification history

Click the clock to open the hub, or use `ses open notifications` for the list alone. `notifications` cannot be placed directly in a bar array. The newest entries come first. The list shows up to four rows at a time, or two alongside the hub player. Low urgency uses the secondary color and critical urgency uses the danger color.

- **Mouse.** Scroll over the list. Click a row or a popup's text to read details. On a live entry, select **打开** for the app's default action if offered, or choose a named action. Details show up to eight named actions and the popup shows up to two. An action normally removes the entry. A `resident` entry stays and its popup closes.
- **Keyboard.** In the panel, move with Tab, Shift+Tab or ↑/↓. Use Page Up/Down with a row focused to scroll, Enter or Space to activate a focused control, and Esc to go back or close. Popups never take keyboard focus.
- **Remove.** Press Delete on a focused row, click **移除** in details or use the popup's close button. The trash button (**清空通知**) clears the whole list, including active notices. These operations cannot be undone. Closing the panel keeps the list.

History lives in memory while SES owns the service. Normal expiry leaves readable text without actions. Expired `transient` notices, withdrawals and dismissals leave no history row. `notifications.historyLimit` defaults to 50 entries (1–200), counting live and expired together. SES trims the oldest expired entry first, then the oldest live one if needed. Lowering the limit trims immediately. Disabling the service, losing ownership or exiting discards the list.

## Do Not Disturb and popup timing

For a presentation, start in quiet mode and keep a shorter history. The moon button (**勿扰**) can restore popups during the session.

```toml
[modules]
notifications = true

[notifications]
historyLimit = 15
timeoutMs = 3500
quiet = true
popups = true
```

- `quiet` defaults to `false`. Click the moon or focus it and press Enter. Toggling clears the current popup. Turning quiet mode off does not replay missed popups. A reload that changes the configured `quiet` value resets the temporary choice. A new service starts with the configured value.
- `popups` defaults to `true`. Set it to `false` for history only, even if the moon is off. Both switches suppress overlays for all urgencies, including critical. Neither stops collection or hides history from someone at your screen. Clear the list before sharing it.
- `timeoutMs` defaults to 5000 ms (500–60000). With a client timeout of `-1`, ordinary notices use this expiry and critical or `resident` notices stay active. A client timeout of `0` means no expiry and a positive value sets the lifetime in milliseconds. Popups last at most `timeoutMs`, less if the entry expires sooner. Changes to this setting apply to new submissions.

SES shows only the latest popup, at the upper right of the active output below the bar. It waits for bus events and the next expiry deadline. A bounded queue and batched updates limit work during bursts. A full queue can reject calls with `LimitsExceeded`.

## When something is missing

| Symptom | Check and recover |
|---|---|
| The hub has no notification section | Check the direct panel and `ses stats` for the mode. Check session bus access and the current owner, for example with `busctl --user status org.freedesktop.Notifications` if installed. Choose one server in session startup and recheck `ready`. |
| History grows but no popup appears | Check both switches. Close the hub, notification, power, lock, clipboard, network or Bluetooth panel and finish pending prompts. SES also skips overlapping or oversized popups. Send a fresh test notice. |
| Details close or buttons disappear | Expiry, replacement or a new notice can invalidate a selection. Reopen the row and check it is still active. SES rejects stale actions. |
