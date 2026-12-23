# Themes and palette export

[简体中文](themes.zh-CN.md) · [CLI](cli.md) · [Nix](nix.md)

The default `ses` preset uses a black background, light text and a blue accent. A preset changes colors only. It keeps the bar height, typography, hit areas and square corners. Palettes are static and do not sample the wallpaper. Preview all ten presets at the end of this page.

## Choosing colors

For a stock palette, set just `preset` in `[theme]`. Remove any explicit colors you want to inherit. For example, [daily.toml](../../examples/daily.toml) already sets `background` and `accent`. To customize individual roles, merge these tables into your config.

```toml
[theme]
preset = "catppuccin-mocha"
accent = "#7dcfff"

[theme.palette]
accent = "#89b4fa"
surface = "#181825"
```

SES starts with the preset, applies `[theme.palette]`, then applies direct `[theme]` colors. The final accent here is `#7dcfff`. Keep `font`, `cjkFont`, `iconFont`, `mediaCover` and `radius` (zero) outside the palette table. Only `#RRGGBB` strings are accepted as colors.

| Role | Use |
|---|---|
| `background`, `surface` | Base and panel backgrounds |
| `foreground`, `secondary` | Primary and secondary text |
| `accent`, `onAccent` | Selected background and its text or icons |
| `track`, `border`, `hover` | Unfilled tracks, separators, hover fill |
| `disabled`, `danger` | Unavailable controls and destructive actions |
| `success`, `warning` | Status colors available to external templates |

For `ses` only, unspecified `surface`, `border`, `success` and `warning` inherit the resolved `background`, `track`, `accent` and `danger` respectively. Other presets keep their original colors for omitted roles.

[Validation](../../src/config/theme.rs) runs after merging. The minimum contrast for `foreground` against `background`, `surface` and `hover` is 4.5∶1. The same minimum applies to `onAccent` against `accent`. Each of `secondary`, `accent`, `danger`, `success` and `warning` must reach 3∶1 against both `background` and `surface`. Unknown fields or presets, malformed colors and insufficient contrast fail validation. Save the active file for automatic reload or call `ses reload`. A failed reload keeps the last valid settings. A palette-only change keeps the current panel open.

## Inspect and export offline

```sh
ses theme list
ses theme show --preset catppuccin-latte
ses theme check --config examples/daily.toml
ses theme export --preset tokyo-night-moon
ses theme export --format css --preset material-3
ses theme licenses
```

`show` emits a TOML fragment with explicit resolved colors. `check` validates the full static configuration and palette. `export` writes one JSON line with `v` set to 1, the chosen `preset` and a `colors` object. CSS output declares variables like `--ses-foreground` and `--ses-on-accent` on `:root`. Hex digits in exports are lowercase. Color exports omit fonts and paths.

Choose either `--preset NAME` or `--config FILE`. Omitting both uses `ses`, even with a different live theme or XDG config. These commands never contact the daemon. Config input must be a UTF-8 regular file up to 1 MiB. Links to store files work. Static checks do not open fonts, images or extension snapshots. Use `ses check-config --config FILE` for asset checks and test font selection with `ses render`.

## Export configuration fragments

Run from the repository root to generate six fragments in a fresh temporary directory. Replace `examples/daily.toml` with the config you use, or replace `--config examples/daily.toml` with `--preset tokyo-night`. The script prints the directory name. Only import files after a successful run. Redirecting straight to a live file can truncate it even if the command fails.

```sh
(
  set -eu
  out=$(mktemp -d)
  echo "$out"
  for file in examples/themes/*.tmpl; do
    name=$(basename "$file" .tmpl)
    ses theme export --config examples/daily.toml --template "$file" > "$out/$name"
  done
)
```

`--template FILE` takes a UTF-8 regular file up to 64 KiB. With the default theme `{{accent}}` becomes `#7dcfff` and `{{accent.hex}}` becomes `7dcfff`. Spaces around a key are allowed. Unknown, nested and unterminated placeholders fail. Substitution runs once, without evaluating scripts, environment variables or file includes. Literal text becomes configuration for the receiving program. Use trusted templates. Do not combine templates with JSON or CSS format options.

| Generated file | How to use it |
|---|---|
| [alacritty.toml](../../examples/themes/alacritty.toml.tmpl) | Put it at `~/.config/alacritty/ses.toml`. Add `import = ["~/.config/alacritty/ses.toml"]` under [general](https://alacritty.org/config-alacritty.html), preserving other imports. |
| [foot.ini](../../examples/themes/foot.ini.tmpl) | Save as `~/.config/foot/ses.ini` and add `include=~/.config/foot/ses.ini` under `[main]` in foot.ini. Both light and dark sections use the selected palette. |
| [kitty.conf](../../examples/themes/kitty.conf.tmpl) | Save beside [kitty.conf](https://sw.kovidgoyal.net/kitty/conf/) as `ses.conf` and add `include ses.conf`. |
| [fuzzel.ini](../../examples/themes/fuzzel.ini.tmpl) | Merge the [colors section](https://man.archlinux.org/man/fuzzel.ini.5.en) or try `fuzzel --config=PATH` with the generated file. Alpha is fixed at `ff`. |
| [gtk.css](../../examples/themes/gtk.css.tmpl) | Save beside GTK 4's gtk.css as `ses.css`. Add `@import url("ses.css");` at the top. Only selected [GTK styles](https://docs.gtk.org/gtk4/css-properties.html) are affected. Apps can override them. |
| [niri.kdl](../../examples/themes/niri.kdl.tmpl) | Save as `ses-colors.kdl` beside the niri config. Add `include "ses-colors.kdl"` after [border settings](https://github.com/niri-wm/niri/wiki/Configuration%3A-Layout). Enable borders separately. |

SES leaves application files and reloads to you. Rerun export after editing colors and reload the receiving application. To check all preset/template combinations with real application parsers in a temporary home, use the optional test environment.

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

[Built-in data](../../src/config/theme/presets.rs) uses RGB constants from the following tables. Full [copyright and license notices](../../src/config/theme/NOTICES.txt) are also available through `ses theme licenses`.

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

## Preset previews

These are offline SES renders of the same information hub with simulated data. Reproduce them with `bash scripts/theme-gallery.sh target/release/ses renders/themes`.

### `ses`

![ses](../../assets/screenshots/themes/ses.png)

### `material-3`

![material-3](../../assets/screenshots/themes/material-3.png)

### `catppuccin-latte`

![catppuccin-latte](../../assets/screenshots/themes/catppuccin-latte.png)

### `catppuccin-frappe`

![catppuccin-frappe](../../assets/screenshots/themes/catppuccin-frappe.png)

### `catppuccin-macchiato`

![catppuccin-macchiato](../../assets/screenshots/themes/catppuccin-macchiato.png)

### `catppuccin-mocha`

![catppuccin-mocha](../../assets/screenshots/themes/catppuccin-mocha.png)

### `tokyo-night`

![tokyo-night](../../assets/screenshots/themes/tokyo-night.png)

### `tokyo-night-storm`

![tokyo-night-storm](../../assets/screenshots/themes/tokyo-night-storm.png)

### `tokyo-night-moon`

![tokyo-night-moon](../../assets/screenshots/themes/tokyo-night-moon.png)

### `tokyo-night-day`

![tokyo-night-day](../../assets/screenshots/themes/tokyo-night-day.png)
