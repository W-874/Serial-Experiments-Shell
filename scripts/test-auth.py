"""Disposable Wayland clients only. Never send credentials to a host PAM stack."""
import argparse
import os
import socket
import struct
import subprocess
import tempfile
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
        notify = socket.socket(socket.AF_UNIX, socket.SOCK_DGRAM)
        notify.bind(str(s.root / "test-notify"))
        notify.settimeout(6)
        s.env["NOTIFY_SOCKET"] = str(s.root / "test-notify")
        start = monotonic()
        p = s.spawn(s.binary, "--ready", "--config", s.config)
        log = s.children[-1][1]
        assert notify.recv(128) == b"READY=1"
        elapsed = round((monotonic()-start)*1000, 1)
        until(lambda: p.poll() is not None or b"locked\n" in log.read_bytes(), message="locked")
        assert p.poll() is None and b"locked\n" in log.read_bytes()
        sleep(.65)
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
        sleep(2)
        cpu = sample(p)["ticks"]-idle.pop("ticks")
        print(name, "ready upper bound (ms)", elapsed, idle, "idle ticks", cpu)
        if not nested:
            again = s.spawn(s.binary, "--ready")
            assert again.wait(timeout=6) != 0
            assert b"locked\n" not in s.children[-1][1].read_bytes()
            notify.setblocking(False)
            try:
                notify.recv(128)
                raise AssertionError("denied lock signalled readiness")
            except BlockingIOError:
                pass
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
        notify.close()
        p.kill()
        p.wait(timeout=3)
        sleep(.25)
        crash = capture("after-crash")
        # The private Sway desktop is #232f49.
        colors = crash.getcolors(65536)
        assert colors and not any(rgb == (35,47,73) for _, rgb in colors)
        print(name, "crash cover", crash.getpixel((10,10)))


def unsupported(binary):
    # A minimal private registry advertises only compositor and shm.
    with tempfile.TemporaryDirectory() as tmp, socket.socket(socket.AF_UNIX) as server:
        path = str(Path(tmp) / "wayland-test")
        server.bind(path)
        server.listen()
        server.settimeout(5)
        env = dict(os.environ, WAYLAND_DISPLAY=path, XDG_RUNTIME_DIR=tmp, HOME=tmp)
        env.pop("WAYLAND_SOCKET", None)
        env.pop("NOTIFY_SOCKET", None)
        with subprocess.Popen([binary, "--ready"], env=env, stdout=subprocess.PIPE,
                              stderr=subprocess.PIPE) as child, server.accept()[0] as conn:
            conn.settimeout(5)
            registry, callback = None, None
            while callback is None:
                header = conn.recv(8, socket.MSG_WAITALL)
                target, opcode, size = struct.unpack("=IHH", header)
                body = conn.recv(size-8, socket.MSG_WAITALL)
                assert target == 1
                if opcode == 1:
                    registry, = struct.unpack("=I", body)
                elif opcode == 0:
                    callback, = struct.unpack("=I", body)

            def event(obj, body):
                conn.sendall(struct.pack("=IHH", obj, 0, len(body)+8) + body)

            for i, interface in enumerate((b"wl_compositor", b"wl_shm"), 1):
                length = len(interface) + 1
                event(registry, struct.pack("=II", i, length)
                      + interface.ljust((length+3)//4*4, bytes(1)) + struct.pack("=I", 4 if i==1 else 1))
            event(callback, struct.pack("=I", 1))
            stdout, stderr = child.communicate(timeout=5)
            assert child.returncode != 0 and stdout == b"" and b"ext-session-lock" in stderr
            print("Unsupported compositor fails without declaring readiness")


def disconnect(binary):
    with Session(binary) as s:
        s.config.write_text("invalid = [")
        p = s.spawn(s.binary, "--ready", "--config", s.config)
        log = s.children[-1][1]
        until(lambda: b"locked\n" in log.read_bytes(), message="invalid config still locks")
        s.sway.terminate()
        assert p.wait(timeout=6) != 0
        print("Compositor exit reports failure")


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("--bin", type=Path, default=Path("target/debug"))
    ap.add_argument("--shots", required=True, type=Path)
    args = ap.parse_args()
    dest = args.shots.resolve()
    dest.mkdir(parents=True, exist_ok=True)
    unsupported(args.bin / "ses-lock")
    disconnect(args.bin / "ses-lock")
    for nested in (False, True):
        lock_test(args.bin / "ses-lock", dest, nested)
