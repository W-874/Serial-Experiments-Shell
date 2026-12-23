# 主题与调色板导出

[English](themes.md) · [CLI](cli.zh-CN.md) · [Nix](nix.zh-CN.md)

默认 `ses` 预设使用黑色背景、浅色文字和蓝色强调色。预设仅改变颜色，保留顶栏高度、字体、点击范围和直角布局。调色板使用固定色值，不从壁纸取色。文末提供所有十套预设的预览。

## 选择颜色

只使用预设时，在 `[theme]` 下设置 `preset` 即可。删除希望继承的显式颜色配置。例如 [daily.toml](../../examples/daily.toml) 已设置 `background` 和 `accent`。如需自定义个别角色，将以下表合并到已有配置。

```toml
[theme]
preset = "catppuccin-mocha"
accent = "#7dcfff"

[theme.palette]
accent = "#89b4fa"
surface = "#181825"
```

SES 从预设开始，依次应用 `[theme.palette]` 和直接写在 `[theme]` 中的颜色。示例最终强调色为 `#7dcfff`。`font`、`cjkFont`、`iconFont`、`mediaCover` 和 `radius`（零）放在调色板表外。颜色只接受 `#RRGGBB` 字符串。

| 角色 | 用途 |
|---|---|
| `background`、`surface` | 基本底色和面板底色 |
| `foreground`、`secondary` | 正文和次要信息 |
| `accent`、`onAccent` | 选中项底色及其文字或图标 |
| `track`、`border`、`hover` | 滑块未填充区域、分隔线、悬停底色 |
| `disabled`、`danger` | 不可用控件和危险操作 |
| `success`、`warning` | 供外部模板使用的状态色 |

仅对 `ses` 预设，省略的 `surface`、`border`、`success`、`warning` 分别继承最终的 `background`、`track`、`accent`、`danger`。其他预设保留未指定角色的原始色值。

合并后执行[校验](../../src/config/theme.rs)。`foreground` 与 `background`、`surface`、`hover` 之间的对比度至少为 4.5∶1。`onAccent` 与 `accent` 也需达到这一标准。`secondary`、`accent`、`danger`、`success` 和 `warning` 中的每项与 `background`、`surface` 的对比度至少为 3∶1。未知字段或预设、颜色格式错误或对比度不足都会导致校验失败。保存当前配置文件可触发自动重载，也可运行 `ses reload`。失败时保留上次的有效设置。只改配色时当前面板保持打开。

## 离线查看和导出

```sh
ses theme list
ses theme show --preset catppuccin-latte
ses theme check --config examples/daily.toml
ses theme export --preset tokyo-night-moon
ses theme export --format css --preset material-3
ses theme licenses
```

`show` 输出显式列出最终颜色的 TOML 片段。`check` 校验完整静态配置和调色板。`export` 输出单行 JSON，含值为 1 的 `v`、所选 `preset` 和 `colors` 对象。CSS 输出在 `:root` 上声明 `--ses-foreground`、`--ses-on-accent` 等变量。导出颜色使用小写十六进制，不含字体和路径。

`--preset NAME` 和 `--config FILE` 二选一。两者都省略时固定使用 `ses`，无论当前主题和 XDG 配置如何。这些命令都不连接守护进程。配置输入需为不超过 1 MiB 的 UTF-8 普通文件，允许指向 Nix store 文件的符号链接。静态检查不打开字体、图片或扩展快照。使用 `ses check-config --config FILE` 检查素材，用 `ses render` 测试选用的字体。

## 导出应用配置片段

在仓库根目录执行下列命令，在全新的临时目录中生成六个片段。将 `examples/daily.toml` 替换为实际配置路径，也可以将 `--config examples/daily.toml` 替换为 `--preset tokyo-night`。脚本会打印目录名。仅在执行成功后导入文件。直接重定向到正在使用的文件，即使命令失败也可能清空原文件。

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

`--template FILE` 读取至多 64 KiB 的 UTF-8 普通文件。在默认主题下，`{{accent}}` 生成 `#7dcfff`，`{{accent.hex}}` 生成 `7dcfff`。键名前后可有空白。未知、嵌套和未闭合的占位符会报错。只替换一次，不执行脚本、不展开环境变量、不载入其他文件。其余文本将成为目标应用的配置，请使用可信模板。模板不能与 JSON 或 CSS 格式选项合用。

| 生成的文件 | 使用方式 |
|---|---|
| [alacritty.toml](../../examples/themes/alacritty.toml.tmpl) | 保存为 `~/.config/alacritty/ses.toml`。在 [general](https://alacritty.org/config-alacritty.html) 下添加 `import = ["~/.config/alacritty/ses.toml"]`，保留已有导入项。 |
| [foot.ini](../../examples/themes/foot.ini.tmpl) | 保存为 `~/.config/foot/ses.ini`，在 foot.ini 的 `[main]` 下添加 `include=~/.config/foot/ses.ini`。明暗两段使用同一调色板。 |
| [kitty.conf](../../examples/themes/kitty.conf.tmpl) | 保存为 [kitty.conf](https://sw.kovidgoyal.net/kitty/conf/) 旁的 `ses.conf`，添加 `include ses.conf`。 |
| [fuzzel.ini](../../examples/themes/fuzzel.ini.tmpl) | 合并 [colors 段](https://man.archlinux.org/man/fuzzel.ini.5.en)，或用 `fuzzel --config=PATH` 试用生成的文件。不透明度固定为 `ff`。 |
| [gtk.css](../../examples/themes/gtk.css.tmpl) | 保存为 GTK 4 的 gtk.css 旁的 `ses.css`，在文件开头添加 `@import url("ses.css");`。仅影响部分 [GTK 样式](https://docs.gtk.org/gtk4/css-properties.html)，应用可自行覆盖。 |
| [niri.kdl](../../examples/themes/niri.kdl.tmpl) | 保存为 niri 配置旁的 `ses-colors.kdl`。在[边框设置](https://github.com/niri-wm/niri/wiki/Configuration%3A-Layout)后添加 `include "ses-colors.kdl"`。是否启用边框需另行设置。 |

SES 不管理其他应用的配置文件和刷新。颜色变化后重新导出，再重载目标应用。如需在临时用户目录用真实应用解析器检查全部预设和模板组合，可使用可选测试环境。

```sh
nix build
nix develop .#theme-test -c python3 scripts/test-theme-apps.py --binary result/bin/ses
```

## Home Manager

导入 [Home Manager 模块](nix.zh-CN.md)，通过 `extraSpecialArgs = { inherit ses; };` 传递 `ses` 输入。以下模块根据为 SES 构建的同一份 TOML 生成 foot 片段。按上表在 foot.ini 中加入引用。构建机必须能运行所选 SES 包。只改运行中的守护进程不会更新 Nix 产物。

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

## 来源和角色映射

[内置数据](../../src/config/theme/presets.rs) 使用下列色表的 RGB 常量。完整的[版权及许可声明](../../src/config/theme/NOTICES.txt) 也可通过 `ses theme licenses` 查看。

- [Material Web v0.192](https://github.com/material-components/material-web/tree/86a9ab8b346eb38c333f1fa81d870ef52587fc12/tokens/versions/v0_192)，Apache-2.0。SES 使用固定深色调色板。
- [Catppuccin 1.8.0](https://github.com/catppuccin/palette/blob/07d02aa110ef9eb7e7427afca5c73ba9cf7f8ebd/palette.json)，MIT。Latte 选用 mauve 代替 blue，以满足选中项对比度要求。
- [Tokyo Night](https://github.com/folke/tokyonight.nvim/tree/590951094a8f0b422b17c45788500fd719de86aa/extras/lua)，Apache-2.0。Day 选用 blue6 作为正文颜色，提升悬停时的对比度。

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

## 预设预览

以下图像均为 SES 的同一信息中心离线渲染，使用模拟数据。运行 `bash scripts/theme-gallery.sh target/release/ses renders/themes` 可复现。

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
