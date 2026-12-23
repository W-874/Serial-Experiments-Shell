# Multiple monitors, wallpaper and on-screen display

[简体中文](display.zh-CN.md) · [Manual](../README.md) · [Bar layout](bar.md) · [Example layouts](../configuration/cookbook.md) · [Compositors](../integration/compositors.md)

One SES instance handles all monitors in the same Wayland session. You can give each a different bar, background and on-screen display (OSD). Wallpaper and OSD start off disabled. Both can appear in read-only mode.

![Two monitors using Tokyo Night, with only the clock on the right](../../assets/screenshots/live-outputs.png)

## Multiple monitors

Find your monitor names in `outputs[].name` from `ses stats`. Copy the exact spelling and case into the examples. A name such as `wl-3` can be temporary while SES waits for the compositor's output information. Monitor position, rotation, resolution and scale are compositor settings.

To hide just the bar on a projector, use the following. Panels, notifications and volume indicators can still appear there.

```toml
[outputs."HDMI-A-1"]
enable = false
```

To show a bar **only** on selected screens, disable the global bar and turn it on for each one you want. Here the laptop keeps the default left side and the external monitor omits the window title.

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

Each output inherits omitted fields. It can override `enable`, `height`, `left`, `center`, `right` and `iconOnly`. Lists replace the whole region. The [control center](panels.md) can therefore contain different items on each screen. See also [multi-output.toml](../../examples/multi-output.toml).

Clicking a bar button opens the panel on that monitor. A command uses the focused display if known, otherwise the first one. `ses open hub --output DP-1` selects a particular screen even if its bar is off. Unknown names give `output-unavailable`. Opening a second panel replaces the first. Unplugging the monitor closes its panel.

SES measures the layout in logical pixels. Fractional scaling needs `wp_viewporter` and `wp_fractional_scale_manager_v1`. Otherwise SES uses an integer scale. In `ses stats` divide `scale120` by 120. For example, 150 means 1.25×. Service readings are shared, but each display adds its own surfaces and buffers (`surfaces` and `shmBytes`).

## Wallpaper

If you already have a wallpaper program, keep using it. SES leaves the background alone by default. Its built-in wallpaper support takes the image from your configuration and has no picture picker.

For a hand-written TOML file, replace `image` below with the absolute path of an existing PNG or JPEG. If NixOS or Home Manager generates the file, see [image files in Nix](../integration/nix.md#image-files).

```toml
[modules]
wallpaper = true

[wallpaper]
mode = "fill"
image = "/mnt/pictures/mountains.png"
```

This centers and crops the picture to fill every screen. A relative path also works and starts in the configuration directory. SES doesn't expand `~` or shell variables or fetch URLs. The `#RRGGBB` value of `color` fills any margins.

### Leave one monitor alone

To keep a projector on its existing background, append these lines, replacing `HDMI-A-1` with its name. Other screens keep their wallpaper.

```toml
[outputs."HDMI-A-1".wallpaper]
enable = false
```

For the reverse arrangement, set the default for all screens to off and turn the background on for the laptop alone.

```toml
[modules]
wallpaper = true

[wallpaper]
enable = false

[outputs."eDP-1".wallpaper]
enable = true
color = "#172033"
```

`enable` under `[wallpaper]` already defaults to `true`. Set it only to change what monitors inherit. Each monitor can override `enable`, `mode`, `color` and `image`. To stop SES drawing backgrounds on every screen, including ones individually enabled, set `wallpaper = false` under `[modules]`.

### How the picture fits

`mode` selects a drawing method and doesn't accept `false`. Its default, `solid`, ignores the picture even when `image` is set. The `ses-wallpaper` layer takes no pointer or keyboard input and has no separate panel or IPC topic.

| Mode | What you see |
| --- | --- |
| `solid` | The color alone, even with an inherited picture |
| `fill` | A proportional image cropped around the center to fill the screen |
| `fit` | The whole image, with margins if needed |
| `center` | Original physical pixels, centered and clipped at the edges |
| `tile` | Original physical pixels, repeated from the top left |

### Image limits and replacement

Use a local regular file from 1 byte to 32 MiB, up to 8192 pixels per side and 33,554,432 pixels in total. All enabled image paths count, even on disconnected monitors. A missing path, missing file or invalid size prevents reload. `ses check-config` also tries decoding. After replacing just the picture, run `ses reload`.

The daemon decodes images one at a time after accepting the configuration. Screens using the same path share the decoded image. The total decoding budget for one configuration is 67,108,864 pixels. Buffers for display are separate. When decoding fails, the previous picture stays or the base color appears on first load. See `wallpaper.loading`, `wallpaper.error` and `outputs[].wallpaper` in `ses stats`.

If a scaled screen needs more than 33,554,432 pixels, SES stretches a solid color with `wp_viewporter` where possible or leaves out the layer. A solid color can use a tiny buffer on large monitors. If you see a different background, look for a second wallpaper program.

## On-screen display

Enable `modules.osd` to see changes in volume, microphone level, mute or backlight brightness. Changes made by other applications also count. The indicator passes clicks through and never takes keyboard focus.

![A volume indicator near the top of the screen](../../assets/screenshots/osd.png)

This configuration shows the indicator on all screens except a projector. The laptop uses the top right instead of the bottom.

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

- `output` defaults to `"active"`. SES tries compositor focus, the open panel's monitor, the last pointer interaction with SES, then the first monitor. `"all"` targets every screen. An exact name targets only that screen, even if disconnected.
- `position` defaults to `"bottom"`. Other choices are `"top-left"`, `"top"`, `"top-right"`, `"center"`, `"bottom-left"` and `"bottom-right"`.
- `margin` defaults to 48 logical pixels (0–4096). SES keeps the indicator on screen and clear of its bar.
- `timeoutMs` defaults to 1500 milliseconds (100–10000) and applies to all screens. Each observed change restarts the timer.

An output can override position and margin or opt out. Setting its `enable` to `true` can't add it to a different global target or activate a disabled module.

The OSD watches enabled [audio devices](audio.md) and [backlight](power.md) while a connected screen can show it, even with no bar. It waits for a changed reading. Initial values, unchanged readings and pending commands don't trigger it. Losing a device clears its indicator. If nothing appears, check the target and the relevant source with `ses get audio`, `ses get microphone` or `ses get brightness`. The OSD has no separate topic. [Hardware keys](../integration/compositors.md) need permission to change devices even though observing them doesn't.
