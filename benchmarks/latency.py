"""Probe SES dispatch-to-commit time for isolated hover state changes."""
import argparse
import json
from pathlib import Path
import time

from run import FULL, Session, daily, digest, distribution, move, stamp


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, default=Path("target/release/ses"))
    parser.add_argument("--samples", type=int, default=100)
    parser.add_argument("--starts", type=int, default=5)
    args = parser.parse_args()
    if min(args.starts, args.samples) <= 0:
        parser.error("starts and samples must be positive")
    result = dict(start=stamp(), sha256=digest(args.binary.read_bytes()), mode="mock",
                  firstFrameUs=[], observedLaunchUs=[])
    with Session(args.binary) as s:
        daily.private_system_bus(s)
        s.seat()
        s.check_seat()
        s.swaymsg("seat seat0 cursor set 100 600")
        # Hold compositor, home and runtime constant across process restarts.
        for n in range(args.starts):
            if n:
                s.stop()
            start = time.monotonic_ns()
            state = s.start("--mock", "--fixed-time", config=FULL)
            result["observedLaunchUs"].append((time.monotonic_ns() - start) // 1000)
            result["firstFrameUs"].append(state["firstFrameUs"])
        if "pointerCommitUs" not in state:
            result["skipped"] = "Build does not expose pointerCommitUs"
        else:
            values = []
            move(s, [683])
            for i in range(args.samples):
                # Clear the previous frame callback before triggering another.
                time.sleep(.05)
                previous = s.ses("stats")
                move(s, [1350 if i % 2 == 0 else 683])
                state = s.wait(lambda st: st["pointerMotions"] > previous["pointerMotions"]
                               and st["frames"] > previous["frames"], "motion and damaged commit")
                if (state["pointerCommitUs"] is None
                        or state["pointerMotions"] != previous["pointerMotions"] + 1
                        or state["frames"] != previous["frames"] + 1):
                    raise RuntimeError("ambiguous motion-to-frame pairing")
                values.append(state["pointerCommitUs"])
            result["pointerCommitUs"] = distribution(values)
        s.stop()
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    main()
