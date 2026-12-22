# 壁纸与屏幕提示

两个模块默认关闭，分别由 `modules.wallpaper` 和 `modules.osd` 启用。它们都不请求键盘焦点，鼠标点击会穿过这些图层。单独启用 OSD 不需要启用通知服务。

## 壁纸

```toml
[modules]
wallpaper = true
osd = true

[wallpaper]
enable = true
mode = "fill"
color = "#17344b"
image = "images/desktop.jpg"

[outputs."HDMI-A-1".wallpaper]
mode = "solid"
color = "#112233"
```

把 `HDMI-A-1` 换成 `ses stats` 中的输出名。每个输出只覆盖写出的字段，可用 `enable = false` 单独关闭。壁纸使用 Wayland 的背景图层。请避免让多个壁纸程序在同一输出上竞争该图层。

| 模式 | 显示方式 |
| --- | --- |
| `solid` | 默认模式。使用纯色，忽略 `image` |
| `fill` | 保持比例，居中放大或缩小至铺满屏幕，裁掉超出部分 |
| `fit` | 保持比例，居中显示整张图片，空白处显示底色 |
| `center` | 按原始像素居中，过大的部分裁去 |
| `tile` | 从左上角开始按原始像素平铺 |

分数缩放时，`center` 和 `tile` 的一个图像像素仍对应一个物理像素。除纯色外，启用的壁纸需要本地 PNG 或 JPEG 普通文件。相对路径从配置文件所在目录解析。单文件上限为 32 MiB，长宽各不超过 8192 像素，像素总数不超过 33,554,432。输出缩放后的单张缓冲区也有相同的像素上限。超出时，该输出报告壁纸错误。支持 viewporter 时会显示底色，否则跳过该屏的背景图层。切换到支持的分辨率后恢复。

同一路径替换图片后运行 `ses reload`。缺失、空文件或文件字节数超限会导致配置加载失败，保留现有配置。像素在后台解码，解码失败时已显示的背景会保留。首次加载失败时显示底色。`ses stats` 的 `wallpaper.loading` 和 `wallpaper.error` 可用于检查加载结果。`ses check-config` 会同步检查图片解码。

### niri 工作区之间的背景

niri 默认把普通背景图层放进各自的工作区，滑动时会露出工作区之间的底色。需要固定壁纸时，可在 niri 配置中引用[壁纸规则](wallpaper.kdl)。它让工作区背景透明，并且只把命名空间为 `ses-wallpaper` 的图层放入[工作区之间的背景层](https://github.com/niri-wm/niri/wiki/Configuration%3A-Layer-Rules#place-within-backdrop)。已有透明背景时只需加入 `layer-rule` 块。SES 不会写入或重载合成器配置。

运行 `niri validate -c docs/phase3/wallpaper.kdl` 可检查语法。下方壁纸测试在嵌套 niri 中对比规则生效前后的概览边缘，并在[工作区切换途中](../screenshots/native/wallpaper-switch.png)检查窗口下方的背景是否连续。

### SES 独立窗口样式

[可选的 niri 样式](niri.kdl)引用同目录的 `wallpaper.kdl`。把两个文件放在一起，在原有布局之后包含 `niri.kdl` 即可。此样式将窗口间距设为 4 个逻辑像素，边框宽度设为 2 个逻辑像素，直角，活动窗使用默认强调色 `#7dcfff`，非活动窗使用灰色 `#777777`。关闭额外焦点环和阴影，保留原本的按键、输出和启动项。窗口边框由 niri 绘制，若自行更换 SES 强调色，可同步调整 `border.active-color`。[两窗口示例](../screenshots/native/niri-borders.png)来自隔离 niri，左侧窗口未激活，右侧窗口已激活。

## 屏幕提示

```toml
[osd]
output = "active"
position = "bottom"
margin = 48
timeoutMs = 1500

[outputs."HDMI-A-1".osd]
position = "top-right"
margin = 24
```

OSD 跟踪默认输出音量、默认麦克风音量、两者的静音状态及屏幕亮度。首次读取数值时不弹出提示。数值改变时刷新提示和倒计时，外部程序调节也能触发。关闭 `modules.audio`、`modules.microphone` 或 `modules.brightness` 可分别取消对应提示。若这些模块已经由顶栏等组件使用，OSD 共用相应的设备订阅。

- `output` 可填 `active`、`all` 或单个输出名。`active` 优先使用[桌面适配器](../next/COMPOSITOR.md)能确认的焦点输出，其次选择打开面板所在的输出、上次指针与 SES 交互的输出，最后使用第一个输出。
- `position` 可选 `top-left`、`top`、`top-right`、`center`、`bottom-left`、`bottom`、`bottom-right`。
- `margin` 范围为 0 到 4096 个逻辑像素。提示默认大小为 300 × 58 个逻辑像素，边界受屏幕尺寸和顶栏位置限制。
- `timeoutMs` 范围为 100 到 10000 毫秒。每个输出可分别覆盖位置、边距，或用 `enable = false` 排除该输出。

## 硬件键

合成器可以调用 `ses key ACTION`，发送给同一会话中的 SES 实例。模块需启用，操作受当前权限、设备状态和只读模式限制。仅需观察外部程序调节结果时可以只配置 OSD。以下为[完整动作列表](../../src/backend/shortcut.rs)。

| 对象 | ACTION | 效果 |
| --- | --- | --- |
| 默认输出 | `volume-up`、`volume-down`、`mute` | 每次调节 5 个百分点或切换静音。快捷键上限取配置上限和 100% 中的较小值 |
| 默认输入 | `mic-mute` | 切换麦克风静音 |
| 屏幕背光 | `brightness-up`、`brightness-down` | 每次调节 5 个百分点，快捷键范围为 5% 至 100% |
| 当前播放器 | `play-pause`、`previous`、`next` | 仅发送播放器声明支持的动作 |

持续按住时可重复音量和背光步进。建议对切换和切歌动作关闭按键重复。不接受任意命令、设备标识或自定数值。用[私有服务测试](../../scripts/phase3/test_keys.py)核对行为，避免在真实会话中误操作。

## 隔离验证

在仓库的 Nix 测试环境中构建 SES 和 `test-seat` 示例后运行以下命令。

```sh
python3 scripts/phase3/test_wallpaper.py --binary target/debug/ses --shots renders/m3/wallpaper
python3 scripts/phase3/test_osd.py --binary target/debug/ses --shots renders/m3/osd
```

两项测试只在临时 Sway 中操作虚拟输入设备和输出。壁纸测试检查生成的 PNG、JPEG 的实际显示像素，覆盖同名替换、异常恢复和 1.25 倍缩放的显示器热插拔。OSD 测试要求可运行 bubblewrap 并能使用 Nix 商店中的系统字体。它在隔离的挂载和网络命名空间内运行只读 SES，使用私有 PulseAudio 虚拟设备、私有总线和只读挂载的模拟背光目录。测试由外部更改这些模拟值，验证显示位置、超时、输入穿透和模块开关。`--shots` 可省略。

## niri 快捷键

独立运行日用示例时，可以直接绑定面板和硬件键。以下片段用 Mod 加空格打开启动器，Mod 加 V 查看剪贴板，Mod 加 N 打开信息中心，Mod 加逗号打开控制中心。只把需要的绑定合并到现有 `binds` 中。如快捷键已由输入法或其他组件使用，先换成空闲组合。若已有按键处理程序或由固件直接改亮度，可保留原有方式，OSD 自动响应状态变化。避免在同一个键上重复调节。

[查看日用按键示例](bindings.kdl)。可用 `niri validate -c docs/phase3/bindings.kdl` 单独校验语法。仓库中的[按键测试](../../scripts/phase3/test_bindings.py)会在嵌套 niri 中加载该文件，验证四组面板按键及虚拟设备的音量增减和 OSD。

每次加减 5 个百分点，尊重 `services.volumeLimit` 和背光 5% 的可见下限。外部音量已经超过上限时按加号保持原值。切换静音与改音量相互独立。按键只要求相应模块已启用，无需显示顶栏或 OSD。播放器按当前 MPRIS 能力决定可用操作。

每次命令只执行一次。在服务已确认请求、已到上下限、使用模拟后端时，输出的 JSON 中 `status` 分别为 `acknowledged`、`unchanged`、`simulated`。最终设备值以服务实际回报为准。只读模式、模块已禁用、服务忙或无设备时返回非零值。不自动重发失败或超时的按键。可在测试环境用 `python3 scripts/phase3/test_keys.py --binary target/debug/ses` 测试，所有写入都发往私有服务。
