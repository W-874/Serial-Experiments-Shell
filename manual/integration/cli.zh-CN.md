# CLI 与本地 IPC

[English](cli.md) · [合成器](compositors.zh-CN.md) · [主题](themes.zh-CN.md) · [安全与隐私](../security.zh-CN.md)

运行 `ses --help` 查看当前二进制支持的名称。示例假设 PATH 中含 `ses`，相对文件路径从仓库根目录解析。正常成功退出码为 0，可处理的错误为 1，错误消息以 `ses:` 开头并写入标准错误。先判断退出码，再解析标准输出。进程被信号终止时状态码可能不同。

## 启动和离线操作

```text
ses [help|-h|--help]
ses --version|-V
ses daemon [--config FILE] [--mock] [--read-only] [--fixed-time] [--no-icons]
ses check-config [--config FILE]
ses render [SCENE|all|review] [--out PATH] [--config FILE] [--output NAME]
           [--width N] [--height N] [--scale N] [--no-icons]
ses theme [help|-h|--help|list|licenses]
ses theme show|check [--preset NAME | --config FILE]
ses theme export [--preset NAME | --config FILE] [--format json|css | [--format template] --template FILE]
```

不带参数的 `ses` 等同于 `ses --help`。本版本的 `ses --version` 和 `ses -V` 均打印 `ses 0.1.0`，表示**当前客户端程序**的版本。用 `ses theme --help` 查看主题参数。选项和值要分开传入，名称区分大小写。

这一组只有 `daemon` 需要 Wayland 会话。它在前台运行，日志写入标准错误，每个显示连接只允许一个实例。默认使用真实服务。运行 `ses daemon --read-only --config examples/standalone.toml` 可查看面板并禁止设备写入。重载无法解除此限制。只读配置仍可能绘制顶栏、壁纸和 OSD。`--mock` 模拟设备和桌面事件，仍创建 Wayland 图层，无法使用真实启动器、托盘和剪贴板。`--no-icons` 使用备用文字标签。

`--read-only` 还会禁止启动应用、切换工作区、记录剪贴板、接管通知和访问托盘。与 `--mock` 一起使用时也会禁止模拟写入。`--fixed-time` 将时钟固定为 2026-12-21 02:41，并暂停定时更新播放进度，真实服务活动和超时计时仍会继续。只想预览且不创建 Wayland 表面时，使用[离线渲染](../gallery.zh-CN.md)。

`daemon` 和 `check-config` 读取指定文件。未指定时依次查找 `$XDG_CONFIG_HOME`（通常为 `~/.config`）和 `$XDG_CONFIG_DIRS`（通常为 `/etc/xdg`）下的 `ses/config.toml`，仅使用首个匹配项。自动查找不到时使用默认配置，显式指定的文件缺失会报错。`check-config` 校验配置、封面和壁纸解码，并打印 `OK PATH`。该检查不保证字体、合成器或服务可用。`render` 和主题命令在未指定配置文件时使用内置值。

守护进程监听选中的路径，包括文件被替换的情况。它不会合并配置，也不会在重载时重新搜索。只有绝对路径的 XDG 基目录有效。用户文件不可读、内容无效或为悬空符号链接时直接报错。切换配置文件或启动参数需要重启。相对资源路径的解析见[配置规则](../configuration/README.zh-CN.md)。

```sh
ses --help
ses --version
ses check-config --config examples/standalone.toml
ses render audio --width 1440 --height 900 --scale 1.25 --out audio.png
ses render all --out renders/panels
ses render review --out renders/review
ses theme list
ses theme licenses
ses theme show --preset ses
ses theme check --config examples/daily.toml
ses theme export --preset material-3 --format css
ses theme export --template examples/themes/foot.ini.tmpl
```

`render` 默认将 PNG 保存为 `SCENE.png`，默认场景为 `hub`。单图输出的父目录需要事先存在。`all` 和 `review` 会创建目录（默认 `renders`），可能覆盖已有图片。`review` 使用六个固定的 1.5 倍页面布局。其他场景默认模拟 `eDP-1` 上 1366 × 768 逻辑像素、缩放 1 倍。用 `--output` 指定模拟输出名以匹配分屏规则。宽度范围 160–16384，高度 80–8192，缩放 0.5–8，缓冲区上限 33,554,432 像素。缺失素材、禁用面板或无效尺寸都可能导致渲染失败。附近分享场景需要 `fixtures/nearby.json` 或配置中指定的快照。`all` 包含以下场景。

```text
bar hub control-center collected network bluetooth audio brightness battery power
nearby nearby-select nearby-timeout nearby-invalid network-focus long-ssid no-media
no-notifications no-battery network-off bluetooth-off power-confirm six-weeks
```

渲染成功时写入文件，不返回 JSON。批量渲染中途失败时，已写入的 PNG 可能保留。`review` 忽略输出名、尺寸和缩放参数。单图渲染还接受模拟界面能打开的面板名，如 `calendar`、`media` 和 `microphone`。此回退行为属于实现细节。模拟界面没有真实剪贴板或托盘。`all` 只使用上方场景列表。

`theme list` 每行列出一个预设名。`licenses` 输出许可声明。`show` 输出 TOML 片段，`check` 在静态配置合法时打印 `OK PRESET`。`export` 默认输出 JSON，也支持 CSS 和模板填充。对比度不足、参数冲突或占位符未知会失败。详见[调色板导出](themes.zh-CN.md)。

主题命令未指定来源时使用 `ses` 预设。`--preset` 和 `--config` 最多选一个。解析配置时不会读取图片。UTF-8 模板上限为 64 KiB，指定模板时默认采用模板格式，不能再选择 JSON 或 CSS。要保存文件，请自行重定向标准输出。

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

同一个守护进程在所有输出上合计只能打开一个根面板。打开其他面板会替换当前面板。`close` 关闭整个面板及其子页面。`quit` 不会取消自启动，服务管理器可能按重启策略启动新实例。

脚本应在解析结果前检查退出状态。下面的 Python 3 示例只读取状态，输出默认音频设备的音量或无法获取的原因。设置全局快捷键时，可在[合成器](compositors.zh-CN.md)中绑定一条 `ses toggle launcher` 这样的命令。

```python
import json
import subprocess
import sys

result = subprocess.run(["ses", "get", "audio", "--json"], capture_output=True, text=True)
if result.returncode:
    sys.exit(result.stderr.strip() or "SES client failed")
audio = json.loads(result.stdout)
if audio.get("status") == "ready" and audio.get("volume") is not None:
    print(f"{audio['volume']}%")
else:
    print("No volume reading")
```

### 面板名

```text
launcher clock bluetooth network audio brightness battery control-center power
microphone lock nearby calendar media notifications clipboard tray power-profiles
hub session
```

`hub` 和 `session` 的结果分别使用 `clock` 和 `power`。`ses open lock` 打开确认页，实际锁定依赖可信的外部锁屏器。`ses open audio --output HDMI-A-1` 要求输出名精确匹配 `ses stats` 中的 `outputs[].name`。省略时优先使用已知焦点屏，否则使用第一屏。排查合成器前先看是否返回 `invalid-panel`、`disabled`、`unavailable`、`no-output` 或 `output-unavailable`。只读等受限模式、缺少电池和模块不受支持都可能导致面板无法打开。面板即使打开，也可能提示设备缺失。

`notifications`、`clipboard`、`tray` 和 `power-profiles` 需要显式启用。`nearby` 还需要启用扩展并提供快照。信息中心要求日历、媒体或通知中至少一项可用。`--mock` 下的启动器只显示提示。原生后端使用 `--read-only` 时可以搜索应用，不能执行。

### 可观察状态

用 `ses subscribe audio --json` 持续观察。先读取 `topic`、`mode`（`native`、`readOnly` 或 `mock`）和 `status`，仅在 `ready` 时使用设备字段。单项读数可能为 null。数据不可用时状态可以是 `loading`、`unsupported`、`unavailable` 或 `error`。禁用的模块或受限的后台服务可能直接拒绝请求（`disabled`、`read-only`）。未知名称返回 `invalid-topic`。

| TOPIC | 就绪时除 `topic`、`mode`、`status` 以外的字段 |
|---|---|
| `audio` | `volume`, `muted`, `outputs`, `apps` |
| `microphone` | `micVolume`, `micOn`, `inputs` |
| `battery` | `percent`, `ac`, `charging`, `health`, `seconds`, `count` |
| `brightness` | `percent`, `current`, `maximum`, `actual`, `writable` |
| `power-profiles` | `active`, `count`, `degraded` |
| `network` | `powered`, `available`, `connected`, `online`, `wired`, `vpn`, `count`, `saved`, `autoConnect`, `addresses`, `gateways`, `dns`, `editable`, `removable`, `unavailableRows`, `canDisconnect` |
| `bluetooth` | `powered`, `connected`, `count`, `paired` |
| `media` | `count`, `playing`, `hasTrack`, `hasArt`, `canSeek` |
| `notifications` | `count`, `active`, `popup`, `quiet` |
| `tray` | `count`, `attention`, `icons`, `menu`, `entries`, `canBack` |
| `session` | `active`, `suspend`, `hibernate`, `reboot`, `shutdown` |

除 `microphone` 外，就绪状态还会附带当前或上次操作的 `feedback`。`get` 会等待首次加载完成，数据未就绪时返回错误。`subscribe` 等待首次加载后推送快照变化，包括可用状态的变化，没有定时心跳。列表仅给出计数。IPC 不提供读取剪贴板正文、传送凭据、运行任意程序或直接请求电源操作的接口。蓝牙链路已连接也不能证明特定服务已就绪。

### 硬件键

- `volume-up` 和 `volume-down` 每次调节五个百分点。下限为零，上限取 `services.volumeLimit` 和 100% 中的较小值。`mute` 切换输出静音，`mic-mute` 切换默认麦克风静音。
- `brightness-up` 和 `brightness-down` 为可写背光提供五个百分点的步进，范围 5–100%。
- `play-pause`、`previous` 和 `next` 需要播放器支持。注意 `invalid-key`、`read-only`、`unsupported`、`unavailable`、`denied`、`stale`、`failed` 和 `timeout`。超时后不要自动重复按键。

## 脚本中的 IPC v1

脚本优先使用 CLI，客户端与守护进程保持同一发布版本。下文记录 v0.1.0 的协议实现。`v` 表示帧格式版本。后续版本的兼容性、诊断字段、计数器、预览场景和具体报错文字都没有稳定性承诺。

### 目录和生命周期

两端都使用 `$XDG_RUNTIME_DIR/ses-DISPLAY`，需要与守护进程相同的运行时目录绝对路径和 `WAYLAND_DISPLAY`。未设置显示名时默认使用 `wayland-0`。SES 保留 ASCII 字母、数字和 `-_.`，其他字节使用小写十六进制百分号编码。例如 `WAYLAND_DISPLAY=wayland-1` 时，控制套接字位于 `$XDG_RUNTIME_DIR/ses-wayland-1/v1.sock`。

SES 以 `0700` 权限创建目录，拒绝符号链接、属主不符或对组及其他用户开放的目录。套接字权限取决于进程的 umask。守护进程对目录持有独占锁，同一显示连接上的第二个实例启动失败。正常退出时移除两个套接字并释放锁，保留目录。异常退出后，下次取得锁的进程会清理残留套接字。如果相应位置是其他类型的文件，启动会中止。请勿删除正在使用的套接字、放宽权限或转发套接字。相同 UID 的其他进程也能控制 SES。详见[安全与隐私](../security.zh-CN.md)。

### 帧格式、限制和并发请求

使用 UTF-8 JSON 对象。每个请求必须含 `v`（1）、`requestId`（无符号 64 位整数）和小写 `op`。未知请求字段会被拒绝。用 ID 跟踪未完成的请求，先核对返回的版本和 ID，再读取 `ok` 和相应的 `result` 或 `error`。应容忍新增的结果字段。CLI 成功时只打印 `result`，错误写入标准错误。

| 端点 | 格式和操作 | 当前实现的限制 |
|---|---|---|
| `v1.sock` | 每个请求一份 Unix 数据报。先绑定可接收回复的地址，无名发送端会被忽略。`open` 和 `toggle` 使用 `panel` 和可选的 `output`。`close`、`reload`、`stats`、`quit` 需省略这两个字段或设为 `null`。 | 请求最多 2048 字节，每轮最多处理 32 份数据报。CLI 写入超时 2 秒，等待回复 2 秒，`reload` 等待 10 秒。 |
| `v1.events` | 每个请求使用独立的 Unix 流连接，对端 UID 必须相同。发送一行以 LF 结尾的 JSON，保持连接以接收回复。`get` 和 `subscribe` 的 `topic` 为状态名，`key` 的 `topic` 为按键名。 | 最多 32 个客户端。请求至多 1024 字节，每行回复至多 4096 字节，均含 LF。服务端等待请求 5 秒，收到后再给首次结果 5 秒。CLI 写入超时 2 秒，首次读取超时 7 秒。 |

- 重载共用一个工作线程。读取过程中收到新请求时，先重新读取再应用。最多 32 个等待回复的客户端共享最后一次重载结果，其他命令可能更早返回。
- 同一后端的按键请求要等已提交的操作完成。超时或传输失败时结果可能未知，再次操作前应先读取当前状态。断开客户端无法撤回已发给服务的写请求。
- 订阅在首份快照后可以无限期空闲。读取过慢可能断开。已建立的订阅意外掉线时，CLI 最多重试七次，间隔从 100 毫秒逐步增至 3.2 秒。新连接的初始快照可能重复旧值，也可能漏掉中间变化。一次性请求、首次连接失败和明确结束的订阅都不会重试。

### 实测报文

以下报文来自隔离 Wayland 会话中的上述模拟守护进程。前两组请求和回复使用 `v1.sock`，每行一份数据报。直接发送未知面板名时由服务端报错，使用 CLI 时会先在本地检查。

```text
{"v":1,"requestId":7,"op":"open","panel":"hub","output":null}
{"ok":true,"requestId":7,"result":{"panel":"clock"},"v":1}
{"v":1,"requestId":8,"op":"open","panel":"invalid","output":null}
{"error":"invalid-panel","ok":false,"requestId":8,"v":1}
```

接下来两组各用一条 `v1.events` 连接。模拟按键将初始音量从 64 调到 69。

```text
{"v":1,"requestId":9,"op":"get","topic":"audio"}
{"ok":true,"requestId":9,"result":{"apps":2,"feedback":"idle","mode":"mock","muted":false,"outputs":2,"status":"ready","topic":"audio","volume":64},"v":1}
{"v":1,"requestId":10,"op":"key","topic":"volume-up"}
{"ok":true,"requestId":10,"result":{"key":"volume-up","status":"simulated"},"v":1}
```

最后一条连接只发送一个订阅请求。守护进程依次返回初始状态、另一客户端运行 `ses key mute` 后的变化，以及 `ses quit` 触发的结束帧。

```text
{"v":1,"requestId":11,"op":"subscribe","topic":"audio"}
{"ok":true,"requestId":11,"result":{"apps":2,"feedback":"idle","mode":"mock","muted":false,"outputs":2,"status":"ready","topic":"audio","volume":69},"v":1}
{"ok":true,"requestId":11,"result":{"apps":2,"feedback":"idle","mode":"mock","muted":true,"outputs":2,"status":"ready","topic":"audio","volume":69},"v":1}
{"end":true,"ok":true,"requestId":11,"v":1}
```

遇到 `unsupported-version` 时检查两端版本。`invalid-frame` 或 `invalid-arguments` 需要核对长度、操作、字段及分帧。`busy` 表示请求已满。解析请求前发生的错误可能携带 ID 0，因此 CLI 可能报 `invalid response`。关闭时尚未完成的一次性流请求可能收到 `cancelled`。实现限制可查阅[控制套接字](../../src/ipc.rs)和[流处理代码](../../src/wayland/observe.rs)。
