# Changelog

[简体中文](CHANGELOG.zh-CN.md) · [Release policy](manual/release.md) · [Manual](manual/README.md) · [Source](README.md)

All notable user-visible changes to Serial Experiments Shell (SES) are documented here. SES follows Semantic Versioning; see the [release policy](manual/release.md) for `0.x` compatibility expectations.

## [0.1.0] - 2026-12-23

First public source release of Serial Experiments Shell.

### Added

- **Modular Wayland bar and panels**: Single foreground Rust process using a CPU renderer for a configurable top bar, hub (clock, calendar, media, notifications), control center, application launcher, audio/microphone, brightness/battery/power profiles, Wi-Fi, Bluetooth, session power menu, system tray, OSD overlays and wallpaper layers.
- **Declarative TOML configuration and live reload**: 108 documented configuration paths covering bar slots, per-output overrides, module switches, read-only guard, privacy filters and theme settings, plus 14 runnable example profiles and automatic config reload.
- **CLI and local IPC**: `ses daemon`, `ses open`/`close`/`toggle`, `ses reload`, `ses quit`, `ses stats`, `ses get`/`subscribe`, hardware-key `ses key` actions, offline `ses check-config`, `ses render` previews, `ses theme` inspection/export and `ses --version`.
- **Compositor support**: Generic Wayland protocols (`wlr-layer-shell`, `ext-workspace`, foreign toplevel, `wlr-data-control`) plus an optional niri IPC adapter with automatic fallback and late output name / monitor hotplug handling.
- **Color palettes and external export**: Ten built-in presets (`ses`, Material 3, four Catppuccin flavors, four Tokyo Night variants), contrast validation, semantic role overrides and JSON/CSS/template export (`ses theme export`, `ses theme licenses`).
- **Nix flake and modules**: Reproducible Nix package, NixOS and Home Manager modules (`programs.ses`), theme export helper (`lib.exportTheme`) and six evaluated consumer flake examples under `examples/nix/`.
- **Licensing and documentation**: Unified **GPL-3.0-or-later** license across source, documentation and Nix metadata, third-party notices, bilingual English and Simplified Chinese manual under `manual/`, and a single-source GitHub Wiki generator with safety checks.

### Reliability and efficiency improvements included in 0.1.0

- On-demand service lifecycle: disabled modules stay idle and subscriptions tear down when the last consumer leaves.
- Application launcher under systemd user services starts independent transient units (systemd 254+) with D-Bus activation preserved.
- Shaped text measurement across search, input-method cursor positioning, tooltips and notification wrapping; private text excluded from the shared label cache.
- Pointer movement within the same control reuses hit targets; unchanged wallpaper scenes skip redraws; text, glyph and application icon caches are bounded with batch eviction.
- Service recovery across repeated clock/timer cancellations, distinct Bluetooth discovery vs confirmed connection state, explicit reload pickup of overwritten wallpaper files and compact notification layout when only a body is provided.
- Opt-in defaults for notifications, clipboard history, tray, OSD, wallpaper and power profiles; clipboard sensitive-content filtering and in-memory-only storage.

### Known limitations

- Most interface labels are in Simplified Chinese.
- Automated testing covers headless Sway, nested niri and synthetic services on x86-64 Linux; Hyprland, River, AArch64 hardware, physical suspend/resume cycles, broad wireless/Bluetooth hardware interoperability and long-term desktop replacement remain unverified.
- External monitor brightness via DDC/CI is not supported.
- External screen lockers and authentication agents remain the user's responsibility.
