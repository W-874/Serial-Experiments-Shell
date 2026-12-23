# Clipboard history and privacy

[简体中文](./clipboard.zh-CN.md) · [Modules](./README.md) · [Configuration](../configuration/README.md) · [CLI and IPC](../integration/cli.md)

## Clipboard history

**Off by default.** SES can keep recently copied text and images in memory and offer one again for pasting. Enabling it starts background capture even while the picker is closed, unless privacy mode is active. To leave this job to another clipboard manager, keep `modules.clipboard = false`. Hiding the bar button does not stop capture.

### Requirements and first copy

Use a native, writable SES daemon. Mock mode and read-only mode (`--read-only` or `services.readOnly = true`) disable the picker and listener. The compositor must allow a second Wayland connection and expose `ext_data_control_manager_v1` (preferred) or `zwlr_data_control_manager_v1`. SES watches the first advertised seat's regular clipboard only. It ignores the primary selection often used for middle-click paste. All outputs of this daemon share one history.

Use a named `WAYLAND_DISPLAY`, either an absolute socket path or a single name under an absolute `XDG_RUNTIME_DIR`. A pre-opened `WAYLAND_SOCKET` cannot be reused. No separate clipboard service or elevated privileges are needed.

```toml
[modules]
clipboard = true
```

After reload, check `clipboard.listening` in `ses stats`. When true, copy a harmless phrase such as **blue notebook** in an editor, then open the picker on the same display.

```sh
ses stats
ses open clipboard
```

SES skips the initial selection on each connection, including after resuming capture. Use `ses toggle clipboard` for a compositor shortcut, or click the clipboard in the control center when auto-collected. Add `"clipboard"` to `bar.right` for direct access.

| Task | Pointer and keyboard |
|---|---|
| Find an item | Type a substring and use Backspace to edit. Search ignores case, using up to 256 query characters against the first 4096 characters of text. For images, try `image`, `PNG` or `JPEG`. |
| Move | Use the wheel, ↑/↓ or Shift+Tab/Tab. Home/End jump to the ends. Page Up/Down move seven positions. |
| Restore | Click a row or press Enter after committing any input method composition. SES offers the original data on the clipboard and closes the picker. Paste in the destination app yourself. |
| Remove | Click the row's × or press Delete on the selected item. The trash button or F3 clears the entire history, even with a search active. Recording continues. |
| Leave | Esc returns or closes. `ses close` closes the panel. Neither pauses capture. |

## Clipboard privacy

**Pause before copying a secret.** Click the lock or press F2 in the picker. Entering privacy mode stops the worker, cancels transfers and clears SES history. Check for `"privacy": true` and `"listening": false` under `clipboard` in `ses stats`. Press F2 again to resume with an empty list. `clipboard.privacy` defaults to `false`, so recording starts when you enable the module. A manual pause survives reloads while enabled. To start paused after a restart as well, use the following example.

```toml
[bar]
right = ["clipboard", "audio", "control-center"]

[modules]
clipboard = true

[clipboard]
privacy = true
historyLimit = 20
maxBytes = 4194304
filterSensitive = true
shortNumberFilter = "otp"
```

Clearing history releases any selection SES is serving. SES does not erase another application's selection or other managers' copies. Other managers can observe restored data and retain their own history. Screen sharing can expose previews. With Wayland text-input-v3, SES withholds surrounding text for clipboard search, but a running input method can still see what you type.

### What the filters skip

- SES checks offered MIME names before requesting data. Recognized sensitive markers such as password manager hints, and SES's own source marker, always block capture of the entire offer.
- `filterSensitive` defaults to `true`. After receiving text, SES checks for patterns such as password assignments, private keys, labelled codes, credentials in URLs and standalone numbers with 13–19 digits. It does not inspect images for secrets. Heuristics can miss secrets or reject harmless text.
- `shortNumberFilter` applies only when `filterSensitive` is on. For a standalone number (up to 32 bytes after trimming, ASCII digits, spaces and hyphens), `"strict"` (default) rejects 4–8 digits, `"otp"` rejects 6 or 8 and `"off"` skips this rule only. Valid `YYYY-MM-DD` dates are exempt. The example allows `8080` while still rejecting a bare six-digit code.

### Storage and diagnostics

`historyLimit` defaults to 50 entries (1–200). `maxBytes` defaults to 16777216 bytes (65536–67108864) and includes payloads, labels, search data and thumbnails. The oldest items go first. Exact duplicates move to the front. The budget covers stored data. Temporary image decoding and the rest of the daemon use additional memory.

- SES picks one format per offer, preferring PNG, then JPEG, then UTF-8 text. Text is capped at 1 MiB and images at 8 MiB, 4096 pixels per side and 8,388,608 pixels total. A smaller configured budget can reject an item even after it decodes.
- The event-driven worker allows one incoming transfer and up to eight outgoing transfers with five-second deadlines. A newer selection cancels an unfinished read. Changing clipboard settings, disconnecting, disabling the module or exiting discards history. SES writes no clipboard history file.
- `ses stats` reports status, privacy, listening state and counts under `clipboard`. There is no `get` or `subscribe` topic for clipboard data and no CLI action for pausing, clearing or restoring entries.

| Symptom | Check and recover |
|---|---|
| `unsupported` | Check for either data-control interface in the compositor, for example using `wayland-info` if available. Without one, leave history disabled. |
| `unavailable` | Check the named display and seat. Temporary disconnects retry with delays increasing from 1 to 60 seconds. A pre-opened display needs a new daemon on a named display. |
| Empty list or missing item | Check `privacy` and `listening`, clear the search and copy new plain text. Oversized, filtered, empty or invalid items may be skipped silently. |
