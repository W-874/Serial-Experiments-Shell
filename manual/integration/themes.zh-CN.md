# 字体、颜色与主题导出

[English](themes.md) · [手册首页](../README.zh-CN.md) · [十套预设](palettes.zh-CN.md) · [配置手册](../configuration/README.zh-CN.md) · [截图](../gallery.zh-CN.md)

所有屏幕共用字体和配色。想把已有布局换成浅色的 Catppuccin Latte，只要把下面的 `preset` 写进 `[theme]` 即可。第二版配置如果只写主题，就不会显示顶栏。新建完整布局可以用 `ses config init`。

```toml
version = 2
[theme]
preset = "catppuccin-latte"
```

![Catppuccin Latte 下的顶栏和日历](../../assets/screenshots/themes/catppuccin-latte.png)

喜欢深色可以试试 `"tokyo-night"` 或 `"catppuccin-mocha"`。保存后生效。如果颜色和[预览](palettes.zh-CN.md)不同，看看 `[theme]` 和 `[theme.palette]` 下有没有单独指定颜色。删掉 `preset` 就会回到默认的 `ses` 配色基础上。

## 字体和图标

```toml
version = 2
[theme]
font = "JetBrains Mono"
cjkFont = "Noto Sans CJK SC"
iconFont = "JetBrainsMono Nerd Font"
```

可以写已安装的字体族名称或字体文件的绝对路径。至少需要一种可用的正文字体。显示中文时，安装包含所需汉字的 CJK 字体。SES 还会尝试 Source Han Sans SC。图标字体缺字时，顶栏会用简短文字替代。

运行 `fc-match 'Noto Sans CJK SC'` 可以查看 Fontconfig 实际选中的文件。使用默认字体族时，[字体环境变量](environment.zh-CN.md#字体)可以指定其他文件。输入中文还需要在[合成器](compositors.zh-CN.md)里单独配置输入法。

启动器和托盘的应用图标使用[图标主题](../../src/icons/theme.rs)，与 `iconFont` 无关。SES 依次在用户配置目录的 `gtk-4.0/settings.ini` 和 `gtk-3.0/settings.ini` 中查找 `gtk-icon-theme-name`，默认使用 Adwaita，也会查找继承的主题和 hicolor。播放器没有提供封面时，`theme.mediaCover` 可以指定最大 4 MiB、2048 × 2048 的 PNG，支持绝对路径或相对配置文件的路径。

## 尺寸与间距

加高顶栏会增加文字周围的空白。想同时放大文字和控件，可以在合成器里调整显示缩放。SES 使用直角。旧文件中的 `theme.radius = 0` 仍然有效，其他数值不受支持。

小屏幕上可以隐藏百分比，保留按钮。下面的例子在外接屏上恢复百分比。把 `DP-1` 换成 `ses stats` 列出的名称。

```toml
version = 2
layout.height = 30
layout.iconOnly = ["audio", "network", "brightness", "battery"]
outputs.DP-1.layout.height = 26
outputs.DP-1.layout.iconOnly = []
layout.right = ["audio", "network", "brightness", "battery"]
```

下表使用逻辑像素。缩放为 1.25 倍时，高 32 的顶栏占 40 个物理像素。另见[高分屏示例](../../examples/configs/hidpi.toml)和[缩放所需的协议](compositors.zh-CN.md#wayland-协议要求)。

| 区域 | 布局与外观 |
|---|---|
| 顶栏 | 高度默认为 26，可设为 20–64。启动器占 37，每个工作区占 32，居中时钟最多占 64。窗口标题使用左侧剩余空间。标题和时钟的字号分别为 13、14。 |
| 状态指示与托盘 | 单个状态图标占 35。带百分比时，图标为 15，间距为 5，字号为 12。一、二、三位数的指示项总宽分别为 50、58、66。托盘每格宽 28，与相邻模块最多间隔 8。 |
| 控制中心与设备面板 | 多数面板宽度不超过 360。标准列表行高 43，标签字号 14，详情字号 12，标题字号 16。分隔线两边各留 18，线宽为 1。 |
| 音频、麦克风、亮度和 OSD | 刻度条每段宽 6，间隔 2。音频静音时刻度条为空。OSD 最大为 300 × 58，可[单独设置](../../examples/configs/displays.toml)边距、位置和输出。 |
| 信息中心、媒体和日历 | 屏幕宽度达到 720 时，媒体或通知与日历并排显示。更窄时改为上下排列。今天的日期使用选中色。媒体栏宽度达到 320 时，显示 72 × 72 的封面。 |
| 启动器、桌面动作和剪贴板 | 结果行高 50。搜索框字号为 15，插入光标和预编辑下划线使用强调色。剪贴板进入隐私模式后，锁形图标会高亮。 |
| 通知与会话菜单 | 通知弹窗宽度不超过 360。铃铛和摘要的颜色随紧急程度变化。不可用的会话操作显示为暗色，关机图标使用 `danger`。 |

## 自定义颜色

先选预设，再把自定义颜色写在 `[theme.palette]` 下。旧版直接写在 `[theme]` 下的颜色优先级最高。重复设置同一颜色，或用旧字段覆盖其他预设时，SES 会提醒。换配色前，建议移除旧的覆盖项。见 [palette.toml](../../examples/configs/palette.toml)。

```toml
version = 2
[theme]
preset = "catppuccin-mocha"

[theme.palette]
accent = "#7dcfff"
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

使用 `ses` 预设时，省略的 `surface`、`border`、`success`、`warning` 分别跟随最终的 `background`、`track`、`accent`、`danger`。其他预设保留各自的原色。

### 对比度

颜色使用 `#` 加六位十六进制数字。[SES](../../src/config/theme.rs) 根据线性 sRGB 的相对亮度检查最终配色。想换浅色背景时，从浅色预设开始改，文字和选中项的颜色更容易搭配。

| 逐项检查 | 分别与这些颜色比较 | 最小对比度 |
|---|---|---|
| `foreground` | `background`、`surface`、`hover` | 4.5∶1 |
| `onAccent` | `accent` | 4.5∶1 |
| `secondary`、`accent`、`danger`、`success`、`warning` | `background`、`surface` | 3∶1 |

`ses check-config` 对低对比度给出警告，保留你选的颜色。颜色格式错误仍会导致检查失败。也可以看看禁用控件、空刻度和悬停时的实际效果。

## 导出配色

下面的命令依次输出预设名、TOML 片段、检查结果、JSON 和 CSS，适用于 sh、Bash、zsh 和 fish。无需启动 SES。

```sh
ses theme list
ses theme show --preset tokyo-night
ses theme check --preset catppuccin-latte
ses theme export --preset tokyo-night-moon
ses theme export --preset material-3 --format css
```

想包含自己改过的颜色，把 `--preset NAME` 换成 `--config FILE`。两者都省略时始终使用 `ses`。主题命令会检查整份 TOML（最大 1 MiB 的普通 UTF-8 文件），不打开图片或字体。JSON 包含 `v`（1）、`preset` 和 `colors`。CSS 在 `:root` 上定义变量，`var(--ses-accent)` 和 `var(--ses-on-accent)` 可以配对使用。两种格式都省略路径和字体。

### 自己写模板

将下面的内容保存为 `selection.css.tmpl`，运行 `ses theme export --template selection.css.tmpl`。默认配色下选中的文字是蓝底黑字。

```css
::selection {
  color: {{onAccent}};
  background: {{accent}};
}
```

`{{accent}}` 包含开头的井号，`{{accent.hex}}` 省略井号。[模板](../../src/theme.rs)使用最大 64 KiB 的普通 UTF-8 文件。名称区分大小写，周围可以有空格。未知、嵌套或未闭合的占位符会报错。SES 只替换一次，不做转义、表达式求值、变量展开或文件引入。生成的内容由目标应用解释，建议使用可信的模板。使用模板时不用再指定 JSON 或 CSS。

### 与其他程序共用颜色

保存下表里的模板。在没有同名文件的目录中运行类似 `ses theme export --preset tokyo-night --template foot.ini.tmpl > ses.ini` 的命令，查看生成的文件后再引入。终端模板只改文字、背景、光标和选区，保留原有的 ANSI 编号颜色。

| 配置片段 | 使用方式 |
|---|---|
| [alacritty.toml](../../examples/themes/alacritty.toml.tmpl) | 存为与 [alacritty.toml](https://alacritty.org/config-alacritty.html) 同目录的 `ses.toml`。在 `[general]` 下设置 `import = ["ses.toml"]`，如已有导入数组，请将 `"ses.toml"` 追加到其中。主文件中的设置会覆盖导入值。 |
| [foot.ini](../../examples/themes/foot.ini.tmpl) | 存为 `~/.config/foot/ses.ini`。在 [foot.ini](https://man.archlinux.org/man/foot.ini.5.en) 的 `[main]` 下添加 `include=~/.config/foot/ses.ini`。`[colors-dark]` 与 `[colors-light]` 均使用选中的调色板。 |
| [kitty.conf](../../examples/themes/kitty.conf.tmpl) | 存为与 [kitty.conf](https://sw.kovidgoyal.net/kitty/conf/) 同目录的 `ses.conf`。添加 `include ses.conf`，按 Ctrl+Shift+F5 重载后选中文字检查前景色和底色。 |
| [fuzzel.ini](../../examples/themes/fuzzel.ini.tmpl) | 存为 `~/.config/fuzzel/ses.ini`，在 [fuzzel.ini](https://man.archlinux.org/man/fuzzel.ini.5.en) 的 `[main]` 下添加 `include=~/.config/fuzzel/ses.ini`。模板在色值末尾加上 `ff`，表示完全不透明。 |
| [gtk.css](../../examples/themes/gtk.css.tmpl) | 存为与 [GTK 4 用户样式表](https://docs.gtk.org/gtk4/class.CssProvider.html)同目录的 `ses.css`。样式表通常为 `~/.config/gtk-4.0/gtk.css`。在 `gtk.css` 开头添加 `@import url("ses.css");`。这会修改匹配控件的窗口背景和文字选区。重启应用查看效果。 |
| [niri.kdl](../../examples/themes/niri.kdl.tmpl) | 在 [niri 25.11 及更高版本](https://niri-wm.github.io/niri/Configuration%3A-Include.html)中，存为与 `config.kdl` 同目录的 `ses-colors.kdl`。在布局设置之后的顶层添加 `include "ses-colors.kdl"`。边框需单独启用。 |

SES 导出的是静态配色。建议和 [DMS 中的 Matugen](https://duxlabs.dev/docs/dms/application-themes) 等自动生成的文件分开放。修改颜色后重新导出，让目标应用重载。恢复原样时先移除引入语句，再删除文件。

## Home Manager

导入 [Home Manager 模块](nix.zh-CN.md)后，用 `extraSpecialArgs = { inherit ses; };` 传入 flake 输入。下面的模块用 SES 的同一份配置生成 foot 配色。按上表在 foot 中引入它。构建机需要能运行 SES。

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

## 配色来源和对应关系

[`ses` 配色](../../src/config/theme/presets.rs)由本项目提供，采用 [GPL-3.0-or-later](../../LICENSE)。可以用 `ses theme licenses` 查看其他配色的[版权和许可声明](../../src/config/theme/NOTICES.txt)。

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
