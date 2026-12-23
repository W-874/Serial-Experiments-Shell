# Migrate from Waybar, DMS or separate desktop tools

[简体中文](migration.zh-CN.md) · [Manual](../README.md) · [Installation](README.md) · [First session](tutorial.md) · [Troubleshooting](troubleshooting.md)

You can keep the existing desktop and use just one SES panel. Move a role only when you know how to start the previous provider again. In particular, **keep a working terminal shortcut, locker, authentication agents and fallback login** throughout the trial.

## Before changing startup

1. Back up the compositor configuration, startup commands, key bindings and any user units or declarative configuration you plan to change. Record which program starts each component and whether it restarts automatically. Keep [private settings](../security.md) out of public reports.
2. Identify the notification server, tray watcher and visible tray host, wallpaper per output, clipboard listeners, OSD and programs behind hardware keys. A nested Wayland display under the same account may share the session bus, systemd user manager and launcher history. For independent service ownership, use a separate test account and login.
3. Check `ses stats` from the intended display. A successful response means there is already an instance there. Leave it running and choose a different display for the trial. For the terminal setup and expected first-run IPC error, see [your first session](tutorial.md).

On systems with `busctl`, these optional checks show registered session bus names and owners. A line with no running process can represent an activatable service. Check the original startup configuration too. No matching lines do not rule out future activation.

```sh
busctl --user list | grep -E 'org.freedesktop.Notifications|StatusNotifierWatcher|StatusNotifierHost'
```

## Start with panels or a bar

Run one of the following daemon commands in the foreground from the [source tree](README.md). Use a second terminal on the same display for the checks. Press Esc after opening a panel to return to the terminal. End **only the trial you started** with `ses quit` before switching.

| Goal | Start | Verify |
| --- | --- | --- |
| Keep the existing shell | `ses daemon --read-only --config examples/standalone.toml` | No new bar. Try `ses toggle audio` and `ses toggle hub`. |
| Keep the existing player and open an SES media panel | `ses daemon --read-only --config examples/media.toml` | `ses open media` shows available MPRIS information. An empty state is possible. |
| Try a bar in a test login | `ses daemon --read-only --config examples/configs/coexist.toml` | A clock with workspace and device entries where supported. Two bars can both reserve screen space. |

The [coexistence example](../../examples/configs/coexist.toml) leaves the launcher, notifications, tray, clipboard, wallpaper, OSD, power menu and lock off. The CLI flag supplies read-only mode. Removing the flag on restart enables native device controls unless `services.readOnly` is true. Read-only mode alone does not suppress a configured bar, wallpaper or OSD.

## Rebuild a Waybar layout

Use [TOML](../configuration/README.md) to describe the layout. SES has no importer for Waybar JSONC or CSS and no generic script widget. Keep specialized scripts and menus available independently.

| Existing role | SES equivalent | Check before switching |
| --- | --- | --- |
| Workspaces and focused window | `workspaces` and `window-title` in `bar.left` | Check the [compositor adapter](../integration/compositors.md) for both capabilities. Either can be absent. |
| Clock and calendar | `bar.center = ["clock"]` and `ses toggle hub` | The clock opens enabled calendar, media and notification sections. |
| Audio, backlight, Wi-Fi and battery | `audio`, `brightness`, `network`, `battery` in `bar.right` | Compare readings with `ses get audio` or another [observation topic](../integration/cli.md). Keep an external monitor brightness tool. |
| Tray | `modules.tray = true` and `"tray"` in `bar.right` | Requires writable native mode. See the watcher and host distinction below. |
| Click actions and custom menus | Bind a compositor key to `ses toggle control-center` or an individual panel | Keep arbitrary commands in the compositor or standalone tools. |

Removing an entry from a bar can move it into the control center. Disable the module itself to remove its panel. Check every output in `ses stats` before changing the old bar's startup. Per-output overrides can change the layout on one display.

## Move individual DMS or desktop functions

Keep the compositor's window rules, monitor configuration, input settings and global keys. Check which programs supply idle handling, login, locking, credentials, authorization prompts and the input method. If any are tied to the shell you are replacing, arrange and test independent equivalents first. A logind lock request alone cannot secure the display. See [session management](../modules/session.md).

**Launcher.** To search real desktop entries without launching them, save this separate profile as `launcher-trial.toml` in a new location. It disables launch history and leaves background roles off.

```toml
[bar]
enable = false

[modules]
launcher = true

[launcher]
history = false

[services]
readOnly = true
```

In the directory containing that file, start the trial after the previous instance exits.

```sh
ses check-config --config launcher-trial.toml &&
  ses daemon --read-only --config launcher-trial.toml
```

In another terminal, run `ses toggle launcher`. Search by name and test input method composition. Use Tab to inspect Desktop Actions and Esc to back out. Use `ses quit` to end the trial. For actual launches, first review trusted desktop entries and [terminal settings](../modules/launcher.md), set `services.readOnly` to false in a copy and restart without `--read-only`. Try a spare key before moving the original binding.

**Hardware keys.** Choose one command per press. Either retain existing volume and brightness commands and use `modules.osd` for feedback on observed changes, or switch to bindings such as `ses key volume-up` and `ses key brightness-up`. Keep only one OSD. Use `ses key play-pause` if you want SES to select an MPRIS player. See [compositor bindings](../integration/compositors.md) for complete examples.

**Connectivity and session actions.** Keep a working connection and external agents. [daily.toml](../../examples/daily.toml) allows external agents, relies on an external Wi-Fi agent and enables temporary SES authorization for explicit Bluetooth operations. Leave VPN editing, night color, idle inhibition, display layout and keyboard settings to independent tools. Test the trusted locker and unlock path in a recoverable session before relying on them.

## Hand over background roles one at a time

Use a private copy of a working profile. Save the previous version before each change. For a candidate named `trial.toml`, run `ses check-config --config trial.toml`. Once it passes, replace the startup file and use `ses reload`. Restart when changing paths or removing the CLI restriction. Notification, tray and clipboard checks below require native writable mode.

| Role | How to avoid a conflict | Verify the handover |
| --- | --- | --- |
| [Notifications](../modules/notifications.md) | Keep `modules.notifications = false` while the old server is in charge. When enabled, SES waits for the session bus name `org.freedesktop.Notifications` to become free. It can take over later if that owner exits. Check automatic reactivation. | `ses get notifications` should reach `ready` after handover. Use `ses open notifications` for new history. Old history is not imported. |
| [Tray](../modules/tray.md) | A watcher tracks items. A host displays them. SES can share an existing watcher and can supply one when neither supported watcher name is owned. Two visible hosts may duplicate icons. | Check `ses get tray` and `outputs[].trayVisible` in `ses stats`. A ready watcher can have zero items. Legacy XEmbed needs a separate bridge. |
| [Wallpaper and OSD](../modules/display.md) | Keep `modules.wallpaper` and `modules.osd` off until their previous providers are out of the test layout. Multiple surfaces can overlap. Choose one wallpaper per output. | Check `outputs[].wallpaper` and `outputs[].osd` in `ses stats`. OSD rectangles appear only while an indicator is visible. |
| [Clipboard history](../modules/clipboard.md) | Keep `modules.clipboard = false` if another listener records copies. Several managers can capture the same copy. SES privacy mode cannot pause or clear other tools. Review existing on-disk history separately. | After opt-in, check `clipboard.listening` in `ses stats`. SES skips the initial selection. Test only a new harmless copy in the test session. In `ses open clipboard`, F2 clears and pauses SES capture or resumes it. |

Once each chosen role works, select [one startup route](README.md#configuration-and-startup). Keep the fallback login while checking a normal login, all outputs, keyboard shortcuts and any externally supplied prompts. The [full desktop trial](tutorial.md#7-optional-full-desktop) combines the roles above.

## Roll back

1. Stop only your foreground trial with `ses quit`. For a managed test unit, verify it is the intended instance before using `systemctl --user stop ses.service`. Undo the startup change through the same manager so the process does not return unexpectedly. A [Nix deployment](../integration/nix.md) can restore the previous generation.
2. Restore saved startup entries, key bindings and configuration files. Restart the original shell or the specific bar, notification server, tray host, wallpaper, OSD and history manager that you moved. Avoid starting services twice if the shell already starts them.
3. Verify the original terminal shortcut, locker, authorization agents and display layout. Recheck notification and tray owners, then test a harmless notification in the test login. If two bars or indicators remain, check both the compositor startup and user units.
4. Keep trial files until the restored setup works. Exiting SES releases its roles. It cannot undo device changes already applied, recover discarded history or reconstruct another application's settings. For an executable downgrade, follow [update and rollback](README.md#update-and-roll-back).
