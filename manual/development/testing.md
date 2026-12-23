# Development options and testing

[简体中文](testing.zh-CN.md) · [Manual](../README.md) · [Build SES](README.md) · [Architecture](architecture.md) · [Performance](../performance/README.md)

Use Bash in the checkout root, inside `nix develop .#test`, with the debug examples and release binary built as described in the [build guide](README.md). The examples below use Cargo's default `target` directory.

## Mock and real sessions

`ses daemon` reads live services. Missing hardware stays missing. `--read-only` blocks writes but still reads the system and can create real layers. For a reproducible interactive session, use a disposable Wayland display with layer-shell and run the following.

```sh
target/release/ses help development
target/release/ses daemon --mock --fixed-time --config examples/full.toml
```

Use `target/release/ses toggle hub` and `target/release/ses quit` from another terminal on that display. The separate help entry is on `main`. The original v0.1.0 binary lists the switches under `--help`.

- `--mock` selects synthetic devices and workspaces regardless of `compositor.adapter`. It skips application indexing and real notification, tray and clipboard services. It still creates Wayland surfaces. Add `--read-only` to block simulated writes.
- `--fixed-time` sets the clock to 02:41 on 21 December 2026 and freezes periodic playback updates. It doesn't disable real services, device actions or deadlines.
- `--no-icons` exercises the short text labels used when icon glyphs are missing.

The same binary supports interactive testing, offline scenes and ordinary use. Keeping these flags explicit lets CI exercise the shipped executable with the same state model, layout and IPC. Splitting Mock into a Cargo feature would require separate builds for existing render and CLI callers.

### Night light and Nearby

`modules.night-light` defaults to true but the toggle appears only in writable Mock sessions. Try `right = ["night-light", "brightness", "control-center"]` under `[bar]`. The toggle is also available in brightness and the control center. It changes local state only. There is no gamma adjustment, schedule or dedicated topic.

The [Nearby example](../../examples/nearby.toml) exercises a list component without discovering devices or sending files. `modules.nearby` permits it. `extensions.nearby.enable` is off by default and must be enabled explicitly. `extensions.nearby.snapshot` points to [local JSON](../../fixtures/nearby.json), relative to the configuration file or absolute. A snapshot needs `v = 1`, `type = "snapshot"`, `id = "nearby"`, a positive `rev` and unique item actions, with at most 32 items and 16 KiB. See the [component contract](../../crates/components/src/lib.rs).

```sh
target/release/ses check-config --config examples/nearby.toml
target/release/ses render nearby-select --config examples/nearby.toml --out nearby-preview.png
```

For interactive use, start the disposable daemon with that file and run `ses open nearby`. Pin `"nearby"` under `controlCenter.pinned` to move it into the control center. Visibility lasts ten minutes across outputs. Click or use Tab and Enter to select a row. Confirmation expires after five seconds. Esc or closing cancels it. Retry restores the loaded sample. Use `ses reload` to reread a changed file. Turning off `modules.nearby` suppresses even an explicitly configured list.

## Render without a compositor

`render` uses a fixed clock and synthetic data. It uses built-ins unless you pass `--config`. Use new output paths. A batch may overwrite files and leave partial results on failure.

```sh
mkdir -p renders
bash scripts/with-test-fonts.sh target/release/ses render network --scale 1.25 --out renders/network.png
bash scripts/with-test-fonts.sh target/release/ses render all --out renders/panels
bash scripts/with-test-fonts.sh target/release/ses render review --out renders/review
```

A single scene defaults to `hub` and writes `SCENE.png`. Its parent directory must exist. `all` and `review` create a directory, defaulting to `renders`. `review` uses six fixed 1.5× layouts, ignoring size, scale and output overrides. Other scenes default to 1366 × 768 logical pixels on `eDP-1` at 1×. `--output` sets the output name for rules. `--width` accepts 160–16384, `--height` 80–8192 and `--scale` 0.5–8, within a 33,554,432-pixel buffer. Missing assets and disabled panels can fail a render.

`all` includes the following scenes. A single render can also resolve some panel names such as `calendar`, `media` and `microphone`. Nearby scenes need the repository fixture or an explicit snapshot.

```text
bar hub control-center collected network bluetooth audio brightness battery power
nearby nearby-select nearby-timeout nearby-invalid network-focus long-ssid no-media
no-notifications no-battery network-off bluetooth-off power-confirm six-weeks
```

## Pick a test

```sh
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
bash scripts/with-test-fonts.sh cargo test --locked --workspace
bash scripts/with-test-fonts.sh bash scripts/test-native.sh target/release/ses renders/private
```

The [font wrapper](../../scripts/with-test-fonts.sh) checks three hashes. Local `SES_FONT`, `SES_ICON_FONT` and `SES_CJK_FONT` overrides take precedence. Unpinned runs can skip exact pixel comparisons. The [native suite](../../scripts/test-native.sh) creates private displays, services, devices and applications. It uses the test shell's MPRIS plugin. The last argument is an optional capture directory. Read the output for skipped hardware paths.

For one failure, run the relevant script with `--binary target/release/ses`. [Input method tests](../../scripts/desktop/test_ime.py) exercise preedit, commit and cancellation. [Desktop tests](../../scripts/desktop/test_desktop.py) cover missing protocols, workspace activation, reconnects and hotplug. [Wayland tests](../../scripts/test-wayland.py) also start a daemon without flags or a file and with system services absent.

The ignored `private_pulse_server` test runs an isolated sound server. Use `cargo test --locked --lib private_pulse_server -- --ignored`. The ignored `local_icon_coverage` reads installed apps. [test-launcher-service.py](../../scripts/test-launcher-service.py) explicitly uses your login's systemd user manager (254+) for transient units. Keep disruptive operations such as suspend, pairing and clipboard replacement out of your login session.

## Visual regression

Use a new directory outside the checkout to keep candidates after either success or failure.

```sh
bash scripts/with-test-fonts.sh bash scripts/check-visual.sh target/release/ses ../ses-candidates
```

Compare `offline/panels`, `offline/variants`, `offline/review` and `wayland` with the [reference images](../../tests/fixtures/screenshots/). The script also pins Fontconfig for Foot and compares all ten theme previews. Inspect changed regions at native scale. Look at text, focus and pointer targets together, including fallback icons, mixed scripts, overflow and fractional scales. The default bar is 26 logical pixels high, workspace targets are 32 wide and the hub has two 360-pixel columns when space permits. Surfaces are opaque with square corners.

[review.py](../../scripts/review.py) checks rendered and live pixels and [geometry.csv](../../tests/fixtures/screenshots/geometry.csv). To see candidate measurements independently, run the following.

```sh
python3 scripts/review.py --rendered ../ses-candidates/offline/review --panels ../ses-candidates/offline/panels --native ../ses-candidates/wayland
```

Preserve the independent `ref_` columns. `--reference DIR` remeasures original design exports if available. Review changes to `ses_` columns and geometry assertions before accepting any new baseline. Copy only reviewed images. Keep publication screenshots in the [gallery](../gallery.md) separate. Rerun the render tests and visual comparison without a candidate path and include before and after images with the change.

```sh
bash scripts/with-test-fonts.sh cargo test --locked --test render
bash scripts/with-test-fonts.sh bash scripts/check-visual.sh target/release/ses
```

## Stream examples

These captures use the Mock session above. Each request starts a new `v1.events` connection. The first client reads volume 64. The next simulates a five-point increase.

```text
{"v":1,"requestId":9,"op":"get","topic":"audio"}
{"ok":true,"requestId":9,"result":{"apps":2,"feedback":"idle","mode":"mock","muted":false,"outputs":2,"status":"ready","topic":"audio","volume":64},"v":1}
{"v":1,"requestId":10,"op":"key","topic":"volume-up"}
{"ok":true,"requestId":10,"result":{"key":"volume-up","status":"simulated"},"v":1}
```

The subscriber sees the new value, another client's `ses key mute` and finally the end frame from `ses quit`. See [IPC framing](../integration/ipc.md).

```text
{"v":1,"requestId":11,"op":"subscribe","topic":"audio"}
{"ok":true,"requestId":11,"result":{"apps":2,"feedback":"idle","mode":"mock","muted":false,"outputs":2,"status":"ready","topic":"audio","volume":69},"v":1}
{"ok":true,"requestId":11,"result":{"apps":2,"feedback":"idle","mode":"mock","muted":true,"outputs":2,"status":"ready","topic":"audio","volume":69},"v":1}
{"end":true,"ok":true,"requestId":11,"v":1}
```

## Isolated input and notification checks

Run `python3 scripts/desktop/test_fcitx.py --shuangpin --nested` in the test environment for Rime Flypy. The focus test targets only the isolated outer Sway seat. Notification tests check the private bus destination, action key, close reason and signal order.

## Declarative configuration

`src/config/declarative.rs` keeps TOML presence through per-output merges. `Config::screen` resolves local presentation, while demand for shared services is combined across connected outputs. `src/wayland/reload.rs` prepares one candidate off the display thread and discards superseded reads. Wallpaper watches coalesce changes before decoding.

Use `cargo test --test declarative` for inference and migration. In the test shell, `python3 scripts/desktop/test_declarative.py --binary target/debug/ses` exercises private Sway and nested niri. `python3 scripts/declarative-examples.py --write` updates paired examples. `python3 scripts/check-nix-examples.py --binary target/debug/ses` evaluates the actual Home Manager consumers without activating them.
