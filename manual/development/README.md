# Building and extending SES

[简体中文](README.zh-CN.md) · [Manual](../README.md) · [Architecture](architecture.md) · [Testing and Mock](testing.md) · [Contributing](../../CONTRIBUTING.md)

[Authentication boundaries](authentication.md) · Install PAM headers for workspace tests.

## Build from a checkout

Use Bash at the root of a Linux checkout. The [flake](../../flake.nix) provides `nix develop` for everyday work. Its `test` shell also supplies Python with Pillow and dbus-next, headless Sway, nested niri, D-Bus and PulseAudio tools, and reference fonts. Run the rest of the commands inside that shell. Without Nix, skip the first line and install Rust 1.92 or later, Cargo, a C linker, pkg-config and [development files](../getting-started/README.md) for libxkbcommon, libdbus and libpulse.

```sh
nix develop .#test
cargo build --locked --examples --bin ses
cargo build --locked --release --bin ses
target/release/ses --version
target/release/ses check-config --config examples/full.toml
```

These commands use Cargo’s default `target` path. Input and IME tests need the debug examples even with a release daemon. No running compositor is needed to build or [render a preview](testing.md). For a desktop issue, start with the smallest configuration that reproduces it.

## Where to start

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

## Add a setting

Trace `bar.height` through [Config](../../src/config.rs). `Bar` owns the default. An optional value in `Output` lets a monitor inherit it. `Config::bar_for` merges the values before `Bar::validate` checks them. For a new field, cover the Serde name, omitted and invalid values, limits and reloads. Avoid echoing user data in error messages.

Update [defaults](../../examples/configs/defaults.toml) and the bilingual descriptions, limits and sample in [config-reference.py](../../scripts/config-reference.py). Extend the extractor if the Rust declaration introduces a new pattern.

```sh
cargo build --locked --release --bin ses
python3 scripts/config-reference.py --write
cargo test --locked --test config_reference
python3 scripts/config-reference.py --binary target/release/ses
```

For example, this regression test fits in [tests/config_reference.rs](../../tests/config_reference.rs). It checks that an override affects only the named monitor.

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

## Add a module and its panel

Find `PowerProfiles` in the [`modules!` registry](../../src/config.rs). `panel` gives it a panel name, `observable` adds a query topic, and `opt_in` keeps it off by default. `bar_data` requests readings for a right-hand item. `background` requests a provider even with its panel closed.

Power profiles have no bar slot. For a new button, check `Module::COLLECT`, `Bar::validate`, [narrow layouts](../../src/layout.rs) and [bar rendering](../../src/ui/bar.rs). A pinned or nested action must still respect a disabled module. Use consistent geometry for [menu selection](../../src/ui/menus.rs), [rows](../../src/ui/services.rs), keyboard focus, scrolling and pointer targets. Register demand in [Shell](../../src/ui/interaction.rs). Cover empty states, Esc, stale selections and read-only operation in [module](../../tests/modules.rs) and [service tests](../../tests/services.rs).

```sh
cargo test --locked --test config_reference
bash scripts/with-test-fonts.sh cargo test --locked --test modules --test interaction --test services
bash scripts/with-test-fonts.sh python3 scripts/devices/test_profiles.py --binary target/release/ses
```

## Connect a service

Check [Provider::of](../../src/backend/model.rs) first. Audio and microphone share a provider. A separate provider needs a typed snapshot, `Provider::ALL` entry, health, demand, state and redacted diagnostics. Map its [commands](../../src/backend/mod.rs) and add deterministic [Mock behavior](../../src/backend/mock.rs).

Register updates in [Native](../../src/backend/native/mod.rs) and choose a worker source in the [supervisor](../../src/backend/native/supervisor.rs). `remote!` takes `Some(name)` for a system bus owner or `None` for a session bus adapter. As in [profiles.rs](../../src/backend/native/profiles.rs), subscribe before reading, bound data and requests, recheck owner and revision before writing, then read back. Test late arrivals, replaced owners, delayed replies, denied writes and the last consumer leaving with a [private peer](../../scripts/devices/test_profiles.py).

Compositor adapters implement [Compositor](../../src/backend/compositor.rs) behind [Feed](../../src/wayland/desktop.rs). Bind protocols on demand. Cover missing globals, reconnects, late output names, unplugging, focus loss and delayed clicks in [desktop tests](../../scripts/desktop/test_desktop.py).

## Extend a command

Start with [argument parsing and help](../../src/main.rs). Offline commands should work without a display. For control datagrams update `Op`, `Request::validate` and [App::control](../../src/wayland/mod.rs). For streams check `observable`, the [query](../../src/ipc/observe.rs) and [server snapshot](../../src/wayland/observe.rs). Preserve request IDs and [IPC limits](../integration/ipc.md). Cover invalid options, missing daemons, disabled modules, read-only refusal and disconnects. Update [the command reference](../integration/cli.md) and [its checks](../../scripts/check-docs.py).

```sh
bash scripts/with-test-fonts.sh cargo test --locked --test cli
bash scripts/with-test-fonts.sh python3 scripts/desktop/test_observe.py --binary target/release/ses
bash scripts/with-test-fonts.sh python3 scripts/desktop/test_keys.py --binary target/release/ses
```

## Add a palette

Add every role in [presets.rs](../../src/config/theme/presets.rs) and keep `ses` first. Record sources, licenses and mapping in [the theme guide](../integration/themes.md) and [notices](../../src/config/theme/NOTICES.txt). Update the ordered expectations and gallery lists.

```sh
cargo build --locked --release --bin ses
cargo test --locked --test themes --test theme_cli
bash scripts/with-test-fonts.sh bash scripts/theme-gallery.sh target/release/ses renders/themes
nix develop .#theme-test -c python3 scripts/test-theme-apps.py --binary target/release/ses
```

Review the images at full size. Copy the chosen previews into [the gallery](../../assets/screenshots/themes/) before rebuilding the palette pages.

```sh
python3 scripts/check-palettes.py --binary target/release/ses --write
python3 scripts/check-palettes.py --binary target/release/ses
```

## Packages and documentation

The flake reads the workspace version and lockfile. Include new build inputs in its source fileset. From the test shell, use an unused `result` link and a new Wiki output directory. [Module checks](../../nix/check.nix) cover NixOS and a small Home Manager interface. The [flake examples](../../scripts/check-nix-examples.py) also use real Home Manager. Add `--published` for the tag or `--offline` with cached inputs. These evaluations never activate a generation.

```sh
nix build --no-write-lock-file
nix flake check --no-write-lock-file
python3 scripts/check-nix-examples.py --binary target/release/ses
python3 scripts/check-package.py ./result
bash scripts/ci.sh ./result/bin/ses
```

```sh
cargo fetch --locked
python3 scripts/dependencies.py | diff -u manual/development/dependencies.md -
python3 scripts/check-docs.py
python3 scripts/config-reference.py --binary target/release/ses
python3 scripts/check-palettes.py --binary target/release/ses
python3 scripts/wiki.py check
python3 scripts/wiki.py build --out ../ses-wiki
```

See [visual regression](testing.md), [performance measurement](../performance/README.md), [Wiki publishing](../wiki.md) and the [release guide](../release.md) for the parts relevant to your change.
