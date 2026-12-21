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

分数缩放时，`center` 和 `tile` 的一个图像像素仍对应一个物理像素。除纯色外，启用的壁纸需要本地 PNG 或 JPEG 普通文件。相对路径从配置文件所在目录解析。单文件上限为 32 MiB，长宽各不超过 8192 像素，像素总数不超过 33,554,432。

同一路径替换图片后运行 `ses reload`。缺失、空文件或文件字节数超限会导致配置加载失败，保留现有配置。像素在后台解码，解码失败时已显示的背景会保留。首次加载失败时显示底色。`ses stats` 的 `wallpaper.loading` 和 `wallpaper.error` 可用于检查加载结果。`ses check-config` 会同步检查图片解码。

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

- `output` 可填 `active`、`all` 或单个输出名。`active` 优先使用已连接的 niri 提供的焦点输出，其次选择打开面板所在的输出、上次指针与 SES 交互的输出，最后使用第一个输出。
- `position` 可选 `top-left`、`top`、`top-right`、`center`、`bottom-left`、`bottom`、`bottom-right`。
- `margin` 范围为 0 到 4096 个逻辑像素。提示默认大小为 300 × 58 个逻辑像素，边界受屏幕尺寸和顶栏位置限制。
- `timeoutMs` 范围为 100 到 10000 毫秒。每个输出可分别覆盖位置、边距，或用 `enable = false` 排除该输出。

## 隔离验证

在仓库的 Nix 测试环境中构建 SES 和 `test-seat` 示例后运行以下命令。

```sh
python3 scripts/phase3/test_wallpaper.py --binary target/debug/ses --shots renders/m3/wallpaper
python3 scripts/phase3/test_osd.py --binary target/debug/ses --shots renders/m3/osd
```

两项测试只在临时 Sway 中操作虚拟输入设备和输出。壁纸测试检查生成的 PNG、JPEG 的实际显示像素，覆盖同名替换、异常恢复和 1.25 倍缩放的显示器热插拔。OSD 测试要求可运行 bubblewrap 并能使用 Nix 商店中的系统字体。它在隔离的挂载和网络命名空间内运行只读 SES，使用私有 PulseAudio 虚拟设备、私有总线和只读挂载的模拟背光目录。测试由外部更改这些模拟值，验证显示位置、超时、输入穿透和模块开关。`--shots` 可省略。
