# Configure SES

[简体中文](README.zh-CN.md) · [Manual](../README.md) · [Field reference](fields.md) · [Cookbook](cookbook.md) · [Modules](../modules/README.md)

Start with [minimal.toml](../../examples/configs/minimal.toml). It shows workspaces and battery where available, the local time and volume. Click the time to open the hub. Bluetooth stays accessible through `ses open bluetooth`. Removing a button changes the layout. Setting `modules.bluetooth = false` would also disable its panel.

```toml
[bar]
left = ["workspaces"]
center = ["clock"]
right = ["audio", "battery"]

[modules]
launcher = false
control-center = false
```

From the source tree, with `ses` on PATH, check the file first. The second command starts a foreground trial on a Wayland display with live readings and device controls disabled. Use a display where no other SES instance is running. Even a read-only bar reserves space. For an offline preview see the [cookbook](cookbook.md).

```sh
ses check-config --config examples/configs/minimal.toml &&
ses daemon --read-only --config examples/configs/minimal.toml
```

In another terminal on the same display run `ses stats`. Check the `outputs` array and `services.mode`. Try `ses open hub` and press Esc to return focus. When you have finished, run `ses quit` for this trial and wait for the first terminal to return. See [your first session](../getting-started/tutorial.md) for a walkthrough using an editable copy.

## Which file wins?

`ses daemon` and `ses check-config` use the following order. SES reads **one file**. User and system files never merge.

1. `--config FILE` selects exactly that path. Resolve a relative path from the command's working directory. A missing explicit file is an error.
2. Without `--config`, try `$XDG_CONFIG_HOME/ses/config.toml`. If `XDG_CONFIG_HOME` is unset, empty or relative, try `$HOME/.config/ses/config.toml` with an absolute `HOME`.
3. Continue with `ses/config.toml` under each absolute directory in the colon-separated `XDG_CONFIG_DIRS`, in order. An unset or empty list uses `/etc/xdg`. The first match wins. A broken link, unreadable file or parse error stops the search.
4. If no file exists and a user path is available, start with built-in defaults and watch that user path. Without a usable user path or matching system file, supply `--config`.

Run `ses check-config` without arguments to see the selected path after `OK`. With built-in defaults, it can print a path where no file exists yet. An explicit `ses check-config --config examples/configs/minimal.toml` checks only the named file. Neither command contacts the running daemon. `ses render` and `ses theme` use built-ins unless given an explicit source. Details are in [CLI and IPC](../integration/cli.md).

### Paths, environment and validation

Use a UTF-8 regular file up to 1 MiB. Symlinks work. Relative paths for `theme.mediaCover`, wallpaper images and the Nearby snapshot start at the **selected file's parent directory**, including when that file is a symlink. For instance, `image = "art/bg.png"` in `~/.config/ses/config.toml` refers to `~/.config/ses/art/bg.png`. A font file path must be absolute. SES does not expand `~`, `$HOME` or shell expressions in TOML.

Environment variables supply process settings such as XDG directories, `NIRI_SOCKET`, the three font overrides below and the [Wayland display and IPC directory](../integration/cli.md). There is no general environment override for TOML keys. Use the same display and user environment for daemon and client commands.

- All fields are optional except assets required by enabled features. Key names, module IDs and enum values are case-sensitive. Arrays replace the whole list, including when empty. Numeric ranges include both ends.
- Unknown keys, duplicate definitions, invalid values and layout conflicts reject the file at startup. Disabled modules still require valid key names, types and ranges. Asset loading depends on the enabled features.
- `check-config` verifies active snapshots, fallback covers and wallpaper decoding. It checks the syntax of font names and paths. The renderer resolves and loads the actual fonts later. A successful check cannot confirm hardware, permissions, installed terminals or service availability.
- On a parse failure, use the line, column and available key hint on stderr. A validation failure may name a field or conflicting options instead. Fix the reported entry, rerun the same check and inspect the next error. Keep credentials out of the file and redact paths before sharing diagnostics.

### Reload or restart?

SES watches the **selected path** for completed writes and file replacements, including symlink swaps. For a first edit, add `height = 30` within the existing `[bar]` table in your own copy. Save it and inspect the bar. If watching is unavailable, use `ses reload`. Use `ses stats` to compare `reloads`, `rejected` and `reloading` before and after a change.

| Change | What to expect |
|---|---|
| An existing TOML setting | All fields support reload. A theme-only change keeps the current panel open. Other effective changes close the panel and refresh subscriptions as needed. |
| A referenced image or snapshot at the same path | Request `ses reload` explicitly. A successful reply acknowledges the settings. Wallpaper decoding can finish later. |
| A font file replaced without changing its selection | Unchanged font selections keep their caches. Choose a different path or restart. |
| Another configuration path, a new process environment or different startup flags | Restart. SES does not repeat the XDG search on reload. A newly created user file cannot override a running daemon that selected the system file. |
| A missing or invalid file on reload | SES keeps the last accepted settings. Reload requires an actual file even after starting with built-ins. Restore or create the selected file, check it, then reload. |

For a live failure, inspect the daemon's terminal and [troubleshooting guide](../getting-started/troubleshooting.md). There is no TOML log level. A disabled module rejects requests. An enabled module can be idle until a bar, panel, OSD or IPC reader needs it. Check status with a command such as `ses get audio --json`. A provider may still be loading, temporarily unavailable, unsupported or in an error state.

### Mapping to Nix

Both [NixOS and Home Manager](../integration/nix.md) accept every TOML path under `programs.ses.settings`. After importing and enabling the module, express the opening example as follows. Quote strings and output names, use Nix lists without commas and declare only overrides. Use Nix paths for redistributable assets. Keep secrets and private files out of the Nix store.

```nix
programs.ses.settings = {
  bar.left = [ "workspaces" ];
  bar.center = [ "clock" ];
  bar.right = [ "audio" "battery" ];
  modules.launcher = false;
  modules.control-center = false;
};
```

## Bar and outputs

`[bar]` sets the top edge bar. `enable = false` leaves CLI panels, wallpaper and OSD independent. `height` is 20–64 logical pixels. Spacing, text sizes, top placement and the 24-hour local `HH:MM` clock are fixed. Set output layout, scaling and global key bindings in the compositor. The bar is measured separately on each output.

| Array | Valid entries in display order |
|---|---|
| `left` | `launcher`, `workspaces`, `window-title` in any order. The title takes the remaining space. |
| `center` | `["clock"]` or `[]` |
| `right` | `control-center` and any collectable module below |
| `iconOnly` | `network`, `audio`, `brightness`, `battery`. Hide percentages and retain tooltips and actions. |

Use each module at most once across the three regions. `iconOnly` is a separate list without duplicates. When space runs out, SES tightens tray spacing, folds tray icons, hides percentage labels from the left and finally drops whole actions. One to three percentage digits take 50, 58 or 66 logical pixels per button. An icon alone takes 35.

`[outputs."DP-1"]` overrides any of the six bar keys directly. Use the exact nonblank `outputs[].name` reported by `ses stats`. Unmatched outputs inherit the global bar. Nested `osd` and `wallpaper` tables override those roles separately. SES validates the merged layout even for a disconnected output. In this example `DP-1` regains its percentage labels because `[]` replaces the global list. The last output hides only the bar.

```toml
[bar]
iconOnly = ["audio", "network"]

[outputs."DP-1"]
height = 30
iconOnly = []

[outputs."HDMI-A-1"]
enable = false
```

### Control center

The collectable IDs in fallback order are `bluetooth`, `network`, `audio`, `brightness`, `battery`, `power`, `nearby`, `microphone`, `night-light`, `display`, `keyboard`, `lock`, `tray` and `clipboard`.

In `[controlCenter]`, `pinned` lists fixed entries. `autoCollect` adds eligible modules missing from the visible bar. `order` puts selected IDs first among automatic entries. `exclude` omits IDs from collection and cannot overlap `pinned`. Only collectable IDs are valid in these lists. Repeated IDs within a list are deduplicated at display time. The tray stays on the bar if already visible. The default `pinned` list includes `microphone`, `night-light`, `display`, `keyboard` and `lock`. To exclude any of those, replace `pinned` in the same file. An empty collection hides the button. To remove a feature entirely, set its `[modules]` flag to `false`.

```toml
[bar]
right = ["audio", "control-center"]

[controlCenter]
autoCollect = true
pinned = ["microphone", "lock"]
order = ["network", "bluetooth"]
exclude = ["keyboard", "display"]
```

## Modules, hardware and permissions

`[modules]` accepts a boolean for each ID in the [field reference](fields.md#modules). Choose features independently of placement. The six opt-ins are `notifications`, `tray`, `clipboard`, `osd`, `wallpaper` and `power-profiles`. The `nearby` demo also has its own switch. Device preferences, account data and permissions stay with the providers.

| IDs | Behavior and requirements |
|---|---|
| `workspaces`, `window-title` | Follow the selected adapter. Missing capabilities hide these entries. Switching requires an activatable workspace and write access. |
| `clock`, `calendar`, `media` | Time opens the hub when at least one of calendar, media or notifications is available. Change month with arrow keys. MPRIS players expose playback, seek and track metadata according to their capabilities. |
| `audio`, `microphone` | PulseAudio or a compatible server such as PipeWire Pulse. Select devices and adjust streams in audio. The microphone control toggles mute. |
| `brightness` | Reads the system backlight and writes through logind with a 5% minimum. Without a backlight device the default bar retains a dim icon with no percentage. The panel reports an unavailable device. Set `modules.brightness = false` to hide the entry. External monitor DDC control is unavailable. |
| `battery`, `power-profiles` | UPower reports charge and warnings. Low charge falls back to ≤20% without a warning level. The separate power profiles service supplies available modes, also shown inside the battery panel when enabled. |
| `network`, `bluetooth` | NetworkManager Wi-Fi and BlueZ. Existing settings or pairing may suffice. Check agent policy below for new connections. Trust is a separate confirmation. A radio turned off can still present an enable action. |
| `power`, `lock` | Session menu and lock action via logind. Confirm each request. Closing the panel does not undo submitted actions. Locking requires a trusted locker listening for the session lock signal. Test that separately before relying on it. |
| `night-light`, `display`, `keyboard` | Night light is a mock toggle. The latter two explain where compositor settings live. |
| `nearby` | Offline demonstration only. Set `extensions.nearby.enable = true` and supply `extensions.nearby.snapshot` with a local component frame up to 16 KiB. See [the example](../../examples/nearby.toml). No device discovery or transfer. |

`compositor.adapter` accepts `"auto"`, `"niri"` or `"wayland"`. Auto tries an absolute niri socket from `NIRI_SOCKET` when present and falls back on initial handshake failure. Explicit niri retries an absolute path even when temporarily unavailable. Without an absolute socket path, SES uses generic Wayland. The generic adapter looks for `ext-workspace-v1` and `zwlr-foreign-toplevel-management-v1` independently.

```toml
[compositor]
adapter = "auto"

[services]
readOnly = false
volumeLimit = 85
externalAgents = true
networkAgent = false
bluetoothAgent = true
```

- `services.readOnly` blocks native controls, workspace changes and app launches. It prevents SES from registering credential agents, hosting notifications or the tray, or monitoring the clipboard. Wallpaper and OSD can still appear. `--read-only` enforces this across reloads.
- `volumeLimit` caps SES volume requests at 1–100 percent. Other clients can set different levels.
- `externalAgents` allows workflows requiring an existing agent. `networkAgent` and `bluetoothAgent` allow temporary, target-specific SES prompts for the corresponding panel. Closing the panel cancels the prompt. An operation already sent to the system may complete. The example uses an external Wi-Fi agent and SES Bluetooth prompts. Never put passwords, tokens or PINs in configuration.

## Launcher and input

`modules.launcher` enables application search and desktop actions. Open with `ses toggle launcher`. The native index follows XDG applications directories and locale. Arrow keys select, Enter launches, Tab opens actions and Esc backs out. Fcitx5/Rime requires a running input method with its Wayland frontend and a compositor offering text-input-v3. Select Rime in Fcitx5. Keep preedit active to see candidates and commit to update results. Use a trusted input method.

```toml
[launcher]
terminal = ["foot", "--"]
history = false
```

`terminal` is an argument prefix for desktop entries with `Terminal=true`. Use a program name or absolute executable path first, with no `=`. Supply at most 32 strings of up to 4096 bytes each without control characters. Only use trusted programs and desktop entries. No generic command hook exists. An empty list probes `xdg-terminal-exec`, `foot`, `alacritty`, `kitty`, `wezterm`, `gnome-terminal`, `konsole` and `xterm` in order. Missing terminals fail at launch.

`history` saves up to 512 desktop IDs with counts and relative order in `$XDG_STATE_HOME/ses/launcher.json` (normally `~/.local/state/ses/launcher.json`). Queries and arguments stay out of the file. Disabling history stops reads and writes and leaves the old file intact.

## Background services

Enable only the roles you intend to provide. These settings continue to apply with the bar hidden. Use a separate test login before taking over from another shell. Two displays can share the same session bus. In native mode `services.readOnly` or `--read-only` prevents SES from hosting these services. See [migration and rollback](../getting-started/migration.md).

```toml
[modules]
notifications = true
tray = true
clipboard = true

[notifications]
historyLimit = 40
timeoutMs = 3500
quiet = false
popups = true

[tray]
maxItems = 6

[clipboard]
privacy = true
historyLimit = 20
maxBytes = 4194304
filterSensitive = true
shortNumberFilter = "otp"
```

### Notifications and tray

SES requests `org.freedesktop.Notifications` only when free. It may take over once the previous provider exits. Keep `modules.notifications = false` to avoid that. `historyLimit` keeps 1–200 live or expired entries in memory. `timeoutMs` (500–60000 ms) is the default expiry and caps popup duration. A client may set its own expiry or request no expiry. Critical and resident notices have no default expiry. Replacing an active ID requires the same client connection. Repeated messages without replacement IDs are distinct.

`quiet` starts in do-not-disturb mode when true. Changing that value on reload resets the temporary choice. `popups = false` disables overlays regardless of quiet mode. Both retain the history. The tray uses an existing StatusNotifierWatcher where available. `tray.maxItems` limits visible application icons to 1–64 before overflow. Disable `modules.tray` to avoid a second host.

### Clipboard

Use a named Wayland display with ext or wlroots data control. The first seat's regular clipboard is observed only in native writable mode with `modules.clipboard` enabled and privacy mode off. Initial content is skipped. `privacy = true` starts paused. F2 in the panel toggles pause, clearing history on entry. F3 clears all items. A manual pause survives reloads while enabled.

- `historyLimit` allows 1–200 entries and `maxBytes` allows 65536–67108864 bytes for stored content including previews. Oldest entries go first. UTF-8 text is capped at 1 MiB per item, PNG or JPEG at 8 MiB. Changing clipboard settings, disconnecting, disabling or exiting clears the in-memory history.
- Sensitive MIME markers always block capture. `filterSensitive` adds text heuristics for secrets and numbers. `shortNumberFilter` applies only with these heuristics and only to standalone short numbers. `"strict"` rejects 4–8 digits, `"otp"` rejects 6 or 8, `"off"` skips this one rule. Valid `YYYY-MM-DD` dates are exempt. Filtering can miss secrets. Pause before copying sensitive data. Other clipboard managers have independent histories.

## Wallpaper and OSD

```toml
[modules]
wallpaper = true
osd = true

[wallpaper]
mode = "solid"
color = "#172033"

[outputs."DP-1".wallpaper]
color = "#10151a"

[osd]
output = "all"
position = "bottom"
timeoutMs = 1500
margin = 48

[outputs."DP-1".osd]
position = "top-right"
margin = 24
```

`wallpaper.enable` controls default visibility once the module is enabled. All four wallpaper fields can be overridden per output. `color` is the `#RRGGBB` base. `mode = "solid"` ignores `image`. Other modes require a local PNG or JPEG. `"fill"` crops to cover, `"fit"` shows the whole image, `"center"` centers original pixels and `"tile"` repeats from the top left. Use 1 byte to 32 MiB, at most 8192 pixels per side and 33,554,432 total pixels. A missing file rejects the configuration. The daemon first checks file metadata and decodes images asynchronously. Runtime decoding failure retains the previous wallpaper or uses the base color on first load. Each generation has a shared budget of 64 × 1024 × 1024 decoded pixels, so several individually valid images may exceed the total. Avoid competing background providers.

The OSD follows observed volume, mute and backlight changes for enabled sources, including changes from outside SES. The first reading is silent. `osd.output` takes `"active"`, `"all"` or an exact output name. Active selection prefers confirmed focus, an open panel, recent pointer interaction and then the first screen. `timeoutMs` is 100–10000 ms. `position` accepts `"top-left"`, `"top"`, `"top-right"`, `"center"`, `"bottom-left"`, `"bottom"` or `"bottom-right"`. `margin` is 0–4096 logical pixels, clamped to available space. Per output, override `position` or `margin` or exclude that display with `osd.enable = false`. These overrides cannot expand the global target.

## Theme and fonts

Choose `theme.preset` from the [generated preset list](fields.md#theme) or inspect [palette previews and exports](../integration/themes.md). Each role resolves from preset to `theme.palette` to a legacy flat `theme` key, with the last explicit value winning. Move old color keys under `[theme.palette]` and remove the originals to avoid masking new values.

```toml
[theme]
preset = "ses"
font = "JetBrains Mono"
cjkFont = "Noto Sans CJK SC"
iconFont = "JetBrainsMono Nerd Font"

[theme.palette]
accent = "#83e8ca"
onAccent = "#0c131c"
```

- Use `#RRGGBB`. `background` and `surface` are base and panel fills. `foreground` and `secondary` are primary and muted text. `accent` marks emphasis and `onAccent` is text on emphasis. `track`, `border`, `hover` and `disabled` style controls. `danger`, `success` and `warning` convey status. In `ses`, omitted `surface`, `border`, `success` and `warning` follow `background`, `track`, `accent` and `danger` respectively.
- Minimum contrast is 4.5 to 1 for foreground against both fills and hover, and for accent against onAccent. Accent, secondary, danger, success and warning must each reach 3 to 1 against both fills. `theme.radius` only accepts 0.
- `font`, `cjkFont` and `iconFont` take a nonempty family (up to 128 bytes, no slash) or absolute path (up to 4096 bytes). No control characters. Family lookup uses `fc-match`. Default family selections also accept installed files via `SES_FONT`, `SES_CJK_FONT` and `SES_ICON_FONT`. Missing body fonts may be substituted, but SES needs a usable text face. For CJK it also tries Source Han Sans SC. Missing icon glyphs fall back to short labels. Use `--no-icons` to preview this. Invalid explicit paths for enabled fonts fail loading. To switch font files change the selected path.
- `theme.mediaCover` is optional local PNG fallback art when media is enabled, up to 4 MiB and 2048 × 2048. Native MPRIS can also supply local artwork. SES does not download remote covers.

## Complete configuration files

The [cookbook](cookbook.md) shows how to combine settings, test them and roll back. Pass one file to `ses check-config --config FILE`, then `ses daemon --config FILE`. For previews add `--mock`. Mock skips native application indexing, tray hosting and clipboard history. Review background roles before starting a writable session.

| Goal | Complete file and adjustments |
|---|---|
| Time only | [Clock](../../examples/configs/clock.toml) keeps just the calendar behind the clock. |
| Lightweight bar | [Minimal](../../examples/configs/minimal.toml) follows workspaces, battery and audio. |
| Laptop | [Laptop](../../examples/configs/laptop.toml) adds brightness, power profiles and OSD. |
| Workstation | [Workstation](../../examples/configs/workstation.toml) omits laptop controls. |
| Dedicated desktop | [Desktop](../../examples/configs/desktop.toml) includes notifications, tray, wallpaper and a paused clipboard. |
| Standalone panels | [Panels](../../examples/configs/panels.toml) starts read-only with no bar. Try `ses open audio`. |
| Existing launcher and notifications | [Coexistence](../../examples/configs/coexist.toml) leaves background roles to the existing shell. |
| Multiple monitors | [Displays](../../examples/configs/displays.toml) varies bar and OSD by output. Substitute actual connector names. |
| HiDPI and fractional scaling | [HiDPI](../../examples/configs/hidpi.toml) adjusts logical height and label density. Choose scale in the compositor. |
| Chinese text | [Chinese](../../examples/configs/zh-CN.toml) sets CJK fonts for a session with Fcitx5/Rime. |
| Custom colors | [Palette](../../examples/configs/palette.toml) overrides selected roles. |
| External terminal | [Terminal](../../examples/configs/terminal.toml) selects Foot and external credential agents. |
| Limited memory | [Low memory](../../examples/configs/low-memory.toml) avoids media artwork, history and background roles. |

[Expanded defaults](../../examples/configs/defaults.toml) make defaults explicit for inspection. Remove the palette overrides before switching presets.

### Maintaining this guide

The [generator](../../scripts/config-reference.py) uses Python 3.11+ to read Rust field declarations, module flags, enum variants and palette keys. Add bilingual usage notes, examples and any numeric bounds there. Update the expanded defaults and both guides as needed. Regenerate both references before running the [Rust test](../../tests/config_reference.rs). It compares their paths with the fields accepted by the compiled Serde implementation and checks the example defaults against `Config::default()`. With `--binary`, the script passes every configuration example file, README and manual TOML block, individual field sample, numeric boundary and enum choice to the CLI.

```sh
python3 scripts/config-reference.py --write
cargo test --locked --test config_reference
cargo build --locked --bin ses
python3 scripts/config-reference.py --binary target/debug/ses
```
