# Third-party notices for Serial Experiments Shell

[Source and asset provenance](manual/development/provenance.md) · [来源与第三方授权](manual/development/provenance.zh-CN.md) · [Cargo inventory](manual/development/dependencies.md)

The [SES license](LICENSE) covers the project's own work. Third-party material
retains its original terms. These notices cover the source distribution,
including images in the manual, the gallery and visual regression tests.
Keep this file and the [palette notices](src/config/theme/NOTICES.txt) together
when redistributing the source tree.

## Palette data

The [SES preset table](src/config/theme/presets.rs) selects RGB values and
assigns them to SES roles. The [full MIT and Apache License 2.0 texts](src/config/theme/NOTICES.txt)
also ship in the executable under `ses theme licenses`. That command covers
palette data only.

| Source | Credit, terms and changes |
|---|---|
| [Catppuccin 1.8.0](https://github.com/catppuccin/palette/blob/07d02aa110ef9eb7e7427afca5c73ba9cf7f8ebd/palette.json) | Copyright (c) 2021 Catppuccin. [MIT](https://github.com/catppuccin/palette/blob/07d02aa110ef9eb7e7427afca5c73ba9cf7f8ebd/LICENSE). SES uses mauve for the Latte accent. |
| [Tokyo Night](https://github.com/folke/tokyonight.nvim/tree/590951094a8f0b422b17c45788500fd719de86aa/extras/lua) | folke/tokyonight.nvim and contributors, based on enkia's VS Code theme. [Apache-2.0](https://github.com/folke/tokyonight.nvim/blob/590951094a8f0b422b17c45788500fd719de86aa/LICENSE). SES uses `blue6` for Day text. |
| [Material Web, Material 3 v0.192](https://github.com/material-components/material-web/tree/86a9ab8b346eb38c333f1fa81d870ef52587fc12/tokens/versions/v0_192) | Copyright 2018-2023 Google, Inc. and Copyright 2023 Google LLC. [Apache-2.0](https://github.com/material-components/material-web/blob/86a9ab8b346eb38c333f1fa81d870ef52587fc12/LICENSE). SES uses a fixed dark palette with `secondary80` for success and `tertiary80` for warning. |

## Screenshot and glyph credits

SES looks up [selected code points](src/render/icon.rs) from
[Nerd Fonts 3.5.0](https://github.com/ryanoasis/nerd-fonts/blob/v3.5.0/glyphnames.json).
Nerd Fonts combines the [upstream sets](https://github.com/ryanoasis/nerd-fonts/blob/v3.5.0/src/glyphs/README.md).
SES scales, positions and colors glyphs for monochrome display without editing
their outlines. These credits apply wherever the symbols appear, including
screenshots reproduced outside the source tree.

| Symbol family | Source and terms |
|---|---|
| `md-` | Pictogrammers, [Material Design Icons Font](https://github.com/Templarian/MaterialDesign-Font/blob/d72e30826e6797c1b3a2976e71d0d2f790c1a2eb/LICENSE). Apache-2.0 for the font. See the [individual icon terms](https://pictogrammers.com/docs/general/license/) and [included Apache-2.0 text](src/config/theme/NOTICES.txt). |
| `cod-` | Microsoft, [VS Code Codicons 0.0.45](https://github.com/microsoft/vscode-codicons/tree/v0.0.45). [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) ([license text](https://github.com/microsoft/vscode-codicons/blob/v0.0.45/LICENSE)). |
| `oct-` | [Octicons 18.3.0](https://github.com/primer/octicons/blob/v18.3.0/LICENSE). Copyright (c) 2023 GitHub Inc. MIT. |
| `fa-` | [Font Awesome Free 6.5.1](https://github.com/FortAwesome/Font-Awesome/blob/6.5.1/LICENSE.txt). Copyright (c) 2023 Fonticons, Inc. [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) for SVG and JavaScript icons, SIL OFL 1.1 for fonts with Reserved Font Name “Font Awesome”. |
| `linux-nixos` | [Font Logos 1.3.0](https://github.com/lukas-w/font-logos/blob/v1.3.0/LICENSE) uses the Unlicense. The NixOS logo has its own attribution below. |

The [Material Design Icons catalog](https://github.com/Templarian/MaterialDesign-SVG/blob/v7.0.96/meta.json)
credits Google, Austin Andrews, Simran, Brooke Clifton, Michael Irigoyen
and contributors for the icons selected by SES. The Bluetooth controls
identify the system radio. The Bluetooth name and logo belong to the
[Bluetooth SIG](https://www.bluetooth.com/develop-with-bluetooth/marketing-branding/).

**NixOS Logo** by Simon Frankau, Tim Cuthbertson and Daniel Baker, with the
[NixOS Project and contributors](https://github.com/NixOS/branding#logo-attribution).
Maintained by the [NixOS Marketing Team](https://nixos.org/community/teams/marketing/).
The [logo](https://github.com/NixOS/branding) is licensed under
[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). The launcher shows
the snowflake as a scaled, single-color font glyph.

Trademarks belong to their respective owners. No affiliation or endorsement is implied.

### Fonts used to render the tests

- [JetBrains Mono 2.304](https://github.com/JetBrains/JetBrainsMono/blob/v2.304/OFL.txt).
  Copyright 2020 The JetBrains Mono Project Authors. SIL OFL 1.1.
- [Noto Sans CJK 2.004](https://github.com/notofonts/noto-cjk/blob/Sans2.004/LICENSE).
  SIL OFL 1.1.
- JetBrainsMono Nerd Font 3.5.0+2.304, Ryan L McIntyre and contributors.
  See the [base font](https://github.com/ryanoasis/nerd-fonts/blob/v3.5.0/src/unpatched-fonts/JetBrainsMono/OFL.txt),
  [Nerd Fonts licensing](https://github.com/ryanoasis/nerd-fonts/blob/v3.5.0/LICENSE)
  and [glyph license audit](https://github.com/ryanoasis/nerd-fonts/blob/v3.5.0/license-audit.md).
  Copyright (c) 2014 Ryan L McIntyre. Nerd Fonts distinguishes MIT source
  files from OFL fonts and separately credited icon sets.

The source archive contains rendered PNGs and the fallback font described below. It includes no icon
theme, third-party wallpaper, album artwork or recordings. The
[window title test](scripts/test-wayland.py) shows a
[foot](https://codeberg.org/dnkl/foot) terminal with test input under niri.
Copyright (c) 2019 Daniel Eklöf. MIT.

## Interfaces and design references

- [Smithay Client Toolkit 0.21.1](https://docs.rs/crate/smithay-client-toolkit/0.21.1/source/examples/simple_layer.rs).
  Copyright (c) 2018 Victor Berger. MIT. SES uses the layer-shell and shared
  memory APIs.
- [Dux Modular Shell](https://github.com/duxlabs-dev/dux-shell/blob/e8b7204a3f3feca8d4838b1b31e37f91d40c79ce/LICENSE)
  and [version 2.1.2](https://github.com/duxlabs-dev/dux-shell/blob/43255a46ea01e9d0de1fe8ce9897c0d71566b2a8/LICENSE).
  Copyright (c) 2025 Avenge Media LLC. MIT. SES consulted service interactions
  and theme behavior. The distribution includes no DMS code, templates or artwork.

## MIT terms

The following permission and warranty terms accompany the MIT copyright
notices above. Each notice applies to its respective work.

```text
Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## Build dependencies

[Cargo.lock](Cargo.lock) and [flake.lock](flake.lock) identify external inputs.
The v0.1.0 source release includes no vendored crates, prebuilt SES binaries
or shared libraries. The [dependency inventory](manual/development/dependencies.md)
lists upstream declarations for all targets. Before distributing a binary or
a Nix closure, check the [packaging guidance](manual/development/provenance.md)
and supply the notices and source required for the components you distribute.

## Authentication components

The authentication clients include the unmodified Regular face from [JetBrains Mono 2.304](https://github.com/JetBrains/JetBrainsMono/tree/v2.304) as a fallback. Copyright 2020 The JetBrains Mono Project Authors. Keep the [SIL Open Font License 1.1](crates/auth-ui/fonts/OFL.txt) with distributions.

The greeter links [greetd_ipc 0.10.3](https://docs.rs/greetd_ipc/0.10.3/) under GPL-3.0-only. SES source remains GPL-3.0-or-later. Distribute the combined greeter executable under GPL version 3.
