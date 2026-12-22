# Measuring the shell

Use a Linux checkout with procfs access. Enter the test shell once and run from the repository root. Stop unrelated builds before measuring. Use fresh output directories outside the checkout.

```sh
nix develop .#test
cargo build --locked --release --bin ses
cargo build --locked --example test-seat
bash scripts/with-test-fonts.sh python3 benchmarks/run.py --out ../ses-before
bash scripts/with-test-fonts.sh python3 benchmarks/latency.py > ../ses-latency.json
```

The font wrapper verifies local font hashes. Without those exact fonts, run the Python commands directly. Record which fonts fontconfig resolves in that case. For a quick functional check add `--rounds 1 --warmup 2 --seconds 3 --cycles 2 --moves 200`. Keep these short samples separate from long idle tests.

Use the **same harness** with both release binaries. Save the binaries before changing revisions and pass the commit that produced each binary with `--revision`. The default is HEAD in the current checkout. Set `--waybar /path/to/waybar` in both runs if Waybar is available outside PATH.

```sh
python3 benchmarks/run.py --binary ../ses-A --revision "$REV_A" --out ../run-a
python3 benchmarks/run.py --binary ../ses-B --revision "$REV_B" --out ../run-b
python3 benchmarks/compare.py ../run-a ../run-b > ../medians.md
```

The comparison checks recorded environment, cases, counts, script hash, configuration hashes and explicit font overrides. Use the same linked libraries, toolchain and fixture scripts for both runs. Changing the harness can invalidate a comparison. The script cannot establish comparable background load. Inspect each round in `summary.md` and `results.json` before interpreting a median.

## Cases

Every case uses a new private headless Sway display, software rendering at 1366 × 768, disposable home and runtime directories, private session and system buses with no service activation, and a private PulseAudio server with null devices. The native paths use synthetic D-Bus peers and four generated desktop entries. Services such as physical backlight control may be unavailable. The fixture clients, compositor and sampler are outside the measured process. No login-session service is needed. Run only trusted configurations.

|Selection with `--cases`|What the harness exercises|
|---|---|
|clock|SES clock only. Fails on unexpected service subscriptions.|
|minimal|Workspace slot where available, clock, audio and battery. Sway workspace visibility depends on the protocols offered.|
|full|[Full bar](../examples/full.toml) with native observers. Checks battery, audio, network, Bluetooth and notifications.|
|daily|[Daily desktop](../examples/daily.toml) including background roles and a private clipboard.|
|waybar|Waybar clock only with an explicit 26 px bar on the same display. A private screenshot checks for visible clock text. Compare only to clock.|
|pointer|Mock full bar. Moves within the clock after the tooltip opens, then sweeps the bar. Each Sway request waits for acknowledgement and sleeps 500 µs. Compare delivered `pointerMotions` as well as requests sent.|
|panels|Native daily configuration. Open and close the hub, audio and control center in sequence. Check surface, match and subscription counts after the last close.|
|sliders|Mock volume and brightness. A virtual pointer performs real press, motion and release events on each slider.|
|desktop|Native daily configuration. Replace and dismiss notifications, change private selections, search four applications with CJK text via wtype, send MPRIS, NetworkManager and BlueZ bursts, reload the palette and attach a second 1920 × 1080 output at 1.25×. This exercises Unicode search. Test actual input method composition separately.|

DMS is skipped because the harness cannot establish an isolated, functionally matched service group. Missing Waybar is also reported. A requested case that starts but fails a readiness check stops the run. Inspect the completed rows before retrying in a different directory.

```sh
python3 benchmarks/run.py --out ../ses-idle --cases daily --seconds 1800 --rounds 1
python3 benchmarks/run.py --out ../ses-recovery --cases panels --cycles 100
python3 benchmarks/run.py --out ../ses-custom --config examples/compact.toml --mock
```

A custom configuration must produce a visible bar. By default the harness records three independent rounds, 30 seconds warmup, 300 seconds per idle run, 20 repeat panel cycles after the first and 4,092 requests per motion pattern. Avoid other sampling and profiling tools during a formal run.

## Reading results

- Idle CSV files contain one sample per second plus both boundaries. Each reading covers one process with all threads. The sampler rejects visible child processes at sampling points for **both** shells. Brief children entirely between samples may escape detection. For a shell with persistent helpers use a separate whole-group sampler. No comparison to a complete desktop service group is implied.
- Memory is in KiB. PSS apportions shared pages. Private memory sums clean and dirty private pages. RSS counts all resident pages. Check cycle-end surfaces, slots, shared memory, glyph counts, file descriptors, threads and PSS together for retained resources. Some cache growth on the first openings is expected.
- CPU time uses the process clock in nanoseconds including exited threads. CPU percentage is relative to one logical CPU. Idle `samplerCpuNs` includes Python and in-process fixtures, separately from shell CPU. Short idle windows may miss every minute boundary. A zero reading does not predict long-term usage.
- Voluntary and involuntary context switches are accumulated across observed tasks. `dispatches` subtracts the idle stats probe. Dispatches include useful work. The harness does not classify wakeups as spurious or infer power use.
- `frameBuilds`, `sceneBuilds` and `draws` are diagnostic counters. `frames` counts damaged content submissions and `damagePixels` sums the submitted area. Auxiliary click-away commits are counted separately. A stats request or an editor reload can itself cause work. Interaction CPU includes IPC handling and the final settling interval.
- Panel time runs from sending the local open request until stats show a configured panel with keyboard focus. It includes observation and polling overhead. JSON keeps the first time per panel, raw repeats, median, nearest-rank P95 and maximum in microseconds. No samples are trimmed.
- `latency.py` records a fresh process followed by restarts in the same session. It leaves the OS page cache intact. `firstFrameUs` comes from SES and `observedLaunchUs` includes launching the process and waiting for IPC. With `pointerCommitUs` support the script alternates between two controls on an otherwise fixed Mock bar. It checks one motion and one damaged commit per sample. This interval starts inside SES and ends at the Wayland commit. Device delivery, compositor presentation and monitor scanout are outside it.
- The benchmark stores binary size and digest. For a separate Nix closure measurement on the same revision, run `nix build` and `nix path-info -S ./result`. Do this outside measurement windows. Avoid publishing paths, raw desktop logs, configurations or personal hardware identifiers.
