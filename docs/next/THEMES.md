# 静态主题

默认预设是 `ses`。颜色只影响绘制，顶栏高度、点击范围、字体和直角布局沿用 [SES 04 契约](../../DESIGN.md)。主题不读取壁纸。DMS 的取色流程和 SES 的职责边界见[调研记录](DMS-THEMES.md)。

## 选择与覆盖

只使用预设时，在 `[theme]` 中设置 `preset = "catppuccin-mocha"` 即可。原示例中的 `background`、`accent` 属于显式覆盖，若要采用预设的对应色，需删去这两项。

```toml
[theme]
preset = "catppuccin-mocha"
accent = "#7dcfff"

[theme.palette]
accent = "#89b4fa"
surface = "#181825"
```

解析顺序为预设、可选的 `[theme.palette]` 颜色表，最后是原有的 `[theme]` 单项颜色。例中最终强调色为 `#7dcfff`。可以在 `[theme.palette]` 里只写需要调整的颜色，或完整定义 13 种颜色。字体、媒体封面、圆角半径仍放在 `[theme]`，不能放进调色板。不存在同名调色板的外部检索或第二份配置文件。

| 色名 | 用途 |
|---|---|
| `background`、`surface` | 底色和面板底色 |
| `foreground`、`secondary` | 正文和次要信息 |
| `accent`、`onAccent` | 选中背景及其反色文字、图标 |
| `track`、`border`、`hover` | 空段、分隔线、悬停底色 |
| `disabled`、`danger` | 禁用图标、危险状态 |
| `success`、`warning` | 成功和警告信号，可供外部模板使用 |

颜色只接受 `#RRGGBB`。省略预设与选择 `ses` 相同。为兼容已有配置，该预设中的 `surface`、`border`、`success`、`warning` 在两层均未显式声明时依次跟随最终的 `background`、`track`、`accent`、`danger`。其他预设中未声明的角色直接继承原表。

[解析和校验](../../src/config/theme.rs)在合并后执行。正文与两种底色及悬停背景、反色文字与强调色至少 4.5∶1。次要前景、强调色、危险、成功和警告色与两种底色至少 3∶1。空段与禁用图标不承担正文信息。预设名、颜色、字段或对比度错误会使配置加载失败。使用运行中的 SES 时可以 `ses reload`，失败保留上一份有效配置。

## 预设、版本和许可

[内置表](../../src/config/theme/presets.rs)使用以下来源的 RGB 常量，按 SES 角色重新选择。已将全部十个预设的 130 个输出值与下表对应的上游常量及 SES 基准逐项比对。

- `ses` 保留原来的九个角色和颜色。新增角色默认按前文继承。
- `material-3` 取 Google Material 3 v0.192 的固定深色基准。[Material Web 86a9ab8b 参考色表](https://github.com/material-components/material-web/blob/86a9ab8b346eb38c333f1fa81d870ef52587fc12/tokens/versions/v0_192/_md-ref-palette.scss)及[深色语义映射](https://github.com/material-components/material-web/blob/86a9ab8b346eb38c333f1fa81d870ef52587fc12/tokens/versions/v0_192/_md-sys-color.scss)。成功色和警告色分别选用 secondary80 和 tertiary80。Copyright 2023 Google LLC，[Apache-2.0](https://github.com/material-components/material-web/blob/86a9ab8b346eb38c333f1fa81d870ef52587fc12/LICENSE)。切换这一预设只改变颜色。
- `catppuccin-latte`、`catppuccin-frappe`、`catppuccin-macchiato`、`catppuccin-mocha` 取 [Catppuccin 1.8.0，07d02aa1](https://github.com/catppuccin/palette/blob/07d02aa110ef9eb7e7427afca5c73ba9cf7f8ebd/palette.json)。Latte 的蓝色与底色约 4.34∶1，选中项改用同一色表的 mauve，约 4.79∶1。Copyright (c) 2021 Catppuccin，[MIT](https://github.com/catppuccin/palette/blob/07d02aa110ef9eb7e7427afca5c73ba9cf7f8ebd/LICENSE)。
- `tokyo-night`、`tokyo-night-storm`、`tokyo-night-moon`、`tokyo-night-day` 取 folke/tokyonight.nvim 59095109 的 [Night](https://github.com/folke/tokyonight.nvim/blob/590951094a8f0b422b17c45788500fd719de86aa/extras/lua/tokyonight_night.lua)、[Storm](https://github.com/folke/tokyonight.nvim/blob/590951094a8f0b422b17c45788500fd719de86aa/extras/lua/tokyonight_storm.lua)、[Moon](https://github.com/folke/tokyonight.nvim/blob/590951094a8f0b422b17c45788500fd719de86aa/extras/lua/tokyonight_moon.lua)、[Day](https://github.com/folke/tokyonight.nvim/blob/590951094a8f0b422b17c45788500fd719de86aa/extras/lua/tokyonight_day.lua)。Day 的 fg 在悬停底色上约 3.99∶1。正文改用 blue6，约 5.40∶1，fg 用作强调色。[Apache-2.0](https://github.com/folke/tokyonight.nvim/blob/590951094a8f0b422b17c45788500fd719de86aa/LICENSE)。

| SES | Material 3 | Latte | Frappé、Macchiato、Mocha | Night、Storm、Moon | Day |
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

[来源与许可全文](../../src/config/theme/NOTICES.txt)和[解析测试](../../tests/themes.rs)随源码提供。

## 离线命令

```sh
ses theme list
ses theme show --preset catppuccin-latte
ses theme check --config examples/daily.toml
ses theme export --preset tokyo-night-moon
ses theme export --format css --preset material-3
ses theme licenses
```

`show` 生成可回读的 TOML 颜色片段。`check` 只在配置和最终颜色有效时成功。`export` 默认输出单行 JSON，包含 `v = 1`、原始预设名 `preset` 和最终颜色对象 `colors`。CSS 使用 `:root` 和 `--ses-foreground`、`--ses-on-accent` 等变量。所有颜色以小写六位十六进制表示。`licenses` 可从独立二进制查看来源和许可证。

三个读取主题的命令都接受 `--preset NAME` 或 `--config FILE`，二者不能同时使用。省略时固定为 `ses`，不查找用户配置，也不查询正在运行的守护进程。指定配置时读取至多 1 MiB 的 UTF-8 普通文件，允许指向 Nix store 的链接。通过正常的 TOML 解析和静态校验，但不会实际加载字体、图片或外部快照。检查素材用 `ses check-config --config FILE`。

[命令实现](../../src/theme.rs)仅在结果完整时写标准输出。错误写到标准错误，返回非零状态。[离线回归测试](../../tests/theme_cli.rs)清空子进程环境，验证 JSON 重复导出、TOML 回读、CSS 字段和错误处理。应用路径、字体和素材不会进入导出的颜色表。

## 应用模板

```sh
ses theme export --preset catppuccin-mocha --template examples/themes/foot.ini.tmpl
ses theme export --config examples/daily.toml --template examples/themes/niri.kdl.tmpl
```

`--template FILE` 读取至多 64 KiB 的 UTF-8 普通文件，仅替换已声明的颜色名。`{{accent}}` 生成 `#7dcfff`，`{{accent.hex}}` 生成 `7dcfff`。两者都按最终主题取值。占位符可以有前后空白。未闭合、嵌套、未知名称或其他表达式报错。其余字符逐字输出，包括换行。没有文件导入、外部命令、环境插值或递归解释。模板里的其他文字将成为目标应用的配置，仍须信任模板来源。

以下示例只生成颜色片段。用户负责在对应应用中显式导入，并按该应用的机制刷新。SES 不扫描应用、不写入用户配置、不发送重载信号。模板与安装包独立，可以从仓库检出目录或 flake 输入读取。

| 应用模板 | 导入与边界 |
|---|---|
| [Alacritty](../../examples/themes/alacritty.toml.tmpl) | 在 [general.import](https://alacritty.org/config-alacritty.html) 引用生成的 TOML，提供前景、背景、光标和选区色 |
| [foot](../../examples/themes/foot.ini.tmpl) | 在主配置的 `[main]` 加入 `include=~/.config/foot/ses.ini`。按 foot 1.28 的 `foot.ini(5)`，两个颜色区段使用同一套静态预设 |
| [Kitty](../../examples/themes/kitty.conf.tmpl) | 在 [kitty.conf](https://sw.kovidgoyal.net/kitty/conf/) 引用 `include ses.conf`。模板只调整基本前景、背景、光标和选区 |
| [Fuzzel](../../examples/themes/fuzzel.ini.tmpl) | 将生成的 [colors 段](https://man.archlinux.org/man/fuzzel.ini.5.en) 合入对应 INI，或用 `fuzzel --config=PATH` 读取独立文件。附加固定 `ff` 不透明度 |
| [GTK CSS](../../examples/themes/gtk.css.tmpl) | 通过 `@import url("ses.css");` 导入 [GTK 4 样式](https://docs.gtk.org/gtk4/css-properties.html)，只针对窗口底色和特定选区，应用可以自行覆盖 |
| [niri](../../examples/themes/niri.kdl.tmpl) | 在 [窗口边框规则](https://github.com/niri-wm/niri/wiki/Configuration%3A-Layout) 后 `include "ses-colors.kdl"`，仅设置两种边框色。边框是否开启、宽度和布局仍由合成器配置决定 |

十套预设全部通过 foot 1.28 和 Fuzzel 1.15 的 `--check-config`、niri 26.04 的 `niri validate -c`、GTK 4.24 CSS 解析器、Alacritty 0.17 的 `migrate --dry-run --skip-imports` TOML 回读，以及 Kitty 0.51 的内置解析器。Kitty 还逐项核对了六个颜色字段。解析成功不代表目标应用会自动刷新。

[复验脚本](../../scripts/test-theme-apps.py)在临时 HOME 里逐一读取仓库模板，不连接真实图形会话。工具仅加入可选测试环境，不进入 SES 安装包。

```sh
nix build
nix develop .#theme-test -c python3 scripts/test-theme-apps.py --binary result/bin/ses
```

## Home Manager 构建期导出

此示例要求构建机可运行目标平台的 SES。按 [Nix 模块说明](../phase3/NIX.md) 导入 Home Manager 模块，并将 flake 输入 `ses` 传给以下模块，例如使用 `extraSpecialArgs = { inherit ses; };`。生成器复用 Home Manager 已构建的 SES 配置文件。只在用户声明的应用路径安装颜色片段，保留原有 `foot.ini`。

```nix
{ config, pkgs, ses, ... }:
let
  package = config.programs.ses.package;
  settings = config.xdg.configFile."ses/config.toml".source;
in
{
  programs.ses = {
    enable = true;
    settings.theme.preset = "tokyo-night-moon";
  };

  xdg.configFile."foot/ses.ini".source = ses.lib.exportTheme {
    inherit pkgs package;
    configFile = settings;
    template = "${ses}/examples/themes/foot.ini.tmpl";
  };
}
```

Nix 在构建时生成颜色文件。仅执行 `ses reload` 不会更新其他应用的文件。运行时自定义导出可由用户在自己的脚本中显式调用 CLI，先生成到新的临时文件，确认成功后由调用方决定如何发布。不要原地重写只读 Nix store 中的文件。
