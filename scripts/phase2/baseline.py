"""Run the unmodified Phase 1 bench at f44dc07 with extra /proc columns.

Run this file from the detached Phase 1 worktree, within its test shell.
The original measurement, checks, scratch sessions and batch flags are retained.
"""
import hashlib
import json
from pathlib import Path
import subprocess
import sys


def main():
    revision = subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip()
    if not revision.startswith("f44dc07"):
        raise SystemExit("Use a detached f44dc07 worktree for the original binary and scripts")
    subprocess.run(["git", "diff", "--exit-code", "HEAD", "--", "scripts", "src", "crates",
                    "Cargo.toml", "Cargo.lock", "examples", "flake.nix"], check=True)
    sys.path.insert(0, str(Path.cwd() / "scripts"))
    import bench

    original = bench.sample
    measure = bench.measure

    def with_memory(pid):
        point = original(pid)
        root = Path("/proc") / str(pid)
        point["rssKiB"] = bench.proc_field(root / "smaps_rollup", "Rss")
        point["hwmKiB"] = bench.proc_field(root / "status", "VmHWM")
        point["threads"] = bench.proc_field(root / "status", "Threads")
        if point["threads"] != 1:
            raise RuntimeError("unexpected thread")
        return point

    def with_provenance(args, session, number, case):
        meta = args.out / "meta.json"
        data = json.loads(meta.read_text())
        data["scriptSha256"]["phase2/baseline.py"] = hashlib.sha256(Path(__file__).read_bytes()).hexdigest()
        meta.write_text(json.dumps(data, indent=2) + "\n")
        measure(args, session, number, case)

    bench.sample = with_memory
    bench.measure = with_provenance
    bench.main()


if __name__ == "__main__":
    main()
