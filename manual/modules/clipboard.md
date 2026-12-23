# Clipboard history

[简体中文](clipboard.zh-CN.md) · [Manual](../README.md) · [Modules](README.md) · [Privacy](../security.md) · [Shortcuts](../integration/compositors.md)

Clipboard history is off by default. Enable it to keep recently copied text and images in memory. Recording continues with the panel closed and with the bar hidden. If you already use another clipboard manager, you can leave this module off.

```toml
[modules]
clipboard = true
```

Copy something new after enabling the module. SES skips whatever was on the clipboard when it connected. Run `ses open clipboard`, choose an item and paste in the destination application. SES puts the original data back on the clipboard and closes the panel. It doesn't type or paste into the other window.

![Search, pause and clear buttons above a selected note](../../assets/screenshots/clipboard.png)

Add `"clipboard"` to `bar.right` for a button, use the control center, or bind `ses toggle clipboard` in the compositor. All screens share the same history.

## Find or remove an item

- Type part of the text. Search ignores case and compares up to 256 query characters with the first 4096 characters of each item. Try `image`, `PNG` or `JPEG` for pictures.
- Scroll or press Up, Down, Tab or Shift+Tab. With an empty query, Home and End jump to the ends of the list. Page Up and Page Down move seven places.
- Click an item or press Enter to restore it. If you're using an input method, commit the search first.
- Click × or press Shift+Delete to remove the selected entry. Delete alone also works with an empty search. The trash button and F3 clear the **entire** history, even during a search. Recording continues.
- Esc or `ses close` dismisses the panel without pausing.

## Pause before copying a secret

Click the lock or press F2. Privacy mode stops listening, cancels transfers and clears the history. Press F2 again to resume with an empty list. SES skips the initial selection each time. A manual pause survives configuration reloads while the module stays enabled.

`clipboard.privacy` defaults to `false`. To start paused after each restart and keep at most 20 entries in 4 MiB, use this configuration.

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

Clearing history releases any selection served by SES. It can't erase another application's selection or another manager's history. Other managers may also record items you restore. The panel can expose previews when you share your screen. With text-input-v3, SES withholds surrounding text from clipboard search, but an input method can still see what you type.

## Filters

SES skips an entire offer when its MIME types include a recognized sensitive marker, such as a password manager hint, or SES's own source marker. This happens before requesting any data and always applies.

`filterSensitive` is on by default. It checks received text for password assignments, private keys, labelled codes, URLs containing credentials and standalone numbers with 13–19 digits. It can miss secrets or reject ordinary text. It doesn't scan images for secrets.

`shortNumberFilter` applies only with `filterSensitive` enabled. A standalone number can include ASCII digits, spaces and hyphens, up to 32 bytes after trimming. Valid `YYYY-MM-DD` dates are exempt.

| Value | Numbers skipped |
| --- | --- |
| `"strict"` (default) | 4–8 digits |
| `"otp"` | 6 or 8 digits, so `8080` is kept |
| `"off"` | No short-number rule. The other filters still apply. |

## Storage limits

`historyLimit` defaults to 50 (1–200). `maxBytes` defaults to 16 MiB (65536–67108864 bytes). The budget includes content, labels, search data and thumbnails. Decoding can temporarily need more memory. Exact duplicates move to the front. The oldest items go first.

For each copy, SES chooses PNG, then JPEG, then UTF-8 text in order of preference. Text is limited to 1 MiB. Images are limited to 8 MiB, 4096 pixels per side and 8,388,608 pixels in total. A smaller history budget may exclude an otherwise valid entry. A new selection cancels an unfinished read. One incoming and up to eight outgoing transfers can run with five-second deadlines.

Clipboard history never goes to a file. Changing clipboard settings, losing the connection, disabling the module or exiting SES discards it.

## If history stays empty

In `ses stats`, `clipboard` reports `status`, `listening`, `privacy` and `count`. There are no IPC commands to read, pause, clear or restore entries. Clear the search and copy new plain text while listening. Empty, invalid, filtered or oversized items are skipped.

- `unsupported` means the compositor needs to offer `ext_data_control_manager_v1` (preferred) or `zwlr_data_control_manager_v1`. You can look for either in `wayland-info`.
- `unavailable` can mean a missing input seat or display. SES needs a second Wayland connection and a named `WAYLAND_DISPLAY`, either an absolute socket path or one name under an absolute `XDG_RUNTIME_DIR`. A pre-opened `WAYLAND_SOCKET` can't be reused. Retry delays range from 1 to 60 seconds.
- Read-only mode disables the panel and listener. On supported desktops SES watches the first seat's regular clipboard only, leaving the primary selection used for middle-click paste alone.
