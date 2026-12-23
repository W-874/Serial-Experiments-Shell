# Configuration

[简体中文](README.zh-CN.md) · [Manual](../README.md) · [All fields and defaults](fields.md) · [Configuration examples](cookbook.md) · [Modules](../modules/README.md)

Start with `~/.config/ses/config.toml`. There is no need to copy a full configuration. Save only what you want to change. For example, this [minimal layout](../../examples/configs/minimal.toml) leaves workspaces, time, volume and, on a laptop, battery charge on the bar.

```toml
[bar]
left = ["workspaces"]
center = ["clock"]
right = ["audio", "battery"]

[modules]
launcher = false
control-center = false
```

![A minimal bar on a desktop with no battery](../../assets/screenshots/live-minimal.png)

Save the file to see the change. If you already have a `[bar]` or `[modules]` table, edit the keys in it. TOML allows each table and key to be defined once. All commands here work in sh, Bash, zsh and fish.

[File locations](#file-locations) · [Hot reload](#hot-reload) · [Bar](#bar-layout) · [Modules and panels](#modules-and-panels) · [Appearance](#appearance) · [Home Manager](#nix-settings) · [Complete files](#complete-files)

## File locations

`ses check-config` prints the path it selected after `OK`. SES reads **one file**. A user file replaces the system file, including settings you left out. Omitted fields use the built-in defaults.

1. `--config FILE` selects that exact file. A relative path starts in the working directory. A missing explicit file is an error.
2. Otherwise SES looks for `$XDG_CONFIG_HOME/ses/config.toml`. If that variable is unset, empty or relative, it uses `$HOME/.config/ses/config.toml` with an absolute `HOME`.
3. Next it looks for `ses/config.toml` in the absolute directories in `XDG_CONFIG_DIRS`, in order. This colon-separated list defaults to `/etc/xdg` when unset or empty. A broken link, unreadable file or parse error stops the search.
4. With no match SES uses its defaults and watches the user path, even if you haven't created the directory yet. That path can appear in `check-config` before it exists. If there is no usable user path and no system file, pass `--config`.

Use a regular UTF-8 file up to 1 MiB. Symlinks work. Relative image paths start beside the selected TOML, even when it's a symlink. For instance, `image = "art/bg.png"` in the usual file refers to `~/.config/ses/art/bg.png`. Font file paths must be absolute. SES doesn't expand `~` or `$HOME` inside TOML. [Environment variables](../integration/environment.md) affect directories, display access and font lookup.

## Hot reload

All settings in the [field reference](fields.md) support hot reload. Saving the file or replacing it, including swapping a symlink, normally applies changes immediately. A color or font change alone keeps the current panel open. Other changes can close it.

| Change | What to do |
| --- | --- |
| A typo prevents reload | Correct the line reported by `ses check-config` and save again. SES keeps the last working configuration. |
| File watching is unavailable, or only an image changed | Run `ses reload`. The selected TOML file must exist. Wallpaper decoding can finish a little later. |
| A font file changed in place | Restart SES or select another path to refresh the cached font. |
| New path, environment or startup flag | Restart SES. A running instance reading a system file won't switch to a newly created user file on reload. |

If you started with a separate file, check that same file, for example `ses check-config --config ~/.config/ses/panels.toml`. The command works without a running instance. It checks names, types, ranges and layout conflicts even for disabled modules, and decodes configured images where needed. It can't tell you if a font will load, a terminal is installed or a service will grant permission. See [troubleshooting](../getting-started/troubleshooting.md) if an edit doesn't take effect.

## Bar layout

`[bar]` controls the top edge. `height` defaults to 26 logical pixels and accepts 20–64. The bar position, spacing, font sizes and 24-hour time format are fixed. SES has no animation settings.

- `left` accepts `launcher`, `workspaces` and `window-title` in any order.
- `center` accepts `["clock"]` or `[]`.
- `right` accepts `control-center` and the [controls it can collect](../modules/panels.md#control-center).
- `iconOnly` hides percentages for `network`, `audio`, `brightness` and `battery`. The buttons still work.

Lists replace the whole region. A module can occur once across the three regions. `iconOnly` is a separate list without duplicates. The [bar](../modules/bar.md) keeps the clock centered as space shrinks. A percentage button takes 50, 58 or 66 logical pixels for one, two or three digits. An icon alone takes 35.

### Multiple monitors

Each `[outputs."NAME"]` inherits the global bar. Use a name from `ses stats`. This example restores percentages on `DP-1` and hides the bar on `HDMI-A-1`. The combined layout must be valid even for a disconnected monitor.

```toml
[bar]
iconOnly = ["audio", "network"]

[outputs."DP-1"]
height = 30
iconOnly = []

[outputs."HDMI-A-1"]
enable = false
```

Set monitor scale and arrangement in your [compositor](../integration/compositors.md). The `adapter` setting under `[compositor]` chooses where SES reads workspaces, titles and focus. Leave it at `"auto"` unless you need to select `"wayland"` or `"niri"` explicitly.

## Modules and panels

To remove a button, edit the layout. To turn off the whole feature, use `[modules]`. To keep panels and hide the bar, set `enable = false` under `[bar]`.

For example, this leaves volume available through `ses open audio` while removing both the bar button and the automatic control center row.

```toml
[bar]
right = ["network", "control-center"]

[controlCenter]
exclude = ["audio"]
```

Under `[controlCenter]`, `pinned` fixes buttons in place, `order` puts selected rows first, and `autoCollect` gathers enabled controls missing from that screen's bar. An item can't appear in both `pinned` and `exclude`.

| To change | Where to look |
| --- | --- |
| [Calendar and playback](../modules/panels.md) | `clock` controls the hub. `calendar` and `media` also have their own panels. |
| [Volume and input](../modules/audio.md) | `audio` and `microphone` are separate. `services.volumeLimit` also applies to app streams. |
| [Battery and backlight](../modules/power.md) | `battery`, `brightness` and `power-profiles` can be enabled independently. |
| [Network and Bluetooth](../modules/radios.md) | For `network` and `bluetooth`, choose existing prompts with `externalAgents` or use `networkAgent` and `bluetoothAgent` in `[services]`. |
| [Session controls](../modules/session.md) | `power` opens the menu, `lock` requests a screen lock. `display` and `keyboard` point to compositor settings. |
| [Application launcher](../modules/launcher.md) | `[launcher]` selects the `terminal` argument list and whether to keep usage `history`. |

`services.readOnly = true` lets you inspect devices and search apps without changing devices, launching programs, switching workspaces or requesting session actions. It also disables notification hosting, the tray and clipboard history. Starting with `--read-only` keeps the restriction through reloads.

### Background services

Removing an icon won't stop an enabled service. To leave one to another program, set its switch to `false` in `[modules]`. All five below are off by default.

- [Notifications](../modules/notifications.md) — `notifications` uses `historyLimit`, `maxVisible` and `timeoutMs`. `quiet` and `popups` affect banners only.
- [System tray](../modules/tray.md) — `tray.maxItems` limits how many app icons appear before the overflow arrow.
- [Clipboard](../modules/clipboard.md) — History starts recording when enabled. Set `clipboard.privacy = true` to start paused. `historyLimit` and `maxBytes` bound storage. `filterSensitive` and `shortNumberFilter` filter text.
- [Wallpaper](../modules/display.md#wallpaper) — Set `wallpaper = true` in `[modules]`. Add `image` and `mode = "fill"` in `[wallpaper]` for a picture, or just `color` for a solid background.
- [On-screen display](../modules/display.md#on-screen-display) — `osd` uses `output`, `position`, `margin` and `timeoutMs` for volume, mute and brightness changes.

## Appearance

Choose a `preset` under `[theme]`. `font`, `cjkFont` and `iconFont` select the text, CJK and icon families. `mediaCover` supplies a fallback PNG for the player. `radius` currently accepts only `0`.

```toml
[theme]
preset = "catppuccin-mocha"

[bar]
height = 32
```

![Catppuccin Mocha with a 32-pixel bar](../../assets/screenshots/live-full.png)

Use `[theme.palette]` to override individual colors. `background` and `surface` fill the bar and panels. `foreground` and `secondary` control text. `accent` and `onAccent` pair a selection with its label. `track`, `border`, `hover`, `disabled`, `danger`, `success` and `warning` cover the remaining states. See [contrast and export](../integration/themes.md) or [compare presets](../integration/palettes.md).

## Nix settings

With the [NixOS or Home Manager module](../integration/nix.md) enabled, the first example on this page becomes the following. Edit the Nix source if your configuration is generated.

```nix
programs.ses.settings = {
  bar.left = [ "workspaces" ];
  bar.center = [ "clock" ];
  bar.right = [ "audio" "battery" ];
  modules.launcher = false;
  modules.control-center = false;
};
```

## Complete files

Open a file below and copy its contents into your configuration. For a separate trial, save it locally and use `ses daemon --config FILE` after quitting any existing SES instance. See [configuration examples](cookbook.md) for smaller changes.

| File | Use it for |
| --- | --- |
| [minimal.toml](../../examples/configs/minimal.toml) | Workspaces, clock, volume and battery |
| [clock.toml](../../examples/configs/clock.toml) | Just the time, with a calendar on click |
| [laptop.toml](../../examples/configs/laptop.toml) | Brightness, power profiles and OSD, with an 85% volume limit |
| [workstation.toml](../../examples/configs/workstation.toml) | Microphone on the bar, no battery or backlight |
| [desktop.toml](../../examples/configs/desktop.toml) | Tray, notifications and wallpaper, with clipboard history initially paused |
| [panels.toml](../../examples/configs/panels.toml) | Read-only panels without a bar or launcher |
| [coexist.toml](../../examples/configs/coexist.toml) | Leave the launcher, session actions and background services to other programs |
| [displays.toml](../../examples/configs/displays.toml) | Different layouts and indicators per monitor |
| [hidpi.toml](../../examples/configs/hidpi.toml) | Adjust logical height and label density at high resolutions |
| [zh-CN.toml](../../examples/configs/zh-CN.toml) | CJK fonts and search with an existing Wayland input method |
| [palette.toml](../../examples/configs/palette.toml) | Override selected colors |
| [terminal.toml](../../examples/configs/terminal.toml) | Launch terminal entries with Foot and use existing authentication agents |
| [low-memory.toml](../../examples/configs/low-memory.toml) | Skip titles, album art, history services and overlays |

[Expanded defaults](../../examples/configs/defaults.toml) are useful for comparison. Remove the explicit palette before changing presets.
