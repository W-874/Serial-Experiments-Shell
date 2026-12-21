"""Measure fresh full-Bar processes, with and without an input-capable seat.

The host page cache is never cleared. firstFrameUs ends at the first content
commit inside SES. It is neither a cold-boot figure nor display latency.
"""
import argparse
import hashlib
import json
from pathlib import Path
import time

from bench import FAMILIES, sample, stamp
from headless import Session


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, default=Path("target/release/ses"))
    parser.add_argument("--pairs", type=int, default=10)
    parser.add_argument("--direct", action="store_true",
                        help="declare the same system files by absolute path in test TOML")
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    digest = hashlib.sha256(args.binary.read_bytes()).hexdigest()
    args.out.parent.mkdir(parents=True, exist_ok=True)
    with args.out.open("x") as output:
        for iteration in range(args.pairs):
            for devices in [iteration % 2 == 0, iteration % 2 == 1]:
                with Session(args.binary) as s:
                    if devices:
                        s.seat()
                        s.swaymsg("seat seat0 cursor set 100 600")
                    config = ""
                    if args.direct:
                        config = "[theme]\n"
                        for option, family in zip(("font", "cjkFont", "iconFont"), FAMILIES.values()):
                            path = s.run("fc-match", "--format=%{file}", "--", family)
                            config += f"{option} = {json.dumps(path)}\n"
                    start = s.start("--mock", "--fixed-time", config=config)
                    time.sleep(1)
                    point = sample(s.daemon.pid)
                    assert s.ses("stats")["frames"] == 1
                    result = dict(
                        binarySha256=digest, direct=args.direct,
                        sample=iteration + 1, seat=devices, timestamp=stamp(),
                        firstFrameUs=start["firstFrameUs"], **point,
                    )
                    print(json.dumps(result, separators=(",", ":")), file=output, flush=True)
                    print(f"{iteration + 1} seat={devices} first frame {start['firstFrameUs']} µs", flush=True)


if __name__ == "__main__":
    main()
