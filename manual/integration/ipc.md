# IPC and scripts

[简体中文](ipc.zh-CN.md) · [Manual](../README.md) · [Commands and panel names](cli.md) · [Environment](environment.md) · [Security](../security.md)

For most scripts, run the client on the same display as the daemon. `ses get audio --json` returns a snapshot. `ses subscribe audio --json` prints one JSON object per line, starting with the current state. Match the client and daemon versions.

## Read the default volume

This Python 3 script handles both an unavailable device and a real zero. SES commands return 0 on success or 1 for a handled error. Errors go to standard error with a `ses:` prefix. A signal can produce a different exit status.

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

## Topics

Read `topic`, `mode` and `status` before using any device fields. Live sessions report `native` or `readOnly` in `mode`. A `ready` snapshot may still contain nulls. Other states include `loading`, `unsupported`, `unavailable` and `error`. An unknown topic returns `invalid-topic`. A disabled or restricted service can return `disabled` or `read-only`.

| Topic | Additional fields when ready |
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

All topics except `microphone` also report `feedback` about the current or last operation. A connected Bluetooth link alone doesn't establish audio profile readiness. The interface returns counts in place of lists and never exposes clipboard text or credentials.

`get` waits for loading to finish and fails if the service is unavailable. `subscribe` waits through initial loading, then reports changes including loss of service. There is no heartbeat. A quiet stream can be healthy.

## Command replies

- `open` and `toggle` return the root panel name or `null` in `panel`. `hub` is reported as `clock` and `session` as `power`. The compositor may present a frame after the reply. `close` returns `{"panel":null}` even if nothing was open.
- `reload` reports panel state once settings are published. Image decoding can finish later. `quit` reports panel state and closes subscriptions.
- `stats` includes `outputs`, `panelOutput`, `services`, `compositor` and resource counters. Treat this as diagnostic output. Names and counter meanings may change.
- `key` returns `key` and `status`, usually `acknowledged` or `unchanged`. Possible errors include `invalid-key`, `read-only`, `unsupported`, `unavailable`, `denied`, `stale`, `failed` and `timeout`. On a timeout, read back the state before retrying. Closing the client can't cancel a submitted write.

## Connecting directly

The v1 protocol below describes the current implementation. The client unwraps `result` on success. Direct clients need the complete envelope. Use UTF-8 JSON, a version `v` of 1, an unsigned 64-bit `requestId` and a lowercase `op`. Extra request fields are rejected. Match the version and ID in each reply and read `ok` before using `result` or `error`. Allow additional result fields.

The directory is `$XDG_RUNTIME_DIR/ses-DISPLAY`. For instance, `WAYLAND_DISPLAY=wayland-1` selects `ses-wayland-1`. An unset value means `wayland-0`. ASCII letters, digits and `-_.` stay intact. Other bytes use lowercase hexadecimal percent escapes.

SES locks the directory exclusively, creates it with mode `0700` and rejects symlinks, a different owner or access by other users. Socket modes follow the process umask. Normal shutdown removes the sockets and leaves the directory. The next lock holder removes stale sockets after a crash. A non-socket in their place stops startup. Other processes with your user ID can control SES. Keep the directory private and the sockets local.

### Control socket

Bind a reply address and send one Unix datagram per request to `v1.sock`. Unnamed senders are ignored. `open` and `toggle` take `panel` and optionally `output`. Omit both or set them to `null` for `close`, `reload`, `stats` and `quit`. Each line below is a separate datagram. The CLI catches invalid panel names locally.

`wallpaperinfo` queries the policy for an optional `output`. `wallpaper` also requests a refresh. Replies can include display names and image paths under `outputs`. Keep paths private when sharing diagnostics. Use `ses wallpaper get --json` to compare saved and displayed images.

```text
{"v":1,"requestId":7,"op":"open","panel":"hub","output":null}
{"ok":true,"requestId":7,"result":{"panel":"clock"},"v":1}
{"v":1,"requestId":8,"op":"open","panel":"invalid","output":null}
{"error":"invalid-panel","ok":false,"requestId":8,"v":1}
```

A datagram request may contain up to 2048 bytes. SES handles up to 32 per dispatch. The CLI allows 2 seconds to write, then 2 seconds for the reply or 10 seconds for `reload`. Up to 32 callers can wait on the same reload worker. A request arriving during a read causes a fresh read before publication. Other commands can finish first.

### Event socket

Connect to the Unix stream `v1.events` under the same user ID. Send one request terminated by LF and keep the connection open. `get` and `subscribe` take a `topic`. For `key`, put the key name in `topic`. Here is a complete request before the newline.

```json
{"v":1,"requestId":9,"op":"get","topic":"audio"}
```

Each connection carries one request. Up to 32 clients can connect at once. Limits including LF are 1024 bytes per request and 4096 per response. SES allows 5 seconds to send the request and another 5 for the initial result. The CLI uses a 2-second write timeout and a 7-second initial read timeout. Keys for one provider run in order.

Slow subscribers can be disconnected. After an established stream breaks, the CLI tries to reconnect up to seven times with delays from 100 ms to 3.2 seconds. The new snapshot can repeat a value or skip intermediate ones. The client doesn't retry one-shot requests, initial connection failures or explicit shutdowns.

### Protocol errors

For `unsupported-version`, check both executables. For `invalid-frame` or `invalid-arguments`, check length, framing and required fields. If decoding failed before the ID was available, the server can return ID 0 and the CLI may report `invalid response`. `busy` means the server has reached a limit. Pending one-shot requests may receive `cancelled` during shutdown.

See the [control implementation](../../src/ipc.rs), [stream handler](../../src/wayland/observe.rs) and [captured stream replies](../development/testing.md#stream-examples).
