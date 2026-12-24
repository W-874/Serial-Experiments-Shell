# Multiple monitors, wallpaper and on-screen display

[简体中文](display.zh-CN.md) · [Manual](../README.md) · [Bar layout](bar.md) · [Example layouts](../configuration/cookbook.md) · [Compositors](../integration/compositors.md)

One SES instance handles all monitors in the same Wayland session. You can give each a different bar, background and on-screen display (OSD). Wallpaper and OSD start off disabled. Both can appear in read-only mode.

![Two monitors using Tokyo Night, with only the clock on the right](../../assets/screenshots/live-outputs.png)

## Multiple monitors

Find your monitor names in `outputs[].name` from `ses stats`. Copy the exact spelling and case into the examples. A name such as `wl-3` can be temporary while SES waits for the compositor's output information. Monitor position, rotation, resolution and scale are compositor settings.

```toml
version = 2
[modules.wallpaper]
enable = true

[layout]
center = ["clock"]

[outputs.DP-1.layout]
left = ["launcher", "workspaces"]
right = ["tray", "audio", "network"]

[outputs.HDMI-A-1.layout]
left = ["workspaces"]
right = ["window-title"]

[outputs.HDMI-A-1.modules.wallpaper]
color = "#192f40"

[outputs.DP-2]
enable = false
```

`outputs.DP-2.enable = false` removes all SES surfaces there. Use `outputs.DP-1.layout.enable = false` to hide only the bar, or `outputs.DP-1.modules.wallpaper.enable = false` to remove just the background. Clipboard, tray and notifications are shared across screens.

## Wallpaper

The `daily` preset already allows switching wallpapers. To add that ability to your own layout, set `programs.ses.settings.modules.wallpaper.enable = true;` in Home Manager, or enable the module in TOML. With `fill` and no fixed image, SES shows the fallback color until you choose a picture.

```toml
version = 2
[modules.wallpaper]
enable = true
mode = "fill"
color = "#000000"
```

Now change pictures without rebuilding. The first command sets a global background. The second overrides it on DP-1. Resetting DP-1 reveals the global choice.

```sh
ses wallpaper set ~/Pictures/lake.jpg
ses wallpaper set ~/Pictures/dusk.webp --output DP-1
ses wallpaper get --output DP-1 --json
ses wallpaper reset --output DP-1
ses wallpaper reload
```

SES checks PNG, JPEG and static WebP images before replacing the managed copy at `$XDG_DATA_HOME/ses/wallpapers/current` (normally `~/.local/share/ses/wallpapers/current`). Per-monitor copies live under `outputs/`. Moving the original, restarting or applying a Home Manager generation leaves that copy intact. `reset` removes only the copy for the selected scope.

Saving a picture can succeed while SES is stopped or the desktop is showing a fixed image. Run `ses wallpaper get --json` to see whether the daemon is running (`running`), the saved path (`saved`) and each screen’s `source`, `image` and `state` under `outputs`. Compare `declared` with `image` if a configured file cannot be loaded. While `state` is `pending`, wait a moment and check again. The output list is empty when SES is unreachable or the selected display is disconnected. These paths can reveal private filenames. Omit them when sharing diagnostics.

Disabling the monitor or wallpaper wins. Next comes an explicit image or solid color on that monitor, its saved choice, a global image or solid color, the global saved choice, then the background color. The command warns you about overrides. For a color behind a picture, set `mode = "fit"` alongside `color`. Color alone requests a solid background.

To follow a specific file, set `modules.wallpaper.image`. Changes, replacements and repairs trigger a refresh. If the file goes missing or breaks, the last good image stays or the background color appears. Use a local file up to 32 MiB, 8192 pixels per side and 33,554,432 pixels overall. Check `wallpaper.error` in `ses stats`.

### How the picture fits

`mode` selects how to draw a picture. Specifying `image` or enabling wallpaper on its own selects `fill`. Choose `solid` to ignore images. To turn the background off use `enable = false`. The `ses-wallpaper` layer takes no pointer or keyboard input.

| Mode | What you see |
| --- | --- |
| `solid` | The color alone, even with an inherited picture |
| `fill` | A proportional image cropped around the center to fill the screen |
| `fit` | The whole image, with margins if needed |
| `center` | Original physical pixels, centered and clipped at the edges |
| `tile` | Original physical pixels, repeated from the top left |

## On-screen display

Enable `modules.osd` to see changes in volume, microphone level, mute or backlight brightness. Changes made by other applications also count. The indicator passes clicks through and never takes keyboard focus.

![A volume indicator near the top of the screen](../../assets/screenshots/osd.png)

This configuration shows the indicator on all screens except a projector. The laptop uses the top right instead of the bottom.

```toml
version = 2
[modules.audio]
enable = true

[modules.brightness]
enable = true

[modules.osd]
enable = true
output = "all"
position = "bottom"
margin = 36
timeoutMs = 1100

[outputs."eDP-1".modules.osd]
position = "top-right"
margin = 32

[outputs."HDMI-A-1".modules.osd]
enable = false
```

- `output` defaults to `"active"`. SES tries compositor focus, the open panel's monitor, the last pointer interaction with SES, then the first monitor. `"all"` targets every screen. An exact name targets only that screen, even if disconnected.
- `position` defaults to `"bottom"`. Other choices are `"top-left"`, `"top"`, `"top-right"`, `"center"`, `"bottom-left"` and `"bottom-right"`.
- `margin` defaults to 48 logical pixels (0–4096). SES keeps the indicator on screen and clear of its bar.
- `timeoutMs` applies to the session. It defaults to 1500 milliseconds (100–10000). Each observed change restarts the timer.

Use `outputs.DP-1.modules.osd.enable = true` to include a screen even when the global target is different. Set it to `false` to exclude that screen.

The OSD watches enabled [audio devices](audio.md) and [backlight](power.md) while a connected screen can show it, even with no bar. It waits for a changed reading. Initial values, unchanged readings and pending commands don't trigger it. Losing a device clears its indicator. If nothing appears, check the target and the relevant source with `ses get audio`, `ses get microphone` or `ses get brightness`. The OSD has no separate topic. [Hardware keys](../integration/compositors.md) need permission to change devices even though observing them doesn't.
