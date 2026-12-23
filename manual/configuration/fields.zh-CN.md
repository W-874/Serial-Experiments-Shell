# 配置字段参考

[English](fields.md) · [手册首页](../README.zh-CN.md) · [配置路径与热重载](README.zh-CN.md) · [配置示例](cookbook.zh-CN.md) · [展开的默认值](../../examples/declarative/default.toml)

新版使用以下字段。写入布局或设置参数就会启用模块，显式关闭优先。详见[旧配置升级](README.zh-CN.md#升级旧配置)。

## 新版字段

| 字段 | 类型 | 示例 |
| --- | --- | --- |
| **`version`** | int | `2` |
| **`layout.control-center`** | module[] | `["microphone", "clipboard"]` |
| **`layout.hidden`** | module[] | `["launcher"]` |
| **`modules.clock.format`** | string | `"%H:%M"` |
| **`outputs.<name>.enable`** | bool | `false` |
| **`outputs.<name>.modules.<id>.enable`** | bool | `false` |
| **`outputs.<name>.layout.hidden`** | module[] | `["tray"]` |
| **`outputs.<name>.layout.control-center`** | module[] | `[]` |
| **`compositor.adapter`** | `enum` | `"wayland"` |
| **`modules.osd.output`** | `string` | `"all"` |
| **`modules.osd.margin`** | `int` | `24` |
| **`modules.osd.position`** | `enum` | `"top-right"` |
| **`modules.osd.timeoutMs`** | `int` | `1200` |
| **`modules.wallpaper.enable`** | `bool` | `false` |
| **`modules.wallpaper.color`** | `#RRGGBB` | `"#172033"` |
| **`modules.wallpaper.mode`** | `enum` | `"fit"` |
| **`modules.wallpaper.image`** | `path` | `"desktop.png"` |
| **`modules.launcher.terminal`** | `string[]` | `["foot", "--"]` |
| **`modules.launcher.history`** | `bool` | `false` |
| **`modules.clipboard.privacy`** | `bool` | `true` |
| **`modules.clipboard.historyLimit`** | `int` | `20` |
| **`modules.clipboard.maxBytes`** | `int` | `4194304` |
| **`modules.clipboard.filterSensitive`** | `bool` | `true` |
| **`modules.clipboard.shortNumberFilter`** | `enum` | `"otp"` |
| **`modules.tray.maxItems`** | `int` | `6` |
| **`modules.notifications.maxVisible`** | `int` | `2` |
| **`modules.notifications.historyLimit`** | `int` | `30` |
| **`modules.notifications.timeoutMs`** | `int` | `3500` |
| **`modules.notifications.quiet`** | `bool` | `true` |
| **`modules.notifications.popups`** | `bool` | `false` |
| **`services.readOnly`** | `bool` | `true` |
| **`services.externalAgents`** | `bool` | `true` |
| **`modules.network.agent`** | `bool` | `true` |
| **`modules.bluetooth.agent`** | `bool` | `true` |
| **`modules.audio.volumeLimit`** | `int` | `85` |
| **`theme.preset`** | `string` | `"tokyo-night"` |
| **`theme.palette.background`** | `#RRGGBB` | `"#0c131c"` |
| **`theme.palette.surface`** | `#RRGGBB` | `"#111c29"` |
| **`theme.palette.foreground`** | `#RRGGBB` | `"#f3f5fa"` |
| **`theme.palette.secondary`** | `#RRGGBB` | `"#a8b8cc"` |
| **`theme.palette.accent`** | `#RRGGBB` | `"#83e8ca"` |
| **`theme.palette.onAccent`** | `#RRGGBB` | `"#0c131c"` |
| **`theme.palette.track`** | `#RRGGBB` | `"#374259"` |
| **`theme.palette.border`** | `#RRGGBB` | `"#43526c"` |
| **`theme.palette.hover`** | `#RRGGBB` | `"#233041"` |
| **`theme.palette.disabled`** | `#RRGGBB` | `"#657184"` |
| **`theme.palette.danger`** | `#RRGGBB` | `"#ff8495"` |
| **`theme.palette.success`** | `#RRGGBB` | `"#91db9e"` |
| **`theme.palette.warning`** | `#RRGGBB` | `"#ffd99e"` |
| **`theme.font`** | `string` | `"monospace"` |
| **`theme.cjkFont`** | `string` | `"Source Han Sans SC"` |
| **`theme.iconFont`** | `string` | `"Symbols Nerd Font"` |
| **`theme.mediaCover`** | `path` | `"cover.png"` |
| **`theme.radius`** | `int` | `0` |
| **`theme.background`** | `#RRGGBB` | `"#0c131c"` |
| **`theme.surface`** | `#RRGGBB` | `"#111c29"` |
| **`theme.foreground`** | `#RRGGBB` | `"#f3f5fa"` |
| **`theme.secondary`** | `#RRGGBB` | `"#a8b8cc"` |
| **`theme.accent`** | `#RRGGBB` | `"#83e8ca"` |
| **`theme.onAccent`** | `#RRGGBB` | `"#0c131c"` |
| **`theme.track`** | `#RRGGBB` | `"#374259"` |
| **`theme.border`** | `#RRGGBB` | `"#43526c"` |
| **`theme.hover`** | `#RRGGBB` | `"#233041"` |
| **`theme.disabled`** | `#RRGGBB` | `"#657184"` |
| **`theme.danger`** | `#RRGGBB` | `"#ff8495"` |
| **`theme.success`** | `#RRGGBB` | `"#91db9e"` |
| **`theme.warning`** | `#RRGGBB` | `"#ffd99e"` |
| **`layout.enable`** | `bool` | `false` |
| **`layout.height`** | `int` | `30` |
| **`layout.left`** | `module[]` | `["workspaces", "window-title"]` |
| **`layout.center`** | `module[]` | `[]` |
| **`layout.right`** | `module[]` | `["audio", "control-center"]` |
| **`layout.iconOnly`** | `module[]` | `["audio", "network"]` |
| **`modules.launcher.enable`** | `bool` | `false` |
| **`modules.workspaces.enable`** | `bool` | `false` |
| **`modules.window-title.enable`** | `bool` | `false` |
| **`modules.clock.enable`** | `bool` | `false` |
| **`modules.bluetooth.enable`** | `bool` | `false` |
| **`modules.network.enable`** | `bool` | `false` |
| **`modules.audio.enable`** | `bool` | `false` |
| **`modules.brightness.enable`** | `bool` | `false` |
| **`modules.battery.enable`** | `bool` | `false` |
| **`modules.control-center.enable`** | `bool` | `false` |
| **`modules.power.enable`** | `bool` | `false` |
| **`modules.microphone.enable`** | `bool` | `false` |
| **`modules.night-light.enable`** | `bool` | `false` |
| **`modules.lock.enable`** | `bool` | `false` |
| **`modules.nearby.enable`** | `bool` | `false` |
| **`modules.calendar.enable`** | `bool` | `false` |
| **`modules.media.enable`** | `bool` | `false` |
| **`modules.notifications.enable`** | `bool` | `true` |
| **`modules.clipboard.enable`** | `bool` | `true` |
| **`modules.tray.enable`** | `bool` | `true` |
| **`modules.osd.enable`** | `bool` | `true` |
| **`modules.power-profiles.enable`** | `bool` | `true` |
| **`outputs.<name>.modules.osd.enable`** | `bool` | `false` |
| **`outputs.<name>.modules.osd.margin`** | `int` | `24` |
| **`outputs.<name>.modules.osd.position`** | `enum` | `"top-right"` |
| **`outputs.<name>.modules.wallpaper.enable`** | `bool` | `false` |
| **`outputs.<name>.modules.wallpaper.color`** | `#RRGGBB` | `"#172033"` |
| **`outputs.<name>.modules.wallpaper.mode`** | `enum` | `"fit"` |
| **`outputs.<name>.modules.wallpaper.image`** | `path` | `"desktop.png"` |
| **`outputs.<name>.layout.enable`** | `bool` | `false` |
| **`outputs.<name>.layout.height`** | `int` | `30` |
| **`outputs.<name>.layout.left`** | `module[]` | `["workspaces", "window-title"]` |
| **`outputs.<name>.layout.right`** | `module[]` | `["audio", "control-center"]` |
| **`outputs.<name>.layout.center`** | `module[]` | `[]` |
| **`outputs.<name>.layout.iconOnly`** | `module[]` | `["audio", "network"]` |

每台显示器都可以用同样的模块字段。[标准配置](../../examples/declarative/default.toml)列出各项默认值。下方保留旧版字段、取值范围和兼容说明。

## 旧版字段参考

可以直接搜索 `bar.height` 这样的完整字段名，也可以从下方跳到对应的表。在文件开头写 `bar.height = 30`，或在 `[bar]` 下写 `height = 30`，两种写法效果相同。省略的字段使用默认值。当前配置文件里的所有字段都支持热重载。

表中各行的示例值可以单独使用。`bool` 填 `true` 或 `false`。`int` 是整数，范围包含两端。字符串、路径、枚举值和 `#RRGGBB` 颜色都要加引号。`string[]` 和 `module[]` 是字符串或模块名列表，每项加引号。默认值栏写着字段名时，表示继承那一项。标为「未设置」的文件路径只在相关功能需要时填写。
[bar](#bar) · [modules](#modules) · [controlCenter](#controlcenter) · [compositor](#compositor) · [services](#services) · [launcher](#launcher) · [notifications](#notifications) · [tray](#tray) · [clipboard](#clipboard) · [osd](#osd) · [wallpaper](#wallpaper) · [outputs](#outputs) · [theme](#theme) · [theme.palette](#themepalette) · [旧版颜色字段](#旧版颜色字段) · [开发选项](#开发选项)

下面的 TOML 和 [Nix 设置](../integration/nix.zh-CN.md)会得到相同的布局和配色。把 `DP-1` 换成自己的显示器名称。

```toml
layout.right = ["audio", "control-center"]
modules.osd.enable = true
modules.osd.output = "all"
outputs."DP-1".layout.height = 30
outputs."DP-1".modules.osd.position = "top-right"
theme.palette.accent = "#83e8ca"
```

```nix
programs.ses.settings = {
  layout.right = [ "audio" "control-center" ];
  modules.osd.enable = true;
  modules.osd.output = "all";
  outputs."DP-1".layout.height = 30;
  outputs."DP-1".modules.osd.position = "top-right";
  theme.palette.accent = "#83e8ca";
};
```

## bar

每个 ID 在 `left`、`center`、`right` 中总共只能出现一次。独立列表 `iconOnly` 只接受 `network`、`audio`、`brightness`、`battery`，不能重复。禁用的模块始终隐藏。

| TOML 路径 | 类型 | 默认值 | 示例值 | 用途与限制 |
|---|---|---|---|---|
| `bar.enable` | `bool` | `true` | `false` | 显示顶栏。隐藏后仍可使用独立面板、壁纸和屏幕提示。 |
| `bar.height` | `int` | `26` | `30` | 20–64 个逻辑像素。设置顶栏高度和顶部预留空间。字号保持不变。 |
| `bar.left` | `module[]` | `["launcher", "workspaces", "window-title"]` | `["workspaces", "window-title"]` | 排列左侧的 `launcher`、`workspaces` 和 `window-title`。标题占用剩余宽度。 |
| `bar.center` | `module[]` | `["clock"]` | `[]` | 用 `["clock"]` 显示本地时间，或用 `[]` 留空。 |
| `bar.right` | `module[]` | `["bluetooth", "network", "audio", "brightness", "battery", "control-center", "power"]` | `["audio", "control-center"]` | 排列 `control-center` 和 [controlCenter](#controlcenter) 下列出的可收纳项。空间不足时，部分项目可移入面板。 |
| `bar.iconOnly` | `module[]` | `[]` | `["audio", "network"]` | 隐藏指定状态项的百分比，保留图标、提示与操作。 |

## modules

开关影响整项功能。只想去掉一个按钮，改[顶栏布局](../modules/bar.zh-CN.md)即可。各模块的面板和订阅命令见[模块索引](../modules/README.zh-CN.md)。

| TOML 路径 | 类型 | 默认值 | 示例值 | 用途与限制 |
|---|---|---|---|---|
| `modules.launcher` | `bool` | `true` | `false` | 搜索 XDG 应用和桌面操作。参见 `launcher.terminal` 与 `launcher.history`。 |
| `modules.workspaces` | `bool` | `true` | `false` | 在左侧显示工作区。切换需要合成器支持并允许写操作。 |
| `modules.window-title` | `bool` | `true` | `false` | 在顶栏左侧的剩余空间显示当前窗口的标题。没有标题或应用 ID 时留空。 |
| `modules.clock` | `bool` | `true` | `false` | 在 `bar.center` 显示本地时间 `HH:MM`。日历、媒体或通知可用时可打开信息中心。 |
| `modules.bluetooth` | `bool` | `true` | `false` | 通过 BlueZ 查看蓝牙适配器和设备。新配对可能需要 `services.bluetoothAgent` 或外部代理。 |
| `modules.network` | `bool` | `true` | `false` | 通过 NetworkManager 显示 Wi-Fi 状态和网络。认证设置见 `services.networkAgent`。 |
| `modules.audio` | `bool` | `true` | `false` | 显示 PulseAudio 兼容服务提供的输出设备和应用音频流。`services.volumeLimit` 限制音量请求。 |
| `modules.brightness` | `bool` | `true` | `false` | 读取系统背光并通过 logind 调节。没有设备时图标变暗。最低可调至 5%。 |
| `modules.battery` | `bool` | `true` | `false` | 在受支持的硬件上通过 UPower 显示电量和警告。启用 `modules.power-profiles` 可选择电源模式。 |
| `modules.control-center` | `bool` | `true` | `false` | 按 `controlCenter` 设置收纳可用操作。没有内容时隐藏顶栏按钮。 |
| `modules.power` | `bool` | `true` | `false` | 打开会话菜单。执行操作需要 logind 支持、相应权限和用户确认。 |
| `modules.microphone` | `bool` | `true` | `false` | 使用 PulseAudio 兼容服务控制输入静音。只读模式禁止切换。 |
| `modules.display` | `bool` | `true` | `false` | 提示到合成器中调整显示器设置。 |
| `modules.keyboard` | `bool` | `true` | `false` | 提示到合成器中调整键盘布局和快捷键。 |
| `modules.lock` | `bool` | `true` | `false` | 确认后通过 logind 请求锁定会话。需要可信锁屏器处理信号。 |
| `modules.calendar` | `bool` | `true` | `false` | 在信息中心显示日历。无论顶栏布局如何，都可用 `ses open calendar` 单独打开。 |
| `modules.media` | `bool` | `true` | `false` | 在信息中心或媒体面板显示 MPRIS 曲目。可用操作取决于播放器能力。 |
| `modules.notifications` | `bool` | `false` | `true` | 会话总线名称空闲时托管桌面通知。其他通知服务退出后可能接管。 |
| `modules.clipboard` | `bool` | `false` | `true` | 在内存里保留复制记录。需要有名称的 Wayland 连接和数据控制协议。暂停记录见 `clipboard.privacy`。 |
| `modules.tray` | `bool` | `false` | `true` | 托管 StatusNotifier 项。可将 `tray` 放入 `bar.right`，或收纳到控制中心。 |
| `modules.osd` | `bool` | `false` | `true` | 音频、麦克风或亮度等已启用来源发生变化时显示屏幕提示。首次读取不弹出。 |
| `modules.wallpaper` | `bool` | `false` | `true` | 在 `wallpaper.enable` 已开启的屏幕上显示壁纸。 |
| `modules.power-profiles` | `bool` | `false` | `true` | 通过电源模式服务切换模式，也可在电池面板中查看。 |

## controlCenter

开启 `modules.control-center` 后，面板内每个可用项最多出现一次。三个列表接受相同的模块名。日常控件的默认收纳顺序为 `bluetooth`、`network`、`audio`、`brightness`、`battery`、`power`、`microphone`、`display`、`keyboard`、`lock`、`tray`、`clipboard`。默认固定列表还包含仅在[开发环境](../development/testing.zh-CN.md)中可用的 `night-light`。

想让控制中心隐藏麦克风，可以在 `[controlCenter]` 下同时写入 `pinned = ["display", "keyboard", "lock"]` 和 `exclude = ["microphone"]`。同一项不能既固定又排除。只取消固定，自动收纳仍可能把它加回来。

| TOML 路径 | 类型 | 默认值 | 示例值 | 用途与限制 |
|---|---|---|---|---|
| `controlCenter.autoCollect` | `bool` | `true` | `false` | 自动收纳各屏顶栏上看不到的可用项。关闭后只保留固定项。 |
| `controlCenter.pinned` | `module[]` | `["microphone", "night-light", "display", "keyboard", "lock"]` | `["microphone", "lock"]` | 按此顺序固定可用项，关闭自动收纳后仍保留。已显示的托盘留在顶栏上。 |
| `controlCenter.exclude` | `module[]` | `[]` | `["network"]` | 从控制中心隐藏这些项目，顶栏不受影响。同一项不能再写进 `pinned`。 |
| `controlCenter.order` | `module[]` | `[]` | `["network", "audio"]` | 自动收纳时优先按此顺序排列。其余项目按上方顺序追加。 |

## compositor

显示器排列、缩放和快捷键仍在[合成器](../integration/compositors.zh-CN.md)里设置。

| TOML 路径 | 类型 | 默认值 | 示例值 | 用途与限制 |
|---|---|---|---|---|
| `compositor.adapter` | `enum` | `"auto"` | `"wayland"` | `auto`、`niri`、`wayland`。选择从哪里读取工作区、标题和焦点。`auto` 先尝试已存在的绝对路径 `NIRI_SOCKET`，失败后用通用 Wayland。`niri` 会重试绝对路径，没有绝对路径时使用 Wayland。 |

## services

只读模式优先于代理设置。请勿在配置文件内填写密码、令牌或 PIN。

| TOML 路径 | 类型 | 默认值 | 示例值 | 用途与限制 |
|---|---|---|---|---|
| `services.readOnly` | `bool` | `false` | `true` | 禁止调节设备、执行会话操作、切换工作区和启动应用。代理、通知、托盘和剪贴板记录也会关闭。热重载后 `--read-only` 仍然优先。 |
| `services.externalAgents` | `bool` | `false` | `true` | 允许依赖外部认证代理的 Wi-Fi 和蓝牙操作。需自行运行相应代理。 |
| `services.networkAgent` | `bool` | `false` | `true` | 网络面板打开时，允许 SES 临时为选定网络处理 NetworkManager 凭据提示。 |
| `services.bluetoothAgent` | `bool` | `false` | `true` | 配对和批准服务时允许 SES 临时处理 BlueZ 提示。SES 不请求成为默认代理。 |
| `services.volumeLimit` | `int` | `100` | `85` | 1–100%。限制 SES 发出的音量请求，包括应用音频流。其他客户端仍可调整音量。 |

## launcher

启用 `modules.launcher` 后，下次打开[应用启动器](../modules/launcher.zh-CN.md)时使用这些设置。

| TOML 路径 | 类型 | 默认值 | 示例值 | 用途与限制 |
|---|---|---|---|---|
| `launcher.terminal` | `string[]` | `[]` | `["foot", "--"]` | 为 `Terminal=true` 的条目添加参数前缀。`[]` 自动查找终端。最多 32 项，每项不超过 4096 字节，不含控制字符。首项为程序名或绝对路径，不得含 `=`。 |
| `launcher.history` | `bool` | `true` | `false` | 在 `$XDG_STATE_HOME/ses/launcher.json` 保存最多 512 个桌面 ID、次数和相对顺序，用于启动排序。关闭后保留旧文件。 |

## notifications

需要开启 `modules.notifications` 并退出只读模式。关闭弹窗后，[通知服务](../modules/notifications.zh-CN.md)仍然运行。

| TOML 路径 | 类型 | 默认值 | 示例值 | 用途与限制 |
|---|---|---|---|---|
| `notifications.maxVisible` | `int` | `3` | `2` | 1–6 条。同时弹出的通知上限，其余通知依次排队。 |
| `notifications.historyLimit` | `int` | `50` | `30` | 1–200 条。限制内存里的通知总数。先删最旧的过期通知，再删最旧的有效通知。 |
| `notifications.timeoutMs` | `int` | `5000` | `3500` | 500–60000 毫秒。默认过期时间及弹窗时长上限。客户端指定的过期时间优先。紧急和常驻通知无默认过期时间。 |
| `notifications.quiet` | `bool` | `false` | `true` | 启动时进入勿扰模式。重载时改动此值会重设临时选择，仍保留历史。 |
| `notifications.popups` | `bool` | `true` | `false` | 允许在非勿扰状态下弹窗。关闭后即使退出勿扰模式，也只保留历史。 |

## tray

需要开启 `modules.tray` 并退出只读模式。[系统托盘](../modules/tray.zh-CN.md)里没有应用时不占空间。

| TOML 路径 | 类型 | 默认值 | 示例值 | 用途与限制 |
|---|---|---|---|---|
| `tray.maxItems` | `int` | `64` | `6` | 1–64 个图标。设置折叠前可见的应用图标数上限。空间不足时可能进一步减少。 |

## clipboard

需要开启 `modules.clipboard` 并退出只读模式。修改敏感内容过滤规则会清空[剪贴板历史](../modules/clipboard.zh-CN.md)。带敏感标记的内容始终会跳过。

| TOML 路径 | 类型 | 默认值 | 示例值 | 用途与限制 |
|---|---|---|---|---|
| `clipboard.privacy` | `bool` | `false` | `true` | 启动时暂停记录。在剪贴板面板按 F2 切换，暂停时隐藏历史。保持启用时，手动暂停状态跨重载保留。 |
| `clipboard.historyLimit` | `int` | `50` | `20` | 1–200 条。限制内存中的条目数。若先达到 `maxBytes`，会先删除较旧的记录。 |
| `clipboard.maxBytes` | `int` | `16777216` | `4194304` | 65536–67108864 字节。限制保存内容和预览的总大小。单条 UTF-8 文本最多 1 MiB，单张 PNG 或 JPEG 最多 8 MiB。 |
| `clipboard.filterSensitive` | `bool` | `true` | `true` | 过滤文本中疑似凭据和敏感数字的内容。敏感 MIME 标记始终阻止采集。复制敏感信息前可以按 F2 暂停。 |
| `clipboard.shortNumberFilter` | `enum` | `"strict"` | `"otp"` | 开启 `filterSensitive` 时，`strict` 拒收单独复制的 4–8 位数字，`otp` 拒收 6 位或 8 位。`off` 仅关闭这条规则。有效的 `YYYY-MM-DD` 日期豁免。 |

## osd

需要开启 `modules.osd` 和相应数据源。隐藏顶栏不影响提示。

| TOML 路径 | 类型 | 默认值 | 示例值 | 用途与限制 |
|---|---|---|---|---|
| `osd.output` | `string` | `"active"` | `"all"` | 选 `active`、`all` 或显示器的完整名称。不能留空或含控制字符。还可以单独排除某些屏幕。 |
| `osd.margin` | `int` | `48` | `24` | 0–4096 个逻辑像素。指定距所选边缘的距离，受可用空间限制。`center` 忽略此项。 |
| `osd.position` | `enum` | `"bottom"` | `"top-right"` | `top-left`、`top`、`top-right`、`center`、`bottom-left`、`bottom`、`bottom-right`。提示在屏幕上的位置，会避开顶栏。 |
| `osd.timeoutMs` | `int` | `1500` | `1200` | 100–10000 毫秒。经过指定时间后隐藏提示。音量、静音或亮度再次改变时重新计时。 |

## wallpaper

需要开启 `modules.wallpaper`。相对路径以所选配置文件所在目录为基准。

| TOML 路径 | 类型 | 默认值 | 示例值 | 用途与限制 |
|---|---|---|---|---|
| `wallpaper.enable` | `bool` | `true` | `false` | 默认已开启。设为 `false` 会关闭所有未单独指定此项的屏幕上的壁纸。 |
| `wallpaper.color` | `#RRGGBB` | `"#000000"` | `"#172033"` | 填充背景以及图片周围的空白。使用六位十六进制颜色，不含透明度。 |
| `wallpaper.mode` | `enum` | `"solid"` | `"fit"` | `solid` 只用底色，`fill` 裁切铺满，`fit` 显示整张图，`center` 按原始像素居中，`tile` 从左上角平铺。启用非纯色背景时必须提供 `image`。 |
| `wallpaper.image` | `path` | `未设置` | `"desktop.png"` | 本地 PNG 或 JPEG，1 字节至 32 MiB。每边最多 8192 像素，总像素数不超过 33,554,432。`solid` 模式忽略此项。 |

## outputs

将 `<name>` 换成 `ses stats` 给出的非空白完整名称，例如 `"DP-1"`。默认值栏中的路径表示继承该字段。顶栏、OSD 和壁纸相互独立。数组会替换整个继承列表。

| TOML 路径 | 类型 | 默认值 | 示例值 | 用途与限制 |
|---|---|---|---|---|
| `outputs.<name>.osd.enable` | `bool` | `true` | `false` | 设为 `false` 时，这块屏幕不显示提示。设为 `true` 时仍需开启 `modules.osd` 并匹配 `osd.output`。 |
| `outputs.<name>.osd.margin` | `int` | `osd.margin` | `24` | 0–4096 个逻辑像素。指定距所选边缘的距离，受可用空间限制。`center` 忽略此项。 |
| `outputs.<name>.osd.position` | `enum` | `osd.position` | `"top-right"` | `top-left`、`top`、`top-right`、`center`、`bottom-left`、`bottom`、`bottom-right`。提示在屏幕上的位置，会避开顶栏。 |
| `outputs.<name>.wallpaper.enable` | `bool` | `wallpaper.enable` | `false` | 只覆盖这一块屏幕上的 `wallpaper.enable`。需要开启 `modules.wallpaper`。 |
| `outputs.<name>.wallpaper.color` | `#RRGGBB` | `wallpaper.color` | `"#172033"` | 填充背景以及图片周围的空白。使用六位十六进制颜色，不含透明度。 |
| `outputs.<name>.wallpaper.mode` | `enum` | `wallpaper.mode` | `"fit"` | `solid` 只用底色，`fill` 裁切铺满，`fit` 显示整张图，`center` 按原始像素居中，`tile` 从左上角平铺。启用非纯色背景时必须提供 `image`。 |
| `outputs.<name>.wallpaper.image` | `path` | `wallpaper.image` | `"desktop.png"` | 本地 PNG 或 JPEG，1 字节至 32 MiB。每边最多 8192 像素，总像素数不超过 33,554,432。`solid` 模式忽略此项。 |
| `outputs.<name>.enable` | `bool` | `bar.enable` | `false` | 显示顶栏。隐藏后仍可使用独立面板、壁纸和屏幕提示。 |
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
| `theme.iconFont` | `string` | `"JetBrainsMono Nerd Font"` | `"Symbols Nerd Font"` | 选择图标字体。缺字时显示短标签。默认字体可用 `SES_ICON_FONT` 指定文件。 |
| `theme.mediaCover` | `path` | `未设置` | `"cover.png"` | 开启 `modules.media` 时，将本地 PNG 用作备用封面。上限为 4 MiB、2048 × 2048 像素。 |
| `theme.radius` | `int` | `0` | `0` | 0 个逻辑像素。保持直角。其他数值会被拒绝。 |

## theme.palette

颜色均为带引号的 `#RRGGBB` 字符串。表中是内置 `ses` 配色。其他预设使用各自的颜色。SES 合并覆盖项后检查对比度。

| TOML 路径 | 类型 | 默认值 | 示例值 | 用途与限制 |
|---|---|---|---|---|
| `theme.palette.background` | `#RRGGBB` | `"#000000"` | `"#0c131c"` | 顶栏底色。使用 `ses` 预设时，省略的 `surface` 也跟随此值。 |
| `theme.palette.surface` | `#RRGGBB` | `"#000000"` | `"#111c29"` | 面板和屏幕提示的底色。正文需要在两种底色上都能看清。 |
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
| `theme.surface` | `#RRGGBB` | `theme.palette.surface` | `"#111c29"` | 面板和屏幕提示的底色。正文需要在两种底色上都能看清。 |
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

## 开发选项

这里列出兼容的开发字段。使用方法和示例见[开发指南](../development/testing.zh-CN.md)。

| TOML 路径 | 类型 | 默认值 | 示例值 | 用途与限制 |
|---|---|---|---|---|
| `modules.night-light` | `bool` | `true` | `false` | 只在开发环境中显示，不会调节屏幕色温。 |
| `modules.nearby` | `bool` | `true` | `false` | 允许显示本地列表。还要打开 `extensions.nearby.enable` 才会显示。没有设备发现或文件传输功能。 |
| `extensions.nearby.enable` | `bool` | `false` | `true` | 载入 `modules.nearby` 的本地列表，需指定 `snapshot`。 |
| `extensions.nearby.snapshot` | `path` | `未设置` | `"nearby.json"` | 本地 JSON 文件，最大 16 KiB。路径相对于配置目录，也可以用绝对路径。 |

<!-- Generated by scripts/config-reference.py. -->
