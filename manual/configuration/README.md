# Configuration

[简体中文](README.zh-CN.md) · [Manual](../README.md) · [All fields and defaults](fields.md) · [Configuration examples](cookbook.md) · [Modules](../modules/README.md)

[Lock appearance](../../examples/configs/authentication.toml) · [Lock and login](../integration/authentication.md)

Start with what you want to see. This whole file puts workspaces on the left, a clock in the middle and audio and battery on the right. The battery disappears when there is none.

```toml
version = 2

[layout]
left = ["workspaces"]
center = ["clock"]
right = ["audio", "battery"]
```

## File locations

SES reads one file. An explicit `--config FILE` wins. Otherwise it looks for `ses/config.toml` under `$XDG_CONFIG_HOME` (usually `~/.config`), then under each directory in `$XDG_CONFIG_DIRS` (normally `/etc/xdg`). Relative paths start at the selected file's directory, including when the file is a symbolic link.

Without a file, SES uses the [standard desktop](../../examples/declarative/default.toml). An empty file (including `settings = {};` in Home Manager) starts no optional modules and reserves no space. With `version = 2`, even a file with a single module is a complete configuration. SES does not merge it into the standard desktop. `ses config init` writes the standard configuration to a new user file and refuses to replace an existing one. Skip this step if Home Manager owns the file.

## Hot reload

Save the file. SES watches edits, atomic replacements and switches between Home Manager generations. With automatic discovery it also notices a new user file or falls back when that file is removed. A broken link is an error. A failed reload leaves the desktop in place and briefly shows a message. A missing picture affects only the background. A theme change keeps your selection and search text.

Use these commands to check the file, inspect one output and find out why a module is on.

```sh
ses check-config
ses config show --output DP-1
ses config show --module tray
```

## Bar layout

Each module can appear once across `left`, `center` and `right`. Use `control-center` to order the buttons inside the panel. Omit a group to let SES place enabled modules there automatically. Supply a list to choose exactly what goes there, in order. A list of `[]` keeps the group empty. If you write a `right` list and want a control center button, put `"control-center"` in one of the three bar groups. On a narrow screen, omitting the panel list allows the panel to take in buttons that no longer fit.

For a clock with a local calendar on click, use this whole file.

```toml
version = 2

[layout]
center = ["clock"]
```

### Multiple monitors

`outputs."DP-1".layout.left = []` clears only the left group. Tables inherit each omitted field. Lists replace the entire list. Moving the clock to `outputs."DP-1".layout.left` automatically removes its inherited slot in the center on that monitor. Use `outputs."DP-1".enable = false` for a clean projector, `outputs."DP-1".layout.enable = false` for no bar, or `outputs."DP-1".modules.wallpaper.enable = false` for no background. [Monitor and wallpaper examples](../modules/display.md).

## Modules and panels

A layout entry turns on the module with its usual settings. A setting such as `modules.audio.volumeLimit = 80` also turns it on. With no placement, the launcher, workspaces and title go left, the clock goes in the middle, and most indicators go right. The microphone, lock, power profiles and clipboard normally go into the control center. If you set `layout.right = []` and `modules.audio.enable = true`, the right group stays empty and `ses open audio` still works.

`enable = false` wins over a layout entry and produces a warning. `layout.hidden` hides the button while keeping an enabled module available from the command line. It never turns anything on by itself. Try `ses toggle launcher` with this file.

```toml
version = 2

[modules.launcher]
enable = true

[layout]
hidden = ["launcher"]
```

### Background services

`clipboard` collects text and images in memory. `notifications` requests the desktop notification name. `tray` may own the tray watcher. SES warns when it infers one of these choices. Use explicit `enable = true` once you have chosen which program handles it. Displaying a network or Bluetooth icon does not enable an authentication agent.

All screens in a session share one clipboard history, one notification service and one tray. To hide the clipboard on a projector, set `outputs."HDMI-A-1".modules.clipboard.enable = false`. To stop capture everywhere, set `modules.clipboard.enable = false` at the top level and remove any per-screen requests to turn it on. A screen cannot override a global ban on clipboard capture, tray hosting or notifications.

Put privacy, capture limits, notification history and timeout, do-not-disturb, launcher history, audio limits, authentication agents and OSD timeout outside `outputs`. For example, `modules.clipboard.privacy = true` starts capture paused across the session. The [field reference](fields.md#version-2-fields) lists which settings each screen can override.

## Appearance

Start with `theme.preset` and override individual colors in `theme.palette`. Older keys such as `theme.accent` take precedence over `theme.palette.accent`. Remove them when changing [themes](../integration/themes.md). SES warns about poor contrast and keeps the colors you chose. Corners stay square.

For a wallpaper you can change without editing the file, set `modules.wallpaper.enable = true` and run `ses wallpaper set ~/Pictures/lake.jpg`. The `daily` preset already allows this. Leave `image` unset and use `mode = "fill"` if you specify a fallback `color`. See [wallpaper choices](../modules/display.md).

## Nix settings

Use the same field names in [Home Manager](../integration/nix.md). This matches the first example.

```nix
{
  programs.ses = {
    enable = true;
    settings = {
      version = 2;
      layout = {
        left = [ "workspaces" ];
        center = [ "clock" ];
        right = [ "audio" "battery" ];
      };
    };
  };
}
```

## Upgrade an existing file

Old Boolean switches and sections such as `[bar]` retain the old defaults. An unversioned file with only theme or service settings is also read as version 1. Use `version = 2` at the top to remove ambiguity. A nested module or `layout` selects version 2 automatically. To keep the old defaults with a formerly empty file, use `version = 1`. The parser rejects files that mix legacy bar syntax with a version 2 layout. Preview the conversion in a separate file and compare it before switching.

```sh
ses config migrate --config ~/.config/ses/config.toml > ./ses-preview.toml
ses check-config --config ./ses-preview.toml
```

| v1 | v2 |
| --- | --- |
| `modules.tray = true` | `modules.tray.enable = true` |
| `bar.*` | `layout.*` |
| `controlCenter.pinned / order / autoCollect / exclude` | `layout.control-center / layout.hidden` |
| `wallpaper / clipboard / notifications / launcher / tray / osd` | `modules.<name>` |
| `services.volumeLimit` | `modules.audio.volumeLimit` |
| `services.networkAgent / bluetoothAgent` | `modules.network.agent / modules.bluetooth.agent` |
| `outputs.<name>.enable / height / left / center / right / iconOnly` | `outputs.<name>.layout.*` |
| `outputs.<name>.wallpaper / osd` | `outputs.<name>.modules.wallpaper / osd` |

Keep `theme`, `compositor`, `services.readOnly` and `services.externalAgents`. Review relative paths in the destination directory. Migration writes to stdout and preserves the original service choices and wallpaper mode. To use `ses wallpaper set` after migrating from a solid background, change `mode` to `"fill"` and remove any `image` setting.

## Complete files

- default · [TOML](../../examples/declarative/default.toml) · [Nix](../../examples/declarative/default.nix)
- minimal · [TOML](../../examples/declarative/minimal.toml) · [Nix](../../examples/declarative/minimal.nix)
- clock · [TOML](../../examples/declarative/clock.toml) · [Nix](../../examples/declarative/clock.nix)
- standalone · [TOML](../../examples/declarative/standalone.toml) · [Nix](../../examples/declarative/standalone.nix)
- daily · [TOML](../../examples/declarative/daily.toml) · [Nix](../../examples/declarative/daily.nix)
- lowMemory · [TOML](../../examples/declarative/low-memory.toml) · [Nix](../../examples/declarative/low-memory.nix)
- multiMonitor · [TOML](../../examples/declarative/multi-monitor.toml) · [Nix](../../examples/declarative/multi-monitor.nix)

### More examples

| File | Use it for |
| --- | --- |
| [minimal.toml](../../examples/configs/minimal.toml) | Workspaces, clock, volume and battery |
| [clock.toml](../../examples/configs/clock.toml) | Just the time, with a calendar on click |
| [laptop.toml](../../examples/configs/laptop.toml) | Brightness, power profiles and OSD, with an 85% volume limit |
| [workstation.toml](../../examples/configs/workstation.toml) | Microphone on the bar, no battery or backlight |
| [desktop.toml](../../examples/configs/desktop.toml) | Tray, notifications and wallpaper, with clipboard history initially paused |
| [panels.toml](../../examples/configs/panels.toml) | Read-only panels without a bar or launcher |
| [coexist.toml](../../examples/configs/coexist.toml) | Leave the launcher, session actions and background services to other programs |
| [displays.toml](../../examples/configs/displays.toml) | Different layouts and wallpapers per monitor |
| [hidpi.toml](../../examples/configs/hidpi.toml) | Adjust logical height and label density at high resolutions |
| [zh-CN.toml](../../examples/configs/zh-CN.toml) | CJK fonts and search with an existing Wayland input method |
| [palette.toml](../../examples/configs/palette.toml) | Override selected colors |
| [terminal.toml](../../examples/configs/terminal.toml) | Launch terminal entries with Foot and use existing authentication agents |
| [low-memory.toml](../../examples/configs/low-memory.toml) | Skip titles, album art, history services and overlays |

For the [standard settings](../../examples/configs/defaults.toml), run `ses config defaults`. List the seven presets with `ses config presets` or save a [Home Manager module](../integration/nix.md) with `ses config defaults --preset daily --format nix > ses.nix`.
