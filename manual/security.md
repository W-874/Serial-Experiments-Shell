# Privacy and permissions

[简体中文](security.zh-CN.md) · [Manual](README.md)

Run SES as the user logged into the desktop. By default it leaves clipboard history, notification handling, the tray, wallpaper and on-screen indicators off. The [daily example](../examples/daily.toml) enables all five. Hiding their buttons leaves background services running.

## Look around without changing devices

`ses daemon --read-only` lets you inspect live readings. It blocks device writes, workspace changes, application launches, clipboard capture, notifications and tray hosting for the lifetime of the process. It can still display private information. This [configuration](configuration/README.md) leaves panels such as `ses open audio` available without a bar.

```toml
version = 2
layout.enable = false
modules.window-title.enable = false
modules.launcher.enable = false
modules.clipboard.enable = false
modules.notifications.enable = false
modules.tray.enable = false
modules.wallpaper.enable = false
modules.osd.enable = false
modules.lock.enable = false
modules.power.enable = false
services.readOnly = true
modules.audio.enable = true
```

## What appears on screen

| Source | Potentially identifying data |
|---|---|
| Wayland and optional niri IPC | Output names and geometry, workspace names and IDs, window titles and app IDs, focus, input directed to SES surfaces and, when enabled, selection contents. |
| Local files | Configured paths, fonts, icons, wallpaper, media covers, XDG application entries and launcher ranking. A local path can refer to a mounted filesystem. |
| Audio and power | Audio devices and playback applications, volumes and mute flags, battery status, power profile and backlight values. Audio control reads server metadata and levels. SES has no microphone recording feature. |
| NetworkManager and BlueZ | Wi-Fi names, signal and saved profile details, IP addresses, DNS and gateways, device names, pairing and connection state. |
| Session services | MPRIS track and artist names, local artwork, tray icons and menus, notification text and actions. The system login service can report your active session and available actions. |

Visible controls, panels, background services and subscriptions can all request data. A screen share can reveal it. Your compositor and input method can also see typed input. SES sends [surrounding text](../src/wayland/ime.rs) for launcher searches and withholds it for clipboard searches.

## Before copying a password

Open the picker with `ses open clipboard`. If recording is active, press F2 in the picker. Check for “隐私模式 · 已暂停记录” before copying a secret. Pressing F2 while paused resumes recording. SES skips the current selection when reconnecting. Press F3 or click the trash button, then confirm with Enter or click Confirm to clear every entry. Escape cancels.

With data-control, SES follows the regular clipboard on the first seat. It skips the initial selection and ignores primary selection. Later UTF-8, PNG and JPEG copies can be stored in memory. The default limits are 50 records and 16 MiB, oldest first, with no time limit. [Sensitive MIME markers](../src/clipboard/history.rs) can prevent a read. `filterSensitive` examines text after receipt and can miss secrets, particularly in pictures.

Selecting a record [offers the original data](../src/clipboard/wayland.rs) to other applications. History stays in memory during reconnection and ordinary reloads. Lowering a limit drops the oldest items first. Changing sensitive-content filters, disabling the module or exiting discards history. Clearing releases a selection owned by SES. Some [buffers](../src/clipboard/transfer.rs) are wiped when released. Other applications, swap, frame buffers and crash dumps can retain copies.

## Notifications and tray menus

Do Not Disturb and `popups = false` hide popups while [notifications](modules/notifications.md) still arrive. To stop receiving them, disable `modules.notifications`. SES waits for `org.freedesktop.Notifications` to become free. Only messages delivered to SES enter its [in-memory list](../src/backend/native/notifications/store.rs), which keeps up to 50 expired messages by default. Losing the name or quitting clears it.

Closing a popup can leave an active notice. Expired transient items disappear. Others can remain in history without actions until dismissed or cleared. Senders can supply an application ID. Clicking a notification can launch the installed app matching that ID. SES never treats notification text, URLs or paths as commands. Applications supply labels and icons. A notification action or [tray menu](modules/tray.md) can ask its owner to do something. Check the sender before acting.

## Files and commands

Protect the configuration file, symlinks and referenced assets. A live edit can enable capture or change the terminal program. Keep credentials out of TOML, templates and command lines. Nix store files may be readable by other accounts. [Theme export](integration/themes.md) substitutes colors without running commands, but the receiving application interprets the result.

The [launcher](modules/launcher.md) checks ownership and metadata, rejects world-writable entries and parses [Exec arguments](../src/launcher/exec.rs) separately. Searches never become commands. Desktop entries can invoke a shell, use D-Bus activation or launch a program outside SES. Use trusted entries, `PATH`, `modules.launcher.terminal` and [`SES_SYSTEMD_RUN`](../src/launcher/service.rs). Font matching can run `fc-match`.

Successful launches can update [`$XDG_STATE_HOME/ses/launcher.json`](../src/launcher/history.rs), normally `~/.local/state/ses/launcher.json`. Up to 512 desktop IDs, counts and relative ordering are saved, without queries, arguments or timestamps. SES creates an owner-only file and skips unsafe or busy updates. `modules.launcher.history = false` stops reads and writes. Run `ses launcher clear-history` to erase the saved ranking.

## Other processes on this account

Keep [IPC sockets](integration/ipc.md) in the private `0700` runtime directory. The control socket relies on filesystem permissions. The stream also checks the user ID. Any process with access as you can show panels, reload settings, stop SES, read service state and use hardware keys, including microphone mute. Never forward the sockets. Clients cannot directly retrieve clipboard contents, notification bodies, network names or credentials, approve prompts, supply commands or request shutdown.

## Network access and authentication

SES sends no telemetry, crash uploads or update requests. [Artwork](../src/backend/native/art.rs) comes from local files. [D-Bus](../src/backend/native/bus.rs), niri and local control use Unix sockets. [PulseAudio](https://wiki.freedesktop.org/Software/PulseAudio/FAQ/) can select a remote [audio server](../src/backend/native/audio.rs) through `PULSE_SERVER`. Mounted files, applications, NetworkManager and BlueZ may communicate with other machines.

The three [agent options](modules/radios.md) default to false. `services.externalAgents` permits an existing agent to help. `modules.network.agent` and `modules.bluetooth.agent` allow temporary SES prompts. Keep system permissions intact and use a trusted authorization agent.

An explicit action in an unlocked foreground session starts a [temporary agent](../src/backend/native/agent.rs) for that service owner and target. Prompts last 60 seconds within a 90-second operation. Closing rejects a pending prompt. Lock or sleep revokes permission. A submitted action may still finish. [Secrets](../src/backend/native/prompt.rs) are masked, held briefly and sent via D-Bus. They stay out of diagnostics and launch history. Check all digits and reject unexpected requests.

New personal WPA-PSK and SAE connections request a [temporary profile](https://www.networkmanager.dev/docs/api/latest/gdbus-org.freedesktop.NetworkManager.html) and [unsaved secrets](https://www.networkmanager.dev/docs/api/latest/nm-settings-nmcli.html) until disconnection. [Editing autoconnect or forgetting a profile](../src/backend/native/network/edit.rs) changes saved settings. BlueZ can retain pairing and trust separately after SES exits. SES declines unrelated requests and never claims the [default BlueZ agent](https://bluez.readthedocs.io/en/latest/agent-api/).

## Locking and leaving the session

Keep a working external locker and its direct shortcut. `ses open lock` opens a confirmation. SES then requests `Session.Lock` and waits up to three seconds for [`LockedHint`](https://www.freedesktop.org/software/systemd/man/latest/org.freedesktop.login1.html). Only your locker can secure the displays and authenticate the user. If locking is unconfirmed, use your locker before walking away.

Save work before confirming [session actions](modules/session.md). The [session service](../src/backend/native/session.rs) checks foreground state, session and logind ownership again. Policy, inhibitors and authentication can affect machine actions. Logout requests session termination. Closing a panel cannot recall a request. `ses quit` only exits SES.

When [reporting a problem](../CONTRIBUTING.md), review screenshots, logs and command output. Remove identifying details, paths, titles, messages, addresses and credentials. Report security concerns privately when a maintainer offers a channel.
