# 配置 SES

[English](README.md) · [全部字段、类型与默认值](fields.md) · [配置食谱](#配置食谱)

先用一份小配置试试。这条顶栏显示工作区、时间、音量和电池。点击时间打开信息中心。蓝牙仍可通过 `ses open bluetooth` 访问。

```toml
[bar]
left = ["workspaces"]
center = ["clock"]
right = ["audio", "battery"]

[modules]
launcher = false
control-center = false
```

在仓库根目录运行，确保能从 PATH 找到 `ses`。第一条命令只检查文件。第二条命令在当前 Wayland 显示上绘制顶栏，使用真实读数并禁用控制。

```sh
ses check-config --config examples/configs/minimal.toml
ses daemon --read-only --config examples/configs/minimal.toml
```

## 配置文件选择、校验与重载

- `--config FILE` 只读取指定文件。否则 SES 依次在 `$XDG_CONFIG_HOME`（通常为 `~/.config`）和 `$XDG_CONFIG_DIRS` 的各个目录（通常为 `/etc/xdg`）中查找 `ses/config.toml`。仅读取第一份存在的文件。都找不到时使用内置值。显式指定的文件缺失、链接失效或文件不可读时会报错。
- 使用不超过 1 MiB 的 UTF-8 普通文件，支持符号链接。相对素材路径基于所选 TOML 路径的父目录。字体路径必须为绝对路径。路径不展开 `~` 或环境变量。
- 除启用特定功能所需的素材外，所有表和字段均可省略。名称区分大小写。数组整体替换，空数组也有效。下文范围均含两端。未知键、重复 TOML 定义、非法值及布局冲突会导致整份文件被拒绝，禁用模块的参数也须合法。`check-config` 还会检查已启用的快照、封面以及壁纸解码。查找字体要等到创建渲染器时。
- SES 监听所选路径上的写入、替换和符号链接更新。下列设置均支持热重载。原地修改图片后或监听失效时执行 `ses reload`。改用其他配置路径需重启。校验失败继续使用原配置。单独调整主题会保留当前面板，其他配置变化会收起面板并更新服务订阅。
- 排错时查看守护进程所在终端、`ses stats` 和 `ses get audio --json`。TOML 不提供日志级别开关。禁用模块会拒绝请求。已启用的模块也可能仍在加载、暂不可用、硬件不支持或出现错误。只读模式允许查看并限制操作。模拟模式使用模拟数据和动作。即使已启用，有些服务也会等到顶栏、面板、OSD 或 IPC 客户端需要时才开始工作。

测试时可在同一显示上的另一终端运行以下命令。

```sh
ses stats
ses open hub
ses reload
ses close
ses quit
```

### 映射到 Nix

NixOS 与 Home Manager 模块都在 `programs.ses.settings` 下接受相同的字段路径。给字符串加引号，列表项之间不加逗号，输出名建议加引号。只需声明要覆盖的字段。可再分发的素材可使用 Nix 路径。请勿把凭据与私人文件写入 Nix store。

```nix
programs.ses.settings = {
  bar.left = [ "workspaces" ];
  bar.center = [ "clock" ];
  bar.right = [ "audio" "battery" ];
  modules.launcher = false;
  modules.control-center = false;
};
```

## 顶栏与输出

`[bar]` 设置屏幕顶部的栏。`enable = false` 不影响 CLI 面板、壁纸或 OSD。`height` 为 20–64 个逻辑像素。间距、字号、顶部位置和本地 24 小时制时钟 `HH:MM` 固定。请在合成器中设置输出布局、缩放和全局快捷键。每个输出独立计算顶栏布局。

| 数组 | 可选项，按配置顺序显示 |
|---|---|
| `left` | `launcher`、`workspaces`、`window-title` 可任意排序，标题占剩余宽度。 |
| `center` | `["clock"]` 或 `[]` |
| `right` | `control-center` 和下文任意可收纳项 |
| `iconOnly` | `network`、`audio`、`brightness`、`battery`。隐藏百分比并保留提示与操作。 |

每个模块在三个区域中最多出现一次。`iconOnly` 是单独的无重复列表。空间不足时，SES 依次压缩托盘间距、折叠托盘图标、从左到右隐藏百分比，最后才移去整个动作入口。一至三位百分比按钮分别占 50、58、66 个逻辑像素。纯图标按钮占 35 个逻辑像素。

`[outputs."DP-1"]` 可覆盖以上六个顶栏字段中的任意项。使用 `ses stats` 报告的完整非空输出名。未匹配的输出沿用全局顶栏。嵌套的 `osd` 和 `wallpaper` 表分别覆盖对应功能。

```toml
[bar]
iconOnly = ["audio", "network"]

[outputs."DP-1"]
height = 30
iconOnly = []

[outputs."HDMI-A-1"]
enable = false
```

### 控制中心

可收纳 ID 的默认顺序为 `bluetooth`、`network`、`audio`、`brightness`、`battery`、`power`、`nearby`、`microphone`、`night-light`、`display`、`keyboard`、`lock`、`tray` 和 `clipboard`。

`[controlCenter]` 的 `pinned` 指定固定项。`autoCollect` 自动加入顶栏上看不到的可用项。`order` 用于指定哪些自动收纳项排在前面。`exclude` 排除指定项，与 `pinned` 不得重叠。以上列表只接受可收纳 ID。每项在面板中只出现一次，已经在顶栏显示的托盘会留在顶栏。没有内容时隐藏控制中心按钮。要彻底关掉某项功能，在 `[modules]` 中将其设为 `false`。

```toml
[bar]
right = ["audio", "control-center"]

[controlCenter]
autoCollect = true
pinned = ["microphone", "lock"]
order = ["network", "bluetooth"]
exclude = ["keyboard", "display"]
```

## 模块、硬件与权限

`[modules]` 中每个 [ID](fields.md) 都接受布尔值。是否启用与放在何处可以分别决定。需显式启用的六项为 `notifications`、`tray`、`clipboard`、`osd`、`wallpaper` 和 `power-profiles`。`nearby` 演示另有开关。设备偏好、账户数据与权限由各自的服务管理。

| ID | 功能及依赖 |
|---|---|
| `workspaces`、`window-title` | 根据适配器显示。缺少对应能力时隐藏。切换工作区要求目标允许激活且有写权限。 |
| `clock`、`calendar`、`media` | 日历、媒体、通知中至少一项可用时，点击时间打开信息中心。方向键可以换月。MPRIS 播放器按能力提供播放、定位与曲目信息。 |
| `audio`、`microphone` | 使用 PulseAudio 或 PipeWire Pulse 等兼容服务。音频面板可选择设备、调整音频流，麦克风入口切换静音。 |
| `brightness` | 读取系统背光，通过 logind 调节，最低 5%。没有背光设备时，默认顶栏保留灰色图标，不显示百分比，面板提示设备不可用。设置 `modules.brightness = false` 可隐藏入口。不提供外接显示器 DDC 控制。 |
| `battery`、`power-profiles` | UPower 报告电量及警告。无警告级别时将 20% 及以下视为低电量。电源模式依赖单独的配置文件服务，启用后电池面板也可显示可用模式。 |
| `network`、`bluetooth` | 使用 NetworkManager Wi-Fi 与 BlueZ。已有配置或配对可能就足够了。建立新连接前参阅下文的代理策略。信任操作单独确认。无线设备关掉时仍可能显示开启入口。 |
| `power`、`lock` | 会话菜单与锁定使用 logind。每次操作都需确认，关闭面板不能撤回已提交的动作。锁定需要可信锁屏器监听会话锁定信号，依赖此功能前请单独验证。 |
| `night-light`、`display`、`keyboard` | 夜间色温仅支持模拟开关。另两项说明如何找到合成器设置。 |
| `nearby` | 仅供离线演示。设置 `extensions.nearby.enable = true`，并用 `extensions.nearby.snapshot` 指定不超过 16 KiB 的本地组件帧。见[示例](../../examples/nearby.toml)。不发现设备或传输文件。 |

`compositor.adapter` 接受 `"auto"`、`"niri"` 或 `"wayland"`。自动模式会尝试 `NIRI_SOCKET` 指定的、已存在的绝对套接字路径，首次握手失败则降级。显式选择 niri 后，即使绝对路径暂不可用也会重试。没有绝对套接字路径时使用通用 Wayland。通用适配器独立探测 `ext-workspace-v1` 与 `zwlr-foreign-toplevel-management-v1`。

```toml
[compositor]
adapter = "auto"

[services]
readOnly = false
volumeLimit = 85
externalAgents = true
networkAgent = false
bluetoothAgent = true
```

- `services.readOnly` 阻止真实控制、工作区切换及应用启动。SES 不会注册凭据代理、接管通知或托盘，也不会监听剪贴板。壁纸和 OSD 仍可能出现。命令行指定 `--read-only` 后，重载也不能关闭只读模式。
- `volumeLimit` 将 SES 发出的音量请求上限设为 1–100%。其他客户端仍可设定不同音量。
- `externalAgents` 允许依赖现有代理的操作。`networkAgent` 和 `bluetoothAgent` 分别允许 SES 在对应面板上临时处理指定目标的认证。关闭面板会取消提示，已发送给系统的操作仍可能完成。示例沿用外部 Wi-Fi 代理，在 SES 中处理蓝牙提示。请勿把密码、令牌或 PIN 写入配置。

## 启动器与输入法

`modules.launcher` 启用应用搜索和桌面操作。用 `ses toggle launcher` 打开。真实索引遵循 XDG 应用目录和语言环境。方向键选择，回车启动，Tab 打开动作，Esc 返回。Fcitx5/Rime 需要运行启用 Wayland 前端的输入法，合成器需提供 text-input-v3。在 Fcitx5 中选用 Rime。预编辑时查看候选，提交后才更新搜索结果。请使用可信的输入法。

```toml
[launcher]
terminal = ["foot", "--"]
history = false
```

`terminal` 为 `Terminal=true` 的桌面项指定参数前缀。首项是程序名或可执行文件绝对路径，不能包含 `=`。最多 32 个字符串，每项最多 4096 字节，均不得含控制字符。只使用可信程序和桌面项。SES 不提供通用命令钩子。空列表会依次查找 `xdg-terminal-exec`、`foot`、`alacritty`、`kitty`、`wezterm`、`gnome-terminal`、`konsole` 和 `xterm`。缺少终端时在启动应用时报错。

`history` 在 `$XDG_STATE_HOME/ses/launcher.json`（通常为 `~/.local/state/ses/launcher.json`）保存最多 512 个桌面 ID、次数与相对顺序。不会写入查询或参数。关闭记录后停止读写，保留原文件。

## 后台服务

只启用希望由 SES 提供的功能。隐藏顶栏后这些设置仍然生效。

```toml
[modules]
notifications = true
tray = true
clipboard = true

[notifications]
historyLimit = 40
timeoutMs = 3500
quiet = false
popups = true

[tray]
maxItems = 6

[clipboard]
privacy = true
historyLimit = 20
maxBytes = 4194304
filterSensitive = true
shortNumberFilter = "otp"
```

### 通知与托盘

SES 只在 `org.freedesktop.Notifications` 空闲时申请该名称。原服务退出后 SES 可能接管。若想始终使用其他服务，请保持 `modules.notifications = false`。`historyLimit` 在内存中保留 1–200 条活跃或已过期通知。`timeoutMs`（500–60000 毫秒）给出默认过期时间与弹窗时长上限。客户端可指定过期时间或要求永不过期。紧急和常驻通知无默认过期时间。只有原客户端连接才能替换活跃 ID。没有替换 ID 的重复消息分别计数。

`quiet` 为真时初始进入勿扰模式。重载时改动这个值会重设临时选择。`popups = false` 在任何勿扰状态下一律禁用弹窗。两者均保留历史。托盘优先使用已有 StatusNotifierWatcher。`tray.maxItems` 设置折叠前最多显示 1–64 个应用图标。禁用 `modules.tray` 可避免重复托管。

### 剪贴板

使用有名称并支持 ext 或 wlroots 数据控制协议的 Wayland 显示。只有在真实可写模式下启用 `modules.clipboard` 且关闭隐私模式时，SES 才监听首个座席的普通剪贴板。忽略初始内容。`privacy = true` 表示初始暂停。面板中按 F2 切换暂停，进入暂停时清空历史。F3 清空全部条目。模块保持启用时，手动暂停会跨重载保留。

- `historyLimit` 允许 1–200 条，`maxBytes` 设置含预览在内的保存预算，为 65536–67108864 字节。超限先淘汰最旧条目。单条 UTF-8 文本最多 1 MiB，PNG 或 JPEG 最多 8 MiB。修改剪贴板设置、连接中断、禁用模块或退出均会清空内存历史。
- 带敏感 MIME 标记的内容始终拒收。`filterSensitive` 额外检测文本中的凭据与数字。`shortNumberFilter` 仅在启用这些规则时作用于单独复制的短数字。`"strict"` 拒收 4–8 位，`"otp"` 拒收 6 或 8 位，`"off"` 只关闭这条规则。合法的 `YYYY-MM-DD` 日期豁免。过滤可能漏掉敏感内容，请在复制前暂停。其他剪贴板管理器的记录独立存在。

## 壁纸与 OSD

```toml
[modules]
wallpaper = true
osd = true

[wallpaper]
mode = "solid"
color = "#172033"

[outputs."DP-1".wallpaper]
color = "#10151a"

[osd]
output = "all"
position = "bottom"
timeoutMs = 1500
margin = 48

[outputs."DP-1".osd]
position = "top-right"
margin = 24
```

启用模块后，`wallpaper.enable` 决定默认是否显示壁纸。四个壁纸字段均可按输出覆盖。`color` 是 `#RRGGBB` 底色。`mode = "solid"` 会忽略 `image`，其他模式需要本地 PNG 或 JPEG。`"fill"` 裁切铺满，`"fit"` 显示整张图片，`"center"` 按原始像素居中，`"tile"` 从左上角平铺。文件大小须为 1 字节至 32 MiB，每边不超过 8192 像素，总像素数不超过 33,554,432。缺少文件会拒绝配置。运行时解码失败保留原壁纸，首次加载失败则显示底色。请避免多个程序竞争背景图层。

启用的音量、静音和背光状态变化会触发 OSD，外部调节也能触发，首次读取不弹出。`osd.output` 接受 `"active"`、`"all"` 或精确输出名。活动输出依次参考已确认的焦点、已打开的面板、最近指针交互和首屏。`timeoutMs` 为 100–10000 毫秒。`position` 接受 `"top-left"`、`"top"`、`"top-right"`、`"center"`、`"bottom-left"`、`"bottom"` 或 `"bottom-right"`。`margin` 为 0–4096 个逻辑像素，实际受可用空间限制。每个输出可覆盖 `position` 或 `margin`，或通过 `osd.enable = false` 排除该屏。局部覆盖不会扩大全局选定范围。

## 主题和字体

`theme.preset` 可选 `ses`、`material-3`、`catppuccin-latte`、`catppuccin-frappe`、`catppuccin-macchiato`、`catppuccin-mocha`、`tokyo-night`、`tokyo-night-storm`、`tokyo-night-moon` 或 `tokyo-night-day`。每个角色先取预设，再由 `theme.palette`、最后由旧版 `theme` 下的同名扁平字段覆盖。迁移时把旧颜色键移至 `[theme.palette]`，删除原键以免覆盖新值。

```toml
[theme]
preset = "ses"
font = "JetBrains Mono"
cjkFont = "Noto Sans CJK SC"
iconFont = "JetBrainsMono Nerd Font"

[theme.palette]
accent = "#83e8ca"
onAccent = "#0c131c"
```

- 颜色使用 `#RRGGBB`。`background` 和 `surface` 用于基础背景与面板，`foreground` 和 `secondary` 用于正文与次要文字，`accent` 表示强调，`onAccent` 用于强调色上的文字。`track`、`border`、`hover` 和 `disabled` 控制轨道、边框、悬停和禁用状态。`danger`、`success` 和 `warning` 表达状态。选用 `ses` 时，省略的 `surface`、`border`、`success` 和 `warning` 分别跟随 `background`、`track`、`accent` 和 `danger`。
- 正文对两种背景与悬停色、强调色对强调色上的文字，最低对比度均为 4.5 比 1。强调色、次要文字、危险色、成功色与警告色对两种背景均须达到 3 比 1。`theme.radius` 只能为 0。
- `font`、`cjkFont` 和 `iconFont` 接受非空字体族名（最多 128 字节，无斜杠）或绝对路径（最多 4096 字节）。均不得包含控制字符。通过 `fc-match` 查找字体族。选用默认字体族时，也可分别使用 `SES_FONT`、`SES_CJK_FONT` 和 `SES_ICON_FONT` 指向已安装文件。正文字体允许替代，至少需要一个可用的正文字体。中文还会尝试 Source Han Sans SC。图标缺字时用短标签回退，可通过 `--no-icons` 预览。已启用的字体显式路径无效会导致加载失败。更换字体文件时请修改所选路径。
- `theme.mediaCover` 在启用媒体时可指定本地 PNG 备用封面，最多 4 MiB、2048 × 2048 像素。真实 MPRIS 服务还可以提供本地封面。SES 不下载远程封面。

## 配置食谱

选一份文件，先运行 `ses check-config --config FILE`，再运行 `ses daemon --config FILE`。预览时可加 `--mock`。模拟模式跳过本机应用索引、托盘托管与剪贴板历史。以可写模式启动前请核对后台角色。

| 场景 | 完整文件与调整建议 |
|---|---|
| 只显示时间 | [纯时钟](../../examples/configs/clock.toml)仅保留点击时钟打开的日历。 |
| 轻量顶栏 | [精简版](../../examples/configs/minimal.toml)显示工作区、电池和音量。 |
| 笔记本电脑 | [笔记本](../../examples/configs/laptop.toml)增加亮度、电源模式和 OSD。 |
| 台式工作站 | [工作站](../../examples/configs/workstation.toml)省略笔记本专用控件。 |
| 独立桌面 | [完整桌面](../../examples/configs/desktop.toml)含通知、托盘、壁纸和初始暂停的剪贴板。 |
| 独立面板 | [面板](../../examples/configs/panels.toml)初始为只读且没有顶栏，可试 `ses open audio`。 |
| 保留其他启动器和通知服务 | [共存](../../examples/configs/coexist.toml)由原有 Shell 处理后台功能。 |
| 多显示器 | [分屏](../../examples/configs/displays.toml)按输出设置顶栏和 OSD，请替换为实际接口名。 |
| HiDPI 与分数缩放 | [高分屏](../../examples/configs/hidpi.toml)调整逻辑高度与标签密度，请在合成器中选择缩放。 |
| 中文输入 | [中文](../../examples/configs/zh-CN.toml)为运行 Fcitx5/Rime 的会话指定中文字体。 |
| 自定义颜色 | [调色板](../../examples/configs/palette.toml)覆盖部分角色。 |
| 外部终端 | [终端](../../examples/configs/terminal.toml)选择 Foot 与外部凭据代理。 |
| 内存受限 | [低内存](../../examples/configs/low-memory.toml)避开媒体封面、历史和后台角色。 |

[展开的默认值](../../examples/configs/defaults.toml)供逐项检查。切换预设前请移除调色板覆盖。

### 维护本指南

两种语言共用[索引](fields.md)。Python 3.11 以上版本可运行脚本读取 Rust 字段声明、模块标志和调色板键。Rust 测试将展开的默认值与 `Config::default()` 比较。新增字段时视情况更新示例，补充双语行为说明，重新生成并检查索引。为检查脚本指定二进制后，所有食谱与 TOML 代码块都会通过真实 CLI 检查。

```sh
cargo test --locked --test config_reference
cargo build --locked --bin ses
python3 scripts/config-reference.py --write
python3 scripts/config-reference.py --binary target/debug/ses
```
