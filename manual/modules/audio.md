# Audio, microphone and per-application volume

[简体中文](./audio.zh-CN.md) · [Modules](./README.md) · [Configuration](../configuration/README.md) · [CLI and IPC](../integration/cli.md)

`modules.audio` and `modules.microphone` are both on by default. Output volume appears on the right and microphone mute is pinned in the control center. The audio panel includes per-application volume whenever it finds adjustable playback streams.

Put both controls directly on the bar with this layout. **Clicking the microphone toggles mute immediately.** To inspect it without toggling, use `ses open microphone`.

```toml
[bar]
right = ["audio", "microphone"]
```

For a compact bar, keep the microphone in the control center and limit output and stream adjustments made by SES to 80%. `services.volumeLimit` accepts 1–100, default 100. It leaves existing levels and changes by other clients alone. The OSD shows level and mute changes for the default input and output. Individual stream levels do not trigger it.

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

## Server and diagnostics

Native controls use libpulse and require access to the user's PulseAudio server or PipeWire's PulseAudio-compatible server. The server must permit the requested changes. SES connects without spawning a server. With `--read-only` or `services.readOnly = true` you can inspect devices, but controls are disabled.

```sh
ses get audio --json
ses get microphone --json
```

Use `subscribe` in place of `get` to follow changes. To disable a panel and its IPC topic, set the corresponding module flag to `false`. For `unavailable`, check that the Pulse server is running and reachable from the daemon's user session, then query again. A ready server can still have no default device. The corresponding level and mute state will be `null`.

Both modules share one event-driven audio worker and observe inputs and outputs together. IPC topics separate the two sets of readings and omit device and application names. Review panel screenshots before sharing.

## Output volume

Click the speaker or run `ses open audio`. Select an output row to change the server default. Applications with their own routing may keep using another device. A missing default hides the volume percentage. Choose an available output, then check `outputs`, `volume` and `muted`.

- Click or drag the slider. Scroll over the bar entry or slider for two percentage points per step. Use Tab or Up/Down to focus a control, Left/Right to adjust a slider, Enter to activate a row and Esc to go back or close.
- Middle-click the bar entry or output slider to mute or unmute. In the audio panel, clicking the speaker next to the slider or pressing Enter on the focused output slider also toggles mute. A native volume change alone leaves mute unchanged.
- Bind `ses key volume-up` and `ses key volume-down` in the compositor for five-point steps. Use `ses key mute` to toggle mute. SES uses the loudest channel for the percentage and scales channels together to preserve balance. It combines consecutive slider changes to the same target.

## Microphone

Run `ses open microphone` to see the input level or mute state and a list of input devices. Click an input row or focus it with Tab and press Enter to set the default source. The audio panel also shows inputs when there are several or there is no default output. Playback monitors are excluded. If no default input appears, select an actual source and check `inputs`, `micVolume` and `micOn`.

Click the microphone row, control center button or bar icon, or bind `ses key mic-mute`. SES offers mute and source selection only. Adjust input gain in the audio server's mixer. `micOn` means the default source is unmuted. It cannot tell you whether an application is recording. Muting one input leaves other sources alone. SES reads server properties without capturing audio samples.

## Per-application volume

Run `ses open audio` while an application is playing. SES lists up to 128 PulseAudio sink inputs with writable volume, each with its own slider below the devices. One application may have several streams. Click, drag, scroll or focus the slider and press Left/Right. The same volume limit applies. There is no separate module, per-stream mute button, key binding or IPC command to set a stream.

The native backend subscribes to stream details only while the audio panel needs them. `apps` in `ses get audio` counts the currently observed rows and can be zero with the panel closed. For a missing slider, start playback, check that the application uses the same server and supports writable volume, then reopen the panel. If a stream restarts, select its new row. For track navigation see [Media](./media.md).
