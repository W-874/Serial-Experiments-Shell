# CLI 与本地 IPC

[English](cli.md) · [合成器](compositors.zh-CN.md) · [主题](themes.zh-CN.md)

运行 `ses --help` 查看当前二进制支持的名称。示例假设 PATH 中含 `ses`，相对文件路径从仓库根目录解析。正常成功退出码为 0，可处理的错误为 1，错误消息以 `ses:` 开头并写入标准错误。先判断退出码，再解析标准输出。进程被信号终止时状态码可能不同。

## 启动和离线操作

```text
ses [help|-h|--help]
ses daemon [--config FILE] [--mock] [--read-only] [--fixed-time] [--no-icons]
ses check-config [--config FILE]
ses render [SCENE|all|review] [--out PATH] [--config FILE] [--output NAME]
           [--width N] [--height N] [--scale N] [--no-icons]
ses theme [help|-h|--help|list|licenses]
ses theme show|check [--preset NAME | --config FILE]
ses theme export [--preset NAME | --config FILE] [--format json|css | --template FILE]
```

这一组只有 `daemon` 需要 Wayland 会话。它在前台运行，日志写入标准错误，每个显示连接只允许一个实例。默认使用真实服务。运行 `ses daemon --read-only --config examples/standalone.toml` 可查看面板并禁止设备写入。重载无法解除此限制。只读配置仍可能绘制顶栏、壁纸和 OSD。`--mock` 模拟设备和桌面事件，仍创建 Wayland 图层，无法使用真实启动器、托盘和剪贴板。`--fixed-time` 将时钟固定为 2026-12-21 02:41。`--no-icons` 使用备用文字标签。

`daemon` 和 `check-config` 读取指定文件。未指定时依次查找 `$XDG_CONFIG_HOME`（通常为 `~/.config`）和 `$XDG_CONFIG_DIRS`（通常为 `/etc/xdg`）下的 `ses/config.toml`，仅使用首个匹配项。自动查找不到时使用默认配置，显式指定的文件缺失会报错。`check-config` 校验配置、封面和壁纸解码，并打印 `OK PATH`。该检查不保证字体、合成器或服务可用。`render` 和主题命令在未指定配置文件时使用内置值。

```sh
ses --help
ses check-config --config examples/standalone.toml
ses render audio --width 1440 --height 900 --scale 1.25 --out audio.png
ses render all --out renders/panels
ses render review --out renders/review
ses theme list
ses theme licenses
ses theme show --preset ses
ses theme check --config examples/daily.toml
ses theme export --preset material-3 --format css
```

`render` 默认将 PNG 保存为 `SCENE.png`，默认场景为 `hub`。单图输出的父目录需要事先存在。`all` 和 `review` 会创建目录（默认 `renders`），可能覆盖已有图片。`review` 使用六个固定的 1.5 倍页面布局。其他场景默认模拟 `eDP-1` 上 1366 × 768 逻辑像素、缩放 1 倍。用 `--output` 指定模拟输出名以匹配分屏规则。宽度范围 160–16384，高度 80–8192，缩放 0.5–8，缓冲区上限 33,554,432 像素。缺失素材、禁用面板或无效尺寸都可能导致渲染失败。附近分享场景需要 `fixtures/nearby.json` 或配置中指定的快照。`all` 包含以下场景。

```text
bar hub control-center collected network bluetooth audio brightness battery power
nearby nearby-select nearby-timeout nearby-invalid network-focus long-ssid no-media
no-notifications no-battery network-off bluetooth-off power-confirm six-weeks
```

`theme list` 每行列出一个预设名。`licenses` 输出许可声明。`show` 输出 TOML 片段，`check` 在静态配置合法时打印 `OK PRESET`。`export` 默认输出 JSON，也支持 CSS 和模板填充。对比度不足、参数冲突或占位符未知会失败。详见[调色板导出](themes.zh-CN.md)。

## 控制运行中的实例

```text
ses open|toggle PANEL [--output NAME]
ses close|reload|stats|quit
ses get|subscribe TOPIC [--json]
ses key KEY [--json]
```

在空闲的独立 Wayland 会话里运行演示。

```sh
ses daemon --mock --fixed-time --config examples/full.toml
```

在**同一显示连接**的另一个终端中，先用 `stats` 确认 `services.mode` 为 `mock`，再尝试音量键。原生后端会实际调节设备。

```sh
ses stats
ses open audio
ses toggle hub
ses close
ses get audio --json
ses key volume-up
ses reload
ses quit
```

| 命令 | 成功时的 JSON 结果及限制 |
|---|---|
| `open` | 打开音频时返回 `{"panel":"audio"}`。同屏同面板已打开时保持原样。返回值确认面板状态，画面可能尚未显示。 |
| `toggle` | 请求输出上已打开该面板时关闭，否则打开。`panel` 返回操作后的根面板名或 `null`。 |
| `close` | 返回 `{"panel":null}`，已关闭时也如此。无法撤销已提交的操作。 |
| `reload` | 应用选定配置后返回面板状态。只改配色时保留面板，其他设置变动可能关闭面板。文件必须实际存在。拒绝新配置时保留旧值。背景图解码可能稍后完成。 |
| `stats` | 诊断对象含 `outputs`、`panelOutput`、`services`、`compositor`、图层与资源计数。字段和计数口径可能改变，分享前请检查输出名。 |
| `quit` | 返回面板状态，随后退出本显示连接上的 SES 并关闭订阅。桌面会话继续运行。 |
| `get` | 返回一份就绪快照或报错。即使顶栏未使用，也可临时请求对应后端。 |
| `subscribe` | 每行一个 JSON 对象，先发初值，再发变化。按 Ctrl+C 结束客户端。 |
| `key` | 返回含 `key` 和 `status`（`acknowledged`、`unchanged` 或 `simulated`）的对象。需要启用可用的服务并允许写入。 |

三个流式接口均可省略 `--json`，结果不变。其余控制命令本身输出 JSON，不接受此参数。

### 面板名

```text
launcher clock bluetooth network audio brightness battery control-center power
microphone lock nearby calendar media notifications clipboard tray power-profiles
hub session
```

`hub` 和 `session` 的结果分别使用 `clock` 和 `power`。`ses open lock` 打开确认页，实际锁定依赖可信的外部锁屏器。`ses open audio --output HDMI-A-1` 要求输出名精确匹配 `ses stats` 中的 `outputs[].name`。省略时优先使用已知焦点屏，否则使用第一屏。排查合成器前先看是否返回 `invalid-panel`、`disabled`、`unavailable`、`no-output` 或 `output-unavailable`。只读等受限模式、缺少电池和模块不受支持都可能导致面板无法打开。面板即使打开，也可能提示设备缺失。

### 可观察状态

用 `ses subscribe audio --json` 持续观察。先读取 `topic`、`mode`（`native`、`readOnly` 或 `mock`）和 `status`，仅在 `ready` 时使用设备字段。单项读数可能为 null。数据不可用时状态可以是 `loading`、`unsupported`、`unavailable` 或 `error`。禁用的模块或受限的后台服务可能直接拒绝请求（`disabled`、`read-only`）。未知名称返回 `invalid-topic`。

| TOPIC | 就绪时的部分字段 |
|---|---|
| `audio` | `volume`, `muted`, `outputs`, `apps` |
| `microphone` | `micVolume`, `micOn`, `inputs` |
| `battery` | `percent`, `ac`, `charging`, `health`, `seconds`, `count` |
| `brightness` | `percent`, `current`, `maximum`, `actual`, `writable` |
| `power-profiles` | `active`, `count`, `degraded` |
| `network` | `powered`, `available`, `connected`, `online`, `wired`, `vpn`, `count`, `saved` |
| `bluetooth` | `powered`, `connected`, `count`, `paired` |
| `media` | `count`, `playing`, `hasTrack`, `hasArt`, `canSeek` |
| `notifications` | `count`, `active`, `popup`, `quiet` |
| `tray` | `count`, `attention`, `icons`, `menu`, `entries`, `canBack` |
| `session` | `active`, `suspend`, `hibernate`, `reboot`, `shutdown` |

列表仅给出计数。IPC 不提供读取剪贴板正文、传送凭据、运行任意程序或直接请求电源操作的接口。蓝牙链路已连接也不能证明特定服务已就绪。

### 硬件键

- `volume-up` 和 `volume-down` 每次调节五个百分点。下限为零，上限取 `services.volumeLimit` 和 100% 中的较小值。`mute` 切换输出静音，`mic-mute` 切换默认麦克风静音。
- `brightness-up` 和 `brightness-down` 为可写背光提供五个百分点的步进，范围 5–100%。
- `play-pause`、`previous` 和 `next` 需要播放器支持。注意 `invalid-key`、`read-only`、`unsupported`、`unavailable`、`denied`、`stale`、`failed` 和 `timeout`。超时后不要自动重复按键。

## 脚本中的 IPC v1

优先使用 CLI，固定兼容的客户端和守护进程版本。下文介绍 v1 实现细节。忽略未知的结果字段，仅发送已定义的请求字段，并检查版本和请求 ID。CLI 标准输出只包含解包后的结果。诊断、预览场景和具体报错文字没有跨版本稳定性保证。

守护进程锁定私有目录 `$XDG_RUNTIME_DIR/ses-DISPLAY`（仅所有者可用，权限 0700）。DISPLAY 取自 `WAYLAND_DISPLAY`，默认 `wayland-0`。ASCII 字母、数字和 `-_.` 以外的字节按百分号编码。两端需要相同的绝对运行时目录。相同 UID 的其他进程也能控制 SES。请勿转发套接字或在运行中删除它们。

- `v1.sock` 从能接收回复的地址接收一份不超过 2048 字节的 Unix JSON 数据报。操作为小写 `open`、`toggle`、`close`、`reload`、`stats` 或 `quit`。只有面板命令使用 `panel` 和可选的 `output`。CLI 等待回复 2 秒，重载时为 10 秒。
- `v1.events` 每条 Unix 流只接收一份以换行结尾的 JSON 请求，含换行至多 1024 字节。对端 UID 必须一致。操作为 `get`、`subscribe` 或 `key`，`topic` 填状态名或按键名。至多 32 个客户端，请求限时 5 秒，每行响应至多 4096 字节。消费过慢可能断开。订阅正常结束时收到 `"end":true`。已建立的订阅意外掉线后，CLI 退避重试至多七次，重发初始快照。数值可能重复，中间变化可能丢失。一次性请求不会重放。

下方是两个独立的请求与回复示例，先展示数据报，再展示音频模块禁用时的流式接口。每行一帧。

```text
{"v":1,"requestId":7,"op":"open","panel":"hub","output":null}
{"v":1,"requestId":7,"ok":true,"result":{"panel":"clock"}}
{"v":1,"requestId":8,"op":"get","topic":"audio"}
{"v":1,"requestId":8,"ok":false,"error":"disabled"}
```

`requestId` 为无符号 64 位整数。版本不支持、格式错误或繁忙时可能返回 `unsupported-version`、`invalid-frame` 或 `busy`。IPC 传输失败时，实际动作结果可能未知。请先重新检查状态。
