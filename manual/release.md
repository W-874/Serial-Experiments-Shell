# Releases, compatibility and upgrades

[简体中文](release.zh-CN.md) · [Manual](README.md) · [Changelog](../CHANGELOG.md) · [Provenance](development/provenance.md)

This page describes how SES versions releases, what compatibility guarantees apply during `0.x`, how to upgrade or roll back safely, and what is included in a release archive.

## Versioning policy

SES uses Semantic Versioning (`MAJOR.MINOR.PATCH`), tagged as `vMAJOR.MINOR.PATCH` (for example `v0.1.0`).

- **Patch releases (`0.1.x`)**: Bug fixes, reliability improvements, documentation updates and safe dependency updates. Existing valid TOML configurations, Nix module options, CLI subcommands and IPC v1 messages remain compatible.
- **Minor releases (`0.x.0`)**: New modules, compositor protocol improvements, theme presets or configuration options. While the major version is `0`, a minor release may adjust defaults or remove previously deprecated fields; every breaking change is called out in [the changelog](../CHANGELOG.md) with migration steps.
- **Major release (`1.0.0`)**: Planned only after sustained real-hardware daily use confirms the configuration schema, CLI/IPC surface and service lifecycle.

## Release distribution

Official releases publish **source archives** (Git tags and GitHub Release tarballs) and **Nix flake references** (`github:W-874/Serial-Experiments-Shell/v0.1.0`).

- Workspace crates keep `publish = false` in [Cargo.toml](../Cargo.toml); SES is not published to crates.io.
- No prebuilt local binaries, vendored crates, system libraries, fonts or icon themes are attached to `v0.1.0`.
- Verify a downloaded release archive locally before deploying it:

```sh
cargo build --release --locked
./target/release/ses --version
./target/release/ses check-config --config examples/standalone.toml
```

On Nix, evaluate or build a pinned release tag directly:

```sh
nix build github:W-874/Serial-Experiments-Shell/v0.1.0
./result/bin/ses --version
```

## Compatibility and deprecation policy

| Interface | `0.1.x` expectation | Deprecation practice |
|---|---|---|
| TOML configuration | Valid configs keep parsing; unknown keys are rejected strictly. | Deprecated keys (such as flat `[theme]` colors superseded by `[theme.palette]`) stay documented and accepted across at least one minor cycle before removal. |
| NixOS & Home Manager modules | `programs.ses` options and generated TOML stay compatible within `0.1.x`. | Option renames or removals are announced in the changelog with before/after examples. |
| CLI & local IPC (`v1`) | Documented subcommands, flags and JSON v1 fields stay backwards-compatible; additive fields may appear. | Protocol changes bump the versioned socket/schema rather than silently breaking clients. |
| Theme export (`v1`) | JSON `v: 1` role names and template variables stay stable in `0.1.x`. | New roles or formats are additive; breaking changes require a new export schema version. |

## Upgrading and rolling back

### Source checkout

1. Record your current version (`ses --version`), binary path (`command -v ses`), startup command and configuration file path.
2. Back up your TOML configuration and any local wallpaper or cover files outside the checkout.
3. Read [the changelog](../CHANGELOG.md) for the target version.
4. Fetch and check out the target tag (or keep the previous build directory alongside the new one), build with `cargo build --release --locked`, and validate your config before restarting:

```sh
./target/release/ses --version
./target/release/ses check-config --config ~/.config/ses/config.toml
```

5. Restart the daemon with `ses quit` followed by your normal startup command.
6. **Rollback**: Stop the new daemon (`ses quit`), restore the previous binary or Git tag build, restore your backed-up TOML if you edited it, and restart.

### NixOS and Home Manager

1. Update the `ses` flake input tag (for example `github:W-874/Serial-Experiments-Shell/v0.1.0`) and run `nix flake update ses`.
2. Build and test the configuration (`nixos-rebuild build` or `home-manager build`) before switching. The module automatically runs `ses check-config` on the generated TOML when the build host can execute the target binary.
3. **Rollback**: Switch back to the previous NixOS or Home Manager generation, or revert `flake.nix` and `flake.lock` and rebuild.

## Known issues in v0.1.0

- **UI language**: Most panel and indicator labels are in Simplified Chinese.
- **Unverified hardware and compositors**: Automated tests cover headless Sway, nested niri and simulated services on x86-64 Linux. Physical suspend/resume cycles, diverse Bluetooth and Wi-Fi adapters, AArch64 hardware, Hyprland, River and prolonged daily replacement of an existing desktop shell still need real-world validation.
- **External displays**: DDC/CI brightness control for external monitors is not implemented.
- **Session security components**: SES does not provide a screen locker or polkit/secret authentication agent; keep existing trusted tools.

## Future direction

The items below reflect current areas of interest rather than scheduled commitments or release dates:

- Live validation across physical suspend/resume, multiple laptops/desktops and long-running daily sessions.
- Broader compositor testing as Wayland workspace and toplevel protocols mature across compositors.
- Additional documentation, localization options and incremental reliability or efficiency refinements guided by real measurements.

## Licensing and third-party notices

SES's own source code and documentation are distributed under [GPL-3.0-or-later](../LICENSE). Third-party palette definitions, icon glyphs, test fonts and design references retain their own licenses and attributions, documented in [THIRD_PARTY_NOTICES.md](../THIRD_PARTY_NOTICES.md) and [source and asset provenance](development/provenance.md). Run `ses theme licenses` to inspect palette notices embedded in the binary.

## Release process summary

Maintainers cut a release from a clean checkout by:

1. Aligning the workspace version in `Cargo.toml`, `Cargo.lock`, consumer Nix flake URLs (`examples/nix/`), `CHANGELOG.md` and `CHANGELOG.zh-CN.md`.
2. Running the full Rust, documentation, palette, Wiki, native Sway/niri visual, theme-app and Nix verification suite from a fresh clone.
3. Merging the release branch into `main` with a standard merge commit and confirming GitHub Actions passes on `main`.
4. Syncing the [GitHub Wiki](wiki.md) from verified `main`, tagging an annotated `vX.Y.Z` release on the verified `main` commit and publishing the bilingual GitHub Release.
5. Downloading the published source tarball into a clean directory, rebuilding from scratch and verifying `ses --version`, `ses check-config` and published Nix consumer flakes.
