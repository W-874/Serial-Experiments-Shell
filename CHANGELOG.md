# Changelog

## Unreleased

- Run a configurable Wayland bar, panels on demand or a desktop with optional background services. Use TOML, NixOS or Home Manager.
- Open panels, observe selected state and trigger hardware-key actions through the local CLI. Try read-only or simulated sessions first.
- Choose niri IPC or generic Wayland protocols. Late output names and monitor removal now update workspace and window associations.
- Choose from ten palettes, reload colors and export static fragments for other applications. Explicit reload also picks up overwritten wallpaper files.
- Notifications and power profiles require explicit enablement. The notification popup uses its first content row when only the body is supplied.
- Launcher applications started under a systemd user service use independent transient units. Direct launches in this mode need systemd 254 or newer. Existing D-Bus activation remains available.
- Search, input method positioning, tooltips and notification wrapping use shaped text. Private text stays out of the shared label cache.
- Service recovery handles repeated clock cancellations. Bluetooth distinguishes pending service discovery from a confirmed connection.
- Moving within a control reuses its hit targets. The renderer skips unchanged wallpaper scenes and evicts older text, glyph and application icon entries in batches.
