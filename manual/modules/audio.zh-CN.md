# 音频、麦克风与应用音量

[English](./audio.md) · [模块](./README.zh-CN.md) · [配置](../configuration/README.zh-CN.md) · [CLI 与 IPC](../integration/cli.zh-CN.md)

`modules.audio` 和 `modules.microphone` 默认都开启。输出音量显示在顶栏右侧，麦克风静音按钮默认固定在控制中心。检测到音量可调的播放流时，音频面板会显示应用音量。

以下布局把两个控件都放到顶栏上。**点击麦克风会立即切换静音状态。** 若只想查看麦克风，请用 `ses open microphone`。

```toml
[bar]
right = ["audio", "microphone"]
```

想节省空间，可以把麦克风留在控制中心，并将 SES 对输出和播放流的音量调节上限设为 80%。`services.volumeLimit` 的范围是 1–100，默认 100。该设置不会改变现有音量，也不会限制其他客户端。OSD 会提示默认输入和输出的音量及静音状态变化。单个播放流的音量变化不会触发提示。

```toml
[bar]
right = ["audio", "control-center"]
iconOnly = ["audio"]

[controlCenter]
pinned = ["microphone"]

[modules]
audio = true
microphone = true
osd = true

[services]
volumeLimit = 80
```

## 服务与诊断

原生后端使用 libpulse，需要能访问当前用户的 PulseAudio 服务，或 PipeWire 提供的 PulseAudio 兼容服务。修改操作需要服务端授权。SES 连接时不会主动启动服务。使用 `--read-only` 或 `services.readOnly = true` 可以查看设备，修改控件会被禁用。

```sh
ses get audio --json
ses get microphone --json
```

将 `get` 换成 `subscribe` 可持续观察变化。将对应的模块开关设为 `false` 可禁用该面板及其 IPC 主题。遇到 `unavailable` 时，检查 Pulse 服务是否运行，以及守护进程所在的用户会话能否访问它，再次查询。服务就绪后仍可能没有默认设备，此时对应的音量和静音状态为 `null`。

两个模块共用一个由事件驱动的音频工作线程，同时观察输入和输出。IPC 分别提供两组读数，省略设备名和应用名。分享面板截图前请检查这些信息。

## 输出音量

点击扬声器或运行 `ses open audio`。选择输出设备所在行即可更改服务端的默认输出。自行指定路由的应用可能仍使用其他设备。未设置默认输出时，顶栏会隐藏音量百分比。选择一个可用输出，再检查 `outputs`、`volume` 和 `muted`。

- 点击或拖动滑块即可调节。在顶栏条目或滑块上滚动，每步调节 2 个百分点。用 Tab 或上下键选中控件，左右键调节滑块，Enter 执行选中行的操作，Esc 返回或关闭。
- 中键点击顶栏条目或输出滑块可切换静音。在音频面板中，点击滑块旁的扬声器或选中输出滑块后按 Enter 也能切换静音。原生后端单独调节音量时会保留静音状态。
- 在合成器中绑定 `ses key volume-up`、`ses key volume-down`，每步调节 5 个百分点。绑定 `ses key mute` 可切换静音。SES 以音量最高的声道计算百分比，按比例调节所有声道以保持平衡，并合并对同一滑块的连续调节。

## 麦克风

运行 `ses open microphone` 查看输入音量或静音状态和输入设备列表。点击输入设备所在行，或用 Tab 选中后按 Enter，即可设置默认音源。有多个输入设备或没有默认输出时，音频面板也会显示输入控件。列表会排除监听播放输出的音源。未显示默认输入时，选择实际的输入源，再检查 `inputs`、`micVolume` 和 `micOn`。

点击麦克风所在行、控制中心按钮或顶栏图标即可切换静音，也可绑定 `ses key mic-mute`。SES 仅提供静音和音源选择，输入增益请在音频服务的混音器中调节。`micOn` 表示默认音源未静音，无法据此判断应用是否正在录音。静音一个输入不会影响其他音源。SES 读取服务端属性，不采集音频样本。

## 应用音量

在应用播放声音时运行 `ses open audio`。SES 最多列出 128 个音量可调的 PulseAudio 播放流（sink input），每个流在设备列表下方都有独立滑块。一个应用可以有多个播放流。可点击、拖动、滚动，或选中滑块后按左右键。音量上限同样适用。此功能没有单独的模块、单流静音按钮、专用快捷键或设置单个播放流音量的 IPC 命令。

原生后端只在音频面板需要时订阅播放流详情。`ses get audio` 中的 `apps` 统计当前观察到的条目数，面板关闭时可能为零。如果没有滑块，先开始播放，检查应用是否使用同一服务并允许调节播放流音量，再打开面板。播放流重启后请重新选择对应行。切换曲目的方法见[媒体](./media.zh-CN.md)。
