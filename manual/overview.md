# What is SES?

[简体中文](overview.zh-CN.md) · [Home](README.md) · [Installation](getting-started/README.md) · [Gallery](gallery.md)

Serial Experiments Shell (SES) is a Wayland client written in Rust. It draws a top bar, panels and optional desktop layers. A single foreground process can show a clock or run a launcher, media controls, tray, notifications, wallpaper and clipboard history. Most interface labels are in Simplified Chinese. Both manuals use the exact English names accepted by TOML and the CLI.

## Choose what runs

| Starting point | Result | What to check |
|---|---|---|
| [Clock](../examples/configs/clock.toml) | Time on the bar, calendar on click | A second bar may reserve more space. |
| [Standalone](../examples/standalone.toml) with `--read-only` | On-demand panels, no bar | Keep existing desktop services. Panels request keyboard focus. |
| [Workstation](../examples/configs/workstation.toml) or [laptop](../examples/configs/laptop.toml) | Device controls suited to the machine | Check which hardware and services report state. |
| [Daily shell](../examples/daily.toml) | Bar and background roles, including clipboard history | Read the [migration checklist](getting-started/migration.md) before allowing it to handle personal data or own services. |

Edit a TOML file or generate one with [Nix](integration/nix.md). A layout chooses visible items. A module switch determines whether a feature is available. For example, removing audio from the bar keeps the panel callable. Setting `modules.audio = false` disables it. Notifications, clipboard history, tray, OSD, wallpaper and power profiles are off by default.

SES waits for protocol events, input and deadlines. The clock schedules a minute boundary. A playing track can need more frequent updates. Service subscriptions depend on enabled modules and their consumers. For a low-memory machine, start with the clock, add one control at a time and [measure the same workload](performance/README.md). Large wallpapers and additional outputs need more buffers.

## What the desktop provides

- A **compositor** places windows, handles workspaces, drives displays and owns global shortcuts. Bind `ses toggle launcher` there. SES can request a workspace change when the compositor exposes that operation. Configure monitor layout and input devices in the compositor.
- For a live bar, use a **Linux Wayland session** with a usable output, shared memory and layer-shell. The renderer draws on the CPU. SES has no vendor-specific GPU requirement. The compositor can have its own requirements. X11 alone cannot host the daemon.
- Install fonts with the glyphs you want, including CJK and icons. See [build and runtime requirements](getting-started/README.md). A clock does not need an audio server. An audio slider needs PulseAudio or a compatible server. Wi-Fi and Bluetooth depend on NetworkManager and BlueZ. See [module requirements](modules/README.md).
- Start `ses daemon` from a terminal or compositor without a systemd user service. The optional managed service, logind controls and some launcher paths have [additional requirements](modules/launcher.md). Keep your external screen locker and authentication agents. NixOS is optional.

## Questions before a trial

**What has been tested?** Tests exercise virtual outputs on headless Sway and nested niri, including keyboard focus, IPC and selected protocols. Nix builds run on x86-64 Linux. Check the [protocol matrix](integration/compositors.md) for limits. AArch64 hardware, River, Hyprland, physical suspend and long-running desktop replacement still need validation.

**How do I try it safely?** `ses render hub` writes a PNG with simulated data. `--mock` uses simulated devices in a real Wayland session. Native mode reads desktop services and can make changes. `--read-only` blocks many actions, but sensitive information can still be visible. Use the [step-by-step trial](getting-started/tutorial.md) before configuring autostart.

**Why is a gray sun visible on a desktop PC?** With no usable kernel backlight, the default bar can show an inactive brightness icon without a percentage. SES has no DDC/CI support. Use the workstation example or set `brightness = false` in `[modules]`. A confirmed absence of a battery hides its indicator. See [power and brightness](modules/power.md).

**Can I run two instances?** Use one daemon per Wayland display. The panel commands address the daemon on the client's display. Check `ses stats` before starting one. Notification and tray ownership can extend across displays sharing a session bus. See [troubleshooting](getting-started/troubleshooting.md).

**Does SES phone home?** There is no telemetry or built-in update check. A configured sound server can be remote, and launched programs have their own behavior. Review the [data and privacy guide](security.md) before sharing diagnostics.

## Glossary

| Term | Meaning in SES |
|---|---|
| Output | One display advertised by the compositor. Use its name from `ses stats`. |
| Layer surface | A surface assigned to a desktop layer, such as a bar above normal windows. |
| Hub | The clock panel with calendar, media and notifications when available. |
| Control center | A separate panel for device controls, shortcuts and collected items. |
| OSD | On-screen display, a brief overlay for changes such as volume. |
| Module | A configurable feature. Some modules have no visible bar entry. |
| Backend | The part that translates between SES state and native services or simulated devices. |
| IPC and topic | Local communication between processes and a named state feed, such as `audio`. |
