"""Linux SES benchmark. Run from the project root inside nix develop .#test."""
import argparse
import asyncio
import hashlib
import json
import math
import os
from pathlib import Path
import platform
import shutil
import socket
import statistics
import struct
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parents[1]
sys.path[:0] = [str(ROOT / "scripts" / name) for name in ("desktop", "devices", ".")]
try:
    import test_daily as daily
    import test_radios as radios
    from metrics import Counter, collect, stamp, summarize
except ImportError as err:
    raise SystemExit(f"{err}. Use nix develop .#test and run from the checkout.") from err

CLOCK = '[bar]\nleft=[]\ncenter=["clock"]\nright=[]\n'
FULL = Path("examples/full.toml").read_text()
CASES = {
    "clock": CLOCK, "minimal": CLOCK.replace('left=[]', 'left=["workspaces"]').replace(
        'right=[]', 'right=["audio","battery"]'),
    "full": FULL, "daily": daily.DAILY, "pointer": FULL, "panels": daily.DAILY,
    "desktop": daily.DAILY, "sliders": FULL, "waybar": json.dumps({
        "height": 26, "layer": "top", "modules-center": ["clock"],
        "clock": {"format": "{:%H:%M}", "interval": 60}}),
}
COUNTERS = ("frameBuilds", "sceneBuilds", "pointerMotions", "draws", "frames", "damagePixels",
            "auxiliary", "wakeups", "reloads")


def digest(data):
    return hashlib.sha256(data).hexdigest()


class Session(daily.PrivateSession):
    # Use private IPC directly; avoid process creation during timed interactions.
    def ses(self, op, panel=None):
        path, = self.root.glob("ses-*/v1.sock")
        with socket.socket(socket.AF_UNIX, socket.SOCK_DGRAM) as peer:
            peer.bind(b"")
            peer.settimeout(5)
            peer.connect(str(path))
            peer.send(json.dumps(dict(v=1, op=op, requestId=1, panel=panel)).encode())
            data = json.loads(peer.recv(65536))
            if not data["ok"]:
                raise RuntimeError(data["error"])
            return data["result"]

    def stats(self):
        if self.case == "waybar":
            return {}
        st = self.ses("stats")
        out = st["outputs"]
        return dict(**{k: st[k] for k in (*COUNTERS, "firstFrameUs", "glyphs", "cacheBytes")
                       if k in st}, **{k: sum(o[k] for o in out) for k in ("shmBytes", "slots", "surfaces")},
                    **{k: st["services"][k] for k in ("mode", "subscriptions", "matches", "connections")})


class Sample(Counter):
    # Counter.ses already checks all tasks for children and accounts for
    # departed threads via the kernel's process-wide CPU clock.
    def sample(self):
        row = super().sample()
        rollup = Path(f"/proc/{self.processes()[0]}/smaps_rollup").read_text()
        row["privateKiB"] = sum(int(line.split()[1]) for line in rollup.splitlines()
                                if line.startswith(("Private_Clean:", "Private_Dirty:")))
        return row


def delta(start, end):
    return {k: end[k] - start[k] for k in COUNTERS if k in start}


def distribution(values):
    return dict(median=statistics.median(values), p95=sorted(values)[math.ceil(len(values)*.95)-1],
                max=max(values), raw=values)


def measure(s, name, workload, path=None, seconds=None):
    start = s.stats()
    counter = Sample.ses(s.daemon.pid)
    sampler = time.process_time_ns()
    if path:
        rows = collect(counter, seconds, path)
        metrics = summarize(rows, seconds)
        metrics["privateKiB"] = dict(mean=statistics.mean(r["privateKiB"] for r in rows))
        metrics["samplerCpuNs"] = time.process_time_ns() - sampler
        extra = {}
    else:
        first = counter.sample()
        extra = workload() or {}
        time.sleep(.08)
        last = counter.sample()
        metrics = {k: last[k] - first[k] for k in ("cpuNs", "voluntary", "involuntary")}
        metrics.update(elapsedNs=last["monotonicNs"]-first["monotonicNs"], before=first, after=last)
    end = s.stats()
    counts = delta(start, end)
    if path and counts:
        counts["dispatches"] = counts["wakeups"] - 1
        if counts["reloads"]:
            raise RuntimeError("unexpected reload in idle sample")
    print(name, round(metrics["cpuNs"] / 1e6, 3), "ms CPU", counts, flush=True)
    return dict(case=name, initial=start, final=end, **counts, **metrics, **extra)


def move(s, points):
    # One acknowledged Sway request per position, no swaymsg forks.
    with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as sock:
        sock.settimeout(3)
        sock.connect(s.env["SWAYSOCK"])
        for x in points:
            cmd = f"seat seat0 cursor set {x} 12".encode()
            sock.sendall(struct.pack("=6sII", b"i3-ipc", len(cmd), 0) + cmd)
            magic, size, kind = struct.unpack("=6sII", sock.recv(14, socket.MSG_WAITALL))
            result = json.loads(sock.recv(size, socket.MSG_WAITALL))
            if magic != b"i3-ipc" or kind or not result[0]["success"]:
                raise RuntimeError("private cursor move failed")
            time.sleep(.0005)
    return dict(sent=len(points))


def panel(s, name):
    begin = time.monotonic_ns()
    s.ses("open", name)
    while time.monotonic_ns() - begin < 5_000_000_000:
        st = s.ses("stats")
        if st["keyboardFocus"] and st["outputs"][0]["panel"]:
            return (time.monotonic_ns()-begin)//1000, st["outputs"][0]["panel"]
        time.sleep(.0005)
    raise RuntimeError("panel not mapped")


def close(s):
    s.ses("close")
    return s.wait(lambda st: not st["panel"] and not st["outputs"][0]["panel"], "panel release")


def cycles(s, count):
    out = {}
    resources = []
    for i in range(count + 1):
        for name in ("hub", "audio", "control-center"):
            elapsed, _ = panel(s, name)
            out.setdefault(name, []).append(elapsed)
            close(s)
        resources.append(dict(**s.stats(), **Sample.ses(s.daemon.pid).sample()))
    return dict(panelUs={k: dict(first=v[0], **distribution(v[1:])) for k, v in out.items()},
                cycles=resources)


def drag(s, name):
    _, p = panel(s, name)
    time.sleep(.08)
    s.run(Path("target/debug/examples/test-seat").resolve(strict=True),
          s.root / s.env["WAYLAND_DISPLAY"], "--drag", str(p["x"]+78), str(p["y"]+29),
          str(p["x"]+292), "1366", "768")
    time.sleep(.1)
    close(s)


async def desktop(s, nm, blue, player):
    client = await daily.notices.Client.connect(s)
    try:
        for n in range(5):
            notice = await client.notify(summary=f"Event {n}")
            await client.notify(replace=notice, body="Replacement")
            await daily.notices.rpc(client.bus, "CloseNotification", "u", [notice])
            await client.event("NotificationClosed", notice, 3)
            await asyncio.to_thread(daily.clip.copy, s, f"Bench entry {n}".encode())
        await asyncio.to_thread(s.wait, lambda st: st["clipboard"]["count"] == 5, "history")
        await asyncio.to_thread(panel, s, "launcher")
        await asyncio.to_thread(s.wait, lambda st: st["launcher"]["count"] == 4, "app index")
        s.run("wtype", "-s", "60", "-d", "25", "笔记")
        await asyncio.to_thread(s.wait, lambda st: st["launcher"]["count"] == 1, "CJK search")
        close(s)
        await asyncio.to_thread(panel, s, "hub")
        await daily.expect(s, "media", count=1)
        for n in range(60):
            nm.change(radios.APS[0], radios.AP, Strength=radios.V("y", 30+n))
            blue.change(radios.HEADSET, radios.BATTERY, Percentage=radios.V("y", 20+n))
            player.change(Metadata=daily.media.metadata(2+n))
            await asyncio.sleep(.005)
        await asyncio.sleep(.25)
        close(s)
        await asyncio.to_thread(s.change, daily.DAILY.replace("[theme]", '[theme]\npreset="tokyo-night"'))
        await asyncio.to_thread(s.add_monitor)
        await asyncio.to_thread(s.change, daily.DAILY)
        await asyncio.to_thread(s.unplug)
    finally:
        await client.close()


def run(s, args, n, peers, loop):
    name = s.case
    if name == "waybar":
        s.config.write_text(CASES[name])
        style = s.root / "style.css"
        style.write_text('* {font-family: "JetBrains Mono"; font-size: 13px;}')
        s.daemon = s.spawn(args.waybar, "-c", s.config, "-s", style)
    else:
        mock = name in ("pointer", "sliders") or (name == "custom" and args.mock)
        cfg = CASES[name]
        st = s.start(*(["--mock"] if mock else []), config=cfg)
        if name in ("minimal", "daily", "full", "desktop", "panels"):
            required = ["battery", "audio"]
            if name != "minimal":
                required.extend(["network", "bluetooth", "notifications"])
            if name in ("daily", "desktop", "panels"):
                required.append("tray")
            s.wait(lambda st: all(st["services"][k]["status"] == "ready" for k in required),
                   "private backends")
        if name == "clock" and st["services"]["subscriptions"]:
            raise RuntimeError("clock unexpectedly subscribed")
    time.sleep(args.warmup)
    if s.daemon.poll() is not None:
        raise RuntimeError(f"{name} exited before measurement")
    if name == "waybar":
        # The private display has a flat background and no other clients.
        image = s.root / "clock.png"
        s.shot(image)
        with daily.Image.open(image) as picture:
            top = picture.crop((635, 0, 731, 26))
            if len(top.getcolors(4) or [0] * 5) <= 4:
                raise RuntimeError("no Waybar clock text in the expected region")
    if name == "pointer":
        move(s, [683])
        time.sleep(.6)
        same = measure(s, "same", lambda: move(s, [676+i%15 for i in range(args.moves)]))
        sweep = measure(s, "sweep", lambda: move(s, [1+i%1364 for i in range(args.moves)]))
        results = [same, sweep]
    elif name == "panels":
        before = s.stats()
        results = [measure(s, name, lambda: cycles(s, args.cycles))]
        after = s.stats()
        if any(before[k] != after[k] for k in ("surfaces", "matches", "subscriptions")):
            raise RuntimeError("panel resources still held")
    elif name == "desktop":
        def exercise():
            task = asyncio.run_coroutine_threadsafe(desktop(s, *peers), loop)
            task.result(timeout=60)
        results = [measure(s, name, exercise)]
    elif name == "sliders":
        results = [measure(s, k, lambda: drag(s, k)) for k in ("audio", "brightness")]
    else:
        results = [measure(s, name, None, args.out / f"{n}-{name}.csv", args.seconds)]
    if name != "waybar":
        s.stop()
    elif s.daemon.poll() is not None:
        raise RuntimeError("Waybar exited during sampling")
    return [dict(round=n, **row) for row in results]


async def session(s, args, n):
    daily.private_system_bus(s)
    daily.media.private_session_bus(s)
    daily.pulse.start(s)
    daily.pulse.add_devices(s)
    s.seat()
    s.check_seat()
    s.swaymsg("seat seat0 cursor set 100 600")
    daily.install_apps(s)
    battery = await daily.Battery().start(s)
    battery.insert(daily.CELL, daily.cell(38, 48))
    network = await daily.NetworkManager().start(s)
    blue = await daily.BlueZ().start(s)
    login = await daily.Desktop().start(s)
    profiles = await daily.Profiles(daily.NAME, ["power-saver", "balanced", "performance"], "balanced").start(s)
    player = await daily.media.Fixture("Bench").start(s)
    try:
        return await asyncio.to_thread(run, s, args, n, (network, blue, player), asyncio.get_running_loop())
    finally:
        await player.stop()
        for peer in (battery, network, blue, login, profiles):
            await peer.close()


def report(data, path):
    rows = [
        "# Process measurements", "",
        "One fresh headless Sway session per case and round. Single process with all threads.",
        "Private buses, null Pulse devices, synthetic services. Pointer and sliders use Mock.",
        f"Idle duration {data['seconds']} s after {data['warmup']} s warmup.",
        "Values are per round. A dash means unavailable. See JSON for raw panel samples.", "",
        "|Round|Case|PSS KiB|CPU ms|CPU %|Frames built|Scenes|Draws|Commits|Damage px|",
        "|---|---|---|---|---|---|---|---|---|---|",
    ]
    for row in data["runs"]:
        fields = [row["round"], row["case"], row.get("pssKiB", {}).get("mean", "-"),
                  round(row["cpuNs"]/1e6, 3), *[row.get(k, "-") for k in
                  ("cpuPct", "frameBuilds", "sceneBuilds", "draws", "frames", "damagePixels")]]
        rows.append("|" + "|".join(map(str, fields)) + "|")
    rows.extend(["", *data["skipped"]])
    (path / "results.json").write_text(json.dumps(data, indent=2) + "\n")
    (path / "summary.md").write_text("\n".join(rows) + "\n")


def version(*args):
    return subprocess.check_output(args, text=True).strip()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--binary", type=Path, default=Path("target/release/ses"))
    parser.add_argument("--waybar", default=shutil.which("waybar"))
    parser.add_argument("--cases", nargs="+", choices=CASES, default=list(CASES))
    parser.add_argument("--config", type=Path, help="replace case selection with one SES bar config")
    parser.add_argument("--mock", action="store_true", help="use Mock with --config")
    parser.add_argument("--rounds", type=int, default=3)
    parser.add_argument("--warmup", type=int, default=30)
    parser.add_argument("--seconds", type=int, default=300)
    parser.add_argument("--cycles", type=int, default=20)
    parser.add_argument("--moves", type=int, default=4092)
    parser.add_argument("--revision", help="revision used to build the selected binary")
    args = parser.parse_args()
    if min(args.rounds, args.warmup, args.seconds, args.cycles, args.moves) < 1:
        parser.error("counts and durations must be positive")
    if args.config:
        CASES["custom"] = args.config.read_text()
        args.cases = ["custom"]
    elif args.mock:
        parser.error("--mock requires --config")
    for tool in ("sway", "swaymsg", "dbus-daemon", "pulseaudio", "wtype", "wl-copy", "wl-paste",
                 "target/debug/examples/test-seat", str(args.binary)):
        if not shutil.which(tool):
            parser.error(f"missing {Path(tool).name}, see benchmarks/README.md")
    args.out.mkdir(parents=True, exist_ok=False)
    skipped = ["DMS skipped. No verified isolated service group and equivalent profile."]
    if "waybar" in args.cases:
        if not args.waybar or not shutil.which(args.waybar):
            skipped.append("Waybar skipped. Supply --waybar with the executable.")
            args.cases.remove("waybar")
        else:
            args.waybar = Path(shutil.which(args.waybar)).resolve()
    data = dict(start=stamp(), revision=args.revision or version("git", "rev-parse", "HEAD"),
                sway=version("sway", "--version"), os=platform.freedesktop_os_release()["PRETTY_NAME"],
                kernel=platform.release(), arch=platform.machine(), cores=os.cpu_count(),
                cpu=next((l.split(":")[1].strip() for l in Path("/proc/cpuinfo").read_text().splitlines()
                          if l.startswith("model name")), "unknown"),
                memoryKiB=int(Path("/proc/meminfo").read_text().split()[1]),
                binaryBytes=args.binary.stat().st_size, sha256=digest(args.binary.read_bytes()),
                script=digest(Path(__file__).read_bytes()),
                config={k: digest(CASES[k].encode()) for k in args.cases}, mockCustom=args.mock,
                fonts={k: digest(Path(os.environ[k]).read_bytes()) for k in
                       ("SES_FONT", "SES_CJK_FONT", "SES_ICON_FONT") if os.environ.get(k)},
                seconds=args.seconds, warmup=args.warmup, moves=args.moves, cycles=args.cycles,
                rounds=args.rounds, runs=[], skipped=skipped)
    if "waybar" in args.cases:
        data["waybar"] = digest(args.waybar.read_bytes())
    report(data, args.out)
    for n in range(1, args.rounds + 1):
        for case in args.cases:
            print(stamp(), n, case, flush=True)
            with Session(args.binary) as s:
                s.case = case
                data["runs"].extend(asyncio.run(session(s, args, n)))
            report(data, args.out)


if __name__ == "__main__":
    main()
