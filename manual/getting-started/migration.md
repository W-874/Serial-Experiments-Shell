# Moving one feature at a time

[简体中文](migration.zh-CN.md) · [Installation](README.md) · [Troubleshooting](troubleshooting.md)

Keep a copy of your working configuration, the original login option and a terminal shortcut you can use without any shell UI. Record which compositor command or user unit starts each component. Change just one provider at a time in a separate test login. Use a separate user when the test needs its own session bus or systemd user manager. A second Wayland display under the same account can still share both.

## Start with panels

Keep your current bar, launcher, locker and services running. In one terminal run `ses daemon --read-only --config examples/standalone.toml`. In another run `ses toggle audio` or `ses toggle hub`. This example disables the bar, launcher and notifications. A media-only alternative is `ses daemon --read-only --config examples/media.toml` followed by `ses open media`. Quit the trial with `ses quit` before changing examples.

For a bar with the original tools still in charge, save this as `trial.toml` and run `ses check-config --config trial.toml`. Try `ses daemon --config trial.toml` in the test login without starting the original bar. Two bars can reserve screen space at once.

```toml
[bar]
left = ["workspaces", "window-title"]
center = ["clock"]
right = ["audio", "battery", "control-center"]

[modules]
notifications = false
launcher = false
tray = false
clipboard = false
wallpaper = false
osd = false
power = false
lock = false

[services]
readOnly = true
```

## Starting from Waybar

Recreate the layout in TOML. SES does not import JSONC, CSS or custom script modules. Leave scripts, watchers and specialized widgets in separate tools if you depend on them.

| Existing role | SES equivalent | Check before switching |
| --- | --- | --- |
| Workspace list and focused window | `bar.left` with `workspaces`, `window-title` | The [adapter](../integration/compositors.md) must receive the corresponding data. Some compositors expose only one of the two. |
| Clock and calendar | `bar.center = ["clock"]` and `ses toggle hub` | The clock opens available calendar, media and notification sections. |
| Audio, backlight, Wi-Fi and battery | `audio`, `brightness`, `network`, `battery` in `bar.right` | Check readings with `ses get audio`, for example. Keep external monitor brightness tools. |
| Tray | `modules.tray = true` and `"tray"` in `bar.right` | Requires native, writable mode. An existing watcher can stay. Two hosts can show duplicate icons. |
| Click actions and custom menus | Compositor bindings to `ses toggle control-center` or a specific panel | Keep arbitrary commands in compositor bindings or standalone programs. |

Removing a bar entry can move it to the control center. Disable the corresponding module to remove its panel too. See the [configuration guide](../configuration/README.md) for output overrides, grouping and exclusions.

## Starting from DMS or standalone tools

Before changing a session-wide shell, identify the programs that provide the lock screen, idle handling, login greeter, credentials, authorization prompts, input method and hardware keys. Keep these working independently. In particular, test your trusted locker, authentication and resume path in a recoverable session. A logind lock request alone cannot secure the display.

1. Keep the compositor's existing window rules, output arrangement and global keys. Start the trial configuration above. Enable real controls only after reviewing `services.readOnly` and restarting without `--read-only` if you used that flag.
2. To move the application shortcut from a standalone launcher, enable `modules.launcher` and bind an unused key to `ses toggle launcher`. Test names, IME, terminal applications and Desktop Actions. Keep the original binding until the new one works. To retain the existing launcher, leave the module off.
3. Choose one volume or brightness adjustment per key. Keep the existing commands and enable only `modules.osd` for feedback, or replace those commands with `ses key volume-up` and `ses key brightness-up` and their down variants. Disable any duplicate OSD. Bind `ses key play-pause` only if you want SES to select the MPRIS player. See [key examples](../integration/compositors.md).
4. Use only one wallpaper provider per output. For notifications, keep `modules.notifications = false` with mako or another server. When you hand over that role, allow the old service to release its name and review any automatic reactivation before enabling SES. SES cannot import the old history. Check `ses get notifications` and `ses get tray` after enabling each.
5. If a tool such as cliphist already keeps history, leave `modules.clipboard = false`. To opt in later, review any old capture commands and stored history separately. SES captures subsequent copies in memory. Its privacy toggle has no effect on other tools.
6. Review [daily.toml](../../examples/daily.toml) as a complete example. It expects an external Wi-Fi agent and enables temporary SES Bluetooth authorization. Keep trusted agents for every role still delegated. Keep external tools for VPN editing, night color, idle inhibition, monitor layout and keyboard settings.

Once the chosen roles work, select one startup route for SES. Avoid starting it through both the compositor and a user unit. Keep a tested fallback login.

## Roll back

Close the trial with `ses quit`, or stop the managed test instance with `systemctl --user stop ses.service`. Disable its startup route using the same method that enabled it. Restore the saved startup entries and shortcuts, then restore the previous bar, notification server, tray host, OSD, wallpaper and history manager as needed. Check your locker and authorization agents. A [Nix deployment](../integration/nix.md) can instead restore the previous generation. Verify the restored session before removing the trial files. Exiting SES releases its roles but does not undo device changes, recreate discarded history or restore another application's configuration.
