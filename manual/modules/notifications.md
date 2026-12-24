# Notifications and Do Not Disturb

[简体中文](notifications.zh-CN.md) · [Manual](../README.md) · [Modules](README.md) · [Hub](panels.md) · [Using another shell](../getting-started/migration.md)

To open history from a bell on the bar, use this layout. The notification service also works when the bar is hidden. Leave the module off if another application should continue receiving notifications.

```toml
version = 2
layout.right = ["notifications"]
```

Only one program can receive desktop notifications on a session bus, even if you use several displays. SES waits for the current server to exit and can take over when the name becomes free. It can't import earlier messages. Read-only mode keeps the service off.

![Download notification with a View action](../../assets/screenshots/notification.png)

## Notification history

Click the bell or run `ses open notifications`. A small square marks unread messages and a crossed-out bell indicates Do Not Disturb. Opening notification history or viewing notifications in the clock panel marks them as read and clears their popups. For a control center entry use `layout.control-center = ["notifications"]`. For a shortcut bind `ses toggle notifications`.

To return to a message, click its text or select it with Tab and press Enter. This runs the app’s default action, such as opening a conversation or a downloaded file. To read the full text, click the arrow beside the time. These controls work the same way in history, the clock panel and popups.

If the notification identifies an installed graphical app, click the icon at the top left to open it. When the default action is missing or has expired, clicking the text also opens that app. The app decides which screen to show. With neither an action nor a matching app, clicking the text expands or collapses it. The × removes one message. The trash button clears the whole history.

The app’s buttons appear below the message. Use **更多** to reach extra actions in a crowded popup. Most actions dismiss the message. An app can mark it `resident` to keep it in history. Buttons expire when the sender disconnects.

Up to three popups appear at once. Set `maxVisible` between 1 and 6 to change this. Extra messages wait in order. Hover to pause the timer. Popups leave keyboard focus alone. In history, use Tab to focus a control, Enter to activate it, Delete to remove the selected entry and Page Up or Page Down to scroll.

Expired messages usually keep their text and lose their buttons. Expired `transient` messages, withdrawn messages and dismissed messages disappear. `historyLimit` limits expired entries to 50 by default (1–200). Lowering it leaves active messages intact. The overall limit is 200 entries, with the oldest expired entries removed first. Disabling the service, losing the bus name or quitting clears the in-memory list.

## Do Not Disturb and popup timing

For presentations, you can start in Do Not Disturb mode and keep a shorter history. Click the moon (**勿扰**) or focus it and press Enter to bring popups back.

```toml
version = 2
modules.notifications.enable = true
modules.notifications.historyLimit = 15
modules.notifications.timeoutMs = 3500
modules.notifications.maxVisible = 3
modules.notifications.quiet = true
modules.notifications.popups = true
```

`quiet` defaults to `false`. Toggling it closes the current popup. Missed popups don't replay. Your choice lasts until the service restarts or a reload changes the configured `quiet` value.

For history alone, set `popups = false`. It defaults to `true`. Both settings suppress even critical popups. The history is still visible to anyone looking at the panel.

`timeoutMs` defaults to 5000 milliseconds (500–60000). A popup lasts at most this long, or less if the message expires sooner. Changes apply to new messages. With the default lifetime, ordinary messages with actions remain clickable after the popup disappears. Actions stop working when the sender withdraws the message, disconnects or reaches its requested expiry time.

| Requested lifetime | Expiry |
| --- | --- |
| `-1` | Critical and `resident` entries stay active, as do non-transient messages with actions. Other messages expire after `timeoutMs`. |
| `0` | Stay active until dismissed or withdrawn. |
| Positive | Expire after that many milliseconds. |

## No popup appeared

Popups stack below the bar at the top right of the active display. SES skips popups that won't fit or would overlap, including while the hub, notifications, session, lock, clipboard, network or Bluetooth panels or prompts are in the way. Close the panel and look for the message in history.

With libnotify installed, you can send yourself a reminder. These commands work in sh, Bash, zsh and fish.

```sh
notify-send -t 2000 'Reminder' 'Take a break'
ses open notifications
```

If history is empty, `busctl --user status org.freedesktop.Notifications` shows which program owns the service. SES needs a [local session bus](../integration/environment.md) and permission to receive calls at `/org/freedesktop/Notifications`. `ses get notifications --json` and `ses subscribe notifications --json` report `count` (including expired messages), `active`, `unread`, `quiet` and `popup`. A pending popup may not fit. The [IPC topic](../integration/ipc.md) omits message text and action keys. It doesn't offer actions, clearing or quiet mode changes.

## Application support

SES implements the freedesktop Notifications 1.3 `body` and `actions` capabilities. It uses plain text and accepts theme icons, action icons and bounded inline thumbnails. It ignores external paths and URLs. App name, summary and body are limited to 96, 256 and 512 characters respectively.

Only the original connection can replace or withdraw an active ID. Identical text alone creates another entry. Actions send `ActionInvoked` to the original connection. Replacing a message invalidates its previous actions. During bursts SES batches updates and can return `LimitsExceeded` if its queue fills.
