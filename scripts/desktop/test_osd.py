"""External OSD changes on private Pulse, synthetic sysfs and headless Sway.

The SES process runs in bubblewrap with no host /sys, /run or session access.
The test has no unsandboxed fallback.
"""
import argparse
import asyncio
import json
import math
from pathlib import Path
import shutil
import socket
import sys
import tempfile
import time

from PIL import Image, ImageChops

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "devices"))
import test_audio as audio
from headless import Session, until
from private_bus import private_system_bus
from test_media import private_session_bus
from test_power import Logind

FIRST = "HEADLESS-1"
SECOND = "HEADLESS-2"


class PrivateSession(Session):
    def ses(self, op, panel=None, *, output=None):
        # The CLI's abstract datagram reply address is network-namespace
        # specific. Use the same v1 protocol with a private pathname for
        # replies so the sandbox can retain its separate network namespace.
        request = {"v": 1, "requestId": time.monotonic_ns(), "op": op, "panel": panel,
                   "output": output}
        path = self.root / "osd-test.sock"
        server = self.root / f"ses-{self.env['WAYLAND_DISPLAY']}" / "v1.sock"
        with socket.socket(socket.AF_UNIX, socket.SOCK_DGRAM) as client:
            client.settimeout(5)
            client.bind(str(path))
            try:
                client.connect(str(server))
                client.send(json.dumps(request).encode())
                reply = json.loads(client.recv(65536))
            finally:
                path.unlink()
        assert reply["v"] == 1 and reply["requestId"] == request["requestId"] and reply["ok"], reply
        return reply["result"]


def config(output="active", position="top", margin=48, *, enabled=True,
           volume=True, mic=True, brightness=True, extra=""):
    return f"""
[bar]
left=[]
center=["clock"]
right=[]
[modules]
osd={str(enabled).lower()}
audio={str(volume).lower()}
microphone={str(mic).lower()}
brightness={str(brightness).lower()}
network=false
battery=false
bluetooth=false
media=false
notifications=false
[osd]
timeoutMs=1500
output="{output}"
position="{position}"
margin={margin}
{extra}
"""


def sandbox(s, sysfs, *, cli_peer=False):
    audio.private_server(s)
    display = s.root / s.env["WAYLAND_DISPLAY"]
    if (display.parent != s.root or not display.is_socket()
            or s.env["XDG_RUNTIME_DIR"] != str(s.root)
            or s.env["DBUS_SYSTEM_BUS_ADDRESS"] != f"unix:path={s.root}/test-system-bus"
            or s.env["DBUS_SESSION_BUS_ADDRESS"] != f"unix:path={s.root}/media-bus"):
        raise RuntimeError("expected a fully private Session")
    # Stream CLI peers require a PID visible to SO_PEERCRED. Keep the PID
    # namespace only for that test, and do not mount the host's procfs.
    isolation = (["--unshare-user", "--unshare-ipc", "--unshare-net", "--unshare-uts"]
                 if cli_peer else ["--unshare-all"])
    cmd = ["bwrap", *isolation, "--die-with-parent", "--clearenv",
           "--ro-bind", "/nix/store", "/nix/store", "--dev", "/dev",
           "--dir" if cli_peer else "--proc", "/proc",
           "--tmpfs", "/tmp", "--bind", s.root, s.root, "--chdir", s.root,
           "--ro-bind", sysfs, "/sys/class/backlight", "--ro-bind", s.binary, "/ses",
           "--setenv", "LANG", "C.UTF-8"]
    for key in ("HOME", "XDG_RUNTIME_DIR", "XDG_CONFIG_HOME", "XDG_CACHE_HOME",
                "XDG_STATE_HOME", "XDG_DATA_HOME", "XDG_DATA_DIRS", "WAYLAND_DISPLAY",
                "DBUS_SESSION_BUS_ADDRESS", "DBUS_SYSTEM_BUS_ADDRESS", "PULSE_SERVER",
                "PULSE_RUNTIME_PATH", "PULSE_STATE_PATH", "PULSE_COOKIE"):
        cmd.extend(["--setenv", key, s.env[key]])
    # Resolve packaged fonts under the session's private HOME. The daemon
    # needs no shell, Fontconfig files or desktop profile in its namespace.
    for key, family in (("SES_FONT", "JetBrains Mono"), ("SES_CJK_FONT", "Noto Sans CJK SC"),
                        ("SES_ICON_FONT", "JetBrainsMono Nerd Font")):
        font = Path(s.run("fc-match", "--format=%{file}", "--", family)).resolve(strict=True)
        if not font.is_relative_to("/nix/store"):
            raise RuntimeError("OSD sandbox requires packaged fonts in /nix/store")
        cmd.extend(["--setenv", key, font])
    return cmd


def start(s, sysfs):
    s.config.write_text(config())
    s.daemon = s.spawn(*sandbox(s, sysfs), "--", "/ses", "daemon", "--read-only",
                       "--fixed-time", "--config", s.config)
    s.socket("ses-*/v1.sock", s.daemon)
    s.wait(lambda st: bool(st["firstFrameUs"]), "OSD fixture bar")


def area(output=FIRST, pos="top", margin=48):
    w, h, scale = (1366, 768, 120) if output == FIRST else (1536, 864, 150)
    x, y = (w - 300) // 2, (h - 58) // 2
    if pos.endswith("left"):
        x = margin
    elif pos.endswith("right"):
        x = w - 300 - margin
    if pos.startswith("top"):
        y = max(26, margin)
    elif pos.startswith("bottom"):
        y = h - 58 - margin
    return {"x": x, "y": y, "width": 300, "height": 58, "scale120": scale}


def visible(s, kind, percent, muted=False, *, targets=None, focus=False):
    latest = {"kind": kind, "percent": percent, "muted": muted}
    targets = targets if targets is not None else {FIRST: area()}

    def shown(st):
        surfaces = {out["name"]: out["osd"] for out in st["outputs"] if out["osd"]}
        return st["osd"] == latest and surfaces == targets

    state = s.wait(shown, f"OSD {latest} on {targets}")
    assert state["keyboardFocus"] == focus and audio.MARKER not in json.dumps(state)
    return state


def hidden(st):
    return st["osd"] is None and all(out["osd"] is None for out in st["outputs"])


def quiet(s):
    # Cover asynchronous initial device discovery after a demand change.
    for _ in range(5):
        assert hidden(s.ses("stats")), "OSD appeared without an enabled value change"
        time.sleep(0.055)


def pixels(s, shots, label, rect, output=FIRST):
    """Check the actual painted location. The private background is solid."""
    path = s.root / "display.png"
    scale = rect["scale120"] / 120
    x, y, w, h = (round(rect[k] * scale) for k in ("x", "y", "width", "height"))
    # Ignore the last filtered edge of a fractionally scaled bar.
    bar = math.ceil(26 * scale) + 1
    observed = None

    def frame():
        nonlocal observed
        s.run("grim", "-t", "png", "-o", output, "-s", str(scale), path)
        with Image.open(path) as png:
            image = png.convert("RGB")
        canvas = image.crop((0, bar, image.width, image.height))
        diff = ImageChops.difference(canvas, Image.new("RGB", canvas.size, (35, 47, 73)))
        bounds = diff.getbbox()
        if not bounds:
            return False
        left, top, right, bottom = bounds
        observed = left, top + bar, right, bottom + bar
        return (x - 2 <= left <= x + 20 and y - 2 <= top + bar <= y + 15
                and x + w - 20 <= right <= x + w + 2 and y + h - 15 <= bottom + bar <= y + h + 2)

    try:
        until(frame, timeout=1, message=f"painted OSD at {rect} on {output}")
    except RuntimeError:
        print("Last painted OSD bounds in pixels", observed)
        raise
    if shots:
        shots.mkdir(exist_ok=True, parents=True)
        shutil.copyfile(path, shots / f"osd-{label}.png")


def levels(s, light, shots):
    st = audio.expect(s, status="ready", volume=50, muted=False, micVolume=41, micOn=True)
    assert st["services"]["mode"] == "readOnly" and st["services"]["subscriptions"] == 2
    st = s.wait(lambda st: st["services"]["brightness"]["percent"] == 31, "synthetic brightness")
    assert not st["services"]["brightness"]["writable"]
    quiet(s)
    audio.ctl(s, "set-sink-volume", "out_a", "63%")
    visible(s, "audio", 63)
    pixels(s, shots, "volume", area())
    audio.ctl(s, "set-sink-mute", "out_a", "1")
    visible(s, "audio", 63, True)
    pixels(s, shots, "muted", area())
    audio.ctl(s, "set-source-volume", "in_a", "67%")
    visible(s, "microphone", 67)
    pixels(s, shots, "microphone", area())
    audio.ctl(s, "set-source-mute", "in_a", "1")
    visible(s, "microphone", 67, True)
    pixels(s, shots, "microphone-muted", area())
    light.write_text("77\n")
    visible(s, "brightness", 77)
    pixels(s, shots, "brightness", area())

    # A newer value must extend the timeout beyond the first deadline.
    time.sleep(0.8)
    light.write_text("73\n")
    visible(s, "brightness", 73)
    time.sleep(0.8)
    assert s.ses("stats")["osd"]["percent"] == 73
    s.wait(hidden, "OSD expiry")
    # Rewriting unchanged values and changing inactive devices do not count.
    light.write_text("73\n")
    audio.ctl(s, "set-sink-volume", "out_b", "48%")
    audio.ctl(s, "set-source-volume", "in_b", "50%")
    quiet(s)
    audio.ctl(s, "set-source-mute", "in_a", "0")
    visible(s, "microphone", 67)
    audio.ctl(s, "set-sink-mute", "out_a", "0")
    visible(s, "audio", 63)


def positions(s, shots):
    for value, pos in enumerate(("top-left", "top-right", "center", "bottom-left",
                                 "bottom-right", "bottom"), 51):
        margin = 4 if pos == "top-left" else 48
        s.change(config(position=pos, margin=margin))
        audio.ctl(s, "set-sink-volume", "out_a", f"{value}%")
        rect = area(pos=pos, margin=margin)
        visible(s, "audio", value, targets={FIRST: rect})
        pixels(s, shots, pos, rect)

    # Pointer events pass through to a real client on the private seat.
    term = s.spawn("foot", "--config=/dev/null", "sh", "-c",
                   r"printf '\033[?1000h'; stty raw -echo; cat > osd-keys")
    keys = s.root / "osd-keys"
    # The PTY may create the file before Sway maps and focuses the window.
    def mapped(node):
        return (node.get("pid") == term.pid and node.get("focused")
                or any(mapped(child) for child in node.get("nodes", []) + node.get("floating_nodes", [])))
    until(lambda: keys.exists() and mapped(s.query("get_tree")), message="focused private terminal")
    for value in (60, 61):
        if value == 60:
            s.click(683, 12)
            s.wait(lambda st: st["outputs"][0]["panel"], "calendar")
            time.sleep(.1)
            s.click(683, 100)
        else:
            s.ses("open", "hub")
        s.wait(lambda st: st["keyboardFocus"] and st["panel"] == "clock", "focused panel")
        audio.ctl(s, "set-sink-volume", "out_a", f"{value}%")
        visible(s, "audio", value, targets={FIRST: area(pos="bottom")}, focus=True)
        if value == 60:
            s.click(683, 691)
            until(lambda: b"\x1b[M " in keys.read_bytes(), message="press through OSD")
        else:
            s.key("Escape")
        s.wait(lambda st: not st["keyboardFocus"] and not st["panel"], "input through OSD")
    term.terminate()
    term.wait(timeout=4)


def outputs(s, shots):
    second = """
[outputs.HEADLESS-2.osd]
enable=true
position="bottom-left"
margin=24
"""
    s.change(config("all", extra=second))
    s.add_monitor()
    audio.ctl(s, "set-sink-volume", "out_a", "35%")
    rect = area(SECOND, "bottom-left", 24)
    st = visible(s, "audio", 35, targets={FIRST: area(), SECOND: rect})
    assert st["services"]["subscriptions"] == 2
    pixels(s, shots, "fractional", rect, SECOND)
    if shots:
        s.shot(shots / "osd-all.png")
    s.change(config("all", extra=second.replace("true", "false")))
    audio.ctl(s, "set-sink-volume", "out_a", "36%")
    visible(s, "audio", 36)
    s.change(config(SECOND))
    audio.ctl(s, "set-source-volume", "in_a", "39%")
    visible(s, "microphone", 39, targets={SECOND: area(SECOND)})

    s.change(config())
    s.click(1366 + 768, 12)
    s.wait(lambda st: st["keyboardFocus"] and st["panelOutput"] == SECOND, "second clock")
    audio.ctl(s, "set-sink-volume", "out_a", "37%")
    visible(s, "audio", 37, targets={SECOND: area(SECOND)}, focus=True)
    s.key("Escape")
    s.wait(lambda st: not st["keyboardFocus"] and st["panel"] is None, "dismiss clock")
    audio.ctl(s, "set-sink-volume", "out_a", "38%")
    visible(s, "audio", 38, targets={SECOND: area(SECOND)})
    # An explicitly opened panel takes precedence over the previous pointer.
    s.ses("open", "hub", output=FIRST)
    s.wait(lambda st: st["keyboardFocus"] and st["panelOutput"] == FIRST, "first clock")
    audio.ctl(s, "set-sink-volume", "out_a", "39%")
    visible(s, "audio", 39, focus=True)
    s.key("Escape")
    s.wait(lambda st: not st["keyboardFocus"] and st["panel"] is None, "dismiss first clock")
    s.unplug()
    audio.ctl(s, "set-sink-volume", "out_a", "40%")
    visible(s, "audio", 40)
    # An unavailable exact target must not redirect to another display.
    s.change(config(SECOND))
    s.wait(lambda st: hidden(st) and st["services"]["subscriptions"] == 0, "target unplugged")
    audio.ctl(s, "set-sink-volume", "out_a", "41%")
    quiet(s)


def subscriptions(s, light):
    s.change(config(enabled=False))
    s.wait(lambda st: hidden(st) and st["services"]["subscriptions"] == 0, "OSD disabled")
    audio.ctl(s, "set-sink-volume", "out_a", "42%")
    light.write_text("76\n")
    quiet(s)
    s.change(config(volume=False, brightness=False))
    state = audio.expect(s, status="ready", micVolume=39)
    assert state["services"]["subscriptions"] == 1
    quiet(s)
    audio.ctl(s, "set-sink-volume", "out_a", "43%")
    light.write_text("70\n")
    quiet(s)
    audio.ctl(s, "set-source-volume", "in_a", "46%")
    visible(s, "microphone", 46)
    s.change(config(mic=False, brightness=False))
    s.wait(hidden, "microphone disabled")
    audio.expect(s, status="ready", volume=43)
    audio.ctl(s, "set-source-volume", "in_a", "47%")
    quiet(s)
    audio.ctl(s, "set-sink-volume", "out_a", "44%")
    visible(s, "audio", 44)
    s.change(config(volume=False, mic=False))
    state = s.wait(lambda st: hidden(st) and st["services"]["brightness"]["percent"] == 70,
                   "brightness only")
    assert state["services"]["subscriptions"] == 1
    audio.ctl(s, "set-sink-volume", "out_a", "45%")
    quiet(s)
    light.write_text("69\n")
    visible(s, "brightness", 69)
    s.change(config(volume=False, mic=False, brightness=False))
    s.wait(lambda st: hidden(st) and st["services"]["subscriptions"] == 0, "all inputs disabled")
    light.write_text("65\n")
    quiet(s)
    s.change(config())
    audio.expect(s, status="ready", volume=45, micVolume=47)
    s.wait(lambda st: st["services"]["brightness"]["percent"] == 65, "fresh read on re-enable")
    quiet(s)


def exercise(s, sysfs, shots):
    device = sysfs / "synthetic"
    device.mkdir()
    (device / "type").write_text("raw\n")
    (device / "max_brightness").write_text("100\n")
    light = device / "brightness"
    light.write_text("31\n")
    start(s, sysfs)
    levels(s, light, shots)
    positions(s, shots)
    outputs(s, shots)
    subscriptions(s, light)
    s.stop()


async def run(s, sysfs, shots):
    s.env.update(LC_MESSAGES="C", XDG_DATA_DIRS=str(s.root / "empty"))
    s.seat()
    s.swaymsg("seat seat0 cursor set 100 690")
    private_system_bus(s)
    private_session_bus(s)
    audio.start(s)
    audio.add_devices(s)
    login = await Logind().start(s)
    try:
        await asyncio.to_thread(exercise, s, sysfs, shots)
        assert not login.levels and not login.writes
    finally:
        await login.close()
    print("OSD passed private audio, microphone, brightness, expiry, input and output routing")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, default=Path("target/debug/ses"))
    parser.add_argument("--shots", type=Path)
    args = parser.parse_args()
    with PrivateSession(args.binary) as s, tempfile.TemporaryDirectory(dir="/tmp") as tree:
        asyncio.run(run(s, Path(tree), args.shots))


if __name__ == "__main__":
    main()
