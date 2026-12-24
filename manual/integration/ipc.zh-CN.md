# IPC 与脚本

[English](ipc.md) · [手册首页](../README.zh-CN.md) · [命令和面板名称](cli.zh-CN.md) · [环境变量](environment.zh-CN.md) · [安全与隐私](../security.zh-CN.md)

写脚本时，通常直接在 SES 所在的 Wayland 显示上调用客户端就够了。`ses get audio --json` 读取一次状态。`ses subscribe audio --json` 先输出当前状态，以后每次变化输出一行 JSON。建议让客户端和守护进程使用同一版本。

## 读取默认音量

下面的 Python 3 脚本可以区分设备没有读数和音量确实为零。命令成功时退出码为 0，程序处理过的错误返回 1，并在标准错误中输出以 `ses:` 开头的消息。进程被信号终止时，退出码可能不同。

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

## 订阅主题

读取设备字段前，先看 `topic`、`mode` 和 `status`。正常运行时 `mode` 为 `native` 或 `readOnly`。即使状态为 `ready`，个别读数仍可能为 `null`。其他状态包括 `loading`、`unsupported`、`unavailable` 和 `error`。主题名不存在时返回 `invalid-topic`。服务停用或受限时可能返回 `disabled` 或 `read-only`。

| 主题 | `ready` 状态下的其他字段 |
|---|---|
| `audio` | `volume`, `muted`, `outputs`, `apps` |
| `microphone` | `micVolume`, `micOn`, `inputs` |
| `battery` | `percent`, `ac`, `charging`, `health`, `seconds`, `count` |
| `brightness` | `percent`, `current`, `maximum`, `actual`, `writable` |
| `power-profiles` | `active`, `count`, `degraded` |
| `network` | `primary`, `connectivity`, `powered`, `available`, `connected`, `online`, `wired`, `vpn`, `count`, `saved`, `autoConnect`, `addresses`, `gateways`, `dns`, `editable`, `removable`, `unavailableRows`, `canDisconnect` |
| `bluetooth` | `powered`, `connected`, `count`, `paired` |
| `media` | `count`, `pinned`, `playing`, `hasTrack`, `hasArt`, `canSeek` |
| `notifications` | `unread`, `count`, `active`, `popup`, `quiet` |
| `tray` | `count`, `attention`, `icons`, `menu`, `entries`, `canBack` |
| `session` | `active`, `suspend`, `hibernate`, `reboot`, `shutdown` |

除 `microphone` 外，各主题还会用 `feedback` 表示当前或最近一次操作的结果。蓝牙已连接不一定表示音频配置已就绪。列表只返回数量，接口不提供剪贴板正文或凭据。

`get` 会等待加载结束，服务仍不可用时返回错误。`subscribe` 也会等待首次加载，之后会报告状态变化，包括服务断开。订阅没有周期性心跳，长时间没输出可能只是状态没变。

## 命令返回值

- `open` 和 `toggle` 在 `panel` 中返回顶层面板名或 `null`。`hub` 返回 `clock`，`session` 返回 `power`。收到回复时，合成器可能还没显示这一帧。`close` 即使没有面板可关也返回 `{"panel":null}`。
- `reload` 在新设置生效后返回面板状态，图片可能稍后才解码完成。`quit` 返回面板状态并结束订阅。
- `stats` 包含 `outputs`、`panelOutput`、`services`、`compositor` 和资源计数。这些数据用于排查问题，字段和统计方式可能调整。
- `key` 返回 `key` 和 `status`，常见结果是 `acknowledged` 和 `unchanged`。可能的错误有 `invalid-key`、`read-only`、`unsupported`、`unavailable`、`denied`、`stale`、`failed` 和 `timeout`。超时后先查当前状态再决定是否重试。关闭客户端无法撤回已提交的操作。

## 直接连接套接字

下面介绍当前实现的 v1 协议。客户端在成功时只输出 `result` 的内容。直接连接时需要处理完整消息。使用 UTF-8 编码的 JSON，`v` 填 1，`requestId` 为无符号 64 位整数，`op` 为小写操作名。多余的请求字段会被拒绝。核对响应版本和编号后，根据 `ok` 读取 `result` 或 `error`。解析结果时允许出现新字段。

套接字目录是 `$XDG_RUNTIME_DIR/ses-DISPLAY`。例如 `WAYLAND_DISPLAY=wayland-1` 对应 `ses-wayland-1`。未设置时用 `wayland-0`。ASCII 字母、数字和 `-_.` 原样保留，其他字节使用小写十六进制的百分号编码。

SES 以 `0700` 权限创建目录并独占加锁。目录为符号链接、属主不符或允许其他用户访问时会拒绝启动。套接字权限受进程的 umask 影响。正常退出时删除套接字，保留目录。异常退出后，下一个取得锁的进程会清理旧套接字。相同位置存在其他类型的文件时会停止启动。同一用户的其他进程可以控制 SES，建议保持目录私有，不转发套接字。

### 控制套接字

先绑定回复地址，再向 `v1.sock` 发送 Unix 数据报，每个请求一条。没有回复地址的发送方会被忽略。`open` 和 `toggle` 接受 `panel` 和可选的 `output`。`close`、`reload`、`stats` 和 `quit` 省略这两个字段，或将其设为 `null`。下面每行是一条数据报。命令行客户端会在本地拦截无效面板名。

`wallpaperinfo` 查询壁纸策略，可带 `output`。`wallpaper` 还会请求刷新。回复中的 `outputs` 可能含有屏幕名和图片路径。分享诊断信息时请隐藏私人路径。要对照已保存和正在显示的图片，可用 `ses wallpaper get --json`。

```text
{"v":1,"requestId":7,"op":"open","panel":"hub","output":null}
{"ok":true,"requestId":7,"result":{"panel":"clock"},"v":1}
{"v":1,"requestId":8,"op":"open","panel":"invalid","output":null}
{"error":"invalid-panel","ok":false,"requestId":8,"v":1}
```

每个请求最多 2048 字节。SES 每轮最多处理 32 条。客户端写入限时 2 秒，等待回复通常为 2 秒，`reload` 为 10 秒。最多 32 个调用者可以等待同一次重载。读取期间有新请求到达时，会再读一次才应用。其他命令可能更早返回。

### 事件套接字

以相同用户身份连接 Unix 流式套接字 `v1.events`。发送一个以 LF 结尾的请求，保持连接以接收回复。`get` 和 `subscribe` 在 `topic` 中填写主题名。`key` 则把按键名放在 `topic` 中。下面是换行符之前的完整请求。

```json
{"v":1,"requestId":9,"op":"get","topic":"audio"}
```

一个连接只接受一次请求，最多同时连接 32 个客户端。包括 LF 在内，请求最多 1024 字节，单条回复最多 4096 字节。服务端允许 5 秒接收请求，再等 5 秒取得第一个结果。客户端写入限时 2 秒，首次读取限时 7 秒。同一服务的按键请求依次执行。

读取太慢的订阅者可能被断开。已建立的订阅意外断开后，客户端最多重连七次，间隔从 100 毫秒增加到 3.2 秒。重新收到的状态可能重复，也可能跳过中间变化。一次性请求、首次连接失败或服务明确通知退出时不会自动重试。

### 协议错误

遇到 `unsupported-version` 时核对两端版本。`invalid-frame` 或 `invalid-arguments` 通常与长度、消息边界和必填字段有关。解析失败时若还没有读到编号，服务端可能用编号 0 回复，客户端会报 `invalid response`。`busy` 表示达到容量上限。退出时未完成的一次性请求可能收到 `cancelled`。

实现见[控制套接字](../../src/ipc.rs)和[事件处理](../../src/wayland/observe.rs)。开发文档还收录了[订阅回复示例](../development/testing.zh-CN.md#事件流示例)。
