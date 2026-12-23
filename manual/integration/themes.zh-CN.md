# 外观与主题导出

[English](themes.md) · [全部预设与色值](palettes.zh-CN.md) · [配置](../configuration/README.zh-CN.md) · [截图库](../gallery.zh-CN.md) · [CLI](cli.zh-CN.md) · [Nix](nix.zh-CN.md)

默认的 `ses` 主题使用黑色顶栏和面板、浅色文字、蓝色选中块、直角边框和分段式刻度条。所有显示器共用一套调色板和字体。切换预设只改变颜色。[调色板参考](palettes.zh-CN.md)用同一场景展示各套预设，并列出实际 RGB 色值、对比度和导出命令。

## 试用浅色或深色预设

在[当前配置文件](../configuration/README.zh-CN.md)的 `[theme]` 下设置 `preset`。默认用户配置路径为 `~/.config/ses/config.toml`。文件已有 `[theme]` 时，直接修改该表。若要查看预设原色，请移除 `[theme]` 和 `[theme.palette]` 中显式指定的颜色。例如 [daily.toml](../../examples/daily.toml) 已设置 `background` 和 `accent`。

```toml
[theme]
preset = "catppuccin-latte"
```

如需先比较明暗效果，可在能直接运行 `ses` 的终端中执行下列命令。打开输出目录中的两张 PNG 即可查看模拟数据，无需改动桌面。顶栏和信息中心之外的蓝灰色是离线预览底色。守护进程单独读取[壁纸配置](../../examples/daily.toml)。

```sh
(
  set -eu
  out=$(mktemp -d)
  for preset in ses catppuccin-latte; do
    ses theme show --preset "$preset" > "$out/$preset.toml"
    ses theme check --config "$out/$preset.toml"
    ses render hub --width 960 --height 352 --config "$out/$preset.toml" --out "$out/$preset.png"
  done
  printf '%s\n' "$out"
)
```

`show` 将预设展开为逐项写明色值的 TOML 片段。想让配色随预设变化时，只复制 `preset` 一行。保存当前文件可触发热重载，也可手动运行 `ses reload`。只更改主题时，当前面板保持打开。校验失败时，守护进程保留原有设置。要恢复默认配色，请改回 `preset = "ses"` 并移除颜色覆盖项。

## 字体、中文显示和图标

下面是默认设置。可以填写不超过 128 字节的字体族名，或不超过 4096 字节的字体文件绝对路径。两者均不能含控制字符。SES 不展开 `~` 和 shell 变量。若显式指定的路径无效，SES 加载该字体时会报错。

```toml
[theme]
font = "JetBrains Mono"
cjkFont = "Noto Sans CJK SC"
iconFont = "JetBrainsMono Nerd Font"
radius = 0
```

| 设置 | 选择方式 |
|---|---|
| `font` | Fontconfig 的 `fc-match` 可以返回其他已安装的字体。至少需要一种可用的正文字体。 |
| `cjkFont` | SES 先查找指定的字体族，找不到时再尝试 `Source Han Sans SC`。SES 只加载选中的字体，请安装包含所需汉字的字体。 |
| `iconFont` | 图标字体或单个字形缺失时，SES 用短文本标签代替。给 `render` 或 `daemon` 传入 `--no-icons` 可让内置图标全部使用短标签。 |
| `radius` | 只接受 `0`。顶栏和面板均为直角。 |

使用三个默认字体族名时，若 `SES_FONT`、`SES_CJK_FONT` 或 `SES_ICON_FONT` 指向已有文件，SES 会优先使用对应文件，然后才考虑 `fc-match`。检查下面命令实际返回的字体族名。替代字体即使外观相似，也可能缺字。在仓库根目录运行示例，比较[中文配置](../../examples/configs/zh-CN.toml)下的图标与短文本标签。

```sh
(
  set -eu
  for family in 'JetBrains Mono' 'Noto Sans CJK SC' 'JetBrainsMono Nerd Font'; do
    fc-match -f '%{family}\n' "$family"
  done
  out=$(mktemp -d)
  ses render network-focus --config examples/configs/zh-CN.toml --out "$out/icons.png"
  ses render network-focus --config examples/configs/zh-CN.toml --no-icons --out "$out/labels.png"
  printf '%s\n' "$out"
)
```

装好字体后仍显示方块时，请更换字体族名或路径，或者重启 SES。重载时若字体设置不变，SES 会复用[字体数据库](../../src/render/text.rs)。输入法需要另行配置，详见[故障排查](../getting-started/troubleshooting.zh-CN.md)。

启动器和托盘另有[应用图标查找规则](../../src/icons/theme.rs)。SES 依次从用户配置目录中的 `gtk-4.0/settings.ini` 和 `gtk-3.0/settings.ini` 读取 `gtk-icon-theme-name`。默认使用 Adwaita，也会查找继承的主题和 hicolor。更换 `iconFont` 不会替换应用自带的图标。

## 尺寸、间距与多屏缩放

下表的尺寸均为逻辑像素。想同时放大文字和控件，请在[合成器](compositors.zh-CN.md)中调整显示器缩放。SES 没有单独的字号、DPI、内边距、边框宽度或透明度选项。增大顶栏高度只会增加字形周围的空间。颜色使用不透明的 `#RRGGBB`，不支持透明通道、模糊或圆角。

| 区域 | 布局与外观 |
|---|---|
| 顶栏 | 高度默认为 26，可设为 20–64。启动器占 37，每个工作区占 32，居中时钟最多占 64。窗口标题使用左侧剩余空间。标题和时钟的字号分别为 13、14。 |
| 状态指示与托盘 | 单个状态图标占 35。带百分比时，图标为 15，间距为 5，字号为 12。一、二、三位数的指示项总宽分别为 50、58、66。托盘每格宽 28，与相邻模块最多间隔 8。 |
| 控制中心与设备面板 | 多数面板宽度不超过 360。标准列表行高 43，标签字号 14，详情字号 12，标题字号 16。分隔线两边各留 18，线宽为 1。 |
| 音频、麦克风、亮度和 OSD | 刻度条每段宽 6，间隔 2。音频静音时刻度条为空。OSD 最大为 300 × 58，可[单独设置](../../examples/configs/displays.toml)边距、位置和输出。 |
| 信息中心、媒体和日历 | 屏幕宽度达到 720 时，媒体或通知与日历并排显示。更窄时改为上下排列。今天的日期使用选中色。媒体栏宽度达到 320 时，显示 72 × 72 的封面。 |
| 启动器、桌面动作和剪贴板 | 结果行高 50。搜索框字号为 15，插入光标和预编辑下划线使用强调色。剪贴板进入隐私模式后，锁形图标会高亮。 |
| 通知与会话菜单 | 通知弹窗宽度不超过 360。铃铛和摘要的颜色随紧急程度变化。不可用的会话操作显示为暗色，关机图标使用 `danger`。 |

播放器未提供封面时，可用 `theme.mediaCover` 指定本地 PNG，大小不超过 4 MiB，宽高均不超过 2048。可以使用绝对路径，或相对配置文件所在目录的路径。没有图片且空间足够时，播放器会显示专辑图标。

各输出继承 `[bar]`，可逐项覆盖。用 `ses stats` 查看实际输出名。笔记本屏幕较窄时，可设置 `iconOnly` 隐藏部分百分比，保留按钮功能。宽屏上可以用空列表恢复数值。空间不足时，[布局代码](../../src/layout.rs)仍可折叠托盘项、隐藏数值，最后再隐藏整个按钮。

```toml
[bar]
height = 30
iconOnly = ["audio", "network", "brightness", "battery"]

[outputs."DP-1"]
height = 26
iconOnly = []
```

合成器同时提供 `wp_fractional_scale_manager_v1` 和 `wp_viewporter` 时，SES 使用每个表面的首选缩放比例，步长为 1/120。否则按输出的整数倍数缩放。[高 DPI 示例](../../examples/configs/hidpi.toml)将 `eDP-1` 的顶栏高度设为 32，在 1.25 倍缩放下占 40 个物理像素。下面的离线预览应为 1200 × 440 像素。

```sh
(
  set -eu
  out=$(mktemp -d)
  ses render hub --config examples/configs/hidpi.toml --output eDP-1 \
    --width 960 --height 352 --scale 1.25 --out "$out/hidpi.png"
  printf '%s\n' "$out/hidpi.png"
)
```

## 自定义调色板

SES 从预设开始，先应用 `[theme.palette]`，再应用直接写在 `[theme]` 下的颜色。下例最终的强调色为 `#7dcfff`。字体、`mediaCover`、`radius` 和 `preset` 须直接写在 `[theme]` 下。只用一层颜色覆盖的例子见 [palette.toml](../../examples/configs/palette.toml)。

```toml
[theme]
preset = "catppuccin-mocha"
accent = "#7dcfff"

[theme.palette]
accent = "#89b4fa"
surface = "#181825"
```

| 颜色角色 | 显示位置 |
|---|---|
| `background`、`surface` | 前者用于顶栏，后者用于面板、弹窗和 OSD。 |
| `foreground`、`secondary` | 前者用于正文，后者用于详情、周末日期、静音音量和低优先级通知。 |
| `accent`、`onAccent` | 分别用于选中项的底色及其文字或图标，包括键盘焦点和当前工作区。蓝牙开启或接入外部电源时，对应图标也会使用 `accent`。 |
| `track`、`border`、`hover` | 分别用于刻度条和进度条未填充的部分、分隔线和指针悬停底色。 |
| `disabled` | 不可用的控件和已关闭的无线设备。无线设备关闭后仍可能提供开启操作。 |
| `danger` | 紧急通知、危险操作和未接外部电源时的低电量提示。顶栏优先采用服务报告的低电量标志，缺失时以电量不超过 20% 为准。 |
| `success`、`warning` | 前者用于已选设备行的勾号，后者用于有紧急提示但未激活的工作区。 |

只有选用 `ses` 时，省略的 `surface`、`border`、`success`、`warning` 才分别跟随最终的 `background`、`track`、`accent`、`danger`。其他预设保留未指定角色的原色。

### 检查对比度

[校验代码](../../src/config/theme.rs)合并颜色后，按线性 sRGB 的相对亮度计算对比度。若想换用浅色背景，建议从浅色预设开始，让文字和选中色一起变化。

| 逐项检查 | 分别与这些颜色比较 | 最小对比度 |
|---|---|---|
| `foreground` | `background`、`surface`、`hover` | 4.5∶1 |
| `onAccent` | `accent` | 4.5∶1 |
| `secondary`、`accent`、`danger`、`success`、`warning` | `background`、`surface` | 3∶1 |

先在仓库根目录运行以下命令，再把示例路径换成自己的配置文件。

```sh
ses theme check --config examples/configs/palette.toml
ses theme show --config examples/configs/palette.toml
ses check-config --config examples/configs/palette.toml
```

本例第一条命令输出 `OK ses`，第二条可查到最终强调色为 `#83e8ca`。校验失败时，`theme check` 隐藏配置细节。请在本机运行 `check-config`，定位不合格的色对或字段，并检查已启用的素材。用 `render` 检查字体加载效果。校验器只检查上表中的色对，还需目视检查空刻度、禁用控件和悬停状态。

## 导出 JSON 和 CSS

`ses theme` 离线运行，不连接守护进程。`show`、`check` 和 `export` 均可选用 `--preset NAME` 或 `--config FILE`。两者都省略时固定使用 `ses`，即使守护进程正使用其他配置。配置路径须指向不超过 1 MiB 的 UTF-8 普通文件。静态校验会检查整份 TOML，但不会打开字体、图片或扩展快照。

```sh
ses theme list
ses theme export --preset tokyo-night-moon
ses theme export --config examples/configs/palette.toml --format json
ses theme export --preset material-3 --format css
ses theme licenses
```

默认输出单行 JSON，包含值为 `1` 的 `v`、基础预设 `preset` 和对象 `colors`。读取 `colors.accent` 可得到应用覆盖项后的强调色。CSS 在 `:root` 上声明变量。网页加载后可配套使用 `background: var(--ses-accent)` 和 `color: var(--ses-on-accent)`。两种格式均使用小写十六进制色值，省略字体和路径。

## 编写模板

按目标应用的配置语法编写普通文本。用 `{{accent}}` 插入带井号的色值，用 `{{accent.hex}}` 省略井号。默认调色板下，两者分别生成 `#7dcfff` 和 `7dcfff`。以下示例输出完整的文字选中样式。

```sh
(
  set -eu
  out=$(mktemp -d)
  cat > "$out/selection.css.tmpl" <<'EOF'
::selection {
  background: {{ accent }};
  color: {{ onAccent }};
}
EOF
  ses theme export --preset ses --template "$out/selection.css.tmpl"
)
```

生成的样式为蓝底 `#7dcfff`、黑字 `#000000`。[模板读取器](../../src/theme.rs)接受不超过 64 KiB 的 UTF-8 普通文件。键名区分大小写，前后可留空白。未知键名、嵌套和未闭合的占位符会报错。SES 只替换一次，不执行脚本、不转义、不展开环境变量，也不包含其他文件。其余文本会由目标程序解释，请只使用可信模板。`--template` 不能与 JSON 或 CSS 格式选项合用。

## 与其他应用共用配色

从启用了 [Matugen 的 DMS](https://duxlabs.dev/docs/dms/application-themes) 迁移时，原有的应用配色文件可能随壁纸或主题变化而重新生成。请将这些文件与 SES 导出文件分开存放。SES 采用固定色值，不从壁纸取色，导出结果写到标准输出。修改配色后需要重新导出，再重载目标应用。终端模板设置文字、背景、光标和选区颜色，保留原有的 ANSI 编号色。

在仓库根目录执行下列命令，将六个片段写入新建的临时目录。检查文件后再导入。直接重定向到现用配置文件，即使导出失败也可能清空原文件。

```sh
(
  set -eu
  out=$(mktemp -d)
  for file in examples/themes/*.tmpl; do
    name=$(basename "$file" .tmpl)
    ses theme export --config examples/configs/palette.toml --template "$file" > "$out/$name"
  done
  printf '%s\n' "$out"
)
```

| 配置片段 | 使用方式 |
|---|---|
| [alacritty.toml](../../examples/themes/alacritty.toml.tmpl) | 存为与 [alacritty.toml](https://alacritty.org/config-alacritty.html) 同目录的 `ses.toml`。在 `[general]` 下设置 `import = ["ses.toml"]`，如已有导入数组，请将 `"ses.toml"` 追加到其中。主文件中的设置会覆盖导入值。 |
| [foot.ini](../../examples/themes/foot.ini.tmpl) | 存为 `~/.config/foot/ses.ini`。在 [foot.ini](https://man.archlinux.org/man/foot.ini.5.en) 的 `[main]` 下添加 `include=~/.config/foot/ses.ini`。`[colors-dark]` 与 `[colors-light]` 均使用选中的调色板。 |
| [kitty.conf](../../examples/themes/kitty.conf.tmpl) | 存为与 [kitty.conf](https://sw.kovidgoyal.net/kitty/conf/) 同目录的 `ses.conf`。添加 `include ses.conf`，按 Ctrl+Shift+F5 重载后选中文字检查前景色和底色。 |
| [fuzzel.ini](../../examples/themes/fuzzel.ini.tmpl) | 存为 `~/.config/fuzzel/ses.ini`，在 [fuzzel.ini](https://man.archlinux.org/man/fuzzel.ini.5.en) 的 `[main]` 下添加 `include=~/.config/fuzzel/ses.ini`。模板在色值末尾加上 `ff`，表示完全不透明。 |
| [gtk.css](../../examples/themes/gtk.css.tmpl) | 存为与 [GTK 4 用户样式表](https://docs.gtk.org/gtk4/class.CssProvider.html)同目录的 `ses.css`。样式表通常为 `~/.config/gtk-4.0/gtk.css`。在 `gtk.css` 开头添加 `@import url("ses.css");`。这会修改匹配控件的窗口背景和文字选区。重启应用查看效果。 |
| [niri.kdl](../../examples/themes/niri.kdl.tmpl) | 在 [niri 25.11 及更高版本](https://niri-wm.github.io/niri/Configuration%3A-Include.html)中，存为与 `config.kdl` 同目录的 `ses-colors.kdl`。在布局设置之后的顶层添加 `include "ses-colors.kdl"`。边框需单独启用。 |

要恢复原来的配色，请先移除导入语句并重载应用，再删除生成的片段。维护者可使用 [test-theme-apps.py](../../scripts/test-theme-apps.py)，在隔离的用户目录中调用六个应用解析器，检查所有预设与模板组合。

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

[内置预设](../../src/config/theme/presets.rs)中的 `ses` 调色板由本项目提供，采用 [GPL-3.0-or-later](../../LICENSE)。其他预设将下列上游色表的 RGB 常量映射到 SES 的颜色角色。可通过 `ses theme licenses` 查看原始[版权及许可声明](../../src/config/theme/NOTICES.txt)。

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

## 复现预览图

即使字体族名相同，字体文件不同也可能导致像素差异。在仓库根目录使用 release 构建和[参考字体文件](../../scripts/with-test-fonts.sh)，将所有预设渲染到新的临时目录，再对比预览图。一致时 `diff` 没有输出。[调色板检查脚本](../../scripts/check-palettes.py)将中英文参考页与编译后的预设比对。更改预设后，可在最后一条命令末尾加上 `--write` 重新生成页面。

```sh
(
  set -eu
  out=$(mktemp -d)
  bash scripts/with-test-fonts.sh bash scripts/theme-gallery.sh target/release/ses "$out"
  diff -qr assets/screenshots/themes "$out"
)
python3 scripts/check-palettes.py --binary target/release/ses
```
