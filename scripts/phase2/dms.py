"""Observe the running DMS cgroup. Never start, stop, or configure it here."""
import argparse
from pathlib import Path
import subprocess
import time

from metrics import Counter, collect, record, stamp, summarize


def group():
    def prop(name):
        return subprocess.check_output(["systemctl", "--user", "show", "dms.service",
                                        "--property", name, "--value"], text=True).strip()

    value = prop("ControlGroup")
    if prop("ActiveState") != "active" or not value.endswith("/dms.service"):
        raise RuntimeError("dms.service is not running as a user unit")
    return Path("/sys/fs/cgroup") / value.lstrip("/")


def pids(root):
    return sorted(int(pid) for file in root.rglob("cgroup.procs")
                  for pid in file.read_text().splitlines())


def cpu(root):
    return 1000 * int(next(line for line in (root / "cpu.stat").read_text().splitlines()
                           if line.startswith("usage_usec ")).split()[1])


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--round", type=int, choices=[1, 2, 3])
    args = parser.parse_args()
    root = group()
    identity = root.stat().st_ino
    for n in [args.round] if args.round else range(1, 4):
        folder = args.out / f"{n}-dms"
        if (folder / "run.json").exists():
            continue
        folder.mkdir(parents=True)
        start = stamp()
        print(start, "DMS", n, "warmup 60s", flush=True)
        warm = time.monotonic_ns()
        time.sleep(60)
        warmed = time.monotonic_ns() - warm
        counter = Counter(lambda: pids(root), lambda: cpu(root))
        samples = collect(counter, 300, folder / "samples.csv")
        if group().stat().st_ino != identity or warmed < 60_000_000_000:
            raise RuntimeError("DMS service restarted or insufficient warmup")
        metrics = summarize(samples, 300)
        print(stamp(), metrics, flush=True)
        record(folder, dict(case="dms", round=n, start=start, warmupNs=warmed, **metrics))


if __name__ == "__main__":
    main()
