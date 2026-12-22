# CLI and local IPC

[简体中文](cli.zh-CN.md) · [Compositors](compositors.md) · [Themes](themes.md)

Run `ses --help` to see the names compiled into your binary. The examples assume `ses` is on PATH and relative files are resolved from the repository root. Commands return 0 on normal success and 1 on handled errors, with a `ses:` message on stderr. Parse stdout only after checking the exit status. A killed process may have a different status.

## Starting SES and working offline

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

Only `daemon` needs a Wayland session here. It runs in the foreground, logs to stderr and accepts one instance per display. It defaults to live services. Use `ses daemon --read-only --config examples/standalone.toml` to inspect panels without device writes. This flag survives reloads. A read-only configuration can still draw a bar, wallpaper and OSD. `--mock` simulates devices and desktop events, has no real launcher, tray or clipboard, and still creates Wayland layers. `--fixed-time` pins the clock to 2026-12-21 02:41. `--no-icons` requests label fallbacks.

`daemon` and `check-config` read the explicit file or the first `ses/config.toml` under `$XDG_CONFIG_HOME` (normally `~/.config`) then `$XDG_CONFIG_DIRS` (normally `/etc/xdg`). Missing implicit files use defaults. Missing explicit files fail. `check-config` checks configuration, cover and wallpaper decoding and prints `OK PATH`. This cannot prove that a font, compositor or live service will work. `render` and theme commands use built-ins unless passed a file.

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

`render` writes a PNG to `SCENE.png` by default. The default scene is `hub`. Supply an existing parent directory for a single image. `all` and `review` create a directory (default `renders`) and may overwrite images. `review` uses six fixed 1.5× page layouts. The other previews default to 1366 × 768 logical pixels on `eDP-1` at 1×. `--output` selects a simulated name for output rules. Width is 160–16384, height 80–8192 and scale 0.5–8, within the 33,554,432-pixel buffer limit. Missing assets, disabled panels or an invalid size can fail a render. Nearby samples need `fixtures/nearby.json` or a configured snapshot. The `all` set includes these scenes.

```text
bar hub control-center collected network bluetooth audio brightness battery power
nearby nearby-select nearby-timeout nearby-invalid network-focus long-ssid no-media
no-notifications no-battery network-off bluetooth-off power-confirm six-weeks
```

`theme list` prints one preset per line. `licenses` prints notices. `show` emits a TOML fragment and `check` prints `OK PRESET` on valid static settings. `export` emits JSON by default or CSS or a filled template. Invalid contrast, conflicting options or unknown placeholders fail. See [palette export](themes.md).

## Controlling a running instance

```text
ses open|toggle PANEL [--output NAME]
ses close|reload|stats|quit
ses get|subscribe TOPIC [--json]
ses key KEY [--json]
```

Run this demonstration in a spare Wayland session.

```sh
ses daemon --mock --fixed-time --config examples/full.toml
```

In another terminal on **the same display**, check that `services.mode` in `stats` is `mock` before trying the volume key. On a native daemon the key would affect a real device.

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

| Command | Successful JSON result and limits |
|---|---|
| `open` | `{"panel":"audio"}` for audio. Keeps the same panel on the same output open. Acknowledges panel state before the compositor necessarily presents it. |
| `toggle` | Closes that panel if already open on the requested output, otherwise opens it. Returns the resulting root panel or `null` in `panel`. |
| `close` | `{"panel":null}`, also when already closed. This cannot recall a submitted action. |
| `reload` | Returns panel state after publishing the selected config. Palette changes keep the panel. Other setting changes may close it. Requires an actual file. Rejection keeps prior settings. Background image decoding can finish later. |
| `stats` | Diagnostic object with `outputs`, `panelOutput`, `services`, `compositor`, surface and resource counters. Use for diagnosis. Fields and counter definitions may change. Review output names before sharing. |
| `quit` | Reports panel state, then stops this display’s SES and closes subscriptions. The desktop session continues. |
| `get` | One ready snapshot or an error. Can request a backend even when absent from the bar. |
| `subscribe` | One initial snapshot and subsequent changes, one JSON object per line. End this client with Ctrl+C. |
| `key` | Object with `key` and `status` (`acknowledged`, `unchanged` or `simulated`). Requires an enabled, usable provider and write access. |

`--json` is optional on the three stream commands and leaves output unchanged. Other control commands already produce JSON and reject this flag.

### Panels

```text
launcher clock bluetooth network audio brightness battery control-center power
microphone lock nearby calendar media notifications clipboard tray power-profiles
hub session
```

`hub` maps to `clock` and `session` to `power` in replies. `ses open lock` opens a confirmation prompt. A trusted external locker is required. `ses open audio --output HDMI-A-1` uses an exact `outputs[].name` from `ses stats`. Omit the flag for the focused output if known, otherwise the first screen. Check `invalid-panel`, `disabled`, `unavailable`, `no-output` or `output-unavailable` before assuming a compositor problem. Read-only or mock mode, absent batteries and unsupported modules can prevent opening a panel. An open panel may still report a missing device.

### Observation topics

Use `ses subscribe audio --json` for continuous updates. Read `topic`, `mode` (`native`, `readOnly` or `mock`) and `status` first. Only use device fields for `ready`. Allow nulls when an individual reading is missing. Unavailable data can appear as `loading`, `unsupported`, `unavailable` or `error`. Disabled modules and restricted background providers can reject the stream (`disabled`, `read-only`). Unknown names return `invalid-topic`.

| TOPIC | Selected fields when ready |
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

Counts replace lists. No IPC method reads clipboard payloads, transmits credentials, runs arbitrary programs or directly requests power actions. A connected Bluetooth link alone does not establish profile readiness.

### Hardware keys

- `volume-up` and `volume-down` move in five percentage point steps, bounded by zero and the lower of `services.volumeLimit` and 100%. `mute` toggles the output, `mic-mute` the default microphone.
- `brightness-up` and `brightness-down` step by five points within 5–100% on a writable backlight.
- `play-pause`, `previous` and `next` require a capable player. Check `invalid-key`, `read-only`, `unsupported`, `unavailable`, `denied`, `stale`, `failed` and `timeout`. Never automatically repeat a key after a timeout.

## IPC v1 for script authors

Prefer the CLI and pin compatible client and daemon revisions. Treat the wire format below as implementation details for v1. Ignore extra result keys, send only documented fields, and check the version and request ID. Result objects are unwrapped on CLI stdout. No cross-version stability is promised for diagnostics, preview scenes or exact error text.

The daemon locks a private directory `$XDG_RUNTIME_DIR/ses-DISPLAY` (owner only, mode 0700). DISPLAY comes from `WAYLAND_DISPLAY` with bytes outside ASCII letters, digits, `-_.` percent-encoded, default `wayland-0`. Both clients and daemon need the same absolute runtime directory. Other processes under your UID can control SES. Do not forward these sockets or remove them while running.

- `v1.sock` accepts one JSON Unix datagram up to 2048 bytes from a reply-capable address. Use lowercase `open`, `toggle`, `close`, `reload`, `stats` or `quit`. Only panel commands take `panel` and optional `output`. The CLI waits 2 seconds for a reply, 10 for reload.
- `v1.events` accepts one newline-terminated JSON request per Unix stream, up to 1024 bytes including newline. Peer UID must match. Use `get`, `subscribe` or `key` with `topic` set to the topic or key name. Up to 32 clients, 5-second request deadline, replies up to 4096 bytes per line. A slow reader may disconnect. Explicit subscription shutdown uses `"end":true`. After an established subscription loses transport the CLI makes up to seven retries with backoff and emits a fresh initial snapshot. Duplicate values and missed transitions are possible. One-shot requests are never replayed.

These examples show two independent request/reply pairs, first a datagram, then a stream where audio is disabled. Each line is one frame.

```text
{"v":1,"requestId":7,"op":"open","panel":"hub","output":null}
{"v":1,"requestId":7,"ok":true,"result":{"panel":"clock"}}
{"v":1,"requestId":8,"op":"get","topic":"audio"}
{"v":1,"requestId":8,"ok":false,"error":"disabled"}
```

Use unsigned 64-bit `requestId` values. Unsupported versions, malformed frames or overload may yield `unsupported-version`, `invalid-frame` or `busy`. A failed IPC exchange can leave the action outcome unknown. Check state again before changing it.
