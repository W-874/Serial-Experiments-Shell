# 使用与配置

## 在已有桌面上试用

只想看效果时可直接执行 `nix run . -- render all --out renders`。要和已有顶栏并用，可在仓库根目录构建后运行以下命令。

```sh
./result/bin/ses daemon --mock --config examples/standalone.toml
```

然后在同一会话的另一个终端执行 `./result/bin/ses toggle audio`。也可以把这条命令交给已有工具的点击动作。没有内置 Bar 时，面板从输出顶部展开，不建立 niri 事件订阅。预览完成后用前台终端的 Ctrl+C 停止该测试实例。不要在真实会话里手动覆盖 `XDG_RUNTIME_DIR` 或 `NIRI_SOCKET`。

## 命令

下表把已安装的程序简写为 `ses`，在仓库根目录可换为 `./result/bin/ses` 或 `target/release/ses`。执行 `ses --help` 可查看全部离屏场景。

| 命令 | 行为 |
|---|---|
| `ses daemon [--config PATH] [--mock] [--fixed-time] [--no-icons]` | 前台运行。默认读取当地时间并按需连接 niri。所有硬件与会话服务均为模拟。`--mock` 也模拟合成器数据，不连接 niri，但仍需 Wayland。`--fixed-time` 固定日期和进度，操作超时仍按单调时钟计算 |
| `ses open PANEL [--output NAME]` | 打开面板，同一输出上的相同面板保持打开 |
| `ses toggle PANEL [--output NAME]` | 打开、切换或收起。默认优先使用已订阅 niri 的聚焦输出，其次使用首个已知输出 |
| `ses close` | 关闭当前面板，取消未确认的离线动作 |
| `ses reload` | 让已运行的进程重新读取原路径，失败时报告错误 |
| `ses check-config [--config PATH]` | 独立检查 TOML、字段、色彩对比、布局冲突，以及已启用的本地快照与封面。不连接桌面。字体在创建渲染器时才加载 |
| `ses stats` | 输出 JSON，含输出名与尺寸、缩放、帧数、计时器、缓冲和 niri 连接状态。省略窗口标题、设备名和输入内容 |
| `ses render SCENE --out PATH` | 无 Wayland 亦可用。单一场景输出 PNG。`all` 和 `review` 写到目录。指定同名路径会覆盖已有输出 |

`PANEL` 可用 `hub`（也接受 `clock`）、`network`、`bluetooth`、`audio`、`brightness`、`battery`、`control-center`、`power`、`nearby`。IPC 结果中时钟面板使用稳定 ID `clock`。没有任意执行命令、真实分享或关机的 IPC。

成功退出码为 0，失败为 1。错误诊断写入标准错误。常见错误包括 `disabled`（未启用）、`unavailable`（缺少对应能力）、`no-output`、`output-unavailable` 和 `invalid-panel`。启动第二个实例会报 `SES already running on this display`。连接失败时先核对客户端和守护进程是否处于同一个 Wayland 会话。

## 操作

| 位置 | 操作 |
|---|---|
| 工作区 | 点击切换。当前工作区色块顶满 Bar。出现大量工作区时保留活动项。非活动工作区悬停显示名称 |
| 时间 | 打开信息中心。播放进度只在可见、播放中且未固定时间时按秒更新。点击进度条可定位，左右按钮切换曲目 |
| 月历 | 点击左右箭头或按左右方向键换月，点击年月回到本月。焦点在进度条时左右键改为调整进度 |
| 通知 | 点击读详情，Delete 移除焦点通知，月亮切换勿扰，垃圾桶清空。多于可见条目时在列表内滚动。无媒体时通知上移 |
| Wi‑Fi | 左键直接打开，右键切换模拟无线电。列表标题也可关闭无线电。刷新按钮再次点击取消。已连接项打开详情，已保存项可直接连接，右键查看保存的连接。未保存的加密网络只检查模拟输入长度，至少 8 个字符，请勿输入真实密码 |
| 蓝牙 | 右键切换模拟适配器。已配对设备可连接、断开、切换信任或移除。未配对设备进入数字确认。耳机断开后音频回到内置扬声器 |
| 音量和亮度 | 顶栏滚轮每步 2%，音量中键静音。面板内点击或拖动段条，也可以滚轮或左右键调节。应用流和总音量分开保存。亮度模拟一个内屏，夜间色温仅有开关 |
| 电池 | 查看当前状态，切换三种模拟模式。没有电池的样本隐藏入口 |
| 控制中心 | 自动收纳在上，固定操作在下。点击收纳项可进入二级页。点击滑块前的图标打开对应完整面板。显示与键盘提示由合成器管理 |
| 会话 | 锁定和睡眠只给模拟提示，注销、重启、关机先确认。没有执行系统动作的后端 |
| 附近分享 | 开关模拟十分钟可见性，选择设备后可取消或确认。5 秒无回应恢复列表和键盘焦点。只读本地快照，没有网络发现或文件传输 |

主面板同时只在一个输出上打开。点击另一入口一次即可切换。重复点击、点击外部、主页 Esc 均可收起。二级页 Esc 或返回按钮回到上一层。Tab、上下键顺序移动，Shift+Tab 反向移动，Home 和 End 跳到首尾。Enter 或空格激活焦点。长列表用滚轮或 Page Up、Page Down 滚动，焦点移出视窗时自动跟随。短图标和被截断的标签可通过悬停查看提示。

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
- **图标**要求匹配指定字体族。图标字体或单个字形缺失时使用短标签。`--no-icons` 可预览此状态。未声明封面时，播放区域直接显示同一图标字体中的专辑符号。映射按 [Nerd Fonts 3.5](../src/render/icon.rs) 的码位选择，暂不支持逐项改码。
- **字体路径**直接打开指定文件。三项均使用有效绝对路径时不需要 Fontconfig 命令。启用的字体显式路径无效时启动失败，热重载失败则保留原配置。为便于精确复现，使用对应的默认字体族名时，还可以通过 `SES_FONT`、`SES_CJK_FONT` 和 `SES_ICON_FONT` 指向已安装文件。自定义族名或配置中的绝对路径优先。
- **封面**仅接受本地常规 PNG 文件，最多 4 MiB，宽和高各不超过 2048 像素。按原比例缩放到 72 × 72 的逻辑区域。媒体禁用时跳过读取。程序不下载图片，也不更改桌面壁纸。

附近分享默认禁用。要运行交接样例，直接传 `--config examples/nearby.toml`。如需自备快照，以下配置假定 `nearby.json` 与配置文件同目录。格式见[示例](../fixtures/nearby.json)，上限 16 KiB。

```toml
[extensions.nearby]
enable = true
snapshot = "nearby.json"
```

`mediaCover` 和启用的 `snapshot` 可用绝对路径或相对 TOML 文件所在目录的路径。路径均不展开 `~` 或环境变量。只改了封面或快照文件时执行 `ses reload`。切换字体文件请修改配置中的路径。只有显式生成附近分享离屏场景（含 `render all`）时，未指定数据源才尝试读取当前工作目录的 `fixtures/nearby.json`。守护进程启用该扩展时必须声明快照。

## TOML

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

[controlCenter]
autoCollect = true
pinned = ["microphone", "night-light", "display", "keyboard", "lock"]
order = []
exclude = ["clipboard"]
```

- `theme` 颜色为 `#RRGGBB`。直角半径只能为 0。正文与背景、正文与悬停背景、强调色和反色文字要求至少 4.5:1，强调色、次要文字、危险色与背景要求至少 3:1。变更字体声明时重建字体和字形缓存。
- `bar.height` 允许 20–64 个逻辑像素。`left` 和 `center` 允许的 ID 见上方示例。`right` 可放控制中心和任意可收纳项。空数组隐藏该区域的入口。`[outputs."输出名"]` 可分别覆盖 `enable`、`height`、`left`、`center`、`right`。名称与合成器报告的值精确匹配。
- `[modules]` 按稳定 ID 设置布尔值。除下述扩展外，支持的模块默认启用。信息中心子项为 `media`、`calendar`、`notifications`。`clipboard` 只保留为兼容配置名，尚未实现。`nearby` 还需 `[extensions.nearby]` 中的 `enable = true`。
- 可收纳项依次为 `bluetooth`、`network`、`audio`、`brightness`、`battery`、`power`、`nearby`、`microphone`、`night-light`、`display`、`keyboard`、`lock`。`order` 中的 ID 优先，其余按此顺序。排除项不自动收纳。固定项可与 Bar 同时出现，在控制中心只保留一次。关闭自动收纳后只保留固定项。无条目则省去控制中心按钮。
- 例如，从 `bar.right` 删去 `bluetooth`，仍能从控制中心和 `ses open bluetooth` 访问。写入 `[modules]` 下的 `bluetooth = false` 后，任何固定和自动收纳都不能重新启用该模块。关闭模拟蓝牙适配器时仍保留开启入口。

父目录通过 inotify 监听，兼容文件写完关闭与编辑器原子替换。成功且内容有变化时关闭当前面板并整体换用新配置。设备状态只保存在进程内。路径不可监听时用 `ses reload`。只读文件和 Home Manager 管理的链接由其来源工具维护，SES 不会写回。

## 离屏排查

```sh
ses render hub --width 480 --height 700 --out stacked.png
ses render network-focus --scale 1.25 --out keyboard.png
ses render nearby --no-icons --out fallback.png
ses render control-center --config examples/multi-output.toml --output DP-1 --out dp.png
ses render nearby-timeout --out timeout.png
```

默认逻辑输出 1366 × 768，缩放 1，输出名 `eDP-1`。离屏支持宽 160–16384、高 80–8192、缩放 0.5–8，单个像素缓冲上限为 32 × 1024² 像素。`review` 固定原稿输出与 1.5 倍导出比例。专用场景会为演示注入必要的模拟状态，如自动启用附近分享样本。实际 daemon 仍需显式启用该扩展。
