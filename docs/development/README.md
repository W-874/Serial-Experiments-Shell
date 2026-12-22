# Developing SES

Read [the event path](architecture.md) and [contribution guide](../../CONTRIBUTING.md) first. Start at the repository root. The pinned test shell provides Rust, the three native development libraries, headless Sway, nested niri, private D-Bus and Pulse tools, and Python test dependencies.

```sh
nix develop .#test
cargo build --locked --examples --bin ses
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
bash scripts/with-test-fonts.sh cargo test --locked --workspace
cargo build --locked --release --bin ses
bash scripts/ci.sh target/release/ses
```

For a compiler-only shell use `nix develop`. A regular Linux checkout can follow the [Cargo build](../getting-started/README.md) and run `cargo test --locked --workspace` with installed fonts. Exact pixels need three files matching the SHA-256 checks in [with-test-fonts.sh](../../scripts/with-test-fonts.sh). In the test shell set them explicitly if the desktop's Fontconfig differs.

```sh
export SES_FONT="$SES_TEST_TEXT" SES_ICON_FONT="$SES_TEST_SYMBOLS" SES_CJK_FONT="$SES_TEST_CJK"
export PATH="$PWD/target/release:$PATH"
mkdir -p renders
ses render network --scale 1.25 --out renders/network.png
ses render all --out renders/panels
```

For interactive Mock use a spare layer-shell session and `ses daemon --mock --fixed-time --config examples/full.toml`. Run `ses toggle hub` and `ses quit` in that same session. The automated checks below create their own displays.

## Follow the power profiles module

1. Start in [modules!](../../src/config.rs). `power-profiles` is an opt-in panel and observation topic. Its flags determine which requests are legal. Add a new entry there before changing the layout. Only add bar placement rules for a module with a bar representation.
2. Trace the model through [Provider, State and Demand](../../src/backend/model.rs), [commands](../../src/backend/mod.rs) and [mock fixtures](../../src/backend/mock.rs). Reuse providers where ownership is shared, as with microphone and audio. For a new provider model missing data, unsupported operations and pending feedback separately.
3. Follow the [profile adapter](../../src/backend/native/profiles.rs) through [native dispatch](../../src/backend/native/mod.rs) and the [supervisor](../../src/backend/native/supervisor.rs). Request signals only while consumed. Recheck owner and snapshot identity before writes. Verify initial state, a late response, denial, read-only operation and last-consumer cancellation on a private bus.
4. Trace [service views](../../src/ui/services.rs) to [interaction](../../src/ui/interaction.rs). Use a shared row for drawing, focus and target geometry. Include keyboard and pointer behavior, unavailable state and scroll clipping. Keep window placement and bindings in the compositor.
5. Check the registry, shared backend behavior, IPC topic and private interfaces. Keep new examples valid with the current parser. Update both manuals and the field checker when introducing a new declaration pattern.

```sh
cargo test --locked --test modules --test services
python3 scripts/devices/test_profiles.py --binary target/release/ses
python3 scripts/config-reference.py --binary target/release/ses
```

## Other changes

- **Theme**. Add role values to [presets.rs](../../src/config/theme/presets.rs), document sources in the notices and check contrast. Run `cargo test --locked --test themes --test theme_cli`. Render previews into a temporary folder with `bash scripts/theme-gallery.sh target/release/ses renders/themes`. Compare primitive placement and test parsers with `nix develop .#theme-test -c python3 scripts/test-theme-apps.py --binary target/release/ses`.
- **Compositor**. Implement [Compositor](../../src/backend/compositor.rs) behind [Feed](../../src/wayland/desktop.rs). Bind globals only on demand. Cover unsupported protocols, reconnect, late names, output removal, focus loss and delayed clicks in `scripts/desktop/test_desktop.py`.
- **CLI**. Extend [main](../../src/main.rs) and help. For live operations change both sides of [IPC](../../src/ipc.rs), preserving version checks, timeouts and bounded replies. Test invalid arguments, missing daemon, read-only refusal and successful round trips. Update [the CLI manual](../integration/cli.md).
- **Performance**. Follow [the benchmark instructions](../../benchmarks/README.md). Isolate the machine from competing builds. Keep the complete run, compare equal workloads and explain outliers.

## Review a rendering change

Keep the 26 logical pixel default bar, 32 pixel workspace targets, square corners and opaque surfaces. The hub uses two adjacent 360 pixel columns when space permits. Reserve solid accent fills for active selection and focus. Ensure the selected row and its hit target agree at integer and fractional scales. Check shortened text, missing icons, mixed scripts, narrow outputs, overflow and scrolling.

```sh
bash scripts/with-test-fonts.sh bash scripts/check-visual.sh target/release/ses
bash scripts/with-test-fonts.sh bash scripts/test-native.sh target/release/ses renders/private
```

For an intentional change, run `bash scripts/screenshots.sh target/release/ses renders/candidate` and `python3 scripts/test-wayland.py --binary target/release/ses --shots renders/candidate/wayland`. Compare with [the fixtures](../../tests/fixtures/screenshots/). Inspect each changed region at native scale. Explain the expected geometry or state change and copy only reviewed PNGs. Re-run the checks. The archived design measurements in `geometry.csv` and the rendered values are checked independently. To verify the original design files locally supply `--reference DIR` to [review.py](../../scripts/review.py). Never commit local desktop captures.

The optional `python3 scripts/test-launcher-service.py --binary target/release/ses` requires systemd 254+ and a user manager. It creates short-lived units with unique names and tests only synthetic applications. Use the private Pulse test via `cargo test --locked --lib private_pulse_server -- --ignored`. The separate ignored icon coverage test reads local application entries. Run it only on a machine where that is appropriate.
