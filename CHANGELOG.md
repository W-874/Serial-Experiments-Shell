# Changelog

[简体中文](CHANGELOG.zh-CN.md) · [Release policy](manual/release.md) · [Manual](manual/README.md)

## Unreleased

Seven [Nix presets](manual/integration/nix.md) now work directly in Home Manager. Export any of them as TOML, JSON or Nix with `ses config defaults`. New files use `version = 2`. Empty layout lists stay empty. SES flags session settings that cannot vary by monitor.

The bar adapts to missing batteries, backlights and Bluetooth adapters. Power profiles work separately from battery status. Network icons follow the primary link. The tray shortcut lists applications, the clipboard back arrow returns to the control center, and small trackpad motions accumulate before changing a level. Choose automatic playback selection again, clear launcher history or start the calendar on Sunday.

Change backgrounds with `ses wallpaper set` and check what each screen displays with `ses wallpaper get --json`. The `daily` preset supports this without a rebuild. Home Manager can install SES without taking over a file. Clipboard history and open searches survive unrelated edits.

Click notification text to run the original action or open the matching app. Use the arrow beside the time to expand the message separately. Panels leave clicks on other displays alone. Search fields support selection and clipboard editing. The tray accepts high-resolution icons. Volume above the limit steps down gradually.

The [quick start](manual/getting-started/tutorial.md) now begins with a real desktop session. New guides cover autostart, Nix image paths, keyboard shortcuts and scripting. The handbook also includes new desktop screenshots, a glossary and a symptom-based troubleshooting guide.

The default command help focuses on daily use. [Development options](manual/development/testing.md) remain available explicitly. Missing battery, audio, microphone, backlight, window title and playback information no longer produces placeholder readings in the affected views. Real zero readings remain visible.

## [0.1.0] - 2026-12-23

The first public source release includes a Wayland bar, independent panels and a CPU renderer in one Rust process. It supports layer-shell, ext-workspace, foreign toplevel and data-control protocols, plus niri IPC with automatic selection, late output names and hotplug.

### Desktop features

The clock opens calendar, media and notifications. The control center brings together sound, microphone, brightness, battery, power profiles, networking, Bluetooth and session actions. Other modules include the application launcher, tray, clipboard, wallpaper and on-screen indicators. Notifications, clipboard history, tray, OSD, wallpaper and power profiles start disabled. Clipboard history uses memory and includes sensitive-content filters.

### Configuration and integration

The release documents 108 TOML paths and 14 example profiles, including per-monitor layouts and live reload. Local commands and IPC cover panel control, readings, subscriptions, hardware keys, diagnostics and shutdown of SES. Tools also check configurations, preview panels and export themes to JSON, CSS or templates. Ten palettes cover SES, Material 3, four Catppuccin flavors and four Tokyo Night variants with contrast checks and color overrides.

The Nix flake supplies packages, NixOS and Home Manager modules, `lib.exportTheme` and six example flakes. The English and Simplified Chinese manual also supplies the GitHub Wiki. Source and documentation use [GPL-3.0-or-later](LICENSE) with [third-party notices](THIRD_PARTY_NOTICES.md).

### Reliability and resource use

Services release subscriptions when unused. Applications launched by the user service can run independently with systemd 254 or newer. D-Bus activation remains available. Text shaping covers search, IME cursor positions, tooltips and notification wrapping. Private labels bypass the shared cache. Text, glyph and icon caches have limits and evict entries in batches.

Pointer motion reuses click targets within a control. Unchanged backgrounds skip repainting. Explicit reload picks up replaced images. Other fixes cover repeated timer cancellations, Bluetooth discovery versus connection, and compact notifications without a summary.

### Limitations

Most interface text is in Simplified Chinese. External monitor brightness over DDC/CI is unavailable. Use external lockers and authentication agents. Tests on x86-64 with headless Sway and nested niri leave Hyprland, River, AArch64 hardware, physical sleep cycles, varied wireless devices and extended daily use unverified.
