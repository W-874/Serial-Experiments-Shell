# 通过 MPRIS 控制媒体播放

[English](./media.md) · [模块](./README.zh-CN.md) · [配置](../configuration/README.zh-CN.md) · [CLI 与 IPC](../integration/cli.zh-CN.md)

`modules.media` 默认开启。点击时钟可查看播放器提供的当前曲目、艺人、专辑、封面和进度。`ses open media` 只打开播放器面板。播放器需要在同一条会话 D-Bus 上提供 MPRIS 接口，且允许 SES 访问。调整播放音量请使用[音频](./audio.zh-CN.md)模块。

## 布局

保留时钟及其默认信息中心即可打开媒体控件。`media` 不能直接放进顶栏的布局数组。

```toml
[bar]
left = []
center = ["clock"]
right = []
```

若已有其他顶栏，想单独使用 SES 媒体面板，可以隐藏 SES 顶栏并关闭信息中心的其他区域。在合成器中绑定 `ses toggle media` 或 `ses toggle hub`。设 `modules.media = false` 可关闭媒体模块及其 IPC 控制。

```toml
[bar]
enable = false

[modules]
media = true
calendar = false
notifications = false
```

## 选择与控制播放器

- SES 查找 `org.mpris.MediaPlayer2.*` 总线名称，通过 `/org/mpris/MediaPlayer2` 上的 `org.mpris.MediaPlayer2.Player` 接口访问播放器。按播放中、已暂停、已停止的顺序优先选择，同一状态下优先选择最近活动的播放器。已停止的播放器只有在仍提供曲目 ID 或标题时才会出现。
- 有多个候选播放器时，点击标题区域依次切换。只要 SES 仍在跟踪该播放器，就优先使用这一选择。悬停可查看详情。选择只在本次跟踪期间有效。当面板和 IPC 客户端都不再需要媒体数据时，SES 可以释放播放器列表。重新打开时可能会选到其他播放器。
- 点击上一首、播放或暂停、下一首按钮控制播放。点击或拖动进度条可以跳转。用 Tab 或上下键选中控件，按 Enter 或空格激活按钮，Esc 关闭。选中进度条后，左右键每次跳转曲目总时长的 5%。在带日历的信息中心里，焦点位于其他位置时，左右键切换月份。
- 在合成器中绑定 `ses key previous`、`ses key play-pause` 和 `ses key next`。它们会操作当前选中的播放器，可能影响正在播放的内容。进度跳转和播放器选择只能在面板中操作。原生只读模式（`services.readOnly = true` 或 `--read-only`）允许切换所选播放器，但禁用播放控制。

## 检查播放状态

对同一个守护进程运行以下命令。按 Ctrl+C 结束订阅。

```sh
ses get media --json
ses subscribe media --json
```

| 现象 | 排查方法 |
|---|---|
| 看不到播放器 | 信息中心会省略媒体卡片。用 `ses open media` 查看空状态或错误。开始播放，启用播放器的 MPRIS 集成并检查会话总线。再次运行 `get`，查看 `hasTrack` 和 `count`。 |
| 控件不可用 | 检查只读模式、播放器的 `CanControl` 和各项播放能力。直播流可能没有有效的 `mpris:trackid` 或大于零的 `mpris:length`。通过 `SetPosition` 跳转需要这两项以及 `CanSeek`。可检查 `canSeek`。无法读取进度时显示 `--:--`。 |
| 封面缺失 | 卡片宽度不足 320 个逻辑像素时会隐藏封面。`hasArt` 表示已解码播放器提供的封面，结果可能稍后才出现。请检查下文的来源与尺寸限制。 |

## 封面、隐私与开销

SES 接受播放器提供的本地 `file:` 封面 URI，跳过符号链接和远程网址。播放器封面必须是常规 PNG 或 JPEG 文件，最大 4 MiB，尺寸不超过 2048 × 2048 像素。SES 在界面线程之外依次解码封面，保留每边最多 256 像素的缩略图。可将 `theme.mediaCover` 设为符合相同大小和尺寸限制的本地 PNG，作为备用封面。相对路径从配置文件所在目录解析。用 `ses check-config` 验证文件。

面板中的当前标题和封面可能透露你正在收听的内容。IPC 返回数量和 `playing` 等状态标志，省略标题、路径和图像。SES 最多跟踪 32 个 MPRIS 名称，合并同一连接的别名，响应名称所有者变化、属性变化和跳转信号。播放器可见且播放进度正在变化时，SES 每秒在本地估算一次进度，无需每秒查询播放器。
