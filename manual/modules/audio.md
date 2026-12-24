# Volume and microphone

[简体中文](audio.zh-CN.md) · [Manual](../README.md) · [Modules](README.md) · [Media playback](media.md) · [Volume indicator](display.md)

Click the speaker to choose an output or adjust a playing application. The microphone button in the control center mutes or unmutes the default input immediately. To look at the microphone without changing it, run `ses open microphone`.

![Audio panel with separate output and application sliders](../../assets/screenshots/audio.png)

## Output volume

Click a device in `ses open audio` to make it the default output. Applications with their own routing may stay on another device. If there's no default, SES leaves the percentage blank.

| Action | Mouse | Keyboard |
| --- | --- | --- |
| Adjust volume | Click or drag the slider | Tab or Up/Down to the slider, then Left/Right |
| Change by two percentage points | Scroll on the bar icon or slider | Left/Right on the slider |
| Mute or unmute | Click the speaker beside the slider, or middle-click the bar icon or output slider | Enter on the output slider |
| Choose a device | Click a device row | Focus the row and press Enter |

Changing the level preserves mute and channel balance. The percentage represents the loudest channel. SES combines rapid slider changes for the same device. For [global shortcuts](../integration/compositors.md), `ses key volume-up` and `ses key volume-down` change the volume by five points. `ses key mute` toggles mute.

## Microphone

Select an input in `ses open microphone` to make it the default. The output panel also lists inputs if there are several or no default output. Playback monitors are left out. To keep mute within reach, put both controls on the bar.

```toml
version = 2
layout.right = ["audio", "microphone"]
```

Click the microphone control or bind `ses key mic-mute` to mute the current input. Other inputs are unaffected. Scroll over the microphone button to adjust the default input level in two-point steps. When the audio server has no input devices, the button disappears. SES reads the sound server's settings without capturing audio. An unmuted microphone doesn't tell you whether an application is recording.

## Per-application volume

Open the audio panel while something is playing. Each adjustable playback stream gets its own slider. A browser can have more than one. SES lists up to 128 writable PulseAudio sink inputs. Streams that stop and restart can return as new rows.

Click, drag or scroll on a stream slider, or use Left and Right. Stream volume is available only in the panel. There's no separate module, mute switch, IPC setter or shortcut for an individual stream.

## Limit adjustments

This compact layout pins the microphone, hides the output percentage and caps adjustments made by SES at 80%. The limit applies to output and stream sliders. It leaves existing levels and other mixers alone. The default is 100 and the accepted range is 1–100.

```toml
version = 2
layout.right = ["audio", "control-center"]
layout.iconOnly = ["audio"]
layout.control-center = ["microphone"]
modules.osd.enable = true
modules.audio.volumeLimit = 80
```

The [on-screen display](display.md) follows the default devices' level and mute changes. Per-application changes don't trigger it.

## When a device is missing

SES connects to the current user's PulseAudio server or PipeWire's PulseAudio compatibility service through libpulse. It doesn't start the server. Read-only sessions let you inspect devices. Changes require a writable session and permission from the server.

Run these commands in sh, Bash, zsh or fish. Use `subscribe` in place of `get` to follow changes.

```sh
ses get audio --json
ses get microphone --json
```

`unavailable` usually means SES can't reach the server. A running server can report zero `outputs` or `inputs`, or no default. In the latter case, `volume` and `muted` or `micVolume` and `micOn` can be `null`. `micOn` means the default input is unmuted. `apps` counts observed streams and can be zero with the panel closed.

Both modules share a connection and observe inputs and outputs together. Each has its own switch and [IPC topic](../integration/ipc.md). Turning off `modules.audio` leaves `modules.microphone` available. The topics omit device and application names.
