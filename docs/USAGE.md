# 使用与配置

## 选择启动方式

在仓库根目录执行 `nix build`。下文的 `ses` 可换成 `./result/bin/ses` 或 `target/release/ses`。同一 Wayland 显示只运行一个实例。命令行与守护进程使用同一个登录环境，保留原有 `XDG_RUNTIME_DIR` 和合成器套接字。

| 场景 | 前台命令 |
|---|---|
| 保留 DMS，仅在需要时显示真实只读面板 | `ses daemon --read-only --config examples/standalone.toml` |
| 保留 DMS，独立面板可控制真实硬件 | `ses daemon --config examples/standalone.toml` |
| 仅使用 MPRIS 播放器 | `ses daemon --config examples/media.toml` |
| 使用默认布局和 XDG 配置 | `ses daemon` |
| 独立会话，含壁纸、OSD、通知、托盘、剪贴板历史 | `ses daemon --config examples/daily.toml` |
| 使用第一阶段的固定演示数据 | `ses daemon --mock --fixed-time --config examples/full.toml` |

[standalone.toml](../examples/standalone.toml) 关闭顶栏、启动器和通知接收，空闲时无图层。另开终端运行 `ses open battery` 或 `ses toggle audio`。面板从屏幕顶部展开，打开时获得键盘焦点，关闭后交还焦点。若需要备用启动器，可以从该示例移除 `launcher = false`，或在[声明式设置](phase3/NIX.md)中启用它。只读模式允许搜索，拒绝启动程序。

[日用配置](../examples/daily.toml)显式开启多个后台角色。运行前确认当前桌面是否已提供这些功能。需要保留已有剪贴板管理器时设 `modules.clipboard = false`，通知、托盘、OSD 和壁纸也能分别关闭。日用示例沿用系统 Wi-Fi 代理，并启用 SES 按次处理蓝牙配对。若原来的锁屏依赖另一套 Shell，先确保独立的[可信锁屏器](phase3/SESSION.md)可用。

## 命令与调试

| 命令 | 行为 |
|---|---|
| `ses daemon [--config PATH] [--mock] [--read-only] [--fixed-time] [--no-icons]` | 默认连接真实服务。`--read-only` 是强制只读，重载不能撤销。`--mock` 使用模拟设备、合成器数据与动作，仍需要 Wayland。`--fixed-time` 用于演示。`--no-icons` 使用标签回退 |
| `ses open PANEL [--output NAME]` | 打开面板，已在同一输出打开时保持当前页面 |
| `ses toggle PANEL [--output NAME]` | 打开、切换或收起。未指定输出时优先使用所选适配器确认的焦点输出，再用首个已知输出 |
| `ses close` | 收起当前面板，取消未提交的确认。已发出的系统请求可能继续完成 |
| `ses get TOPIC --json` | 读取一份脱敏状态。没有可见入口时也可按需订阅后取值 |
| `ses subscribe TOPIC` | 以每行一个 JSON 对象输出初值和变化。已建立的连接断开后自动重连。按 Ctrl+C 停止该客户端 |
| `ses key ACTION` | 只接受[指定的音频、背光与媒体键](phase3/DISPLAY.md#硬件键)，超时不重放 |
| `ses reload` | 校验并重载当前配置。失败时报告错误，原配置继续生效 |
| `ses check-config [--config PATH]` | 校验 TOML、颜色对比、布局冲突及启用的本地快照与封面。字体在创建渲染器时加载，壁纸加载失败用底色 |
| `ses stats` | 输出 JSON，含显示几何、焦点、图层、帧、缓冲、计时器、服务状态。省略窗口与曲目标题、设备名称、凭据、查询文本和通知正文 |
| `ses quit` | 退出当前显示上的 SES，释放控制套接字和服务。由用户服务托管时也可运行 `systemctl --user stop ses.service` |
| `ses render SCENE --out PATH` | 离屏渲染，单场景写 PNG，`all` 和 `review` 写目录。已有同名文件会被覆盖。场景见 `ses --help` |

- 面板名有 `hub`（`clock`）、`media`、`calendar`、`notifications`、`launcher`、`tray`、`clipboard`、`network`、`bluetooth`、`audio`、`microphone`、`brightness`、`battery`、`power-profiles`、`control-center`、`session`（`power`）、`lock`、`nearby`。IPC 结果分别用 `clock` 和 `power` 表示信息中心与会话菜单。
- 状态主题有 `audio`、`microphone`、`battery`、`brightness`、`power-profiles`、`network`、`bluetooth`、`media`、`notifications`、`tray`、`session`。`get` 和 `subscribe` 默认输出 JSON，也接受 `--json`。没有通用执行程序、读取剪贴板内容或直接关机的 IPC 指令。
- 状态为 `ready` 时使用对应的设备值。未启用、正在加载、设备不受支持、服务不可用和失败分别为 `disabled`、`loading`、`unsupported`、`unavailable`、`error`。面板被打开只表示请求已受理，尚未就绪的服务会在面板内提示。
- 成功退出码为 0，失败为 1。常见错误有 `disabled`、`unavailable`、`no-output`、`output-unavailable`、`invalid-panel`、`invalid-topic`。启动第二个实例会报 `SES already running on this display`。不要直接删除活动进程的套接字。

## 面板操作

点击另一入口一次切换。重复点击、点击外部或在主页按 Esc 收起。二级页 Esc 返回上层。普通菜单可用 Tab、Shift+Tab、方向键、Home、End、Enter 和空格。长列表可滚轮和翻页。悬停查看短标签与截断内容。主面板同时只在一个输出上打开。

| 位置 | 操作 |
|---|---|
| 工作区 | 点击切换，悬停非活动工作区看名称。只读模式不切换工作区 |
| 时钟与播放器 | 打开信息中心。多播放器时点击标题切换来源。点击进度条定位，焦点在进度条时用左右键调整。支持的操作取决于当前播放器 |
| 月历 | 左右箭头换月，点击年月回到本月 |
| 网络 | 点击查看 Wi-Fi 列表，详情中确认连接。当前项显示可用的地址、网关、DNS。身份可核对且允许操作时，可在详情中二次确认断开这一个活动连接。NetworkManager 仍可能按现有策略自动重连。部分已保存网络支持切换自动连接，非活动项可二次确认忘记。右键顶栏图标可进入无线开关确认。右键已保存网络进入详情，刷新可取消 |
| 蓝牙 | 刷新后可直接点选设备，选择[仅配对或配对并连接](#蓝牙配对与连接)。信任和取消信任需要单独确认。右键顶栏图标可进入蓝牙开关确认。只允许移除已断开的配对。已连接耳机或音箱可以进入音频页选择路由 |
| 音频与亮度 | 顶栏滚轮每步 2 个百分点，音量中键静音。段条可拖动、点击或用左右键。音频支持选择默认输入、输出和单独调整应用音量。麦克风入口控制静音 |
| 电池 | 顶栏接通电源时显示强调色闪电。电池供电时用普通前景色，低电量用红色。优先遵循 UPower 警告级别，无法取得时以 20% 及以下为低电量。面板显示汇总电量和充放电。点击电量查看外部电源、剩余时间和健康度。启用 `power-profiles` 后按系统能力显示电源模式，也可单独打开 |
| 托盘 | 点击图标直接打开该应用的菜单。空间不足时箭头只列出被折叠的应用 |
| 控制中心 | 显示收纳项和固定操作。点击滑块前的图标进入完整面板。显示器排列和键盘布局由合成器管理 |
| 会话 | 锁定、睡眠、休眠、注销、重启和关机逐项确认。实机确认会调用 logind。演示锁屏不提供保护 |
| 附近分享 | 仅供离线交互演示，不进行设备发现或文件传输 |

niri 可选用[独立窗口样式和固定壁纸规则](phase3/DISPLAY.md#ses-独立窗口样式)，使用 4 像素间距、2 像素直角边框，保留原有按键和启动项。

日用功能各有单独文档，见[应用搜索与 Desktop Actions](phase3/LAUNCHER.md)、[剪贴板隐私与清空](phase3/CLIPBOARD.md)、[通知历史与勿扰](phase3/NOTIFICATIONS.md)、[系统托盘菜单](phase3/TRAY.md)、[分屏壁纸和 OSD](phase3/DISPLAY.md)、[会话与锁屏](phase3/SESSION.md)。

## 真实服务与权限

```toml
[services]
readOnly = false
volumeLimit = 100
externalAgents = false
networkAgent = false
bluetoothAgent = false
```

以上为默认值。`volumeLimit` 取 1 到 100，仅限制 SES 发出的音量请求。原生背光调节的下限为 5%。音频经 PulseAudio 或 PipeWire 的 Pulse 兼容层，背光控制使用 logind。无需常驻命令行调节工具。

1. 只查看状态时使用 `--read-only` 或 `readOnly = true`。不会启动 SES 凭据代理、剪贴板监听、通知接收和托盘托管。仍按配置显示顶栏、壁纸和外部变化触发的 OSD。
2. 允许控制时，默认可使用已有配置与配对。要让现有桌面代理处理临时网络连接和新配对，可设置 `externalAgents = true`。SES 会让出输入焦点，授权能力取决于现有服务。
3. 要在 SES 内按次处理请求，可分别打开 `networkAgent` 或 `bluetoothAgent`。只为当前显式操作注册，面板关闭、目标失效或请求结束时撤销。新的 Wi-Fi 配置只在连接期间有效。详见[代理边界与取消语义](phase2/ARCHITECTURE.md#无线设备与认证)。不要把密码、PIN 或令牌放入 TOML、命令行参数或 Nix store。

### 蓝牙配对与连接

1. 让对端进入配对模式，打开蓝牙面板并点击刷新。扫描中就能点选设备。打开详情会停止 SES 自己的扫描，不会发起配对。
2. 选择「配对并连接」并保持面板打开。如果 BlueZ 要求数字比对、PIN、口令或服务授权，按提示确认。数字不同就取消。部分设备无需输入或确认配对码。只想建立配对关系时选「仅配对」。设备身份信息不完整时只提供单独配对。
3. 配对后仍未连通时，打开该设备选择「确认连接」或「连接服务」。出现「临时链路」或「服务连接未确认」时，SES 不显示已连接的勾选标记。若配对被拒绝，请先检查对端的配对模式。耳机已连接但没有声音时，在「音频输入与输出」中核对路由。
4. 日用示例设有 `bluetoothAgent = true`。手动重连尚未信任的设备时，SES 也能处理服务授权。只使用外部代理时，请确保退出其他桌面 Shell 后仍有代理处理配对。SES 不请求成为默认代理，也不会在配对时自动设置信任。

关闭面板会撤销 SES 的认证窗口，并阻止尚未发出的后续连接请求。BlueZ 可能已经完成了部分操作。SES 不会自动删除配对或断开其他程序建立的连接。

## 系统字体和素材

程序与 Nix 包都不附带字体、图标图片、壁纸、媒体封面或附近分享数据。下方为默认字体声明。可按需将任意一项换成系统已有字体的**绝对路径**，也可以取消最后一行注释并填入自己的 PNG 路径。

```toml
[theme]
font = "JetBrains Mono"
cjkFont = "Noto Sans CJK SC"
iconFont = "JetBrainsMono Nerd Font"
# mediaCover = "/home/you/Pictures/cover.png"
```

- **字体族**由运行 SES 的用户环境中的 `fc-match` 查找。可先用 `fc-match -f '%{family} %{file}\n' 'JetBrainsMono Nerd Font'` 检查实际匹配。正文允许系统替代，找不到可读的正文字体时启动失败。中文字体族缺失时还会尝试 `Source Han Sans SC`，缺少中文覆盖的系统可能出现缺字。
- **图标**要求匹配指定字体族。图标字体或单个字形缺失时使用短标签。`--no-icons` 可预览此状态。没有可用封面时使用专辑符号。映射按 [Nerd Fonts 3.5](../src/render/icon.rs) 的码位选择，暂不支持逐项改码。
- **字体路径**直接打开指定文件。三项均使用有效绝对路径时不需要 Fontconfig 命令。启用的字体显式路径无效时启动失败，热重载失败则保留原配置。为便于精确复现，使用对应的默认字体族名时，还可以通过 `SES_FONT`、`SES_CJK_FONT` 和 `SES_ICON_FONT` 指向已安装文件。自定义族名或配置中的绝对路径优先。
- **封面**可用 `theme.mediaCover` 声明本地 PNG，最多 4 MiB，宽和高各不超过 2048 像素。原生 MPRIS 还支持曲目提供的受限本地 PNG 和 JPEG。程序不下载远程封面。壁纸独立配置，不随曲目改变。

附近分享默认禁用。要运行交接样例，直接传 `--config examples/nearby.toml`。如需自备快照，以下配置假定 `nearby.json` 与配置文件同目录。格式见[示例](../fixtures/nearby.json)，上限 16 KiB。

```toml
[extensions.nearby]
enable = true
snapshot = "nearby.json"
```

`mediaCover` 和启用的 `snapshot` 可用绝对路径或相对 TOML 文件所在目录的路径。路径均不展开 `~` 或环境变量。只改了封面或快照文件时执行 `ses reload`。切换字体文件请修改配置中的路径。只有显式生成附近分享离屏场景（含 `render all`）时，未指定数据源才尝试读取当前工作目录的 `fixtures/nearby.json`。守护进程启用该扩展时必须声明快照。

## TOML

Home Manager 用户在 `programs.ses.settings` 声明设置，生成一份 `ses/config.toml`。用法见 [Nix 配置说明](phase3/NIX.md)。独立运行也可手写同样的 TOML。显式 `--config` 只读指定文件。否则依次查找 `$XDG_CONFIG_HOME/ses/config.toml`（通常为 `~/.config/ses/config.toml`）和 `$XDG_CONFIG_DIRS` 中的 `ses/config.toml`（默认 `/etc/xdg`）。只取首个存在的文件。配置为不超过 1 MiB 的 UTF-8 普通文件，可使用符号链接。解析错误显示位置及简单字段名，省略原始行和输入值。没有配置时使用内置值。文件损坏、链接断开或文件不可读会明确报错。重载监听启动时选定的同一路径，新建、替换 Home Manager 文件链接会重新读取目标。加载失败时保留运行中的配置。

通知和电源模式默认关闭，显式设置 `modules.notifications = true` 与 `modules.power-profiles = true`。模拟守护进程也遵循这些选项。固定离屏样例会显式启用用于展示的两项，传入配置的禁用值优先。另见[合成器适配及降级](next/COMPOSITOR.md)、[主题解析与导出](next/THEMES.md)。

内置默认值由 [Config 和 Theme](../src/config.rs) 定义。省略的字段继承默认值。数组出现时替换整个数组。未知字段、重复的 Bar ID、不允许的区域、错误颜色和固定项与排除项冲突都会导致整份配置被拒绝。

```toml
[theme]
background = "#000000"
foreground = "#e5e5e5"
secondary = "#a2a2a2"
accent = "#7dcfff"
onAccent = "#000000"
track = "#323232"
hover = "#161616"
disabled = "#555555"
danger = "#f7768e"
font = "JetBrains Mono"
cjkFont = "Noto Sans CJK SC"
iconFont = "JetBrainsMono Nerd Font"
radius = 0

[bar]
enable = true
height = 26
left = ["launcher", "workspaces", "window-title"]
center = ["clock"]
right = ["bluetooth", "network", "audio", "brightness", "battery", "control-center", "power"]
iconOnly = []

[controlCenter]
autoCollect = true
pinned = ["microphone", "night-light", "display", "keyboard", "lock"]
order = []
exclude = ["clipboard"]
```

- `theme` 颜色为 `#RRGGBB`。直角半径只能为 0。正文与背景、正文与悬停背景、强调色和反色文字要求至少 4.5:1，强调色、次要文字、危险色与背景要求至少 3:1。变更字体声明时重建字体和字形缓存。
- `bar.height` 允许 20–64 个逻辑像素。`left` 和 `center` 允许的 ID 见上方示例。`right` 可放控制中心和任意可收纳项。空数组隐藏该区域的入口。`[outputs."输出名"]` 可分别覆盖 `enable`、`height`、`left`、`center`、`right`、`iconOnly`。名称与合成器报告的值精确匹配。
- Wi-Fi、音量、亮度和电池按百分比位数自动调整宽度。一位、两位、三位数分别占 50、58、66 个逻辑像素。0% 正常显示。没有读数时，入口与蓝牙等纯图标按钮一样宽，均为 35 个逻辑像素。空间紧张时，先收紧托盘间距并按需折叠图标，再从左到右隐藏百分比，最后才收纳整个入口。
- `bar.iconOnly` 可列出 `network`、`audio`、`brightness`、`battery` 中任意几项，只隐藏对应的百分比，保留提示、面板和原有鼠标操作。例如在 `[bar]` 下写 `iconOnly = ["network", "battery"]`，再在 `[outputs."DP-1"]` 下写 `iconOnly = []`，即可在 DP-1 上恢复显示所有可用读数。
- 顶栏示例可对照[只显示图标](screenshots/wayland/sway-icon-only.png)、[Wi-Fi 关闭](screenshots/panels/network-off.png)和[音量、亮度、电量均为 100%](screenshots/wayland/sway-max.png)。托盘图标与状态按钮的分组见[系统托盘](phase3/TRAY.md)。
- `[modules]` 按稳定 ID 设置布尔值。原生通知接收、托盘、剪贴板、壁纸、OSD 和电源模式分别通过 `notifications`、`tray`、`clipboard`、`wallpaper`、`osd`、`power-profiles` 显式启用。信息中心的播放器与月历分别为 `media` 和 `calendar`。附近分享还需 `extensions.nearby.enable = true`。夜间色温仅有模拟开关。
- 可收纳项依次为 `bluetooth`、`network`、`audio`、`brightness`、`battery`、`power`、`nearby`、`microphone`、`night-light`、`display`、`keyboard`、`lock`、`tray`、`clipboard`。`order` 中的 ID 优先，其余按此顺序。排除项不自动收纳。固定项可与 Bar 同时出现，在控制中心只保留一次。若要固定剪贴板，从显式的 `exclude` 数组移除它。关闭自动收纳后只保留固定项。无条目则省去控制中心按钮。
- 例如，从 `bar.right` 删去 `bluetooth`，仍能从控制中心和 `ses open bluetooth` 访问。写入 `[modules]` 下的 `bluetooth = false` 后，任何固定和自动收纳都不能重新启用该模块。关闭蓝牙适配器时仍保留开启入口。

父目录通过 inotify 监听，兼容文件写完关闭与编辑器原子替换。新配置在后台校验，失败时保留旧配置。仅修改主题会保留当前面板。切换配色不重载字体，也不重启设备服务。其他配置变更会关闭面板，按新需求更新相关服务。设备控制通过系统服务完成，SES 不会把设备值写回配置。路径不可监听时用 `ses reload`。只读文件和 Home Manager 管理的链接由其来源工具维护，SES 不会写回。

## 离屏排查

```sh
ses render hub --width 480 --height 700 --out stacked.png
ses render network-focus --scale 1.25 --out keyboard.png
ses render nearby --no-icons --out fallback.png
ses render control-center --config examples/multi-output.toml --output DP-1 --out dp.png
ses render nearby-timeout --out timeout.png
```

默认逻辑输出 1366 × 768，缩放 1，输出名 `eDP-1`。离屏支持宽 160–16384、高 80–8192、缩放 0.5–8，单个像素缓冲上限为 32 × 1024² 像素。`review` 固定原稿输出与 1.5 倍导出比例。专用场景会为演示注入必要的模拟状态，如自动启用附近分享样本。实际 daemon 仍需显式启用该扩展。
