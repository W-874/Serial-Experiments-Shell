# What is SES?

[简体中文](overview.zh-CN.md) · [Manual](README.md) · [Installation](getting-started/README.md) · [Gallery](gallery.md) · [Glossary](glossary.md)

Serial Experiments Shell is a Wayland desktop shell written in Rust. A single `ses daemon` process draws a top bar and panels across your monitors. Choose a layout in TOML, or generate one with [Nix](integration/nix.md).

If you use [a clock and calendar](../examples/configs/clock.toml), the only button you see is the time. A [laptop layout](../examples/configs/laptop.toml) adds battery and brightness controls. You can also [keep your current bar](getting-started/migration.md) and bind a key to `ses toggle launcher`.

## Common questions

### Which compositor do I need?

SES runs as a client of a Wayland compositor with layer-shell support. The most extensively exercised setups are Sway and niri on x86-64 Linux. Your compositor still arranges windows, assigns workspaces, configures monitors and handles global shortcuts. [Protocol support](integration/compositors.md) determines which workspace and title features appear.

You can use SES without NixOS or a systemd user service. The [session menu](modules/session.md), brightness changes and some application launch methods have additional requirements. Keep a working lock screen and authentication agents.

### Can I use the panels without a bar?

Yes. Set `enable = false` under `[bar]`. Start SES and run `ses toggle audio` or `ses toggle hub`. To remove a feature entirely, use its [module switch](configuration/README.md). New installations leave notifications, the tray, clipboard history, wallpaper, on-screen indicators and power profiles off.

### Can I move my Waybar or Quickshell configuration over?

You can recreate the layout in TOML and keep your compositor shortcuts. SES provides a [set of modules](modules/README.md) with fixed interactions. It does not load Waybar JSONC, CSS widgets or QML components. Keep external tools for custom menus or scripts.

### How can I try it without changing device settings?

Start `ses daemon --read-only`. The bar still shows live readings. You can browse panels and search applications. Device writes, app launches, workspace switching and session actions are blocked. The [panels-only example](getting-started/tutorial.md#keep-waybar) also keeps the bar out of the way.

### Why is the sun gray on my desktop PC?

The brightness control has no reading, often because there is no kernel backlight. [External monitor brightness](modules/power.md) over DDC/CI is unsupported. To remove the button, set `brightness = false` under `[modules]` or use the [workstation layout](../examples/configs/workstation.toml). A confirmed absence of a battery hides its indicator automatically.

### Can I start two copies?

One process handles all monitors on a Wayland display. A second display can have its own instance, but both may share a session bus, notification server, tray and launcher history. See [startup](getting-started/autostart.md) for multi-session setups.

### What about resource use?

SES draws on the CPU and waits for events. The clock wakes on the minute. A visible player can update every second. Large wallpapers and more outputs need more memory. Start with the [low-memory example](../examples/configs/low-memory.toml) if that matters on your machine.

### What does SES store or send?

SES has no telemetry or automatic update check. It can remember [launched applications](modules/launcher.md) on disk. Clipboard and notification history live in memory when enabled. A configured audio server can be remote, and applications you launch may use the network. See [privacy](security.md) for details.
