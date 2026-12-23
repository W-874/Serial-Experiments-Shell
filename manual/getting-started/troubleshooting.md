# Troubleshooting

[简体中文](troubleshooting.zh-CN.md) · [Manual](../README.md) · [Installation](README.md) · [Configuration](../configuration/README.md) · [Command reference](../integration/cli.md)

[Startup](#starting-ses) · [Layout](#bar-and-panels) · [Settings](#configuration) · [Applications](#text-and-applications) · [Devices](#devices) · [Services](#desktop-services) · [Displays](#displays) · [Nix and builds](#installation-and-upgrades)

Use a terminal in your desktop session. Commands below work in sh, Bash, zsh and fish. Tools such as `pactl` and `wayland-info` are optional. You only need the ones for the problem at hand.

## Starting SES

### SES prints help and exits

Run `ses daemon`. If it exits too, start with the first error in that terminal. `ses check-config` catches configuration and image problems. Use the same `--config FILE` argument as the daemon.

### Cannot connect to Wayland

Start SES inside the graphical login. A text console or SSH session may have no display. `printenv WAYLAND_DISPLAY XDG_RUNTIME_DIR` shows the display and runtime directory. Look for `wl_compositor`, `wl_shm` and `zwlr_layer_shell_v1` in `wayland-info`. Without layer-shell, changing the adapter won't help. See [compositor support](../integration/compositors.md).

### A daemon is already running

Try `ses stats`. If SES answers, use that instance. Check both compositor startup and `systemctl --user status ses.service` for duplicate starts. Keep [one startup method](autostart.md) per display. Leave the socket directory in place.

### The client cannot reach SES

Use the same login, display name and absolute runtime directory as the daemon. Compare `command -v ses` and `ses --version` if you have several installs. A private [IPC directory](../integration/ipc.md) must belong to your user with no access for others.

### The service is skipped at login

If manual startup works, check the [user service environment](../integration/environment.md) and that the session activates the chosen target. The NixOS service skips users with their own SES file. `systemctl --user cat ses.service` shows the actual command. `journalctl --user -u ses.service -b -n 50` shows recent failures.

## Bar and panels

### The bar is missing or empty

Try `ses open audio`. If the panel appears, look for `bar.enable = false` or a per-screen override. A panels-only profile hides the bar. Put `"clock"` in `bar.center` and check `modules.clock`. Buttons for absent devices can disappear.

### Two bars are visible

Look for Waybar, swaybar or another shell in your startup entries. To keep that bar, set `enable = false` under `[bar]` in SES. [Migration](migration.md) covers sharing services.

### A shortcut does nothing

Run the command directly. If it works, use the full executable path in your [binding](../integration/compositors.md) and remove conflicting shortcuts. In niri each argument needs separate quotes. Prefer `toggle` to `open` when the same key should close a panel.

If Space activates a button in SES, press Esc to close the panel before trying the shortcut again. A focused panel treats Space like Enter outside text fields.

### A panel will not open or take keyboard input

Check the [panel name](../integration/cli.md), its module switch and the target screen. Some panels require hardware or an active service. For a visible but unfocused panel, look at `keyboardFocus` in `ses stats`. Focus belongs to the compositor. Press Esc to close.

### Workspaces or the window title are missing

Check `bar.left` and the module switches. On niri the user service needs the current `NIRI_SOCKET`. Elsewhere, missing workspace groups or active-window information can leave a gap. [Workspace switching](../integration/compositors.md) needs activation support and write access.

## Configuration

### An edit has no effect

Check the path printed by `ses check-config`. An explicit startup path wins. User and system files are never merged. SES watches the file selected at startup. Restart if you switched paths. For a [Nix-managed file](../integration/nix.md), change the source and switch generations before reloading.

### The old settings remain after saving

Run `ses reload` to see a rejection. Check repeated tables, misspelled names, color contrast and referenced files. SES keeps working settings after errors. Replacing only an image also needs an explicit reload. A font replaced at the same path may need a restart.

### Theme export uses the wrong colors

Pass `--config FILE` to `ses theme export`. It defaults to the built-in palette even when SES is running. Direct colors under `[theme]` take precedence. For an invalid template check spelling, braces and the 64 KiB limit. See [theme export](../integration/themes.md).

## Text and applications

### Chinese characters are boxes or SES cannot load a font

Install a text font and a CJK font. Run `fc-match 'Noto Sans CJK SC'` to see the actual match. Set `theme.cjkFont` to an installed family or absolute path. If the service cannot run `fc-match`, check its `PATH` and Fontconfig setup.

### The input method does not work in search

Try ordinary letters first. Composing text in the launcher and clipboard requires `zwp_text_input_manager_v3` and an input method integrated with the compositor. Changing fonts can't start an input method.

### Icons turn into short labels

For built-in symbols, check `theme.iconFont` with `fc-match`. Application icons use the installed GTK icon theme. See [font and icon lookup](../integration/themes.md). For a single letter in the tray, see [tray icons](#tray-icons-are-letters-dots-or-duplicates).

### An application is missing or fails to start

Check the application's desktop entry, `TryExec`, desktop visibility, `XDG_DATA_DIRS` and `PATH`. Read-only sessions allow search only. Terminal entries need a working `launcher.terminal`. From a user service, check `systemd-run` and the user manager. See [launcher](../modules/launcher.md).

## Devices

An enabled service can be idle until a panel or command needs it. A direct query such as `ses get audio` asks for a reading. An absent reading is different from a measured zero.

### No output devices or unexpected volume

Check `pactl info` and `pactl list short sinks`. PipeWire needs its PulseAudio compatibility service. Compare the default output and individual applications in [audio](../modules/audio.md). SES reports the loudest channel. Mute, read-only mode and `services.volumeLimit` can limit adjustments.

### The microphone is missing or muted

`pactl list short sources` lists sources including playback monitors. SES omits monitors. Compare `ses get microphone` with `pactl get-source-mute @DEFAULT_SOURCE@`. Hardware switches and app mute controls are separate. `micOn` doesn't establish whether recording is in progress.

### No media controls or cover

Start a player with MPRIS enabled in the same session. `ses get media` reports player count, track and seek support. A player may omit details. SES skips remote artwork. For a local fallback PNG use `theme.mediaCover`.

### Wi-Fi is unavailable

SES needs NetworkManager and a powered adapter. A working wired network does not imply Wi-Fi is on. Check `ses get network` and the system's authentication agent. Use your network manager's tools for enterprise networks. Keep the existing connection while diagnosing.

### Bluetooth will not connect or a headset has no sound

Check BlueZ, adapter power and a pairing agent. SES uses one adapter. `ses get bluetooth` reports the link. Wait for service discovery and look for the headset in `ses open audio`. [Bluetooth pairing](../modules/radios.md) and audio routing are separate.

### No battery or power profiles

Desktops without a system battery can omit the button. On a laptop check UPower and `ses get battery`. Remaining time or health can be absent even with valid charge. [Power modes](../modules/power.md) also need `modules.power-profiles = true` and a compatible service.

### Brightness is missing or cannot be changed

Check `ls /sys/class/backlight`. With no Linux backlight device, the brightness button can disappear. SES doesn't control external displays over DDC/CI. For an existing backlight, compare `ses get brightness` and `loginctl show-session auto -p Active`. Writes require logind authorization in a writable session.

## Desktop services

### Tray icons are letters, dots or duplicates

`modules.tray = true` starts the tray. `"tray"` in the bar places it. A letter or dot means an item registered but its artwork was rejected or missing. Compare `count` with `icons` in `ses get tray`. A 512 × 512 bitmap alone or an absolute PNG in an application cache won't load in this version. Two hosts can show duplicates. See [tray limits](../modules/tray.md).

### Notifications never appear or appear twice

Enable `modules.notifications` only if SES should handle them. Check quiet mode, `ses get notifications` and `busctl --user status org.freedesktop.Notifications`. SES waits if another server owns the name. An application may draw its own popup as well.

### Clipboard history stays empty

Enable `modules.clipboard`, check privacy mode and copy fresh, non-sensitive text. [Clipboard history](../modules/clipboard.md) skips the existing selection and can filter new items. It needs a named display, data-control and a writable session. See `clipboard.listening` in `ses stats`.

### The screen does not lock

`ses open lock` opens a confirmation. Your session still needs a trusted external locker responding to logind. Keep a direct locker shortcut. See [session actions](../modules/session.md).

## Displays

### The wallpaper is missing or solid black

Enable `modules.wallpaper` and set `wallpaper.mode` to `"fill"` or another image mode. The default `"solid"` ignores the image. Check the [image path and output rules](../modules/display.md), then `ses check-config`. In [Nix](../integration/nix.md#image-files), a relative string is resolved beside the generated TOML. Another wallpaper program may cover the same screen.

### A panel opens on the wrong screen or looks blurry

Use `ses stats` to find `outputs[].name` and `panelOutput`. Try `ses open audio --output DP-1` with a connected screen. A temporary `wl-ID` may change. For fractional scaling, check for both viewport and fractional-scale protocols. [Display settings](../modules/display.md) explain `scale120`.

### Readings are stale after resume

Allow time for the display and services to reconnect. Reopen the affected panel or query its topic. If the compositor restarted, relaunch SES in the new session. Before restarting, remember that clipboard and notification history are in memory.

## Installation and upgrades

### The build cannot find a library

From the source checkout, run `rustc --version` and `pkg-config --modversion xkbcommon dbus-1 libpulse`. Use Rust 1.92 or later, a C linker and the [development libraries](README.md), including audio and D-Bus even when their modules are off. The flake supplies them in `nix develop`.

### Nix cannot find an option or a file

Import the [right module](../integration/nix.md) for the account or system. In a Git flake, imported files must be tracked. Use `nix eval --show-trace` on the failing output for option errors, or `nix log` on a failed build. A sandbox cannot generally read images in a home directory.

### CPU or memory usage stays high

Close unused panels and check for frequent file rewrites, reconnects or scripts polling repeatedly. Prefer `ses subscribe` for continuous readings. Images, scale and multiple screens affect memory. Try a [smaller layout](../../examples/configs/low-memory.toml). See [sampling and diagnostics](../performance/README.md) for a persistent increase.

Before [reporting a problem](../security.md), remove private paths, account names, device and network identifiers, credentials, titles, notifications and clipboard contents.
