# Security and privacy

[简体中文](security.zh-CN.md) · [Modules](modules/README.md) · [CLI and IPC](integration/cli.md) · [Troubleshooting](getting-started/troubleshooting.md)

Run SES as the user who owns the graphical session. The daemon uses that account’s file access, display, application search paths and service permissions. **For a preview without a desktop connection, use `ses render hub`.** Check the output path first, as a render can replace an existing PNG.

## Choose a trial mode

| Mode | What can happen |
|---|---|
| `ses daemon --mock` | Uses simulated devices and desktop data. The daemon still reads its configuration and assets, opens IPC sockets and draws real Wayland layers. It cannot launch real apps or capture the clipboard. |
| `ses daemon --read-only` | Can read live service data and display titles, app entries, wallpaper and OSD. Blocks device writes, app launches and workspace switching. It does not take over notifications, run the tray or collect clipboard history. The CLI flag survives reloads. |
| `ses daemon` | Uses native services by default and permits actions subject to configuration and system policy. The built-in defaults leave clipboard history, notification ownership, tray, wallpaper and OSD off. [daily.toml](../examples/daily.toml) enables all of them. |

The daemon selects a single [configuration file](configuration/README.md) at startup and watches it. Removing an icon or hiding the bar leaves enabled background roles and IPC panels available. To prevent collection, turn the corresponding module off. For a small trial alongside another shell, start from [standalone.toml](../examples/standalone.toml) or use this complete file.

```toml
[bar]
enable = false

[modules]
window-title = false
launcher = false
clipboard = false
notifications = false
tray = false
wallpaper = false
osd = false
lock = false
power = false

[services]
readOnly = true
```

This configuration leaves panels such as `ses open audio` available for inspection. Use `--read-only` as well if the file may change during the trial. Neither `--read-only` nor `--mock` provides process isolation. When testing sensitive features, use a disposable display, private session and system buses and synthetic data.

## What SES can read

Enabled modules request data for visible controls, open panels, background roles and observation clients. For instance, `ses subscribe network` can keep a provider active even with no network icon.

| Source | Potentially identifying data |
|---|---|
| Wayland and optional niri IPC | Output names and geometry, workspace names and IDs, window titles and app IDs, focus, input directed to SES surfaces and, when enabled, selection contents. |
| Local files | Configured paths, fonts, icons, wallpaper, media covers, optional Nearby snapshot, XDG application entries and launcher ranking. A local path can refer to a mounted filesystem. |
| Audio and power | Audio devices and playback applications, volumes and mute flags, battery status, power profile and backlight values. Audio control reads server metadata and levels. SES has no microphone recording feature. |
| NetworkManager and BlueZ | Wi-Fi names, signal and saved profile details, IP addresses, DNS and gateways, device names, pairing and connection state. |
| Session services | MPRIS track and artist names, local artwork, tray icons and menus, notification text and actions. The system login service can report your active session and available actions. |

Data can be visible to anyone viewing the screen or a screen share. A compositor or input method handling search input can see what you type. SES supplies launcher search text as surrounding text to text-input-v3. It withholds surrounding text for clipboard search. See the [input method code](../src/wayland/ime.rs).

## Network activity and telemetry

This release has no telemetry, tracking, remote crash uploader or online update check. SES has no built-in HTTP client for artwork or other content. [Media art](../src/backend/native/art.rs) is decoded from local files. Nearby reads a local snapshot for a demonstration. It does not discover peers or transfer files.

SES uses Unix sockets for its [D-Bus connections](../src/backend/native/bus.rs), local IPC and optional niri IPC. **The audio connection depends on your PulseAudio client configuration.** [SES uses the default server](../src/backend/native/audio.rs), which [libpulse can select over the network](https://wiki.freedesktop.org/Software/PulseAudio/FAQ/) through settings such as `PULSE_SERVER`. Inspect that configuration if you require local-only connections. NetworkManager and BlueZ can perform scans and establish connections at your request. Applications you launch, connected services and input methods have their own network policies.

## Clipboard lifetime and privacy mode

[Clipboard history](modules/clipboard.md) is opt-in. With a native writable daemon and data-control access, the worker monitors the regular clipboard of the first advertised seat even while the panel is closed. It skips the initial selection on each connection, ignores primary selection and accepts subsequent UTF-8 text, PNG and JPEG offers.

- Original payloads, search text and previews are held in memory. The defaults are 50 records and a 16 MiB history budget. The oldest records are evicted first. There is no age-based expiration. Selecting an item offers its original data to other applications via the clipboard.
- SES skips recognized sensitive MIME markers before reading the payload. The default `filterSensitive = true` checks text **after receipt**. This can miss unmarked secrets and cannot identify a password in a screenshot. See the [filter implementation](../src/clipboard/history.rs).
- **Before copying sensitive data**, run `ses open clipboard`. If capture is active, press F2 to stop collection and transfers and discard SES history. If privacy mode is already on, leave it on. In `ses stats`, check `clipboard.privacy` is true and `clipboard.listening` is false. F2 resumes with an empty history. F3 clears history while continuing to collect. Closing the panel alone leaves capture running.
- A manual pause survives reloads while the module remains enabled. Set `clipboard.privacy = true` to start paused after restart, or `modules.clipboard = false` to disable capture altogether. Changing clipboard settings, disconnecting, disabling the module or exiting also discards its history.

Clearing releases a selection served by SES. Other applications, clipboard managers and previously pasted copies remain outside its control. SES clears the contents of buffers such as stored clipboard payloads when it releases its last reference. There is no guarantee that every copy, screen buffer, swap page or crash dump is erased. See [selection ownership](../src/clipboard/wayland.rs) and [transfer handling](../src/clipboard/transfer.rs).

## Notifications, tray and actions

The [notification service](modules/notifications.md) is opt-in and requests `org.freedesktop.Notifications` on the session bus. A competing owner keeps its name. SES can acquire it later when free. Only notifications delivered to SES enter its in-memory [store](../src/backend/native/notifications/store.rs). The default limit is 50 entries across active notices and history.

A disappearing popup can leave an active item. Expired non-transient notices remain as inactive history without usable actions. Transient ones are removed on expiry. Dismiss individual entries or clear the list to remove them. Losing service ownership or exiting discards the store. **Do Not Disturb and `popups = false` suppress popups but still allow receipt and history.** Disable `modules.notifications` to decline the server role.

Application names, icons and notification text come from other clients. Treat them as untrusted labels. Invoking a notification action signals its sender. A [tray](modules/tray.md) item or menu action can send a request to the owning application. Check the origin before acting. Avoid sharing screenshots of either panel with private content.

## Configuration, commands and persistent data

Review configuration changes, symlinks and referenced files before installing them. A writable configuration can be reloaded automatically, change provider policy, enable capture or choose a terminal program. Keep it under your control. Never put passwords in TOML, templates or command lines.

- Font matching can launch `fc-match`. The [launcher](modules/launcher.md) reads installed XDG desktop entries. For direct execution it parses `Exec` into separate arguments. It can also activate an application or a Desktop Action over D-Bus. Search text is never turned into a command or passed as an argument. A desktop entry can itself select a shell or another arbitrary executable.
- Check that the entries, `PATH`, `launcher.terminal` arguments and session environment come from trusted sources. The launcher checks desktop file ownership, rejects world-writable files and rechecks file metadata before launch. These checks do not sandbox the chosen program. Launches from a user service can invoke `systemd-run`. An absolute `SES_SYSTEMD_RUN` override can select a different runner. See the [execution path](../src/launcher/exec.rs) and [service handling](../src/launcher/service.rs).
- By default, successful launches can update `$XDG_STATE_HOME/ses/launcher.json`, normally `~/.local/state/ses/launcher.json`. [Ranking history](../src/launcher/history.rs) contains up to 512 desktop IDs, launch counts and relative order. It excludes query text, arguments and timestamps. SES creates the file with owner-only permissions and skips unsafe or busy updates. Set `launcher.history = false` to stop reading and recording. This leaves any existing file in place. To discard it, stop the relevant instances, confirm the state path and remove only that file.
- Offline renders write PNGs. Theme export writes to stdout. Templates substitute named colors without evaluating commands. Review generated configuration before giving it to another application. The program consuming it can interpret its own commands. Service logs, application data and any files you redirect or export follow their own retention rules.

## Local IPC access

The [CLI and IPC guide](integration/cli.md) describes `$XDG_RUNTIME_DIR/ses-DISPLAY`, created with mode `0700`. Keep this directory private. The datagram control socket relies on filesystem access. The event stream also checks the peer UID. The display name separates instances, but **any process with access under your user account can issue commands**. There is no separate per-application authorization. Do not forward either socket.

A client can open a panel, expose information on screen, reload the selected configuration, stop SES, inspect service state or issue supported hardware keys in writable mode. This includes toggling microphone mute. Clients cannot directly fetch clipboard content, notification bodies, network names or credentials, supply a command line, approve a prompt or request shutdown. A displayed panel may still reveal private information.

## Network, Bluetooth and authentication

The system bus, NetworkManager, BlueZ and local policy determine access. Run a trusted session authorization agent where required. Do not run SES as root or loosen system permissions to make a disabled action work. [Network and Bluetooth](modules/radios.md) explains supported operations and how to check availability.

- `services.externalAgents`, `services.networkAgent` and `services.bluetoothAgent` all default to false. The first permits delegation to an existing agent without starting one. The other two opt in to temporary SES prompts for the relevant device operation. They do not grant system privileges.
- [Temporary agents](../src/backend/native/agent.rs) require an explicit action in a foreground unlocked logind session. They check the daemon owner and target. A prompt has a 60-second time limit, within a 90-second operation window. Closing the panel rejects a pending SES prompt. A lock or sleep signal revokes the authorization. Already submitted actions may still complete.
- [Typed secrets](../src/backend/native/prompt.rs) are masked in the input form, kept in short-lived buffers and returned to the requesting service through D-Bus. They are excluded from SES diagnostics and launcher history. Transport buffers and external agents are outside SES’s control. Reject unexpected prompts. When comparing passkeys, check the device and all digits before accepting.
- New Wi-Fi connections request [volatile NetworkManager storage](https://www.networkmanager.dev/docs/api/latest/gdbus-org.freedesktop.NetworkManager.html) and use the [not-saved secret flag](https://www.networkmanager.dev/docs/api/latest/nm-settings-nmcli.html) for personal WPA-PSK or SAE. The temporary profile lasts until disconnection. [Editing autoconnect or forgetting a saved profile](../src/backend/native/network/edit.rs) changes persistent NetworkManager state.
- Pairing and trust are different decisions. BlueZ can keep bonds and trust after SES exits. Removing a pairing can require setup again. SES does not request the [default BlueZ agent role](https://bluez.readthedocs.io/en/latest/agent-api/). It rejects requests unrelated to the selected operation.

## Screen locking and session actions

**Keep a trusted locker and a direct shortcut to it.** `ses open lock` only opens a confirmation page. On confirmation SES requests `Session.Lock` and waits up to three seconds for [logind’s `LockedHint`](https://www.freedesktop.org/software/systemd/man/latest/org.freedesktop.login1.html). This is a report from the session. SES cannot secure the screen, verify a password or prove that all displays are protected. If the lock is unconfirmed, stay at the computer and use your verified locker. Test your locker’s suspend and resume behavior separately.

The [session menu](modules/session.md) asks for confirmation before lock, logout, suspend, hibernate, restart or shutdown. The [backend](../src/backend/native/session.rs) rechecks the session, foreground state and logind owner. Machine actions can require authentication and are subject to policy and inhibitors. Logout requests session termination directly. **Save your work before confirming.** Cancel before submitting. Closing a panel afterward cannot recall a request. `ses quit` exits the shell only.

## Reporting a problem safely

1. Reproduce with a minimal configuration, mock data or the offline renderer if possible. Include `ses --version`, build method, compositor and version, backend mode, relevant module settings, expected behavior and the shortest steps to reproduce.
2. Review stdout, stderr, user service logs and screenshots locally. Config errors may contain file paths, line numbers and field names. `ses stats` can reveal output names, geometry, workspace IDs, the open panel, playback and mute state, clipboard counts and whether a prompt is active. Share only the relevant fields.
3. Replace personal paths, account and machine names, network identifiers, addresses, device IDs, titles, messages, artwork, clipboard data, codes and credentials with synthetic values. Omit environment dumps, raw bus and Wayland traces, history files and crash dumps.
4. Follow the [contribution guide](../CONTRIBUTING.md). For a suspected security issue, use a maintainer’s private reporting channel if available. Keep sensitive details and exploit instructions out of public issues.
