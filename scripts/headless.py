"""Exercise SES in disposable sessions. Never operate on an inherited socket."""

import json
import os
from pathlib import Path
import subprocess
import tempfile
import time


def until(check, timeout=8, message="condition"):
    deadline = time.monotonic() + timeout
    while True:
        value = check()
        if value:
            return value
        if time.monotonic() > deadline:
            raise RuntimeError(f"timed out waiting for {message}")
        time.sleep(0.03)


class Session:
    def __init__(self, binary):
        self.binary = Path(binary).resolve(strict=True)
        self.tempdir = tempfile.TemporaryDirectory(prefix="ses-", dir="/tmp")
        self.root = Path(self.tempdir.name)
        self.env = dict(os.environ)
        for key in (
            "WAYLAND_DISPLAY", "WAYLAND_SOCKET", "DISPLAY", "SWAYSOCK", "I3SOCK",
            "NIRI_SOCKET", "DBUS_SESSION_BUS_ADDRESS", "DBUS_STARTER_ADDRESS",
            "DBUS_STARTER_BUS_TYPE", "DBUS_SYSTEM_BUS_ADDRESS", "PULSE_SERVER",
            "PULSE_SINK", "PULSE_SOURCE", "PULSE_COOKIE", "PULSE_CLIENTCONFIG",
            "PULSE_RUNTIME_PATH", "PIPEWIRE_RUNTIME_DIR", "PIPEWIRE_REMOTE",
            "XDG_SEAT", "XDG_SESSION_ID", "XDG_VTNR", "XDG_CURRENT_DESKTOP",
            "NOTIFY_SOCKET", "LISTEN_FDS", "LISTEN_PID", "SSH_AUTH_SOCK",
        ):
            self.env.pop(key, None)
        self.env.update(
            HOME=str(self.root), XDG_RUNTIME_DIR=str(self.root),
            # Don't let a missing address silently select a real system bus,
            # a user's Pulse socket or a session auto-launch helper.
            DBUS_SYSTEM_BUS_ADDRESS=f"unix:path={self.root}/no-system-bus",
            DBUS_SESSION_BUS_ADDRESS=f"unix:path={self.root}/no-session-bus",
            PULSE_SERVER=f"unix:{self.root}/no-audio",
            XDG_CONFIG_HOME=str(self.root / "config"), XDG_CACHE_HOME=str(self.root / "cache"),
            XDG_STATE_HOME=str(self.root / "state"), XDG_DATA_HOME=str(self.root / "data"),
            WLR_BACKENDS="headless", WLR_RENDERER="pixman", WLR_LIBINPUT_NO_DEVICES="1",
            WLR_HEADLESS_OUTPUTS="1", LIBGL_ALWAYS_SOFTWARE="1",
        )
        self.config = self.root / "config.toml"
        self.config.write_text("")
        self.children = []
        self.daemon = None

    def spawn(self, *args):
        name = Path(args[0]).name
        path = self.root / f"{len(self.children)}-{name}.log"
        with path.open("wb") as log:
            child = subprocess.Popen(
                args, cwd=self.root, env=self.env, stdin=subprocess.DEVNULL,
                stdout=log, stderr=subprocess.STDOUT,
            )
        self.children.append((child, path))
        return child

    def run(self, *args, success=True):
        proc = subprocess.run(
            args, env=self.env, cwd=self.root, text=True, capture_output=True, timeout=8,
        )
        if (proc.returncode == 0) != success:
            raise RuntimeError(f"{args}: {proc.returncode} {proc.stdout} {proc.stderr}")
        return proc.stdout.strip() if success else proc.stderr.strip()

    def socket(self, pattern, proc, exclude=None):
        def ready():
            if proc.poll() is not None:
                raise RuntimeError(f"{proc.args} exited with {proc.returncode}")
            return next((p for p in self.root.glob(pattern)
                         if p.is_socket() and p.name != exclude), None)
        return until(ready, message=pattern)

    def __enter__(self):
        sway = self.root / "sway.conf"
        sway.write_text("""
xwayland disable
default_border none
seat seat0 fallback true
output HEADLESS-1 mode 1366x768 position 0 0
output * bg #232f49 solid_color
""")
        try:
            self.sway = self.spawn("sway", "--unsupported-gpu", "-c", sway)
            self.env["SWAYSOCK"] = str(self.socket("sway-ipc*.sock", self.sway))
            self.env["WAYLAND_DISPLAY"] = self.socket("wayland-*", self.sway).name
            return self
        except BaseException as e:
            self.__exit__(type(e), e, None)
            raise

    def __exit__(self, exc, value, tb):
        for child, log in reversed(self.children):
            if child.poll() is None:
                child.terminate()
                try:
                    child.wait(3)
                except subprocess.TimeoutExpired:
                    child.kill()
                    child.wait(3)
            if exc and log.stat().st_size:
                print(log.name, log.read_text(errors="replace")[-4096:])
        self.tempdir.cleanup()

    def seat(self, binary="target/debug/examples/test-seat"):
        self.spawn(Path(binary).resolve(strict=True), self.root / self.env["WAYLAND_DISPLAY"])
        self.spawn("wtype", "-s", "3600000", "-k", "Shift_L")
        until(lambda: self.query("get_seats")[0]["capabilities"] & 3 == 3,
              message="virtual pointer and keyboard")

    def start(self, *options, config="version=1"):
        self.config.write_text(config)
        self.daemon = self.spawn(self.binary, "daemon", "--config", self.config, *options)
        self.socket("ses-*/v1.sock", self.daemon)
        return self.wait(lambda s: bool(s["firstFrameUs"]), "first Bar frame")

    def stop(self):
        # Only a daemon started here, on this disposable Wayland socket.
        assert self.daemon is not None and self.daemon.poll() is None
        self.ses("quit")
        assert self.daemon.wait(timeout=4) == 0
        assert not list(self.root.glob("ses-*/v1.sock"))
        self.daemon = None

    def ses(self, *cmd):
        return json.loads(self.run(self.binary, *cmd))

    def wait(self, predicate, message):
        last = None

        def check():
            nonlocal last
            last = self.ses("stats")
            if predicate(last):
                return last

        try:
            return until(check, message=message)
        except RuntimeError:
            print("Last SES statistics", last)
            raise

    def swaymsg(self, command):
        results = json.loads(self.run("swaymsg", "-s", self.env["SWAYSOCK"], "-r", command))
        if not all(r.get("success") for r in results):
            raise RuntimeError(f"{command}: {results}")

    def query(self, kind):
        return json.loads(self.run("swaymsg", "-s", self.env["SWAYSOCK"], "-r", "-t", kind))

    def click(self, x, y, button=1):
        self.swaymsg(f"seat seat0 cursor set {x} {y}")
        self.swaymsg(f"seat seat0 cursor press button{button}")
        self.swaymsg(f"seat seat0 cursor release button{button}")

    def key(self, *keys):
        self.run("wtype", "-s", "70", "-d", "30", *(arg for k in keys for arg in ("-k", k)))

    def shot(self, path):
        time.sleep(0.12)
        self.run("grim", "-t", "png", str(Path(path).resolve()))

    def nest_niri(self, *, bindings=""):
        self.outer_display = self.env["WAYLAND_DISPLAY"]
        conf = self.root / "niri.kdl"
        conf.write_text("""animations { off; }
hotkey-overlay { skip-at-startup; }
xwayland-satellite { off; }
""" + bindings)
        egl = Path(self.env.get("SES_TEST_EGL",
                                "/run/opengl-driver/share/glvnd/egl_vendor.d/50_mesa.json"))
        if egl.is_file():
            self.env["__EGL_VENDOR_LIBRARY_FILENAMES"] = str(egl)
        self.niri = self.spawn("niri", "-c", conf)
        self.env["NIRI_SOCKET"] = str(self.socket("niri*.sock", self.niri))
        self.env["WAYLAND_DISPLAY"] = self.socket(
            "wayland-*", self.niri, exclude=self.outer_display,
        ).name
        until(lambda: self.niri_msg("outputs").get("winit", {}).get("logical", {}).get("width") == 1366,
              message="nested niri output size")

    def niri_msg(self, what):
        return json.loads(self.run("niri", "msg", "--json", what))

    def change(self, config):
        # Exercise an editor-style atomic rename.
        old = self.ses("stats")["reloads"]
        temp = self.config.with_suffix(".new")
        temp.write_text(config)
        temp.replace(self.config)
        return self.wait(lambda st: st["reloads"] > old, "configuration reload")

    def add_monitor(self):
        self.swaymsg("create_output")
        self.swaymsg("output HEADLESS-2 mode 1920x1080 position 1366 0 scale 1.25")
        return self.wait(
            lambda s: len(s["outputs"]) == 2 and
            any(o["name"] == "HEADLESS-2" and o["bar"] and o["bar"]["scale120"] == 150
                and o["width"] == 1536 for o in s["outputs"]), "second output")

    def unplug(self):
        self.swaymsg("output HEADLESS-2 unplug")
        return self.wait(lambda st: len(st["outputs"]) == 1, "output removal")
