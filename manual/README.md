# Serial Experiments Shell

[简体中文](README.zh-CN.md) · [Install](getting-started/README.md) · [Quick start](getting-started/tutorial.md) · [Configuration](configuration/README.md) · [All fields](configuration/fields.md)

[Lock and login](integration/authentication.md)

SES is a modular Wayland desktop shell. The bar shows your workspaces, active window and system controls. Click the clock for the calendar and media controls, or open a panel from a compositor shortcut. You can keep the panels even if you use another bar.

![The default bar and calendar on Sway](../assets/screenshots/live-calendar.png)

[Gallery](gallery.md) · [Themes](integration/palettes.md) · [Supported desktops and common questions](overview.md)

## Try it

[Install SES](getting-started/README.md), then run `ses daemon` from a terminal in niri, Sway or another Wayland session with layer-shell. Click the clock. Press Esc to close the panel.

With Nix flakes you can try this development branch directly.

```sh
nix run github:W-874/Serial-Experiments-Shell/feat/m6-3-desktop-usability -- daemon
```

The [quick start](getting-started/tutorial.md) covers the first configuration change and how to quit. If you already have a shell, see [keeping Waybar, DMS or Noctalia](getting-started/migration.md).

## Set up your desktop

- **Layout** — [Edit config.toml](configuration/README.md), [arrange the bar](modules/bar.md), [choose panels](modules/panels.md) and [configure multiple monitors](modules/display.md).
- **Daily use** — [Browse features](modules/README.md), [set up autostart](getting-started/autostart.md), [add shortcuts](integration/compositors.md) or [use NixOS and Home Manager](integration/nix.md).
- **Customization** — [Ready-to-use configurations](configuration/cookbook.md), [fonts and colors](integration/themes.md), [TOML reference](configuration/fields.md).
- **Automation** — [Command line](integration/cli.md), [IPC and scripts](integration/ipc.md), [environment variables](integration/environment.md).

## Help and project information

[Fix a problem](getting-started/troubleshooting.md) · [Privacy](security.md) · [Glossary](glossary.md) · [Development](development/README.md) · [Changelog](../CHANGELOG.md) · [License and credits](development/provenance.md)

This manual follows the current source tree. The [v0.1.0 manual](https://github.com/W-874/Serial-Experiments-Shell/tree/v0.1.0/manual) documents the tagged release.
