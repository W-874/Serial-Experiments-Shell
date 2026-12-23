# Performance measurements

[简体中文](README.zh-CN.md) · [Benchmark guide](../../benchmarks/README.md)

The clearest change was in pointer dispatch. Each round delivered 4,092 motions inside the clock. Reusing the submitted layout eliminated 4,092 frame builds, even though damage tracking already avoided all repaints. Sweeping across controls still changes hover. A drag retains its original target, and clicks and scrolling validate current state. The cost is one target list per live interactive surface.

## Conditions

Linux 6.18.68, NixOS 26.11, i7-9700KF (8 cores), 31 GiB RAM, RTX 2060, Rust 1.99.1. Headless Sway 1.12 used software rendering at 1366×768. Each revision used the locked release profile with thin LTO, one codegen unit, stripped debug information and the same three verified fonts. Three sequential rounds per revision, no concurrent builds or test jobs. Background activity and CPU frequency were uncontrolled.

Native idle tests used private buses, simulated peers and null audio devices. The backlight was unavailable. Clock has just a clock. Minimal adds audio, battery and a workspace slot where available. Full enables the full bar. Daily adds desktop roles such as wallpaper and clipboard. Only compare Waybar 0.16 with Clock. A and B are repeat measurements of the same Waybar build alongside each SES revision. DMS lacked a matched, isolated process group.

The first attempt at the third Minimal run after optimization had a 3.63 s sampling gap, above the 2 s limit. We retained that trace separately and repeated the full run with identical settings. The tables use complete runs.

## Idle

Each cell is the median of three runs (300 s each after 10 s warmup). Memory in KiB uses per-run means, with the range of the three PSS means in parentheses. CPU time in ms covers one process and all threads. Percentages use one core. No children were observed at sample points. Short-lived helpers between samples may escape detection. The last column measures sampler and fixture CPU separately. External services, compositor and display costs are excluded. Tiny CPU differences are inconclusive.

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

Dispatches exclude the stats probe and include useful work. Spurious wakeups and power were not measured. Cache payload and mapped shared memory below are in bytes. The last two columns count active subscriptions and backend connections.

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

## Interaction

Three rounds, 4 s warmup. CPU ms includes IPC and settling time. Parentheses show the range. Same, sweep and slider tests use Mock. Panels and desktop use native backends. Desktop combines notifications, search, clipboard, device and media bursts, theme reload and a second output at 1.25×. Coalescing changes the amount of work per run. Auxiliary commits include outside click capture.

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

Median / nearest-rank P95 / maximum. Each panel had three first openings and 60 repeats, measured to observable keyboard focus including polling. Startup shows the first process and four same-session restarts with an intact OS cache. Mock startup includes separate in-process and observer timings. Pointer times cover 100 Mock motion callbacks to damaged commits. They exclude device, presentation and scanout delays. All samples retained.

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

## Resource lifetime and tradeoffs

- Within the clock, median CPU time fell from 465.05 to 279.49 ms. Daily now checks the actual front buffer before building another wallpaper scene. Scale resets, invalidations and image replacements still repaint. Other dirty changes can rebuild unrelated bars. A single damage rectangle may span unchanged pixels. Layer dismissal without viewporter still needs a full logical-size transparent buffer. A more complex region scheduler needs evidence from larger workloads.
- The mixed CJK workload renders 3,000 unique labels and a recurring label at 1.25×. Three-run median elapsed time in µs was 131548 → 145847. The median rose by 10.9% with overlapping ranges. After 2,048 labels the lowest observed mask count rose from 61 to 1,536. We kept the new bounds to avoid dropping the entire working set. The pixel sum remained 16,061,778,849. Label, mask and launcher caches now evict a cold batch under pressure. They have payload limits of 1 MiB, 4 MiB and 512 KiB respectively. This bounds retained data at the cost of recency bookkeeping. Hash storage, font mappings, active images and shaping internals are additional. The previous policy discarded all masks at 2,048 entries.
- Panel cycles 1, 6 and 21 ended with median PSS 14138 → 14998 → 15024 KiB, mapped SHM 284224 → 284224 → 284224 bytes, 34 → 34 → 34 FDs and 4 → 4 → 4 threads. Closing restored surface, subscription and match counts. A separate 900 s Daily observation had PSS 11389–11457 KiB, 4 threads, 34 FDs and 15 damaged commits. Longer sessions with real devices remain untested.
- Cargo release binary sizes were 11285744 → 11309864 bytes. Nix runtime closures measured separately with the pinned flake were 144559816 → 144588288 bytes.

## Reproduce

Build each revision, save its binaries, then use the same [harness](../../benchmarks/README.md) for both. In the test shell, set OUT to a unique directory name outside the checkout and REV to the source commit. The cache example uses the matching release build.

```sh
cargo build --locked --release --bin ses --example cache-pressure
cargo build --locked --example test-seat
for i in 1 2 3; do bash scripts/with-test-fonts.sh target/release/examples/cache-pressure; done
bash scripts/with-test-fonts.sh python3 benchmarks/latency.py > "$OUT-latency.json"
bash scripts/with-test-fonts.sh python3 benchmarks/run.py --revision "$REV" --out "$OUT-interactive" --cases pointer panels desktop sliders --rounds 3 --warmup 4
bash scripts/with-test-fonts.sh python3 benchmarks/run.py --revision "$REV" --out "$OUT" --cases clock minimal full daily waybar --seconds 300 --rounds 3 --warmup 10
bash scripts/with-test-fonts.sh python3 benchmarks/run.py --revision "$REV" --out "$OUT-stable" --cases daily --seconds 900 --rounds 1 --warmup 10
```
