# Developing SES

[简体中文](README.zh-CN.md) · [Manual](../README.md) · [Architecture](architecture.md) · [Contributing](../../CONTRIBUTING.md) · [Release process](../release.md)

For a first contribution, reproduce a specific behavior with a small configuration and an isolated test. Start with the [event flow](architecture.md) if a change crosses the UI, IPC or backend boundary. The steps below use a Linux checkout, Bash, Cargo’s default `target` directory and the repository root as the working directory.

## Build and inspect a change

Use Rust 1.92 or newer, Cargo, a C linker, `pkg-config` and development files for libxkbcommon, libdbus and libpulse. [Linux installation](../getting-started/README.md) covers distribution packages and fonts. Without Nix, install those dependencies and skip the first command below. The build and offline previews need no running compositor.

The [flake](../../flake.nix) provides a basic `nix develop` shell. `nix develop .#test` adds Python with Pillow and dbus-next, headless Sway, nested niri, D-Bus and PulseAudio tools, the test fonts and other integration dependencies. Run the remaining commands **inside** that shell. Build the debug examples even when testing a release daemon. The input and IME fixtures run from `target/debug/examples`.

```sh
nix develop .#test
cargo build --locked --examples --bin ses
cargo build --locked --release --bin ses
target/release/ses --version
target/release/ses check-config --config examples/full.toml
mkdir -p renders
bash scripts/with-test-fonts.sh target/release/ses render network --scale 1.25 --out renders/network.png
bash scripts/with-test-fonts.sh target/release/ses render all --out renders/panels
```

Expect the version on stdout, an `OK` line and images under `renders/`. The [font wrapper](../../scripts/with-test-fonts.sh) checks three file hashes. Outside the test shell you can omit it for an exploratory render and run `cargo test --locked --workspace` with installed fonts. A passing run without the pinned fonts can skip exact pixel comparisons. For those checks point `SES_FONT`, `SES_ICON_FONT` and `SES_CJK_FONT` at matching files or use the pinned test shell. A local override takes precedence over the test shell’s paths.

For interactive Mock work, use a disposable layer-shell session without another SES instance. Run `target/release/ses daemon --mock --fixed-time --config examples/full.toml` in one terminal. In a second terminal on the same display run `target/release/ses toggle hub`, press Esc to return focus, then run `target/release/ses quit`. The automated suites below create their own displays.

## Repository map

| Path | Where to start |
| --- | --- |
| [Cargo.toml](../../Cargo.toml), [src/main.rs](../../src/main.rs), [src/lib.rs](../../src/lib.rs) | The workspace root builds the `ses` CLI and the library exercised by integration tests. |
| [crates/components](../../crates/components/src/lib.rs), [fixtures](../../fixtures/) | `ses-components` defines transport-independent list snapshots, actions, revisions and session cancellation. The Nearby fixture exercises the contract. It does not provide a file-transfer service. |
| [src/config.rs](../../src/config.rs), [src/config](../../src/config/), [examples](../../examples/) | Module registry, TOML parsing, display overrides, colors and example profiles. |
| [src/wayland](../../src/wayland/), [src/ipc.rs](../../src/ipc.rs) | Event loop, output and seat handling, surface buffers, hot reload, compositor data and local control. |
| [src/backend](../../src/backend/), [src/clipboard.rs](../../src/clipboard.rs), [src/launcher.rs](../../src/launcher.rs) | Shared model, native adapters, Mock state, clipboard transfers and application index. |
| [src/layout.rs](../../src/layout.rs), [src/ui](../../src/ui/), [src/render](../../src/render/), [src/preview.rs](../../src/preview.rs) | Logical geometry, views, input targets, CPU drawing and offline scenes. |
| [tests](../../tests/), [scripts](../../scripts/), [benchmarks](../../benchmarks/README.md) | Rust integration tests, isolated sessions, visual checks, documentation validation and process measurements. |
| [nix](../../nix/), [manual](../README.md), [workflow](../../.github/workflows/check.yml) | Packaging and modules, bilingual documentation and continuous integration. |

## Choose a test

A unit test next to the implementation is a good fit for parsing, protocol state or cache eviction. Put behavior visible to library or CLI users in [tests](../../tests/). Run a new regression test on the failing revision, confirm that it catches the intended problem, then apply the fix. Rebuild `target/release/ses` after source changes before passing it to Python or shell scripts.

```sh
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
bash scripts/with-test-fonts.sh cargo test --locked --workspace
bash scripts/with-test-fonts.sh bash scripts/test-native.sh target/release/ses renders/private
```

The [native suite](../../scripts/test-native.sh) uses private displays, buses, synthetic devices and applications. Its second argument is an optional capture directory. It requires the test shell’s MPRIS plugin. Read skipped hardware cases in the output. Avoid testing sleep, network changes, pairing or clipboard replacement against a login session.

- Run `cargo test --locked --lib private_pulse_server -- --ignored` separately for the isolated audio server lifecycle. The other ignored test, `local_icon_coverage`, reads the machine’s installed desktop entries and icons. Run it only when appropriate.
- [test-launcher-service.py](../../scripts/test-launcher-service.py) is an opt-in exception to isolation. `python3 scripts/test-launcher-service.py --binary target/release/ses` uses the login user’s systemd manager (254+) to create short-lived units with synthetic applications. It leaves the installed SES service alone.
- For an IME issue use [test_ime.py](../../scripts/desktop/test_ime.py). A test that only types Unicode characters cannot verify preedit, commit or cancellation.

### Example regression test

To test an output override, append this test to [tests/config_reference.rs](../../tests/config_reference.rs), which already imports `Config`. It reuses [displays.toml](../../examples/configs/displays.toml), checks an explicit height and a disabled bar, then verifies that an unspecified output retains the global bar.

```rust
#[test]
fn output_override_is_local() {
    let source = include_str!("../examples/configs/displays.toml");
    let config = Config::parse(source).unwrap();
    assert_eq!(config.bar_for("DP-1").height, 32);
    assert!(!config.bar_for("HDMI-A-1").enable);
    assert_eq!(config.bar_for("eDP-1"), config.bar);
}
```

## Add a module

Follow `power-profiles` through the [module guide](../modules/power.md) and the implementation.

1. Add an ID, label and capability flags to `modules!` in [config.rs](../../src/config.rs). `panel` exposes the panel name, `opt_in` defaults it off, `observable` enables a topic, `bar_data` requests status data for a configured right-side item and `background` requests a provider without an open view. Power profiles use `panel`, `opt_in` and `observable`.
2. Decide whether a bar slot belongs to the module. Power profiles have none. For a right-side action, review `Module::COLLECT`, `Bar::validate`, [slot fitting](../../src/layout.rs) and [bar drawing](../../src/ui/bar.rs). Define how it behaves on narrow outputs and when excluded from the control center. Keep a disabled module inaccessible even through a pinned or nested action.
3. Wire [panel selection](../../src/ui/menus.rs), [service rows](../../src/ui/services.rs) and [Shell::panel_demand](../../src/ui/interaction.rs). Use the same row geometry for painting, focus and pointer targets. Handle an empty service, keyboard navigation, Escape, scrolling and stale selections.
4. Extend [module tests](../../tests/modules.rs) and [service tests](../../tests/services.rs) for disabled, read-only, Mock and native states. Update the field reference and both language versions of the module guide.

```sh
cargo test --locked --test config_reference
bash scripts/with-test-fonts.sh cargo test --locked --test modules --test interaction --test services
bash scripts/with-test-fonts.sh python3 scripts/devices/test_profiles.py --binary target/release/ses
```

## Connect a system service

1. Check [Provider::of](../../src/backend/model.rs) before adding a provider. Microphone and audio share one. A new provider needs a typed snapshot, `Provider::ALL` entry, state, health, demand and redacted diagnostics. Map each supported [Command](../../src/backend/mod.rs) to its provider and implement [Mock](../../src/backend/mock.rs) behavior.
2. Register the snapshot, settings and update handling in [native/mod.rs](../../src/backend/native/mod.rs). In [supervisor.rs](../../src/backend/native/supervisor.rs), add the worker dispatch and choose an appropriate `Source`. For a D-Bus service, the `remote!` macro uses `Some(name)` for system-bus owners and `None` for session-bus adapters. Follow [profiles.rs](../../src/backend/native/profiles.rs) for signal registration and owner changes. Subscribe before the first read. Bound data and requests. Recheck ownership and revision before a write, then read back the result.
3. Add a synthetic peer under [scripts/devices](../../scripts/devices/). [test_profiles.py](../../scripts/devices/test_profiles.py) covers service arrival, owner replacement, delayed replies, denied writes, read-only operation and releasing the last consumer. Verify that an old request cannot affect a replacement object. Check that diagnostics exclude private fixture data.

For a **compositor** data source, implement [Compositor](../../src/backend/compositor.rs) behind [Feed](../../src/wayland/desktop.rs). Bind globals only when needed. Exercise missing protocols, reconnects, late names, unplugging, focus loss and delayed clicks in [test_desktop.py](../../scripts/desktop/test_desktop.py). Leave global key bindings and window placement to the compositor.

## Add a configuration field

Use `bar.height` and `outputs.<name>.height` as a paired example. The global `Bar` has a default. `Output` uses `Option` so omission inherits the global value. `Config::bar_for` applies the override and `Bar::validate` checks the merged result. For a new key, define the Serde spelling, default, type, limits and runtime effect. Cover omitted, invalid, boundary and reload cases. Keep parser errors free of user-supplied values.

Update [expanded defaults](../../examples/configs/defaults.toml) where applicable and the bilingual notes, sample and any limits in [config-reference.py](../../scripts/config-reference.py). Extend the extractor for new declaration patterns. Regenerate the [field reference](../configuration/fields.md), then check both the compiled Serde fields and the real CLI.

```sh
cargo build --locked --release --bin ses
python3 scripts/config-reference.py --write
cargo test --locked --test config_reference
python3 scripts/config-reference.py --binary target/release/ses
```

## Add a CLI command

Update argument parsing and help in [main.rs](../../src/main.rs). For an offline command, test success without a display, conflicting flags, exit status and separation of stdout from errors. For a live command, choose an existing protocol from [the IPC guide](../integration/cli.md).

- For one-shot control, update `Op`, `Request::validate` and dispatch in [App::control](../../src/wayland/mod.rs). Preserve request IDs, version checks and timeouts.
- For observations, update the module’s `observable` flag, [query handling](../../src/ipc/observe.rs) and [server snapshot](../../src/wayland/observe.rs). For a fixed hardware key, extend [Shortcut](../../src/backend/shortcut.rs). Never retry a write on reconnect.

Check a missing daemon, invalid arguments, disabled modules, read-only refusal, successful round trips and client disconnects. Update both CLI guides.

```sh
bash scripts/with-test-fonts.sh cargo test --locked --test cli
bash scripts/with-test-fonts.sh python3 scripts/desktop/test_observe.py --binary target/release/ses
bash scripts/with-test-fonts.sh python3 scripts/desktop/test_keys.py --binary target/release/ses
```

## Add a theme preset

Add the ID and every palette role in [presets.rs](../../src/config/theme/presets.rs). Keep `ses` first and update the ordered assertions in [themes.rs](../../tests/themes.rs). Check contrast for normal, disabled, focused and hovered controls. Record upstream sources and permissions in the [notices](../../src/config/theme/NOTICES.txt), [theme guide](../integration/themes.md) and [palette generator](../../scripts/check-palettes.py). Verify that geometry and actions stay unchanged.

```sh
cargo build --locked --release --bin ses
cargo test --locked --test themes --test theme_cli
bash scripts/with-test-fonts.sh bash scripts/theme-gallery.sh target/release/ses renders/themes
nix develop .#theme-test -c python3 scripts/test-theme-apps.py --binary target/release/ses
```

Review the generated images. Copy only the approved preset previews into [assets/screenshots/themes](../../assets/screenshots/themes/), then regenerate and check the [palette reference](../integration/palettes.md). The optional `theme-test` shell exercises six external parsers without installing the generated fragments.

```sh
python3 scripts/check-palettes.py --binary target/release/ses --write
python3 scripts/check-palettes.py --binary target/release/ses
```

## Review and update visual baselines

Preserve the default 26 logical pixel bar, 32 pixel workspace targets, square corners and opaque surfaces. The hub uses two adjacent 360 pixel columns when space permits. Review focus, selection and hit targets together at integer and fractional scales. Check mixed scripts, truncated labels, missing icons, narrow outputs, overflow and scrolling.

Use a **new** candidate directory outside the checkout. The command retains candidates and stops at the first failed check. An expected difference still needs review.

```sh
bash scripts/with-test-fonts.sh bash scripts/check-visual.sh target/release/ses ../ses-candidates
```

1. Compare `offline/panels`, `offline/variants` and `offline/review` to the matching directories in [tests/fixtures/screenshots](../../tests/fixtures/screenshots/). Compare `wayland` to the Sway and niri fixtures there. The script also pins Fontconfig for the foot terminal visible in the niri title capture.
2. Inspect the reported region at native scale. Identify the changed state or geometry and check the same interaction with keyboard and pointer input. Store presentation images in [the gallery](../gallery.md) separately from regression fixtures.
3. Copy only the reviewed PNGs into the corresponding directories. [review.py](../../scripts/review.py) compares live and offline pixels and checks geometry against [geometry.csv](../../tests/fixtures/screenshots/geometry.csv). Preserve the independent `ref_` measurements. If a geometry change is intentional, review the generated `ses_` columns and the assertions before accepting it. With the original design exports available locally, `--reference DIR` remeasures them.
4. To inspect candidate measurements independently of the saved PNGs, run `python3 scripts/review.py --rendered ../ses-candidates/offline/review --panels ../ses-candidates/offline/panels --native ../ses-candidates/wayland`. Check that it completes before using its CSV output.
5. Rerun both checks without a candidate path. Include before and after images and explain each change in the pull request. Do not commit a full candidate directory, local font configuration or personal desktop captures.

```sh
bash scripts/with-test-fonts.sh cargo test --locked --test render
bash scripts/with-test-fonts.sh bash scripts/check-visual.sh target/release/ses
```

## Check performance

Use the [measurement procedure](../performance/README.md) with saved release binaries and one harness. Verify idle costs and interaction separately. Compare delivered input, frame and scene builds, damage, cache pressure and post-close resources alongside CPU, PSS and RSS. Repeat both sides under equal conditions and report regressions, including overlapping ranges and skipped cases. A short smoke run only verifies the harness.

## Package and release

[flake.nix](../../flake.nix) reads the workspace version and builds with `Cargo.lock`. Review the source fileset when adding a compile-time fixture or `include_str!`. [common.nix](../../nix/common.nix) generates TOML for [NixOS](../../nix/nixos.nix) and [Home Manager](../../nix/home-manager.nix). It runs the native checker when the build platform can execute the target. Cross builds can skip that step.

Run the following in the test shell with an unused `result` link name. [Module checks](../../nix/check.nix) include NixOS and a minimal Home Manager interface. [Consumer checks](../../scripts/check-nix-examples.py) evaluate real Home Manager and NixOS examples in temporary directories and validate evaluated settings with SES. They may fetch inputs. No system activation is required. [check-package.py](../../scripts/check-package.py) also needs Fontconfig to resolve installed fonts.

```sh
nix build --no-write-lock-file
nix flake check --no-write-lock-file
python3 scripts/check-nix-examples.py --binary target/release/ses
python3 scripts/check-package.py ./result
bash scripts/ci.sh ./result/bin/ses
```

Use [the Wiki workflow](../wiki.md) and Python 3.11 or newer to check the pages and generate a fresh sibling directory. The build below produces GitHub links. Add `--local` to the build command for a browsable local preview starting at `../ses-wiki/Home.md`. Keep edits in `manual/`, including matching English and Simplified Chinese examples. For dependency changes, review the [inventory](dependencies.md), [provenance](provenance.md) and [third-party notices](../../THIRD_PARTY_NOTICES.md). SES’s own source and documentation use [GPL-3.0-or-later](../../LICENSE).

```sh
cargo fetch --locked
python3 scripts/dependencies.py | diff -u manual/development/dependencies.md -
python3 scripts/check-docs.py
python3 scripts/config-reference.py --binary target/release/ses
python3 scripts/check-palettes.py --binary target/release/ses
python3 scripts/wiki.py check
python3 scripts/wiki.py build --out ../ses-wiki
```

For a pull request, describe the reproducer, changed behavior, disabled path, tests, limitations and rollback. Keep commits focused. Remove usernames, local paths, device addresses, credentials, notifications and clipboard contents from evidence. Follow [CONTRIBUTING.md](../../CONTRIBUTING.md).

For a release such as **v0.1.0**, align the workspace version, lockfile, CLI output, Nix examples and [changelog](../../CHANGELOG.md). Verify the candidate in a clean checkout, review CI on the merged default branch, sync the Wiki and tag the verified commit. Check the release links and rebuild the published source archive. Both workspace packages set `publish = false`. See [release and maintenance](../release.md) for compatibility and upgrade guidance.
