# CLI and local IPC

[简体中文](cli.zh-CN.md) · [Compositors](compositors.md) · [Themes](themes.md) · [Security and privacy](../security.md)

Run `ses --help` to see the names compiled into your binary. The examples assume `ses` is on PATH and relative files are resolved from the repository root. Commands return 0 on normal success and 1 on handled errors, with a `ses:` message on stderr. Parse stdout only after checking the exit status. A killed process may have a different status.

## Starting SES and working offline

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

With no arguments, `ses` prints the same help as `ses --help`. Both `ses --version` and `ses -V` print `ses 0.1.0` for this release. These identify the **client binary**. Use `ses theme --help` for theme flags. Pass each option and value as separate arguments. Names are case-sensitive.

Only `daemon` needs a Wayland session here. It runs in the foreground, logs to stderr and accepts one instance per display. It defaults to live services. Use `ses daemon --read-only --config examples/standalone.toml` to inspect panels without device writes. This flag survives reloads. A read-only configuration can still draw a bar, wallpaper and OSD. `--mock` simulates devices and desktop events, has no real launcher, tray or clipboard, and still creates Wayland layers. `--no-icons` requests label fallbacks.

`--read-only` also blocks launching apps, workspace changes, clipboard history, notification ownership and tray access. It can be combined with `--mock` to prevent simulated writes. `--fixed-time` pins the clock to 2026-12-21 02:41 and pauses periodic playback updates. It leaves real service activity and deadlines running. Use [offline rendering](../gallery.md) to preview without creating a Wayland surface.

`daemon` and `check-config` read the explicit file or the first `ses/config.toml` under `$XDG_CONFIG_HOME` (normally `~/.config`) then `$XDG_CONFIG_DIRS` (normally `/etc/xdg`). Missing implicit files use defaults. Missing explicit files fail. `check-config` checks configuration, cover and wallpaper decoding and prints `OK PATH`. This cannot prove that a font, compositor or live service will work. `render` and theme commands use built-ins unless passed a file.

The daemon watches the chosen path, including file replacements. It does not merge files or repeat the search on reload. Only absolute XDG base directories participate. Unreadable, invalid and dangling user files fail instead of selecting the next file. Restart to pick a different file or change startup flags. Relative asset paths follow the [configuration rules](../configuration/README.md).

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

`render` writes a PNG to `SCENE.png` by default. The default scene is `hub`. Supply an existing parent directory for a single image. `all` and `review` create a directory (default `renders`) and may overwrite images. `review` uses six fixed 1.5× page layouts. The other previews default to 1366 × 768 logical pixels on `eDP-1` at 1×. `--output` selects a simulated name for output rules. Width is 160–16384, height 80–8192 and scale 0.5–8, within the 33,554,432-pixel buffer limit. Missing assets, disabled panels or an invalid size can fail a render. Nearby samples need `fixtures/nearby.json` or a configured snapshot. The `all` set includes these scenes.

```text
bar hub control-center collected network bluetooth audio brightness battery power
nearby nearby-select nearby-timeout nearby-invalid network-focus long-ssid no-media
no-notifications no-battery network-off bluetooth-off power-confirm six-weeks
```

Successful rendering writes files without a JSON reply. A failed batch can leave earlier PNGs in place. `review` ignores output name, size and scale overrides. A single render also accepts panel names understood by the mock UI, including `calendar`, `media` and `microphone`. This fallback is an implementation detail. The mock UI has no real clipboard or tray. `all` uses exactly the scene list above.

`theme list` prints one preset per line. `licenses` prints notices. `show` emits a TOML fragment and `check` prints `OK PRESET` on valid static settings. `export` emits JSON by default or CSS or a filled template. Invalid contrast, conflicting options or unknown placeholders fail. See [palette export](themes.md).

With no source option, theme commands use the `ses` preset. Choose at most one of `--preset` and `--config`. A config is parsed without loading image assets. A UTF-8 template (up to 64 KiB) implies template format. Do not combine it with JSON or CSS. Redirect stdout yourself to save a file.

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

Only one root panel can be open across the daemon’s outputs. Opening another one replaces it. `close` dismisses the entire panel, including any nested page. `quit` does not disable autostart. A service manager can start a new instance according to its restart policy.

A script can check the status before decoding a result. This Python 3 example has no write requests. It prints the default output volume or a reason to skip it. For global shortcuts, bind a single command such as `ses toggle launcher` in the [compositor](compositors.md).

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

### Panels

```text
launcher clock bluetooth network audio brightness battery control-center power
microphone lock nearby calendar media notifications clipboard tray power-profiles
hub session
```

`hub` maps to `clock` and `session` to `power` in replies. `ses open lock` opens a confirmation prompt. A trusted external locker is required. `ses open audio --output HDMI-A-1` uses an exact `outputs[].name` from `ses stats`. Omit the flag for the focused output if known, otherwise the first screen. Check `invalid-panel`, `disabled`, `unavailable`, `no-output` or `output-unavailable` before assuming a compositor problem. Read-only or mock mode, absent batteries and unsupported modules can prevent opening a panel. An open panel may still report a missing device.

`notifications`, `clipboard`, `tray` and `power-profiles` need explicit module opt-in. `nearby` also needs an enabled extension with a snapshot. The hub requires at least one available calendar, media or notification section. `--mock` opens a launcher placeholder only. `--read-only` lets you search the native launcher, but prevents execution.

### Observation topics

Use `ses subscribe audio --json` for continuous updates. Read `topic`, `mode` (`native`, `readOnly` or `mock`) and `status` first. Only use device fields for `ready`. Allow nulls when an individual reading is missing. Unavailable data can appear as `loading`, `unsupported`, `unavailable` or `error`. Disabled modules and restricted background providers can reject the stream (`disabled`, `read-only`). Unknown names return `invalid-topic`.

| TOPIC | Fields when ready, in addition to `topic`, `mode` and `status` |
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

Ready topics except `microphone` also carry `feedback` about the current or last operation. `get` waits for loading to finish and fails if the service is still unavailable. `subscribe` waits through initial loading, then reports changes to the snapshot, including availability. There is no periodic heartbeat. Counts replace lists. No IPC method reads clipboard payloads, transmits credentials, runs arbitrary programs or directly requests power actions. A connected Bluetooth link alone does not establish profile readiness.

### Hardware keys

- `volume-up` and `volume-down` move in five percentage point steps, bounded by zero and the lower of `services.volumeLimit` and 100%. `mute` toggles the output, `mic-mute` the default microphone.
- `brightness-up` and `brightness-down` step by five points within 5–100% on a writable backlight.
- `play-pause`, `previous` and `next` require a capable player. Check `invalid-key`, `read-only`, `unsupported`, `unavailable`, `denied`, `stale`, `failed` and `timeout`. Never automatically repeat a key after a timeout.

## IPC v1 for script authors

Prefer the CLI for scripts and use the same release for client and daemon. The following wire details describe v0.1.0. The `v` field identifies the frame format. Future compatibility is not guaranteed. Diagnostics, counters, preview scenes and exact error messages may change.

### Directory and lifetime

Both sides use `$XDG_RUNTIME_DIR/ses-DISPLAY`. Use the same absolute runtime directory and `WAYLAND_DISPLAY` value as the daemon. An unset display defaults to `wayland-0`. SES preserves ASCII letters, digits and `-_.` and percent-encodes other bytes in lowercase hexadecimal. For `WAYLAND_DISPLAY=wayland-1`, the control socket is `$XDG_RUNTIME_DIR/ses-wayland-1/v1.sock`.

SES creates the directory with mode `0700` and rejects symlinks, a different owner and any group or other access. Socket modes depend on the process umask. The daemon holds an exclusive lock on the directory. A second daemon on that display fails. Normal shutdown removes both sockets and releases the lock, leaving the directory available. After an unclean exit the next lock holder removes stale sockets. A non-socket file in their place aborts startup. Never remove a live socket, widen permissions or forward it. Other processes under your UID can control SES. See [security and privacy](../security.md).

### Frames, limits and concurrent requests

Use UTF-8 JSON objects. Every request needs `v` (1), `requestId` (unsigned 64-bit integer) and a lowercase `op`. Unknown request fields are rejected. Track each outstanding request by ID and check the returned version and ID before using `ok` and either `result` or `error`. Tolerate additional result keys. The CLI prints only `result` on success. It sends errors to stderr.

| Endpoint | Framing and operations | Limits in this implementation |
|---|---|---|
| `v1.sock` | One Unix datagram per request. Bind a reply address before sending. Unnamed senders are ignored. `open` and `toggle` take `panel` and optional `output`. Omit both fields or set them to `null` for `close`, `reload`, `stats` and `quit`. | At most 2048 request bytes. Up to 32 datagrams per dispatch. The CLI uses a 2 s write timeout and waits 2 s for a reply, 10 s for `reload`. |
| `v1.events` | One Unix stream per request. Peer UID must match. Send one JSON line ending in LF. Keep the connection open for replies. `get` and `subscribe` use a topic name. `key` puts the key name in the same `topic` field. | Up to 32 clients. Requests up to 1024 bytes and replies up to 4096 bytes each, including LF. The server allows 5 s to receive a request and another 5 s for the initial result. The CLI uses a 2 s write timeout and 7 s read timeout for the initial reply. |

- Reloads share one worker. A request during a read triggers a fresh read before publication. At most 32 waiting clients share the final reload result. Another command can reply sooner.
- Keys for the same provider wait behind an in-flight request. A timeout or transport failure leaves the outcome uncertain. Read the state before acting again. Closing the client cannot undo a write already sent to a service.
- A subscription can stay idle indefinitely after its first snapshot. Slow readers may be dropped. After an established subscription loses transport the CLI retries up to seven times with delays from 100 ms to 3.2 s. A fresh initial snapshot may repeat values or miss intermediate changes. One-shot requests, initial connection failures and explicit shutdown frames are never retried.

### Captured examples

These frames came from the mock daemon above in an isolated Wayland session. The first two pairs use `v1.sock`, one datagram per line. An unknown panel in a raw request reaches the server. The CLI checks that name locally first.

```text
{"v":1,"requestId":7,"op":"open","panel":"hub","output":null}
{"ok":true,"requestId":7,"result":{"panel":"clock"},"v":1}
{"v":1,"requestId":8,"op":"open","panel":"invalid","output":null}
{"error":"invalid-panel","ok":false,"requestId":8,"v":1}
```

The next two pairs use separate `v1.events` connections. The simulated key raises the initial volume of 64 to 69.

```text
{"v":1,"requestId":9,"op":"get","topic":"audio"}
{"ok":true,"requestId":9,"result":{"apps":2,"feedback":"idle","mode":"mock","muted":false,"outputs":2,"status":"ready","topic":"audio","volume":64},"v":1}
{"v":1,"requestId":10,"op":"key","topic":"volume-up"}
{"ok":true,"requestId":10,"result":{"key":"volume-up","status":"simulated"},"v":1}
```

The last connection sends one subscription request. The daemon sends the initial state, a change after another client runs `ses key mute` and an end frame on `ses quit`.

```text
{"v":1,"requestId":11,"op":"subscribe","topic":"audio"}
{"ok":true,"requestId":11,"result":{"apps":2,"feedback":"idle","mode":"mock","muted":false,"outputs":2,"status":"ready","topic":"audio","volume":69},"v":1}
{"ok":true,"requestId":11,"result":{"apps":2,"feedback":"idle","mode":"mock","muted":true,"outputs":2,"status":"ready","topic":"audio","volume":69},"v":1}
{"end":true,"ok":true,"requestId":11,"v":1}
```

Check `unsupported-version` against both binaries. For `invalid-frame` or `invalid-arguments` check length, operation, fields and framing. `busy` indicates capacity pressure. Errors before a request is decoded can carry ID 0, so the CLI may report `invalid response`. `cancelled` is possible for pending one-shot stream calls during shutdown. The [control socket](../../src/ipc.rs) and [stream handler](../../src/wayland/observe.rs) are the reference for implementation limits.
