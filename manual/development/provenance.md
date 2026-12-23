# Source and asset provenance

**SES has no project license yet.** Both workspace packages inherit `publish = false`.
The owner still needs to confirm rights to the design, examples and fixtures, choose terms
for the code and the documentation, and supply the corresponding license texts and Cargo
metadata. Third-party notices below apply to their respective works.

## What the package contains

The Nix package installs the SES executable. It includes static palette values and
[palette notices](../../src/config/theme/NOTICES.txt), also available via
`ses theme licenses`. It does not install fonts, an icon theme, wallpaper, album art,
the configuration examples or desktop session tools. Locally selected assets and
application icons have their own terms. Review screenshots separately, including
any icons, text, cover art, window decorations or input method UI visible in them.

The project supplied [example.toml](../../example.toml) and the
[fixture data](../../fixtures/nearby.json) for configuration compatibility and offline component
tests. The program does not read reference design images at runtime. Do not assume
that permission to test an asset includes permission to redistribute it.

## Rust and native dependencies

[Cargo.lock](../../Cargo.lock) pins the sources. The [dependency inventory](dependencies.md)
reports the package declarations for every target, including build tools and tests.
Check it from the repository root with Cargo and Python 3.11 or newer.
To update the inventory, save the generator’s output to `manual/development/dependencies.md`.

```sh
cargo fetch --locked
python3 scripts/dependencies.py | diff -u manual/development/dependencies.md -
cargo tree --locked --target x86_64-unknown-linux-gnu -p ses -e normal -f '{p} {l}'
```

Before distributing a build, select and document the applicable alternatives,
collect copyright notices and license texts, and check source files and bundled
data beyond the package metadata. Include the Rust runtime and the libraries in
the actual distribution. Inspect the ELF dynamic section with
`readelf -d target/release/ses` and the Nix closure with `nix path-info -r ./result`.

- The locked `self_cell` offers `Apache-2.0 OR GPL-2.0-only`. The `unicode-ident`
  expression also requires [Unicode-3.0](https://spdx.org/licenses/Unicode-3.0.html)
  whichever of its MIT and Apache options is selected. Preserve BSD notices for
  `tiny-skia` and `tiny-skia-path`.
- The [HarfRust source](https://github.com/harfbuzz/harfrust/tree/efdae3142ab76a2f1524d72cff9e3dfdc5afd7ca)
  needs a separate check. Its 0.5.2 crate lacks a top-level license file. Review
  the [upstream MIT text](https://github.com/harfbuzz/harfrust/blob/efdae3142ab76a2f1524d72cff9e3dfdc5afd7ca/LICENSE)
  (Copyright (c) HarfBuzz developers and Copyright (c) 2020 Yevhenii Reizner),
  HarfBuzz credits and Unicode table terms before packaging.
- [libxkbcommon 1.13.2](https://github.com/xkbcommon/libxkbcommon/blob/xkbcommon-1.13.2/LICENSE)
  has per-file notices, including MIT and HPND variants.
  For [D-Bus 1.16.4](https://dbus.freedesktop.org/releases/dbus/dbus-1.16.4.tar.xz)
  check `COPYING` for the AFL-2.1 or GPL-2.0-or-later choice and file-specific exceptions.
  [PulseAudio 17.0](https://raw.githubusercontent.com/pulseaudio/pulseaudio/v17.0/LICENSE)
  distinguishes the LGPL client library from optional server components and calls
  out the interaction with the D-Bus license choice. Check the linked build and
  distribution method before concluding compatibility. A Nix package's summary
  license field alone cannot establish that.

## Interfaces and design references

- The layer-shell and shared buffer implementation draws on the public APIs of
  [Smithay Client Toolkit](https://docs.rs/crate/smithay-client-toolkit/0.21.1/source/examples/simple_layer.rs)
  (MIT, Copyright (c) 2018 Victor Berger), Wayland and calloop. The
  [niri adapter](../../src/backend/compositor/niri.rs) decodes selected fields of
  the [niri 26.04 socket protocol](https://docs.rs/niri-ipc/26.4.0/niri_ipc/).
  The workspace does not link the [GPL-3.0-or-later niri-ipc crate](https://github.com/niri-wm/niri/blob/v26.04/Cargo.toml).
- [Dux Modular Shell](https://github.com/duxlabs-dev/dux-shell/tree/e8b7204a3f3feca8d4838b1b31e37f91d40c79ce/quickshell/Services)
  informed network, Bluetooth, credential and audio interaction design.
  [Version 2.1.2](https://github.com/duxlabs-dev/dux-shell/tree/43255a46ea01e9d0de1fe8ce9897c0d71566b2a8)
  informed theme behavior. The project records describe behavior review only.
  No DMS Go, QML, templates or assets are bundled.
  [MIT](https://github.com/duxlabs-dev/dux-shell/blob/v2.1.2/LICENSE),
  Copyright (c) 2025 Avenge Media LLC.

## Palette data

The [preset table](../../src/config/theme/presets.rs) maps selected RGB values
to SES roles. The named themes do not load third-party theme engines.

| Source | Terms and adjustments |
|---|---|
| [Catppuccin 1.8.0](https://github.com/catppuccin/palette/blob/07d02aa110ef9eb7e7427afca5c73ba9cf7f8ebd/palette.json) | MIT, Copyright (c) 2021 Catppuccin. Latte uses mauve for selection contrast. |
| [Tokyo Night](https://github.com/folke/tokyonight.nvim/tree/590951094a8f0b422b17c45788500fd719de86aa/extras/lua) | Apache-2.0, folke/tokyonight.nvim and contributors, based on enkia's VS Code theme. Day uses blue6 for text. |
| [Material Web v0.192 tokens](https://github.com/material-components/material-web/tree/86a9ab8b346eb38c333f1fa81d870ef52587fc12/tokens/versions/v0_192) | Apache-2.0, Copyright 2018-2023 Google, Inc. and Copyright 2023 Google LLC. SES uses fixed dark colors, including secondary80 and tertiary80 for success and warning. |

## Fonts and icon credits

The [pixel test script](../../scripts/with-test-fonts.sh) verifies local files by
SHA-256. The reference fonts are [JetBrains Mono 2.304](https://github.com/JetBrains/JetBrainsMono/blob/v2.304/OFL.txt)
(Copyright 2020 The JetBrains Mono Project Authors) and
[Noto Sans CJK 2.004](https://github.com/notofonts/noto-cjk/blob/Sans2.004/LICENSE),
both SIL OFL 1.1. Icon tests use JetBrainsMono Nerd Font 3.5.0+2.304.
See the [base font](https://github.com/ryanoasis/nerd-fonts/blob/v3.5.0/src/unpatched-fonts/JetBrainsMono/OFL.txt),
[Nerd Fonts](https://github.com/ryanoasis/nerd-fonts/blob/v3.5.0/LICENSE) by
Ryan L McIntyre and contributors (Copyright (c) 2014 Ryan L McIntyre) and the [glyph license audit](https://github.com/ryanoasis/nerd-fonts/blob/v3.5.0/license-audit.md).

SES selects [named glyphs](../../src/render/icon.rs) using code points from
[glyphnames.json](https://github.com/ryanoasis/nerd-fonts/blob/v3.5.0/glyphnames.json).
Nerd Fonts combines the upstream glyph sets. SES scales and colors the symbols
without editing outlines. These credits also cover symbols visible in screenshots.

| Prefix | Attribution and terms |
|---|---|
| `md-` | Pictogrammers, [Material Design Icons Font](https://github.com/Templarian/MaterialDesign-Font/blob/d72e30826e6797c1b3a2976e71d0d2f790c1a2eb/LICENSE), Apache-2.0 |
| `cod-` | Microsoft, [VS Code Codicons 0.0.45](https://github.com/microsoft/vscode-codicons/blob/v0.0.45/LICENSE), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) |
| `oct-` | GitHub, Inc., [Octicons 18.3.0](https://github.com/primer/octicons/blob/v18.3.0/LICENSE), MIT |
| `fa-` | Fonticons, Inc., [Font Awesome Free 6.5.1](https://github.com/FortAwesome/Font-Awesome/blob/6.5.1/LICENSE.txt), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) icons and OFL 1.1 fonts |
| `linux-` | [Font Logos 1.3.0](https://github.com/lukas-w/font-logos/blob/v1.3.0/LICENSE), Unlicense. The NixOS logo identifies the launcher. |

Trademarks belong to their respective owners. Credits do not imply endorsement.
