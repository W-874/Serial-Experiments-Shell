# Session menu and lock requests

[简体中文](session.zh-CN.md) · [Modules](README.md) · [Configuration](../configuration/README.md) · [Battery and power profiles](power.md)

**Keep a working screen locker and a direct shortcut to it.** SES asks the current session to lock. It supplies neither a lock surface nor password verification. Opening a panel does not protect the desktop.

## Session menu

`modules.power` defaults to `true`. The power button is on the right by default. It opens a menu for the current login session. For just a session button, use this file. Other enabled panels remain accessible by command.

```toml
[bar]
left = []
center = []
right = ["power"]
```

Left-click the button or use `ses open power`. `ses toggle session` addresses the same panel. Replies identify it as `power`. Click a supported action to see its explanation, then use the separate confirmation button only if you want to proceed. **Save work first**, especially before logout, reboot or shutdown. Logout calls the session termination method directly.

| Button | Native request | Availability |
|---|---|---|
| 锁定 · Lock | `Session.Lock` | Requires `modules.lock` and a responding locker to secure the screen. |
| 睡眠 · Sleep | `Manager.Suspend` | Requires `CanSuspend`. |
| 休眠 · Hibernate | `Manager.Hibernate` | Hidden unless `CanHibernate` allows it. |
| 注销 · Log out | `Session.Terminate` | Targets the current login session. Unsaved work can be lost. |
| 重启 · Restart | `Manager.Reboot` | Requires `CanReboot`. |
| 关机 · Shut down | `Manager.PowerOff` | Requires `CanPowerOff`. |

The native backend needs the `org.freedesktop.login1` service on the system D-Bus. SES resolves `GetSession("auto")` and checks `Active` and `LockedHint`. Only an active, unlocked session can proceed. For machine operations SES treats `yes` and `challenge` as possible, leaves other choices disabled or hidden, and permits interactive authentication. System policy and inhibitors still apply. Keep your session's authentication agent available. SES does not elevate privileges or bypass a refusal.

For a keyboard-driven setup, omit the bar, retain the session menu and remove its lock action if you already invoke your locker directly. Bind `ses toggle power` in the [compositor](../integration/compositors.md). Setting `lock = false` also removes the separate lock panel.

```toml
[bar]
enable = false

[modules]
power = true
lock = false
```

## Lock requests

`modules.lock` defaults to `true`. The default [control center](panels.md#control-center) pins it. Selecting the padlock there, selecting Lock in the session menu or running `ses open lock` leads to confirmation. To show the padlock directly on the right, use the following file. The power menu remains available from the CLI.

```toml
[bar]
right = ["lock"]
```

The next configuration offers lock from the control center and `ses open lock` while disabling the session menu. With `power = false` the `session` observation topic is disabled too. There is no separate `lock` topic or shortcut command to skip confirmation.

```toml
[bar]
right = ["control-center"]

[modules]
power = false
lock = true

[controlCenter]
autoCollect = false
pinned = ["lock"]
```

After a confirmed native request, SES waits up to three seconds for logind's `LockedHint` to become true. The message `未确认锁定，请检查会话锁屏器` means the lock was unconfirmed. Stay at the machine, use your known locker and check that it responds to logind and reports the locked state. A positive hint is a report from the session. SES cannot verify that a lock screen is actually protecting every display.

## Navigation, permissions and cancellation

- Use Tab or arrow keys to move focus, Home or End to reach the first or last target and Enter or Space to activate the focused control. With no selection, Enter first focuses a target. The confirmation page has its own focus. Read its text before continuing.
- Press Esc to go back or close the root panel. You can also leave before confirming with the back arrow, an outside click or `ses close`. Closing a panel cannot undo an action already sent. SES can release panel input for an external authentication prompt.
- Before dispatch SES checks the selected action, service revision and session capabilities. It rechecks the login service owner, session identity and foreground state before executing. If the session changed, inspect it again. Avoid automatic retries after timeouts or service restarts.
- `services.readOnly = true` or `--read-only` blocks requests and makes the direct lock panel unavailable. The session menu can report read-only status. `--mock` simulates confirmations without system actions. A mock lock leaves the desktop accessible.

## Diagnose without performing an action

To inspect the interface offline, choose an unused PNG filename and run the preview. It uses synthetic data and needs no logind session.

```sh
ses render power-confirm --out session-preview.png
```

With a daemon on the same display and `power` enabled, read capabilities without opening a confirmation. Stop the subscription with Ctrl+C.

```sh
ses stats
ses get session --json
ses subscribe session --json
```

The session buttons alone do not keep a dedicated capability subscription running. Opening the relevant panel or observing `session` requests data. A ready response exposes `active`, `suspend`, `hibernate`, `reboot` and `shutdown`. The topic has no lock verification field. These flags reveal session activity and system capabilities, so review them before sharing diagnostics.

If the menu reports an unavailable service, check the system bus, login service and whether the daemon belongs to the intended login session. For disabled controls, inspect `active`, the relevant capability and read-only settings. For an authorization failure, check the existing authentication agent and local policy. Reopen the panel after the problem is resolved. `ses quit` exits SES only.
