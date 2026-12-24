# Application launcher

[简体中文](launcher.zh-CN.md) · [Manual](../README.md) · [Modules](README.md) · [Keyboard shortcuts](../integration/compositors.md) · [Environment](../integration/environment.md)

Click the launcher, type part of an application’s name and press Enter. To keep only a shortcut, enable `modules.launcher.enable`, add `"launcher"` to `layout.hidden` and bind `ses toggle launcher` in the compositor. Read-only mode allows search only.

## Search and launch

The search matches localized and original names, desktop IDs, generic names, keywords and descriptions. It ignores case and folds full-width ASCII. Initials can work too, so `vs` can find *Video Studio*. Every term must match. Exact names rank first.

- Scroll or use Up and Down to move. With an empty query, Home and End jump to the ends of the list. Page Up and Page Down move seven places at a time.
- Backspace removes the preceding character, including its combining marks. The field holds 512 UTF-8 bytes. Queries longer than 256 characters or 16 terms return no results.
- Click the main area of a row or press Enter to start the application. A successful launch closes the panel. Esc closes it without submitting a new request. A previous request can still complete.

Move with Left and Right, hold Ctrl to move by word and Shift to select. Home and End go to the start and end of the line. Double-click a word or drag to select. Ctrl+A/C/X/V select all, copy, cut and paste. These controls also work in clipboard search. Copy and paste work with history disabled.

## Input methods

For Chinese input, use a Wayland input method such as Fcitx5 with Rime on a compositor supporting text-input-v3. While you compose, the underlined text is still with the input method. Choose a candidate before pressing Enter to launch. The input method can receive your search query as surrounding text.

| Composing `lan` | After committing `蓝` |
| --- | --- |
| ![Five apps while pinyin is underlined](../../assets/screenshots/ime-preedit.png) | ![Two matching Chinese names](../../assets/screenshots/ime-commit.png) |

## Desktop Actions

Some applications offer extra actions such as opening a new window. Click the arrow on the right, right-click the app, or select it and press Tab. Choose an action with the wheel or arrow keys and Enter. Click the back heading or press Left, Backspace or Esc to return to the same search.

Actions come from the application's `.desktop` file. For example, this entry works with Foot installed. It belongs in a desktop file, separate from SES configuration.

```ini
[Desktop Entry]
Type=Application
Name=Foot
TryExec=foot
Exec=foot
Actions=NewWindow;

[Desktop Action NewWindow]
Name=New window
Exec=foot
```

SES follows the `Actions` list in order, accepting up to 24 distinct valid actions. IDs can contain ASCII letters, digits and hyphens. Each needs a matching `[Desktop Action ID]` group, name and valid target. Invalid entries are skipped. An action without an icon inherits the application icon.

## Terminal and history

Use an installed terminal for entries with `Terminal=true`. This example also turns off usage history. See [terminal.toml](../../examples/configs/terminal.toml) for a longer example.

```toml
version = 2
modules.launcher.terminal = ["foot", "--"]
modules.launcher.history = false
```

`terminal` is a list of arguments before the command, including any execute flag the terminal needs. The default `[]` tries `xdg-terminal-exec`, `foot`, `alacritty`, `kitty`, `wezterm`, `gnome-terminal`, `konsole` and `xterm` in order. You can supply up to 32 arguments, each at most 4096 bytes without control characters. The first is a program name or absolute path without `=`.

With history enabled, successful launches and actions count toward the application's desktop ID. For an empty search or tied matches, SES ranks by frequency, then recency, name and ID. It stores up to 512 IDs, counts and relative order in `$XDG_STATE_HOME/ses/launcher.json`, normally `~/.local/state/ses/launcher.json`. Queries, arguments and timestamps are omitted. Disabling history stops reads and writes. Run `ses launcher clear-history` to remove SES’s own rankings, even when the daemon is stopped. Reopen the launcher to see the change. A busy or unsafe file is skipped. Keep the file private and its directory user-owned without group or other write access.

## Why an application is missing

Reopen the launcher after installing or removing an application. SES can reuse its last index while the application directories are unchanged. If you installed a missing `TryExec` program on its own, reopen the launcher after a minute to refresh the check. If the index is too large to cache or changes cannot be monitored, it scans again on the next opening. Icons load in batches around the current row. Missing icons have a generic fallback.

SES looks in `applications/` under `$XDG_DATA_HOME` (usually `~/.local/share`), then absolute directories in `$XDG_DATA_DIRS` (default `/usr/local/share:/usr/share`). The first file claiming a desktop ID wins, including hidden or invalid files. A user copy can therefore hide a system entry. For nested files, slashes in the relative path become hyphens.

Entries must be readable regular UTF-8 files owned by you or root and not world-writable. SES checks `Type=Application`, `Name`, `Hidden`, `NoDisplay`, `OnlyShowIn`, `NotShowIn`, `XDG_CURRENT_DESKTOP` and any `TryExec`. A nonempty `Path` must be absolute. Localized names follow `LC_ALL`, `LC_MESSAGES`, then `LANG`. The scan accepts up to 4096 apps and 256 KiB per file, with additional limits on directories, input and commands.

## When an entry won't start

Desktop entries and terminal prefixes run with your permissions. SES checks file metadata again before starting anything. Reopen the launcher after editing an entry.

- For `Exec`, SES checks execute permission and searches absolute directories in its `PATH` or uses an absolute path. It expands `%c`, `%k`, `%i` and `%%`. It passes no file or URL to `%f`, `%F`, `%u` or `%U`. There is no implicit shell and no search text in the arguments.
- With `DBusActivatable=true`, the filename stem must be a valid bus name. SES calls `org.freedesktop.Application.Activate` or `ActivateAction` with the action ID. It accepts one local `unix:` session bus address or tries `$XDG_RUNTIME_DIR/bus` when unset. A missing local bus, service or method can fall back to the entry’s valid `Exec` command. A refusal or timeout won’t launch a second copy.
- Under a [systemd user service](../integration/nix.md), direct launches use `systemd-run --user` in a separate application unit. Setting `SES_SYSTEMD_RUN` to an absolute path also selects this route. SES won't repeat a failed launch outside systemd. Otherwise it can spawn applications directly.

While the panel is open, `ses stats` reports `loading`, `launching`, `count`, `selected`, `actions` and `error` under `launcher`. The object is `null` when closed. IPC doesn't accept program names or offer a launcher subscription.
