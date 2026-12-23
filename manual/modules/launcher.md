# Application launcher and Desktop Actions

[简体中文](./launcher.zh-CN.md) · [Modules](./README.md) · [Configuration](../configuration/README.md) · [CLI and IPC](../integration/cli.md)

## Application launcher

**On by default.** Click the launcher on the left of the bar to search installed applications. It works alongside other launchers and needs no external indexing daemon. Remove `"launcher"` from `bar.left` to keep only a compositor shortcut. Set `modules.launcher = false` to disable both the button and the panel.

The minimal configuration below makes the default explicit. With `--read-only` or `services.readOnly = true`, you can browse the native index. Starting apps requires write mode. Mock mode displays a placeholder without reading installed apps or launching anything.

```toml
[modules]
launcher = true
```

Use `ses toggle launcher` for a global binding in your compositor. To inspect an open launcher, run the following from the same display.

```sh
ses open launcher
ses stats
```

The `launcher` object reports `loading`, `launching`, the result `count`, the `selected` index, the number of `actions` in the open list and an `error` flag. It is `null` when no native launcher is open. `ses close` closes the picker. A submitted launch may still complete. IPC has no launcher observation topic or command to run a program or action by name.

### Search and launch

1. Type part of a name, desktop ID, generic name, keyword or description. SES checks localized and original names, ignores case and folds full-width ASCII. For example, `vs` can match **Video Studio**. Every search term must match. Exact names rank first. The field holds 512 UTF-8 bytes. Queries over 256 characters or 16 terms yield no results.
2. Use the wheel or ↑/↓ to move, Home/End to jump and Page Up/Down to move seven positions. Backspace removes the previous grapheme. Click the main part of a row or press Enter to launch. Success closes the picker. Esc closes it without starting a new request.
3. For Chinese input, use a trusted Wayland input method such as Fcitx5 with Rime and a compositor supporting text-input-v3. Commit the underlined preedit before pressing Enter to launch. Only committed text filters results. The input method can receive the launcher query as surrounding text.

### Which applications appear

Each opening builds a fresh index on a worker. SES scans `applications/` under `$XDG_DATA_HOME` (normally `~/.local/share`), then absolute directories in `$XDG_DATA_DIRS` (default `/usr/local/share:/usr/share`). The first file claiming a desktop ID wins, even if hidden or invalid. For a nested file, slashes in the relative path become hyphens in the ID.

SES needs read access to regular UTF-8 `.desktop` files owned by you or root, with no world-write bit. It checks `Type=Application`, `Name`, visibility flags (`Hidden`, `NoDisplay`, `OnlyShowIn`, `NotShowIn`), `XDG_CURRENT_DESKTOP` and optional `TryExec`. Locale selection follows `LC_ALL`, `LC_MESSAGES`, then `LANG`. A nonempty `Path` must be absolute. Unreadable or invalid entries are skipped. The scan is bounded to 4096 apps and 256 KiB per file, with additional directory, input and command budgets. Icons load in batches for nearby rows. A missing icon gets a generic fallback. Closing releases the index and icon cache.

## Desktop Actions

Applications can offer tasks such as opening a new window. **Actions follow the launcher switch** and appear only when declared by an installed desktop entry. There is no separate SES action list. Click the row's right arrow, right-click its main area or select the app and press Tab or →. Use the wheel or ↑/↓ and Enter, or click the desired action. Click the back heading or press ←, Backspace or Esc to return to the same search.

For example, this desktop file would offer one named action if Foot is installed. It illustrates the XDG file format and belongs outside SES TOML.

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

SES follows the `Actions` list in order and accepts up to 24 distinct valid actions. Each ID uses ASCII letters, digits or hyphens and needs a matching `[Desktop Action ID]` group with a name and valid target. Missing groups and invalid actions are skipped. Action icons fall back to the app icon.

### How a launch runs

- **Direct launch.** SES parses `Exec` into arguments, resolves an executable by absolute path or absolute directories in the daemon's `PATH`, and checks execute permission. It expands desktop fields such as `%c`, `%k`, `%i` and `%%`. It supplies no files or URLs for `%f`, `%F`, `%u` or `%U`. There is no implicit shell expansion. Search text never becomes an argument.
- **D-Bus activation.** With `DBusActivatable=true`, SES calls `org.freedesktop.Application.Activate` or `ActivateAction` with the action ID on the local session bus. The filename stem must be a valid bus name. SES accepts a single local `unix:` address in `DBUS_SESSION_BUS_ADDRESS`, or tries `$XDG_RUNTIME_DIR/bus` if it is unset. A failed call or five-second reply timeout leaves an error. SES does not retry via `Exec`.
- **Service sessions.** When SES detects it runs as a systemd user service, direct launches use `systemd-run --user` to start a separate application unit. An explicit `SES_SYSTEMD_RUN` also selects this route and must be an absolute path. A failed request is never replayed locally. Outside this route SES can spawn applications directly without systemd.

Desktop entries and their actions can run programs with your permissions. Only install trusted entries and terminal prefixes. SES rechecks the file's metadata before dispatch. Reopen the launcher if the file changed.

## Terminal choice and history

To use Foot for direct entries with `Terminal=true` and stop reading or updating usage history, configure the following. [Terminal example](../../examples/configs/terminal.toml) also shows the service settings.

```toml
[modules]
launcher = true

[launcher]
terminal = ["foot", "--"]
history = false
```

- `launcher.terminal` is an argument prefix, including the terminal's execute flag if required. Supply up to 32 strings, each at most 4096 bytes with no control characters. The first must be a program name or absolute path without `=`. The default `[]` probes `xdg-terminal-exec`, `foot`, `alacritty`, `kitty`, `wezterm`, `gnome-terminal`, `konsole` and `xterm` in order.
- `launcher.history` defaults to `true`. Successful launches, including actions, count toward the app's desktop ID. With an empty query or a tie, frequency then recency precede name and ID. SES stores up to 512 IDs, counts and relative order in `$XDG_STATE_HOME/ses/launcher.json` (normally `~/.local/state/ses/launcher.json`). This can reveal app usage. The file omits queries, arguments and timestamps. Disabling history leaves an existing file intact.

## Troubleshooting

| Symptom | Check and recover |
|---|---|
| App or action missing | Reopen after installation. Check the daemon's XDG paths, visibility rules, user overrides and `TryExec`. For actions, match the listed ID and group exactly. If a previous scan is still busy, wait for it to finish and reopen. |
| A row stays open with an error | Check read-only mode, executable permissions, `Path`, terminal availability or the relevant D-Bus or user service. After a timeout, check whether the app started before retrying. |
| Order never changes | Check `history` and ownership. SES skips unsafe or busy state files without failing the launch. Keep the state directory user-owned and protected from group and other writes, and the history file private to the owner. |
