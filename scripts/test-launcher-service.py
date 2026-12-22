"""Opt-in systemd test. Only ephemeral units, private Sway and synthetic apps.

Uses the login user manager for transient units. Never installs a unit,
touches ses.service, or activates an application from the user's index.
"""
import argparse
import json
import os
from pathlib import Path
import secrets
import shutil
import subprocess
import sys

from headless import Session, until

# An owned child models a long-lived helper. The main PID becomes real SES.
WRAPPER = """
import os, subprocess, sys
from pathlib import Path
root = Path.cwd()
helper = subprocess.Popen([sys.executable, "-I", "-c", "import time; time.sleep(45)"])
(root / "helper").write_text(str(helper.pid))
os.execv(sys.argv[1], sys.argv[1:])
"""
RECORDER = """
import json, os, sys, time
from pathlib import Path
root = Path(__file__).parent
assert Path.cwd() == root / "work dir"
assert Path(os.environ["HOME"]) == Path(os.environ["XDG_RUNTIME_DIR"]) == root
assert (root / os.environ["WAYLAND_DISPLAY"]).is_socket()
assert "SES_SYSTEMD_RUN" not in os.environ
temp = root / "event.tmp"
temp.write_text(json.dumps([os.getpid(), *sys.argv[1:]]))
temp.rename(root / "event")
deadline = time.monotonic() + 30
while not (root / "release").exists() and time.monotonic() < deadline:
    time.sleep(.05)
(root / "alive").touch()
"""


def cgroup(pid):
    return Path(f"/proc/{pid}/cgroup").read_text()


def exercise(binary, mode):
    with Session(binary) as s:
        root = s.root
        assert (root / s.env["WAYLAND_DISPLAY"]).is_socket()
        s.seat()
        # systemd-run connects directly to the user manager. Expose only
        # this endpoint, never the login session bus or display sockets.
        (root / "systemd").mkdir()
        (root / "systemd/private").symlink_to(Path(os.environ["XDG_RUNTIME_DIR"]) / "systemd/private")
        script = root / "record.py"
        script.write_text(RECORDER)
        wrapper = root / "wrapper.py"
        wrapper.write_text(WRAPPER)
        work = root / "work dir"
        work.mkdir()
        apps = root / "data/applications"
        apps.mkdir(parents=True)
        prefix = [sys.executable, "-I", str(script)]
        command = " ".join(prefix)
        (apps / "org.example.SesTest.desktop").write_text(f"""[Desktop Entry]
Type=Application
Name=Private
Path={work}
Exec={command} direct "two words" %%n
Terminal={str(mode == "crash").lower()}
Actions=Test;
[Desktop Action Test]
Name=Action
Exec={command} action "two words" %%n
""")
        terminal = json.dumps([*prefix, "terminal", "--"])
        s.config.write_text(f"""[bar]
left = ["launcher"]
center = []
right = []
[modules]
notifications = false
media = false
tray = false
clipboard = false
[launcher]
history = false
terminal = {terminal}
""")
        # Session uses unreachable bus addresses in the test directory.
        keys = ("HOME", "PATH", "WAYLAND_DISPLAY", "SWAYSOCK", "DBUS_SYSTEM_BUS_ADDRESS",
                "XDG_RUNTIME_DIR", "XDG_DATA_HOME", "XDG_CACHE_HOME", "XDG_CONFIG_HOME",
                "XDG_STATE_HOME", "PULSE_SERVER")
        env = {key: s.env[key] for key in keys}
        env.update(XDG_DATA_DIRS=str(root / "empty"),
                   DBUS_SESSION_BUS_ADDRESS=s.env["DBUS_SESSION_BUS_ADDRESS"])
        if mode == "denied":
            env["SES_SYSTEMD_RUN"] = str(root / "missing-runner")
        elif mode != "restart":  # Also exercise automatic user-service detection.
            env["SES_SYSTEMD_RUN"] = shutil.which("systemd-run")
        unit = f"ses-launch-test-{secrets.token_hex(12)}.service"
        subprocess.run(["systemd-run", "--user", "--quiet", "--collect", "--service-type=exec",
                        "--property=KillMode=control-group", "--property=RuntimeMaxSec=45",
                        "--property=UnsetEnvironment=NIRI_SOCKET WAYLAND_SOCKET DISPLAY I3SOCK",
                        f"--unit={unit}", f"--working-directory={root}",
                        *(f"--setenv={key}={val}" for key, val in env.items()),
                        "--", sys.executable, "-I", wrapper, s.binary, "daemon",
                        "--config", s.config], check=True)
        try:
            until(lambda: list(root.glob("ses-*/v1.sock")), message="private daemon")
            s.wait(lambda st: bool(st["firstFrameUs"]), "private bar mapped")
            s.ses("open", "launcher")
            s.wait(lambda st: st["keyboardFocus"] and (st.get("launcher") or {}).get("count") == 1,
                   "one private launcher entry")
            if mode == "restart":
                s.key("Tab")
                s.wait(lambda st: st["launcher"]["actions"] == 1, "desktop action")
            s.key("Return")
            if mode == "denied":
                s.wait(lambda st: st["launcher"]["error"], "no unsafe retry")
                assert not (root / "event").exists()
                print("Unavailable runner refused without fallback OK")
                return
            until(lambda: (root / "event").exists(), message="recorder exec")
            s.wait(lambda st: not st["panel"], "successful startup")
            pid, *args = json.loads((root / "event").read_text())
            expected = ["action" if mode == "restart" else "direct", "two words", "%n"]
            if mode == "crash":
                expected = ["terminal", "--", *prefix, *expected]
            assert args == expected, args
            helper = int((root / "helper").read_text())
            assert unit in cgroup(helper)
            assert "/app.slice/app-ses-org.example.SesTest-" in cgroup(pid)
            if mode == "quit":
                s.ses("quit")
            elif mode == "restart":
                subprocess.run(["systemctl", "--user", "restart", unit], check=True)
                until(lambda: (root / "helper").read_text() not in ("", str(helper)),
                      message="new daemon generation")
            else:
                subprocess.run(["systemctl", "--user", "kill", "--kill-whom=main",
                                "--signal=KILL", unit], check=True)
            until(lambda: not Path(f"/proc/{helper}").exists(), message="owned helper cleaned")
            (root / "release").touch()
            until(lambda: (root / "alive").exists(), message="app survived daemon exit")
            until(lambda: not Path(f"/proc/{pid}").exists(), message="recorder reaped")
            print(f"Private launcher service {mode} OK")
        finally:
            (root / "release").touch()
            subprocess.run(["systemctl", "--user", "stop", unit], capture_output=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, default=Path("target/debug/ses"))
    options = parser.parse_args()
    for case in ("quit", "restart", "crash", "denied"):
        exercise(options.binary, case)
