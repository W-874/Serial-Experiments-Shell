# Appearance and theme export

[简体中文](themes.zh-CN.md) · [All preset previews and colors](palettes.md) · [Configuration](../configuration/README.md) · [Gallery](../gallery.md) · [CLI](cli.md) · [Nix](nix.md)

The default `ses` theme uses a black bar and panels, light text, blue selection blocks, square corners and segmented meters. All outputs share a palette and fonts. Presets change colors only. The [palette reference](palettes.md) shows every preset on the same scene, with the exact RGB values, contrast ratios and export commands.

## Try a light or dark preset

Set `preset` in the `[theme]` table of your [active file](../configuration/README.md), usually `~/.config/ses/config.toml`. Merge into any existing table. To see the stock colors, remove explicit colors from both `[theme]` and `[theme.palette]`. For example, [daily.toml](../../examples/daily.toml) already sets `background` and `accent`.

```toml
[theme]
preset = "catppuccin-latte"
```

To compare light and dark before changing your desktop, run this with `ses` on your path. Open the PNGs in the directory it prints. Both show simulated data. The blue-gray area outside the bar and hub belongs to the offline preview. The daemon uses a separate [wallpaper configuration](../../examples/daily.toml).

```sh
(
  set -eu
  out=$(mktemp -d)
  for preset in ses catppuccin-latte; do
    ses theme show --preset "$preset" > "$out/$preset.toml"
    ses theme check --config "$out/$preset.toml"
    ses render hub --width 960 --height 352 --config "$out/$preset.toml" --out "$out/$preset.png"
  done
  printf '%s\n' "$out"
)
```

`show` expands the preset into a TOML fragment with every color explicitly set. Copy just the `preset` line if you want to keep inheriting colors. Saving the active file triggers a reload. You can also run `ses reload`. A theme-only change keeps the panel open. If validation fails, the daemon keeps the previous settings. Restore `preset = "ses"` and remove color overrides to get the default palette back.

## Fonts, Chinese text and icons

These are the defaults. Use a family name up to 128 bytes or an absolute font file path up to 4096 bytes. Control characters are invalid. SES does not expand `~` or shell variables. A bad explicit path fails when SES loads that font.

```toml
[theme]
font = "JetBrains Mono"
cjkFont = "Noto Sans CJK SC"
iconFont = "JetBrainsMono Nerd Font"
radius = 0
```

| Setting | How SES resolves it |
|---|---|
| `font` | Fontconfig's `fc-match` can substitute another installed family. At least one usable text face is required. |
| `cjkFont` | SES looks for the named face and then tries `Source Han Sans SC` if the family is missing. Install a font with the Chinese glyphs you need. SES loads selected faces only. |
| `iconFont` | A missing icon family or glyph falls back to short text labels. `--no-icons` on `render` or `daemon` forces those labels for built-in symbols. |
| `radius` | Only `0` is valid. The bar and panels have square corners. |

For the three default family names, an existing file named by `SES_FONT`, `SES_CJK_FONT` or `SES_ICON_FONT` takes precedence over `fc-match`. Check the actual family returned below. A substitute may look similar but lack the requested characters. Run the example from the checkout and compare the [Chinese configuration](../../examples/configs/zh-CN.toml) with and without icon glyphs.

```sh
(
  set -eu
  for family in 'JetBrains Mono' 'Noto Sans CJK SC' 'JetBrainsMono Nerd Font'; do
    fc-match -f '%{family}\n' "$family"
  done
  out=$(mktemp -d)
  ses render network-focus --config examples/configs/zh-CN.toml --out "$out/icons.png"
  ses render network-focus --config examples/configs/zh-CN.toml --no-icons --out "$out/labels.png"
  printf '%s\n' "$out"
)
```

If newly installed fonts still show boxes, change the family or path, or restart SES. Reloading with unchanged font settings reuses the [font database](../../src/render/text.rs). Input methods are configured separately from display fonts. See [troubleshooting](../getting-started/troubleshooting.md).

Launcher and tray artwork have a separate [icon lookup](../../src/icons/theme.rs). For theme names, SES reads `gtk-icon-theme-name` from `gtk-4.0/settings.ini` and then `gtk-3.0/settings.ini` under the user configuration directory. It defaults to Adwaita and checks inherited themes and hicolor. Changing `iconFont` will not replace application artwork.

## Sizes, spacing and multiple displays

Dimensions below are logical pixels. Change the output scale in your [compositor](compositors.md) to enlarge text and controls together. SES has no font size, DPI, padding, border width or opacity setting. A taller bar adds room around the same glyphs. Colors are opaque `#RRGGBB` values. Alpha channels, blur and rounded corners are unavailable.

| Area | Layout and appearance |
|---|---|
| Top bar | Height defaults to 26 and accepts 20–64. The launcher occupies 37, each workspace 32 and the centered clock up to 64. The title uses leftover space on the left. Title and clock text are 13 and 14 respectively. |
| Status and tray | A single status icon gets 35. An indicator with a percentage combines a 15-pixel icon, a gap of 5 and 12-pixel text. One to three digits take 50, 58 or 66 in total. Tray cells use 28 with up to 8 extra at each boundary. |
| Control center and device panels | Most panels are at most 360 wide. Standard rows are 43 high, with 14-pixel labels, 12-pixel details, 16-pixel headings and 18-pixel side insets for dividers. Separators are one pixel thick. |
| Audio, microphone, brightness and OSD | Level meters use 6-pixel segments separated by 2 pixels. Muted audio shows an empty meter. The OSD is at most 300 × 58. Its margin, position and output have [separate settings](../../examples/configs/displays.toml). |
| Hub, media and calendar | Media or notifications sit beside the calendar at widths of 720 or more. They stack below that width. Today uses the selection colors. Media shows 72 × 72 artwork when its column is at least 320 wide. |
| Launcher, desktop actions and clipboard | Results use 50-pixel rows. The 15-pixel search text has an accent caret and preedit underline. Clipboard privacy highlights the lock. |
| Notifications and session menu | Popups use up to 360 pixels in width. Urgency changes the bell and summary colors. Unavailable session actions are dimmed. The shutdown icon uses `danger`. |

For media without player artwork, `theme.mediaCover` accepts a local PNG up to 4 MiB and 2048 × 2048, relative to the configuration directory or absolute. With no image, the player shows an album symbol when space permits.

Each output inherits `[bar]` and can replace individual settings. Use names from `ses stats`. For a narrow laptop screen, hide selected percentages with `iconOnly`. The buttons still work. On a wider display, use an empty list to restore the values. The [layout](../../src/layout.rs) can still fold tray items, suppress values and drop buttons if space runs out.

```toml
[bar]
height = 30
iconOnly = ["audio", "network", "brightness", "battery"]

[outputs."DP-1"]
height = 26
iconOnly = []
```

With `wp_fractional_scale_manager_v1` and `wp_viewporter`, SES uses each surface's preferred scale in units of 1/120. Otherwise it uses the integer output scale. The [HiDPI example](../../examples/configs/hidpi.toml) sets the bar on `eDP-1` to 32. At 1.25× it occupies 40 physical pixels. This offline preview should measure 1200 × 440.

```sh
(
  set -eu
  out=$(mktemp -d)
  ses render hub --config examples/configs/hidpi.toml --output eDP-1 \
    --width 960 --height 352 --scale 1.25 --out "$out/hidpi.png"
  printf '%s\n' "$out/hidpi.png"
)
```

## Customize the palette

SES starts with the preset, applies `[theme.palette]`, then applies colors written directly under `[theme]`. The final accent here is `#7dcfff`. Keep fonts, `mediaCover`, `radius` and `preset` directly under `[theme]`. See [palette.toml](../../examples/configs/palette.toml) for a custom palette using one layer of overrides.

```toml
[theme]
preset = "catppuccin-mocha"
accent = "#7dcfff"

[theme.palette]
accent = "#89b4fa"
surface = "#181825"
```

| Color roles | What to look for |
|---|---|
| `background`, `surface` | Bar background and panel, popup and OSD backgrounds respectively |
| `foreground`, `secondary` | Main text, then details, weekend dates, muted volume and low-priority notifications |
| `accent`, `onAccent` | Selection fill and the text or symbols on it, including keyboard focus and the active workspace. Enabled Bluetooth and a battery on AC also use `accent`. |
| `track`, `border`, `hover` | Unfilled meters and progress bars, separators and pointer hover fill respectively |
| `disabled` | Unavailable controls and radios switched off. An off radio can still have an enable action. |
| `danger` | Critical notifications, destructive actions and low battery on battery power. The bar uses the reported low flag or, if missing, 20% and below. |
| `success`, `warning` | Check marks on selected device rows and urgent inactive workspaces respectively |

For `ses` only, omitted `surface`, `border`, `success` and `warning` follow the resolved `background`, `track`, `accent` and `danger` respectively. Other presets keep their original values for omitted roles.

### Check contrast

[Validation](../../src/config/theme.rs) checks the final colors after merging. It uses relative luminance in linear sRGB. Start with a light preset for a light background so that text and selection colors change together.

| Each of these colors | Against each of these colors | Minimum |
|---|---|---|
| `foreground` | `background`, `surface`, `hover` | 4.5∶1 |
| `onAccent` | `accent` | 4.5∶1 |
| `secondary`, `accent`, `danger`, `success`, `warning` | `background`, `surface` | 3∶1 |

Run these from the checkout. Replace the example path with your file when ready.

```sh
ses theme check --config examples/configs/palette.toml
ses theme show --config examples/configs/palette.toml
ses check-config --config examples/configs/palette.toml
```

The first command prints `OK ses` for this example. The second shows the final accent `#83e8ca`. On failure, `theme check` hides configuration details. Use `check-config` locally to identify the failing pair or malformed field and check enabled assets. Use `render` to exercise font loading. Also inspect unfilled tracks, disabled controls and hover states visually. The validator checks only the pairs above.

## Export JSON and CSS

`ses theme` runs offline and never connects to the daemon. For `show`, `check` and `export`, choose `--preset NAME` or `--config FILE`. Omitting both always selects `ses`, even with another active configuration. A config must resolve to a regular UTF-8 file of at most 1 MiB. Static validation covers the whole TOML without opening fonts, images or extension snapshots.

```sh
ses theme list
ses theme export --preset tokyo-night-moon
ses theme export --config examples/configs/palette.toml --format json
ses theme export --preset material-3 --format css
ses theme licenses
```

The default JSON is one line with `v` set to `1`, the base `preset` and a `colors` object. Read `colors.accent` for the effective accent, including overrides. CSS declares variables on `:root`. After loading it in a web page, use `background: var(--ses-accent)` and `color: var(--ses-on-accent)` together. Both formats use lowercase hex digits and omit fonts and paths.

## Write a template

Save literal text in the destination program's syntax. Use a color role such as `{{accent}}` for `#7dcfff`, or `{{accent.hex}}` for `7dcfff` without the hash in the default palette. This example prints a complete rule for text selection.

```sh
(
  set -eu
  out=$(mktemp -d)
  cat > "$out/selection.css.tmpl" <<'EOF'
::selection {
  background: {{ accent }};
  color: {{ onAccent }};
}
EOF
  ses theme export --preset ses --template "$out/selection.css.tmpl"
)
```

The result uses blue `#7dcfff` behind black `#000000`. The [template reader](../../src/theme.rs) accepts regular UTF-8 files up to 64 KiB. Keys are case-sensitive and allow surrounding whitespace. Unknown keys, nested tokens and unclosed tokens fail. SES makes one substitution pass with no evaluation, escaping, environment expansion or includes. Only use trusted templates because the destination application interprets the literal text. Choose `--template` separately from JSON or CSS output.

## Share colors with applications

If migrating from [DMS with Matugen](https://duxlabs.dev/docs/dms/application-themes), you may have application files that regenerate on wallpaper or theme changes. Keep those files separate. SES uses static colors, never samples wallpaper and writes exports to standard output. After changing colors, regenerate your fragments and reload the receiving applications. The terminal templates cover text, background, cursor and selection, leaving the numbered ANSI colors alone.

From the repository root, write all six fragments to a fresh directory. Check the files before importing them. Redirecting directly to a working configuration can truncate it even when export fails.

```sh
(
  set -eu
  out=$(mktemp -d)
  for file in examples/themes/*.tmpl; do
    name=$(basename "$file" .tmpl)
    ses theme export --config examples/configs/palette.toml --template "$file" > "$out/$name"
  done
  printf '%s\n' "$out"
)
```

| Fragment | How to use it |
|---|---|
| [alacritty.toml](../../examples/themes/alacritty.toml.tmpl) | Save as `ses.toml` beside [alacritty.toml](https://alacritty.org/config-alacritty.html). Set `import = ["ses.toml"]` under `[general]` or append `"ses.toml"` to the existing array. The main file overrides imports. |
| [foot.ini](../../examples/themes/foot.ini.tmpl) | Save as `~/.config/foot/ses.ini`. Add `include=~/.config/foot/ses.ini` under `[main]` in [foot.ini](https://man.archlinux.org/man/foot.ini.5.en). Both `[colors-dark]` and `[colors-light]` use your chosen palette. |
| [kitty.conf](../../examples/themes/kitty.conf.tmpl) | Save as `ses.conf` beside [kitty.conf](https://sw.kovidgoyal.net/kitty/conf/). Add `include ses.conf`. Reload with Ctrl+Shift+F5 and select text to check both colors. |
| [fuzzel.ini](../../examples/themes/fuzzel.ini.tmpl) | Save as `~/.config/fuzzel/ses.ini` and add `include=~/.config/fuzzel/ses.ini` under `[main]` in [fuzzel.ini](https://man.archlinux.org/man/fuzzel.ini.5.en). The template appends `ff` for full opacity. |
| [gtk.css](../../examples/themes/gtk.css.tmpl) | Save as `ses.css` beside [GTK 4’s user stylesheet](https://docs.gtk.org/gtk4/class.CssProvider.html), usually `~/.config/gtk-4.0/gtk.css`. Add `@import url("ses.css");` at the top of `gtk.css`. This styles window backgrounds and selected text on matching widgets. Restart the app to verify. |
| [niri.kdl](../../examples/themes/niri.kdl.tmpl) | With [niri 25.11 or later](https://niri-wm.github.io/niri/Configuration%3A-Include.html), save as `ses-colors.kdl` beside `config.kdl`. Add `include "ses-colors.kdl"` at top level after the layout settings. Enable borders separately. |

To revert, remove the import and reload the application before removing the generated fragment. Maintainers can test every preset and template with six parsers in an isolated home using [test-theme-apps.py](../../scripts/test-theme-apps.py).

```sh
nix build
nix develop .#theme-test -c python3 scripts/test-theme-apps.py --binary result/bin/ses
```

## Home Manager

Import the [Home Manager module](nix.md) and pass your `ses` input through `extraSpecialArgs = { inherit ses; };`. This module generates the foot fragment from the exact TOML built for SES. Add the foot include shown above. The builder must be able to run the selected SES package. Changing the running daemon alone leaves the Nix output unchanged.

```nix
{ config, pkgs, ses, ... }:
{
  programs.ses = {
    enable = true;
    settings.theme.preset = "tokyo-night-moon";
  };
  xdg.configFile."foot/ses.ini".source = ses.lib.exportTheme {
    inherit pkgs;
    package = config.programs.ses.package;
    configFile = config.xdg.configFile."ses/config.toml".source;
    template = "${ses}/examples/themes/foot.ini.tmpl";
  };
}
```

## Sources and role mapping

The [built-in presets](../../src/config/theme/presets.rs) include the project's `ses` palette under [GPL-3.0-or-later](../../LICENSE). The other presets map RGB constants from these upstream tables. Their original [copyright and license notices](../../src/config/theme/NOTICES.txt) are also available through `ses theme licenses`.

- [Material Web v0.192](https://github.com/material-components/material-web/tree/86a9ab8b346eb38c333f1fa81d870ef52587fc12/tokens/versions/v0_192), Apache-2.0. SES maps the static dark palette.
- [Catppuccin 1.8.0](https://github.com/catppuccin/palette/blob/07d02aa110ef9eb7e7427afca5c73ba9cf7f8ebd/palette.json), MIT. Latte uses mauve instead of blue to reach the selection contrast threshold.
- [Tokyo Night](https://github.com/folke/tokyonight.nvim/tree/590951094a8f0b422b17c45788500fd719de86aa/extras/lua), Apache-2.0. Day uses blue6 for text to improve contrast on hover.

| SES | Material 3 | Latte | Frappé, Macchiato, Mocha | Night, Storm, Moon | Day |
|---|---|---|---|---|---|
| `background` | neutral6 | base | base | bg | bg |
| `surface` | neutral12 | base | mantle | bg_popup | bg |
| `foreground` | neutral90 | text | text | fg | blue6 |
| `secondary` | neutral-variant80 | subtext1 | subtext1 | fg_dark | blue5 |
| `accent` | primary80 | mauve | blue | blue | fg |
| `onAccent` | primary20 | base | base | bg | bg |
| `track` | neutral-variant30 | surface0 | surface1 | fg_gutter | bg_visual |
| `border` | neutral-variant30 | surface1 | surface2 | dark3 | dark3 |
| `hover` | neutral22 | mantle | surface0 | bg_highlight | bg_dark |
| `disabled` | neutral50 | overlay0 | overlay0 | comment | comment |
| `danger` | error80 | red | red | red | error |
| `success` | secondary80 | teal | green | green | green1 |
| `warning` | tertiary80 | maroon | yellow | warning | orange |

## Reproduce the previews

Different font files can change pixels even with the same family name. From the repository root, use a release build and the [reference font files](../../scripts/with-test-fonts.sh) to compare all renders in a fresh directory. A successful `diff` prints nothing. The [palette checker](../../scripts/check-palettes.py) compares both reference pages with the compiled presets. Append `--write` to the last command to regenerate the pages after a preset change.

```sh
(
  set -eu
  out=$(mktemp -d)
  bash scripts/with-test-fonts.sh bash scripts/theme-gallery.sh target/release/ses "$out"
  diff -qr assets/screenshots/themes "$out"
)
python3 scripts/check-palettes.py --binary target/release/ses
```
