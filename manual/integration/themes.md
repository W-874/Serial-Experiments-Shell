# Fonts, colors and theme export

[简体中文](themes.zh-CN.md) · [Manual](../README.md) · [All ten presets](palettes.md) · [Configuration](../configuration/README.md) · [Screenshots](../gallery.md)

All monitors share the same fonts and palette. To switch an existing layout to Catppuccin Latte, copy the `preset` line into your `[theme]` table. A version 2 file with only a theme has no bar. Run `ses config init` for a complete starting layout.

```toml
version = 2
[theme]
preset = "catppuccin-latte"
```

![Catppuccin Latte with the calendar open](../../assets/screenshots/themes/catppuccin-latte.png)

For a darker bar try `"tokyo-night"` or `"catppuccin-mocha"`. Save to apply. If the result looks different from the [previews](palettes.md), look for color overrides under `[theme]` and `[theme.palette]`. Removing `preset` restores the default `ses` base palette.

## Fonts and icons

```toml
version = 2
[theme]
font = "JetBrains Mono"
cjkFont = "Noto Sans CJK SC"
iconFont = "JetBrainsMono Nerd Font"
```

Use installed family names or absolute font file paths. SES needs at least one working text face. For Chinese, install a CJK font with the characters you need. SES also tries Source Han Sans SC. If an icon glyph is missing, the bar can show a short label.

`fc-match 'Noto Sans CJK SC'` shows which file Fontconfig chose. With the default families, [font environment variables](environment.md#fonts) can override the match. Input methods for typing Chinese are configured separately in the [compositor](compositors.md).

Application and tray artwork comes from [icon themes](../../src/icons/theme.rs), independently of `iconFont`. SES looks for `gtk-icon-theme-name` in the user’s `gtk-4.0/settings.ini`, then `gtk-3.0/settings.ini`. It defaults to Adwaita and checks inherited themes and hicolor. For missing player artwork, `theme.mediaCover` accepts a PNG up to 4 MiB and 2048 × 2048, absolute or relative to the configuration file.

## Size and spacing

A taller bar leaves more room around the same text. Use your compositor’s display scale to enlarge everything together. SES keeps square corners. Old files with `theme.radius = 0` still work. Other values are unsupported.

For a narrow screen, keep the buttons and hide their percentages. Here the external monitor restores those values. Replace `DP-1` with a name from `ses stats`.

```toml
version = 2
layout.height = 30
layout.iconOnly = ["audio", "network", "brightness", "battery"]
outputs.DP-1.layout.height = 26
outputs.DP-1.layout.iconOnly = []
layout.right = ["audio", "network", "brightness", "battery"]
```

Sizes below use logical pixels. At 1.25× a 32-pixel bar occupies 40 physical pixels. See [HiDPI settings](../../examples/configs/hidpi.toml) and [scaling requirements](compositors.md#wayland-requirements).

| Area | Layout and appearance |
|---|---|
| Top bar | Height defaults to 26 and accepts 20–64. The launcher occupies 37, each workspace 32 and the centered clock up to 64. The title uses leftover space on the left. Title and clock text are 13 and 14 respectively. |
| Status and tray | A single status icon gets 35. An indicator with a percentage combines a 15-pixel icon, a gap of 5 and 12-pixel text. One to three digits take 50, 58 or 66 in total. Tray cells use 28 with up to 8 extra at each boundary. |
| Control center and device panels | Most panels are at most 360 wide. Standard rows are 43 high, with 14-pixel labels, 12-pixel details, 16-pixel headings and 18-pixel side insets for dividers. Separators are one pixel thick. |
| Audio, microphone, brightness and OSD | Level meters use 6-pixel segments separated by 2 pixels. Muted audio shows an empty meter. The OSD is at most 300 × 58. Its margin, position and output have [separate settings](../../examples/configs/displays.toml). |
| Hub, media and calendar | Media or notifications sit beside the calendar at widths of 720 or more. They stack below that width. Today uses the selection colors. Media shows 72 × 72 artwork when its column is at least 320 wide. |
| Launcher, desktop actions and clipboard | Results use 50-pixel rows. The 15-pixel search text has an accent caret and preedit underline. Clipboard privacy highlights the lock. |
| Notifications and session menu | Popups use up to 360 pixels in width. Urgency changes the bell and summary colors. Unavailable session actions are dimmed. The shutdown icon uses `danger`. |

## Color overrides

Start with a preset and put custom colors under `[theme.palette]`. Legacy colors directly under `[theme]` take precedence. SES warns when you define a role twice or override a different preset with a legacy key. Remove old overrides before switching schemes. See [palette.toml](../../examples/configs/palette.toml).

```toml
version = 2
[theme]
preset = "catppuccin-mocha"

[theme.palette]
accent = "#7dcfff"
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

With `ses`, omitted `surface`, `border`, `success` and `warning` follow the resolved `background`, `track`, `accent` and `danger` respectively. Other presets keep their own colors.

### Contrast

Use six hexadecimal digits after `#`. [SES checks](../../src/config/theme.rs) the relative luminance of the final colors in linear sRGB. For a light background, start with a light preset so the text and selection colors work together.

| Each of these colors | Against each of these colors | Minimum |
|---|---|---|
| `foreground` | `background`, `surface`, `hover` | 4.5∶1 |
| `onAccent` | `accent` | 4.5∶1 |
| `secondary`, `accent`, `danger`, `success`, `warning` | `background`, `surface` | 3∶1 |

`ses check-config` warns about low contrast and keeps your chosen colors. Invalid color values still fail validation. Check disabled controls, empty tracks and hover states by eye too.

## Export a palette

In sh, Bash, zsh or fish, these commands print the preset names, a TOML fragment, a validation result, JSON and CSS respectively. They work with SES stopped.

```sh
ses theme list
ses theme show --preset tokyo-night
ses theme check --preset catppuccin-latte
ses theme export --preset tokyo-night-moon
ses theme export --preset material-3 --format css
```

Use `--config FILE` in place of `--preset NAME` to include your overrides. Without either option the base is always `ses`. Theme commands check the whole TOML (regular UTF-8 file, up to 1 MiB) without opening images or fonts. JSON includes `v` (1), `preset` and `colors`. CSS defines variables on `:root`. Pair `var(--ses-accent)` with `var(--ses-on-accent)`. Both formats omit paths and fonts.

### Write a template

Save the following as `selection.css.tmpl`, then run `ses theme export --template selection.css.tmpl`. The default palette gives you black text on blue.

```css
::selection {
  color: {{onAccent}};
  background: {{accent}};
}
```

`{{accent}}` includes the leading hash, `{{accent.hex}}` omits it. [Template files](../../src/theme.rs) must be regular UTF-8 files up to 64 KiB. Names are case-sensitive and allow surrounding spaces. Unknown, nested and incomplete placeholders fail. SES substitutes once without escaping or evaluating expressions, variables or includes. The receiving program interprets the result. Use trusted templates and omit JSON and CSS flags.

### Share colors with other programs

Save a template linked below, then use a command such as `ses theme export --preset tokyo-night --template foot.ini.tmpl > ses.ini` in a directory where `ses.ini` is a new file. Inspect it before importing. Terminal templates change text, background, cursor and selection colors, leaving numbered ANSI colors alone.

| Fragment | How to use it |
|---|---|
| [alacritty.toml](../../examples/themes/alacritty.toml.tmpl) | Save as `ses.toml` beside [alacritty.toml](https://alacritty.org/config-alacritty.html). Set `import = ["ses.toml"]` under `[general]` or append `"ses.toml"` to the existing array. The main file overrides imports. |
| [foot.ini](../../examples/themes/foot.ini.tmpl) | Save as `~/.config/foot/ses.ini`. Add `include=~/.config/foot/ses.ini` under `[main]` in [foot.ini](https://man.archlinux.org/man/foot.ini.5.en). Both `[colors-dark]` and `[colors-light]` use your chosen palette. |
| [kitty.conf](../../examples/themes/kitty.conf.tmpl) | Save as `ses.conf` beside [kitty.conf](https://sw.kovidgoyal.net/kitty/conf/). Add `include ses.conf`. Reload with Ctrl+Shift+F5 and select text to check both colors. |
| [fuzzel.ini](../../examples/themes/fuzzel.ini.tmpl) | Save as `~/.config/fuzzel/ses.ini` and add `include=~/.config/fuzzel/ses.ini` under `[main]` in [fuzzel.ini](https://man.archlinux.org/man/fuzzel.ini.5.en). The template appends `ff` for full opacity. |
| [gtk.css](../../examples/themes/gtk.css.tmpl) | Save as `ses.css` beside [GTK 4’s user stylesheet](https://docs.gtk.org/gtk4/class.CssProvider.html), usually `~/.config/gtk-4.0/gtk.css`. Add `@import url("ses.css");` at the top of `gtk.css`. This styles window backgrounds and selected text on matching widgets. Restart the app to verify. |
| [niri.kdl](../../examples/themes/niri.kdl.tmpl) | With [niri 25.11 or later](https://niri-wm.github.io/niri/Configuration%3A-Include.html), save as `ses-colors.kdl` beside `config.kdl`. Add `include "ses-colors.kdl"` at top level after the layout settings. Enable borders separately. |

SES exports a static palette. Keep these files separate from automatic generators such as [Matugen in DMS](https://duxlabs.dev/docs/dms/application-themes). Regenerate the fragment after changing colors and reload the other application. To revert, remove the import before deleting the file.

## Home Manager

After importing the [Home Manager module](nix.md), pass the flake input via `extraSpecialArgs = { inherit ses; };`. The following module builds the foot fragment using the same configuration as SES. Add the foot include from the table. The builder must be able to run SES.

```nix
{ config, pkgs, ses, ... }:
{
  programs.ses = {
    enable = true;
    settings.version = 2;
    settings.layout.center = ["clock"];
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

## Sources and color mapping

The project supplies the [`ses` palette](../../src/config/theme/presets.rs) under [GPL-3.0-or-later](../../LICENSE). `ses theme licenses` prints the other [copyright and license notices](../../src/config/theme/NOTICES.txt).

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
