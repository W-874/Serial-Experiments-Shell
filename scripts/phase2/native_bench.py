"""Phase 2 X280 measurements, isolated Wayland seat, real local readers.

Only explicit --host-read-only connects to the machine's local Pulse and
system D-Bus. The full daemon is write-capable, but the benchmark issues no
device commands and never clicks on a control. All media events come from
a private mpv with null output on a private D-Bus.
"""
import argparse
from contextlib import contextmanager
import hashlib
import json
import os
from pathlib import Path
import platform
import socket
import subprocess
import time

from live import attach_readers, ready
from metrics import Counter, NS, collect, record, stamp, summarize
from test_media import private_session_bus, start_player, mpv_property
from headless import Session, until

from scenarios import GROUPS, validate

MANIFEST = [Path(__file__), *(Path(__file__).with_name(f"{name}.py")
                              for name in ("metrics", "live", "test_media", "scenarios")),
            Path("scripts/headless.py"), Path("examples/full.toml"), Path("examples/media.toml")]


def pause(s, value):
    # Only address the player started by this temporary harness.
    if s.mpv_socket.parent != s.root or s.root != Path(s.tempdir.name):
        raise RuntimeError("not our mpv")
    with socket.socket(socket.AF_UNIX) as conn:
        conn.settimeout(3)
        conn.connect(str(s.mpv_socket))
        conn.sendall(json.dumps({"command": ["set_property", "pause", value]}).encode() + b"\n")
        assert json.loads(conn.makefile().readline())["error"] == "success"
    until(lambda: mpv_property(s, "pause") == value, message="test audio state")


def view(s):
    data = s.ses("stats")
    state = data["services"]
    # Avoid all names, titles, paths, device levels and local network details.
    return dict(
        mode=state["mode"], subscriptions=state["subscriptions"], matches=state["matches"],
        connections=state["connections"], calls=state["calls"], reconnects=state["reconnects"],
        media=state["media"]["status"], hasTrack=state["media"]["hasTrack"],
        mediaCount=state["media"]["count"], hardwareReady=ready(data),
        hub=data["panel"] == "clock", focused=data["keyboardFocus"],
        outputs=sorted([o["width"], o["height"]] for o in data["outputs"]),
        bars=sum(o["bar"] is not None for o in data["outputs"]),
        slots=sum(o["slots"] for o in data["outputs"]),
        shmBytes=sum(o["shmBytes"] for o in data["outputs"]),
        surfaces=sum(o["surfaces"] for o in data["outputs"]),
        **{k: data[k] for k in ("niri", "niriListening", "timers", "playing", "frames", "wakeups",
                                 "damagePixels", "auxiliary", "glyphs", "reloads", "firstFrameUs")},
    )


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


@contextmanager
def display(args, *, niri=False, standalone=False):
    with Session(args.binary) as s:
        s.seat()
        s.swaymsg("seat seat0 cursor set 100 600")
        if niri:
            s.nest_niri()
            s.spawn("foot", "--config=/dev/null", "--title=SES-Idle", "sleep", "infinity")
        private_session_bus(s)
        attach_readers(s)
        config = Path("examples/media.toml" if standalone else "examples/full.toml").read_text()
        if standalone:
            s.config.write_text(config)
            s.daemon = s.spawn(s.binary, "daemon", "--config", s.config)
            s.socket("ses-*/v1.sock", s.daemon)
            s.wait(lambda st: st["outputs"] and not st["services"]["subscriptions"], "standalone")
        else:
            s.start(*(["--read-only"] if niri else []), config=config)
            s.wait(lambda st: ready(st) and (not niri or st["niri"] and st["outputs"][0]["hasTitle"]),
                   "all hardware observers")
        yield s
        s.stop()


def await_player(s, playing):
    s.wait(lambda st: st["services"]["media"]["hasTrack"] and st["playing"] == playing and
           st["timers"]["progress"] == playing and st["keyboardFocus"] and st["outputs"][0]["panel"],
           "mapped private player")


def open_player(s, paused):
    s.ses("open", "hub")
    await_player(s, not paused)


def close_player(s):
    s.ses("close")
    s.wait(lambda st: st["panel"] is None and not st["keyboardFocus"] and
           st["services"]["media"]["status"] == "disabled" and not st["timers"]["progress"] and
           not any(o["panel"] for o in st["outputs"]), "close and unsubscribe")


def measure(args, s, case, tick=None):
    folder = args.folder / case
    folder.mkdir()
    start = stamp()
    print(start, args.n, case, "warmup", args.warm, flush=True)
    before = time.monotonic_ns()
    time.sleep(args.warm)
    warmed = time.monotonic_ns() - before
    initial = view(s)
    validate(case, initial)
    counter = Counter.ses(s.daemon.pid)
    samples = collect(counter, args.seconds, folder / "samples.csv", tick)
    final = view(s)
    validate(case, final)
    assert s.daemon.poll() is None and warmed >= args.warm * NS
    assert initial["reloads"] == final["reloads"]
    metrics = summarize(samples, args.seconds)
    deltas = {k: final[k] - initial[k] for k in ("frames", "damagePixels", "auxiliary")}
    checkpoints = tick.events if tick else []
    # Reading stats adds one dispatch per observation. Churn checkpoints are
    # intentional and are excluded from the count but not from CPU time.
    deltas["dispatches"] = final["wakeups"] - initial["wakeups"] - 1 - len(checkpoints)
    assert min(deltas.values()) >= 0
    if case.startswith("standalone-") and case != "standalone-playing":
        assert deltas["frames"] == 0
    if case == "standalone-closed":
        assert metrics["threads"]["max"] == 1 and metrics["fds"]["min"] == metrics["fds"]["max"]
    record(folder, dict(case=case, round=args.n, start=start, warmupNs=warmed, binarySha256=args.digest,
                        initial=initial, final=final, checkpoints=checkpoints, **deltas, **metrics))
    print(stamp(), case, "mean KiB", metrics["pssKiB"]["mean"], "CPU %", metrics["cpuPct"], deltas, flush=True)


def stress(args, s):
    counter = Counter.ses(s.daemon.pid)
    reference = view(s)
    with (args.folder / "cycles.jsonl").open("x") as out:
        for cycle in range(args.cycles + 1):
            if cycle:
                open_player(s, paused=True)
                s.wait(lambda st: st["outputs"][0]["slots"] >= 3, "mapped buffers")
                time.sleep(0.05)
                close_player(s)
                s.wait(lambda st: st["services"]["matches"] == reference["matches"] and
                       st["services"]["connections"] == 1, "release media bus and observers")
                time.sleep(0.05)
            st = view(s)
            validate("unplugged", st)
            point = counter.sample()
            keep = {k: st[k] for k in ("surfaces", "slots", "shmBytes", "subscriptions", "matches",
                                       "connections", "glyphs", "reconnects", "calls")}
            out.write(json.dumps(dict(round=args.n, cycle=cycle, timers=sum(st["timers"].values()),
                                      **point, **keep)) + "\n")
            out.flush()
    print(stamp(), args.cycles, "native open-close cycles complete", flush=True)


class Restart:
    def __init__(self, s, player, smoke):
        self.s, self.player = s, player
        self.events = []
        self.smoke = smoke

    def __call__(self, tick):
        # This is a transition workload. Five departures and five arrivals.
        # Only the disposable media player is stopped. No real daemon is touched.
        when = tick if self.smoke else tick % 60
        stop, gone, restart, back = (1, 2, 3, 5) if self.smoke else (10, 15, 25, 30)
        if when == stop:
            self.player.terminate()
            self.player.wait(timeout=3)
        elif when == restart:
            self.player = start_player(self.s, paused=True)
        elif when in (gone, back):
            st = view(self.s)
            running = when == back
            assert st["mediaCount"] == int(running) and st["hasTrack"] == running
            assert st["media"] == ("ready" if running else "unavailable")
            assert not st["timers"]["progress"]
            self.events.append({"tick": tick, "players": st["mediaCount"], "matches": st["matches"]})


def group(args, name):
    with display(args, niri=name == "readonly", standalone=name in ("media", "recovery")) as s:
        if name == "readonly":
            measure(args, s, "reader")
        elif name == "outputs":
            measure(args, s, "single")
            s.add_monitor()
            measure(args, s, "dual")
            s.unplug()
            measure(args, s, "unplugged")
            start_player(s, paused=True)
            stress(args, s)
        elif name == "recovery":
            player = start_player(s, paused=True)
            open_player(s, paused=True)
            restart = Restart(s, player, args.smoke)
            measure(args, s, "churn", restart)
            assert len(restart.events) == (2 if args.smoke else 10)
        else:
            if name == "full":
                measure(args, s, "bar")
            prefix = "standalone-" if name == "media" else ""
            start_player(s)
            open_player(s, paused=False)
            measure(args, s, prefix + "playing")
            pause(s, True)
            await_player(s, False)
            measure(args, s, prefix + "paused")
            pause(s, False)
            await_player(s, True)
            close_player(s)
            measure(args, s, prefix + "closed")
            assert mpv_property(s, "pause") is False


def startups(args):
    out = args.out / "startup.jsonl"
    if out.exists():
        return
    with out.with_suffix(".partial").open("x") as stream:
        for n in range(2 if args.smoke else 10):
            with Session(args.binary) as s:
                s.seat()
                s.swaymsg("seat seat0 cursor set 100 600")
                attach_readers(s)
                before = time.monotonic_ns()
                st = s.start("--read-only", config=Path("examples/full.toml").read_text())
                s.wait(ready, "fully observed values")
                ready_us = (time.monotonic_ns() - before) // 1000
                stream.write(json.dumps(dict(sample=n+1, binarySha256=args.digest, firstFrameUs=st["firstFrameUs"],
                                             observedReadyUs=ready_us)) + "\n")
                s.stop()
    out.with_suffix(".partial").replace(out)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, default=Path("target/release/ses"))
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--host-read-only", action="store_true", required=True)
    parser.add_argument("--smoke", action="store_true", help="short functional check, never report this as performance")
    parser.add_argument("--group", choices=list(GROUPS))
    parser.add_argument("--round", type=int, choices=[1, 2, 3])
    args = parser.parse_args()
    args.warm, args.seconds, args.cycles = (3, 7, 5) if args.smoke else (60, 300, 100)
    args.binary = args.binary.resolve(strict=True)
    args.digest = digest(args.binary)
    args.out.mkdir(exist_ok=True, parents=True)
    if not args.smoke:
        subprocess.run(["git", "diff", "--exit-code", "HEAD", "--", "src", "crates", "Cargo.*",
                        "scripts", "examples"], check=True)
    info = dict(kernel=platform.release(), cpuCount=os.cpu_count(), revision=subprocess.check_output(
                ["git", "rev-parse", "HEAD"], text=True).strip(), binarySha256=args.digest,
                binaryBytes=args.binary.stat().st_size, warmup=args.warm, seconds=args.seconds,
                cycles=args.cycles, smoke=args.smoke, inputs={path.name: digest(path) for path in MANIFEST})
    meta = args.out / "meta.json"
    if meta.exists():
        if json.loads(meta.read_text()) != info:
            raise SystemExit("different measurement build, options or scripts. Use a separate output directory")
    else:
        meta.write_text(json.dumps(info, indent=2) + "\n")
    for n in [args.round] if args.round else range(1, 2 if args.smoke else 4):
        args.n = n
        for name in [args.group] if args.group else GROUPS:
            args.folder = args.out / f"{n}-{name}"
            if (args.folder / "complete").exists():
                continue
            if args.folder.exists():
                raise SystemExit(f"Archive interrupted group {n}-{name} before retrying")
            args.folder.mkdir()
            group(args, name)
            (args.folder / "complete").touch()
    if not args.group:
        startups(args)


if __name__ == "__main__":
    main()
