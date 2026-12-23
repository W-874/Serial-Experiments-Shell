# Multiple outputs, wallpaper and on-screen display

[简体中文](display.zh-CN.md) · [Modules](README.md) · [Configuration](../configuration/README.md) · [Gallery](../gallery.md)

One SES daemon serves the outputs on a Wayland display. The bar, wallpaper and on-screen display (OSD) have independent settings. The latter two are off by default. **Read-only mode can still draw both.** To coexist with another shell, leave unwanted roles off and check which program draws the background and volume indicator.

## Multiple outputs

No extra module or monitor-management permission is needed. SES uses `wl_output` and the compositor's output metadata. The daemon requires `wl_compositor`, `wl_shm` and `zwlr_layer_shell_v1`. Set monitor position, rotation, scale and resolution in the [compositor](../integration/compositors.md). The `display` entry in the [control center](panels.md#display-and-keyboard-hints) explains that division of responsibility.

Run `ses stats` in the daemon's display session. Copy the exact, case-sensitive names from `outputs[].name`. A name such as `wl-3` can be temporary until the compositor supplies one. Recheck after reconnecting a screen. This example removes just the bar on the named output.

```toml
[outputs."HDMI-A-1"]
enable = false
```

Unlisted screens inherit the global settings. Each `[outputs."NAME"]` can replace `enable`, `height`, `left`, `center`, `right` or `iconOnly`. An array replaces the entire list. The following variant puts bars on only two outputs and keeps window titles off the external monitor.

```toml
[bar]
enable = false
right = ["audio", "battery", "control-center"]

[outputs."eDP-1"]
enable = true
iconOnly = ["audio"]

[outputs."DP-1"]
enable = true
height = 30
left = ["launcher", "workspaces"]
right = ["audio", "control-center"]
```

- Click a bar button to open a panel on that screen. Use a compositor shortcut or `ses open hub --output DP-1` to choose a named screen, even with its bar disabled. An unknown target returns `output-unavailable`. Without `--output`, panel commands choose the focused output if known, then the first output.
- Only one root panel is open at a time. Opening another replaces it. Removing the panel's output closes it. Press Esc to go back or run `ses close`. The control center can differ by output because its collection uses the visible bar.
- Layout uses logical pixels. Fractional rendering needs `wp_viewporter` and `wp_fractional_scale_manager_v1`. Otherwise SES uses an integer scale. Divide a surface's `scale120` in `ses stats` by 120 for its scale. For example, 150 means 1.25×.
- Each output adds its own surfaces and buffers. Compare `outputs[].shmBytes` and `surfaces` before and after enabling a role. Service observations are shared. To reduce memory on a large screen, try a solid background or disable wallpaper there.

Review output names before sharing diagnostics. Before presenting, check every visible role, including notifications and titles. A disabled bar still allows panels, popups and OSD. For a working multi-screen layout, see the [output example](../../examples/multi-output.toml).

## Wallpaper

Enable `modules.wallpaper` to create the `ses-wallpaper` background layer. It takes no pointer input or keyboard focus. It has no direct panel, key command or observation topic. No wallpaper service or image file is needed for the default solid black background.

```toml
[modules]
wallpaper = true
```

`wallpaper.enable` defaults to `true` once the module is on. All four fields (`enable`, `mode`, `color` and `image`) can be overridden per output. Here only the laptop receives a background. The other screens stay available for another provider.

```toml
[modules]
wallpaper = true

[wallpaper]
enable = false

[outputs."eDP-1".wallpaper]
enable = true
mode = "solid"
color = "#172033"
```

To use a picture, place a readable PNG or JPEG beside the TOML, change `mode` in the enabled table to `"fit"` and add `image = "background.png"` using the actual filename. Relative paths start at the config directory. Absolute paths work too. Shell variables, `~` and web URLs are not expanded. The `#RRGGBB` color fills uncovered areas.

| Mode | Result |
|---|---|
| `solid` | Use the color and ignore any inherited image. |
| `fill` | Scale proportionally to cover the output, cropping the excess around the center. |
| `fit` | Fit the entire image, leaving the base color visible where needed. |
| `center` | Center at original physical pixel size, clipping if necessary. |
| `tile` | Repeat at original physical pixel size from the top left. |

Use local regular files of 1 byte to 32 MiB, at most 8192 pixels per side and 33,554,432 pixels per image. Check all enabled tables, even for disconnected outputs. A missing file, a missing required path or invalid file size rejects the configuration. `ses check-config` also tries to decode the images. With the daemon already using `display.toml`, validate before requesting a reload.

```sh
ses check-config --config display.toml && ses reload
ses stats
```

A successful reload acknowledges the configuration. The daemon decodes images separately, one at a time, sharing a decoded image across outputs using the same path. Run `ses reload` explicitly after replacing a file in place. The per-generation decode budget is 67,108,864 pixels, separate from output buffers. Solid backgrounds can use a tiny stretched buffer with `wp_viewporter`.

If a picture fails, inspect `wallpaper.loading`, `wallpaper.error` and `outputs[].wallpaper`. A runtime decode failure keeps the previous background, or uses the base color on first load. If the scaled output exceeds the 33,554,432-pixel buffer limit, SES falls back to a stretched color when possible or omits that layer. Try a smaller source for decoder errors and a solid background for oversized outputs. Check for competing background layers. Avoid personal pictures on shared monitors and review image filenames in error reports.

## On-screen display

`modules.osd` enables a transient, click-through overlay. It never takes keyboard focus and cannot be opened as a panel. This example observes native changes without allowing SES to modify device levels.

```toml
[modules]
osd = true

[services]
readOnly = true
```

The OSD follows changes to the default output volume or mute, microphone level or mute and backlight percentage. It needs at least one enabled, working source. [Audio and microphone](audio.md) need the user's PulseAudio-compatible server. [Brightness](power.md#brightness) needs a readable system backlight. Observations do not require write permission. Changes made outside SES count too. An initial reading, unchanged value or pending command does not trigger the indicator. A new observed change restarts the timeout. A disappearing source clears its indicator.

This variant shortens the timeout, moves the indicator on the laptop and suppresses it entirely on a projector. Replace both output names with your own.

```toml
[modules]
osd = true

[osd]
output = "all"
position = "bottom"
margin = 36
timeoutMs = 1100

[outputs."eDP-1".osd]
position = "top-right"
margin = 32

[outputs."HDMI-A-1".osd]
enable = false
```

| Field | Default and values |
|---|---|
| `osd.output` | `"active"` tries compositor focus, the open panel's output, the last pointer interaction with SES, then the first output. `"all"` selects all outputs. An exact output name selects only that screen. |
| `osd.position` | `"bottom"`. Also accepts `"top-left"`, `"top"`, `"top-right"`, `"center"`, `"bottom-left"` and `"bottom-right"`. |
| `osd.margin` | 48 logical pixels, range 0–4096. Placement is clamped to stay on screen and clear the SES bar. |
| `osd.timeoutMs` | 1500 milliseconds, range 100–10000. Applies to all outputs. |

Per-output `osd.enable = false` excludes a screen. Overrides for `position` and `margin` affect only eligible screens. Setting `enable = true` cannot expand the global target or enable a disabled module. An unplugged named target does not redirect the overlay elsewhere.

SES keeps the enabled sources under observation while a connected screen can use the OSD, even without a bar. The overlay itself expires. To troubleshoot, run `ses get audio --json`, `ses get microphone --json` or `ses get brightness --json` and check `status`. Watch `osd` and `outputs[].osd` in `ses stats` immediately after a normal level change. Check the target, exclusions and source switches. Simulated keys in mock mode do not exercise the native observation path.

The OSD has no independent `get` topic. Bind [hardware keys](../integration/cli.md) such as `ses key volume-up` or `ses key brightness-down` in the compositor if you want SES to request real changes. These need a writable backend and device permissions. The overlay can reveal volume and microphone state to an audience. Select a private output or disable the OSD when sharing.
