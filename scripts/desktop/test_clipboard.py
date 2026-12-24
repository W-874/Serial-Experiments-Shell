"""Clipboard input, selection and privacy on a private headless Wayland socket.

Synthetic clipboard content stays in memory and pipes. wl-copy runs in the
foreground so Session owns every process until cleanup.
"""
import argparse
from array import array
from concurrent.futures import ThreadPoolExecutor
from contextlib import contextmanager
from io import BytesIO
import json
import os
from pathlib import Path
from select import select
import socket
import struct
import subprocess
import sys
import time

from PIL import Image, ImageDraw

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from headless import Session, until

CONFIG = """
[bar]
left=[]
right=[]
[modules]
clipboard=true
media=false
notifications=false
[clipboard]
historyLimit=4
maxBytes=65536
privacy=false
filterSensitive=true
"""
DISABLED = CONFIG.replace("clipboard=true", "clipboard=false")
TEXT = "text/plain;charset=utf-8"
MARKER = "SES_CLIPBOARD_PRIVATE"
FIRST = "会议记录\n明天继续绘制图标。".encode()
SECOND = ("参考资料   " + "文" * 135 + " Delta " + MARKER).encode()


def private_env(s):
    # Fail closed even if this helper is accidentally passed an inherited
    # display name, a nested compositor, or a path outside this test.
    root = Path(s.tempdir.name)
    display = (root / s.env["WAYLAND_DISPLAY"]).resolve(strict=True)
    if (root != s.root or s.env["XDG_RUNTIME_DIR"] != str(root)
            or s.env.get("WLR_BACKENDS") != "headless" or s.sway.poll() is not None
            or display.parent != root or not display.name.startswith("wayland-")
            or not display.is_socket() or "WAYLAND_SOCKET" in s.env or "DISPLAY" in s.env):
        raise RuntimeError("clipboard test needs its own headless Wayland socket")
    return dict(s.env, WAYLAND_DISPLAY=str(display))


def paste(s, mime=TEXT, *options):
    proc = subprocess.run(["wl-paste", "--no-newline", "--type", mime, *options],
                          env=private_env(s), cwd=s.root, stdin=subprocess.DEVNULL,
                          stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, timeout=4)
    return proc.stdout if proc.returncode == 0 else None


def offered(s):
    return subprocess.check_output(["wl-paste", "--list-types"], env=private_env(s),
                                   cwd=s.root, timeout=3).splitlines()


def copy(s, payload, mime=TEXT, *options):
    log = s.root / f"{len(s.children)}-wl-copy.log"
    with log.open("wb") as output:
        proc = subprocess.Popen(["wl-copy", "--foreground", "--type", mime, *options],
                                env=private_env(s), cwd=s.root, stdin=subprocess.PIPE,
                                stdout=output, stderr=subprocess.STDOUT)
    s.children.append((proc, log))
    with proc.stdin:
        proc.stdin.write(payload)
    primary = ("--primary",) if "--primary" in options else ()
    until(lambda: paste(s, mime, *primary) == payload, message="fixture owns the private selection")
    return proc


def picture(kind="PNG"):
    image = Image.new("RGB", (240, 140), "#13284a")
    pen = ImageDraw.Draw(image)
    pen.ellipse((99, 23, 139, 63), fill="#ffd888")
    pen.polygon([(0, 115), (51, 50), (113, 110), (176, 68), (240, 116), (240, 140), (0, 140)],
                fill="#79ccef")
    data = BytesIO()
    image.save(data, kind)
    return data.getvalue()


def expect(s, **fields):
    state = s.wait(lambda st: all(st["clipboard"][k] == v for k, v in fields.items()),
                   f"clipboard {fields}")
    diagnostics = json.dumps(state, ensure_ascii=False)
    assert MARKER not in diagnostics and "会议记录" not in diagnostics
    return state


def listeners(s):
    tasks = Path(f"/proc/{s.daemon.pid}/task")
    count = 0
    for name in tasks.glob("*/comm"):
        try:
            count += name.read_text().strip() == "ses-clipboard"
        except FileNotFoundError:
            pass  # another service thread can exit during enumeration
    return count


def inactive(s, privacy=False):
    state = expect(s, status="disabled", listening=False, count=0, images=0, privacy=privacy)
    assert not state["timers"]["clipboard"]
    until(lambda: listeners(s) == 0, message="capture worker stopped")
    if not privacy:
        s.run(s.binary, "open", "clipboard", success=False)
        assert s.ses("stats")["panel"] is None


def open_panel(s):
    private_env(s)
    s.ses("open", "clipboard")
    st = s.wait(lambda st: st["panel"] == "clipboard" and st["keyboardFocus"]
                and st["outputs"][0]["panel"], "clipboard panel")
    time.sleep(0.1)
    return st["outputs"][0]["panel"]


def shot(s, shots, name):
    if shots:
        shots.mkdir(parents=True, exist_ok=True)
        s.shot(shots / f"private-clipboard-{name}.png")


def exercise_history(s, shots):
    copy(s, FIRST)
    expect(s, count=1, images=0)
    copy(s, SECOND)
    expect(s, count=2)
    copy(s, FIRST)
    time.sleep(0.1)
    expect(s, count=2)
    png = picture()
    copy(s, png, "image/png")
    expect(s, count=3, images=1)
    open_panel(s)
    expect(s, matches=3, selected=0)
    shot(s, shots, "history")
    s.key("Down")
    expect(s, selected=1)
    s.key("Return")
    s.wait(lambda st: st["panel"] is None, "text restored")
    until(lambda: paste(s) == FIRST, message="exact UTF-8 bytes, including line break")
    expect(s, count=3)
    open_panel(s)
    s.run("wtype", "-s", "70", "PNG")
    expect(s, matches=1, selected=0)
    shot(s, shots, "search")
    s.key("Return")
    s.wait(lambda st: st["panel"] is None, "image restored")
    until(lambda: paste(s, "image/png") == png, message="unmodified PNG")
    expect(s, count=3, images=1)
    open_panel(s)
    s.run("wtype", "-s", "70", "delta")
    expect(s, matches=1, selected=0)
    s.run("wtype", "-s", "75", "-M", "shift", "-k", "Delete", "-m", "shift")
    expect(s, count=2, images=1)
    s.ses("close")


def exercise_rejections(s):
    for payload, mime in [
        (b"password=" + MARKER.encode(), TEXT),
        (b"071235", TEXT),
        (b"\xff\xff", TEXT),
        (b"not a PNG", "image/png"),
        (b"z" * 65537, TEXT),
        (b"unsupported", "application/octet-stream"),
    ]:
        copy(s, payload, mime)
        time.sleep(0.09)
        expect(s, count=2, images=1)
    copy(s, b"ordinary words flagged by the sender", TEXT, "--sensitive")
    types = offered(s)
    assert b"x-kde-passwordManagerHint" in types and TEXT.encode() in types
    time.sleep(0.09)
    expect(s, count=2, images=1)
    copy(s, b"primary only", TEXT, "--primary")
    time.sleep(0.08)
    expect(s, count=2)
    copy(s, b"ordinary selection")
    expect(s, count=3)
    jpeg = picture("JPEG")
    copy(s, jpeg, "image/jpeg")
    expect(s, count=4, images=2)
    open_panel(s)
    s.run("wtype", "-s", "70", "jpeg")
    expect(s, matches=1)
    s.key("Return")
    s.wait(lambda st: st["panel"] is None, "JPEG restored")
    until(lambda: paste(s, "image/jpeg") == jpeg, message="unmodified JPEG")
    expect(s, count=4, images=2)


def exercise_privacy(s, shots):
    open_panel(s)
    s.key("F2")
    inactive(s, privacy=True)
    until(lambda: paste(s, "image/jpeg") is None, message="SES released its restored image")
    shot(s, shots, "private")
    private = ("paused " + MARKER).encode()
    copy(s, private)
    s.change(CONFIG.replace("media=false", "media=false  # unrelated edit"))
    inactive(s, privacy=True)
    panel = open_panel(s)
    s.click(panel["x"] + panel["width"] - 69, panel["y"] + 24)
    expect(s, listening=True, privacy=False, count=4)
    assert listeners(s) == 1 and paste(s) == private
    copy(s, FIRST)
    expect(s, count=4)
    s.key("F3","F3","Escape")
    expect(s, count=4)
    s.key("F3","Return")
    expect(s, count=0)
    # Clearing history must not overwrite a newer externally owned selection.
    assert paste(s) == FIRST
    s.ses("close")
    copy(s, b"q" * 39000)
    expect(s, count=1)
    copy(s, b"r" * 39000)
    time.sleep(0.1)
    expect(s, count=1)
    panel = open_panel(s)
    s.click(panel["x"] + 80, panel["y"] + 77)
    s.wait(lambda st: st["panel"] is None, "pointer selection")
    until(lambda: b"application/x-ses-clipboard-source" in offered(s), message="SES owns selection")
    assert paste(s) == paste(s) == b"r" * 39000
    open_panel(s)
    s.key("Delete")
    expect(s, count=0)
    until(lambda: paste(s) is None, message="deleted SES selection released")
    s.ses("close")
    for i in range(5):
        copy(s, f"small note {i}".encode())
        expect(s, count=min(i + 1, 4))
    panel = open_panel(s)
    s.click(panel["x"] + panel["width"] - 24, panel["y"] + 77)
    expect(s, count=3)
    # The capture worker publishes the new count before the resized panel
    # can commit. SES deliberately ignores presses on obsolete row targets.
    # Wait for that frame, then hit the visible clear button exactly once.
    state = s.wait(lambda st: (st["outputs"][0]["panel"] or {}).get("height", 0)
                   == panel["height"] - 50, "three visible clipboard rows after deletion")
    panel = state["outputs"][0]["panel"]
    s.click(panel["x"] + panel["width"] - 24, panel["y"] + 24)
    s.wait(lambda st: st["outputs"][0]["panel"]["height"] == 140, "clear confirmation")
    expect(s,count=3)
    time.sleep(.12)
    panel = s.ses("stats")["outputs"][0]["panel"]
    s.click(panel["x"]+90,panel["y"]+112)
    expect(s, count=0)
    s.ses("close")


def exercise_policy(s):
    s.change(CONFIG.replace("filterSensitive=true", "filterSensitive=false"))
    expect(s, listening=True, count=0)
    copy(s, b"071235")
    expect(s, count=1)
    copy(s, b"marked as sensitive", TEXT, "--sensitive")
    time.sleep(0.1)
    expect(s, count=1)
    s.change(CONFIG)
    expect(s, listening=True, count=0)
    copy(s, b"2026-12-22")
    expect(s, count=1)
    s.change(CONFIG + 'shortNumberFilter="otp"\n')
    expect(s, listening=True, count=0)
    copy(s, b"8080")
    expect(s, count=1)
    copy(s, b"071-235")
    copy(s, b"2026")
    expect(s, count=2)
    s.change(CONFIG + 'shortNumberFilter="off"\n')
    expect(s, listening=True, count=0)
    copy(s, b"071235")
    expect(s, count=1)
    copy(s, b"OTP: 818202")
    copy(s, b"marked unconditionally", TEXT, "--sensitive")
    copy(s, b"ordinary note")
    old = expect(s, count=2)
    s.config.write_text(CONFIG + 'shortNumberFilter="typo"\n')
    s.wait(lambda st: st["rejected"] > old["rejected"], "reject invalid short number policy")
    expect(s, listening=True, count=2)
    copy(s, b"654321")
    expect(s, count=3)
    s.change(CONFIG)
    expect(s, listening=True, count=0)


def exercise(s, shots):
    private_env(s)
    s.seat()
    s.swaymsg("seat seat0 cursor set 100 600")
    s.start("--fixed-time", config=CONFIG.replace("clipboard=true", ""))
    inactive(s)
    copy(s, ("before opt in " + MARKER).encode())
    s.change(CONFIG)
    expect(s, status="ready", listening=True, count=0)
    assert listeners(s) == 1
    s.add_monitor()
    copy(s, b"both outputs share one history")
    expect(s, count=1, listening=True)
    assert listeners(s) == 1
    s.unplug()
    expect(s, count=1, listening=True)
    assert listeners(s) == 1
    open_panel(s)
    copy(s, b"new entry")
    expect(s, count=2,selected=1)
    s.key("Return")
    until(lambda: paste(s)==b"both outputs share one history", message="stable selection")
    s.change(CONFIG.replace("historyLimit=4","historyLimit=100"))
    expect(s,count=2)
    s.change(CONFIG.replace("historyLimit=4","historyLimit=1"))
    expect(s,count=1)
    s.change(CONFIG)
    open_panel(s)
    s.key("F3","Return")
    expect(s, count=0)
    s.ses("close")
    exercise_history(s, shots)
    exercise_rejections(s)
    exercise_privacy(s, shots)
    exercise_policy(s)
    s.change(DISABLED)
    inactive(s)
    copy(s, b"while disabled")
    s.change(CONFIG.replace("privacy=false", "privacy=true"))
    inactive(s, privacy=True)
    s.change(CONFIG)
    expect(s, listening=True, count=0)
    s.change(CONFIG + "\n[services]\nreadOnly=true")
    inactive(s)
    log = next(log for proc, log in s.children if proc is s.daemon)
    assert MARKER not in log.read_text(errors="replace")
    s.stop()
    for flag in ("--mock", "--read-only"):
        s.start("--fixed-time", flag, config=CONFIG)
        inactive(s)
        assert paste(s) == b"while disabled"
        s.stop()
    print("Private clipboard text, PNG, JPEG, deduplication, search, selection, limits, filtering, "
          "privacy, disable and mock isolation OK")


def registry_relay(worker, server, hidden, events):
    """Relay one test worker's Wayland stream, masking unavailable manager names."""
    deadline = time.monotonic() + 15
    masked = set()
    manager = None
    worker.settimeout(2)
    server.settimeout(2)
    try:
        while time.monotonic() < deadline:
            ready, _, _ = select([worker, server], [], [], max(0, deadline - time.monotonic()))
            for src in ready:
                dst = worker if src is server else server
                # Use the Wayland header length so names split between reads
                # are still masked. Forward and close all SCM_RIGHTS copies.
                message = bytearray()
                size = 8
                fds = array("i")
                try:
                    while len(message) < size:
                        data, control, flags, _ = src.recvmsg(
                            size - len(message), socket.CMSG_SPACE(256), socket.MSG_CMSG_CLOEXEC)
                        for level, kind, contents in control:
                            if (level, kind) == (socket.SOL_SOCKET, socket.SCM_RIGHTS):
                                fds.frombytes(contents)
                        assert not flags & socket.MSG_CTRUNC
                        if not data:
                            return masked
                        message.extend(data)
                        if len(message) == 8:
                            word = int.from_bytes(message[4:], sys.byteorder)
                            size = word >> 16
                            assert size >= 8 and size % 4 == 0
                    obj, opcode = int.from_bytes(message[:4], sys.byteorder), word & 0xffff
                    if src is server and opcode == 0:
                        if message[12:].startswith(b"x-kde-passwordManagerHint\0"):
                            events["sensitive"] = True
                        if message[16:24] == b"wl_seat\0":
                            # wl_registry.global_remove for the first seat.
                            events.setdefault("seat", struct.pack("=II", obj, (12 << 16) | 1)
                                              + message[8:12])
                        for name in hidden:
                            if message[16:16 + len(name) + 1] == name + b"\0":
                                message[16:16 + len(name)] = b"_" * len(name)
                                masked.add(name)
                    elif src is worker:
                        # The capture connection sends one descriptor per
                        # data_offer.receive and no descriptors at setup.
                        events["requests"] = events.get("requests", 0) + len(fds)
                        if opcode == 0 and message[16:].startswith((
                            b"ext_data_control_manager_v1\0", b"zwlr_data_control_manager_v1\0"
                        )):
                            manager = int.from_bytes(message[-4:], sys.byteorder)  # registry.bind
                        if obj == manager and opcode == 1 and size == 16:  # get_data_device
                            # Both data-control protocols use finished opcode 2.
                            events["finished"] = message[8:12] + struct.pack("=I", (8 << 16) | 2)
                    rights = [(socket.SOL_SOCKET, socket.SCM_RIGHTS, fds)] if fds else []
                    sent = dst.sendmsg([message], rights)
                    if sent < size:
                        dst.sendall(message[sent:])
                finally:
                    for fd in fds:
                        os.close(fd)
    except (BrokenPipeError, ConnectionResetError):
        return masked
    raise TimeoutError("private data-control relay did not shut down")


@contextmanager
def relay(s, display, hidden=(), *, activate=True):
    """Accept only the capture connection, never the main session."""
    alias = s.root / "wayland-clipboard-test"
    assert private_env(s)["WAYLAND_DISPLAY"] == display and alias.is_symlink()
    with socket.socket(socket.AF_UNIX) as listener:
        alias.unlink()
        listener.settimeout(6)
        listener.bind(str(alias))
        listener.listen(1)
        if activate:
            s.change(CONFIG)
        # Automatic recovery has to wake itself. No stats requests or
        # simulated input during the wait for a replacement connection.
        worker, _ = listener.accept()
        alias.unlink()
        alias.symlink_to(display)
    with worker, socket.socket(socket.AF_UNIX) as server, ThreadPoolExecutor(1) as pool:
        server.settimeout(2)
        server.connect(private_env(s)["WAYLAND_DISPLAY"])
        events = {}
        result = pool.submit(registry_relay, worker, server, hidden, events)
        try:
            yield worker, events
            assert result.result(timeout=3) == set(hidden)
        finally:
            if not result.done():
                worker.shutdown(socket.SHUT_RDWR)


def exercise_recovery(s, display):
    for loss in ("socket", "seat", "finished"):
        with relay(s, display) as (worker, events):
            expect(s, status="ready", listening=True, count=0)
            copy(s, FIRST)
            expect(s, count=1)
            copy(s, picture(), "image/png")
            expect(s, count=2, images=1)
            open_panel(s)
            s.run("wtype", "-s", "70", "png")
            expect(s, matches=1)
            if loss == "socket":
                worker.shutdown(socket.SHUT_RDWR)
            else:
                worker.sendall(events[loss])
            state = expect(s, status="unavailable", listening=False, count=0, images=0, matches=0)
            assert state["timers"]["clipboard"] and listeners(s) == 0
        if loss == "seat":
            # Model a missing seat through an entire retry before replugging.
            with relay(s, display, (b"wl_seat",), activate=False):
                pass
            state = expect(s, status="unavailable", listening=False, count=0)
            assert state["timers"]["clipboard"]
        with relay(s, display, activate=False) as (worker, events):
            state = expect(s, status="ready", listening=True, count=2, images=1)
            assert not state["timers"]["clipboard"] and listeners(s) == 1
            # Ignore the initial selection and clear any search from the
            # previous connection, including the editor's preedit epoch.
            assert paste(s, "image/png") == picture()
            copy(s, b"new selection")
            expect(s, count=3, matches=3)
            if loss != "seat":
                worker.shutdown(socket.SHUT_RDWR)
                expect(s, status="unavailable", listening=False, count=0)
                if loss == "socket":
                    s.key("F2")
                    inactive(s, privacy=True)
                    s.change(CONFIG + "\n[services]\nreadOnly=true")
                    inactive(s)
                    s.change(CONFIG)
                    inactive(s, privacy=True)
            s.change(DISABLED)
        inactive(s)
    print("Capture socket, seat and device loss, retry, stale-data cleanup and cancellation OK")


def exercise_protocols(s):
    # Bind a fresh alias in the private directory. Only the new worker connects
    # to the relay. The original compositor socket is never moved or replaced.
    display = private_env(s)["WAYLAND_DISPLAY"]
    s.seat()
    alias = s.root / "wayland-clipboard-test"
    alias.symlink_to(display)
    s.env["WAYLAND_DISPLAY"] = alias.name
    s.start("--fixed-time", config=DISABLED)
    ext, wlr = b"ext_data_control_manager_v1", b"zwlr_data_control_manager_v1"
    for hidden in [(ext,), (ext, wlr)]:
        inactive(s)
        with relay(s, display, hidden) as (_, events):
            if wlr in hidden:
                state = expect(s, status="unsupported", listening=False, count=0)
                assert not state["timers"]["clipboard"]
                until(lambda: listeners(s) == 0, message="unsupported worker stopped")
            else:
                expect(s, status="ready", listening=True, count=0)
                copy(s, FIRST)
                expect(s, count=1)
                assert events["requests"] == 1
                copy(s, b"do not request", TEXT, "--sensitive")
                until(lambda: events.get("sensitive"), message="marker reached private data offer")
                copy(s, picture(), "image/png")
                expect(s, count=2, images=1)
                assert events["requests"] == 2, "marked offer must not trigger a transfer"
                open_panel(s)
                s.key("Down", "Return")
                s.wait(lambda st: st["panel"] is None, "fallback selection")
                until(lambda: paste(s) == FIRST, message="zwlr-only restoration")
            s.change(DISABLED)
    exercise_recovery(s, display)
    s.stop()
    print("Private zwlr-only capture and restoration, absent data-control teardown OK")


def exercise_output_permissions(s):
    private_env(s)
    s.seat()
    local = """
version = 2
layout.center = ["clock"]
modules.osd.enable = true
outputs.HEADLESS-2.modules.audio.enable = true
outputs.HEADLESS-2.modules.clipboard.enable = true
"""
    s.start(config=local)
    inactive(s)
    assert "disabled" in s.run(s.binary, "get", "audio", success=False)
    assert s.ses("stats")["services"]["subscriptions"] == 0
    s.add_monitor()
    expect(s, listening=True)
    copy(s, b"isolated display")
    expect(s, count=1)
    s.unplug()
    inactive(s)
    assert "disabled" in s.run(s.binary, "get", "audio", success=False)

    shared = """
version = 2
layout.center = ["clock"]
modules.clipboard.enable = true
outputs.HEADLESS-1.modules.clipboard.enable = false
"""
    s.change(shared)
    expect(s, listening=True)
    assert listeners(s) == 1
    assert "disabled" in s.run(s.binary, "open", "clipboard", success=False)
    copy(s, b"session scope")
    expect(s, count=1)
    s.change(shared.replace("clipboard.enable = true", "clipboard.enable = false"))
    inactive(s)
    copy(s, b"do not collect")
    inactive(s)
    s.stop()
    print("Clipboard and OSD follow connected outputs and respect global service policy")


def exercise_back(s, nested):
    private_env(s)
    s.seat()
    if nested:
        s.nest_niri()
    s.start(config='version=2\nlayout.right=["control-center"]\nlayout.control-center=["clipboard"]')
    expect(s, listening=True)
    copy(s, b"abcd")
    expect(s, count=1)
    if nested:
        s.click(1350, 13)
    else:
        s.ses("open", "control-center")
    def panel():
        return s.ses("stats")["outputs"][0]["panel"]
    home = until(panel, message="control center")
    for method in ("arrow", "Escape"):
        time.sleep(.1)
        s.click(home["x"] + 100, home["y"] + 30)
        until(lambda: (panel() or {}).get("height", 0) > home["height"], message="nested clipboard")
        s.wait(lambda st: st["keyboardFocus"], "nested clipboard focus")
        s.run("wtype", "-s", "70", "bcd")
        expect(s, matches=1)
        # Place the caret before the query, below the Back header.
        s.click(home["x"] + 9, home["y"] + 70)
        s.run("wtype", "-s", "70", "a")
        expect(s, matches=1)
        if method == "arrow":
            s.click(home["x"] + 22, home["y"] + 23)
        else:
            s.key("Escape")
        until(lambda: panel() == home, message="back to control center via " + method)
        # A compositor can revoke focus a dispatch after drawing the parent.
        time.sleep(.15)
        assert panel() == home
        expect(s, count=1)
    # Explicit privacy changes retire a pending destructive action and
    # private query. Returning to the picker must never arm Enter to clear.
    s.change('version=2\nlayout.right=["clipboard"]')
    s.click(1350, 13)
    s.wait(lambda st: st["panel"] == "clipboard" and st["keyboardFocus"], "direct picker")
    s.run("wtype", "-s", "70", "zzz")
    expect(s, matches=0)
    s.key("F3")
    until(lambda: (panel() or {}).get("height") == 140, message="clear confirmation")
    s.change('version=2\nlayout.right=["clipboard"]\nmodules.clipboard.privacy=true')
    expect(s, privacy=True)
    until(lambda: panel() and panel()["height"] != 140, message="confirmation retired")
    s.change('version=2\nlayout.right=["clipboard"]')
    expect(s, privacy=False, count=1, matches=1)
    assert s.ses("stats")["panel"] == "clipboard"
    s.key("F2")
    expect(s, privacy=True)
    s.key("F2")
    expect(s, privacy=False, matches=1)
    s.stop()


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, default=Path("target/release/ses"))
    parser.add_argument("--shots", type=Path)
    args = parser.parse_args()
    with Session(args.binary) as s:
        exercise_output_permissions(s)
    for nested in (False, True):
        with Session(args.binary) as s:
            exercise_back(s, nested)
    with Session(args.binary) as s:
        exercise(s, args.shots)
    with Session(args.binary) as s:
        exercise_protocols(s)


if __name__ == "__main__":
    main()
