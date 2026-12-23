# Configuration cookbook

[简体中文](cookbook.zh-CN.md) · [Manual](../README.md) · [Configuration](README.md) · [First session](../getting-started/tutorial.md) · [Troubleshooting](../getting-started/troubleshooting.md)

[Choose a layout](#choose-a-layout) · [Match your hardware](#match-your-hardware) · [Text and colors](#text-and-colors) · [Desktop services](#desktop-services) · [Scripts and recovery](#scripts-and-recovery)

## Combine recipes

Run commands from the source tree with `ses` on your PATH. Choose one linked file and substitute its path in the second line below. The commands create a private working copy and print its location.

```sh
trial=$(mktemp -d) &&
cp examples/configs/minimal.toml "$trial/ses.toml" &&
ses check-config --config "$trial/ses.toml" &&
printf '%s\n' "$trial/ses.toml"
```

- Edit the printed file. Merge settings into existing tables. Each table and key can be defined only once. Arrays replace the whole list. Keep relative assets alongside the copy in the same layout. SES reads one file per instance.
- Run `ses check-config --config "$trial/ses.toml"` after each change. For a live preview use `ses daemon --read-only --config "$trial/ses.toml"` in that terminal on a [compatible display](../integration/compositors.md) with no SES running. Even read-only mode can reserve bar space and draw wallpaper or an on-screen display (OSD). Use recipe 17 for a fully offline preview.
- In another terminal on the same display, use `ses stats` to inspect the result. Press Esc to return focus from a panel. Saving the file triggers a reload. Use `ses reload` to request one explicitly. For a different path or startup flags, end **your trial** with `ses quit` and start again. Leave any pre-existing daemon alone.
- For a permanent setup, merge the tested settings into your selected `ses/config.toml` or [Nix settings](../integration/nix.md). Keep a working copy of your old startup commands and configuration.

## Choose a layout

### 1. Show only the time

Use [clock.toml](../../examples/configs/clock.toml). It clears both sides of the bar and turns off unused modules. Expect a centered local 24-hour clock. Click it for the calendar. For a strictly passive clock, add `calendar = false` inside its existing `[modules]` table. With media and notifications also off, `ses open hub` returns `unavailable` and the time stays visible.

### 2. Replace Waybar

Start with [coexist.toml](../../examples/configs/coexist.toml) in a test login without a second bar reserving space. Recreate the layout in TOML. SES has no JSONC, CSS or custom script module importer. For example, map the workspace list and focused title to the left, retain the clock and place device indicators on the right.

```toml
[bar]
left = ["workspaces", "window-title"]
center = ["clock"]
right = ["network", "audio", "battery", "control-center"]
iconOnly = ["network"]
```

Check `outputs[].workspaces` and `outputs[].hasTitle` in `ses stats` with a window focused. Each requires data from the compositor. Leave custom commands in compositor bindings. If transferring a tray, add `"tray"` to `right` and enable `modules.tray` only after choosing one visible host. See [migration](../getting-started/migration.md) before changing autostart.

### 3. Keep your shell and use individual panels

[panels.toml](../../examples/configs/panels.toml) provides read-only panels with no bar. Run `ses daemon --config examples/configs/panels.toml` and then `ses open audio` in another terminal. Expect the panel above the desktop. Press Esc to dismiss it. For [media controls](../modules/media.md) alone, use [media.toml](../../examples/media.toml) with `--read-only` and try `ses open media`. A live player must expose MPRIS.

Keep the other shell's notification server, tray, wallpaper, clipboard manager and shortcuts. Leave the corresponding SES modules off. Hiding the bar alone leaves background services running.

### 4. Use SES as the desktop shell

Use [desktop.toml](../../examples/configs/desktop.toml) in a dedicated test login. A second Wayland display under the same account can share the session bus. Use a separate account for independent service ownership. Review [the handover steps](../getting-started/migration.md) for each role first. Keep a terminal shortcut, a [trusted locker](../modules/session.md), system authorization and Wi-Fi agents, and your old login option.

```sh
ses check-config --config examples/configs/desktop.toml &&
ses daemon --config examples/configs/desktop.toml
```

This enables **writable** controls, the launcher, tray, notifications, OSD and wallpaper. Clipboard capture starts paused. Check `ses open launcher`, `ses open control-center`, `ses get tray` and `ses get notifications`. Look for `services.mode` equal to `native` and `clipboard.privacy` true in `ses stats`. The example allows temporary SES Bluetooth prompts. [daily.toml](../../examples/daily.toml) also records launcher usage and starts clipboard capture immediately where supported. Choose one startup route after testing. The compositor keeps window management and global shortcuts.

## Match your hardware

### 5. Build a laptop bar

[laptop.toml](../../examples/configs/laptop.toml) shows charge and volume, uses icons for network and brightness, and puts Bluetooth, microphone and power in the control center. It enables OSD and power profiles, assumes external authentication agents and caps SES volume requests at 85%.

Check the [laptop controls](../modules/power.md) with `ses get battery`, `ses get brightness` and `ses get power-profiles`. These need UPower, a Linux backlight and a power profiles service respectively. Brightness writes require logind and writable mode. If the machine lacks a provider, turn off its module. Set `modules.osd = false` if another program already shows volume changes.

### 6. Build a desktop PC bar

[workstation.toml](../../examples/configs/workstation.toml) keeps network, microphone and audio visible, drops battery, brightness and profiles, and pins Bluetooth and lock. With PulseAudio or a PipeWire Pulse server, run `ses get audio` and `ses get microphone`. Use `ses open microphone` to inspect the [input](../modules/audio.md) safely. Clicking its bar icon toggles mute immediately. Run `ses open control-center` to see the pinned entries. Lock requires a writable session and a separate locker. Keep any existing external monitor brightness tool for DDC/CI.

### 7. Reduce memory use on older hardware

Try [low-memory.toml](../../examples/configs/low-memory.toml). It keeps workspaces, time, audio and battery, skips media art and title tracking, and leaves the launcher, tray, wallpaper and histories off. Remove `"battery"` and set `modules.battery = false` on an AC-only machine. For a smaller layout start with recipe 1.

Compare idle memory after the same warmup at the same resolution and scale, with all panels closed. Inspect `cacheBytes`, per-output `shmBytes` and `services.subscriptions` in `ses stats`. These explain part of the cost. Use [process measurements](../performance/README.md) for total memory. Add back one feature at a time.

### 8. Disable every unwanted module

Start with [clock.toml](../../examples/configs/clock.toml) and enable only what you need. For a clock and volume bar with no hub, change its existing `right` to `["audio"]`, change `audio` to `true` and add `calendar = false` under `[modules]`. Leave `microphone = false`. The volume and microphone controls have separate switches even though they share an audio backend.

Removing a bar entry can move it to the control center. Setting `controlCenter.autoCollect = false` still allows pinned items and CLI panels. Set the relevant `modules` flags to `false` to disable features, including background roles on all outputs. Check with `ses open audio` and `ses get microphone`. The latter should fail with `disabled`. See [module defaults](fields.md) before omitting a flag.

## Text and colors

### 9. Change fonts

Check the actual families returned by `fc-match 'JetBrains Mono'`, `fc-match 'Noto Sans CJK SC'` and `fc-match 'JetBrainsMono Nerd Font'`. Choose installed faces or absolute paths to readable font files. A successful config check alone does not load the fonts.

```toml
[theme]
font = "JetBrains Mono"
cjkFont = "Noto Sans CJK SC"
iconFont = "JetBrainsMono Nerd Font"

[bar]
height = 30
```

Test this file with `ses render hub --config "$trial/ses.toml" --out "$trial/fonts.png"` in the trial directory created above. Check Chinese text and icons in the image. Bar height adjusts space in logical pixels. Font sizes are fixed. Use compositor scaling and the [HiDPI layout](../../examples/configs/hidpi.toml) for larger content. Restart SES after replacing font files at unchanged paths.

### 10. Type Chinese in search

Use [zh-CN.toml](../../examples/configs/zh-CN.toml) with an installed Chinese font. Start Fcitx5 with its Wayland frontend in the session, select a Rime scheme and check `wayland-info | grep zwp_text_input_manager_v3`. The [native launcher](../modules/launcher.md) supports read-only search. The mock launcher skips application indexing and search.

```sh
ses daemon --read-only --config examples/configs/zh-CN.toml
```

Run `ses open launcher` from another terminal, switch to the input method and compose “中文”. Choose a candidate. The committed text should appear in the query even if no app matches. Press Esc to leave. Use a trusted input method because the launcher supplies surrounding text. Credential prompts do not enable this protocol.

### 11. Choose custom colors

Start with [palette.toml](../../examples/configs/palette.toml) or merge a few roles. Remove direct keys such as `theme.accent` if you want values under `theme.palette` to win.

```toml
[theme]
preset = "ses"

[theme.palette]
background = "#0c131c"
surface = "#111c29"
accent = "#83e8ca"
onAccent = "#0c131c"
```

Run `ses theme check --config examples/configs/palette.toml` and `ses theme show --config examples/configs/palette.toml` with your file. Check the resolved colors and inspect a selected item against its text. SES rejects insufficient contrast. See [color roles and presets](../integration/themes.md).

### 12. Match a terminal to SES

For [foot](../../examples/themes/foot.ini.tmpl), export from the same TOML file that SES reads. The following checks a temporary fragment with foot's parser. Use a foot version supporting the template's `[colors-dark]` and `[colors-light]` sections.

```sh
(
  set -eu
  out=$(mktemp -d)
  ses theme export --config examples/configs/palette.toml --template examples/themes/foot.ini.tmpl > "$out/ses.ini"
  foot --check-config --config="$out/ses.ini"
  printf '%s\n' "$out/ses.ini"
)
```

Review the printed file. For the default XDG layout, save it as `~/.config/foot/ses.ini` after backing up any previous fragment. Add `include=~/.config/foot/ses.ini` under `[main]` in `foot.ini`. Open a new terminal and check the selection and cursor. Re-export after palette changes. SES leaves application files untouched. See [other terminal templates](../integration/themes.md) for kitty and Alacritty.

## Desktop services

### 13. Disable clipboard history

Merge this into the active configuration. Remove any redundant `"clipboard"` entries from the bar and control center.

```toml
[modules]
clipboard = false
```

Reload and check `clipboard.listening` is false and `clipboard.count` is zero in `ses stats`. Disabling the module discards SES's in-memory history. Other managers retain their own data. For a temporary pause while enabled, open the panel with `ses open clipboard` and press F2. Entering privacy mode clears the history. F3 clears entries without pausing. [Filters](../modules/clipboard.md) can miss sensitive content.

### 14. Let SES manage notifications

Check `busctl --user --acquired list | grep -F org.freedesktop.Notifications` on the session bus. Plan the handover in a test login. Keep the module off while another server is responsible. In native writable mode SES waits for an occupied name and may acquire it later.

```toml
[modules]
notifications = true

[notifications]
historyLimit = 30
timeoutMs = 4000
quiet = false
popups = true
```

Check `ses get notifications` for `status` equal to `ready`. Run `ses open notifications` after a normal application alert. New messages should appear in local history. Quiet mode suppresses popups and keeps history. Old server history stays with that server. To roll back, disable the module, restore your previous [notification service](../modules/notifications.md) and verify its ownership.

### 15. Use different bars on multiple monitors

Read the exact case-sensitive names from `outputs[].name` in `ses stats`. [displays.toml](../../examples/configs/displays.toml) expands the bar on DP-1 and hides it on HDMI-A-1. This smaller example also excludes the presentation display from OSD.

```toml
[modules]
osd = true

[osd]
output = "all"

[outputs."DP-1"]
height = 32
right = ["network", "audio", "control-center"]

[outputs."HDMI-A-1"]
enable = false

[outputs."HDMI-A-1".osd]
enable = false
```

Unmatched outputs inherit the global layout. [Wallpaper](../modules/display.md) has its own per-output switch. Check `ses open audio --output DP-1` with the real name and inspect `panelOutput`. The bar switch alone still allows panels. Choose output arrangement and scale in the compositor.

## Scripts and recovery

### 16. Open a panel from a script

With `jq` and an enabled audio module, this script opens a panel only when SES reports a usable volume reading. Save as `ses-audio.sh` and run `sh ses-audio.sh` in the daemon's session.

```sh
#!/bin/sh
set -eu
snapshot=$(ses get audio --json)
printf '%s\n' "$snapshot" | jq -e '.status == "ready" and (.volume != null)' >/dev/null
ses open audio
```

Expect a JSON panel reply on success. A failed query or missing output stops the script with a nonzero exit status. Repeated `open` keeps the same panel open. Bind `ses toggle audio` in the compositor for a two-way shortcut. For ongoing updates use `ses subscribe audio --json` and end the client with Ctrl+C. Check state before repeating a timed-out action. See [CLI and IPC](../integration/cli.md).

### 17. Try SES without touching the desktop

Render a PNG in a fresh directory. No daemon, compositor or device access is needed for this preview. It uses sample data and installed fonts.

```sh
(
  set -eu
  out=$(mktemp -d)
  ses check-config --config examples/configs/minimal.toml
  ses render bar --config examples/configs/minimal.toml --out "$out/bar.png"
  printf '%s\n' "$out/bar.png"
)
```

Open the printed path in an image viewer. For live readings, recipe 3 opens a real Wayland panel that temporarily takes keyboard focus. Both `--mock` and `--read-only` still create real layers when used with `daemon`.

### 18. Recover from a failed upgrade

Before upgrading a manually installed, standalone binary with a self-contained user TOML file, save a matching pair in a private directory. Keep the printed path. If you use relative assets, preserve the whole directory layout as well. For managed packages, keep the previous package or generation through the same manager.

```sh
(
  set -eu
  saved=$(mktemp -d "$HOME/ses-rollback.XXXXXXXX")
  cp "$(command -v ses)" "$saved/ses"
  cp "${XDG_CONFIG_HOME:-$HOME/.config}/ses/config.toml" "$saved/config.toml"
  "$saved/ses" check-config --config "$saved/config.toml"
  printf '%s\n' "$saved"
)
```

If the upgraded SES is still running after a failure, stop only that instance. Use the matching client and `ses quit` for a manual instance, or the user service manager for a managed one. Change into the saved directory and run `./ses check-config --config config.toml` before `./ses daemon --read-only --config config.toml` in a test login. Check `./ses stats` from that directory in a second terminal. After the trial, restore the matching executable, configuration and startup entry together.

For [Nix](../integration/nix.md), return to the previous generation or restore the prior input, lock file and settings, then build before deployment. Verify the expected bar or standalone panels, notification owner, locker and shortcuts. If needed, [return to the previous shell](../getting-started/migration.md) while investigating.
