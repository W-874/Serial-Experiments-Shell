# DMS 主题系统核对

参照本机安装的 Dux Modular Shell 2.1.2（原 DankMaterialShell），对应上游标签 [v2.1.2，提交 43255a46](https://github.com/duxlabs-dev/dux-shell/tree/43255a46ea01e9d0de1fe8ce9897c0d71566b2a8)。上游 [MIT 许可证](https://github.com/duxlabs-dev/dux-shell/blob/v2.1.2/LICENSE) 标注 Copyright (c) 2025 Avenge Media LLC。本次只核对行为，未复制 DMS 程序、QML 或模板。

## 源码与本机证据

本机 Nix 包 `dux-shell-2.1.2` 的 `bin/dms` 是启动包装器。只读检查包内的 `bin/.dms-wrapped` 能找到 `Common/Theme.qml`、`resolveCustomTheme`、`dms-colors.json`、Kitty 和 niri 模板配置、foot 的 `dank16term` 占位符。上游 [core/internal/shellembed/embed_withshell.go](https://github.com/duxlabs-dev/dux-shell/blob/v2.1.2/core/internal/shellembed/embed_withshell.go) 解释了 QML 资源如何嵌入。以下行为由对应版本的源码和文档核实，没有启动本机生成器、读取用户缓存或改写任何外部应用配置。

| 环节 | 核实结果 |
|---|---|
| 语义角色 | [quickshell/Common/Theme.qml](https://github.com/duxlabs-dev/dux-shell/blob/v2.1.2/quickshell/Common/Theme.qml#L354-L409) 提供强调色、容器、前景与表面等角色。[resolveCustomTheme](https://github.com/duxlabs-dev/dux-shell/blob/v2.1.2/quickshell/Common/Theme.qml#L1515-L1596) 按明暗模式、变体和强调色合成用户主题。详见 [2.1 自定义主题说明](https://duxlabs.dev/docs/2.1/dms/custom-themes/)。 |
| 壁纸与预设 | [Theme.qml](https://github.com/duxlabs-dev/dux-shell/blob/v2.1.2/quickshell/Common/Theme.qml#L52-L63) 选择壁纸来源屏和图片帧。[生成入口](https://github.com/duxlabs-dev/dux-shell/blob/v2.1.2/quickshell/Common/Theme.qml#L1977-L2069) 同时支持固定主题和动态输入。[core/internal/matugen/matugen.go](https://github.com/duxlabs-dev/dux-shell/blob/v2.1.2/core/internal/matugen/matugen.go#L351-L511) 区分固定色表、种子色和壁纸取色，另派生终端色。 |
| 终端与模板 | [core/internal/dank16/dank16.go](https://github.com/duxlabs-dev/dux-shell/blob/v2.1.2/core/internal/dank16/dank16.go#L291-L347) 有对比度调整。[foot 模板](https://github.com/duxlabs-dev/dux-shell/blob/v2.1.2/quickshell/matugen/templates/foot.ini) 同时使用语义色及终端色。[Kitty](https://github.com/duxlabs-dev/dux-shell/blob/v2.1.2/quickshell/matugen/configs/kitty.toml) 和 [niri](https://github.com/duxlabs-dev/dux-shell/blob/v2.1.2/quickshell/matugen/configs/niri.toml) 的配置指定输入模板与输出文件。由 [Go 端](https://github.com/duxlabs-dev/dux-shell/blob/v2.1.2/core/internal/matugen/matugen.go#L642-L744) 组合配置并调用 Matugen。 |
| 更新顺序 | [queue.go](https://github.com/duxlabs-dev/dux-shell/blob/v2.1.2/core/internal/matugen/queue.go#L44-L77) 用新请求替代未运行的待处理作业。[renderColors](https://github.com/duxlabs-dev/dux-shell/blob/v2.1.2/core/internal/matugen/matugen.go#L564-L595) 比较新旧颜色，先以重命名提交 Shell 色表，再单独执行应用模板。两步可以分别失败。[Theme.qml 的文件观察器](https://github.com/duxlabs-dev/dux-shell/blob/v2.1.2/quickshell/Common/Theme.qml#L2447-L2499) 重读结果。 |
| 外部程序 | [应用主题说明](https://duxlabs.dev/docs/2.1/dms/application-themes) 解释了壁纸、选色和应用开关。[刷新逻辑](https://github.com/duxlabs-dev/dux-shell/blob/v2.1.2/core/internal/matugen/matugen.go#L1462-L1521) 因程序而异，例如 Fcitx5 的 D-Bus 请求和 Kitty 的信号。 |
| Nix | [distro/nix/common.nix](https://github.com/duxlabs-dev/dux-shell/blob/v2.1.2/distro/nix/common.nix) 按开关引入 Matugen。[home.nix](https://github.com/duxlabs-dev/dux-shell/blob/v2.1.2/distro/nix/home.nix#L112-L124) 将用户设置和会话声明为 JSON。[nixos.nix](https://github.com/duxlabs-dev/dux-shell/blob/v2.1.2/distro/nix/nixos.nix#L36-L51) 可管理用户服务和目标。 |

评审中缓存路径的描述有版本差异。此版本的 [stateDir](https://github.com/duxlabs-dev/dux-shell/blob/v2.1.2/quickshell/Common/Theme.qml#L23-L24) 指向通用缓存目录下的 `dms`，因此不能假定所有版本都写入 `~/.cache/DankMaterialShell`。终端专用色还区分 `dank16` 与 `dank16term`。模板的具体语法和功能取决于 Matugen。没有足够依据把它当作任意 Handlebars 模板解析。

## SES 取舍

- 只让 Shell 决定最终语义色和对比度。应用特有的字段、输出格式和引用位置放在独立模板。只读 CLI 与渲染器使用同一套解析规则。
- 静态结果可由同一个 TOML 或 Nix 声明重复生成。数据接口版本化，纯文本默认输出到标准输出。由用户或 Home Manager 决定文件位置、导入方式、更新时间及应用重载策略。SES 不扫描已装应用，不发送刷新信号，不需要常驻生成器或 DMS 运行时。
- 保持壁纸与配色独立。未来可以让外部程序从选定图片生成受限色表，先执行配置检查，再原子替换一份可写的配置或由 Nix 构建。多屏时明确选择种子屏幕和失效回退。静态 Material 3 预设不读取壁纸。
