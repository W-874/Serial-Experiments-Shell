# Serial Experiments Shell

[简体中文](README.zh-CN.md) · [Source](../README.md) · [v0.1.0](../CHANGELOG.md) · [Screenshots](gallery.md)

SES is a modular Wayland bar and desktop shell for Linux. You decide which panels and services to run. Your compositor manages windows, monitor placement and shortcuts.

**New to SES?** [Check your desktop](overview.md), [install SES](getting-started/README.md), then [try it in two terminals](getting-started/tutorial.md). You can render a preview before starting anything on your display.

## Choose a setup

| I want to… | Start here |
|---|---|
| Keep my shell and call one panel | [Read-only trial](getting-started/tutorial.md) · [Bindings](integration/compositors.md) |
| Replace Waybar or move from DMS | [Migration and recovery](getting-started/migration.md) · [Recipes](configuration/cookbook.md) |
| Configure a daily desktop | [Modules](modules/README.md) · [Privacy and ownership](security.md) · [Appearance](integration/themes.md) |
| Manage one or more hosts with Nix | [NixOS and Home Manager](integration/nix.md) |
| Diagnose a missing control or a failed reload | [Troubleshooting](getting-started/troubleshooting.md) · [CLI and IPC](integration/cli.md) |

## Reference

- [TOML configuration](configuration/README.md) · [All 108 fields](configuration/fields.md) · [Ten palettes](integration/palettes.md)
- [Performance and measurement](performance/README.md) · [Architecture](development/architecture.md) · [Build and test](development/README.md)
- [Contributing](../CONTRIBUTING.md) · [Maintain the Wiki](wiki.md) · [Releases and upgrades](release.md) · [Licensing and credits](development/provenance.md)

The online manual follows `main`. For an exact match, open `manual/README.md` in the same checkout as your executable.
