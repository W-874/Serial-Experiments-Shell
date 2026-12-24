# Configuration reference

[简体中文](fields.zh-CN.md) · [Manual](../README.md) · [File locations and reload](README.md) · [Configuration examples](cookbook.md) · [Expanded defaults](../../examples/declarative/default.toml)

Start a new file with `version = 2`. Only modules that you enable, configure or place in a layout run. An explicit `enable = false` wins. See [upgrading](README.md#upgrade-an-existing-file) for older files.

## Version 2 fields

The examples show individual values. For the complete desktop used when no file exists, run `ses config defaults`. The [minimal example](../../examples/configs/minimal.toml) is a shorter starting point.

Keep **Session** fields outside `outputs`. You can also set **Screen** fields under `outputs."DP-1"`. Use the exact name from `ses stats`. Tables inherit omitted fields. Lists replace the whole inherited list.

The following TOML and [Home Manager settings](../integration/nix.md) match.

```toml
version = 2
layout.control-center = ["microphone"]
layout.right = ["audio", "control-center"]
modules.osd.enable = true
modules.osd.output = "all"
outputs."DP-1".layout.height = 30
outputs."DP-1".modules.osd.position = "top-right"
theme.palette.accent = "#83e8ca"
```

```nix
programs.ses.settings = {
  version = 2;
  layout.control-center = [ "microphone" ];
  layout.right = [ "audio" "control-center" ];
  modules.osd.enable = true;
  modules.osd.output = "all";
  outputs."DP-1".layout.height = 30;
  outputs."DP-1".modules.osd.position = "top-right";
  theme.palette.accent = "#83e8ca";
};
```

### Layout and screens

Use each module at most once across `left`, `center` and `right`. Omit a list for automatic placement or set `[]` to keep it empty. OSD and wallpapers do not have bar buttons. The panel cannot contain itself, workspaces or the window title. `iconOnly` accepts `network`, `audio`, `brightness`, `battery`.

| Field | Scope | Type | When omitted | Example | Usage |
|---|---|---|---|---|---|
| **`version`** | Session | `int` | `automatic` | `2` | Use 2 for new files. Use 1 to retain legacy defaults. |
| **`layout.center`** | Screen | `module[]` | `automatic` | `[]` | Center one or more items. Use `[]` to leave the middle empty. |
| **`layout.control-center`** | Screen | `module[]` | `automatic` | `["microphone", "power-profiles"]` | Order the buttons in the panel. An empty list clears it. Add `control-center` to the bar if you supplied a right-hand list. |
| **`layout.enable`** | Screen | `bool` | `true` | `false` | Show the top bar. Panels, wallpaper and on-screen indicators work without it. |
| **`layout.height`** | Screen | `int` | `26` | `30` | 20–64 logical pixels. Set the height and reserved top space on an enabled bar. Text size stays fixed. |
| **`layout.hidden`** | Screen | `module[]` | `[]` | `["launcher"]` | Hide buttons on the bar and in the panel. This list never enables a module. Enabled panels still accept commands. |
| **`layout.iconOnly`** | Screen | `module[]` | `[]` | `["audio", "network"]` | Hide percentage labels for the selected indicators. Keep their icons, tooltips and actions. |
| **`layout.left`** | Screen | `module[]` | `automatic` | `["workspaces", "window-title"]` | Arrange the left group. The window title shrinks when space is tight. |
| **`layout.right`** | Screen | `module[]` | `automatic` | `["audio", "control-center"]` | Arrange the right group. Use `[]` to keep it empty even with audio enabled. |
| **`outputs.<name>.enable`** | Screen | `bool` | `true` | `false` | Hide all SES surfaces on this output with `false`. To hide only the bar, use `outputs.<name>.layout.enable`. |

### Modules and services

Clipboard, tray and notifications each use one service per session. Disabling an entry on one screen does not disable the global service. A screen cannot override an explicit global ban on these services. Use `layout.hidden` to [hide a button](cookbook.md#hide-a-button-or-stop-a-service).

| Field | Scope | Type | When omitted | Example | Usage |
|---|---|---|---|---|---|
| **`compositor.adapter`** | Session | `enum` | `"auto"` | `"wayland"` | `auto`, `niri`, `wayland`. Choose where SES reads workspaces, titles and focus. `auto` tries an existing absolute `NIRI_SOCKET`, then generic Wayland. Explicit `niri` retries an absolute path. Without one it uses Wayland. |
| **`modules.audio.enable`** | Screen | `bool` | `inferred` | `true` | Show PulseAudio-compatible outputs and application streams. `modules.audio.volumeLimit` caps requests. |
| **`modules.audio.volumeLimit`** | Session | `int` | `100` | `85` | 1–100%. Cap volume requests from SES, including application streams. Other clients can still change the level. |
| **`modules.battery.enable`** | Screen | `bool` | `inferred` | `true` | Show UPower charge and warnings on supported hardware. Enable `modules.power-profiles.enable` for profile choices. |
| **`modules.bluetooth.agent`** | Session | `bool` | `false` | `true` | Allow temporary BlueZ prompts during pairing and service approval. SES does not request the default agent role. |
| **`modules.bluetooth.enable`** | Screen | `bool` | `inferred` | `true` | Show BlueZ adapters and devices. Turning Bluetooth off keeps the button available. New pairing may need `modules.bluetooth.agent` or an external agent. |
| **`modules.brightness.enable`** | Screen | `bool` | `inferred` | `true` | Adjust the system backlight through logind, down to 5%. The icon disappears without a backlight. External monitors have no separate DDC/CI control. |
| **`modules.calendar.enable`** | Screen | `bool` | `inferred` | `true` | Show the calendar in the hub and allow `ses open calendar` independently of bar placement. |
| **`modules.calendar.weekStart`** | Screen | `enum` | `"monday"` | `"sunday"` | Start the calendar on `monday` (default) or `sunday`. Hide `calendar` in `layout.hidden` to use it only through the clock or CLI. |
| **`modules.clipboard.enable`** | Screen | `bool` | `inferred` | `true` | Keep an in-memory history on a named Wayland display with data control. See `modules.clipboard.privacy` before enabling. |
| **`modules.clipboard.filterSensitive`** | Session | `bool` | `true` | `true` | Filter likely credentials and numbers in text. Sensitive MIME markers always block capture. Pause before copying secrets. |
| **`modules.clipboard.historyLimit`** | Session | `int` | `50` | `20` | 1–200 entries. Keep at most this many entries in memory. `maxBytes` can evict older items sooner. |
| **`modules.clipboard.maxBytes`** | Session | `int` | `16777216` | `4194304` | 65536–67108864 bytes. Budget for stored items and previews. Individual limits are 1 MiB for UTF-8 text and 8 MiB for PNG or JPEG. |
| **`modules.clipboard.privacy`** | Session | `bool` | `false` | `true` | Set to true to start paused. F2 in the clipboard panel toggles capture and hides history when pausing. A manual pause survives reloads while enabled. |
| **`modules.clipboard.shortNumberFilter`** | Session | `enum` | `"strict"` | `"otp"` | With `filterSensitive` on, reject standalone numbers of 4–8 digits (`strict`) or 6 or 8 digits (`otp`). `off` disables only this rule. Valid `YYYY-MM-DD` dates are exempt. |
| **`modules.clock.enable`** | Screen | `bool` | `inferred` | `true` | Show local time. The hub opens if calendar, media or notifications are available. |
| **`modules.clock.format`** | Screen | `string` | `"%H:%M"` | `"%F %a %I:%M:%S %p"` | Use up to 128 bytes of strftime text. Include `%S` or `%T` for seconds, `%a` for the weekday. |
| **`modules.control-center.enable`** | Screen | `bool` | `inferred` | `true` | Open the controls listed in `layout.control-center`. |
| **`modules.launcher.enable`** | Screen | `bool` | `inferred` | `true` | Search XDG applications and desktop actions. See `modules.launcher.terminal` and `modules.launcher.history`. |
| **`modules.launcher.history`** | Session | `bool` | `true` | `false` | Rank launches using up to 512 desktop IDs, counts and relative order in `$XDG_STATE_HOME/ses/launcher.json`. Disabling leaves the file intact. Use `ses launcher clear-history` to remove it. |
| **`modules.launcher.terminal`** | Screen | `string[]` | `[]` | `["foot", "--"]` | Prefix for `Terminal=true` entries. `[]` probes installed terminals. Supply up to 32 arguments of at most 4096 bytes each, without control characters. Start with a program name or absolute executable path without `=`. |
| **`modules.lock.enable`** | Screen | `bool` | `inferred` | `true` | Request a confirmed session lock through logind. A trusted locker must handle the signal. |
| **`modules.media.enable`** | Screen | `bool` | `inferred` | `true` | Show MPRIS tracks in the hub or media panel. Player capabilities determine available controls. |
| **`modules.microphone.enable`** | Screen | `bool` | `inferred` | `true` | Show the input mute control on a PulseAudio-compatible server. Read-only mode prevents toggles. |
| **`modules.network.agent`** | Session | `bool` | `false` | `true` | Allow a temporary NetworkManager credentials prompt for the selected network while its panel is open. |
| **`modules.network.enable`** | Screen | `bool` | `inferred` | `true` | Use NetworkManager to show the primary wired or wireless connection and available Wi-Fi networks. See `modules.network.agent` for authentication. |
| **`modules.notifications.enable`** | Screen | `bool` | `inferred` | `true` | Host desktop notifications on the session bus when the name is free. This role can take over after another server exits. |
| **`modules.notifications.historyLimit`** | Session | `int` | `50` | `30` | 1–200 entries. Retain this many expired notices. Active and expired entries share a hard limit of 200. SES removes expired entries first. |
| **`modules.notifications.maxVisible`** | Screen | `int` | `3` | `2` | 1–6 cards. Maximum simultaneous popups. Further messages wait in order. |
| **`modules.notifications.popups`** | Screen | `bool` | `true` | `false` | Allow overlays outside quiet mode. Set to false to keep history without popups even after leaving quiet mode. |
| **`modules.notifications.quiet`** | Session | `bool` | `false` | `true` | Start in do-not-disturb mode. Changing this value on reload resets the temporary choice. History still works. |
| **`modules.notifications.timeoutMs`** | Session | `int` | `5000` | `3500` | 500–60000 ms. Default expiry and maximum popup duration. Client expiry wins. Critical and resident notices have no default expiry. |
| **`modules.osd.enable`** | Screen | `bool` | `inferred` | `true` | Show overlays for changes in enabled audio, microphone or brightness sources. Initial readings stay silent. |
| **`modules.osd.margin`** | Screen | `int` | `48` | `24` | 0–4096 logical pixels. Inset from the selected edges, clamped to available space. `center` ignores it. |
| **`modules.osd.output`** | Screen | `string` | `"active"` | `"all"` | Use `active`, `all` or an exact monitor name. Explicitly enabling OSD for one monitor targets it unless you also set its `output`. |
| **`modules.osd.position`** | Screen | `enum` | `"bottom"` | `"top-right"` | `top-left`, `top`, `top-right`, `center`, `bottom-left`, `bottom`, `bottom-right`. Anchor the indicator within the output. The top bar stays clear. |
| **`modules.osd.timeoutMs`** | Session | `int` | `1500` | `1200` | 100–10000 ms. Hide the overlay after this interval. A new level or mute change restarts the timer. |
| **`modules.power-profiles.enable`** | Screen | `bool` | `inferred` | `true` | Select power modes even on a desktop without a battery. Choices can also appear in the battery panel. |
| **`modules.power.enable`** | Screen | `bool` | `inferred` | `true` | Open the session menu. Actions need logind, authorization and confirmation. |
| **`modules.tray.enable`** | Screen | `bool` | `inferred` | `true` | Host StatusNotifier items. Place `tray` on the bar or in the control center. |
| **`modules.tray.maxItems`** | Screen | `int` | `64` | `6` | 1–64 icons. Cap visible application icons before overflow. Available space may reduce the number further. |
| **`modules.wallpaper.color`** | Screen | `#RRGGBB` | `"#000000"` | `"#172033"` | With `mode = "fill"` and no `image`, show this color until you choose a picture. A color alone selects a solid background. |
| **`modules.wallpaper.enable`** | Screen | `bool` | `inferred` | `true` | Let SES draw the background. Use `ses wallpaper set IMAGE` to change it. |
| **`modules.wallpaper.image`** | Screen | `path` | `unset` | `"desktop.png"` | Local PNG, JPEG or WebP, 1 byte to 32 MiB. At most 8192 pixels per side and 33,554,432 total pixels. Ignored in `solid` mode. |
| **`modules.wallpaper.mode`** | Screen | `enum` | `"fill"` | `"fit"` | Crop to cover (`fill`), fit the whole picture (`fit`), center it (`center`), repeat it (`tile`) or show only the color (`solid`). Defaults to `fill` unless you specify only a color. |
| **`modules.window-title.enable`** | Screen | `bool` | `inferred` | `true` | Show the focused title in the space left on each bar when the adapter supplies it. |
| **`modules.workspaces.enable`** | Screen | `bool` | `inferred` | `true` | Show workspaces. Switching requires compositor support and write access. |
| **`services.externalAgents`** | Session | `bool` | `false` | `true` | Allow Wi-Fi and Bluetooth operations that rely on an existing authentication agent. SES does not start one for you. |
| **`services.readOnly`** | Session | `bool` | `false` | `true` | Block device and session actions, workspace changes, app launches, agents, notifications, tray hosting and clipboard capture. `--read-only` takes precedence across reloads. |

### Lock and login appearance

These settings style [authentication screens](../integration/authentication.md). The system greeter has its own copy. They never enable a login service.

| Field | Scope | Type | When omitted | Example | Usage |
|---|---|---|---|---|---|
| **`authentication.clock.format`** | Session | `string` | `"%H:%M"` | `"%H:%M"` | Time format. Add %S to show seconds. |
| **`authentication.clock.showDate`** | Session | `bool` | `false` | `false` | Show the date under the clock. |
| **`authentication.clock.size`** | Session | `int` | `96` | `96` | Clock size in logical pixels, 24–180. |
| **`authentication.input.alwaysVisible`** | Session | `bool` | `false` | `false` | Keep the input on the active screen. |
| **`authentication.input.height`** | Session | `int` | `42` | `42` | Field height in logical pixels, 28–96. |
| **`authentication.input.timeout`** | Session | `int` | `30` | `30` | Clear input after 5–600 idle seconds. |
| **`authentication.input.width`** | Session | `int` | `320` | `320` | Field width in logical pixels, 120–960. |
| **`authentication.wallpaper.blur`** | Session | `int` | `32` | `32` | Blur in source pixels, 0–96. |
| **`authentication.wallpaper.dim`** | Session | `float` | `0.35` | `0.35` | Darken the image by 0–1, rounded to 1%. |

### Fonts and colors

Choose a preset, then set individual `theme.palette` colors. Legacy flat colors such as `theme.accent` override both. Color defaults show the `ses` preset. Low contrast produces a warning. Invalid `#RRGGBB` syntax is an error. The compatibility field `theme.radius` accepts only 0.

| Field | Scope | Type | When omitted | Example | Usage |
|---|---|---|---|---|---|
| **`theme.cjkFont`** | Session | `string` | `"Noto Sans CJK SC"` | `"Source Han Sans SC"` | Supply a CJK fallback. If a family cannot be matched, SES tries Source Han Sans SC. `SES_CJK_FONT` can supply the default font file. |
| **`theme.font`** | Session | `string` | `"JetBrains Mono"` | `"monospace"` | Choose the primary text face. Fontconfig may substitute another family. A usable text face is required. `SES_FONT` can supply the default font file. |
| **`theme.iconFont`** | Session | `string` | `"JetBrainsMono Nerd Font"` | `"Symbols Nerd Font"` | Select a font for symbols. Missing glyphs use short labels. `SES_ICON_FONT` can supply the default font file. |
| **`theme.mediaCover`** | Session | `path` | `unset` | `"cover.png"` | Use a local PNG as fallback artwork with `modules.media.enable` enabled. Up to 4 MiB and 2048 × 2048 pixels. |
| **`theme.palette.accent`** | Session | `#RRGGBB` | `"#7dcfff"` | `"#83e8ca"` | Selection and active controls. Aim for 3 to 1 against both fills and 4.5 to 1 against `onAccent`. |
| **`theme.palette.background`** | Session | `#RRGGBB` | `"#000000"` | `"#0c131c"` | Bar fill. The `ses` preset also uses it for an omitted `surface`. |
| **`theme.palette.border`** | Session | `#RRGGBB` | `"#323232"` | `"#43526c"` | Panel dividers, including the line between hub sections. |
| **`theme.palette.danger`** | Session | `#RRGGBB` | `"#f7768e"` | `"#ff8495"` | Critical notices, destructive actions and low battery. Aim for 3 to 1 against both fills. |
| **`theme.palette.disabled`** | Session | `#RRGGBB` | `"#555555"` | `"#657184"` | Unavailable controls and inactive radio icons. |
| **`theme.palette.foreground`** | Session | `#RRGGBB` | `"#e5e5e5"` | `"#f3f5fa"` | Main text and icons. Aim for contrast against both fills and `hover` of 4.5 to 1. |
| **`theme.palette.hover`** | Session | `#RRGGBB` | `"#161616"` | `"#233041"` | Fill under the pointer. Aim for 4.5 to 1 against `foreground`. |
| **`theme.palette.onAccent`** | Session | `#RRGGBB` | `"#000000"` | `"#0c131c"` | Text and icons on `accent`. Recommended contrast is 4.5 to 1. |
| **`theme.palette.secondary`** | Session | `#RRGGBB` | `"#a2a2a2"` | `"#a8b8cc"` | Secondary labels and muted values. Recommended contrast against both fills is 3 to 1. |
| **`theme.palette.success`** | Session | `#RRGGBB` | `"#7dcfff"` | `"#91db9e"` | Checked states. Aim for 3 to 1 against both fills. Follows `accent` when omitted in `ses`. |
| **`theme.palette.surface`** | Session | `#RRGGBB` | `"#000000"` | `"#111c29"` | Panel and OSD fill. Check text contrast on both fills. |
| **`theme.palette.track`** | Session | `#RRGGBB` | `"#323232"` | `"#374259"` | Unfilled slider and meter segments. In `ses` an omitted `border` follows it. |
| **`theme.palette.warning`** | Session | `#RRGGBB` | `"#f7768e"` | `"#ffd99e"` | Urgent workspaces. Aim for 3 to 1 against both fills. Follows `danger` when omitted in `ses`. |
| **`theme.preset`** | Session | `string` | `"ses"` | `"tokyo-night"` | `ses`, `material-3`, `catppuccin-latte`, `catppuccin-frappe`, `catppuccin-macchiato`, `catppuccin-mocha`, `tokyo-night`, `tokyo-night-storm`, `tokyo-night-moon`, `tokyo-night-day`. Choose the base colors before applying `theme.palette` and legacy overrides. |

## Version 1 reference

Search for a full key such as `bar.height`, or jump to a table below. Write `bar.height = 30` at the top of the file or `height = 30` inside `[bar]`. Omit keys to keep their defaults. All fields support hot reload of the selected file.

Each example is a single value. `bool` takes `true` or `false`. `int` ranges include both ends. Quote strings, paths, enum values and `#RRGGBB` colors. `string[]` and `module[]` take lists of quoted strings or module IDs. A field name in the default column means the value is inherited. An unset file is needed only when its feature requires it.

[bar](#bar) · [modules](#modules) · [controlCenter](#controlcenter) · [compositor](#compositor) · [services](#services) · [launcher](#launcher) · [notifications](#notifications) · [tray](#tray) · [clipboard](#clipboard) · [osd](#osd) · [wallpaper](#wallpaper) · [outputs](#outputs) · [theme](#theme) · [theme.palette](#themepalette) · [Legacy colors](#legacy-colors) · [Development settings](#development-settings)

### bar

Each ID can appear only once across `left`, `center` and `right`. The separate `iconOnly` list accepts `network`, `audio`, `brightness`, `battery` without duplicates. A disabled module stays hidden.

| TOML path | Type | Default | Example | When to use it |
|---|---|---|---|---|
| `bar.enable` | `bool` | `true` | `false` | Show the top bar. Panels, wallpaper and on-screen indicators work without it. |
| `bar.height` | `int` | `26` | `30` | 20–64 logical pixels. Set the height and reserved top space on an enabled bar. Text size stays fixed. |
| `bar.left` | `module[]` | `["launcher", "workspaces", "window-title"]` | `["workspaces", "window-title"]` | Order `launcher`, `workspaces` and `window-title` on the left. The title takes the remaining width. |
| `bar.center` | `module[]` | `["clock"]` | `[]` | Use `["clock"]` for local time or `[]` to leave the center empty. |
| `bar.right` | `module[]` | `["bluetooth", "network", "audio", "brightness", "battery", "control-center", "power"]` | `["audio", "control-center"]` | Order `control-center` and any IDs listed under [controlCenter](#controlcenter). Items may fold into the panel on a narrow bar. |
| `bar.iconOnly` | `module[]` | `[]` | `["audio", "network"]` | Hide percentage labels for the selected indicators. Keep their icons, tooltips and actions. |

### modules

A switch controls the feature everywhere. To hide just a button, change the [bar layout](../modules/bar.md). See [panels and topics](../modules/README.md) for the commands each module accepts.

| TOML path | Type | Default | Example | When to use it |
|---|---|---|---|---|
| `modules.launcher` | `bool` | `true` | `false` | Search XDG applications and desktop actions. See `launcher.terminal` and `launcher.history`. |
| `modules.workspaces` | `bool` | `true` | `false` | Show workspaces. Switching requires compositor support and write access. |
| `modules.window-title` | `bool` | `true` | `false` | Show the focused title in the space left on each bar when the adapter supplies it. |
| `modules.clock` | `bool` | `true` | `false` | Show local time. The hub opens if calendar, media or notifications are available. |
| `modules.bluetooth` | `bool` | `true` | `false` | Show BlueZ adapters and devices. Turning Bluetooth off keeps the button available. New pairing may need `services.bluetoothAgent` or an external agent. |
| `modules.network` | `bool` | `true` | `false` | Use NetworkManager to show the primary wired or wireless connection and available Wi-Fi networks. See `services.networkAgent` for authentication. |
| `modules.audio` | `bool` | `true` | `false` | Show PulseAudio-compatible outputs and application streams. `services.volumeLimit` caps requests. |
| `modules.brightness` | `bool` | `true` | `false` | Adjust the system backlight through logind, down to 5%. The icon disappears without a backlight. External monitors have no separate DDC/CI control. |
| `modules.battery` | `bool` | `true` | `false` | Show UPower charge and warnings on supported hardware. Enable `modules.power-profiles` for profile choices. |
| `modules.control-center` | `bool` | `true` | `false` | Collect available actions using `controlCenter`. An empty collection hides the bar button. |
| `modules.power` | `bool` | `true` | `false` | Open the session menu. Actions need logind, authorization and confirmation. |
| `modules.microphone` | `bool` | `true` | `false` | Show the input mute control on a PulseAudio-compatible server. Read-only mode prevents toggles. |
| `modules.display` | `bool` | `true` | `false` | Show guidance for display settings. Configure the outputs in your compositor. |
| `modules.keyboard` | `bool` | `true` | `false` | Show guidance for keyboard settings. Configure layouts and bindings in your compositor. |
| `modules.lock` | `bool` | `true` | `false` | Request a confirmed session lock through logind. A trusted locker must handle the signal. |
| `modules.calendar` | `bool` | `true` | `false` | Show the calendar in the hub and allow `ses open calendar` independently of bar placement. |
| `modules.media` | `bool` | `true` | `false` | Show MPRIS tracks in the hub or media panel. Player capabilities determine available controls. |
| `modules.notifications` | `bool` | `false` | `true` | Host desktop notifications on the session bus when the name is free. This role can take over after another server exits. |
| `modules.clipboard` | `bool` | `false` | `true` | Keep an in-memory history on a named Wayland display with data control. See `clipboard.privacy` before enabling. |
| `modules.tray` | `bool` | `false` | `true` | Host StatusNotifier items. Place `tray` on the bar or in the control center. |
| `modules.osd` | `bool` | `false` | `true` | Show overlays for changes in enabled audio, microphone or brightness sources. Initial readings stay silent. |
| `modules.wallpaper` | `bool` | `false` | `true` | Draw an independent background layer on outputs allowed by `wallpaper.enable`. Avoid competing providers. |
| `modules.power-profiles` | `bool` | `false` | `true` | Select power modes even on a desktop without a battery. Choices can also appear in the battery panel. |

### controlCenter

With `modules.control-center` enabled, each available entry appears at most once in the panel. The three lists accept the same IDs. Everyday controls appear in this order unless reordered or pinned. `bluetooth`, `network`, `audio`, `brightness`, `battery`, `power`, `microphone`, `display`, `keyboard`, `lock`, `tray`, `clipboard`. The default pins also include `night-light`, available only in [development sessions](../development/testing.md).

To keep the microphone out of the control center, set both `pinned = ["display", "keyboard", "lock"]` and `exclude = ["microphone"]` under `[controlCenter]`. An explicit pin conflicts with an exclusion. Removing a pin alone still allows automatic collection.

| TOML path | Type | Default | Example | When to use it |
|---|---|---|---|---|
| `controlCenter.autoCollect` | `bool` | `true` | `false` | Collect eligible entries absent from the visible bar on each output. Disable for pinned entries only. |
| `controlCenter.pinned` | `module[]` | `["microphone", "night-light", "display", "keyboard", "lock"]` | `["microphone", "lock"]` | Keep available entries in this order even with automatic collection off. A visible tray stays on the bar. |
| `controlCenter.exclude` | `module[]` | `[]` | `["network"]` | Omit these IDs from collection. Overlap with `pinned` rejects the file. Bar placement is independent. |
| `controlCenter.order` | `module[]` | `[]` | `["network", "audio"]` | Prioritize these IDs during automatic collection. Unlisted IDs follow in the order above. |

### compositor

Monitor placement, scale and shortcuts stay in your [compositor configuration](../integration/compositors.md).

| TOML path | Type | Default | Example | When to use it |
|---|---|---|---|---|
| `compositor.adapter` | `enum` | `"auto"` | `"wayland"` | `auto`, `niri`, `wayland`. Choose where SES reads workspaces, titles and focus. `auto` tries an existing absolute `NIRI_SOCKET`, then generic Wayland. Explicit `niri` retries an absolute path. Without one it uses Wayland. |

### services

Read-only mode takes priority over agent settings. Keep passwords, tokens and PINs out of the file.

| TOML path | Type | Default | Example | When to use it |
|---|---|---|---|---|
| `services.readOnly` | `bool` | `false` | `true` | Block device and session actions, workspace changes, app launches, agents, notifications, tray hosting and clipboard capture. `--read-only` takes precedence across reloads. |
| `services.externalAgents` | `bool` | `false` | `true` | Allow Wi-Fi and Bluetooth operations that rely on an existing authentication agent. SES does not start one for you. |
| `services.networkAgent` | `bool` | `false` | `true` | Allow a temporary NetworkManager credentials prompt for the selected network while its panel is open. |
| `services.bluetoothAgent` | `bool` | `false` | `true` | Allow temporary BlueZ prompts during pairing and service approval. SES does not request the default agent role. |
| `services.volumeLimit` | `int` | `100` | `85` | 1–100%. Cap volume requests from SES, including application streams. Other clients can still change the level. |

### launcher

These settings apply the next time you open the [launcher](../modules/launcher.md) with `modules.launcher` enabled.

| TOML path | Type | Default | Example | When to use it |
|---|---|---|---|---|
| `launcher.terminal` | `string[]` | `[]` | `["foot", "--"]` | Prefix for `Terminal=true` entries. `[]` probes installed terminals. Supply up to 32 arguments of at most 4096 bytes each, without control characters. Start with a program name or absolute executable path without `=`. |
| `launcher.history` | `bool` | `true` | `false` | Rank launches using up to 512 desktop IDs, counts and relative order in `$XDG_STATE_HOME/ses/launcher.json`. Disabling leaves the file intact. Use `ses launcher clear-history` to remove it. |

### notifications

Enable `modules.notifications` outside read-only mode. Turning off popups keeps the [notification service](../modules/notifications.md) running.

| TOML path | Type | Default | Example | When to use it |
|---|---|---|---|---|
| `notifications.maxVisible` | `int` | `3` | `2` | 1–6 cards. Maximum simultaneous popups. Further messages wait in order. |
| `notifications.historyLimit` | `int` | `50` | `30` | 1–200 entries. Retain this many expired notices. Active and expired entries share a hard limit of 200. SES removes expired entries first. |
| `notifications.timeoutMs` | `int` | `5000` | `3500` | 500–60000 ms. Default expiry and maximum popup duration. Client expiry wins. Critical and resident notices have no default expiry. |
| `notifications.quiet` | `bool` | `false` | `true` | Start in do-not-disturb mode. Changing this value on reload resets the temporary choice. History still works. |
| `notifications.popups` | `bool` | `true` | `false` | Allow overlays outside quiet mode. Set to false to keep history without popups even after leaving quiet mode. |

### tray

Enable `modules.tray` outside read-only mode. An [empty tray](../modules/tray.md) takes no space.

| TOML path | Type | Default | Example | When to use it |
|---|---|---|---|---|
| `tray.maxItems` | `int` | `64` | `6` | 1–64 icons. Cap visible application icons before overflow. Available space may reduce the number further. |

### clipboard

Enable `modules.clipboard` outside read-only mode. Changing the sensitive-content filter clears [clipboard history](../modules/clipboard.md). Sensitive MIME markers always block capture.

| TOML path | Type | Default | Example | When to use it |
|---|---|---|---|---|
| `clipboard.privacy` | `bool` | `false` | `true` | Set to true to start paused. F2 in the clipboard panel toggles capture and hides history when pausing. A manual pause survives reloads while enabled. |
| `clipboard.historyLimit` | `int` | `50` | `20` | 1–200 entries. Keep at most this many entries in memory. `maxBytes` can evict older items sooner. |
| `clipboard.maxBytes` | `int` | `16777216` | `4194304` | 65536–67108864 bytes. Budget for stored items and previews. Individual limits are 1 MiB for UTF-8 text and 8 MiB for PNG or JPEG. |
| `clipboard.filterSensitive` | `bool` | `true` | `true` | Filter likely credentials and numbers in text. Sensitive MIME markers always block capture. Pause before copying secrets. |
| `clipboard.shortNumberFilter` | `enum` | `"strict"` | `"otp"` | With `filterSensitive` on, reject standalone numbers of 4–8 digits (`strict`) or 6 or 8 digits (`otp`). `off` disables only this rule. Valid `YYYY-MM-DD` dates are exempt. |

### osd

Requires `modules.osd` and an enabled level source. Hiding the bar does not disable overlays.

| TOML path | Type | Default | Example | When to use it |
|---|---|---|---|---|
| `osd.output` | `string` | `"active"` | `"all"` | Choose `active`, `all` or an exact output name. It cannot be blank or contain control characters. Per-output settings can narrow this selection. |
| `osd.margin` | `int` | `48` | `24` | 0–4096 logical pixels. Inset from the selected edges, clamped to available space. `center` ignores it. |
| `osd.position` | `enum` | `"bottom"` | `"top-right"` | `top-left`, `top`, `top-right`, `center`, `bottom-left`, `bottom`, `bottom-right`. Anchor the indicator within the output. The top bar stays clear. |
| `osd.timeoutMs` | `int` | `1500` | `1200` | 100–10000 ms. Hide the overlay after this interval. A new level or mute change restarts the timer. |

### wallpaper

Requires `modules.wallpaper`. Relative paths start at the selected configuration file's directory.

| TOML path | Type | Default | Example | When to use it |
|---|---|---|---|---|
| `wallpaper.enable` | `bool` | `true` | `false` | Defaults to on. Setting this to `false` excludes screens without an explicit per-monitor override. |
| `wallpaper.color` | `#RRGGBB` | `"#000000"` | `"#172033"` | Fill the background and any space around the image. Use six hex digits without alpha. |
| `wallpaper.mode` | `enum` | `"solid"` | `"fit"` | Use color alone (`solid`), crop to cover (`fill`), show the whole image (`fit`), center original pixels (`center`) or repeat from the top left (`tile`). Non-solid modes require `image` when shown. |
| `wallpaper.image` | `path` | `unset` | `"desktop.png"` | Local PNG, JPEG or WebP, 1 byte to 32 MiB. At most 8192 pixels per side and 33,554,432 total pixels. Ignored in `solid` mode. |

### outputs

Replace `<name>` with a nonblank, exact name from `ses stats`, for example `"DP-1"`. A path in the default column means inheritance. Bar visibility, OSD and wallpaper are independent. Arrays replace the entire inherited list.

| TOML path | Type | Default | Example | When to use it |
|---|---|---|---|---|
| `outputs.<name>.osd.enable` | `bool` | `true` | `false` | Exclude this output with `false`. Even `true` requires `modules.osd` and a match with `osd.output`. |
| `outputs.<name>.osd.margin` | `int` | `osd.margin` | `24` | 0–4096 logical pixels. Inset from the selected edges, clamped to available space. `center` ignores it. |
| `outputs.<name>.osd.position` | `enum` | `osd.position` | `"top-right"` | `top-left`, `top`, `top-right`, `center`, `bottom-left`, `bottom`, `bottom-right`. Anchor the indicator within the output. The top bar stays clear. |
| `outputs.<name>.wallpaper.enable` | `bool` | `wallpaper.enable` | `false` | Override `wallpaper.enable` for this monitor only. Requires `modules.wallpaper`. |
| `outputs.<name>.wallpaper.color` | `#RRGGBB` | `wallpaper.color` | `"#172033"` | Fill the background and any space around the image. Use six hex digits without alpha. |
| `outputs.<name>.wallpaper.mode` | `enum` | `wallpaper.mode` | `"fit"` | Use color alone (`solid`), crop to cover (`fill`), show the whole image (`fit`), center original pixels (`center`) or repeat from the top left (`tile`). Non-solid modes require `image` when shown. |
| `outputs.<name>.wallpaper.image` | `path` | `wallpaper.image` | `"desktop.png"` | Local PNG, JPEG or WebP, 1 byte to 32 MiB. At most 8192 pixels per side and 33,554,432 total pixels. Ignored in `solid` mode. |
| `outputs.<name>.enable` | `bool` | `bar.enable` | `false` | Show the top bar. Panels, wallpaper and on-screen indicators work without it. |
| `outputs.<name>.height` | `int` | `bar.height` | `30` | 20–64 logical pixels. Set the height and reserved top space on an enabled bar. Text size stays fixed. |
| `outputs.<name>.left` | `module[]` | `bar.left` | `["workspaces", "window-title"]` | Order `launcher`, `workspaces` and `window-title` on the left. The title takes the remaining width. |
| `outputs.<name>.right` | `module[]` | `bar.right` | `["audio", "control-center"]` | Order `control-center` and any IDs listed under [controlCenter](#controlcenter). Items may fold into the panel on a narrow bar. |
| `outputs.<name>.center` | `module[]` | `bar.center` | `[]` | Use `["clock"]` for local time or `[]` to leave the center empty. |
| `outputs.<name>.iconOnly` | `module[]` | `bar.iconOnly` | `["audio", "network"]` | Hide percentage labels for the selected indicators. Keep their icons, tooltips and actions. |

### theme

Font fields take a nonblank family name (≤128 bytes, no slash) or absolute path (≤4096 bytes), without control characters. Environment overrides only apply to the default family names. See [themes and exports](../integration/themes.md).

| TOML path | Type | Default | Example | When to use it |
|---|---|---|---|---|
| `theme.preset` | `string` | `"ses"` | `"tokyo-night"` | `ses`, `material-3`, `catppuccin-latte`, `catppuccin-frappe`, `catppuccin-macchiato`, `catppuccin-mocha`, `tokyo-night`, `tokyo-night-storm`, `tokyo-night-moon`, `tokyo-night-day`. Choose the base colors before applying `theme.palette` and legacy overrides. |
| `theme.font` | `string` | `"JetBrains Mono"` | `"monospace"` | Choose the primary text face. Fontconfig may substitute another family. A usable text face is required. `SES_FONT` can supply the default font file. |
| `theme.cjkFont` | `string` | `"Noto Sans CJK SC"` | `"Source Han Sans SC"` | Supply a CJK fallback. If a family cannot be matched, SES tries Source Han Sans SC. `SES_CJK_FONT` can supply the default font file. |
| `theme.iconFont` | `string` | `"JetBrainsMono Nerd Font"` | `"Symbols Nerd Font"` | Select a font for symbols. Missing glyphs use short labels. `SES_ICON_FONT` can supply the default font file. |
| `theme.mediaCover` | `path` | `unset` | `"cover.png"` | Use a local PNG as fallback artwork with `modules.media` enabled. Up to 4 MiB and 2048 × 2048 pixels. |
| `theme.radius` | `int` | `0` | `0` | 0 logical pixels. Compatibility only. SES uses square corners and accepts only 0. |

### theme.palette

All colors use quoted `#RRGGBB` strings. The table shows the built-in `ses` colors. Other presets supply their own values. Low contrast produces a warning and leaves the supplied colors intact.

| TOML path | Type | Default | Example | When to use it |
|---|---|---|---|---|
| `theme.palette.background` | `#RRGGBB` | `"#000000"` | `"#0c131c"` | Bar fill. The `ses` preset also uses it for an omitted `surface`. |
| `theme.palette.surface` | `#RRGGBB` | `"#000000"` | `"#111c29"` | Panel and OSD fill. Check text contrast on both fills. |
| `theme.palette.foreground` | `#RRGGBB` | `"#e5e5e5"` | `"#f3f5fa"` | Main text and icons. Aim for contrast against both fills and `hover` of 4.5 to 1. |
| `theme.palette.secondary` | `#RRGGBB` | `"#a2a2a2"` | `"#a8b8cc"` | Secondary labels and muted values. Recommended contrast against both fills is 3 to 1. |
| `theme.palette.accent` | `#RRGGBB` | `"#7dcfff"` | `"#83e8ca"` | Selection and active controls. Aim for 3 to 1 against both fills and 4.5 to 1 against `onAccent`. |
| `theme.palette.onAccent` | `#RRGGBB` | `"#000000"` | `"#0c131c"` | Text and icons on `accent`. Recommended contrast is 4.5 to 1. |
| `theme.palette.track` | `#RRGGBB` | `"#323232"` | `"#374259"` | Unfilled slider and meter segments. In `ses` an omitted `border` follows it. |
| `theme.palette.border` | `#RRGGBB` | `"#323232"` | `"#43526c"` | Panel dividers, including the line between hub sections. |
| `theme.palette.hover` | `#RRGGBB` | `"#161616"` | `"#233041"` | Fill under the pointer. Aim for 4.5 to 1 against `foreground`. |
| `theme.palette.disabled` | `#RRGGBB` | `"#555555"` | `"#657184"` | Unavailable controls and inactive radio icons. |
| `theme.palette.danger` | `#RRGGBB` | `"#f7768e"` | `"#ff8495"` | Critical notices, destructive actions and low battery. Aim for 3 to 1 against both fills. |
| `theme.palette.success` | `#RRGGBB` | `"#7dcfff"` | `"#91db9e"` | Checked states. Aim for 3 to 1 against both fills. Follows `accent` when omitted in `ses`. |
| `theme.palette.warning` | `#RRGGBB` | `"#f7768e"` | `"#ffd99e"` | Urgent workspaces. Aim for 3 to 1 against both fills. Follows `danger` when omitted in `ses`. |

### Legacy colors

Flat keys under `[theme]` override the corresponding `[theme.palette]` values. The default column identifies that role. For new configurations use the nested form. Remove flat keys after migration.

| TOML path | Type | Default | Example | When to use it |
|---|---|---|---|---|
| `theme.background` | `#RRGGBB` | `theme.palette.background` | `"#0c131c"` | Bar fill. The `ses` preset also uses it for an omitted `surface`. |
| `theme.surface` | `#RRGGBB` | `theme.palette.surface` | `"#111c29"` | Panel and OSD fill. Check text contrast on both fills. |
| `theme.foreground` | `#RRGGBB` | `theme.palette.foreground` | `"#f3f5fa"` | Main text and icons. Aim for contrast against both fills and `hover` of 4.5 to 1. |
| `theme.secondary` | `#RRGGBB` | `theme.palette.secondary` | `"#a8b8cc"` | Secondary labels and muted values. Recommended contrast against both fills is 3 to 1. |
| `theme.accent` | `#RRGGBB` | `theme.palette.accent` | `"#83e8ca"` | Selection and active controls. Aim for 3 to 1 against both fills and 4.5 to 1 against `onAccent`. |
| `theme.onAccent` | `#RRGGBB` | `theme.palette.onAccent` | `"#0c131c"` | Text and icons on `accent`. Recommended contrast is 4.5 to 1. |
| `theme.track` | `#RRGGBB` | `theme.palette.track` | `"#374259"` | Unfilled slider and meter segments. In `ses` an omitted `border` follows it. |
| `theme.border` | `#RRGGBB` | `theme.palette.border` | `"#43526c"` | Panel dividers, including the line between hub sections. |
| `theme.hover` | `#RRGGBB` | `theme.palette.hover` | `"#233041"` | Fill under the pointer. Aim for 4.5 to 1 against `foreground`. |
| `theme.disabled` | `#RRGGBB` | `theme.palette.disabled` | `"#657184"` | Unavailable controls and inactive radio icons. |
| `theme.danger` | `#RRGGBB` | `theme.palette.danger` | `"#ff8495"` | Critical notices, destructive actions and low battery. Aim for 3 to 1 against both fills. |
| `theme.success` | `#RRGGBB` | `theme.palette.success` | `"#91db9e"` | Checked states. Aim for 3 to 1 against both fills. Follows `accent` when omitted in `ses`. |
| `theme.warning` | `#RRGGBB` | `theme.palette.warning` | `"#ffd99e"` | Urgent workspaces. Aim for 3 to 1 against both fills. Follows `danger` when omitted in `ses`. |

### Development settings

These fields are listed for compatibility. For setup and examples, see the [development guide](../development/testing.md).

| TOML path | Type | Default | Example | When to use it |
|---|---|---|---|---|
| `modules.night-light` | `bool` | `true` | `false` | Available only with development data. Has no effect on the display. |
| `modules.nearby` | `bool` | `true` | `false` | Allow the local list if `extensions.nearby.enable` is also true. No device discovery or transfers. |
| `extensions.nearby.enable` | `bool` | `false` | `true` | Load the local list for `modules.nearby`. Requires `snapshot`. |
| `extensions.nearby.snapshot` | `path` | `unset` | `"nearby.json"` | Read a local JSON snapshot up to 16 KiB, relative to the configuration directory or by absolute path. |

<!-- Generated by scripts/config-reference.py. -->
