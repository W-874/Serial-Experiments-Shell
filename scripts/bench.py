"""Reproducible Linux process-tree measurements for DESIGN §09.

The compositor is a parent outside the SES tree. Never inspect the user's
session. Use a dedicated system for comparative measurements across builds.
"""
import argparse
import csv
import datetime as dt
import hashlib
import json
import os
from pathlib import Path
import platform
import statistics
import subprocess
import time

from headless import Session

EMPTY = "[bar]\nleft=[]\ncenter=[]\nright=[]\n"
FAMILIES = {"SES_FONT": "JetBrains Mono", "SES_CJK_FONT": "Noto Sans CJK SC",
            "SES_ICON_FONT": "JetBrainsMono Nerd Font"}


def system_fonts(session):
    """Record the choices in the disposable session, outside the sample window."""
    result = {}
    for key, family in FAMILIES.items():
        override = session.env.get(key)
        if override and Path(override).is_file():
            path = Path(override)
            source = key
        else:
            path = Path(session.run("fc-match", "--format=%{file}", "--", family))
            source = "fc-match"
        result[family] = dict(file=path.name, source=source,
                              sha256=hashlib.sha256(path.read_bytes()).hexdigest())
    return result


def stamp():
    return dt.datetime.now(dt.timezone.utc).isoformat(timespec="seconds")


def version(*command):
    return subprocess.check_output(command, text=True).strip()


def proc_field(path, name):
    return int(next(line for line in path.read_text().splitlines()
                    if line.startswith(name + ":")).split()[1])


def sample(pid):
    """Reject runs if the no-helpers or single-thread invariant changes.

    The mock and niri-only matrix deliberately has no device workers.
    scripts/phase2/native_bench.py measures the whole multithreaded process.
    """
    proc = Path("/proc") / str(pid)
    tasks = list((proc / "task").iterdir())
    if len(tasks) != 1 or (tasks[0] / "children").read_text().strip():
        raise RuntimeError("unexpected SES helper or worker; need tree aggregation")
    stat = (proc / "schedstat").read_text().split()
    return dict(
        monotonicNs=time.monotonic_ns(),
        bootNs=time.clock_gettime_ns(time.CLOCK_BOOTTIME),
        rssKiB=proc_field(proc / "smaps_rollup", "Rss"),
        hwmKiB=proc_field(proc / "status", "VmHWM"),
        threads=len(tasks), processes=1,
        pssKiB=proc_field(proc / "smaps_rollup", "Pss"),
        cpuNs=int(stat[0]),
        voluntary=proc_field(proc / "status", "voluntary_ctxt_switches"),
        involuntary=proc_field(proc / "status", "nonvoluntary_ctxt_switches"),
        fds=len(list((proc / "fd").iterdir())),
    )


def write_record(out, name, data):
    with (out / name).open("a") as stream:
        stream.write(json.dumps(data, ensure_ascii=False, separators=(",", ":")) + "\n")


def measure(args, session, number, case):
    pid = session.daemon.pid
    if case in ("empty", "playing", "single", "niri"):
        meta = args.out / "meta.json"
        data = json.loads(meta.read_text())
        choices = system_fonts(session)
        if "fonts" in data and data["fonts"] != choices:
            raise RuntimeError("font selection changed during benchmark")
        data["fonts"] = choices
        meta.write_text(json.dumps(data, indent=2) + "\n")
    print(stamp(), f"round {number} {case} warmup {args.warmup}s", flush=True)
    time.sleep(args.warmup)
    start = stamp()
    # Diagnostics only at boundaries. procfs sampling doesn't send events to SES.
    initial = session.ses("stats")
    series = [sample(pid)]
    for tick in range(1, args.duration + 1):
        at = series[0]["monotonicNs"] + tick * 1_000_000_000
        time.sleep(max(0, (at - time.monotonic_ns()) / 1e9))
        series.append(sample(pid))
    final = session.ses("stats")
    with (args.out / "samples.csv").open("a") as stream:
        writer = csv.writer(stream, lineterminator="\n")
        if stream.tell() == 0:
            writer.writerow(["round", "case", *series[0]])
        writer.writerows([number, case, *point.values()] for point in series)
    elapsed = series[-1]["monotonicNs"] - series[0]["monotonicNs"]
    cpu = series[-1]["cpuNs"] - series[0]["cpuNs"]
    peak_cpu = max(100 * (b["cpuNs"] - a["cpuNs"]) / (b["monotonicNs"] - a["monotonicNs"])
                   for a, b in zip(series, series[1:]))
    memory = [row["pssKiB"] for row in series]
    result = dict(
        round=number, case=case, start=start, elapsedNs=elapsed,
        pssMeanKiB=round(statistics.mean(memory), 2), pssPeakKiB=max(memory),
        cpuNs=cpu, cpuPct=round(100 * cpu / elapsed, 6), peakCpuPct=round(peak_cpu, 6),
        voluntary=series[-1]["voluntary"] - series[0]["voluntary"],
        involuntary=series[-1]["involuntary"] - series[0]["involuntary"],
        # "stats" returns the dispatch count before its own dispatch completes.
        dispatches=final["wakeups"] - initial["wakeups"] - 1,
        frames=final["frames"] - initial["frames"],
        damagePixels=final["damagePixels"] - initial["damagePixels"],
        auxiliary=final["auxiliary"] - initial["auxiliary"],
        initial=initial, final=final,
    )
    write_record(args.out, "runs.jsonl", result)
    print(stamp(), case, {k: result[k] for k in ("pssMeanKiB", "cpuPct", "dispatches", "frames")}, flush=True)
    assert session.daemon.poll() is None and initial["reloads"] == final["reloads"]
    assert elapsed >= args.duration * 1_000_000_000
    for check in (initial, final):
        assert len(check["outputs"]) == (2 if case == "dual" else 1)
        assert check["keyboardFocus"] == (case in ("playing", "paused"))
        assert (check["panel"] == "clock") == (case in ("playing", "paused"))
        assert check["playing"] == (case == "playing")
        assert check["niri"] == (case == "niri")
        assert check["services"]["mode"] == ("readOnly" if case == "niri" else "mock")
        assert check["services"]["subscriptions"] == 0
        assert check["timers"]["minute"] == (case != "empty")
        assert check["timers"]["progress"] == (case == "playing")


def stress(args, s, number):
    # Wait for mapping and actual canvas allocation, not just for acceptance
    # of the command. Close only after the panel has a real shm buffer.
    for cycle in range(args.cycles + 1):
        if cycle:
            s.ses("open", "hub")
            s.wait(lambda st: st["outputs"][0]["panel"] and
                   st["outputs"][0]["surfaces"] == 3 and
                   st["outputs"][0]["slots"] >= 3, "hub buffers")
            time.sleep(0.05)
            s.ses("close")
            s.wait(lambda st: st["outputs"][0]["surfaces"] == 1, "surface disposal")
            time.sleep(0.05)
        status = s.ses("stats")
        out = status["outputs"][0]
        assert out["panel"] is None and out["surfaces"] == 1
        assert not status["playing"] and not status["niriListening"]
        assert sum(status["timers"].values()) == 1
        write_record(args.out, "cycles.jsonl", dict(
            round=number, cycle=cycle, **sample(s.daemon.pid),
            slots=out["slots"], shmBytes=out["shmBytes"], surfaces=out["surfaces"],
            glyphs=status["glyphs"], progress=status["timers"]["progress"],
            timers=sum(status["timers"].values()), niriListening=status["niriListening"],
        ))
    print(stamp(), f"{args.cycles} full open-close cycles done", flush=True)


def bar_round(args, number):
    with Session(args.binary) as s:
        s.seat()
        s.swaymsg("seat seat0 cursor set 100 600")
        s.start("--mock", config=EMPTY)
        measure(args, s, number, "empty")
        s.change("")
        measure(args, s, number, "full")
    niri_round(args, number)


def hub_round(args, number):
    with Session(args.binary) as s:
        s.seat()
        s.swaymsg("seat seat0 cursor set 100 600")
        s.start("--mock")
        s.ses("open", "hub")
        s.wait(lambda st: st["playing"] and st["keyboardFocus"] and st["outputs"][0]["panel"], "playing hub")
        measure(args, s, number, "playing")
        s.click(608, 65)
        s.swaymsg("seat seat0 cursor set 100 600")
        s.wait(lambda st: not st["timers"]["progress"] and st["panel"] == "clock", "paused hub")
        measure(args, s, number, "paused")
        s.ses("close")
        s.wait(lambda st: st["outputs"][0]["surfaces"] == 1, "close")
        measure(args, s, number, "closed")


def outputs_round(args, number):
    with Session(args.binary) as s:
        s.seat()
        s.swaymsg("seat seat0 cursor set 100 600")
        s.start("--mock")
        measure(args, s, number, "single")
        s.add_monitor()
        measure(args, s, number, "dual")
        s.unplug()
        measure(args, s, number, "unplugged")
        stress(args, s, number)


def niri_round(args, number):
    with Session(args.binary) as s:
        s.seat()
        s.swaymsg("seat seat0 cursor set 100 600")
        s.nest_niri()
        s.spawn("foot", "--config=/dev/null", "--title=SES-Idle", "sleep", "infinity")
        # --mock must never connect to a real compositor IPC. Observe only
        # the nested niri stream here. The live full bar gets its own matrix.
        s.start("--read-only", config="[bar]\nright=[]")
        s.wait(lambda st: st["niri"] and st["outputs"][0]["hasTitle"], "live niri workspaces")
        measure(args, s, number, "niri")


BATCHES = {"bar": bar_round, "hub": hub_round, "outputs": outputs_round}


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, default=Path("target/release/ses"))
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--warmup", type=int, default=60)
    parser.add_argument("--duration", type=int, default=300)
    parser.add_argument("--rounds", type=int, default=3)
    parser.add_argument("--cycles", type=int, default=100)
    parser.add_argument("--batch", choices=BATCHES, help="run one complete process group")
    parser.add_argument("--round", type=int, help="select one round (1-based)")
    args = parser.parse_args()
    if min(args.warmup, args.duration, args.cycles, args.rounds) <= 0 or (
        args.round is not None and not 1 <= args.round <= args.rounds
    ):
        parser.error("invalid round or duration")
    root = args.out
    metadata = {
        "phase": 2,
        "kernel": platform.release(), "arch": platform.machine(),
        "cpu": next(l.split(":")[1].strip() for l in Path("/proc/cpuinfo").read_text().splitlines()
                    if l.startswith("model name")),
        "cpus": os.cpu_count(), "memTotalKiB": proc_field(Path("/proc/meminfo"), "MemTotal"),
        "os": platform.freedesktop_os_release().get("BUILD_ID"),
        "sway": version("sway", "--version"), "niri": version("niri", "--version"),
        "rustc": version("rustc", "--version"), "cargo": version("cargo", "--version"),
        "revision": version("git", "rev-parse", "HEAD"),
        "sourceChanges": version("git", "status", "--porcelain", "--", "Cargo.*", "src", "crates"),
        "binaryBytes": args.binary.stat().st_size,
        "binarySha256": hashlib.sha256(args.binary.read_bytes()).hexdigest(),
        "scriptSha256": {p.name: hashlib.sha256(p.read_bytes()).hexdigest()
                         for p in (Path(__file__), Path(__file__).with_name("headless.py"))},
        "flags": {k: str(v) for k, v in vars(args).items() if k not in ("out", "batch", "round")},
    }
    for n in range(1, args.rounds + 1):
        if args.round is not None and args.round != n:
            continue
        for batch, run in BATCHES.items():
            if args.batch and args.batch != batch:
                continue
            args.out = root / f"{n}-{batch}"
            args.out.mkdir(exist_ok=False, parents=True)
            info = dict(metadata, start=stamp(), round=n, batch=batch)
            (args.out / "meta.json").write_text(json.dumps(info, indent=2) + "\n")
            run(args, n)


if __name__ == "__main__":
    main()
