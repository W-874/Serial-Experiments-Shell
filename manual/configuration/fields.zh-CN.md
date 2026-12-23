# 配置字段参考

[English](fields.md) · [配置指南](README.zh-CN.md) · [配置食谱](cookbook.zh-CN.md) · [展开的默认值](../../examples/configs/defaults.toml)

共 108 条路径，包含 25 个模块开关、逐屏覆盖项和两种颜色写法。各行示例彼此独立。沿用默认值的字段可以省略。标为「未设置」的路径只在相应功能需要该文件时才必须填写。

- `bool` 接受 `true` 或 `false`。`int` 接受整数，数值范围包含两端。
- 字符串、枚举值、路径和 `#RRGGBB` 颜色均需加引号。`string[]` 和 `module[]` 分别是字符串和模块 ID 数组，每项均需加引号。

可直接用表中的路径和示例值在 TOML 顶层赋值。若已进入对应表，省略表名前缀。使用 [Home Manager 或 NixOS](../integration/nix.zh-CN.md) 时，将相同路径放在 `programs.ses.settings` 下，列表元素间用空格分隔，每条赋值语句以分号结尾。

```toml
bar.right = ["audio", "control-center"]
modules.osd = true
osd.output = "all"
outputs."DP-1".height = 30
outputs."DP-1".osd.position = "top-right"
theme.palette.accent = "#83e8ca"
```

```nix
programs.ses.settings = {
  bar.right = [ "audio" "control-center" ];
  modules.osd = true;
  osd.output = "all";
  outputs."DP-1".height = 30;
  outputs."DP-1".osd.position = "top-right";
  theme.palette.accent = "#83e8ca";
};
```

[bar](#bar) · [modules](#modules) · [controlCenter](#controlcenter) · [compositor](#compositor) · [services](#services) · [launcher](#launcher) · [notifications](#notifications) · [tray](#tray) · [clipboard](#clipboard) · [osd](#osd) · [wallpaper](#wallpaper) · [outputs](#outputs) · [theme](#theme) · [theme.palette](#themepalette) · [旧版颜色字段](#旧版颜色字段) · [extensions](#extensions)

## bar

每个 ID 在 `left`、`center`、`right` 中总共只能出现一次。独立列表 `iconOnly` 只接受 `network`、`audio`、`brightness`、`battery`，不能重复。禁用的模块始终隐藏。

| TOML 路径 | 类型 | 默认值 | 示例值 | 用途与限制 |
|---|---|---|---|---|
| `bar.enable` | `bool` | `true` | `false` | 显示顶栏。隐藏后仍可使用 IPC 面板、壁纸和 OSD。 |
| `bar.height` | `int` | `26` | `30` | 20–64 个逻辑像素。设置顶栏高度和顶部预留空间。字号保持不变。 |
| `bar.left` | `module[]` | `["launcher", "workspaces", "window-title"]` | `["workspaces", "window-title"]` | 排列左侧的 `launcher`、`workspaces` 和 `window-title`。标题占用剩余宽度。 |
| `bar.center` | `module[]` | `["clock"]` | `[]` | 用 `["clock"]` 显示本地时间，或用 `[]` 留空。 |
| `bar.right` | `module[]` | `["bluetooth", "network", "audio", "brightness", "battery", "control-center", "power"]` | `["audio", "control-center"]` | 排列 `control-center` 和 [controlCenter](#controlcenter) 下列出的可收纳项。空间不足时，部分项目可移入面板。 |
| `bar.iconOnly` | `module[]` | `[]` | `["audio", "network"]` | 隐藏指定状态项的百分比，保留图标、提示与操作。 |

## modules

模块开关独立于顶栏布局。已启用的功能可能等到面板、顶栏、OSD 或 IPC 客户端需要时才运行。附近分享还需要开启 `extensions.nearby.enable`。

| TOML 路径 | 类型 | 默认值 | 示例值 | 用途与限制 |
|---|---|---|---|---|
| `modules.launcher` | `bool` | `true` | `false` | 搜索 XDG 应用和桌面操作。参见 `launcher.terminal` 与 `launcher.history`。 |
| `modules.workspaces` | `bool` | `true` | `false` | 在左侧显示工作区。切换需要合成器支持并允许写操作。 |
| `modules.window-title` | `bool` | `true` | `false` | 适配器提供焦点窗口标题时，在每屏顶栏左侧剩余空间中显示。 |
| `modules.clock` | `bool` | `true` | `false` | 在 `bar.center` 显示本地时间 `HH:MM`。日历、媒体或通知可用时可打开信息中心。 |
| `modules.bluetooth` | `bool` | `true` | `false` | 通过 BlueZ 查看蓝牙适配器和设备。新配对可能需要 `services.bluetoothAgent` 或外部代理。 |
| `modules.network` | `bool` | `true` | `false` | 通过 NetworkManager 显示 Wi-Fi 状态和网络。认证设置见 `services.networkAgent`。 |
| `modules.audio` | `bool` | `true` | `false` | 显示 PulseAudio 兼容服务提供的输出设备和应用音频流。`services.volumeLimit` 限制音量请求。 |
| `modules.brightness` | `bool` | `true` | `false` | 读取系统背光并通过 logind 调节。没有设备时图标变暗。最低可调至 5%。 |
| `modules.battery` | `bool` | `true` | `false` | 在受支持的硬件上通过 UPower 显示电量和警告。启用 `modules.power-profiles` 可选择电源模式。 |
| `modules.control-center` | `bool` | `true` | `false` | 按 `controlCenter` 设置收纳可用操作。没有内容时隐藏顶栏按钮。 |
| `modules.power` | `bool` | `true` | `false` | 打开会话菜单。真实操作需要 logind 支持、相应权限和用户确认。 |
| `modules.microphone` | `bool` | `true` | `false` | 使用 PulseAudio 兼容服务控制输入静音。只读模式禁止切换。 |
| `modules.night-light` | `bool` | `true` | `false` | 仅在可写的模拟模式中启用夜间色温开关。 |
| `modules.display` | `bool` | `true` | `false` | 显示设置指引。请在合成器中配置输出。 |
| `modules.keyboard` | `bool` | `true` | `false` | 显示键盘设置指引。请在合成器中配置布局和快捷键。 |
| `modules.lock` | `bool` | `true` | `false` | 确认后通过 logind 请求锁定会话。需要可信锁屏器处理信号。 |
| `modules.nearby` | `bool` | `true` | `false` | 允许离线演示。还需打开 `extensions.nearby.enable`，所以默认不运行。不会发现设备或传输文件。 |
| `modules.calendar` | `bool` | `true` | `false` | 在信息中心显示日历。无论顶栏布局如何，都可用 `ses open calendar` 单独打开。 |
| `modules.media` | `bool` | `true` | `false` | 在信息中心或媒体面板显示 MPRIS 曲目。可用操作取决于播放器能力。 |
| `modules.notifications` | `bool` | `false` | `true` | 会话总线名称空闲时托管桌面通知。其他通知服务退出后可能接管。 |
| `modules.clipboard` | `bool` | `false` | `true` | 在支持数据控制协议的具名 Wayland 显示上保留内存历史。启用前请查看 `clipboard.privacy`。 |
| `modules.tray` | `bool` | `false` | `true` | 托管 StatusNotifier 项。可将 `tray` 放入 `bar.right`，或收纳到控制中心。 |
| `modules.osd` | `bool` | `false` | `true` | 音频、麦克风或亮度等已启用来源发生变化时显示屏幕提示。首次读取不弹出。 |
| `modules.wallpaper` | `bool` | `false` | `true` | 按 `wallpaper.enable` 设置为各输出绘制独立背景层。请避免多个程序争用背景。 |
| `modules.power-profiles` | `bool` | `false` | `true` | 通过电源模式服务切换模式，也可在电池面板中查看。 |

## controlCenter

开启 `modules.control-center` 后，面板内每个可用项最多出现一次。三个列表接受相同的 ID，默认顺序为 `bluetooth`、`network`、`audio`、`brightness`、`battery`、`power`、`nearby`、`microphone`、`night-light`、`display`、`keyboard`、`lock`、`tray`、`clipboard`。

| TOML 路径 | 类型 | 默认值 | 示例值 | 用途与限制 |
|---|---|---|---|---|
| `controlCenter.autoCollect` | `bool` | `true` | `false` | 自动收纳各屏顶栏上看不到的可用项。关闭后只保留固定项。 |
| `controlCenter.pinned` | `module[]` | `["microphone", "night-light", "display", "keyboard", "lock"]` | `["microphone", "lock"]` | 按此顺序固定可用项，关闭自动收纳后仍保留。已显示的托盘留在顶栏上。 |
| `controlCenter.exclude` | `module[]` | `[]` | `["network"]` | 排除这些项目。与 `pinned` 重叠会导致配置被拒绝。顶栏布局独立设置。 |
| `controlCenter.order` | `module[]` | `[]` | `["network", "audio"]` | 自动收纳时优先按此顺序排列。其余项目按上方顺序追加。 |

## compositor

模拟模式始终使用模拟桌面。

| TOML 路径 | 类型 | 默认值 | 示例值 | 用途与限制 |
|---|---|---|---|---|
| `compositor.adapter` | `enum` | `"auto"` | `"wayland"` | `auto`、`niri`、`wayland`。选择工作区、标题和焦点输出的数据源。`auto` 先尝试已存在的绝对路径 `NIRI_SOCKET`，失败后用通用 Wayland。`niri` 会重试绝对路径，没有绝对路径时使用 Wayland。 |

## services

只读模式优先于代理设置。请勿在配置文件内填写密码、令牌或 PIN。

| TOML 路径 | 类型 | 默认值 | 示例值 | 用途与限制 |
|---|---|---|---|---|
| `services.readOnly` | `bool` | `false` | `true` | 禁止真实写操作、启动应用、注册代理、托管通知和托盘以及采集剪贴板。重载后 `--read-only` 仍然优先。 |
| `services.externalAgents` | `bool` | `false` | `true` | 允许依赖外部认证代理的 Wi-Fi 和蓝牙操作。需自行运行相应代理。 |
| `services.networkAgent` | `bool` | `false` | `true` | 网络面板打开时，允许 SES 临时为选定网络处理 NetworkManager 凭据提示。 |
| `services.bluetoothAgent` | `bool` | `false` | `true` | 配对和批准服务时允许 SES 临时处理 BlueZ 提示。SES 不请求成为默认代理。 |
| `services.volumeLimit` | `int` | `100` | `85` | 1–100%。限制 SES 发出的音量请求，包括应用音频流。其他客户端仍可调整音量。 |

## launcher

在真实模式下开启 `modules.launcher` 后，用于本机应用索引。

| TOML 路径 | 类型 | 默认值 | 示例值 | 用途与限制 |
|---|---|---|---|---|
| `launcher.terminal` | `string[]` | `[]` | `["foot", "--"]` | 为 `Terminal=true` 的条目添加参数前缀。`[]` 自动查找终端。最多 32 项，每项不超过 4096 字节，不含控制字符。首项为程序名或绝对路径，不得含 `=`。 |
| `launcher.history` | `bool` | `true` | `false` | 在 `$XDG_STATE_HOME/ses/launcher.json` 保存最多 512 个桌面 ID、次数和相对顺序，用于启动排序。关闭后保留旧文件。 |

## notifications

实际托管 D-Bus 服务需要开启 `modules.notifications` 并使用可写的真实模式。关闭弹窗不会释放总线名称。

| TOML 路径 | 类型 | 默认值 | 示例值 | 用途与限制 |
|---|---|---|---|---|
| `notifications.historyLimit` | `int` | `50` | `30` | 1–200 条。限制内存中活跃及保留的已过期通知总数。优先移除最旧条目。 |
| `notifications.timeoutMs` | `int` | `5000` | `3500` | 500–60000 毫秒。默认过期时间及弹窗时长上限。客户端指定的过期时间优先。紧急和常驻通知无默认过期时间。 |
| `notifications.quiet` | `bool` | `false` | `true` | 启动时进入勿扰模式。重载时改动此值会重设临时选择，仍保留历史。 |
| `notifications.popups` | `bool` | `true` | `false` | 允许在非勿扰状态下弹窗。关闭后即使退出勿扰模式，也只保留历史。 |

## tray

在可写的真实模式下开启 `modules.tray`，且托盘可见时生效。

| TOML 路径 | 类型 | 默认值 | 示例值 | 用途与限制 |
|---|---|---|---|---|
| `tray.maxItems` | `int` | `64` | `6` | 1–64 个图标。设置折叠前可见的应用图标数上限。空间不足时可能进一步减少。 |

## clipboard

要求在可写的真实模式下开启 `modules.clipboard`。更改这些设置会清空内存历史。显式敏感标记始终有效。

| TOML 路径 | 类型 | 默认值 | 示例值 | 用途与限制 |
|---|---|---|---|---|
| `clipboard.privacy` | `bool` | `false` | `true` | 启动时暂停记录。在剪贴板面板按 F2 切换，暂停时清空历史。保持启用时，手动暂停状态跨重载保留。 |
| `clipboard.historyLimit` | `int` | `50` | `20` | 1–200 条。限制内存中的条目数。若先达到 `maxBytes`，会提前淘汰旧条目。 |
| `clipboard.maxBytes` | `int` | `16777216` | `4194304` | 65536–67108864 字节。限制保存内容和预览的总大小。单条 UTF-8 文本最多 1 MiB，单张 PNG 或 JPEG 最多 8 MiB。 |
| `clipboard.filterSensitive` | `bool` | `true` | `true` | 过滤文本中疑似凭据和敏感数字的内容。敏感 MIME 标记始终阻止采集。复制秘密信息前请先暂停。 |
| `clipboard.shortNumberFilter` | `enum` | `"strict"` | `"otp"` | 开启 `filterSensitive` 时，`strict` 拒收单独复制的 4–8 位数字，`otp` 拒收 6 位或 8 位。`off` 仅关闭这条规则。有效的 `YYYY-MM-DD` 日期豁免。 |

## osd

需要开启 `modules.osd` 和相应数据源。隐藏顶栏不影响提示。

| TOML 路径 | 类型 | 默认值 | 示例值 | 用途与限制 |
|---|---|---|---|---|
| `osd.output` | `string` | `"active"` | `"all"` | 选择 `active`、`all` 或准确输出名。不得为空白或包含控制字符。各输出设置可进一步缩小范围。 |
| `osd.margin` | `int` | `48` | `24` | 0–4096 个逻辑像素。指定距所选边缘的距离，受可用空间限制。`center` 忽略此项。 |
| `osd.position` | `enum` | `"bottom"` | `"top-right"` | `top-left`、`top`、`top-right`、`center`、`bottom-left`、`bottom`、`bottom-right`。指定提示在输出上的位置，避开顶栏。 |
| `osd.timeoutMs` | `int` | `1500` | `1200` | 100–10000 毫秒。经过指定时间后隐藏提示。音量、静音或亮度再次改变时重新计时。 |

## wallpaper

需要开启 `modules.wallpaper`。相对路径以所选配置文件所在目录为基准。

| TOML 路径 | 类型 | 默认值 | 示例值 | 用途与限制 |
|---|---|---|---|---|
| `wallpaper.enable` | `bool` | `true` | `false` | 开启 `modules.wallpaper` 后显示背景。可通过逐屏覆盖只为一个输出启用。 |
| `wallpaper.color` | `#RRGGBB` | `"#000000"` | `"#172033"` | 填充背景以及图片周围的空白。使用六位十六进制颜色，不含透明度。 |
| `wallpaper.mode` | `enum` | `"solid"` | `"fit"` | `solid` 只用底色，`fill` 裁切铺满，`fit` 显示整张图，`center` 按原始像素居中，`tile` 从左上角平铺。启用非纯色背景时必须提供 `image`。 |
| `wallpaper.image` | `path` | `未设置` | `"desktop.png"` | 本地 PNG 或 JPEG，1 字节至 32 MiB。每边最多 8192 像素，总像素数不超过 33,554,432。`solid` 模式忽略此项。 |

## outputs

将 `<name>` 换成 `ses stats` 给出的非空白完整名称，例如 `"DP-1"`。默认值栏中的路径表示继承该字段。顶栏、OSD 和壁纸相互独立。数组会替换整个继承列表。

| TOML 路径 | 类型 | 默认值 | 示例值 | 用途与限制 |
|---|---|---|---|---|
| `outputs.<name>.osd.enable` | `bool` | `true` | `false` | 用 `false` 排除此输出。设为 `true` 时仍需开启 `modules.osd` 并匹配 `osd.output`。 |
| `outputs.<name>.osd.margin` | `int` | `osd.margin` | `24` | 0–4096 个逻辑像素。指定距所选边缘的距离，受可用空间限制。`center` 忽略此项。 |
| `outputs.<name>.osd.position` | `enum` | `osd.position` | `"top-right"` | `top-left`、`top`、`top-right`、`center`、`bottom-left`、`bottom`、`bottom-right`。指定提示在输出上的位置，避开顶栏。 |
| `outputs.<name>.wallpaper.enable` | `bool` | `wallpaper.enable` | `false` | 开启 `modules.wallpaper` 后显示背景。可通过逐屏覆盖只为一个输出启用。 |
| `outputs.<name>.wallpaper.color` | `#RRGGBB` | `wallpaper.color` | `"#172033"` | 填充背景以及图片周围的空白。使用六位十六进制颜色，不含透明度。 |
| `outputs.<name>.wallpaper.mode` | `enum` | `wallpaper.mode` | `"fit"` | `solid` 只用底色，`fill` 裁切铺满，`fit` 显示整张图，`center` 按原始像素居中，`tile` 从左上角平铺。启用非纯色背景时必须提供 `image`。 |
| `outputs.<name>.wallpaper.image` | `path` | `wallpaper.image` | `"desktop.png"` | 本地 PNG 或 JPEG，1 字节至 32 MiB。每边最多 8192 像素，总像素数不超过 33,554,432。`solid` 模式忽略此项。 |
| `outputs.<name>.enable` | `bool` | `bar.enable` | `false` | 显示顶栏。隐藏后仍可使用 IPC 面板、壁纸和 OSD。 |
| `outputs.<name>.height` | `int` | `bar.height` | `30` | 20–64 个逻辑像素。设置顶栏高度和顶部预留空间。字号保持不变。 |
| `outputs.<name>.left` | `module[]` | `bar.left` | `["workspaces", "window-title"]` | 排列左侧的 `launcher`、`workspaces` 和 `window-title`。标题占用剩余宽度。 |
| `outputs.<name>.right` | `module[]` | `bar.right` | `["audio", "control-center"]` | 排列 `control-center` 和 [controlCenter](#controlcenter) 下列出的可收纳项。空间不足时，部分项目可移入面板。 |
| `outputs.<name>.center` | `module[]` | `bar.center` | `[]` | 用 `["clock"]` 显示本地时间，或用 `[]` 留空。 |
| `outputs.<name>.iconOnly` | `module[]` | `bar.iconOnly` | `["audio", "network"]` | 隐藏指定状态项的百分比，保留图标、提示与操作。 |

## theme

字体字段接受非空白字体族名（最多 128 字节，无斜杠）或绝对路径（最多 4096 字节），不能含控制字符。环境变量只对默认字体族生效。参见[主题与导出](../integration/themes.zh-CN.md)。

| TOML 路径 | 类型 | 默认值 | 示例值 | 用途与限制 |
|---|---|---|---|---|
| `theme.preset` | `string` | `"ses"` | `"tokyo-night"` | `ses`、`material-3`、`catppuccin-latte`、`catppuccin-frappe`、`catppuccin-macchiato`、`catppuccin-mocha`、`tokyo-night`、`tokyo-night-storm`、`tokyo-night-moon`、`tokyo-night-day`。选择基础配色，然后应用 `theme.palette` 和旧版颜色覆盖。 |
| `theme.font` | `string` | `"JetBrains Mono"` | `"monospace"` | 选择正文字体。Fontconfig 可替换为其他字体族。至少需要一种可用的正文字体。默认字体可用 `SES_FONT` 指定文件。 |
| `theme.cjkFont` | `string` | `"Noto Sans CJK SC"` | `"Source Han Sans SC"` | 指定中日韩文字的备用字体。字体族无法匹配时尝试 Source Han Sans SC。默认字体可用 `SES_CJK_FONT` 指定文件。 |
| `theme.iconFont` | `string` | `"JetBrainsMono Nerd Font"` | `"Symbols Nerd Font"` | 选择图标字体。使用 `--no-icons` 时跳过。缺字时显示短标签。默认字体可用 `SES_ICON_FONT` 指定文件。 |
| `theme.mediaCover` | `path` | `未设置` | `"cover.png"` | 开启 `modules.media` 时，将本地 PNG 用作备用封面。上限为 4 MiB、2048 × 2048 像素。 |
| `theme.radius` | `int` | `0` | `0` | 0 个逻辑像素。保持直角。其他数值会被拒绝。 |

## theme.palette

颜色均为带引号的 `#RRGGBB` 字符串。表中是内置 `ses` 配色。其他预设使用各自的颜色。SES 合并覆盖项后检查对比度。

| TOML 路径 | 类型 | 默认值 | 示例值 | 用途与限制 |
|---|---|---|---|---|
| `theme.palette.background` | `#RRGGBB` | `"#000000"` | `"#0c131c"` | 顶栏底色。使用 `ses` 预设时，省略的 `surface` 也跟随此值。 |
| `theme.palette.surface` | `#RRGGBB` | `"#000000"` | `"#111c29"` | 面板和 OSD 底色。请检查正文与两种底色的对比度。 |
| `theme.palette.foreground` | `#RRGGBB` | `"#e5e5e5"` | `"#f3f5fa"` | 正文和主要图标。与两种底色和 `hover` 的对比度均须达到 4.5 比 1。 |
| `theme.palette.secondary` | `#RRGGBB` | `"#a2a2a2"` | `"#a8b8cc"` | 次要文字和静音状态。与两种底色的对比度均须达到 3 比 1。 |
| `theme.palette.accent` | `#RRGGBB` | `"#7dcfff"` | `"#83e8ca"` | 选中项和活跃控件。与两种底色的对比度均须达到 3 比 1，与 `onAccent` 须达到 4.5 比 1。 |
| `theme.palette.onAccent` | `#RRGGBB` | `"#000000"` | `"#0c131c"` | 强调色上的文字和图标。与 `accent` 的对比度须达到 4.5 比 1。 |
| `theme.palette.track` | `#RRGGBB` | `"#323232"` | `"#374259"` | 滑块轨道和仪表未填充部分。使用 `ses` 预设时，省略的 `border` 跟随此值。 |
| `theme.palette.border` | `#RRGGBB` | `"#323232"` | `"#43526c"` | 面板分隔线，包括信息中心各区域间的分隔线。 |
| `theme.palette.hover` | `#RRGGBB` | `"#161616"` | `"#233041"` | 指针悬停时的底色。与 `foreground` 的对比度须达到 4.5 比 1。 |
| `theme.palette.disabled` | `#RRGGBB` | `"#555555"` | `"#657184"` | 不可用控件及关闭状态的无线设备图标。 |
| `theme.palette.danger` | `#RRGGBB` | `"#f7768e"` | `"#ff8495"` | 紧急通知、破坏性操作和低电量提示。与两种底色的对比度均须达到 3 比 1。 |
| `theme.palette.success` | `#RRGGBB` | `"#7dcfff"` | `"#91db9e"` | 勾选状态。与两种底色的对比度均须达到 3 比 1。使用 `ses` 预设时，省略则跟随 `accent`。 |
| `theme.palette.warning` | `#RRGGBB` | `"#f7768e"` | `"#ffd99e"` | 需要注意的工作区。与两种底色的对比度均须达到 3 比 1。使用 `ses` 预设时，省略则跟随 `danger`。 |

## 旧版颜色字段

`[theme]` 下的扁平字段会覆盖 `[theme.palette]` 中对应的值。默认值栏列出对应角色。新配置请使用嵌套形式，迁移后删除旧字段。

| TOML 路径 | 类型 | 默认值 | 示例值 | 用途与限制 |
|---|---|---|---|---|
| `theme.background` | `#RRGGBB` | `theme.palette.background` | `"#0c131c"` | 顶栏底色。使用 `ses` 预设时，省略的 `surface` 也跟随此值。 |
| `theme.surface` | `#RRGGBB` | `theme.palette.surface` | `"#111c29"` | 面板和 OSD 底色。请检查正文与两种底色的对比度。 |
| `theme.foreground` | `#RRGGBB` | `theme.palette.foreground` | `"#f3f5fa"` | 正文和主要图标。与两种底色和 `hover` 的对比度均须达到 4.5 比 1。 |
| `theme.secondary` | `#RRGGBB` | `theme.palette.secondary` | `"#a8b8cc"` | 次要文字和静音状态。与两种底色的对比度均须达到 3 比 1。 |
| `theme.accent` | `#RRGGBB` | `theme.palette.accent` | `"#83e8ca"` | 选中项和活跃控件。与两种底色的对比度均须达到 3 比 1，与 `onAccent` 须达到 4.5 比 1。 |
| `theme.onAccent` | `#RRGGBB` | `theme.palette.onAccent` | `"#0c131c"` | 强调色上的文字和图标。与 `accent` 的对比度须达到 4.5 比 1。 |
| `theme.track` | `#RRGGBB` | `theme.palette.track` | `"#374259"` | 滑块轨道和仪表未填充部分。使用 `ses` 预设时，省略的 `border` 跟随此值。 |
| `theme.border` | `#RRGGBB` | `theme.palette.border` | `"#43526c"` | 面板分隔线，包括信息中心各区域间的分隔线。 |
| `theme.hover` | `#RRGGBB` | `theme.palette.hover` | `"#233041"` | 指针悬停时的底色。与 `foreground` 的对比度须达到 4.5 比 1。 |
| `theme.disabled` | `#RRGGBB` | `theme.palette.disabled` | `"#657184"` | 不可用控件及关闭状态的无线设备图标。 |
| `theme.danger` | `#RRGGBB` | `theme.palette.danger` | `"#ff8495"` | 紧急通知、破坏性操作和低电量提示。与两种底色的对比度均须达到 3 比 1。 |
| `theme.success` | `#RRGGBB` | `theme.palette.success` | `"#91db9e"` | 勾选状态。与两种底色的对比度均须达到 3 比 1。使用 `ses` 预设时，省略则跟随 `accent`。 |
| `theme.warning` | `#RRGGBB` | `theme.palette.warning` | `"#ffd99e"` | 需要注意的工作区。与两种底色的对比度均须达到 3 比 1。使用 `ses` 预设时，省略则跟随 `danger`。 |

## extensions

[附近分享示例](../../examples/nearby.toml)读取本地示例数据，不会启动发现服务。

| TOML 路径 | 类型 | 默认值 | 示例值 | 用途与限制 |
|---|---|---|---|---|
| `extensions.nearby.enable` | `bool` | `false` | `true` | 在 `modules.nearby` 允许时启用离线演示。此时必须提供有效的 `snapshot`。 |
| `extensions.nearby.snapshot` | `path` | `未设置` | `"nearby.json"` | 启用演示后读取不超过 16 KiB 的本地组件帧。参见[示例数据](../../fixtures/nearby.json)。 |

本页由 `python3 scripts/config-reference.py --write` 生成。
