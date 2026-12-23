# Troubleshooting

[简体中文](troubleshooting.zh-CN.md) · [Installation](README.md) · [Configuration](../configuration/README.md) · [CLI](../integration/cli.md)

Run checks as the user who started SES, on the same Wayland display. Substitute the path to the built binary for `ses`. Utilities such as `wayland-info`, `busctl`, `fc-match` and `pactl` are optional diagnostic tools. If a tool is missing, that alone says nothing about the feature.

Start with `ses stats`. Compare its `outputs`, `panel` and `services` with the symptom. Services run on demand, so an idle service may have no current reading. Request a specific topic, for example `ses get battery --json`. Look at the returned `status`, even when the command succeeds. A disabled module can also reject the request outright.

**Keep diagnostics private.** Before sharing an error, remove usernames, paths, network and device names, addresses, tokens, window titles, notification text and clipboard data. Use a minimal example with invented values. Avoid posting full logs, environment dumps or screenshots of working sessions.

## Startup and configuration

### Build cannot find a library

Check `rustc --version` and `pkg-config --modversion xkbcommon dbus-1 libpulse`. Upgrade to Rust 1.92 or later and install missing development files for the target architecture, or enter `nix develop`. Retry `cargo build --release --locked`. Audio and D-Bus libraries remain link dependencies with all modules off.

### Wayland connection failed

Run `printenv WAYLAND_DISPLAY XDG_RUNTIME_DIR` and `wayland-info` in the graphical session. A terminal outside that login or a supervisor with stale variables may point at an inaccessible socket. Start SES from a terminal inside the intended compositor. Avoid guessing the socket name or changing socket permissions. For offline use, try `ses render hub --out hub.png`.

### The compositor lacks a required protocol

```sh
wayland-info | grep -E 'wl_compositor|wl_shm|zwlr_layer_shell_v1|wl_output'
```

Check for the exact global names. A missing layer-shell interface prevents even a mock daemon from drawing. Select a [compatible session](../integration/compositors.md) or use offline rendering. Changing the desktop adapter cannot supply a missing layer protocol.

### CLI cannot connect, or SES is already running

Compare `printenv WAYLAND_DISPLAY XDG_RUNTIME_DIR` in both terminals. Run `ses stats` before starting a second daemon. If it fails, inspect the first terminal for startup errors. For a managed instance check `systemctl --user status ses.service`. Use one instance per display and the matching CLI version. SES expects a private, user-owned runtime subdirectory (0700). Never delete a live socket or share the directory. If the compositor itself was restarted, start SES in the new session.

### No bar appears

Use `ses stats` to see if there is an output and whether its `bar` has dimensions. The standalone configuration deliberately creates no bar. Try `ses open audio`. For a visible bar, check `bar.enable`, the matching output's `enable`, module switches and region arrays. A named output can override the global settings. A battery may disappear on machines without one.

### A panel will not open

Run `ses --help`, then `ses open hub`. Check for `invalid-panel`, `disabled`, `unavailable`, `no-output` or `output-unavailable`. Use the exact panel name and try without `--output`. An empty hub needs a calendar, media or notifications section. Tray and clipboard need native writable mode. A disabled bar alone does not disable its panels. Repeating `toggle` will close the same panel.

### Changes do not take effect

Run `ses check-config` for XDG lookup or `ses check-config --config examples/daily.toml` with your actual path. Fix the reported line and field, then use `ses reload` and check `reloads` and `rejected` in `ses stats`. SES reloads the startup path. A newly created, higher-priority file elsewhere needs a restart. Check `systemctl --user cat ses.service` for an explicit path. Edit managed files at their source. A CLI `--read-only` setting persists until exit.

### Multiple monitors, wrong focus or blurry output

```sh
ses stats
wayland-info | grep -E 'wl_output|xdg_output|fractional_scale|viewporter|ext_workspace|foreign_toplevel'
```

Match the exact output name and case from `outputs` when testing `ses open audio --output DP-1`. Check `panelOutput`, `compositor` and layer `scale120` (150 means 1.25×). Without confirmed focus, panels can land on the first known output. Fractional scaling depends on compositor support. Restore layout and scale in the compositor. Missing workspace or title protocols can leave just those entries empty. On niri, check that `printenv NIRI_SOCKET` matches the current session.

### Wallpaper is stale or the screen shows only a color

Run `ses check-config --config examples/daily.toml` with your path and then `ses reload`. Inspect `wallpaper` in `ses stats` after decoding finishes. Check `modules.wallpaper`, the output override and the image mode. `solid` ignores images. Use a local PNG or JPEG relative to the configuration file or by absolute path. Stop assigning another wallpaper provider to the same output. A failed decode can leave the previous image visible.

## Fonts, input and applications

### Missing font or unreadable characters

```sh
fc-match 'JetBrains Mono'
fc-match 'Noto Sans CJK SC'
fc-match 'Source Han Sans SC'
```

Check which families actually matched. Install a text face with the required coverage and set `theme.font` and `theme.cjkFont` accordingly. A valid absolute font path bypasses Fontconfig. A bad explicit path can block startup. Restart after replacing a font file at the same path. Config validation alone does not load fonts. Coverage of every emoji is not guaranteed.

### Icons are missing

Compare `fc-match 'JetBrainsMono Nerd Font'` with `theme.iconFont` and run `ses render hub --no-icons --out labels.png` for the label fallback. Use an exact Nerd Font family name or a readable font file and remove `--no-icons` from startup. Application and tray icons also depend on desktop entries, local icon themes or app-provided bitmaps. Remote images and unsupported SVG resources are skipped.

### Chinese input does not work

```sh
wayland-info | grep zwp_text_input_manager_v3
fcitx5-remote
ses open launcher
```

Use the second check for Fcitx5. Check keyboard focus, the Wayland input method frontend and your Rime scheme. Use a native launcher with `modules.launcher = true`, including in read-only mode. The mock launcher is a placeholder. Candidate selection commits the search text. SES does not enable this protocol on credentials pages, or supply clipboard search context. Without text-input-v3, ordinary keyboard input remains available.

### An application is missing or fails to launch

Run `ses open launcher`, `ses stats` and `printenv XDG_DATA_HOME XDG_DATA_DIRS XDG_CURRENT_DESKTOP`. Check the desktop entry's visibility, ownership, executable and working directory. For terminal entries verify `command -v foot` or configure a working terminal prefix. Read-only mode permits search but rejects launch. A failed D-Bus activation is not retried via Exec.

Managed direct launches require systemd 254 or newer. Inspect `systemd-run --version`, `command -v systemd-run`, `systemd-run --help` and `systemctl --user status ses.service`. Ensure the unit points at a trusted absolute runner path and that the runner and manager support transient user services, `--expand-environment=no` and `ExitType=cgroup`. A failed managed launch is not replayed inside the SES service. Without a systemd user service SES can spawn directly in a separate process group. An external supervisor that kills a whole cgroup can still terminate those children.

## Devices and desktop services

### Wi-Fi is unavailable

Check `ses get network` and `busctl --system list | grep org.freedesktop.NetworkManager`. Verify the adapter, radio state, NetworkManager and authentication agent. Check `modules.network` and read-only mode. Keep a working connection during diagnosis. For enterprise setup, hidden networks or VPN editing, use the system network tools. Newly created temporary connections do not persist after disconnect.

### Bluetooth shows only a link, or no devices

Use `ses get bluetooth` and `busctl --system list | grep org.bluez`. Check BlueZ, adapter power, permissions and the pairing agent. SES uses one adapter. A paired device with a radio link may still be resolving services. Allow discovery to finish, then inspect the device again before retrying connection. For a headset also check the selected audio output. Avoid removing a working pairing as a diagnostic step.

### Volume, microphone or media controls fail

Try `ses get audio`, `ses get microphone` and `pactl info`. Ensure the user session has PulseAudio or PipeWire's Pulse compatibility service, then inspect the default device in `ses open audio`. Check the configured volume limit and read-only mode. For playback check `ses get media`. Only MPRIS actions exposed by the selected player are available. A missing remote cover is expected.

### Brightness, battery or power profiles are missing

Run `ls /sys/class/backlight`, `ses get brightness`, `ses get battery` and `ses get power-profiles`. Check for an internal backlight, logind permission, UPower and a power profiles service. Enable `modules.power-profiles` explicitly. External monitor DDC controls are outside SES.

### No notifications or duplicate alerts

Check `ses get notifications` and `busctl --user list | grep org.freedesktop.Notifications`. Inspect the active owner, `modules.notifications`, `notifications.popups` and quiet mode. SES waits if another server owns the name. Keep one owner. Only the same sender connection can replace an active notification. Identical text alone does not request replacement. External history cannot be imported.

### Empty or duplicate tray

Check `ses get tray` and `busctl --user list | grep StatusNotifierWatcher`. Enable the module, include `"tray"` in the bar and use native writable mode. Compare `trayVisible` with the item count and open the overflow arrow. SES can use an existing watcher. Keep only one visible host per intended location. Passive items are hidden and XEmbed requires a bridge.

### Clipboard history is empty

```sh
ses stats
wayland-info | grep data_control_manager
```

Check the `clipboard` object's status, listening and privacy flags. Capture requires opt-in, a named Wayland display and either ext or wlr data control. It skips the current selection when starting or resuming. After opting in, test only with a fresh, harmless phrase. Sensitive hints, short numeric codes, unsupported formats and oversized entries can be filtered. Restarting or losing the capture connection clears memory. No protocol means no capture.

### Lock screen unavailable

Check `ses get session` and `loginctl show-session self -p Active -p LockedHint` in the graphical login. Verify logind, `modules.lock`, session ownership and a trusted external locker listening for lock requests. A hint or successful request cannot establish that the screen is secure. Keep the previous locker until unlocking and resume have been verified in a recoverable session.

## Themes and deployment

### Theme export failed

```sh
ses theme list
ses theme check --config examples/daily.toml
ses theme export --preset ses --format css
```

Substitute your file for the example. Check preset spelling, contrast, `#RRGGBB` colors and [template keys](../integration/themes.md). Supply only one of `--preset` and `--config`, and one of `--format` and `--template`. Output goes to stdout. Validate before redirecting over a working file.

### User service fails or is skipped

```sh
systemctl --user status ses.service
systemctl --user is-active graphical-session.target
systemctl --user show-environment | grep -E '^(WAYLAND_DISPLAY|NIRI_SOCKET)='
journalctl --user -u ses.service -b -n 30
```

Check the selected session target, paths to SES and fonts, and whether the manager received the display environment before startup. Remove duplicate startup entries. The NixOS service defers when a user configuration exists. Use the Home Manager unit or manual startup in that case. If your compositor does not start a session target, use its startup command.

### Nix evaluation or module checks fail

In the checkout, run `nix flake show .`, `nix build .#default` and `nix flake check --show-trace` separately. Check flake support, access to locked inputs, target system and [module imports](../integration/nix.md). Verify settings against the TOML parser and check that asset files are part of the flake source. A working package build does not validate a separate host configuration. Validate that configuration with its own build before activation.
