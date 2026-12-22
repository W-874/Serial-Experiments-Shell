# Configure SES

[简体中文](README.zh-CN.md) · [Every key, type and default](fields.md) · [Cookbook](#cookbook)

Start with a small file. This bar shows workspaces, time, volume and battery. Click the time to open the hub. Bluetooth remains available through `ses open bluetooth`.

```toml
[bar]
left = ["workspaces"]
center = ["clock"]
right = ["audio", "battery"]

[modules]
launcher = false
control-center = false
```

Run from the checkout with `ses` on your path. The first command only checks a file. The second draws the bar on your Wayland display with live readings and controls disabled.

```sh
ses check-config --config examples/configs/minimal.toml
ses daemon --read-only --config examples/configs/minimal.toml
```

## File selection, validation and reload

- `--config FILE` selects exactly that file. Otherwise SES looks for `ses/config.toml` in `$XDG_CONFIG_HOME` (normally `~/.config`), then each directory in `$XDG_CONFIG_DIRS` (normally `/etc/xdg`). The first match wins. If none exists SES uses the built-in defaults. Missing explicit files, broken links and unreadable files are errors.
- Use a UTF-8 regular file up to 1 MiB. Symlinks work. Relative asset paths start at the directory of the selected TOML path. Font paths must be absolute. There is no shell expansion of `~` or variables.
- Tables and fields are optional except for assets required by enabled features. Names are case-sensitive. Arrays replace the entire list, including when empty. Ranges below include both endpoints. Unknown keys, duplicate TOML definitions, invalid values and layout conflicts reject the file, including invalid options for disabled modules. `check-config` also checks enabled snapshots, cover art and wallpaper decoding. Font lookup happens later when creating the renderer.
- SES watches the selected path for writes and replacements, including link swaps. All settings below can be reloaded. After editing a referenced image in place, or if watching fails, run `ses reload`. To select another path, restart. On validation failure SES keeps the previous configuration. Changing only the theme keeps the current panel open. Other configuration changes close the panel and update service subscriptions.
- Inspect the daemon's terminal, `ses stats` and `ses get audio --json`. There is no TOML log level. A disabled module rejects requests. An enabled module may still be loading, unavailable, unsupported on this machine or in an error state. Read-only operation allows observation and limits actions. Mock mode uses simulated data and actions. An enabled feature can stay idle until a bar, panel, OSD or IPC reader needs it.

Use these commands from another terminal on the same display while testing.

```sh
ses stats
ses open hub
ses reload
ses close
ses quit
```

### Mapping to Nix

Both modules accept the same paths under `programs.ses.settings`. Keep strings quoted, use Nix lists without commas and quote output names. Declare only the fields you want to override. Use Nix paths for redistributable assets. Keep secrets and private files out of the Nix store.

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

`[outputs."DP-1"]` overrides any of those six bar keys. Use a nonempty, exact name reported by `ses stats`. Unmatched outputs inherit the global bar. Nested `osd` and `wallpaper` tables override those roles separately.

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

In `[controlCenter]`, `pinned` lists fixed entries. `autoCollect` adds eligible modules missing from the visible bar. `order` puts selected IDs first among automatic entries. `exclude` omits IDs from collection and cannot overlap `pinned`. Only collectable IDs are valid in these lists. Each entry appears once in the panel. The tray stays on the bar if already visible. An empty collection hides the button. To remove a feature entirely, set its `[modules]` flag to `false`.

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

`[modules]` accepts a boolean for each ID in the [field index](fields.md). Choose features independently of placement. The six opt-ins are `notifications`, `tray`, `clipboard`, `osd`, `wallpaper` and `power-profiles`. The `nearby` demo also has its own switch. Device preferences, account data and permissions stay with the providers.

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

Enable only the roles you intend to provide. These settings continue to apply with the bar hidden.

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

`wallpaper.enable` controls default visibility once the module is enabled. All four wallpaper fields can be overridden per output. `color` is the `#RRGGBB` base. `mode = "solid"` ignores `image`. Other modes require a local PNG or JPEG. `"fill"` crops to cover, `"fit"` shows the whole image, `"center"` centers original pixels and `"tile"` repeats from the top left. Use 1 byte to 32 MiB, at most 8192 pixels per side and 33,554,432 total pixels. A missing file rejects the configuration. Runtime decoding failure retains the previous wallpaper or uses the base color on first load. Avoid competing background providers.

The OSD follows observed volume, mute and backlight changes for enabled sources, including changes from outside SES. The first reading is silent. `osd.output` takes `"active"`, `"all"` or an exact output name. Active selection prefers confirmed focus, an open panel, recent pointer interaction and then the first screen. `timeoutMs` is 100–10000 ms. `position` accepts `"top-left"`, `"top"`, `"top-right"`, `"center"`, `"bottom-left"`, `"bottom"` or `"bottom-right"`. `margin` is 0–4096 logical pixels, clamped to available space. Per output, override `position` or `margin` or exclude that display with `osd.enable = false`. These overrides cannot expand the global target.

## Theme and fonts

`theme.preset` selects `ses`, `material-3`, `catppuccin-latte`, `catppuccin-frappe`, `catppuccin-macchiato`, `catppuccin-mocha`, `tokyo-night`, `tokyo-night-storm`, `tokyo-night-moon` or `tokyo-night-day`. Each role resolves from preset to `theme.palette` to a legacy flat `theme` key, with the last explicit value winning. Move old color keys under `[theme.palette]` and remove the originals to avoid masking new values.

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

## Cookbook

Pass one file to `ses check-config --config FILE`, then `ses daemon --config FILE`. For previews add `--mock`. Mock skips native application indexing, tray hosting and clipboard history. Review background roles before starting a writable session.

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

The [index](fields.md) is shared by both translations. A small Python 3.11+ script reads the Rust field declarations, module flags and palette keys. A Rust test compares the expanded values against `Config::default()`. When adding a key, update the example if applicable, document the behavior in both guides, regenerate and inspect the index. The checker runs every recipe and TOML block through the actual CLI when given a binary.

```sh
cargo test --locked --test config_reference
cargo build --locked --bin ses
python3 scripts/config-reference.py --write
python3 scripts/config-reference.py --binary target/debug/ses
```
