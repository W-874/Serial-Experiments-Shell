# Source and asset provenance

[简体中文](provenance.zh-CN.md) · [Developer guide](README.md) · [Third-party notices](../../THIRD_PARTY_NOTICES.md) · [Cargo inventory](dependencies.md)

SES releases its own source code and documentation under the **GNU General Public License, version 3 or any later version** ([GPL-3.0-or-later](../../LICENSE)). Both [workspace](../../Cargo.toml) packages inherit the license and `publish = false`. Third-party works retain their own terms.

## What travels with the source

The v0.1.0 source archive includes the build definitions, lockfiles, examples, tests and manual. It contains no prebuilt SES executable, vendored crates, system libraries, fonts or icon themes. The [Nix package](../../flake.nix) installs `bin/ses`. The optional test shell provides its own fonts and desktop tools.

When copying the source tree, keep [LICENSE](../../LICENSE), [THIRD_PARTY_NOTICES.md](../../THIRD_PARTY_NOTICES.md) and [the palette notices](../../src/config/theme/NOTICES.txt). If you republish a screenshot separately, include the applicable icon and logo credits, license links and a description of your changes. Check any local wallpaper, cover art, application icons or input method UI before sharing new captures.

| Material | Origin and use |
|---|---|
| [Legacy configuration](../../example.toml), [snapshot](../../fixtures/nearby.json) and [action](../../fixtures/action.json) | The configuration recreates the [font](../../src/config.rs) and [automatic collection](../../src/layout.rs) test cases. The snapshot follows the [component schema](../../crates/components/src/lib.rs) and [panel baseline](../../tests/fixtures/screenshots/panels/nearby.png). The action fixture records the JSON message for the [first device selection](../../tests/public_components.rs) using `Session::select`. Device and service names are sample labels. |
| [Export templates](../../examples/themes/) | Six SES examples for external applications. They use the [SES template syntax](../integration/themes.md) and contain no upstream theme engine. |
| [Gallery](../gallery.md) | Isolated Sway sessions and offline palette previews. The [daily test](../../scripts/desktop/test_daily.py) draws its application and tray icons. A [test input method](../../examples/test-ime.rs) supplies launcher text. |
| [Visual baselines](../../tests/fixtures/screenshots/) | The [renderer](../../src/preview.rs) draws panels and six review pages from simulated state. The [geometry table](../../tests/fixtures/screenshots/geometry.csv) records measurements. The original design PDF and reference images are absent from the archive. |
| [Wayland captures](../../scripts/test-wayland.py) | Tests run on isolated Sway and nested niri. The window-title test shows a foot terminal with scripted input. [Mock media](../../src/backend/mock.rs) uses track labels and a placeholder icon. No recordings, cover files or wallpaper images ship with SES. |

## Palettes, fonts and icons

The [preset table](../../src/config/theme/presets.rs) maps RGB values to SES roles. [Palette previews](../integration/palettes.md) show each result. `ses theme licenses` displays the MIT and Apache-2.0 notices for these colors only.

| Source | Terms and mapping |
|---|---|
| [Catppuccin 1.8.0](https://github.com/catppuccin/palette/blob/07d02aa110ef9eb7e7427afca5c73ba9cf7f8ebd/palette.json) | MIT, Copyright (c) 2021 Catppuccin. Latte uses mauve for selection contrast. |
| [Tokyo Night](https://github.com/folke/tokyonight.nvim/tree/590951094a8f0b422b17c45788500fd719de86aa/extras/lua) | Apache-2.0, folke/tokyonight.nvim and contributors, based on enkia's VS Code theme. Day uses `blue6` for text. |
| [Material Web v0.192](https://github.com/material-components/material-web/tree/86a9ab8b346eb38c333f1fa81d870ef52587fc12/tokens/versions/v0_192) | Apache-2.0, Copyright 2018-2023 Google, Inc. and Copyright 2023 Google LLC. SES uses fixed dark colors, including `secondary80` for success and `tertiary80` for warning. |

[Pixel tests](../../scripts/with-test-fonts.sh) verify the local files by SHA-256. The reference text fonts are [JetBrains Mono 2.304](https://github.com/JetBrains/JetBrainsMono/blob/v2.304/OFL.txt) (Copyright 2020 The JetBrains Mono Project Authors) and [Noto Sans CJK 2.004](https://github.com/notofonts/noto-cjk/blob/Sans2.004/LICENSE), both SIL OFL 1.1. JetBrainsMono Nerd Font 3.5.0+2.304 supplies the icons. See its [base font](https://github.com/ryanoasis/nerd-fonts/blob/v3.5.0/src/unpatched-fonts/JetBrainsMono/OFL.txt), [Nerd Fonts licensing](https://github.com/ryanoasis/nerd-fonts/blob/v3.5.0/LICENSE) (Copyright (c) 2014 Ryan L McIntyre) and [glyph license audit](https://github.com/ryanoasis/nerd-fonts/blob/v3.5.0/license-audit.md).

[SES icon names](../../src/render/icon.rs) refer to [Nerd Fonts code points](https://github.com/ryanoasis/nerd-fonts/blob/v3.5.0/glyphnames.json). SES adjusts size, position and color without modifying outlines. The [screenshot credits](../../THIRD_PARTY_NOTICES.md) cover the following families.

| Prefix | Source and terms |
|---|---|
| `md-` | Pictogrammers, [Material Design Icons Font](https://github.com/Templarian/MaterialDesign-Font/blob/d72e30826e6797c1b3a2976e71d0d2f790c1a2eb/LICENSE). Apache-2.0 for the font. The [upstream terms](https://pictogrammers.com/docs/general/license/) exclude icons in the brand and logo category. |
| `cod-` | Microsoft, [VS Code Codicons 0.0.45](https://github.com/microsoft/vscode-codicons/blob/v0.0.45/LICENSE), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). |
| `oct-` | [Octicons 18.3.0](https://github.com/primer/octicons/blob/v18.3.0/LICENSE), MIT, Copyright (c) 2023 GitHub Inc. |
| `fa-` | [Font Awesome Free 6.5.1](https://github.com/FortAwesome/Font-Awesome/blob/6.5.1/LICENSE.txt), Copyright (c) 2023 Fonticons, Inc. [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) for SVG and JavaScript icons, SIL OFL 1.1 for fonts. |
| `linux-` | [Font Logos 1.3.0](https://github.com/lukas-w/font-logos/blob/v1.3.0/LICENSE), Unlicense. The monochrome launcher glyph depicts the [NixOS Logo](https://github.com/NixOS/branding#logo-attribution) by Simon Frankau, Tim Cuthbertson and Daniel Baker, NixOS Project and contributors, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). |

The [Material Design Icons catalog](https://github.com/Templarian/MaterialDesign-SVG/blob/v7.0.96/meta.json) credits Google, Austin Andrews, Simran, Brooke Clifton, Michael Irigoyen and contributors for the icons used here. The Bluetooth name and logo belong to the [Bluetooth SIG](https://www.bluetooth.com/develop-with-bluetooth/marketing-branding/). Trademarks belong to their respective owners. Credits do not imply endorsement.

## Interfaces and design references

- SES uses Wayland, calloop and [Smithay Client Toolkit 0.21.1](https://docs.rs/crate/smithay-client-toolkit/0.21.1/source/examples/simple_layer.rs) (MIT, Copyright (c) 2018 Victor Berger) for layer surfaces and shared buffers. The [niri adapter](../../src/backend/compositor/niri.rs) reads selected fields of the [niri 26.04 socket protocol](https://docs.rs/niri-ipc/26.4.0/niri_ipc/). The workspace does not link the [GPL-3.0-or-later niri-ipc crate](https://github.com/niri-wm/niri/blob/v26.04/Cargo.toml).
- [Dux Modular Shell services](https://github.com/duxlabs-dev/dux-shell/tree/e8b7204a3f3feca8d4838b1b31e37f91d40c79ce/quickshell/Services) informed network, Bluetooth, credential and audio interactions. [Version 2.1.2](https://github.com/duxlabs-dev/dux-shell/tree/43255a46ea01e9d0de1fe8ce9897c0d71566b2a8) informed theme behavior. [MIT](https://github.com/duxlabs-dev/dux-shell/blob/v2.1.2/LICENSE), Copyright (c) 2025 Avenge Media LLC. SES includes no DMS Go, QML, templates or assets.

## Audit a build for redistribution

From the repository root, use Cargo and Python 3.11 or later. The [inventory generator](../../scripts/dependencies.py) compares Cargo metadata to [Cargo.lock](../../Cargo.lock) across all targets. It preserves upstream license expressions, including older slash notation. The last command narrows the tree to normal dependencies for one Linux target.

```sh
cargo fetch --locked
python3 scripts/dependencies.py | diff -u manual/development/dependencies.md -
cargo tree --locked --offline --target x86_64-unknown-linux-gnu -p ses -e normal -f '{p} {l}'
```

The v0.1.0 lockfile has 178 external package versions, including build, test and target-specific dependencies. A dependency tree alone cannot identify every component shipped in a binary.

- [`self_cell` 1.3.0](https://github.com/Voultapher/self_cell/blob/v1.3.0/Cargo.toml) offers `Apache-2.0 OR GPL-2.0-only`. Use its Apache-2.0 option for a GPLv3 build. `unicode-ident` requires [Unicode-3.0](https://www.unicode.org/license.txt) alongside either MIT or Apache-2.0. Keep applicable BSD notices for `arrayref`, `tiny-skia` and `tiny-skia-path`.
- The HarfRust 0.5.2 crate lacks a top-level license text. Its recorded revision supplies the [MIT license](https://github.com/harfbuzz/harfrust/blob/efdae3142ab76a2f1524d72cff9e3dfdc5afd7ca/LICENSE) (Copyright (c) HarfBuzz developers and Copyright (c) 2020 Yevhenii Reizner). Review HarfBuzz credits and [Unicode data notices](https://www.unicode.org/terms_of_use.html) in its generated tables too.
- The two Windows GNU import-library crates, `winapi-i686-pc-windows-gnu` and `winapi-x86_64-pc-windows-gnu` 0.4.0, declare `MIT/Apache-2.0` without top-level license files. They are outside the Linux build. If vendoring all targets, review [winapi-rs](https://github.com/retep998/winapi-rs/tree/0.3) and the bundled import libraries separately.

For a Cargo release build, check direct dynamic dependencies with `readelf -d target/release/ses`. For a Nix build, inspect `readelf -d result/bin/ses` and the full closure with `nix path-info -r ./result`. The x86-64 GNU/Linux build reviewed here lists `libpulse`, `libdbus-1`, `libxkbcommon`, `libgcc_s`, `libm` and `libc`.

- [libxkbcommon 1.13.2](https://github.com/xkbcommon/libxkbcommon/blob/xkbcommon-1.13.2/LICENSE) has per-file terms, including MIT and HPND variants.
- [D-Bus 1.16.4](https://dbus.freedesktop.org/releases/dbus/dbus-1.16.4.tar.xz) describes the AFL-2.1 or GPL-2.0-or-later choice and exceptions for individual tools in `COPYING`. [PulseAudio 17.0](https://raw.githubusercontent.com/pulseaudio/pulseaudio/v17.0/LICENSE) distinguishes the LGPL client library from optional server components and explains how the D-Bus choice may affect the client.

If you also ship runtime libraries, include the [glibc notices](https://github.com/bminor/glibc/blob/master/LICENSES) for your version of `libc` and `libm`. For `libgcc_s`, check which files carry the [GCC Runtime Library Exception](https://github.com/gcc-mirror/gcc/blob/releases/gcc-16.2.0/COPYING.RUNTIME). The [Rust copyright guide](https://github.com/rust-lang/rust/blob/1.99.1/COPYRIGHT) identifies `COPYRIGHT-library.html` as the inventory for the standard library.

Before shipping a binary, verify the actual build options and files you supply. Record license choices, collect the required texts and notices, and provide the corresponding source as required by [GPLv3 section 6](../../LICENSE). Each distribution needs its own review.
