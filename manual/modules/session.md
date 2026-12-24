# Session menu and screen locking

[简体中文](session.zh-CN.md) · [Manual](../README.md) · [Modules](README.md) · [Power profiles](power.md) · [Shortcuts](../integration/compositors.md)

Click the power button or use `ses toggle session`. Pick an action to read what it does. Nothing is sent until you confirm. Save your work before logging out, restarting or shutting down. Logout ends the current login session directly. To exit just the shell, use `ses quit`.

## Session menu

The menu is enabled by `modules.power`. `ses open power` and `ses open session` address the same panel, called `power` in IPC replies.

| Button | What happens | logind method |
| --- | --- | --- |
| 锁定 · Lock | Ask the current session to lock. Requires `modules.lock` and a working locker. | `Session.Lock` |
| 睡眠 · Sleep | Suspend if supported. | `Manager.Suspend` |
| 休眠 · Hibernate | Hibernate if available. Otherwise the button is hidden. | `Manager.Hibernate` |
| 注销 · Log out | End this login session. | `Session.Terminate` |
| 重启 · Restart | Reboot the computer. | `Manager.Reboot` |
| 关机 · Shut down | Power off the computer. | `Manager.PowerOff` |

Use Tab or the arrow keys to move, Home and End for the first and last controls, and Enter or Space to choose. With nothing selected, Enter first moves focus. The confirmation page has its own selection.

Esc or the back arrow cancels before confirmation. You can also click outside or use `ses close`. Closing the panel won't undo an action already sent. If system policy asks for authentication, the panel can release keyboard focus for the prompt.

## Lock requests

The padlock in the [control center](panels.md), Lock in the session menu and `ses open lock` all ask for confirmation. To place a padlock directly on the right of the bar, use `right = ["lock"]` in `[layout]`.

**Keep a working screen locker and a shortcut to it.** SES asks logind to lock the session. A separate locker must protect the displays and handle authentication. The SES confirmation panel leaves the desktop accessible.

After sending the request SES waits up to three seconds for logind's `LockedHint`. If you see `未确认锁定，请检查会话锁屏器`, the session hasn't confirmed the lock. Use your locker directly and check its logind integration before leaving the computer. Even a positive hint is only a report from the session.

## Pick the controls you want

If your keyboard shortcut already invokes the locker, keep only the session menu on a shortcut such as `ses toggle power`. This example also hides the bar.

```toml
version = 2
layout.enable = false
modules.power.enable = true
modules.lock.enable = false
```

To keep just the lock shortcut in the control center, disable the session menu and pin the padlock. `ses open lock` still works. Disabling `power` disables the `session` topic, and there is no separate `lock` topic or key command that bypasses confirmation.

```toml
version = 2
layout.right = ["control-center"]
modules.power.enable = false
modules.lock.enable = true
layout.control-center = ["lock"]
```

## Why an action is unavailable

Read-only mode blocks session actions and the separate lock panel. Otherwise, SES needs an active, unlocked session on `org.freedesktop.login1`. It resolves `GetSession("auto")` and checks `Active` and `LockedHint`. For sleep, hibernate, reboot and power off, the corresponding `CanSuspend`, `CanHibernate`, `CanReboot` or `CanPowerOff` must return `yes` or `challenge`. Local policy, inhibitors and a missing authentication agent can still prevent the operation.

With `power` enabled, these commands in sh, Bash, zsh or fish show capabilities without initiating an action. Ctrl+C stops the subscription.

```sh
ses get session --json
ses subscribe session --json
```

Opening the panel or querying the topic requests fresh data. The bar buttons alone don't keep a subscription open. The fields `active`, `suspend`, `hibernate`, `reboot` and `shutdown` describe availability. None verifies a screen lock.

SES checks that the action, service owner, session and permissions are still current before acting. After a session change, timeout or service restart, reopen the menu and check the result before retrying.
