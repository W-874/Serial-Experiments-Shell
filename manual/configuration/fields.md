# Configuration reference

[简体中文](fields.zh-CN.md) · [Manual](../README.md) · [File locations and reload](README.md) · [Configuration examples](cookbook.md) · [Expanded defaults](../../examples/declarative/default.toml)

Version 2 uses the keys below. A module starts when placed or configured. Explicit false wins. See the [upgrade guide](README.md#upgrade-an-existing-file).

## Version 2 fields

| Field | Type | Example |
| --- | --- | --- |
| **`version`** | int | `2` |
| **`layout.control-center`** | module[] | `["microphone", "clipboard"]` |
| **`layout.hidden`** | module[] | `["launcher"]` |
| **`modules.clock.format`** | string | `"%H:%M"` |
| **`outputs.<name>.enable`** | bool | `false` |
| **`outputs.<name>.modules.<id>.enable`** | bool | `false` |
| **`outputs.<name>.layout.hidden`** | module[] | `["tray"]` |
| **`outputs.<name>.layout.control-center`** | module[] | `[]` |
| **`compositor.adapter`** | `enum` | `"wayland"` |
| **`modules.osd.output`** | `string` | `"all"` |
| **`modules.osd.margin`** | `int` | `24` |
| **`modules.osd.position`** | `enum` | `"top-right"` |
| **`modules.osd.timeoutMs`** | `int` | `1200` |
| **`modules.wallpaper.enable`** | `bool` | `false` |
| **`modules.wallpaper.color`** | `#RRGGBB` | `"#172033"` |
| **`modules.wallpaper.mode`** | `enum` | `"fit"` |
| **`modules.wallpaper.image`** | `path` | `"desktop.png"` |
| **`modules.launcher.terminal`** | `string[]` | `["foot", "--"]` |
| **`modules.launcher.history`** | `bool` | `false` |
| **`modules.clipboard.privacy`** | `bool` | `true` |
| **`modules.clipboard.historyLimit`** | `int` | `20` |
| **`modules.clipboard.maxBytes`** | `int` | `4194304` |
| **`modules.clipboard.filterSensitive`** | `bool` | `true` |
| **`modules.clipboard.shortNumberFilter`** | `enum` | `"otp"` |
| **`modules.tray.maxItems`** | `int` | `6` |
| **`modules.notifications.maxVisible`** | `int` | `2` |
| **`modules.notifications.historyLimit`** | `int` | `30` |
| **`modules.notifications.timeoutMs`** | `int` | `3500` |
| **`modules.notifications.quiet`** | `bool` | `true` |
| **`modules.notifications.popups`** | `bool` | `false` |
| **`services.readOnly`** | `bool` | `true` |
| **`services.externalAgents`** | `bool` | `true` |
| **`modules.network.agent`** | `bool` | `true` |
| **`modules.bluetooth.agent`** | `bool` | `true` |
| **`modules.audio.volumeLimit`** | `int` | `85` |
| **`theme.preset`** | `string` | `"tokyo-night"` |
| **`theme.palette.background`** | `#RRGGBB` | `"#0c131c"` |
| **`theme.palette.surface`** | `#RRGGBB` | `"#111c29"` |
| **`theme.palette.foreground`** | `#RRGGBB` | `"#f3f5fa"` |
| **`theme.palette.secondary`** | `#RRGGBB` | `"#a8b8cc"` |
| **`theme.palette.accent`** | `#RRGGBB` | `"#83e8ca"` |
| **`theme.palette.onAccent`** | `#RRGGBB` | `"#0c131c"` |
| **`theme.palette.track`** | `#RRGGBB` | `"#374259"` |
| **`theme.palette.border`** | `#RRGGBB` | `"#43526c"` |
| **`theme.palette.hover`** | `#RRGGBB` | `"#233041"` |
| **`theme.palette.disabled`** | `#RRGGBB` | `"#657184"` |
| **`theme.palette.danger`** | `#RRGGBB` | `"#ff8495"` |
| **`theme.palette.success`** | `#RRGGBB` | `"#91db9e"` |
| **`theme.palette.warning`** | `#RRGGBB` | `"#ffd99e"` |
| **`theme.font`** | `string` | `"monospace"` |
| **`theme.cjkFont`** | `string` | `"Source Han Sans SC"` |
| **`theme.iconFont`** | `string` | `"Symbols Nerd Font"` |
| **`theme.mediaCover`** | `path` | `"cover.png"` |
| **`theme.radius`** | `int` | `0` |
| **`theme.background`** | `#RRGGBB` | `"#0c131c"` |
| **`theme.surface`** | `#RRGGBB` | `"#111c29"` |
| **`theme.foreground`** | `#RRGGBB` | `"#f3f5fa"` |
| **`theme.secondary`** | `#RRGGBB` | `"#a8b8cc"` |
| **`theme.accent`** | `#RRGGBB` | `"#83e8ca"` |
| **`theme.onAccent`** | `#RRGGBB` | `"#0c131c"` |
| **`theme.track`** | `#RRGGBB` | `"#374259"` |
| **`theme.border`** | `#RRGGBB` | `"#43526c"` |
| **`theme.hover`** | `#RRGGBB` | `"#233041"` |
| **`theme.disabled`** | `#RRGGBB` | `"#657184"` |
| **`theme.danger`** | `#RRGGBB` | `"#ff8495"` |
| **`theme.success`** | `#RRGGBB` | `"#91db9e"` |
| **`theme.warning`** | `#RRGGBB` | `"#ffd99e"` |
| **`layout.enable`** | `bool` | `false` |
| **`layout.height`** | `int` | `30` |
| **`layout.left`** | `module[]` | `["workspaces", "window-title"]` |
| **`layout.center`** | `module[]` | `[]` |
| **`layout.right`** | `module[]` | `["audio", "control-center"]` |
| **`layout.iconOnly`** | `module[]` | `["audio", "network"]` |
| **`modules.launcher.enable`** | `bool` | `false` |
| **`modules.workspaces.enable`** | `bool` | `false` |
| **`modules.window-title.enable`** | `bool` | `false` |
| **`modules.clock.enable`** | `bool` | `false` |
| **`modules.bluetooth.enable`** | `bool` | `false` |
| **`modules.network.enable`** | `bool` | `false` |
| **`modules.audio.enable`** | `bool` | `false` |
| **`modules.brightness.enable`** | `bool` | `false` |
| **`modules.battery.enable`** | `bool` | `false` |
| **`modules.control-center.enable`** | `bool` | `false` |
| **`modules.power.enable`** | `bool` | `false` |
| **`modules.microphone.enable`** | `bool` | `false` |
| **`modules.night-light.enable`** | `bool` | `false` |
| **`modules.lock.enable`** | `bool` | `false` |
| **`modules.nearby.enable`** | `bool` | `false` |
| **`modules.calendar.enable`** | `bool` | `false` |
| **`modules.media.enable`** | `bool` | `false` |
| **`modules.notifications.enable`** | `bool` | `true` |
| **`modules.clipboard.enable`** | `bool` | `true` |
| **`modules.tray.enable`** | `bool` | `true` |
| **`modules.osd.enable`** | `bool` | `true` |
| **`modules.power-profiles.enable`** | `bool` | `true` |
| **`outputs.<name>.modules.osd.enable`** | `bool` | `false` |
| **`outputs.<name>.modules.osd.margin`** | `int` | `24` |
| **`outputs.<name>.modules.osd.position`** | `enum` | `"top-right"` |
| **`outputs.<name>.modules.wallpaper.enable`** | `bool` | `false` |
| **`outputs.<name>.modules.wallpaper.color`** | `#RRGGBB` | `"#172033"` |
| **`outputs.<name>.modules.wallpaper.mode`** | `enum` | `"fit"` |
| **`outputs.<name>.modules.wallpaper.image`** | `path` | `"desktop.png"` |
| **`outputs.<name>.layout.enable`** | `bool` | `false` |
| **`outputs.<name>.layout.height`** | `int` | `30` |
| **`outputs.<name>.layout.left`** | `module[]` | `["workspaces", "window-title"]` |
| **`outputs.<name>.layout.right`** | `module[]` | `["audio", "control-center"]` |
| **`outputs.<name>.layout.center`** | `module[]` | `[]` |
| **`outputs.<name>.layout.iconOnly`** | `module[]` | `["audio", "network"]` |

Use the same module fields under each output. The standard [desktop example](../../examples/declarative/default.toml) lists the defaults. The tables below retain version 1 names, ranges and migration details.

## Version 1 reference

Search for a full key such as `bar.height`, or jump to a table below. Write `bar.height = 30` at the top of the file or `height = 30` inside `[bar]`. Omit keys to keep their defaults. All fields support hot reload of the selected file.

Each example is a single value. `bool` takes `true` or `false`. `int` ranges include both ends. Quote strings, paths, enum values and `#RRGGBB` colors. `string[]` and `module[]` take lists of quoted strings or module IDs. A field name in the default column means the value is inherited. An unset file is needed only when its feature requires it.
[bar](#bar) · [modules](#modules) · [controlCenter](#controlcenter) · [compositor](#compositor) · [services](#services) · [launcher](#launcher) · [notifications](#notifications) · [tray](#tray) · [clipboard](#clipboard) · [osd](#osd) · [wallpaper](#wallpaper) · [outputs](#outputs) · [theme](#theme) · [theme.palette](#themepalette) · [Legacy colors](#legacy-colors) · [Development settings](#development-settings)

For example, these [Nix settings](../integration/nix.md) and TOML settings give the same layout and colors. Replace `DP-1` with your monitor name.

```toml
layout.right = ["audio", "control-center"]
modules.osd.enable = true
modules.osd.output = "all"
outputs."DP-1".layout.height = 30
outputs."DP-1".modules.osd.position = "top-right"
theme.palette.accent = "#83e8ca"
```

```nix
programs.ses.settings = {
  layout.right = [ "audio" "control-center" ];
  modules.osd.enable = true;
  modules.osd.output = "all";
  outputs."DP-1".layout.height = 30;
  outputs."DP-1".modules.osd.position = "top-right";
  theme.palette.accent = "#83e8ca";
};
```

## bar

Each ID can appear only once across `left`, `center` and `right`. The separate `iconOnly` list accepts `network`, `audio`, `brightness`, `battery` without duplicates. A disabled module stays hidden.

| TOML path | Type | Default | Example | When to use it |
|---|---|---|---|---|
| `bar.enable` | `bool` | `true` | `false` | Show the top bar. Panels, wallpaper and on-screen indicators work without it. |
| `bar.height` | `int` | `26` | `30` | 20–64 logical pixels. Set the height and reserved top space on an enabled bar. Text size stays fixed. |
| `bar.left` | `module[]` | `["launcher", "workspaces", "window-title"]` | `["workspaces", "window-title"]` | Order `launcher`, `workspaces` and `window-title` on the left. The title takes the remaining width. |
| `bar.center` | `module[]` | `["clock"]` | `[]` | Use `["clock"]` for local time or `[]` to leave the center empty. |
| `bar.right` | `module[]` | `["bluetooth", "network", "audio", "brightness", "battery", "control-center", "power"]` | `["audio", "control-center"]` | Order `control-center` and any IDs listed under [controlCenter](#controlcenter). Items may fold into the panel on a narrow bar. |
| `bar.iconOnly` | `module[]` | `[]` | `["audio", "network"]` | Hide percentage labels for the selected indicators. Keep their icons, tooltips and actions. |

## modules

A switch controls the feature everywhere. To hide just a button, change the [bar layout](../modules/bar.md). See [panels and topics](../modules/README.md) for the commands each module accepts.

| TOML path | Type | Default | Example | When to use it |
|---|---|---|---|---|
| `modules.launcher` | `bool` | `true` | `false` | Search XDG applications and desktop actions. See `launcher.terminal` and `launcher.history`. |
| `modules.workspaces` | `bool` | `true` | `false` | Show workspace indicators on the left. Switching requires compositor support and write access. |
| `modules.window-title` | `bool` | `true` | `false` | Show the focused title in the space left on each bar when the adapter supplies it. |
| `modules.clock` | `bool` | `true` | `false` | Show local `HH:MM` in `bar.center`. The hub opens if calendar, media or notifications are available. |
| `modules.bluetooth` | `bool` | `true` | `false` | Show BlueZ radios and devices. New pairing may need `services.bluetoothAgent` or an external agent. |
| `modules.network` | `bool` | `true` | `false` | Show NetworkManager Wi-Fi status and networks. See `services.networkAgent` for authentication. |
| `modules.audio` | `bool` | `true` | `false` | Show PulseAudio-compatible outputs and application streams. `services.volumeLimit` caps requests. |
| `modules.brightness` | `bool` | `true` | `false` | Read the system backlight and adjust it through logind. The icon dims without a device. Minimum write is 5%. |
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
| `modules.tray` | `bool` | `false` | `true` | Host StatusNotifier items. Place `tray` in `bar.right` or collect it in the control center. |
| `modules.osd` | `bool` | `false` | `true` | Show overlays for changes in enabled audio, microphone or brightness sources. Initial readings stay silent. |
| `modules.wallpaper` | `bool` | `false` | `true` | Draw an independent background layer on outputs allowed by `wallpaper.enable`. Avoid competing providers. |
| `modules.power-profiles` | `bool` | `false` | `true` | Select modes from the power profiles service. Choices can also appear in the battery panel. |

## controlCenter

With `modules.control-center` enabled, each available entry appears at most once in the panel. The three lists accept the same IDs. Everyday controls appear in this order unless reordered or pinned. `bluetooth`, `network`, `audio`, `brightness`, `battery`, `power`, `microphone`, `display`, `keyboard`, `lock`, `tray`, `clipboard`. The default pins also include `night-light`, available only in [development sessions](../development/testing.md).

To keep the microphone out of the control center, set both `pinned = ["display", "keyboard", "lock"]` and `exclude = ["microphone"]` under `[controlCenter]`. A pinned ID cannot also be excluded, and removing a pin alone still allows automatic collection.

| TOML path | Type | Default | Example | When to use it |
|---|---|---|---|---|
| `controlCenter.autoCollect` | `bool` | `true` | `false` | Collect eligible entries absent from the visible bar on each output. Disable for pinned entries only. |
| `controlCenter.pinned` | `module[]` | `["microphone", "night-light", "display", "keyboard", "lock"]` | `["microphone", "lock"]` | Keep available entries in this order even with automatic collection off. A visible tray stays on the bar. |
| `controlCenter.exclude` | `module[]` | `[]` | `["network"]` | Omit these IDs from collection. Overlap with `pinned` rejects the file. Bar placement is independent. |
| `controlCenter.order` | `module[]` | `[]` | `["network", "audio"]` | Prioritize these IDs during automatic collection. Unlisted IDs follow in the order above. |

## compositor

Monitor placement, scale and shortcuts stay in your [compositor configuration](../integration/compositors.md).

| TOML path | Type | Default | Example | When to use it |
|---|---|---|---|---|
| `compositor.adapter` | `enum` | `"auto"` | `"wayland"` | `auto`, `niri`, `wayland`. Choose where SES reads workspaces, titles and focus. `auto` tries an existing absolute `NIRI_SOCKET`, then generic Wayland. Explicit `niri` retries an absolute path. Without one it uses Wayland. |

## services

Read-only mode takes priority over agent settings. Keep passwords, tokens and PINs out of the file.

| TOML path | Type | Default | Example | When to use it |
|---|---|---|---|---|
| `services.readOnly` | `bool` | `false` | `true` | Block device and session actions, workspace changes, app launches, agents, notifications, tray hosting and clipboard capture. `--read-only` takes precedence across reloads. |
| `services.externalAgents` | `bool` | `false` | `true` | Allow Wi-Fi and Bluetooth operations that rely on an existing authentication agent. SES does not start one for you. |
| `services.networkAgent` | `bool` | `false` | `true` | Allow a temporary NetworkManager credentials prompt for the selected network while its panel is open. |
| `services.bluetoothAgent` | `bool` | `false` | `true` | Allow temporary BlueZ prompts during pairing and service approval. SES does not request the default agent role. |
| `services.volumeLimit` | `int` | `100` | `85` | 1–100%. Cap volume requests from SES, including application streams. Other clients can still change the level. |

## launcher

These settings apply the next time you open the [launcher](../modules/launcher.md) with `modules.launcher` enabled.

| TOML path | Type | Default | Example | When to use it |
|---|---|---|---|---|
| `launcher.terminal` | `string[]` | `[]` | `["foot", "--"]` | Prefix for `Terminal=true` entries. `[]` probes installed terminals. Supply up to 32 arguments of at most 4096 bytes each, without control characters. Start with a program name or absolute executable path without `=`. |
| `launcher.history` | `bool` | `true` | `false` | Rank launches using up to 512 desktop IDs, counts and relative order in `$XDG_STATE_HOME/ses/launcher.json`. Disabling leaves the old file intact. |

## notifications

Enable `modules.notifications` outside read-only mode. Turning off popups keeps the [notification service](../modules/notifications.md) running.

| TOML path | Type | Default | Example | When to use it |
|---|---|---|---|---|
| `notifications.maxVisible` | `int` | `3` | `2` | 1–6 cards. Maximum simultaneous popups. Further messages wait in order. |
| `notifications.historyLimit` | `int` | `50` | `30` | 1–200 entries. Limit active and retained expired notices in memory. The oldest expired entries go first, then the oldest active ones. |
| `notifications.timeoutMs` | `int` | `5000` | `3500` | 500–60000 ms. Default expiry and maximum popup duration. Client expiry wins. Critical and resident notices have no default expiry. |
| `notifications.quiet` | `bool` | `false` | `true` | Start in do-not-disturb mode. Changing this value on reload resets the temporary choice. History still works. |
| `notifications.popups` | `bool` | `true` | `false` | Allow overlays outside quiet mode. Disable to keep history without popups even after leaving quiet mode. |

## tray

Enable `modules.tray` outside read-only mode. An [empty tray](../modules/tray.md) takes no space.

| TOML path | Type | Default | Example | When to use it |
|---|---|---|---|---|
| `tray.maxItems` | `int` | `64` | `6` | 1–64 icons. Cap visible application icons before overflow. Available space may reduce the number further. |

## clipboard

Enable `modules.clipboard` outside read-only mode. Changing the sensitive-content filter clears [clipboard history](../modules/clipboard.md). Sensitive MIME markers always block capture.

| TOML path | Type | Default | Example | When to use it |
|---|---|---|---|---|
| `clipboard.privacy` | `bool` | `false` | `true` | Start paused. F2 in the clipboard panel toggles capture and hides history when pausing. A manual pause survives reloads while enabled. |
| `clipboard.historyLimit` | `int` | `50` | `20` | 1–200 entries. Keep at most this many entries in memory. `maxBytes` can evict older items sooner. |
| `clipboard.maxBytes` | `int` | `16777216` | `4194304` | 65536–67108864 bytes. Budget for stored items and previews. Individual limits are 1 MiB for UTF-8 text and 8 MiB for PNG or JPEG. |
| `clipboard.filterSensitive` | `bool` | `true` | `true` | Filter likely credentials and numbers in text. Sensitive MIME markers always block capture. Pause before copying secrets. |
| `clipboard.shortNumberFilter` | `enum` | `"strict"` | `"otp"` | With `filterSensitive` on, reject standalone numbers of 4–8 digits (`strict`) or 6 or 8 digits (`otp`). `off` disables only this rule. Valid `YYYY-MM-DD` dates are exempt. |

## osd

Requires `modules.osd` and an enabled level source. Hiding the bar does not disable overlays.

| TOML path | Type | Default | Example | When to use it |
|---|---|---|---|---|
| `osd.output` | `string` | `"active"` | `"all"` | Choose `active`, `all` or an exact output name. It cannot be blank or contain control characters. Per-output settings can narrow this selection. |
| `osd.margin` | `int` | `48` | `24` | 0–4096 logical pixels. Inset from the selected edges, clamped to available space. `center` ignores it. |
| `osd.position` | `enum` | `"bottom"` | `"top-right"` | `top-left`, `top`, `top-right`, `center`, `bottom-left`, `bottom`, `bottom-right`. Anchor the indicator within the output. The top bar stays clear. |
| `osd.timeoutMs` | `int` | `1500` | `1200` | 100–10000 ms. Hide the overlay after this interval. A new level or mute change restarts the timer. |

## wallpaper

Requires `modules.wallpaper`. Relative paths start at the selected configuration file's directory.

| TOML path | Type | Default | Example | When to use it |
|---|---|---|---|---|
| `wallpaper.enable` | `bool` | `true` | `false` | Defaults to on. Setting this to `false` excludes screens without an explicit per-monitor override. |
| `wallpaper.color` | `#RRGGBB` | `"#000000"` | `"#172033"` | Fill the background and any space around the image. Use six hex digits without alpha. |
| `wallpaper.mode` | `enum` | `"solid"` | `"fit"` | Use color alone (`solid`), crop to cover (`fill`), show the whole image (`fit`), center original pixels (`center`) or repeat from the top left (`tile`). Non-solid modes require `image` when shown. |
| `wallpaper.image` | `path` | `unset` | `"desktop.png"` | Local PNG or JPEG, 1 byte to 32 MiB. At most 8192 pixels per side and 33,554,432 total pixels. Ignored in `solid` mode. |

## outputs

Replace `<name>` with a nonblank, exact name from `ses stats`, for example `"DP-1"`. A path in the default column means inheritance. Bar visibility, OSD and wallpaper are independent. Arrays replace the entire inherited list.

| TOML path | Type | Default | Example | When to use it |
|---|---|---|---|---|
| `outputs.<name>.osd.enable` | `bool` | `true` | `false` | Exclude this output with `false`. Even `true` requires `modules.osd` and a match with `osd.output`. |
| `outputs.<name>.osd.margin` | `int` | `osd.margin` | `24` | 0–4096 logical pixels. Inset from the selected edges, clamped to available space. `center` ignores it. |
| `outputs.<name>.osd.position` | `enum` | `osd.position` | `"top-right"` | `top-left`, `top`, `top-right`, `center`, `bottom-left`, `bottom`, `bottom-right`. Anchor the indicator within the output. The top bar stays clear. |
| `outputs.<name>.wallpaper.enable` | `bool` | `wallpaper.enable` | `false` | Override `wallpaper.enable` for this monitor only. Requires `modules.wallpaper`. |
| `outputs.<name>.wallpaper.color` | `#RRGGBB` | `wallpaper.color` | `"#172033"` | Fill the background and any space around the image. Use six hex digits without alpha. |
| `outputs.<name>.wallpaper.mode` | `enum` | `wallpaper.mode` | `"fit"` | Use color alone (`solid`), crop to cover (`fill`), show the whole image (`fit`), center original pixels (`center`) or repeat from the top left (`tile`). Non-solid modes require `image` when shown. |
| `outputs.<name>.wallpaper.image` | `path` | `wallpaper.image` | `"desktop.png"` | Local PNG or JPEG, 1 byte to 32 MiB. At most 8192 pixels per side and 33,554,432 total pixels. Ignored in `solid` mode. |
| `outputs.<name>.enable` | `bool` | `bar.enable` | `false` | Show the top bar. Panels, wallpaper and on-screen indicators work without it. |
| `outputs.<name>.height` | `int` | `bar.height` | `30` | 20–64 logical pixels. Set the height and reserved top space on an enabled bar. Text size stays fixed. |
| `outputs.<name>.left` | `module[]` | `bar.left` | `["workspaces", "window-title"]` | Order `launcher`, `workspaces` and `window-title` on the left. The title takes the remaining width. |
| `outputs.<name>.right` | `module[]` | `bar.right` | `["audio", "control-center"]` | Order `control-center` and any IDs listed under [controlCenter](#controlcenter). Items may fold into the panel on a narrow bar. |
| `outputs.<name>.center` | `module[]` | `bar.center` | `[]` | Use `["clock"]` for local time or `[]` to leave the center empty. |
| `outputs.<name>.iconOnly` | `module[]` | `bar.iconOnly` | `["audio", "network"]` | Hide percentage labels for the selected indicators. Keep their icons, tooltips and actions. |

## theme

Font fields take a nonblank family name (≤128 bytes, no slash) or absolute path (≤4096 bytes), without control characters. Environment overrides only apply to the default family names. See [themes and exports](../integration/themes.md).

| TOML path | Type | Default | Example | When to use it |
|---|---|---|---|---|
| `theme.preset` | `string` | `"ses"` | `"tokyo-night"` | `ses`, `material-3`, `catppuccin-latte`, `catppuccin-frappe`, `catppuccin-macchiato`, `catppuccin-mocha`, `tokyo-night`, `tokyo-night-storm`, `tokyo-night-moon`, `tokyo-night-day`. Choose the base colors before applying `theme.palette` and legacy overrides. |
| `theme.font` | `string` | `"JetBrains Mono"` | `"monospace"` | Choose the primary text face. Fontconfig may substitute another family. A usable text face is required. `SES_FONT` can supply the default font file. |
| `theme.cjkFont` | `string` | `"Noto Sans CJK SC"` | `"Source Han Sans SC"` | Supply a CJK fallback. If a family cannot be matched, SES tries Source Han Sans SC. `SES_CJK_FONT` can supply the default font file. |
| `theme.iconFont` | `string` | `"JetBrainsMono Nerd Font"` | `"Symbols Nerd Font"` | Select a font for symbols. Missing glyphs use short labels. `SES_ICON_FONT` can supply the default font file. |
| `theme.mediaCover` | `path` | `unset` | `"cover.png"` | Use a local PNG as fallback artwork with `modules.media` enabled. Up to 4 MiB and 2048 × 2048 pixels. |
| `theme.radius` | `int` | `0` | `0` | 0 logical pixels. Keep square corners. SES rejects any other value. |

## theme.palette

All colors use quoted `#RRGGBB` strings. The table shows the built-in `ses` colors. Other presets supply their own values. SES checks contrast after resolving overrides.

| TOML path | Type | Default | Example | When to use it |
|---|---|---|---|---|
| `theme.palette.background` | `#RRGGBB` | `"#000000"` | `"#0c131c"` | Bar fill. The `ses` preset also uses it for an omitted `surface`. |
| `theme.palette.surface` | `#RRGGBB` | `"#000000"` | `"#111c29"` | Panel and OSD fill. Check text contrast on both fills. |
| `theme.palette.foreground` | `#RRGGBB` | `"#e5e5e5"` | `"#f3f5fa"` | Main text and icons. Contrast against both fills and `hover` must reach 4.5 to 1. |
| `theme.palette.secondary` | `#RRGGBB` | `"#a2a2a2"` | `"#a8b8cc"` | Secondary labels and muted values. Minimum contrast against both fills is 3 to 1. |
| `theme.palette.accent` | `#RRGGBB` | `"#7dcfff"` | `"#83e8ca"` | Selection and active controls. Require 3 to 1 against both fills and 4.5 to 1 against `onAccent`. |
| `theme.palette.onAccent` | `#RRGGBB` | `"#000000"` | `"#0c131c"` | Text and icons on `accent`. Minimum contrast is 4.5 to 1. |
| `theme.palette.track` | `#RRGGBB` | `"#323232"` | `"#374259"` | Unfilled slider and meter segments. In `ses` an omitted `border` follows it. |
| `theme.palette.border` | `#RRGGBB` | `"#323232"` | `"#43526c"` | Panel dividers, including the line between hub sections. |
| `theme.palette.hover` | `#RRGGBB` | `"#161616"` | `"#233041"` | Fill under the pointer. Require 4.5 to 1 against `foreground`. |
| `theme.palette.disabled` | `#RRGGBB` | `"#555555"` | `"#657184"` | Unavailable controls and inactive radio icons. |
| `theme.palette.danger` | `#RRGGBB` | `"#f7768e"` | `"#ff8495"` | Critical notices, destructive actions and low battery. Require 3 to 1 against both fills. |
| `theme.palette.success` | `#RRGGBB` | `"#7dcfff"` | `"#91db9e"` | Checked states. Require 3 to 1 against both fills. Follows `accent` when omitted in `ses`. |
| `theme.palette.warning` | `#RRGGBB` | `"#f7768e"` | `"#ffd99e"` | Urgent workspaces. Require 3 to 1 against both fills. Follows `danger` when omitted in `ses`. |

## Legacy colors

Flat keys under `[theme]` override the corresponding `[theme.palette]` values. The default column identifies that role. For new configurations use the nested form. Remove flat keys after migration.

| TOML path | Type | Default | Example | When to use it |
|---|---|---|---|---|
| `theme.background` | `#RRGGBB` | `theme.palette.background` | `"#0c131c"` | Bar fill. The `ses` preset also uses it for an omitted `surface`. |
| `theme.surface` | `#RRGGBB` | `theme.palette.surface` | `"#111c29"` | Panel and OSD fill. Check text contrast on both fills. |
| `theme.foreground` | `#RRGGBB` | `theme.palette.foreground` | `"#f3f5fa"` | Main text and icons. Contrast against both fills and `hover` must reach 4.5 to 1. |
| `theme.secondary` | `#RRGGBB` | `theme.palette.secondary` | `"#a8b8cc"` | Secondary labels and muted values. Minimum contrast against both fills is 3 to 1. |
| `theme.accent` | `#RRGGBB` | `theme.palette.accent` | `"#83e8ca"` | Selection and active controls. Require 3 to 1 against both fills and 4.5 to 1 against `onAccent`. |
| `theme.onAccent` | `#RRGGBB` | `theme.palette.onAccent` | `"#0c131c"` | Text and icons on `accent`. Minimum contrast is 4.5 to 1. |
| `theme.track` | `#RRGGBB` | `theme.palette.track` | `"#374259"` | Unfilled slider and meter segments. In `ses` an omitted `border` follows it. |
| `theme.border` | `#RRGGBB` | `theme.palette.border` | `"#43526c"` | Panel dividers, including the line between hub sections. |
| `theme.hover` | `#RRGGBB` | `theme.palette.hover` | `"#233041"` | Fill under the pointer. Require 4.5 to 1 against `foreground`. |
| `theme.disabled` | `#RRGGBB` | `theme.palette.disabled` | `"#657184"` | Unavailable controls and inactive radio icons. |
| `theme.danger` | `#RRGGBB` | `theme.palette.danger` | `"#ff8495"` | Critical notices, destructive actions and low battery. Require 3 to 1 against both fills. |
| `theme.success` | `#RRGGBB` | `theme.palette.success` | `"#91db9e"` | Checked states. Require 3 to 1 against both fills. Follows `accent` when omitted in `ses`. |
| `theme.warning` | `#RRGGBB` | `theme.palette.warning` | `"#ffd99e"` | Urgent workspaces. Require 3 to 1 against both fills. Follows `danger` when omitted in `ses`. |

## Development settings

These fields are listed for compatibility. For setup and examples, see the [development guide](../development/testing.md).

| TOML path | Type | Default | Example | When to use it |
|---|---|---|---|---|
| `modules.night-light` | `bool` | `true` | `false` | Available only with development data. Has no effect on the display. |
| `modules.nearby` | `bool` | `true` | `false` | Allow the local list if `extensions.nearby.enable` is also true. No device discovery or transfers. |
| `extensions.nearby.enable` | `bool` | `false` | `true` | Load the local list for `modules.nearby`. Requires `snapshot`. |
| `extensions.nearby.snapshot` | `path` | `unset` | `"nearby.json"` | Read a local JSON snapshot up to 16 KiB, relative to the configuration directory or by absolute path. |

<!-- Generated by scripts/config-reference.py. -->
