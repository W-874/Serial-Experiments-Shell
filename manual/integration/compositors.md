# Compositors and keyboard shortcuts

[简体中文](compositors.zh-CN.md) · [Manual](../README.md) · [Autostart](../getting-started/autostart.md) · [Command line](cli.md) · [Using another bar](../getting-started/migration.md)

Try `ses toggle audio` in a terminal while SES is running. If the panel opens, the same command can go on a shortcut. Your compositor handles the shortcut, window layout, workspaces and screen positions. If a [user service](nix.md) already starts SES, omit the startup line in the examples.

## niri

Add the following to [your niri configuration](https://niri-wm.github.io/niri/Configuration%3A-Introduction.html), usually `~/.config/niri/config.kdl`. If you have a `binds` section, put the individual shortcuts there. Leave the startup line at the top level. Replace any existing assignment for a key you intend to use.

```kdl
spawn-at-startup "ses" "daemon"

binds {
    Mod+D repeat=false { spawn "ses" "toggle" "launcher"; }
    Mod+A repeat=false { spawn "ses" "toggle" "audio"; }
    XF86AudioRaiseVolume { spawn "ses" "key" "volume-up"; }
    XF86AudioLowerVolume { spawn "ses" "key" "volume-down"; }
}
```

Pass each [argument separately](https://niri-wm.github.io/niri/Configuration%3A-Key-Bindings.html). If niri can't find `ses`, substitute the full path from `command -v ses`. Use an absolute path for a custom `"--config"` argument too. `repeat=false` keeps a held key from repeatedly opening and closing a panel. Volume steps can repeat.

Run `niri validate`, or `niri validate -c FILE` for a custom path. Bindings can change immediately. The [startup command](https://niri-wm.github.io/niri/Configuration%3A-Miscellaneous.html) runs at the next niri startup. To use the bindings now, run `ses daemon` once if needed.

### More niri shortcuts

The [full example](../../examples/compositors/niri.kdl) includes the bindings below. On niri 25.11 or later, you can save the fragment as `ses.kdl` beside `config.kdl` and add `include "ses.kdl"` at the top level. [Include order](https://niri-wm.github.io/niri/Configuration%3A-Include.html) matters. A later binding can replace an earlier one. The shorter [bindings.kdl](../../examples/compositors/bindings.kdl) uses Mod+Space for the launcher and assumes SES is already running. Choose one set and keep your terminal and direct locker shortcuts.

| niri key | Command or effect | Prerequisite |
|---|---|---|
| Mod+D | `ses toggle launcher` | Launcher enabled. |
| Mod+C, Mod+I | Toggle control center and hub respectively | Enabled sections in the selected panel. |
| Mod+N, Mod+V | Toggle notifications and clipboard | Enable each module first. F2 in the clipboard panel turns privacy mode on or off. Turning it on clears SES history. |
| Mod+M | `ses toggle media` | A session MPRIS player for live controls. |
| Mod+A, Mod+B, Mod+W | Toggle audio, Bluetooth and network | Corresponding service available. |
| XF86AudioRaiseVolume, XF86AudioLowerVolume | `ses key volume-up`, `ses key volume-down` | Writable PulseAudio-compatible output. |
| XF86AudioMute, XF86AudioMicMute | `ses key mute`, `ses key mic-mute` | Default output and microphone respectively. |
| XF86MonBrightnessUp, XF86MonBrightnessDown | `ses key brightness-up`, `ses key brightness-down` | A supported backlight and permission to write through logind. |
| XF86AudioPlay, XF86AudioPrev, XF86AudioNext | `ses key play-pause`, `ses key previous`, `ses key next` | Player must advertise the action. |
| Mod+Shift+L, Mod+Shift+P | `ses open lock`, `ses toggle session` | Opens the lock confirmation or session menu. Keep a trusted external locker and its direct shortcut. |

If another shortcut already adjusts a device, keep a single command for it. [On-screen indicators](../modules/display.md) can follow external changes too. The [daily configuration](../../examples/daily.toml) enables these along with notifications, clipboard history, wallpaper and tray. See [migration](../getting-started/migration.md) before changing which program provides each service.

### Screens and workspaces

Compare [`niri msg outputs`](https://niri-wm.github.io/niri/Configuration%3A-Outputs.html) with `outputs[].name` in `ses stats`. Use the SES name in [monitor settings](../modules/display.md) and commands such as `ses open audio --output DP-1`. Without a name, SES uses the focused output or the first screen. Unplugging the screen closes its panel. Disabling a screen's bar leaves its wallpaper and indicators independent.

To keep the wallpaper still while scrolling through workspaces, use the [`ses-wallpaper` layer rule](../../examples/compositors/wallpaper.kdl). The optional [style.kdl](../../examples/compositors/style.kdl) includes that file and changes gaps and borders. Keep the two files together if you use it.

## Sway

In `~/.config/sway/config`, [`exec`](https://github.com/swaywm/sway/blob/master/sway/sway.5.scd) runs on startup and `--no-repeat` makes the shortcut fire once per press. SES gets workspaces and titles over Wayland, without using Sway's command socket.

```sway
exec ses daemon
bindsym --no-repeat Mod4+d exec ses toggle launcher
bindsym --no-repeat Mod4+a exec ses toggle audio
bindsym XF86AudioRaiseVolume exec ses key volume-up
bindsym XF86AudioLowerVolume exec ses key volume-down
```

The [Sway example](../../examples/compositors/sway.conf) adds microphone, brightness, notification and clipboard bindings. To check the combined file, run `sway -C -c "$HOME/.config/sway/config"`. Shell commands on this page work in sh, Bash, zsh and fish.

## Hyprland and River

For Hyprland, choose the [Lua example](../../examples/compositors/hyprland.lua) for [0.55 bindings](https://wiki.hypr.land/0.55.0/configuring/basics/binds/) and the [startup event](https://wiki.hypr.land/configuring/core/autostart/), or [hyprland.conf](../../examples/compositors/hyprland.conf) for [0.54 syntax](https://wiki.hypr.land/0.54.0/configuring/binds/). Both assign Super+D to the launcher. These examples follow the upstream documentation. They haven't been tried in a live Hyprland session.

[River 0.4](https://isaacfreund.com/blog/river-window-management/) delegates shortcuts to a separate window manager. Bind `ses toggle launcher` there and start `ses daemon` once in the session. [river-classic](https://isaacfreund.com/software/river/) uses a different configuration. SES has no River tag or Hyprland IPC support. Both depend on the Wayland protocols below. River hasn't been tested here.

## How SES finds workspaces and window titles

The default works on niri and Sway. Set `adapter` in `config.toml` only if you need to change the source. `ses reload` replaces the subscriptions.

```toml
version = 2
[compositor]
adapter = "auto"
```

- `auto` tries niri when `NIRI_SOCKET` names an existing absolute socket. If the first connection fails or the handshake takes over two seconds, SES uses Wayland. After a successful connection, it retries niri with delays of 1–60 seconds.
- `niri` retries the supplied absolute socket even if it isn't available yet. With no absolute path it uses Wayland. The event stream supplies focus, workspaces and titles. Activation uses the current screen and workspace ID.
- `wayland` ignores niri IPC. [ext-workspace](https://wayland.app/protocols/ext-workspace-v1) supplies groups and workspaces. [Foreign toplevel management](https://wayland.app/protocols/wlr-foreign-toplevel-management-unstable-v1) supplies active windows and screen associations. Updates take effect on protocol commits. An output rename can update an existing association.

Read-only sessions can show workspaces but can't switch them. `ses stats` includes `compositor`. SES can drop subscriptions when nothing needs a workspace, window title or active screen for indicators.

## Wayland requirements

SES has run on nested niri 26.04 and headless Sway 1.12, including keyboard focus, workspace switching, titles and fractional scaling. Sway also covered virtual hotplug and mixed scales. These environments don't cover every physical monitor or login setup. An X11-only session cannot run the daemon.

If a particular feature is missing, run `wayland-info` from wayland-utils on the same display. A listed interface can still be restricted by the compositor.

| Feature | Required interfaces or information |
| --- | --- |
| Starting SES | `wl_compositor`, `wl_shm` and `zwlr_layer_shell_v1`. Changing adapters cannot replace layer-shell |
| Interaction | A usable `wl_output`, `wl_seat` with input devices and compositor-granted focus. For keyboard trouble, see `keyboardFocus` in `ses stats` |
| Fractional scaling | `wp_viewporter` and `wp_fractional_scale_manager_v1` together. Otherwise SES uses integer scaling |
| Workspaces over Wayland | `ext_workspace_manager_v1` with output groups. Switching also requires `activate` on the workspace |
| Title and focus over Wayland | `zwlr_foreign_toplevel_manager_v1` with active state. Inferring focus needs one active window on one screen |
| Composing text in searches | `zwp_text_input_manager_v3` and a working input method. Ordinary key input works without them |
| Clipboard history | `ext_data_control_manager_v1` or `zwlr_data_control_manager_v1`, a named display and a seat. Capture skips the original selection and stays off in read-only sessions |

For audio, notifications, media, tray and other desktop services, see [module requirements](../modules/README.md).
