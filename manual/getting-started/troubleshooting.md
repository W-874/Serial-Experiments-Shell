# Troubleshooting

[简体中文](troubleshooting.zh-CN.md) · [Manual](../README.md) · [Getting started](README.md) · [Cookbook](../configuration/cookbook.md) · [CLI](../integration/cli.md)

[Startup and IPC](#startup-and-ipc) · [Bar and configuration](#bar-and-configuration) · [Text and applications](#text-and-applications) · [Devices](#devices) · [Desktop services](#desktop-services) · [Displays and resume](#displays-and-resume) · [Deployment](#deployment) · [Resource use](#resource-use)

## Start here

Use the same user, Wayland display and SES version as the daemon. Replace `ses` with the full path if necessary. Run checks locally. Missing optional tools such as `wayland-info`, `busctl`, `fc-match`, `pactl` or `pidstat` tell you only about the tools.

```sh
command -v ses
ses --version
printenv WAYLAND_DISPLAY XDG_RUNTIME_DIR
ses stats
```

- Check `outputs`, `panel` and `services.mode` first. `mock` simulates data. `readOnly` observes native services with restrictions. `native` permits real changes subject to system policy.
- Services run on demand. An idle provider in `ses stats` may have no reading. Ask for one with, for example, `ses get audio --json`. A successful query reports `ready`. Individual fields can still be `null`. On failure check stderr for `disabled`, `read-only`, `unsupported`, `unavailable`, `error` or `timeout`. Avoid replaying a timed-out action until you know its outcome.
- Opening a panel temporarily takes keyboard focus. Press Esc to return to your terminal. If a check requires a particular module, use an instance where it is enabled.
- **Before [sharing a report](../security.md)**, redact usernames, paths, addresses, network and device names, tokens, window titles, notification text and clipboard data. Include a minimal configuration with invented values, versions, the exact failing step and the relevant counters. Keep full logs, environment dumps and live desktop screenshots private.

## Startup and IPC

### Build cannot find a library

- **Check** `rustc --version` and `pkg-config --modversion xkbcommon dbus-1 libpulse`.
- **Cause** The toolchain may be too old or development files may be missing. Audio and D-Bus libraries are link dependencies even with those modules disabled.
- **Fix** Use Rust 1.92 or newer, a C linker and the [build dependencies](README.md) for the target architecture, or enter `nix develop`.
- **Verify** Run `cargo build --release --locked` and `target/release/ses --version` from the checkout.

### SES exits at startup

- **Check** Inspect the first error in the foreground terminal or the user unit journal. Run `ses --help` and `ses check-config`. For an explicit file, check that same path, for example `ses check-config --config examples/standalone.toml`.
- **Cause** Running `ses` alone prints help and exits. A missing runtime library, invalid configuration, unusable font, busy display lock or missing Wayland protocol can prevent `daemon` from starting.
- **Fix** Correct the first error. On a free, compatible test display, try `ses daemon --read-only --config examples/standalone.toml` from the checkout. The sample intentionally has no bar.
- **Verify** The process stays in the foreground and `ses stats` in another terminal lists an output. End only your own trial with `ses quit`.

### Wayland variables are missing or the connection fails

```sh
printenv WAYLAND_DISPLAY XDG_RUNTIME_DIR
wayland-info | grep -E 'wl_compositor|wl_shm|zwlr_layer_shell_v1|wl_output'
```

- **Check** Run both commands inside the graphical session. Compare the environment inherited by the launcher or service.
- **Cause** A remote terminal, console login or stale user manager can point at another display. An X11-only session has no Wayland compositor. Even a mock daemon needs layer-shell.
- **Fix** Launch from a terminal in the intended [compatible session](../integration/compositors.md). Have its startup mechanism supply the real display and absolute runtime directory. Avoid guessing socket names or changing permissions. For an offline preview use [recipe 17](../configuration/cookbook.md#17-try-ses-without-touching-the-desktop).
- **Verify** `wayland-info` connects and lists the required globals, and the daemon reports the expected output. Changing `compositor.adapter` cannot supply missing layer-shell support.

### SES reports that a daemon is already running

- **Check** Run `ses stats`. If you use systemd, also inspect `systemctl --user status ses.service` and the compositor's startup commands.
- **Cause** One instance holds the lock for this display. A user service and compositor autostart can both try to start it.
- **Fix** Use the running instance or choose a separate test display. Keep one startup route for each display. Leave the socket directory intact.
- **Verify** The intended instance answers `ses stats` and the next normal session start has no duplicate startup error.

### CLI cannot connect to IPC

- **Check** Compare `printenv WAYLAND_DISPLAY XDG_RUNTIME_DIR`, `command -v ses` and `ses --version` in both terminals. Inspect the daemon's first error if it exited.
- **Cause** Different display names or runtime directories select different sockets. An unsafe runtime directory, mismatched versions or a stopped daemon can also cause failure.
- **Fix** Use the matching client from the same login. The [IPC directory](../integration/cli.md) under `$XDG_RUNTIME_DIR` must be private to the current user (0700). Let SES create it. Never remove live sockets. If the compositor restarted, start SES in the new session.
- **Verify** `ses stats` returns JSON. For the event socket, `ses get audio` should return a reading or a service-specific error such as `disabled`.

## Bar and configuration

### The bar is missing or blank

- **Check** Inspect `outputs[].bar` and `outputs[].name` in `ses stats`. Try `ses open audio` if enabled.
- **Cause** Standalone panels deliberately omit the bar. A named output may override `bar.enable`. Empty regions, disabled modules or unavailable hardware can leave a bar blank.
- **Fix** Enable the bar on the intended output. Add `center = ["clock"]` to `[bar]`, enable `modules.clock` and check that output's `center` override. Compare with [clock.toml](../../examples/configs/clock.toml).
- **Verify** The intended output has a bar with nonzero dimensions and a visible time after reload.

### A panel will not open

- **Check** Compare the name with `ses --help`, then try `ses open hub` without `--output`. Read the exact error.
- **Cause** `invalid-panel` means an unknown name. `disabled` points to a module switch. `no-output` and `output-unavailable` concern display selection. `unavailable` can indicate an empty hub, absent battery, empty tray or restricted mode.
- **Fix** Use an enabled panel. The [hub](../modules/panels.md) needs the clock and at least one of calendar, media or available notifications. Tray and clipboard require native writable mode. Use `open` for a repeatable request. Repeating `toggle` can close it.
- **Verify** Check the response and the displayed panel. The alias `hub` returns `"panel":"clock"`. Successful opening can still show an unavailable device.

### Editing the configuration has no effect

- **Check** Compare the file printed by `ses check-config` with the daemon's startup arguments. With systemd inspect `systemctl --user cat ses.service`. Check output-specific overrides and `services.mode`.
- **Cause** An explicit `--config` wins. Otherwise the first user or system XDG match wins. With no match, built-in defaults can pass validation at a path with no file. Reload stays on the original path. The startup flag `--read-only` persists.
- **Fix** Edit the selected file or its generating Nix settings. Restart just SES through its original startup method to change path, environment or flags. Check [configuration precedence](../configuration/README.md).
- **Verify** Change a visible setting in a trial, for example the bar height from 26 to 30, and check `outputs[].bar.height` on an output without an override.

### Hot reload fails or an old image remains

- **Check** Check the active file with `ses check-config --config examples/daily.toml`, substituting its actual path. Compare `reloads`, `rejected` and `reloading` in `ses stats` before and after `ses reload`.
- **Cause** A missing file, duplicate TOML table, unknown key, invalid layout, poor contrast or unreadable asset can reject the update. The previous configuration remains active. Editing an image alone may leave the watched TOML unchanged.
- **Fix** Correct the reported line or restore the last good file. Use a real file for reload even if startup used defaults. Check readable font paths separately. Request an explicit reload after replacing a wallpaper in place.
- **Verify** `reloads` advances without a new rejection. Check the visible change too. Wallpaper decoding may finish later. A theme-only change can leave the panel open, while other changes may close it.

## Text and applications

### A font is missing or the renderer fails

- **Check** Run `fc-match 'JetBrains Mono'` and check the actual family. Inspect `theme.font` and any absolute font paths in use.
- **Cause** Fontconfig may substitute a different family. A missing text face or invalid explicit file path can stop renderer creation. `check-config` does not load fonts.
- **Fix** Select an installed family or a readable absolute font file. For managed services make sure the same fonts and Fontconfig tools are available. Restart SES when replacing a font at the same path.
- **Verify** In a fresh directory run `ses render hub --out hub.png` for the defaults, then repeat with `--config` and your selected file using a different output name. Check the actual text in both images.

### Chinese labels appear as boxes or broken characters

- **Check** Compare `fc-match 'Noto Sans CJK SC'` and `fc-match 'Source Han Sans SC'` with `theme.cjkFont`. Check whether the built-in Chinese labels and text from one particular application are both affected.
- **Cause** A Latin font may lack Chinese glyphs. A fallback returned by Fontconfig may have the wrong family. Garbled text from a single source may already be incorrectly encoded.
- **Fix** Install a CJK face, set its exact family or an absolute path and use UTF-8 for configuration and desktop entries. See [zh-CN.toml](../../examples/configs/zh-CN.toml). SES also tries Source Han Sans SC after a family lookup fails.
- **Verify** Read the calendar and device labels in a hub preview. If built-in labels are correct, inspect the affected application's source text. Emoji coverage varies by font.

### The input method does not work

```sh
wayland-info | grep zwp_text_input_manager_v3
fcitx5-remote
ses open launcher
```

- **Check** The second command applies to Fcitx5. Check keyboard focus and the selected input scheme.
- **Cause** Missing text-input-v3, a disabled Wayland frontend or the mock launcher prevents real composition. SES restricts IME use to search fields. Credential pages are excluded and clipboard search withholds surrounding text.
- **Fix** Use native SES with `modules.launcher = true`, including read-only mode. Start the input method in the same session and select a Rime scheme if using Rime. Ordinary keyboard entry remains available without the protocol.
- **Verify** Type a harmless Chinese query. Select a candidate and check that committed text updates the query. Preedit alone leaves the results unchanged.

### Icons are missing or replaced by short labels

- **Check** Compare `fc-match 'JetBrainsMono Nerd Font'` with `theme.iconFont`. Check startup for `--no-icons`. In a fresh directory run `ses render hub --no-icons --out labels.png` for comparison.
- **Cause** The chosen icon family or glyph may be missing. Application and tray icons also depend on desktop entries, local themes or application-provided bitmaps. Unsupported SVG resources and remote images are skipped.
- **Fix** Select the exact installed Nerd Font family or a readable font file. Restart without `--no-icons` if needed. For an individual application check its local icon and theme.
- **Verify** Compare with a normal hub render. Check the affected launcher or tray item separately.

### An application is missing or fails to launch

- **Check** Run `ses open launcher` and inspect `launcher` in `ses stats` while open. Check `printenv XDG_DATA_HOME XDG_DATA_DIRS XDG_CURRENT_DESKTOP`, desktop entry visibility, ownership, executable and working directory.
- **Cause** Read-only mode allows search but blocks launch. A terminal entry may lack a working terminal. Failed D-Bus activation has no automatic Exec retry. A managed direct launch can fail if the transient service runner is unavailable.
- **Fix** Check `command -v foot` or configure `launcher.terminal` for an installed terminal. For [systemd-managed launches](../modules/launcher.md) check `systemd-run --version`, `systemd-run --help` and the unit's trusted absolute `SES_SYSTEMD_RUN` path. Use systemd 254 or newer with `--expand-environment=no`, transient user services and `ExitType=cgroup`. See [application lifetime](../integration/nix.md).
- **Verify** Search for a trusted entry. In a writable test session, launch a harmless application once. Check the result before retrying. A separate process group under a different supervisor may still end when its whole cgroup stops.

## Devices

### Volume is wrong or the slider is unavailable

- **Check** Compare `ses get audio`, `pactl info` and `pactl list short sinks`. Look at `outputs`, `volume`, `muted` and `mode`.
- **Cause** A missing Pulse server, missing default sink, mute state, per-application volume or `services.volumeLimit` can explain the symptom. Read-only mode blocks changes.
- **Fix** Use the session's PulseAudio server or PipeWire Pulse compatibility service. Inspect the selected output and streams with `ses open audio`. Correct the default route in the normal audio settings if needed. Keep a comfortable volume limit.
- **Verify** Compare `ses get audio` with `pactl get-sink-volume @DEFAULT_SINK@` and `pactl get-sink-mute @DEFAULT_SINK@`. SES reports the loudest channel. [Individual streams](../modules/audio.md) can have different levels.

### The microphone is missing or its mute state seems wrong

- **Check** Run `ses get microphone`, `pactl list short sources` and `pactl get-source-mute @DEFAULT_SOURCE@`. Look at `inputs`, `micOn` and `micVolume`.
- **Cause** `modules.microphone` has its own switch. Playback monitors are excluded. A missing default input can yield null readings. A hardware switch or an application's own mute can differ from the server state.
- **Fix** Inspect the input with `ses open microphone` and check it against system audio settings. You can do this without unmuting or recording.
- **Verify** With a real default input, `micOn` should be false when the server reports muted. This flag alone cannot establish whether an application is recording.

### Media controls or cover art are missing

- **Check** Run `ses get media` and `busctl --user --acquired list | grep -F org.mpris.MediaPlayer2`.
- **Cause** The player may lack MPRIS support, track metadata or a specific control. SES skips remote cover URLs.
- **Fix** Enable `modules.media` and use a player exposing MPRIS on the same session bus. For optional fallback artwork use a valid local PNG in `theme.mediaCover`.
- **Verify** Run `ses open media`. Compare the player and available controls with `count`, `hasTrack` and `canSeek` in the query result.

### NetworkManager or Wi-Fi is unavailable

- **Check** Run `ses get network` and `busctl --system --acquired list | grep -F org.freedesktop.NetworkManager`. Inspect `available`, `powered`, `wired` and `connected`.
- **Cause** NetworkManager may be absent, the Wi-Fi adapter unavailable or the radio off. A wired connection can work without a Wi-Fi connection. An authentication agent or policy can block changes.
- **Fix** Keep your working connection. Check `modules.network`, the system's network manager, adapter and trusted authentication agent. Use the system's tools for enterprise setup, hidden networks or VPN editing. Newly created temporary connections are discarded after disconnect.
- **Verify** Compare `ses get network` with the current network settings without disconnecting or requesting a new connection.

### Bluetooth is unavailable or a headset shows only a link

- **Check** Run `ses get bluetooth` and `busctl --system --acquired list | grep -F org.bluez`. Check `powered`, `count`, `paired` and `connected`.
- **Cause** BlueZ, adapter power, permissions or a pairing agent may be missing. SES uses one adapter. A connected radio link can precede service discovery and audio profile readiness.
- **Fix** Check `modules.bluetooth`, the selected adapter in system settings and [agent policy](../modules/radios.md). Let discovery settle. Keep existing pairings intact.
- **Verify** Inspect an already connected device in `ses open bluetooth`. For a headset, check the output list in `ses open audio` as well.

### Battery data or power profiles are missing

- **Check** Run `ses get battery`, `ses get power-profiles` and `busctl --system --acquired list | grep -E 'UPower|PowerProfiles'`.
- **Cause** SES uses UPower for system batteries. No battery can yield `unsupported` and hide the entry. Health or time estimates can be absent even with a valid percentage. Profiles require a separate provider.
- **Fix** Check `modules.battery` and UPower. Enable `modules.power-profiles` only if wanted and backed by a [compatible service](../modules/power.md). On a desktop without a battery, omit the battery entry.
- **Verify** Compare charge and AC state with the system's battery indicator. Check `active` and `count` for profiles without switching modes.

### Brightness is visible but cannot be changed

- **Check** Run `ls /sys/class/backlight`, `ses get brightness` and `loginctl show-session auto -p Active`. Inspect `writable`, `current` and `maximum`.
- **Cause** SES reads Linux backlight devices and asks logind to write. Read-only mode, missing hardware or session policy can prevent changes. External DDC/CI monitors need a different tool.
- **Fix** Check `modules.brightness`, logind and session ownership. Keep device permissions intact. Use your existing monitor tool for external screens.
- **Verify** Compare the reported percentage with the internal display's normal indicator. In a writable session `writable` indicates a write path is available. The system still authorizes each request. SES has a 5% lower limit for adjustments.

## Desktop services

### Tray icons disappear or appear twice

- **Check** Run `ses get tray` and `busctl --user --acquired list | grep StatusNotifierWatcher`. Compare `count` with `outputs[].trayVisible` in `ses stats`.
- **Cause** The tray needs native writable mode. Narrow bars and `tray.maxItems` fold items into overflow. Passive items are hidden. Two visible hosts can duplicate icons. Legacy XEmbed items need a bridge.
- **Fix** Enable `modules.tray` and include `"tray"` in `bar.right` for the intended output. Keep one visible host at that location. SES can use an [existing watcher](../modules/tray.md).
- **Verify** With a known active StatusNotifierItem, check the bar and expand the overflow arrow. A running watcher can legitimately have zero items.

### Notifications are missing, duplicated or claimed by another shell

- **Check** Run `ses get notifications` and `busctl --user --acquired list | grep -F org.freedesktop.Notifications`. Inspect the actual owner, `quiet` and `notifications.popups`.
- **Cause** SES waits while another server owns the name. It may acquire it after release. Quiet mode hides popups. Repeated text alone does not replace an active notification. Replacement requires the same sender connection and a replacement ID.
- **Fix** Choose one server. Keep `modules.notifications = false` if another shell owns notifications. To hand over, use [the notification recipe](../configuration/cookbook.md#14-let-ses-manage-notifications) in native writable mode. External history stays with its server.
- **Verify** Check the chosen owner again. If using SES, compare the next ordinary alert with `ses open notifications` and the history count.

### Clipboard history is empty or stops updating

```sh
ses stats
wayland-info | grep -E 'ext_data_control_manager_v1|zwlr_data_control_manager_v1'
```

- **Check** Inspect `clipboard.status`, `listening`, `privacy` and `count`. Avoid dumping the clipboard.
- **Cause** Capture needs `modules.clipboard`, native writable mode, a named Wayland display and a data-control protocol. Privacy mode pauses it. The initial selection is skipped. Sensitive markers, short codes, oversized or unsupported items may be filtered. Disconnect or restart clears history.
- **Fix** Keep [privacy mode](../modules/clipboard.md) on unless you intend to collect future copies. Only in a disposable session, opt in and use F2 in the clipboard panel to resume a paused listener. SES tracks the first seat's regular clipboard.
- **Verify** In that test session copy a new, harmless phrase and check the count. Avoid overwriting a working clipboard. Entering privacy mode clears the history and stops listening.

### A lock request appears ineffective

- **Check** Run `ses get session` with the power module enabled and `loginctl show-session auto -p Active -p LockedHint`. Check the external locker and `modules.lock`.
- **Cause** SES requests a lock through logind. A trusted locker must actually secure the display. Inactive sessions, read-only mode and missing listeners can prevent operation.
- **Fix** Keep the known working locker and its existing bindings. Check session ownership and the locker's integration with logind. Avoid issuing a lock or sleep request as a diagnostic shortcut.
- **Verify** Confirm the locker is running in the intended session. A hint or accepted request cannot prove protection. Verify [locking](../modules/session.md), unlocking and resume separately in a recoverable test environment before relying on the setup.

## Displays and resume

### Wallpaper is missing, stale or only a solid color

- **Check** Validate the active config and inspect `wallpaper.loading`, `wallpaper.error` and `outputs[].wallpaper` in `ses stats`. Check `modules.wallpaper`, `wallpaper.enable` and per-output overrides.
- **Cause** `solid` ignores images. Other modes need a readable local PNG or JPEG. Missing files reject the config. A later decode failure can leave an earlier image or the base color visible. Competing background layers can obscure one another.
- **Fix** Use a supported mode such as `fit` and a path relative to the TOML file or an absolute path. Check [image size limits](../configuration/README.md). Assign one provider per output. Run `ses reload` after changing an image in place.
- **Verify** Wait until `loading` is false. Check `error` is false and the intended screen shows the correct picture.

### Panels land on the wrong monitor or the image is blurry

```sh
ses stats
wayland-info | grep -E 'wl_output|xdg_output|fractional_scale|viewporter|ext_workspace|foreign_toplevel'
```

- **Check** Compare `outputs[].name`, `panelOutput`, `compositor` and each layer's `scale120`. A value of 150 means 1.25×. On niri, check that `printenv NIRI_SOCKET` belongs to this session.
- **Cause** Output names are case-sensitive. Without confirmed focus a panel can land on the first known output. Fractional scaling needs compositor support. Workspace and title protocols can be missing independently.
- **Fix** Use exact output names in [display overrides](../../examples/configs/displays.toml) and explicitly target the panel if needed. Adjust layout and scale in the compositor.
- **Verify** Substitute a real name in `ses open audio --output DP-1`. Check the selected screen visually and compare `panelOutput` and the panel scale while open.

### Readings or displays are stale after resume

- **Check** After an affected wake, inspect `ses stats`, `ses get session` if enabled, and the affected topic, for example `ses get audio`. Check `loginctl show-session auto -p Active -p LockedHint` and compare outputs with the compositor.
- **Cause** Devices, bus owners or display connections can change across sleep. Native services watch logind wake events and use a Linux clock fallback when needed. A lost Wayland connection can end the daemon.
- **Fix** Allow providers to reconnect, then reopen the affected panel. If the daemon exited, start just SES through its normal route in the current session. Keep the existing locker. Avoid forcing another suspend or replaying previous actions.
- **Verify** Compare fresh readings with system tools. Check output names, focus and service status again. Record persistent differences and the affected service. Physical suspend and resume behavior still needs hardware-specific verification.

## Deployment

### Theme export fails or uses unexpected colors

```sh
ses theme list
ses theme check --config examples/daily.toml
ses theme export --preset ses --format css
```

- **Check** Substitute your actual path for the example. Inspect `ses theme show --config examples/daily.toml` with that path.
- **Cause** Export defaults to the built-in preset unless given an explicit source. Direct `theme` colors override palette entries. Invalid contrast, malformed colors or unknown template keys can fail validation.
- **Fix** Use `#RRGGBB` and [supported template keys](../integration/themes.md). Choose one of `--preset` and `--config`, and one of `--format` and `--template`.
- **Verify** Inspect stdout and validate a temporary export with the receiving application before replacing any working file.

### The systemd user service fails or is skipped

```sh
systemctl --user status ses.service
systemctl --user cat ses.service
systemctl --user is-active graphical-session.target
systemctl --user show-environment | grep -E '^(WAYLAND_DISPLAY|NIRI_SOCKET)='
journalctl --user -u ses.service -b -n 30
```

- **Check** Substitute the configured target if different. Compare the unit's executable, config and display with the working terminal.
- **Cause** The target may be inactive or the manager may lack `WAYLAND_DISPLAY` at startup. The supplied NixOS unit defers when a user configuration exists. Duplicate startup paths can also conflict.
- **Fix** Use one startup mechanism. Ensure the session supplies the required variables before the target starts. Use the Home Manager unit or manual startup with a user config. For a compositor without a session target, use its startup command.
- **Verify** Check `systemctl --user is-active ses.service` for a managed instance and run `ses stats` on the intended display.

### Nix evaluation or builds fail

```sh
nix flake show --no-write-lock-file --show-trace .
nix build --no-link --no-write-lock-file .#default
nix flake check --no-write-lock-file --show-trace
```

- **Check** Run these separately in the SES checkout to distinguish evaluation, package build and checks. Inspect the first failure and the log of the failed derivation. These commands can fetch locked inputs and build packages without activating them.
- **Cause** Missing flake support, inaccessible inputs, unsupported architecture, a misplaced module import, invalid TOML settings or an asset omitted from the flake source can fail different stages.
- **Fix** Check [module imports and platform support](../integration/nix.md). Correct the source settings or input pin and include required public assets in the source. Keep private files out of the store.
- **Verify** Repeat the failing stage. Separately build your own Home Manager activation package or NixOS toplevel before deployment. A successful SES package build covers only that package.

## Resource use

### Memory seems high or grows after opening panels

```sh
ps -u "$(id -u)" -o pid,etime,rss,comm | awk 'NR == 1 || $NF == "ses"'
```

- **Check** Pick the long-running daemon for this display. For a managed instance check `systemctl --user show ses.service -p MainPID`. Enter its numeric PID at the `read` line below. Use Linux's per-process rollup where permitted.

```sh
read -r pid
grep -E '^(Rss|Pss|Private_Clean|Private_Dirty):' "/proc/$pid/smaps_rollup"
ses stats
```

- **Cause** RSS counts shared mappings in full. PSS apportions them. Fonts, image buffers, output scale, history, artwork and warmed caches cost memory. `cacheBytes` covers only part of the process.
- **Fix** Warm up the daemon, close the panels and compare idle samples under the same conditions. Inspect per-output `shmBytes`, `surfaces`, `slots`, `cacheBytes` and active readers. Compare a [low-memory setup](../../examples/configs/low-memory.toml) in a separate trial. Disabling clipboard or notification history can discard entries. Test changes in a separate session.
- **Verify** Repeat the same panel cycle several times and sample at matching idle points. Report the trend if PSS, surface or descriptor counts keep rising. Include scale, output count and enabled features. See [measurements and limitations](../performance/README.md).

### CPU stays high while idle

- **Check** Use the daemon PID selected above. With `pidstat` installed, run `pidstat -p "$pid" 1 10` for ten one-second samples. Compare two `ses stats` snapshots over a quiet interval. Each probe can itself wake SES.
- **Cause** Pointer movement, playing media, recurring service reconnections, a rapidly rewritten config or frequent IPC polling can keep work active. A lifetime CPU average hides short bursts.
- **Fix** Close the test panel, move the pointer off SES and end any test readers. Check changes in `frames`, `wakeups`, `pointerMotions`, `reloads`, `rejected`, `services.reconnects` and `timers`. For supported topics, replace tight polling with a subscription such as `ses subscribe audio --json`. Isolate one feature at a time in a trial.
- **Verify** Repeat the same timed sample. Record whether the increase follows interaction, provider retries or idle operation. Compare with a clock-only trial on the same hardware before filing a report.
