# Connecting SES to a Wayland compositor

[简体中文](compositors.zh-CN.md) · [CLI and IPC](cli.md)

Your compositor starts applications at login, binds global keys, places windows and arranges outputs. SES draws desktop layers and translates a small set of requests into panel and device actions. Use one startup method per display. When a user service already runs SES, omit the startup command from the examples and keep the bindings.

## What works where

The matrix describes isolated tests and protocol requirements. Headless Sway and nested niri exercise real Wayland clients on virtual outputs. A protocol advertised by a compositor does not guarantee policy permits its use. Hyprland has no dedicated SES adapter and has not been tested here.

| Capability | niri | Sway | Hyprland and other untested compositors |
|---|---|---|---|
| Bar, panels, input | Tested in nested session | Tested headless | Require layer-shell and a seat for interaction |
| Workspace display and switching | niri IPC, generic display also tested | Tested with ext-workspace activation | Need ext-workspace and per-workspace activation support to switch |
| Title and output focus | Tested via niri event stream | Active window tested via wlroots | Conditional on activated state and output membership |
| Output names and multiple screens | Named nested output tested, multiple physical screens unverified | Virtual hotplug and mixed scales tested | Conditional on usable wl_output data and layer placement |
| Clipboard history | Synthetic text capture tested in nested niri | Both data-control paths tested privately | Conditional on permitted data-control |
| Fractional scale | Nested rendering tested | Headless rendering tested | Integer fallback without both required extensions |

`wl_compositor`, `wl_shm` and `zwlr_layer_shell_v1` are required for the daemon. A missing layer-shell global prevents startup. Use `ses render hub` offline. Check optional protocols with `wayland-info` from wayland-utils. Run the other commands after starting SES on the same display.

```sh
wayland-info | grep -E 'interface:.*(layer_shell|workspace|toplevel|data_control|text_input|viewporter|fractional_scale)'
ses stats
ses open control-center
ses close
```

- Fractional output scaling needs `wp_viewporter` and `wp_fractional_scale_manager_v1`. Use `outputs[].bar.scale120` divided by 120 for the effective bar scale. SES uses output names from Wayland and falls back to a temporary `wl-ID`. Read names from `outputs[].name` after a hotplug before adapting [per-output rules](../../examples/multi-output.toml). An output’s `enable = false` disables its bar, leaving other roles independent.
- A panel can request exclusive layer keyboard focus. The compositor grants it. Check `keyboardFocus` in `ses stats` and use Esc or `ses close` to leave. Launcher composition uses `zwp_text_input_manager_v3` with a compositor-integrated input method. Without it, use ordinary keyboard input.
- Clipboard history is opt-in. SES prefers `ext_data_control_manager_v1` and falls back to `zwlr_data_control_manager_v1`. Without either, capture is unsupported. Use a named Wayland display. History skips the initial selection and is unavailable in mock and read-only modes.

## Choosing desktop data

```toml
[compositor]
adapter = "auto"
```

- `auto` (default) selects niri when `NIRI_SOCKET` is an absolute socket path. An initial connection failure or a missing handshake within two seconds falls back to Wayland. Once confirmed, niri reconnects with a 1–60 second backoff. With a service manager, make sure the daemon inherits the compositor's current display and socket environment.
- `niri` selects niri IPC when given an absolute socket path and retries a failed connection. Without that path SES uses Wayland. The event stream provides workspaces, titles and focus. Activation checks the current output and workspace ID.
- `wayland` ignores niri IPC. [ext-workspace-v1](https://wayland.app/protocols/ext-workspace-v1) publishes groups and active workspaces. Without `activate` SES can only display them. The [wlroots foreign-toplevel protocol](https://wayland.app/protocols/wlr-foreign-toplevel-management-unstable-v1) supplies activated windows and output associations. A window list alone cannot identify focus. Missing workspace or title protocols leave the respective module without data. Window and workspace changes apply at their protocol commit boundaries. An output rename can update a committed association independently.

Change `adapter` and use `ses reload` to replace subscriptions. `--mock` overrides adapter selection. Read-only mode prevents workspace activation. Inspect the `compositor` object returned by `ses stats`. With no workspace, title or active-output OSD consumer, absent subscriptions are expected.

## Bindings and startup

These fragments assume `ses` is on the compositor's PATH and use your normal SES config. Merge only the keys you want, resolve conflicts and keep a working terminal shortcut. [Daily desktop](../../examples/daily.toml) enables the panels used here. For a custom config, merge the following keys only if you want all three roles. First resolve conflicts with other notification servers and decide whether to retain copied data in memory.

```toml
[modules]
osd = true
notifications = true
clipboard = true

[osd]
output = "active"
position = "bottom"
```

OSD follows volume, mute and backlight changes, including changes made by external tools. The initial read is silent. There is no `ses open osd`. With `active` SES tries confirmed focus, the panel output, the last pointer interaction and then the first screen.

### niri

The [niri integration](../../examples/compositors/niri.kdl) uses [separate executable arguments](https://github.com/niri-wm/niri/wiki/Configuration%3A-Key-Bindings). Include the file once using `include "ses.kdl"` after placing it beside your niri config as `ses.kdl`, or merge its bindings by hand. Startup takes effect in a new session.

| Key | Action |
|---|---|
| Mod+D, C, I | Launcher, control center, hub |
| Mod+N, V, M | Notifications, clipboard, media |
| Mod+A, B, W | Audio, Bluetooth, network |
| Hardware audio, microphone, brightness and playback keys | Send the corresponding `ses key` command |
| Mod+Shift+L, Mod+Shift+P | Lock confirmation, session menu |

**Keep your direct locker shortcut.** Opening lock UI does not secure the screen. Confirmation requires a trusted external locker responding to logind. Verify it independently. The optional [style](../../examples/compositors/style.kdl) includes [wallpaper rules](../../examples/compositors/wallpaper.kdl). Keep these two files together if you want the wallpaper fixed between workspaces. The style also changes borders and gaps.

### Sway

Merge the [Sway fragment](../../examples/compositors/sway.conf) into your config. `exec` starts SES once, and `bindsym --no-repeat` avoids toggling repeatedly while a key is held. Workspace support depends on the Wayland protocol exposed by your Sway build. SES does not use the Sway command socket.

These checks parse the fragments without changing your desktop. The examples were checked with niri 26.04 and Sway 1.12. Validate your combined file too.

```sh
niri validate -c examples/compositors/niri.kdl
niri validate -c examples/compositors/style.kdl
sway -C -c "$PWD/examples/compositors/sway.conf"
```

### Hyprland and other layer-shell compositors

Use the [Lua fragment](../../examples/compositors/hyprland.lua) with the documented [startup event](https://wiki.hypr.land/configuring/core/autostart/) and [Lua bindings](https://wiki.hypr.land/0.55.0/configuring/basics/binds/), or the [legacy fragment](../../examples/compositors/hyprland.conf) for [0.54 syntax](https://wiki.hypr.land/0.54.0/configuring/binds/). Both are documentation-based examples, untested on Hyprland. Use only the matching syntax. For any other compositor, map its autostart facility to `ses daemon` and a nonrepeating shortcut to `ses toggle launcher`. Try `ses open audio` from a terminal before diagnosing key bindings.
