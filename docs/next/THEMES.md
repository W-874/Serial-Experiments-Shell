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

[内置表](../../src/config/theme/presets.rs)使用以下来源的 RGB 常量，按 SES 角色重新选择。表中的角色顺序为 `background`、`surface`、`foreground`、`secondary`、`accent`、`onAccent`、`track`、`border`、`hover`、`disabled`、`danger`、`success`、`warning`。

- `ses` 保留原来的九个角色和颜色。新增角色默认按前文继承。
- `material-3` 取 Google Material 3 v0.192 的固定深色基准。[Material Web 86a9ab8b 参考色表](https://github.com/material-components/material-web/blob/86a9ab8b346eb38c333f1fa81d870ef52587fc12/tokens/versions/v0_192/_md-ref-palette.scss)及[深色语义映射](https://github.com/material-components/material-web/blob/86a9ab8b346eb38c333f1fa81d870ef52587fc12/tokens/versions/v0_192/_md-sys-color.scss)。沿用三原色系的浅色阶分配辅助信号色。Copyright 2023 Google LLC，[Apache-2.0](https://github.com/material-components/material-web/blob/86a9ab8b346eb38c333f1fa81d870ef52587fc12/LICENSE)。切换这一预设只改变颜色。
- `catppuccin-latte`、`catppuccin-frappe`、`catppuccin-macchiato`、`catppuccin-mocha` 取 [Catppuccin 1.8.0，07d02aa1](https://github.com/catppuccin/palette/blob/07d02aa110ef9eb7e7427afca5c73ba9cf7f8ebd/palette.json)。Latte 的蓝色与底色约 4.34∶1，选中项改用同一色表的 mauve，约 4.79∶1。Copyright (c) 2021 Catppuccin，[MIT](https://github.com/catppuccin/palette/blob/07d02aa110ef9eb7e7427afca5c73ba9cf7f8ebd/LICENSE)。
- `tokyo-night`、`tokyo-night-storm`、`tokyo-night-moon`、`tokyo-night-day` 取 folke/tokyonight.nvim 59095109 的 [Night](https://github.com/folke/tokyonight.nvim/blob/590951094a8f0b422b17c45788500fd719de86aa/extras/lua/tokyonight_night.lua)、[Storm](https://github.com/folke/tokyonight.nvim/blob/590951094a8f0b422b17c45788500fd719de86aa/extras/lua/tokyonight_storm.lua)、[Moon](https://github.com/folke/tokyonight.nvim/blob/590951094a8f0b422b17c45788500fd719de86aa/extras/lua/tokyonight_moon.lua)、[Day](https://github.com/folke/tokyonight.nvim/blob/590951094a8f0b422b17c45788500fd719de86aa/extras/lua/tokyonight_day.lua)。Day 的 fg 在悬停底色上约 3.99∶1。正文改用 blue6，约 5.40∶1，fg 用作强调色。[Apache-2.0](https://github.com/folke/tokyonight.nvim/blob/590951094a8f0b422b17c45788500fd719de86aa/LICENSE)。

| 预设 | 按上述顺序选用的上游色名 |
|---|---|
| Material 3 | neutral6 neutral12 neutral90 neutral-variant80 primary80 primary20 neutral-variant30 neutral-variant30 neutral22 neutral50 error80 secondary80 tertiary80 |
| Latte | base base text subtext1 mauve base surface0 surface1 mantle overlay0 red teal maroon |
| Frappé、Macchiato、Mocha | base mantle text subtext1 blue base surface1 surface2 surface0 overlay0 red green yellow |
| Night、Storm、Moon | bg bg_popup fg fg_dark blue bg fg_gutter dark3 bg_highlight comment red green warning |
| Day | bg bg blue6 blue5 fg bg bg_visual dark3 bg_dark comment error green1 orange |

[来源与许可全文](../../src/config/theme/NOTICES.txt)和[解析测试](../../tests/themes.rs)随源码提供。
