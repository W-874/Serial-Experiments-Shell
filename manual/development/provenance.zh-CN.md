# 来源、授权与再分发

[English](provenance.md) · [手册首页](../README.zh-CN.md) · [第三方声明](../../THIRD_PARTY_NOTICES.md) · [依赖清单](dependencies.md) · [版本发布](../release.zh-CN.md)

SES 的源码和手册采用 [GPL-3.0-or-later](../../LICENSE)。[工作区](../../Cargo.toml)中的两个包都继承这一许可和 `publish = false`。复制完整源码时，一起保留许可证、[第三方声明](../../THIRD_PARTY_NOTICES.md)和[配色声明](../../src/config/theme/NOTICES.txt)。下表列出了另有授权的内容。

## 源码归档与截图

v0.1.0 源码包包含构建文件、锁文件、示例、测试和手册。可执行文件需要自行构建，依赖包、系统库、字体和图标主题另行提供。[Nix 软件包](../../flake.nix)安装 `bin/ses`，测试环境另外提供桌面工具和参考字体。

[图库](../gallery.zh-CN.md)中的四张 `live-*.png` 来自独立的 Sway 会话，使用实际读数。其他示例还包括隔离的测试应用和离屏预览。单独转载截图时，保留相关图标和标志的署名、许可链接及修改说明。分享前留意壁纸、封面、应用图标和输入法窗口里的私人或第三方内容。

| 内容 | 来源与用途 |
|---|---|
| [兼容性配置](../../example.toml)、[快照](../../fixtures/nearby.json)和[操作消息](../../fixtures/action.json) | 配置复现了[旧版字体设置](../../src/config.rs)和[自动收纳](../../src/layout.rs)的测试场景。快照依据[组件协议](../../crates/components/src/lib.rs)和[面板基准图](../../tests/fixtures/screenshots/panels/nearby.png)编写。操作消息用 JSON 表示[选择第一台设备](../../tests/public_components.rs)时 `Session::select` 的返回值。设备和服务名称仅用作示例标签。 |
| [导出模板](../../examples/themes/) | 六份面向外部应用的 SES 示例，采用 [SES 模板语法](../integration/themes.zh-CN.md)，不含上游主题引擎。 |
| [截图](../gallery.zh-CN.md) | 画面来自隔离的 Sway 会话和离线调色板预览。[日用配置测试](../../scripts/desktop/test_daily.py)自行绘制应用和托盘图标。[测试输入法](../../examples/test-ime.rs)向启动器发送文本。 |
| [视觉测试基准](../../tests/fixtures/screenshots/) | [渲染器](../../src/preview.rs)根据模拟状态绘制面板和六张评审图。[尺寸表](../../tests/fixtures/screenshots/geometry.csv)记录几何测量结果。原始设计 PDF 和参考图不随源码包分发。 |
| [Wayland 测试截图](../../scripts/test-wayland.py) | 测试在隔离的 Sway 和嵌套的 niri 中运行。窗口标题测试显示 foot 终端和脚本输入的文字。[模拟媒体](../../src/backend/mock.rs)使用曲目信息和占位图标。源码包不含录音、封面文件或壁纸图片。 |

## 配色和字体

每套[预设](../../src/config/theme/presets.rs)把原色表中的颜色分配给[界面元素](../integration/palettes.zh-CN.md)。`ses theme licenses` 只显示配色数据涉及的 MIT 和 Apache-2.0 声明。

| 来源 | 条款与映射 |
|---|---|
| [Catppuccin 1.8.0](https://github.com/catppuccin/palette/blob/07d02aa110ef9eb7e7427afca5c73ba9cf7f8ebd/palette.json) | MIT，Copyright (c) 2021 Catppuccin。Latte 用 mauve 提高选中项的对比度。 |
| [Tokyo Night](https://github.com/folke/tokyonight.nvim/tree/590951094a8f0b422b17c45788500fd719de86aa/extras/lua) | Apache-2.0，folke/tokyonight.nvim 及其贡献者，基于 enkia 的 VS Code 主题。Day 正文使用 `blue6`。 |
| [Material Web v0.192](https://github.com/material-components/material-web/tree/86a9ab8b346eb38c333f1fa81d870ef52587fc12/tokens/versions/v0_192) | Apache-2.0，Copyright 2018-2023 Google, Inc. 及 Copyright 2023 Google LLC。SES 采用固定深色方案，成功色为 `secondary80`，警告色为 `tertiary80`。 |

[像素测试](../../scripts/with-test-fonts.sh)通过 SHA-256 校验本地字体文件。基准字体为 [JetBrains Mono 2.304](https://github.com/JetBrains/JetBrainsMono/blob/v2.304/OFL.txt)（Copyright 2020 The JetBrains Mono Project Authors）和 [Noto Sans CJK 2.004](https://github.com/notofonts/noto-cjk/blob/Sans2.004/LICENSE)，均采用 SIL OFL 1.1。图标来自 JetBrainsMono Nerd Font 3.5.0+2.304。另见[基础字体](https://github.com/ryanoasis/nerd-fonts/blob/v3.5.0/src/unpatched-fonts/JetBrainsMono/OFL.txt)、[Nerd Fonts 授权说明](https://github.com/ryanoasis/nerd-fonts/blob/v3.5.0/LICENSE)（Copyright (c) 2014 Ryan L McIntyre）及[字形授权核对表](https://github.com/ryanoasis/nerd-fonts/blob/v3.5.0/license-audit.md)。

## 图标署名

[SES 图标名称](../../src/render/icon.rs)对应 [Nerd Fonts 码位](https://github.com/ryanoasis/nerd-fonts/blob/v3.5.0/glyphnames.json)。SES 调整图标的尺寸、位置和颜色，保留原始轮廓。[截图署名](../../THIRD_PARTY_NOTICES.md)覆盖以下图标组。

| 前缀 | 来源与条款 |
|---|---|
| `md-` | Pictogrammers，[Material Design Icons Font](https://github.com/Templarian/MaterialDesign-Font/blob/d72e30826e6797c1b3a2976e71d0d2f790c1a2eb/LICENSE)。字体采用 Apache-2.0。[上游条款](https://pictogrammers.com/docs/general/license/)不覆盖品牌和标志类别的图标。 |
| `cod-` | Microsoft，[VS Code Codicons 0.0.45](https://github.com/microsoft/vscode-codicons/blob/v0.0.45/LICENSE)，[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)。 |
| `oct-` | [Octicons 18.3.0](https://github.com/primer/octicons/blob/v18.3.0/LICENSE)，MIT，Copyright (c) 2023 GitHub Inc. |
| `fa-` | [Font Awesome Free 6.5.1](https://github.com/FortAwesome/Font-Awesome/blob/6.5.1/LICENSE.txt)，Copyright (c) 2023 Fonticons, Inc.（SVG 和 JavaScript 图标采用 [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)，字体采用 SIL OFL 1.1）。 |
| `linux-` | [Font Logos 1.3.0](https://github.com/lukas-w/font-logos/blob/v1.3.0/LICENSE) 采用 Unlicense。启动器用单色字形显示 [NixOS 标志](https://github.com/NixOS/branding#logo-attribution)，署名 Simon Frankau、Tim Cuthbertson、Daniel Baker、NixOS 项目及其贡献者，采用 [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)。 |

[Material Design Icons 目录](https://github.com/Templarian/MaterialDesign-SVG/blob/v7.0.96/meta.json)列出的相关图标作者包括 Google、Austin Andrews、Simran、Brooke Clifton、Michael Irigoyen 及其他贡献者。蓝牙名称和标志归 [Bluetooth SIG](https://www.bluetooth.com/develop-with-bluetooth/marketing-branding/) 所有。其他商标的权利归各自持有人。署名不表示上游认可或赞助本项目。

## 协议与设计参考

- SES 通过 Wayland、calloop 和 [Smithay Client Toolkit 0.21.1](https://docs.rs/crate/smithay-client-toolkit/0.21.1/source/examples/simple_layer.rs)（MIT，Copyright (c) 2018 Victor Berger）管理图层表面和共享缓冲区。[niri 适配器](../../src/backend/compositor/niri.rs)读取 [niri 26.04 套接字协议](https://docs.rs/niri-ipc/26.4.0/niri_ipc/)中的部分字段。工作区未链接[采用 GPL-3.0-or-later 的 niri-ipc crate](https://github.com/niri-wm/niri/blob/v26.04/Cargo.toml)。
- 网络、蓝牙、凭据请求和音频交互参考了 [Dux Modular Shell 的服务](https://github.com/duxlabs-dev/dux-shell/tree/e8b7204a3f3feca8d4838b1b31e37f91d40c79ce/quickshell/Services)。主题行为参考了[版本 2.1.2](https://github.com/duxlabs-dev/dux-shell/tree/43255a46ea01e9d0de1fe8ce9897c0d71566b2a8)。上游采用 [MIT](https://github.com/duxlabs-dev/dux-shell/blob/v2.1.2/LICENSE)，Copyright (c) 2025 Avenge Media LLC。SES 未打包 DMS 的 Go、QML、模板或素材。

## 确认构建产物包含的内容

[依赖清单](dependencies.md)包含 v0.1.0 [锁文件](../../Cargo.lock)里的全部 178 个外部包版本，包括构建、测试和其他平台使用的包。[生成器](../../scripts/dependencies.py)保留上游的许可证表达式，包括旧式斜杠写法。要对照某一目标平台的常规依赖，在仓库根目录用 Bash 运行下面的命令，需要 Cargo 和 Python 3.11 或更高版本。

```sh
cargo fetch --locked
python3 scripts/dependencies.py | diff -u manual/development/dependencies.md -
cargo tree --locked --offline --target x86_64-unknown-linux-gnu -p ses -e normal -f '{p} {l}'
```

下列包还需要对照源码包或上游提交。

- [`self_cell` 1.3.0](https://github.com/Voultapher/self_cell/blob/v1.3.0/Cargo.toml) 允许选择 `Apache-2.0 OR GPL-2.0-only`。构建 GPLv3 版本时请选用 Apache-2.0。`unicode-ident` 无论选择 MIT 还是 Apache-2.0，均须同时遵守 [Unicode-3.0](https://www.unicode.org/license.txt)。请保留 `arrayref`、`tiny-skia` 和 `tiny-skia-path` 适用的 BSD 声明。
- HarfRust 0.5.2 的 crate 根目录没有许可证正文。对应提交提供了 [MIT 许可证](https://github.com/harfbuzz/harfrust/blob/efdae3142ab76a2f1524d72cff9e3dfdc5afd7ca/LICENSE)（Copyright (c) HarfBuzz developers 及 Copyright (c) 2020 Yevhenii Reizner）。还需检查 HarfBuzz 署名和生成表中的 [Unicode 数据声明](https://www.unicode.org/terms_of_use.html)。
- Windows GNU 的两个导入库包 `winapi-i686-pc-windows-gnu` 和 `winapi-x86_64-pc-windows-gnu` 0.4.0 声明了 `MIT/Apache-2.0`，包根目录没有许可证文件。Linux 构建不使用它们。如需随包分发所有平台的依赖源码，请另行核对 [winapi-rs](https://github.com/retep998/winapi-rs/tree/0.3) 和所附的导入库。

### 链接的库

Cargo 构建可用 `readelf -d target/release/ses` 查看。Nix 构建用 `readelf -d result/bin/ses` 和 `nix path-info -r ./result`。这里核对的 x86-64 GNU/Linux 版本链接了 `libpulse`、`libdbus-1`、`libxkbcommon`、`libgcc_s`、`libm` 和 `libc`，其他版本可能不同。

- [libxkbcommon 1.13.2](https://github.com/xkbcommon/libxkbcommon/blob/xkbcommon-1.13.2/LICENSE) 按文件列出授权，包括 MIT 和 HPND 的不同版本。
- [D-Bus 1.16.4](https://dbus.freedesktop.org/releases/dbus/dbus-1.16.4.tar.xz) 的 `COPYING` 说明了 AFL-2.1 与 GPL-2.0-or-later 的选择及个别工具的例外。[PulseAudio 17.0](https://raw.githubusercontent.com/pulseaudio/pulseaudio/v17.0/LICENSE) 区分采用 LGPL 的客户端库和可选服务端组件，还说明了 D-Bus 的许可证选择可能对客户端产生的影响。

如果还分发运行库，请核对 `libc` 和 `libm` 所属版本的 [glibc 附加声明](https://github.com/bminor/glibc/blob/master/LICENSES)，并检查 `libgcc_s` 所用文件适用的 [GCC 运行库例外条款](https://github.com/gcc-mirror/gcc/blob/releases/gcc-16.2.0/COPYING.RUNTIME)。[Rust 的版权说明](https://github.com/rust-lang/rust/blob/1.99.1/COPYRIGHT)列出了标准库的专用清单 `COPYRIGHT-library.html`。

分发二进制时，按实际交付的文件记录所选许可证，附上所需的许可正文和声明，并按 [GPLv3 第 6 节](../../LICENSE)提供相应源码。
