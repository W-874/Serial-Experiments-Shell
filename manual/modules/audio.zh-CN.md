# 音量与麦克风

[English](audio.md) · [手册首页](../README.zh-CN.md) · [模块索引](README.zh-CN.md) · [媒体播放](media.zh-CN.md) · [音量提示](display.zh-CN.md)

点击扬声器可以选择输出设备，或单独调整正在播放声音的应用。控制中心里的麦克风按钮会立即切换默认输入的静音状态。如果只想看看当前状态，运行 `ses open microphone`。

![音量面板中，总音量和应用音量各有一个滑块](../../assets/screenshots/audio.png)

## 输出音量

在 `ses open audio` 打开的面板里点击设备，就能把它设为默认输出。自行指定了输出的应用可能仍然使用原设备。没有默认输出时，SES 会隐藏音量百分比。

| 操作 | 鼠标 | 键盘 |
| --- | --- | --- |
| 调节音量 | 点击或拖动滑块 | 用 Tab 或上下键选中滑块，再按左右键 |
| 每次调节两个百分点 | 在顶栏图标或滑块上滚动 | 选中滑块后按左右键 |
| 切换静音 | 点击滑块旁的扬声器，或中键点击顶栏图标或输出滑块 | 选中输出滑块后按 Enter |
| 选择设备 | 点击设备所在行 | 选中该行后按 Enter |

调节音量会保留静音状态和声道平衡。百分比取音量最大的声道。连续拖动时，SES 会合并发给同一设备的请求。设置[全局快捷键](../integration/compositors.zh-CN.md)时，可以用 `ses key volume-up` 和 `ses key volume-down` 每次调节五个百分点，用 `ses key mute` 切换静音。

## 麦克风

运行 `ses open microphone`，选择一个输入设备作为默认输入。有多个输入设备或没有默认输出时，音量面板也会列出输入设备。列表不包含用于监听播放输出的虚拟音源。经常需要静音的话，可以把两个按钮都放在顶栏。

```toml
version = 2
layout.right = ["audio", "microphone"]
```

点击麦克风按钮或绑定 `ses key mic-mute` 可以切换当前输入的静音状态，其他输入不受影响。在麦克风按钮上滚动，每格调节默认输入音量两个百分点。音频服务没有可用输入设备时，按钮会隐藏。SES 读取音频服务的设置，不采集声音。麦克风未静音也不代表有应用正在录音。

## 应用音量

播放声音时打开音量面板，每条允许调节的播放流都有独立的滑块。一个浏览器可能占好几行。SES 最多列出 128 条音量可写的 PulseAudio 播放流（sink input）。停止再播放后，同一个应用可能出现在新的一行。

点击、拖动、滚动或按左右键都可以调节选中的滑块。单条播放流只能在面板中调节，没有单独的模块、静音开关、IPC 写入命令或快捷键。

## 限制音量上限

下面的配置把麦克风固定在控制中心，隐藏顶栏上的音量百分比，并把 SES 能调到的最高音量限制在 80%。这个上限同时适用于输出和应用音量，不会主动降低现有音量，也不限制其他混音器。默认值为 100，可设为 1–100。

```toml
version = 2
layout.right = ["audio", "control-center"]
layout.iconOnly = ["audio"]
layout.control-center = ["microphone"]
modules.osd.enable = true
modules.audio.volumeLimit = 80
```

默认设备的音量或静音状态变化时，会出现[屏幕提示](display.zh-CN.md)。调节单个应用的音量不会触发提示。

## 列表里找不到设备

SES 通过 libpulse 连接当前用户的 PulseAudio 服务或 PipeWire 的 PulseAudio 兼容服务，不会自行启动音频服务。只读模式下可以查看设备。要修改设置，还需要退出只读模式，并且音频服务允许这项操作。

下面的命令适用于 sh、Bash、zsh 和 fish。把 `get` 换成 `subscribe` 可以持续查看变化。

```sh
ses get audio --json
ses get microphone --json
```

`unavailable` 通常表示无法连接音频服务。服务运行时，`outputs` 或 `inputs` 也可能为零。没有默认设备时，`volume` 和 `muted` 或 `micVolume` 和 `micOn` 可能是 `null`。`micOn` 表示默认输入未静音。`apps` 只统计当前观察到的播放流，面板关闭时可能为零。

两个模块共用一个连接，同时读取输入和输出。它们各有开关和 [IPC 订阅主题](../integration/ipc.zh-CN.md)。关闭 `modules.audio` 后仍然可以用 `modules.microphone`。两项查询都省略了设备名和应用名。
