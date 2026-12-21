"""Measure the temporary Fontconfig lookups independently of the SES process.

Each helper has exited before a long idle sample starts. wait4's ru_maxrss
is peak RSS of that child and is never added to the SES PSS.
"""
import argparse
import json
import os
from pathlib import Path
import subprocess
import time

from bench import FAMILIES, stamp
from headless import Session


def one(session, family):
    start = time.monotonic_ns()
    with subprocess.Popen(["fc-match", "--format=%{file}", "--", family], stdout=subprocess.PIPE,
                          env=session.env, cwd=session.root) as proc:
        font = Path(os.fsdecode(proc.stdout.read()))
        _, status, usage = os.wait4(proc.pid, 0)
        elapsed = time.monotonic_ns() - start
        proc.returncode = os.waitstatus_to_exitcode(status)
        if proc.returncode or not font.is_file():
            raise RuntimeError(f"cannot resolve {family}")
    return dict(family=family, file=font.name, elapsedNs=elapsed,
                cpuUs=round((usage.ru_utime + usage.ru_stime) * 1e6), peakRssKiB=usage.ru_maxrss)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--binary", type=Path, default=Path("target/release/ses"))
    parser.add_argument("--rounds", type=int, default=10)
    args = parser.parse_args()
    args.out.parent.mkdir(exist_ok=True, parents=True)
    with args.out.open("x") as stream:
        for n in range(1, args.rounds + 1):
            with Session(args.binary) as s:
                for family in FAMILIES.values():
                    point = dict(round=n, timestamp=stamp(), **one(s, family))
                    print(json.dumps(point, separators=(",", ":")), file=stream, flush=True)
