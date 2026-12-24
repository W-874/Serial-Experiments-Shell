"""Disposable Wayland clients only. Never send credentials to a host PAM stack."""
import argparse
import os
from pathlib import Path
from time import monotonic, sleep

from PIL import Image
from headless import Session, until


def sample(p):
    proc = Path("/proc") / str(p.pid)
    status = (proc / "status").read_text().splitlines()
    fields = dict(line.split(":", 1) for line in status)
    try:
        pss = int((proc / "smaps_rollup").read_text().split("Pss:", 1)[1].split()[0])
        fds = len(list((proc / "fd").iterdir()))
    except PermissionError:
        pss, fds = None, None
    ticks = (proc / "stat").read_text().split()
    return dict(pssKiB=pss, rssKiB=int(fields["VmRSS"].split()[0]),
                threads=int(fields["Threads"]), fds=fds,
                ticks=int(ticks[13])+int(ticks[14]))


def lock_test(binary, shots, nested):
    with Session(binary) as s:
        if nested:
            s.nest_niri()
        assert (s.root / s.env["WAYLAND_DISPLAY"]).is_socket()
        s.config.write_text('version=2\n')
        start = monotonic()
        p = s.spawn(s.binary, "--ready", "--config", s.config)
        log = s.children[-1][1]
        until(lambda: p.poll() is not None or b"locked\n" in log.read_bytes(), message="locked")
        assert p.poll() is None and b"locked\n" in log.read_bytes()
        elapsed = round((monotonic()-start)*1000, 1)
        sleep(.45)
        name = "niri" if nested else "sway"
        def capture(label):
            path = shots / (name + "-" + label + ".png")
            if nested:
                s.run("grim", "-t", "png", str(path))
            else:
                s.run("grim", "-o", "HEADLESS-1", "-t", "png", str(path))
            with Image.open(path) as im:
                return im.convert("RGB")
        shot = capture("lock")
        assert len(shot.getcolors(65536) or []) > 4
        idle = sample(p)
        sleep(1.2)
        cpu = sample(p)["ticks"]-idle.pop("ticks")
        print(name, "ready upper bound (ms)", elapsed, idle, "idle ticks", cpu)
        if not nested:
            again = s.spawn(s.binary, "--ready")
            assert again.wait(timeout=6) != 0
            assert b"locked\n" not in s.children[-1][1].read_bytes()
            s.swaymsg("create_output")
            s.swaymsg("output HEADLESS-2 mode 1920x1080 position 1366 0 scale 1.25")
            sleep(.55)
            assert p.poll() is None
            out = shots / "added.png"
            s.run("grim", "-o", "HEADLESS-2", "-t", "png", str(out))
            with Image.open(out) as im:
                assert len(im.getcolors(65536) or []) > 4
            print("two screens", sample(p))
            s.swaymsg("output HEADLESS-1 transform 90")
            s.swaymsg("output HEADLESS-2 unplug")
            sleep(.3)
            assert p.poll() is None
            s.swaymsg("output HEADLESS-1 transform normal")
            sleep(.25)
        p.kill()
        p.wait(timeout=3)
        sleep(.25)
        crash = capture("after-crash")
        # The private Sway desktop is #232f49.
        assert sum(n for n, rgb in (crash.getcolors(65536) or []) if rgb == (35,47,73)) == 0
        print(name, "crash cover", crash.getpixel((10,10)))


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("--bin", type=Path, default=Path("target/debug"))
    ap.add_argument("--shots", required=True, type=Path)
    args = ap.parse_args()
    dest = args.shots.resolve()
    dest.mkdir(parents=True, exist_ok=True)
    for nested in (False, True):
        lock_test(args.bin / "ses-lock", dest, nested)
