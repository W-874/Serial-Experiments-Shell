# Command line

[简体中文](cli.zh-CN.md) · [Manual](../README.md) · [Keyboard shortcuts](compositors.md) · [IPC and scripts](ipc.md) · [Theme commands](themes.md)

To put the launcher on a shortcut, bind `ses toggle launcher` in your compositor. To open the sound panel from a terminal on the same Wayland display, use `ses open audio`. The commands here work in sh, Bash, zsh and fish.

## Start and stop SES

| Command | When to use it |
| --- | --- |
| `ses daemon` | Start SES in the foreground. Leave this terminal open |
| `ses daemon --config FILE` | Pick a different configuration for this run |
| `ses daemon --read-only` | Inspect live readings without making changes to devices |
| `ses check-config` | Find the [selected configuration](../configuration/README.md#file-locations) and check it without starting SES |
| `ses check-config --config FILE` | Check an existing file, including active wallpaper and cover images |
| `ses reload` | Reread the same file, for instance after replacing a picture |
| `ses stats` | Find display names, the active panel, service availability and resource use |
| `ses quit` | Exit SES on this display. Other applications keep running |

One instance can run on each display. Use `--config` and `--read-only` together if needed. The latter lasts until exit. You can search applications, view panels and display a bar, wallpaper or on-screen indicators. Launching programs, switching workspaces, controlling devices and running the clipboard, notification or tray services are blocked. See [using SES alongside another shell](../getting-started/migration.md).

Pass `--config` once with an existing file. Automatic discovery checks user settings before system fallbacks. A rejected edit leaves the previous configuration active. A missing picture gives a warning. `ses launcher clear-history` deletes SES’s own application rankings and works offline.

## Configuration and pictures

`ses config presets` lists the built-in layouts. Export one without a running desktop or a Nix installation. Use new filenames for redirected output to avoid overwriting existing files.

```sh
ses config presets
ses config defaults --preset minimal --format toml
ses config defaults --preset lowMemory --format json
ses config defaults --preset daily --format nix > ses.nix
ses config defaults --preset daily --format nix --settings-only > ses-settings.nix
```

The layouts are `default`, `minimal`, `clock`, `standalone`, `daily`, `lowMemory` and `multiMonitor`. The daily preset enables clipboard recording, tray hosting and notifications. After importing the [SES Home Manager module](nix.md), use `imports = [ ./ses.nix ];` for a complete setup. If you already enable SES, use `programs.ses.settings = import ./ses-settings.nix;` instead.

Use `ses config --help` and `ses wallpaper --help` for the full options. The following are independent commands.

```sh
ses config init
ses config defaults
ses config show --output DP-1 --module clock
ses config migrate --config ./old.toml
ses check-config --schema-only --config ./config.toml
ses wallpaper set ~/Pictures/lake.jpg
ses wallpaper get --json
ses wallpaper reset --output DP-1
ses wallpaper reload
```

`init` creates a new user file. `defaults` prints the standard desktop. `show` resolves declarations from disk, so it may differ from the running session after a rejected edit. `migrate` prints a conversion without changing the original. `--schema-only` skips external images and live services. [Wallpaper precedence and storage](../modules/display.md).

## Open a panel

```sh
ses open audio
ses toggle hub
ses close
```

`open` leaves a panel open if it is already there. `toggle` closes the same top-level panel on the same screen. If the target screen changes, the panel opens there instead. Opening another panel replaces the current one across all screens. `close` dismisses nested pages too. It can't undo an action already sent.

To select a monitor, append `--output` and the exact name from `ses stats`, as in `ses open calendar --output DP-1`. Without it, SES uses the focused screen when known, then the first one.

| Panel name | What opens |
| --- | --- |
| `launcher` | [Applications](../modules/launcher.md) |
| `clock` or `hub`, `calendar`, `media` | [Clock panel](../modules/panels.md), calendar or media controls |
| `control-center` | Quick settings and collected buttons |
| `audio`, `microphone` | [Sound devices](../modules/audio.md) |
| `network`, `bluetooth` | [Connections and devices](../modules/radios.md) |
| `battery`, `brightness`, `power-profiles` | [Battery, screen brightness and power mode](../modules/power.md) |
| `power` or `session`, `lock` | [Session actions](../modules/session.md) or a lock confirmation |
| `notifications`, `clipboard`, `tray` | Notification history, clipboard history or application menus |

Use `ses config show --module tray` to check why a module is enabled. For `output-unavailable`, check the display name in `ses stats`. Read-only sessions cannot take ownership of notifications, clipboard or tray.

## Bind a hardware key

A command such as `ses key mute` affects the current device. Run only the action you want.

| Key after `ses key` | Effect |
| --- | --- |
| `volume-up`, `volume-down` | Change output volume by five percentage points, from 0 to the lower of 100% and `modules.audio.volumeLimit` |
| `mute`, `mic-mute` | Toggle mute for the default output or microphone |
| `brightness-up`, `brightness-down` | Change a writable backlight by five points within 5–100% |
| `play-pause`, `previous`, `next` | Ask the current player for a supported action |

Writes require a working service and permission. Check the current state after a timeout before pressing again. [Compositor examples](compositors.md) show where to put these bindings.

## Read a value or follow changes

```sh
ses get audio --json
ses subscribe battery --json
```

`get` prints a single reading. `subscribe` stays open and prints each new value on its own line. Ctrl+C stops that client. Both work for enabled services even when their buttons are hidden. See [topics, fields and an example Python script](ipc.md). `--json` is optional for these commands and `key`. Wallpaper commands accept `--json` to report saved and active choices.

## Inspect colors, help and version

`ses theme list` prints preset names. Try `ses theme show --preset tokyo-night` for a TOML fragment or `ses theme export --preset material-3 --format css` for CSS. See [fonts, colors and export](themes.md) and `ses theme --help`.

`ses`, `ses help`, `ses -h` and `ses --help` list commands. `ses --version` and `ses -V` identify the client executable. Pass arguments separately and preserve case. In the current source tree, `ses daemon --help` lists startup flags. The v0.1.0 tag lists them in the general help. [Developer options](../development/testing.md) have a separate guide.
