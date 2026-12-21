"""Opt-in, reversible measurement window for the user's systemd-managed DMS.

No enable, disable, masking, service file edits or broad process matching.
Do not use while relying on DMS for locking, notifications or other services.
"""
import argparse
import os
from pathlib import Path
import signal
import subprocess
import time

from dms import group, pids
from metrics import stamp


def systemctl(*args):
    return subprocess.check_output(["systemctl", "--user", *args, "dms.service"],
                                   timeout=40, text=True).strip()


def check_session():
    for key, value in [("Active", "true"), ("LockedHint", "false")]:
        observed = subprocess.check_output([
            "busctl", "--system", "get-property", "org.freedesktop.login1",
            "/org/freedesktop/login1/session/auto", "org.freedesktop.login1.Session", key
        ], text=True, timeout=5).strip()
        if observed != f"b {value}":
            raise SystemExit("Requires an unlocked foreground session")
    if not os.environ.get("WAYLAND_DISPLAY"):
        raise SystemExit("No Wayland display")


def inspect_group():
    check_session()
    root = group()
    processes = pids(root)
    names = sorted((Path("/proc") / str(i) / "comm").read_text().strip() for i in processes)
    if names != [".dms-wrapped", ".quickshell-wra"]:
        raise SystemExit("Expected only DMS and Quickshell in this unit")
    for prop in ["RequiredBy", "BoundBy", "ConsistsOf", "PropagatesStopTo"]:
        if systemctl("show", "--property", prop, "--value"):
            raise SystemExit("Other units could be affected")
    return root, processes


def stop_child(child):
    if child.poll() is None:
        os.killpg(child.pid, signal.SIGINT)
        try:
            child.wait(timeout=10)
        except subprocess.TimeoutExpired:
            os.killpg(child.pid, signal.SIGTERM)
            child.wait(timeout=10)


def measure(command, root, processes):
    systemctl("stop")
    if (systemctl("show", "--property", "ActiveState", "--value") != "inactive"
            or any(Path(f"/proc/{pid}").exists() for pid in processes)
            or (root.exists() and pids(root))):
        raise RuntimeError("DMS still running, no SES sample taken")
    print(stamp(), "DMS inactive, both original processes gone", flush=True)
    child = subprocess.Popen(command, start_new_session=True)
    try:
        while child.poll() is None:
            if root.exists() and pids(root):
                raise RuntimeError("DMS returned during the measurement")
            try:
                child.wait(timeout=1)
            except subprocess.TimeoutExpired:
                pass
        return child.returncode
    finally:
        stop_child(child)


def interrupted(signum, _frame):
    raise SystemExit(128 + signum)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--stop-dms", action="store_true",
                        help="temporarily stop dms.service and restore it on exit")
    parser.add_argument("command", nargs=argparse.REMAINDER)
    args = parser.parse_args()
    command = args.command[1:] if args.command[:1] == ["--"] else args.command
    root, processes = inspect_group()
    if not args.stop_dms or not command:
        print("Preflight OK. No change made.")
        return
    for sig in [signal.SIGINT, signal.SIGHUP, signal.SIGTERM]:
        signal.signal(sig, interrupted)
    try:
        raise SystemExit(measure(command, root, processes))
    finally:
        for sig in [signal.SIGINT, signal.SIGHUP, signal.SIGTERM]:
            signal.signal(sig, signal.SIG_IGN)
        systemctl("start")
        for _ in range(100):
            if len(pids(group())) >= 2:
                print(stamp(), "dms.service restored and active", flush=True)
                break
            time.sleep(0.1)
        else:
            raise RuntimeError("Check dms.service startup")


if __name__ == "__main__":
    main()
