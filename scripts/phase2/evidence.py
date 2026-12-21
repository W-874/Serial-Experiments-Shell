"""Audit raw counters and create small reproducible archives (standard library only).

No shell commands or service connections. Archive only explicitly enumerated
result files, never a directory of logs, failures, temp files or screenshots.
"""
import argparse
import csv
import datetime as dt
import json
from pathlib import Path
import sys
import tempfile
import zipfile

from metrics import NS, summarize
from scenarios import GROUPS, validate

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from report import load, records, require

ROUNDS = range(1, 4)
STATIC = ("phase1", "mock")
DESKTOP = {"desktop1": ("dms", "original"), "desktop2": ("mock", "readonly", "native")}
PARTS = (*DESKTOP, *STATIC, "native")
DATA = Path("docs/phase2/data")


def manifest(part):
    """The exact files required per suite, relative to the suite directory."""
    if part in DESKTOP:
        for case in DESKTOP[part]:
            for n in ROUNDS:
                yield f"{n}-{case}/run.json"
                yield f"{n}-{case}/samples.csv"
        return
    yield "startup.jsonl"
    if part in STATIC:
        yield "startup-direct.jsonl"
        yield "font-cost.jsonl"
        for n in ROUNDS:
            for group in ("bar", "hub", "outputs"):
                root = f"raw/{n}-{group}"
                for name in ("complete", "meta.json", "runs.jsonl", "samples.csv"):
                    yield f"{root}/{name}"
            yield f"raw/{n}-outputs/cycles.jsonl"
    else:
        yield "meta.json"
        for n in ROUNDS:
            for group, cases in GROUPS.items():
                yield f"{n}-{group}/complete"
                for case in cases:
                    yield f"{n}-{group}/{case}/run.json"
                    yield f"{n}-{group}/{case}/samples.csv"
            yield f"{n}-outputs/cycles.jsonl"


def read_window(folder, case, n):
    run = json.loads((folder / "run.json").read_text())
    with (folder / "samples.csv").open(newline="") as f:
        points = [{k: int(v) for k, v in r.items()} for r in csv.DictReader(f)]
    require(run["round"] == n and run["case"] == case, f"{folder} mislabeled")
    require(run["warmupNs"] >= 60 * NS, f"{folder} missing warmup")
    require(dt.datetime.fromisoformat(run["start"]).utcoffset() == dt.timedelta(), "not UTC")
    for k, value in summarize(points, 300).items():
        require(run[k] == value, f"{folder} mismatched {k}")
    if case == "dms":
        return run
    require(run["processes"]["max"] == 1, f"{folder} unexpected process")
    a, b = run["initial"], run["final"]
    require(a["reloads"] == b["reloads"], f"{folder} changed config")
    for key in ("frames", "damagePixels", "auxiliary"):
        require(b[key] - a[key] == run[key] >= 0, f"{folder} {key}")
    probes = 1 + len(run.get("checkpoints", []))
    require(b["wakeups"] - a["wakeups"] - probes == run["dispatches"] >= 0, f"{folder} dispatch")
    return run


def desktop(root, part):
    runs = []
    for case in DESKTOP[part]:
        for n in ROUNDS:
            run = read_window(root / f"{n}-{case}", case, n)
            runs.append(run)
            if case == "dms":
                continue
            require(run["barOnly"] and not run["auxiliary"], "interactive desktop")
            live = case in ("readonly", "native")
            for state in (run["initial"], run["final"]):
                require(state["barOnly"] and state["surfaces"] == 1 and state["niri"] == live
                        and state["timers"]["minute"] and (state["width"], state["height"],
                        state["scale120"]) == (1366, 768, 120), "unexpected display or desktop")
                if case != "original":
                    mode = {"mock": "mock", "readonly": "readOnly", "native": "native"}[case]
                    require(state["mode"] == mode and state["subscriptions"] == 5 * int(live)
                            and state["connections"] == int(live), "unexpected adapters")
                if live:
                    require(state["hardwareReady"], "missing live observations")
    for key in ("binarySha256", "configSha256"):
        require(len({r[key] for r in runs if r["case"] != "dms"}) == 1, f"inconsistent {key}")
    return dict(runs=runs)


def native(root):
    meta = json.loads((root / "meta.json").read_text())
    require(not meta["smoke"] and (meta["warmup"], meta["seconds"], meta["cycles"]) == (60, 300, 100),
            "nonstandard or short matrix")
    runs, cycles = [], []
    for n in ROUNDS:
        for group, cases in GROUPS.items():
            for case in cases:
                run = read_window(root / f"{n}-{group}" / case, case, n)
                require(run["binarySha256"] == meta["binarySha256"], "build changed")
                for state in (run["initial"], run["final"]):
                    validate(case, state)
                events = [(r["tick"], r["players"]) for r in run["checkpoints"]]
                expected = [(i + tick, present) for i in range(0, 300, 60)
                            for tick, present in ((15, 0), (30, 1))]
                require(events == (expected if case == "churn" else []), "incomplete recovery")
                if case in ("standalone-paused", "standalone-closed"):
                    require(run["frames"] == run["damagePixels"] == 0, "unexpected redraw")
                if case == "standalone-closed":
                    require(run["threads"]["max"] == 1 and run["fds"]["min"] == run["fds"]["max"],
                            "standalone leak")
                runs.append(run)
        points = records(root / f"{n}-outputs/cycles.jsonl")
        require([(r["round"], r["cycle"]) for r in points] == [(n, i) for i in range(101)],
                "incomplete native cycles")
        require(all(r["timers"] == r["connections"] == r["surfaces"] == r["processes"] == 1
                    and r["subscriptions"] == 5 and r["matches"] == points[0]["matches"]
                    and r["pssKiB"] > 0 for r in points), "unreleased resource")
        cycles.extend(points)
    starts = records(root / "startup.jsonl")
    require([s["sample"] for s in starts] == list(range(1, 11)) and all(
        s["binarySha256"] == meta["binarySha256"] and s["observedReadyUs"] >= s["firstFrameUs"] > 0
        for s in starts), "incomplete native starts")
    return dict(runs=runs, meta=meta, cycles=cycles, starts=starts)


def static_matrix(root, part):
    # Reuse the original report's checks for the single-threaded matrices,
    # including paired font benchmarks, warmup, surface geometry and 100 cycles.
    meta, runs, cycles, starts, helpers = load(root / "raw", root / "startup.jsonl")
    require(meta.get("phase", 1) == (1 if part == "phase1" else 2), "wrong benchmark version")
    require(len(runs) == 27 and len(cycles) == 303, "incomplete static matrix")
    for n in ROUNDS:
        for group in ("bar", "hub", "outputs"):
            with (root / f"raw/{n}-{group}/samples.csv").open(newline="") as stream:
                points = {}
                for row in csv.DictReader(stream):
                    case = row.pop("case")
                    require(int(row.pop("round")) == n, "wrong round")
                    values = {k: int(v) for k, v in row.items()}
                    values.setdefault("processes", 1)  # Original sampler asserts no children.
                    points.setdefault(case, []).append(values)
            for case, rows in points.items():
                run, = [r for r in runs if (r["round"], r["case"]) == (n, case)]
                data = summarize(rows, 300, phase1=part == "phase1")
                require(data["threads"]["max"] == data["processes"]["max"] == 1, "unexpected worker")
                require(data["pssKiB"]["max"] == run["pssPeakKiB"], "PSS mismatch")
                if part == "mock":
                    for state in (run["initial"], run["final"]):
                        services = state["services"]
                        require(services["mode"] == ("readOnly" if case == "niri" else "mock")
                                and services["subscriptions"] == services["matches"] == 0, "real observer")
                run.update(data)
    return dict(runs=runs, meta=meta, cycles=cycles, starts=starts, helpers=helpers)


def verify(root, part):
    for name in manifest(part):
        file = root / name
        require(file.is_file() and not file.is_symlink(), f"missing regular file {name}")
        if name.endswith("complete"):
            require(file.stat().st_size == 0, f"unexpected marker {name}")
    if part in DESKTOP:
        return desktop(root, part)
    if part in STATIC:
        return static_matrix(root, part)
    return native(root)


def unpack(data, part):
    # No extractall or archive-chosen output paths.
    with tempfile.TemporaryDirectory(prefix="ses-review-") as tmp, zipfile.ZipFile(data / f"{part}.zip") as z:
        expected = sorted(manifest(part))
        require(sorted(z.namelist()) == expected, f"{part} unexpected files")
        for name in expected:
            f = Path(tmp) / name
            f.parent.mkdir(parents=True, exist_ok=True)
            require(z.getinfo(name).file_size < 2_000_000, "oversized input")
            f.write_bytes(z.read(name))
        return verify(Path(tmp), part)


def pack(root, part, data):
    validated = verify(root, part)
    data.mkdir(parents=True, exist_ok=True)
    dest = data / f"{part}.zip"
    with zipfile.ZipFile(dest, "x") as z:
        for name in sorted(manifest(part)):
            z.writestr(zipfile.ZipInfo(name), (root / name).read_bytes(), compress_type=zipfile.ZIP_DEFLATED)
    require(unpack(data, part) == validated, "archive changed after verification")
    return validated


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("part", choices=PARTS)
    parser.add_argument("--data", type=Path, default=DATA)
    parser.add_argument("--pack", type=Path, metavar="RAW_DIRECTORY")
    args = parser.parse_args()
    result = pack(args.pack, args.part, args.data) if args.pack else unpack(args.data, args.part)
    print(args.part, len(result["runs"]), "complete windows")
