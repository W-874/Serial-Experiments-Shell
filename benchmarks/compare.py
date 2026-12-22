"""Print an equal-workload Markdown comparison. Keep individual runs for diagnosis."""
import argparse
import collections
import json
from pathlib import Path
from statistics import median


def group(data):
    groups = collections.defaultdict(list)
    for run in data["runs"]:
        groups[run["case"]].append(run)
    expected = set(data["config"])
    for case, names in (("pointer", ["same", "sweep"]), ("sliders", ["audio", "brightness"])):
        if case in expected:
            expected.remove(case)
            expected.update(names)
    if set(groups) != expected or any(
        sorted(r["round"] for r in runs) != list(range(1, data["rounds"]+1))
        for runs in groups.values()
    ):
        raise SystemExit("Incomplete or duplicate rounds")
    return groups


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("before", type=Path)
    parser.add_argument("after", type=Path)
    args = parser.parse_args()
    data = [json.loads((root / "results.json").read_text()) for root in (args.before, args.after)]
    for key in ("sway", "os", "kernel", "arch", "cores", "cpu", "memoryKiB", "script",
                "config", "mockCustom", "fonts", "seconds", "warmup", "moves", "cycles",
                "rounds", "waybar"):
        if data[0].get(key) != data[1].get(key):
            raise SystemExit(f"Different {key}. Rerun with matching conditions.")
    a, b = map(group, data)
    print("# Median across independent rounds\n")
    print("|Case|Metric|" + "|".join(f"`{d['revision'][:12]}`" for d in data) + "|")
    print("|---|---|---:|---:|")
    for case in a:
        for key in ("pssKiB", "rssKiB", "privateKiB", "threads", "processes", "fds",
                    "cpuPct", "cpuNs", "voluntary", "involuntary", "dispatches",
                    "pointerMotions", "frameBuilds", "sceneBuilds", "draws", "frames",
                    "damagePixels", "auxiliary"):
            if not all(key in row for row in a[case]+b[case]):
                continue
            values = []
            for group_runs in (a[case], b[case]):
                fields = [r[key] for r in group_runs]
                values.append(median(f["mean"] if isinstance(f, dict) else f for f in fields))
            print(f"|{case}|{key}|{values[0]:.8g}|{values[1]:.8g}|")


if __name__ == "__main__":
    main()
