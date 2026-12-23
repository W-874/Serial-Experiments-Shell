# Measuring performance

[简体中文](README.zh-CN.md) · [Manual](../README.md) · [Building SES](../development/README.md) · [Benchmark tools](../../benchmarks/README.md)

On one pre-release build, the clock alone used a median 8,468 KiB of proportional memory (PSS) at idle. The daily configuration used 11,369 KiB. These results compare [aebf27d](https://github.com/W-874/Serial-Experiments-Shell/commit/aebf27d72b77660fe69dd81cff1988ae8118662a) and [ae32acd](https://github.com/W-874/Serial-Experiments-Shell/commit/ae32acdd2d6cf4b63998d34855234a34916ad73d) on one machine before v0.1.0. For a current build, [run the benchmark](#measure-a-local-build).

The biggest difference came from moving the pointer within the clock. Reusing the accepted layout saved 4,092 frame builds for 4,092 motions. Damage tracking already avoided painting those frames. Crossing controls still changes hover, dragging retains its initial target and clicks and scrolling recheck state. Each interactive surface now retains targets. The mixed-script cache workload took 10.9% longer at the median.

## Test machine and workloads

- **Host** — NixOS 26.11, Linux 6.18.68, Intel Core i7-9700KF (8 cores), 31 GiB RAM, RTX 2060. Each case and round used a fresh headless Sway 1.12 session with software rendering at 1366 × 768. This setup excludes the cost of driving a physical monitor.
- **Build** — Rust 1.99.1, locked dependencies, Cargo release profile, thin LTO, one code generation unit and stripped debug information. The [font wrapper](../../scripts/with-test-fonts.sh) verifies JetBrains Mono, JetBrainsMono Nerd Font and Noto Sans CJK SC by file hash. The three rounds ran sequentially for each commit without concurrent builds or tests. Background load and CPU frequency were uncontrolled.
- **Services** — Native idle cases used private D-Bus session and system buses, synthetic peers and null PulseAudio devices. No backlight was available. The [harness](../../benchmarks/run.py) creates disposable home and runtime directories. The sampler measures one process with all its threads. It excludes external services, fixture clients and the compositor. It rejects visible children at sample time. Short-lived helpers between samples can escape detection.

| Idle case | What ran |
| --- | --- |
| `clock` | Only the center clock is placed. The harness checks that service subscriptions stay at zero at startup. |
| `minimal` | Clock plus audio, battery and a workspace slot when the compositor provides workspace data. |
| `full` | [Full bar](../../examples/full.toml) with native observers and notifications enabled. |
| `daily` | [Daily configuration](../../examples/daily.toml) including the tray, private clipboard history, OSD and a solid wallpaper. |
| `waybar` | Waybar 0.16 with a 26 px bar and a single clock. A and B repeat the same build alongside the two SES revisions. The only matched SES case is `clock`. |

The harness could not isolate an equivalent DMS service group. One attempt at round three of `minimal` on `ae32acd` had a 3.63-second sampling gap, above the 2-second limit. That trace was set aside and the full round repeated. Only complete rounds appear below.

## Reading the tables

After ten seconds of warmup, the [sampler](../../benchmarks/metrics.py) reads procfs once per second for five minutes. Including both endpoints yields 301 readings per round. The tables show medians of three rounds. For memory, each round contributes its mean in KiB. Parentheses beside PSS give the range of the three means.

| Metric | Interpretation |
| --- | --- |
| PSS | Proportional set size from `smaps_rollup`. A shared resident page contributes a fraction to each process mapping it. Opening other programs that share libraries can change PSS. |
| RSS | Resident set size counts all resident pages mapped by the process. Adding RSS across processes can count the same shared page more than once. |
| Private | `Private_Clean` + `Private_Dirty`. This helps separate private allocations from shared pages. |
| CPU | The process CPU clock includes work by threads that exit during the run. CPU % = 100 × CPU time / elapsed monotonic time. 100% corresponds to one logical CPU. The sampler and in-process fixtures have their own CPU column. Small differences over a few idle milliseconds are inconclusive. |
| Threads, FD | Task and open file descriptor counts from `/proc`. Compare after panels close as well as while open. Check for sustained growth over repeated cycles. |
| Voluntary · forced | Context switches summed across observed tasks. These include waiting for input and being preempted by the scheduler. |

## Idle results

| Case | Build | PSS | RSS | Private | CPU ms | CPU % | Threads | FD | Voluntary · forced | Dispatches | Sampler ms |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| clock | aebf27d | 8659 (8657–8676) | 12644 | 7974 | 2.620 | 0.000873 | 1.00 | 17 | 10 / 0 | 10 | 647 |
| minimal | aebf27d | 11012 (10861–11066) | 15883 | 9992 | 1.915 | 0.000638 | 3.00 | 27 | 11 / 0 | 11 | 861 |
| full | aebf27d | 11331 (11328–11345) | 16369 | 10332 | 1.837 | 0.000612 | 3.00 | 30 | 10 / 0 | 10 | 841 |
| daily | aebf27d | 11425 (11420–11453) | 16472 | 10424 | 1.725 | 0.000575 | 4.00 | 34 | 10 / 0 | 10 | 901 |
| waybar | A | 33121 (32830–35427) | 56092 | 27689 | 7.283 | 0.002428 | 8.02 | 15 | 15 / 0 | – | 1627 |
| clock | ae32acd | 8468 (8463–8474) | 12443 | 7781 | 2.882 | 0.000961 | 1.00 | 17 | 10 / 0 | 10 | 822 |
| minimal | ae32acd | 10937 (10930–10940) | 15789 | 9912 | 2.384 | 0.000795 | 3.00 | 27 | 10 / 0 | 10 | 1122 |
| full | ae32acd | 11337 (11329–11348) | 16344 | 10308 | 2.569 | 0.000856 | 3.00 | 30 | 10 / 0 | 10 | 951 |
| daily | ae32acd | 11369 (11364–11448) | 16370 | 10348 | 2.443 | 0.000814 | 4.00 | 34 | 10 / 0 | 10 | 1281 |
| waybar | B | 32784 (32780–32873) | 55849 | 26760 | 10.173 | 0.003391 | 8.02 | 15 | 15 / 0 | – | 1758 |

### From an event to a repaint

`dispatches` counts loop passes after subtracting one idle probe. It includes useful work and does not measure power or spurious wakeups. `frameBuilds` counts UI frames, each potentially containing several `sceneBuilds`. Buffer reuse can make raster passes (`draws`) differ from damaged submissions (`frames`). `damagePixels` counts the whole submitted rectangle, including unchanged pixels.

The next table gives first frame time in milliseconds, cache payload and mapped shared memory in bytes, then subscriptions and connections. `cacheBytes` and `shmBytes` overlap resident memory. Adding them to PSS or RSS would double count.

| Case | Build | First frame ms | Frames built | Scenes | Draws | Commits | Damage px | Cache | SHM | Subs | Conn |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| clock | aebf27d | 3.206 | 5 | 5 | 5 | 5 | 8320 | 1758 | 284160 | 0 | 0 |
| minimal | aebf27d | 14.487 | 6 | 6 | 5 | 5 | 8320 | 3902 | 284160 | 2 | 1 |
| full | aebf27d | 18.474 | 5 | 5 | 5 | 5 | 8320 | 6234 | 284160 | 6 | 2 |
| daily | aebf27d | 3.796 | 5 | 10 | 5 | 5 | 8320 | 6483 | 284224 | 7 | 2 |
| clock | ae32acd | 4.005 | 5 | 5 | 5 | 5 | 8320 | 1674 | 284160 | 0 | 0 |
| minimal | ae32acd | 3.755 | 5 | 5 | 5 | 5 | 8320 | 3902 | 284160 | 2 | 1 |
| full | ae32acd | 3.938 | 5 | 5 | 5 | 5 | 8320 | 6238 | 284160 | 6 | 2 |
| daily | ae32acd | 4.712 | 5 | 5 | 5 | 5 | 8320 | 6234 | 284224 | 7 | 2 |

## Interaction costs

Each build ran three rounds with four seconds of warmup. CPU time includes IPC and the final 80 ms settling period. Parentheses show the range. Compare completed operations and delivered motions too, since event coalescing can change both. Auxiliary commits include the surface that catches outside clicks.

- **Mock** — `pointer` sends 4,092 acknowledged Sway moves per pattern with a 500 μs pause after each. `same` stays over the clock after the tooltip opens. `sweep` moves across the bar. `sliders` uses a virtual pointer to drag audio and brightness controls.
- **Native** — `panels` opens and closes the hub, audio and control center 21 times each. `desktop` combines notification replacement, a private clipboard, CJK launcher search, bursts from NetworkManager, BlueZ and MPRIS, a palette reload and a second output at 1.25×. Typing a search string here does not test IME composition.

| Case | Build | CPU ms | Motions | Frames built | Scenes | Draws | Commits | Aux | Damage px |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| same | aebf27d | 465.05 (434.86–480.10) | 4092 | 4092 | 4092 | 0 | 0 | 0 | 0 |
| sweep | aebf27d | 519.78 (296.86–519.79) | 4092 | 4134 | 4134 | 36 | 39 | 0 | 163566 |
| panels | aebf27d | 223.74 (77.40–309.15) | 0 | 607 | 971 | 74 | 86 | 63 | 7261754 |
| audio | aebf27d | 15.37 (14.92–19.74) | 28 | 82 | 82 | 17 | 17 | 1 | 139296 |
| brightness | aebf27d | 14.30 (11.72–14.39) | 28 | 82 | 82 | 17 | 17 | 1 | 90612 |
| desktop | aebf27d | 129.05 (95.56–149.83) | 0 | 362 | 561 | 47 | 50 | 2 | 1040563 |
| same | ae32acd | 279.49 (271.79–288.42) | 4092 | 0 | 0 | 0 | 0 | 0 | 0 |
| sweep | ae32acd | 311.24 (293.78–321.19) | 4092 | 41 | 41 | 36 | 39 | 0 | 163566 |
| panels | ae32acd | 103.67 (86.84–132.36) | 0 | 605 | 605 | 72 | 78 | 63 | 7227330 |
| audio | ae32acd | 15.96 (8.04–16.29) | 28 | 81 | 81 | 17 | 17 | 1 | 139296 |
| brightness | ae32acd | 9.60 (9.57–14.00) | 28 | 81 | 81 | 17 | 17 | 1 | 90612 |
| desktop | ae32acd | 126.21 (117.48–137.69) | 0 | 348 | 353 | 47 | 50 | 2 | 1009815 |

### Latency in ms

Median / nearest-rank P95 / maximum. Values from JSON keys ending in `Us` are converted from microseconds to milliseconds. Each panel had three first openings and 60 repeats, measured to observable keyboard focus including polling. Startup shows the first process and four same-session restarts with an intact OS cache. Mock startup includes separate in-process and observer timings. Pointer times cover 100 Mock motion callbacks to damaged commits. They exclude device, presentation and scanout delays. All samples retained.

| Case | Build | First | Repeat |
| --- | --- | --- | --- |
| hub | aebf27d | 11.719 / 11.721 / 11.721 | 4.329 / 8.235 / 8.823 |
| audio | aebf27d | 8.200 / 8.485 / 8.485 | 3.951 / 6.222 / 7.533 |
| control-center | aebf27d | 5.096 / 5.447 / 5.447 | 2.495 / 4.932 / 8.221 |
| firstFrameUs | aebf27d | 7.922 | 15.884 / 16.052 / 16.052 |
| observedLaunchUs | aebf27d | 32.375 | 34.769 / 34.831 / 34.831 |
| pointerCommitUs | aebf27d | – | 0.116 / 0.142 / 0.321 |
| hub | ae32acd | 3.551 / 3.599 / 3.599 | 2.361 / 3.784 / 4.397 |
| audio | ae32acd | 2.013 / 2.067 / 2.067 | 2.017 / 3.134 / 4.237 |
| control-center | ae32acd | 1.382 / 1.433 / 1.433 | 1.726 / 2.317 / 3.345 |
| firstFrameUs | ae32acd | 6.929 | 14.431 / 15.684 / 15.684 |
| observedLaunchUs | ae32acd | 32.567 | 34.038 / 34.634 / 34.634 |
| pointerCommitUs | ae32acd | – | 0.084 / 0.098 / 0.155 |

## Resource use over time

- Within the clock, median CPU time fell from 465.05 to 279.49 ms. At `ae32acd`, Daily checks the actual front buffer before building another wallpaper scene. Scale resets, invalidations and image replacements still repaint. Other dirty changes can rebuild unrelated bars. A single damage rectangle may span unchanged pixels. Layer dismissal without viewporter still needs a full logical-size transparent buffer. A more complex region scheduler needs evidence from larger workloads.
- The mixed CJK workload renders 3,000 unique labels and a recurring label at 1.25×. Three-run median elapsed time in µs was 131548 → 145847. The median rose by 10.9% with overlapping ranges. After 2,048 labels the lowest observed mask count rose from 61 to 1,536. We kept the new bounds to avoid dropping the entire working set. The pixel sum remained 16,061,778,849. Label, mask and launcher caches at `ae32acd` evict a cold batch under pressure. They have payload limits of 1 MiB, 4 MiB and 512 KiB respectively. This bounds retained data at the cost of recency bookkeeping. Hash storage, font mappings, active images and shaping internals are additional. The previous policy discarded all masks at 2,048 entries.
- Panel cycles 1, 6 and 21 ended with median PSS 14138 → 14998 → 15024 KiB, mapped SHM 284224 → 284224 → 284224 bytes, 34 → 34 → 34 FDs and 4 → 4 → 4 threads. Closing restored surface, subscription and match counts. A separate 900 s Daily observation had PSS 11389–11457 KiB, 4 threads, 34 FDs and 15 damaged commits. Longer sessions with real devices remain untested.
- Cargo release binary sizes were 11285744 → 11309864 bytes. Nix runtime closures measured separately with the pinned flake were 144559816 → 144588288 bytes.

## Measure a local build

Use a Linux checkout with procfs access. Enter the [test environment](../development/README.md) on the first line and stay in the same Bash session at the repository root. Each run needs a fresh output path. The short run below checks the setup and may miss every clock tick.

```sh
nix develop .#test
cargo build --locked --release --bin ses
cargo build --locked --example test-seat
OUT=$(mktemp -d ../ses-bench.XXXXXXXX)
printf '%s\n' "$OUT"
bash scripts/with-test-fonts.sh python3 benchmarks/run.py \
  --out "$OUT/smoke" --cases clock daily pointer panels \
  --rounds 1 --warmup 2 --seconds 3 --cycles 2 --moves 200
```

### Measure a single bar

This command collects three five-minute idle samples using [compact.toml](../../examples/compact.toml). You can substitute a trusted configuration with a visible bar. The harness copies it to a temporary directory, so use absolute image paths. Private services still supply synthetic readings. Check the first and last service counters in `results.json` and keep a diff with local changes. The recorded revision defaults to HEAD.

```sh
bash scripts/with-test-fonts.sh python3 benchmarks/run.py \
  --out "$OUT/custom" --config examples/compact.toml \
  --rounds 3 --warmup 10 --seconds 300
cat "$OUT/custom/summary.md"
```

### Reproduce the comparison

The following Bash block extracts build inputs for two local commits and builds both before collecting samples. The harness, seat, fixtures and host libraries stay the same. For one committed version set `REVISIONS="HEAD"`. For an uncommitted change use a saved binary as described in the [benchmark guide](../../benchmarks/README.md).

Allow about 93 minutes per revision for idle and stability runs including Waybar, plus setup and interaction. Stop competing builds and profilers. The test environment does not include Waybar. When absent from `PATH` it appears in `skipped`. Pass the same binary via `--waybar` for both idle runs to include it.

```sh
REVISIONS="aebf27d ae32acd"
(
  set -euo pipefail
  for ref in $REVISIONS; do
    dir="$OUT/$ref"
    mkdir -p "$dir/source"
    rev=$(git rev-parse --verify "$ref^{commit}")
    printf '%s\n' "$rev" > "$dir/revision"
    git archive "$rev" Cargo.toml Cargo.lock src crates examples fixtures example.toml |
      tar -xf - -C "$dir/source"
    cargo build --locked --release --manifest-path "$dir/source/Cargo.toml" \
      --target-dir "$dir/target" --bin ses --example cache-pressure
  done
  for ref in $REVISIONS; do
    dir="$OUT/$ref"
    bin="$dir/target/release/ses"
    rev=$(cat "$dir/revision")
    for i in 1 2 3; do
      bash scripts/with-test-fonts.sh "$dir/target/release/examples/cache-pressure" \
        > "$dir/cache-$i.txt"
    done
    bash scripts/with-test-fonts.sh python3 benchmarks/latency.py \
      --binary "$bin" > "$dir/latency.json"
    bash scripts/with-test-fonts.sh python3 benchmarks/run.py \
      --binary "$bin" --revision "$rev" --out "$dir/interactive" \
      --cases pointer panels desktop sliders --rounds 3 --warmup 4
    bash scripts/with-test-fonts.sh python3 benchmarks/run.py \
      --binary "$bin" --revision "$rev" --out "$dir/idle" \
      --cases clock minimal full daily waybar --seconds 300 --rounds 3 --warmup 10
    bash scripts/with-test-fonts.sh python3 benchmarks/run.py \
      --binary "$bin" --revision "$rev" --out "$dir/stable" \
      --cases daily --seconds 900 --rounds 1 --warmup 10
  done
)
```

For other revisions replace the directory names below. Single runs produce `summary.md`, `results.json` and idle CSV files. Measure Nix closure size outside the sampling window with `nix build` and `nix path-info -S ./result` at each revision.

```sh
for case_dir in idle interactive; do
  python3 benchmarks/compare.py "$OUT/aebf27d/$case_dir" "$OUT/ae32acd/$case_dir"
done
```

[The comparison script](../../benchmarks/compare.py) rejects missing or duplicate rounds and differences in recorded host, workload, script hash and explicit font overrides. Also check the toolchain, linked libraries, fixture scripts and competing load yourself. Keep failed rounds separate and rerun in fresh directories. Report changes in both directions, ranges, both commit IDs and any skips. Remove local paths, identifiers and logs before sharing.

## Investigate a change

For high idle CPU usage, compare `clock` with one added feature at a time. Playing media, repeating IPC queries, reconnects and file rewrites can all wake the main loop. Prefer subscriptions to polling. Look at changes in `frames`, `wakeups`, `pointerMotions`, `reloads`, `rejected`, `services.reconnects` and `timers` in `ses stats`. Each query itself wakes SES.

For a live daemon, find its PID with `systemctl --user show ses.service -p MainPID` or `ps -u "$(id -u)" -o pid,etime,rss,comm`. In Bash, set `pid` to that number. With procfs access and sysstat installed, sample matching idle points after each panel cycle.

```sh
grep -E '^(Rss|Pss|Private_Clean|Private_Dirty):' "/proc/$pid/smaps_rollup"
pidstat -p "$pid" 1 10
```

- **Memory** — Compare PSS with renderer cache bytes, buffer slots, SHM, threads and FDs after the same number of panel cycles. First-use font mappings, CJK fallback, glyph variety and live images can raise memory even when subscriptions return to baseline. Repeated unbounded growth deserves a longer run.
- **Display and latency** — More outputs, higher resolution and fractional scaling increase the number of buffer pixels. GPU drivers and compositors can change buffer release timing and event delivery. The software run does not estimate GPU load. Repeat on the target machine before drawing conclusions about responsiveness or battery life.
