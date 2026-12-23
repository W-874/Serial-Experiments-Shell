# Notifications and Do Not Disturb

[简体中文](notifications.zh-CN.md) · [Manual](../README.md) · [Modules](README.md) · [Hub](panels.md) · [Using another shell](../getting-started/migration.md)

To have SES receive notifications, enable the module. It works even with the bar hidden. Leave it off, the default, if you want to keep your current notification server.

```toml
[modules]
notifications = true
```

Only one program can receive desktop notifications on a session bus, even if you use several displays. SES waits for the current server to exit and can take over when the name becomes free. It can't import earlier messages. Read-only mode keeps the service off.

![Download notification with a View action](../../assets/screenshots/notification.png)

## Notification history

Click the clock or run `ses open notifications` to see recent messages. To open history from a shortcut use `ses toggle notifications`. There is no separate notification button for `bar.right`.

Newest messages come first. The list shows up to four rows, or two below the player in the hub. Low urgency uses the secondary color and critical urgency uses the danger color.

- Click a row or the text of a popup for details. Scroll over the list, or select a row with Tab, Shift+Tab or Up and Down and use Page Up or Page Down.
- Select **打开** for the application's default action, when offered, or choose a named button. Press Enter or Space to activate a focused control and Esc to go back. Popups never take keyboard focus.
- Delete removes the selected row. You can also click **移除** in the details or close a popup. The trash button (**清空通知**) removes everything, including active notices. Closing the panel keeps the list.

The sender supplies the name and buttons. An action can do something in that application. A popup shows up to two named actions and details show up to eight. Using an action removes the message unless the sender marked it `resident`, in which case only the popup closes.

Clicking the text of a popup opens the notification panel. After you act on a message, the history may stay open. Press Esc to close it. `timeoutMs` limits the popup only.

Expired messages normally keep their text but lose their buttons. Expired `transient` messages, withdrawn messages and dismissed messages disappear. `historyLimit` defaults to 50 active and expired entries combined (1–200). SES trims the oldest expired entries first, then active entries if needed. Lowering the limit takes effect immediately. Disabling the service, losing the bus name or quitting clears the in-memory list.

## Do Not Disturb and popup timing

For presentations, you can start in Do Not Disturb mode and keep a shorter history. Click the moon (**勿扰**) or focus it and press Enter to bring popups back.

```toml
[modules]
notifications = true

[notifications]
historyLimit = 15
timeoutMs = 3500
quiet = true
popups = true
```

`quiet` defaults to `false`. Toggling it closes the current popup. Missed popups don't replay. Your choice lasts until the service restarts or a reload changes the configured `quiet` value.

For history alone, set `popups = false`. It defaults to `true`. Both settings suppress even critical popups. The history is still visible to anyone looking at the panel.

`timeoutMs` defaults to 5000 milliseconds (500–60000). A popup lasts at most this long, or less if the message expires sooner. Changes apply to new messages. The application's requested lifetime determines how long actions stay available.

| Requested lifetime | Expiry |
| --- | --- |
| `-1` | Use `timeoutMs` for ordinary entries. Critical and `resident` entries stay active. |
| `0` | Stay active until dismissed or withdrawn. |
| Positive | Expire after that many milliseconds. |

## No popup appeared

Only the latest popup appears, below the bar at the top right of the active display. SES skips popups that won't fit or would overlap, including while the hub, notifications, session, lock, clipboard, network or Bluetooth panels or prompts are in the way. Close the panel and look for the message in history.

With libnotify installed, you can send yourself a reminder. These commands work in sh, Bash, zsh and fish.

```sh
notify-send -t 2000 'Reminder' 'Take a break'
ses open notifications
```

If history is empty, `busctl --user status org.freedesktop.Notifications` shows which program owns the service. SES needs a [local session bus](../integration/environment.md) and permission to receive calls at `/org/freedesktop/Notifications`. `ses get notifications --json` and `ses subscribe notifications --json` report `count` (including expired messages), `active`, `quiet` and `popup`. A pending popup may not fit. The [IPC topic](../integration/ipc.md) omits message text and action keys. It doesn't offer actions, clearing or quiet mode changes.

## Application support

SES implements the freedesktop Notifications 1.3 `body` and `actions` capabilities. It uses plain text and ignores supplied icon paths, image data and URLs. App name, summary and body are limited to 96, 256 and 512 characters respectively.

Only the original connection can replace or withdraw an active ID. Identical text alone creates another entry. Actions send `ActionInvoked` to the original connection. Replacement or expiry can invalidate an open detail view. During bursts SES batches updates and can return `LimitsExceeded` if its queue fills.
