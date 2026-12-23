# Connecting SES to a Wayland compositor

[简体中文](compositors.zh-CN.md) · [CLI and IPC](cli.md) · [Migration](../getting-started/migration.md) · [Security and privacy](../security.md)

Your compositor or window manager controls global shortcuts, windows, workspaces and output placement. SES draws layers and accepts local panel and device requests. Choose one startup method per display. If a user service already runs SES, omit the startup commands below and keep the bindings.

## What works where

Tests use real Wayland clients on virtual outputs. “Tested” refers to the listed paths in [Wayland tests](../../scripts/test-wayland.py), [desktop adapters](../../scripts/desktop/test_desktop.py), [key bindings](../../scripts/desktop/test_bindings.py) and [isolated desktop tests](../../scripts/desktop/test_daily.py). Hardware, a particular distribution and a complete login session need separate verification.

| Environment | Evidence and limits |
|---|---|
| niri 26.04, nested | Tested layer surfaces, keyboard focus, named output, fractional scaling, niri IPC titles and workspace activation, synthetic clipboard text and selected bindings. The generic adapter also displays workspaces. Multiple physical screens remain unverified. |
| Sway 1.12, headless | Tested panels, keyboard focus, workspace activation via ext-workspace, active window via wlroots, virtual hotplug and mixed scales. [Clipboard tests](../../scripts/desktop/test_clipboard.py) cover both data-control paths. |
| Hyprland | Unverified. Separate examples for Lua and legacy syntax. Generic protocol support only. |
| River and river-classic | Unverified. No River-specific workspace, tag or window manager adapter. Check each interface below. |
| Other Wayland sessions | Conditional. Missing optional protocols give partial functionality. A missing required global prevents the daemon from starting. |
| X11-only session | Unsupported for the daemon. Offline configuration checks, renders and theme commands still work. |

### Wayland protocols

Use `wayland-info` from wayland-utils in the target session. Seeing an interface means it is advertised to that client. The compositor may still restrict its use. Run the SES commands after starting the daemon on the same display.

```sh
wayland-info | grep -E 'interface:.*(wl_compositor|wl_shm|wl_output|wl_seat|layer_shell|workspace|toplevel|data_control|text_input|viewporter|fractional_scale)'
ses stats
ses open control-center
ses close
```

| Feature | SES needs | Without it |
|---|---|---|
| Bar, panels, wallpaper, notification popups and OSD | `wl_compositor`, `wl_shm` and `zwlr_layer_shell_v1` | Daemon startup fails even in mock mode. Use `ses render hub` for an offline preview. |
| Location and interaction | Usable `wl_output` information, a `wl_seat` with the relevant devices and compositor-granted focus | No screen means no panel target. A layer may be visible without keyboard focus. Check `keyboardFocus` in `ses stats`. |
| Fractional scale | Both `wp_viewporter` and `wp_fractional_scale_manager_v1` | Integer output scaling. Divide `outputs[].bar.scale120` by 120 when the bar is present. |
| Workspaces on the generic adapter | `ext_workspace_manager_v1` and output group membership | No workspace data. Without the per-workspace `activate` capability SES can only display the workspace. |
| Title and focus on the generic adapter | `zwlr_foreign_toplevel_manager_v1` with activated state and output associations | A window list alone cannot establish focus. SES needs one active window associated with one output to infer the focused display. |
| Launcher and clipboard search composition | `zwp_text_input_manager_v3` and a compositor-integrated input method | Ordinary keyboard input only. |
| Clipboard history | `ext_data_control_manager_v1` or, as a fallback, `zwlr_data_control_manager_v1`, with a named display and a seat | No capture. SES skips the initial selection and disables history in mock and read-only modes. |

Device controls, notification ownership, tray hosting and MPRIS also require separate [services and permissions](../modules/README.md). A working bar only verifies the display path.

## Choosing desktop data

```toml
[compositor]
adapter = "auto"
```

- `auto` (default) selects niri when `NIRI_SOCKET` is an absolute socket path. An initial connection failure or a missing handshake within two seconds falls back to Wayland. Once confirmed, niri reconnects with a 1–60 second backoff. With a service manager, make sure the daemon inherits the compositor's current display and socket environment.
- `niri` selects niri IPC when given an absolute socket path and retries a failed connection. Without that path SES uses Wayland. The event stream provides workspaces, titles and focus. Activation checks the current output and workspace ID.
- `wayland` ignores niri IPC. [ext-workspace-v1](https://wayland.app/protocols/ext-workspace-v1) publishes groups and active workspaces. Without `activate` SES can only display them. The [wlroots foreign-toplevel protocol](https://wayland.app/protocols/wlr-foreign-toplevel-management-unstable-v1) supplies activated windows and output associations. A window list alone cannot identify focus. Missing workspace or title protocols leave the respective module without data. Window and workspace changes apply at their protocol commit boundaries. An output rename can update a committed association independently.

Change `adapter` and use `ses reload` to replace subscriptions. `--mock` overrides adapter selection. Read-only mode prevents workspace activation. Inspect the `compositor` object returned by `ses stats`. With no workspace, title or active-output OSD consumer, absent subscriptions are expected.

## niri setup

### 1. Try an independent panel

Install `ses` on the PATH inherited by niri. Start in a terminal inside the intended niri session, from the SES checkout. Keep your current bar, DMS and direct terminal and locker shortcuts. If `ses stats` already succeeds, identify the existing instance before trying a second startup. If it fails, distinguish an absent socket from a wrong display or a permissions error.

Run the following foreground trial only on a display without SES. The [standalone configuration](../../examples/standalone.toml) draws no bar and leaves the existing desktop in charge of notifications. The flag blocks device writes.

```sh
command -v ses
niri msg outputs
ses check-config --config examples/standalone.toml
ses daemon --read-only --config examples/standalone.toml
```

In another terminal on the same display, inspect `services.mode` (`readOnly`), `outputs[].name` and `panelOutput`. With the bar disabled, an idle trial can have no surfaces and no niri subscription. Opening the control center should create a panel. A device inside it may report that a service is missing. Stop just this trial before changing the startup flags.

```sh
ses open control-center
ses stats
ses close
ses quit
```

### 2. Choose which roles to take over

For a bar alongside another shell, start with [coexist.toml](../../examples/configs/coexist.toml). For the full set of bindings below, review [daily.toml](../../examples/daily.toml). It enables clipboard capture, notification handling, a tray, wallpaper, OSD and real controls. Keep a copy of your previous configuration. Put your chosen settings in `$XDG_CONFIG_HOME/ses/config.toml` (normally `~/.config/ses/config.toml`), or use the corresponding [Home Manager settings](nix.md).

When migrating from DMS, keep the old login path available and move one role at a time. Identify which DMS startup hooks, includes or user services provide each binding. Keep input methods, idle handling, authentication prompts and a trusted locker available independently. Check [migration and rollback](../getting-started/migration.md) before transferring a session-wide role.

- Leave `modules.notifications` off while another server owns `org.freedesktop.Notifications`. SES waits for that name to become free. It cannot import the previous server’s history.
- Keep only the desired tray host and one wallpaper provider per output. Otherwise icons can appear twice and background layers can obscure each other.
- Leave `modules.clipboard` off if another manager should retain copies. Two capture tools have independent histories. The SES privacy toggle affects only SES.
- Assign one volume, microphone and brightness command per key. If an existing command already changes the device, keep it and enable only SES feedback if desired.

To enable OSD, notifications and clipboard history, merge these keys into the existing TOML tables after resolving conflicts. Avoid defining a table twice.

```toml
[modules]
osd = true
notifications = true
clipboard = true

[osd]
output = "active"
position = "bottom"
```

Run `ses check-config` without a file and verify the reported path. Start `ses daemon` manually once. Try `ses toggle control-center`. With the daily example, also test `ses toggle launcher`, `ses get notifications` and `ses get tray`, then verify `clipboard.listening` in `ses stats`. The coexistence example intentionally disables these four features. Use `ses quit` when finished with the manual instance.

### 3. Start at login and bind keys

The ready-to-merge [niri.kdl](../../examples/compositors/niri.kdl) contains `spawn-at-startup "ses" "daemon"` and the bindings in the table below. It is a fragment. Keep your existing niri configuration, particularly terminal and exit shortcuts. In niri 25.11 or later, save a reviewed copy as `ses.kdl` next to [your active config](https://niri-wm.github.io/niri/Configuration%3A-Introduction.html), normally `~/.config/niri/config.kdl`. Add this line once at the top level. With older versions, merge chosen bindings into your existing `binds` section and keep the startup command at top level.

```kdl
include "ses.kdl"
```

[Includes](https://niri-wm.github.io/niri/Configuration%3A-Include.html) are positional. A later binding can replace an earlier one. Resolve collisions before saving, especially keys used for locking, navigation and window management. The [startup command](https://niri-wm.github.io/niri/Configuration%3A-Miscellaneous.html) takes effect at the next niri startup. Editing bindings can take effect immediately. For a managed SES user service, remove `spawn-at-startup`. Use an absolute executable path throughout if the compositor cannot find `ses`. Supply each [spawn argument separately](https://niri-wm.github.io/niri/Configuration%3A-Key-Bindings.html), including an absolute config path if you add `"--config"`.

Check the fragments from the checkout and validate the active configuration. Treat the last command as a check of the default niri config. Pass `-c` with the actual file if your session chooses a custom path.

```sh
niri validate -c examples/compositors/niri.kdl
niri validate -c examples/compositors/style.kdl
niri validate
```

| niri key | Command or effect | Prerequisite |
|---|---|---|
| Mod+D | `ses toggle launcher` | Launcher enabled. Try a search before launching anything. |
| Mod+C, Mod+I | Toggle control center and hub respectively | Enabled sections in the selected panel. |
| Mod+N, Mod+V | Toggle notifications and clipboard | Opt in to each role first. F2 toggles privacy mode. Entering privacy mode clears SES history. |
| Mod+M | `ses toggle media` | A session MPRIS player for live controls. |
| Mod+A, Mod+B, Mod+W | Toggle audio, Bluetooth and network | Corresponding service available. |
| XF86AudioRaiseVolume, XF86AudioLowerVolume | `ses key volume-up`, `ses key volume-down` | Writable PulseAudio-compatible output. |
| XF86AudioMute, XF86AudioMicMute | `ses key mute`, `ses key mic-mute` | Default output and microphone respectively. |
| XF86MonBrightnessUp, XF86MonBrightnessDown | `ses key brightness-up`, `ses key brightness-down` | A supported backlight and permission to write through logind. |
| XF86AudioPlay, XF86AudioPrev, XF86AudioNext | `ses key play-pause`, `ses key previous`, `ses key next` | Player must advertise the action. |
| Mod+Shift+L, Mod+Shift+P | `ses open lock`, `ses toggle session` | Opens the lock confirmation or session menu. Keep a trusted external locker and its direct shortcut. |

`repeat=false` prevents repeated toggles while holding a key. Volume and brightness steps can repeat. The OSD reacts to observed audio, microphone and backlight changes, including external changes. Initial values are silent. The OSD has no panel command. If an action fails, try the corresponding `ses get` topic from a terminal and check the [CLI error](cli.md) before changing your bindings.

The smaller [bindings.kdl](../../examples/compositors/bindings.kdl) is an alternative for an existing startup method. Its layout differs, including Mod+Space for the launcher. The automated nested key test uses this smaller set. The larger `niri.kdl` has been syntax-checked and exercised for startup in a nested session. Individual hardware buttons and a real login remain local checks.

### 4. Check multiple monitors

Compare [`niri msg outputs`](https://niri-wm.github.io/niri/Configuration%3A-Outputs.html) with `outputs[].name` in `ses stats`. Use the SES name verbatim in your [per-output rules](../../examples/configs/displays.toml) and commands. Substitute a connected output for `DP-1`. Missing Wayland names get temporary `wl-ID` labels.

```sh
niri msg outputs
ses stats
ses open audio --output DP-1
ses stats
ses close
```

Check `panelOutput`. An unqualified panel request uses confirmed focus or the first screen. Only one root panel can be open at once. Removing its output closes it. The active-output OSD additionally considers the open panel and last pointer interaction before falling back to the first output. Setting `outputs."DP-1".enable = false` hides only that bar. Wallpaper and OSD have independent output settings.

For stationary wallpaper across niri workspaces, see the [wallpaper rule](../../examples/compositors/wallpaper.kdl). It targets the `ses-wallpaper` namespace. The optional [style](../../examples/compositors/style.kdl) includes it and also changes gaps and borders. Keep both files together if using the style. Skip the style when keeping your current layout.

### 5. Verify login or roll back

At the next login run `ses stats` once. If it fails, check that niri can find the executable and supplies the same `WAYLAND_DISPLAY` and `XDG_RUNTIME_DIR` as your terminal. For a managed service check its environment and `NIRI_SOCKET` too. With workspace or title modules shown and the default adapter, expect `compositor.adapter` to be `niri` and `compositor.connected` to be true. If the launcher is enabled, press its key once, press Esc, then check that keyboard focus returned to the previous application.

To roll back, remove the SES include or merged bindings and startup entry. Restore the saved niri and shell configuration, then validate it. Use `ses quit` for a manually or compositor-started instance. For a managed service stop the specific test unit and disable its startup route in the configuration that created it. Restore the previous bar, notification owner, tray, wallpaper, clipboard and keys. Check the locker independently. Quitting SES cannot undo a device change or recover discarded history.

## Sway

Merge the [Sway fragment](../../examples/compositors/sway.conf) into your existing config after checking for conflicts. [Sway’s `exec`](https://github.com/swaywm/sway/blob/master/sway/sway.5.scd) starts SES once, and `bindsym --no-repeat` avoids repeated toggles. Omit `exec` if a service already starts SES. Test `ses toggle launcher` in a terminal, then try Mod4+D. SES uses Wayland protocols for workspace and title data. It does not need the Sway command socket.

The following syntax check passed with Sway 1.12. Validate the combined file as well.

```sh
sway -C -c "$PWD/examples/compositors/sway.conf"
```

## Hyprland

Choose the [Lua fragment](../../examples/compositors/hyprland.lua) for [Lua bindings](https://wiki.hypr.land/0.55.0/configuring/basics/binds/) and the [startup event](https://wiki.hypr.land/configuring/core/autostart/), or the [legacy fragment](../../examples/compositors/hyprland.conf) for [0.54 syntax](https://wiki.hypr.land/0.54.0/configuring/binds/). Use only the syntax matching your installation. Both are documentation-based examples. Start SES manually first and test `ses toggle launcher`, then bind Super+D. Check the generic workspace and toplevel interfaces separately. SES has no Hyprland IPC adapter.

## River and other Wayland compositors

[River 0.4](https://isaacfreund.com/blog/river-window-management/) delegates bindings and window management to a separate window manager. Use that manager’s instructions to bind a nonrepeating shortcut to `ses toggle launcher` and arrange a single `ses daemon` startup in the session. [river-classic is a different configuration target](https://isaacfreund.com/software/river/). SES cannot act as River’s window manager or consume River-specific tags.

For an untested session, first check the required globals, then run the standalone read-only trial above without the niri commands. If the panel opens, check focus and exit with Esc or `ses close`. Try a bar, workspace display, scaling and clipboard support separately. Retain an existing provider for each unavailable feature. If layer-shell is absent, changing `compositor.adapter` cannot supply it.
