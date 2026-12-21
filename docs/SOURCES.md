# 来源与许可证记录

本仓库是本地工程交付。SES 的发行条款尚未确定。`publish = false`，没有生成自定义许可证，也没有以标准 GPL 标识项目。下表记录本阶段使用的具体来源、接口与素材。正式分发前需结合最终条款、二进制及文档逐项复核，并保留上游要求的版权、许可证与通知。

## 交接材料

[DESIGN.md 0.2](../DESIGN.md)、[SES-04.pdf](../assets/SES-04.pdf)、附录六张 PNG、[原始配置](../example.toml)和 [fixtures](../fixtures) 由项目提供，保留在初始交接提交 `8ae58ab`。尚无单独确认的再发行授权。使用方式如下。

- 原稿只用于视觉对照。应用不读取原稿中的图片或 PDF。离屏截图的桌面区域填充单色。运行时可使用自己声明的背景和本地封面，播放器也可提供本地图片。安装包不带字体、壁纸、封面和图标素材。
- 离线扩展从配置声明的文件读取快照。[示例 TOML](../examples/nearby.toml) 指向 `nearby.json`，测试核对 `action.json`。原始 TOML 用于兼容性测试和精简布局的条目顺序。测试用输入没有编进发布程序。
- [截图](screenshots)均由 SES 渲染或从一次性测试合成器抓取，无手工覆盖或拼贴参考图。版面对照页由 `ses render review` 拼版。[日用截图](phase2/VALIDATION.md)标注了真实服务、合成数据及来自外部程序的终端装饰和输入法候选窗。

## 参考项目

阅读了 Dux Modular Shell 提交 [e8b7204a](https://github.com/duxlabs-dev/dux-shell/tree/e8b7204a3f3feca8d4838b1b31e37f91d40c79ce)，仓库声明 [MIT，Copyright (c) 2025 Avenge Media LLC](https://github.com/duxlabs-dev/dux-shell/blob/e8b7204a3f3feca8d4838b1b31e37f91d40c79ce/LICENSE)。只参考交互和失败路径，未引入其 QML、Go 源码或素材。

| 阅读路径 | 对本阶段的影响 |
|---|---|
| [quickshell/Services/NetworkService.qml](https://github.com/duxlabs-dev/dux-shell/blob/e8b7204a3f3feca8d4838b1b31e37f91d40c79ce/quickshell/Services/NetworkService.qml) | 可用性、开关和连接状态分离。关闭无线电后仍能从菜单开启 |
| [quickshell/Services/DMSNetworkService.qml](https://github.com/duxlabs-dev/dux-shell/blob/e8b7204a3f3feca8d4838b1b31e37f91d40c79ce/quickshell/Services/DMSNetworkService.qml) | 将凭据请求限制在对应页面的生命周期。模拟页只存输入字符数，退出就清空 |
| [quickshell/Services/BluetoothService.qml](https://github.com/duxlabs-dev/dux-shell/blob/e8b7204a3f3feca8d4838b1b31e37f91d40c79ce/quickshell/Services/BluetoothService.qml) | 区分配对、连接与信任，关闭适配器时拒绝过期操作 |
| [quickshell/Services/AudioService.qml](https://github.com/duxlabs-dev/dux-shell/blob/e8b7204a3f3feca8d4838b1b31e37f91d40c79ce/quickshell/Services/AudioService.qml) | 总音量、应用流、默认输出分开管理，耳机失联时回到内置扬声器 |
| [core/go.mod](https://github.com/duxlabs-dev/dux-shell/blob/e8b7204a3f3feca8d4838b1b31e37f91d40c79ce/core/go.mod) | 了解后端依赖范围。原生服务的实现选择见[架构](phase2/ARCHITECTURE.md) |

## 原生栈与协议

[Cargo.lock](../Cargo.lock) 固定 Rust 依赖。包含构建、测试和条件依赖的[版本及许可证清单](DEPENDENCIES.md)由 `python3 scripts/dependencies.py` 生成。首方代码使用标准公开接口，未复制上游实现。下表列的是关键决策。

| 组件 | 使用点及依据 |
|---|---|
| [Smithay Client Toolkit 0.21.1](https://docs.rs/smithay-client-toolkit/0.21.1/smithay_client_toolkit/) · MIT | 参考 [examples/simple_layer.rs](https://docs.rs/crate/smithay-client-toolkit/0.21.1/source/examples/simple_layer.rs) 的协议生命周期，检查 [src/shm/slot.rs](https://docs.rs/crate/smithay-client-toolkit/0.21.1/source/src/shm/slot.rs) 的缓冲所有权和 64 字节对齐。Copyright (c) 2018 Victor Berger |
| [wayland-client 0.31.15](https://docs.rs/wayland-client/0.31.15/wayland_client/)、[wayland-protocols 0.32.13](https://docs.rs/wayland-protocols/0.32.13/wayland_protocols/) 及 [calloop 0.14.5](https://docs.rs/calloop/0.14.5/calloop/) · MIT | [Layer Shell](https://wayland.app/protocols/wlr-layer-shell-unstable-v1)、[fractional scale](https://wayland.app/protocols/fractional-scale-v1)、[viewporter](https://wayland.app/protocols/viewporter)。测试用 `wayland-protocols-wlr` 在私有会话上提供指针能力 |
| [tiny-skia 0.12.0](https://docs.rs/tiny-skia/0.12.0/tiny_skia/) · BSD-3-Clause | 矩形、像素缓冲、PNG 解码、缩放与编码 |
| [cosmic-text 0.19.0](https://docs.rs/cosmic-text/0.19.0/cosmic_text/) · MIT 或 Apache-2.0 | 字体选择、整形和掩膜。复用其公开的 fontdb 和 Swash 接口 |
| [libxkbcommon 1.13.2](https://github.com/xkbcommon/libxkbcommon/blob/xkbcommon-1.13.2/LICENSE) | 动态链接的键盘映射库。上游按文件列出 MIT、HPND 等授权和历史声明 |
| [niri 26.04 IPC](https://docs.rs/niri-ipc/26.4.0/niri_ipc/) | 依照公开的 [请求](https://docs.rs/niri-ipc/26.4.0/niri_ipc/enum.Request.html)和[事件](https://docs.rs/niri-ipc/26.4.0/niri_ipc/enum.Event.html)格式，在 [compositor.rs](../src/backend/compositor.rs) 用 serde 解析标题和工作区的必要字段。事件流与工作区动作分别建连接 |

M2 与 M3 的运行时代码还使用 [dbus-rs 和 dbus-tokio](https://github.com/diwic/dbus-rs)、[Tokio](https://github.com/tokio-rs/tokio)、[libpulse-binding](https://github.com/jnqnfe/pulse-binding-rust)、[zune-jpeg](https://github.com/etemesi254/zune-image) 和 [zeroize](https://github.com/RustCrypto/utils)。锁定版本及各 Rust 包声明的条款见[清单](DEPENDENCIES.md)。打包时动态链接 libdbus、libpulse 与 libxkbcommon，系统库与分发材料另行核查。

具体接口和实现约束见[服务与代理](phase2/ARCHITECTURE.md)、[通知](phase3/NOTIFICATIONS.md)、[托盘](phase3/TRAY.md)、[桌面项](phase3/LAUNCHER.md)、[数据控制](phase3/CLIPBOARD.md)及[会话管理](phase3/SESSION.md)。行为测试用的 Sway、niri、mpv、PulseAudio、Fcitx5、libnotify 和临时总线均独立于 SES 运行包。

早期验证链接过 `niri-ipc 26.4.0`。该包[继承](https://github.com/niri-wm/niri/blob/v26.04/niri-ipc/Cargo.toml)上游 [GPL-3.0-or-later 声明](https://github.com/niri-wm/niri/blob/v26.04/Cargo.toml)。考虑到 [GPLv3 第 7 和第 10 节](https://github.com/niri-wm/niri/blob/v26.04/LICENSE)与本项目尚待确认的附加条款，交付版删除了该链接依赖，保留由合成器实现的 Unix socket 协议。适配器可以跳过新增字段与无关事件，协议发生不兼容变化时仍需更新测试。没有对未来许可证作兼容性承诺。

## 字体、图标和署名

[flake.lock](../flake.lock) 锁定 nixpkgs `278fc0985ac9e8660f513971a9192699f0b63dd1`。运行包和开发环境都不指定字体包。表中各文件由测试机用户事先安装，供程序通过系统 Fontconfig 或显式文件路径调用。仓库不带字体文件，程序不修改字形，仅作尺寸、颜色和位置调整。[精确对照脚本](../scripts/with-test-fonts.sh)记录像素测试用文件散列，[性能测量元数据](performance/raw/1-bar/meta.json)记录在隔离会话中按字体族解析的结果。

| 文件 | 来源 |
|---|---|
| `JetBrainsMono-Regular.ttf`（像素基线）、`JetBrainsMono-Regular.otf`（本机默认） | JetBrains Mono 2.304，[SIL OFL 1.1](https://github.com/JetBrains/JetBrainsMono/blob/v2.304/OFL.txt)，Copyright 2020 The JetBrains Mono Project Authors |
| `NotoSansCJK-VF.otf.ttc` | Noto Sans CJK 2.004，优先选 SC 字体面，[SIL OFL 1.1](https://github.com/notofonts/noto-cjk/blob/Sans2.004/LICENSE) |
| `JetBrainsMonoNerdFont-Regular.ttf` | JetBrainsMono Nerd Font 3.5.0+2.304，[基础字体 OFL](https://github.com/ryanoasis/nerd-fonts/blob/v3.5.0/src/unpatched-fonts/JetBrainsMono/OFL.txt)、[Nerd Fonts 授权说明](https://github.com/ryanoasis/nerd-fonts/blob/v3.5.0/LICENSE)与[字形组清单](https://github.com/ryanoasis/nerd-fonts/blob/v3.5.0/src/glyphs/README.md)。Nerd Fonts，Ryan L McIntyre 与贡献者 |

根据项目方的图标补充要求，所有默认语义图标都由上述 JetBrainsMono Nerd Font 提供。使用 [v3.5.0 glyphnames.json](https://github.com/ryanoasis/nerd-fonts/blob/v3.5.0/glyphnames.json) 查码，[icon.rs](../src/render/icon.rs) 中列出对应名称。没有导入整份映射表或 SVG 数据。按 Nerd Fonts 该版本公布的[授权核查表](https://github.com/ryanoasis/nerd-fonts/blob/v3.5.0/license-audit.md)及上游条目记录如下。

| 名称前缀 | 作者与原始授权 | 主要用途 |
|---|---|---|
| `md-` | Pictogrammers / [Material Design Icons Font，Apache-2.0](https://github.com/Templarian/MaterialDesign-Font/blob/d72e30826e6797c1b3a2976e71d0d2f790c1a2eb/LICENSE) | 无线、工作区、专辑、播放、状态与电源 |
| `cod-` | Microsoft / [VS Code Codicons 0.0.45，CC BY 4.0](https://github.com/microsoft/vscode-codicons/blob/v0.0.45/LICENSE) | 导航、设置、勾选、音量、麦克风 |
| `oct-` | GitHub, Inc. / [Octicons 18.3.0，MIT](https://github.com/primer/octicons/blob/v18.3.0/LICENSE) | 亮度、夜间、终端、手机 |
| `fa-` | Fonticons, Inc. / [Font Awesome Free 6.5.1](https://github.com/FortAwesome/Font-Awesome/blob/6.5.1/LICENSE.txt)，图标 CC BY 4.0、字体 OFL 1.1 | 电池 |
| `linux-` | [Font Logos 1.3.0，Unlicense](https://github.com/lukas-w/font-logos/blob/v1.3.0/LICENSE) | NixOS 标志，用于目标环境的入口。商标归其各自所有人 |

[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) 图标经 Nerd Fonts 上游整合进字体。SES 以单色渲染，未修改轮廓。来源署名不表示上游认可或赞助本项目。
