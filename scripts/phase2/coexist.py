"""Briefly connect to the current Wayland display without mapping any layer.

Do not call grim, inspect other clients, open a panel or inject input here.
"""
import argparse
from contextlib import contextmanager
import fcntl
import json
import os
from pathlib import Path
import re
import subprocess
import time


@contextmanager
def desktop(program, config, *flags):
    display = os.environ["WAYLAND_DISPLAY"]
    if not re.fullmatch("[a-zA-Z0-9._-]+", display):
        raise SystemExit("Use a named Wayland socket for this check")
    folder = Path(os.environ["XDG_RUNTIME_DIR"]) / f"ses-{display}"
    sock = folder / "v1.sock"
    events = folder / "v1.events"
    if folder.is_symlink() or any(p.exists() or p.is_symlink() for p in [sock, events]):
        raise SystemExit("Skipped. Existing SES runtime path, leave it untouched")
    instance = subprocess.Popen([program, "daemon", "--config", config, *flags])
    tracked = {}
    try:
        for _ in range(200):
            if instance.poll() is not None:
                raise RuntimeError("daemon exited")
            if sock.is_socket():
                tracked = {path: path.stat().st_ino for path in (sock, events) if path.is_socket()}
                state = json.loads(subprocess.check_output([program, "stats"], timeout=3))
                if state["outputs"]:
                    break
            time.sleep(0.025)
        else:
            raise RuntimeError("no output detected")
        yield instance, state
    finally:
        if (instance.poll() is None and events in tracked and sock.is_socket()
                and sock.stat().st_ino == tracked.get(sock)):
            try:
                subprocess.run([program, "quit"], timeout=3, check=True, stdout=subprocess.DEVNULL)
                instance.wait(timeout=3)
            except subprocess.SubprocessError:
                pass
        if instance.poll() is None:
            instance.terminate()
            instance.wait(timeout=5)
        # Older releases leave sockets behind on SIGTERM. Only unlink the exact
        # inodes observed while our own child held the per-display directory lock.
        if any(path.is_socket() for path in tracked):
            fd = os.open(folder, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW)
            try:
                fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
                for path, inode in tracked.items():
                    if path.is_socket() and not path.is_symlink() and path.stat().st_ino == inode:
                        path.unlink()
            finally:
                os.close(fd)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, default=Path("target/release/ses"))
    parser.add_argument("--phase1", action="store_true")
    args = parser.parse_args()
    program = args.binary.resolve(strict=True)
    config = Path("examples/standalone.toml").resolve(strict=True)
    with desktop(program, config, "--mock" if args.phase1 else "--read-only") as (_, state):
        time.sleep(2)
        final = json.loads(subprocess.check_output([program, "stats"], timeout=3))
        for st in (state, final):
            assert st["frames"] == st["auxiliary"] == 0
            assert st["panel"] is None and not st["keyboardFocus"] and not st["niriListening"]
            assert not any(st["timers"].values()) and st["outputs"]
            assert all(o["surfaces"] == o["shmBytes"] == 0 for o in st["outputs"])
            if not args.phase1:
                assert st["services"]["subscriptions"] == 0
        print("Standalone coexistence OK", [(o["width"], o["height"]) for o in final["outputs"]])


if __name__ == "__main__":
    main()
