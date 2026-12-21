"""Measure a real, otherwise untouched Wayland desktop without taking screenshots."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import time

from coexist import desktop
from metrics import Counter, collect, record, stamp, summarize

FLAGS = {"original": ["--mock"], "mock": ["--mock"], "readonly": ["--read-only"], "native": []}


def check_inactive():
    state = subprocess.check_output(["systemctl", "--user", "show", "dms.service",
                                     "--property", "ActiveState", "--value"], text=True)
    if state.strip() != "inactive":
        raise RuntimeError("dms.service must be inactive for this desktop comparison")


def boundary(program, case):
    data = json.loads(subprocess.check_output([program, "stats"], timeout=3))
    output, = data["outputs"]
    if (data["panel"] is not None or data["keyboardFocus"] or output["surfaces"] != 1
            or not output["bar"] or output["bar"]["height"] != 26 or not data["timers"]["minute"]
            or data["niri"] != (case in ("readonly", "native"))):
        raise RuntimeError("unexpected desktop state")
    # Whitelist scalar fields. No titles, names, IDs or service metadata.
    out = {k: data[k] for k in ("timers", "wakeups", "frames", "auxiliary", "damagePixels",
                                "firstFrameUs", "reloads", "niri")}
    out.update({k: output[k] for k in ("width", "height", "slots", "shmBytes", "surfaces")})
    out["scale120"] = output["bar"]["scale120"]
    if case != "original":
        out["subscriptions"] = data["services"]["subscriptions"]
        if bool(out["subscriptions"]) != (case != "mock"):
            raise RuntimeError("service demand mismatch")
    return out


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, required=True)
    parser.add_argument("--case", choices=list(FLAGS), required=True)
    parser.add_argument("--config", type=Path, default=Path("examples/full.toml"))
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--round", type=int, choices=[1, 2, 3])
    args = parser.parse_args()
    program = args.binary.resolve(strict=True)
    config = args.config.resolve(strict=True)
    binary_hash = hashlib.sha256(program.read_bytes()).hexdigest()
    config_hash = hashlib.sha256(config.read_bytes()).hexdigest()
    todo = []
    for n in [args.round] if args.round else range(1, 4):
        folder = args.out / f"{n}-{args.case}"
        if not (folder / "run.json").exists():
            todo.append((n, folder))
    if not todo:
        return
    check_inactive()
    with desktop(program, config, *FLAGS[args.case]) as (instance, _):
        for n, folder in todo:
            check_inactive()
            folder.mkdir(parents=True)
            start = stamp()
            print(start, args.case, n, "warmup 60s", flush=True)
            warm = time.monotonic_ns()
            time.sleep(60)
            warmed = time.monotonic_ns() - warm
            initial = boundary(program, args.case)
            samples = collect(Counter.ses(instance.pid), 300, folder / "samples.csv")
            final = boundary(program, args.case)
            check_inactive()
            metrics = summarize(samples, 300)
            if (instance.poll() is not None or warmed < 60_000_000_000
                    or any(initial[k] != final[k] for k in ("width", "height", "scale120", "reloads"))):
                raise RuntimeError("measurement interrupted")
            deltas = {k: final[k] - initial[k] for k in ("frames", "damagePixels", "auxiliary")}
            deltas["dispatches"] = final["wakeups"] - initial["wakeups"] - 1
            print(stamp(), metrics, deltas, flush=True)
            record(folder, dict(case=args.case, round=n, start=start, warmupNs=warmed,
                                binarySha256=binary_hash, configSha256=config_hash,
                                initial=initial, final=final, **deltas, **metrics))


if __name__ == "__main__":
    main()
