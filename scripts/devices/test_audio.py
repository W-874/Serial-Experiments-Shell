"""Wayland input and feedback through a private Pulse daemon with null devices."""
import argparse
import json
from pathlib import Path
import sys
import time

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from headless import Session, until

MARKER = "AUDIO_PRIVATE"
CONFIG = """
[bar]
left=[]
center=[]
right=["audio","control-center"]
[controlCenter]
autoCollect=false
pinned=["microphone"]
[services]
volumeLimit=62
"""
COLLECTED = CONFIG.replace('["audio","control-center"]', '["control-center"]').replace(
    "autoCollect=false", "autoCollect=true") + """
[modules]
battery=false
network=false
bluetooth=false
brightness=false
power=false
keyboard=false
display=false
"""


def start(s):
    if s.root != Path(s.tempdir.name) or s.env["XDG_RUNTIME_DIR"] != str(s.root):
        raise RuntimeError("only run inside an isolated Session")
    path = s.root / "private-audio"
    s.env.update(PULSE_COOKIE=str(s.root / "cookie"), PULSE_RUNTIME_PATH=str(s.root / "pulse"),
                 PULSE_STATE_PATH=str(s.root / "state"))
    s.env.pop("PULSE_SERVER", None)
    daemon = s.spawn("pulseaudio", "-n", "--daemonize=no", "--exit-idle-time=-1", "--use-pid-file=no",
                     "--high-priority=no", "--realtime=no", "--disable-shm=yes", "--log-level=error",
                     "-L", f"module-native-protocol-unix socket={path}")
    s.socket("private-audio", daemon)
    s.env["PULSE_SERVER"] = f"unix:{path}"
    return daemon


def private_server(s):
    server = f"unix:{s.root}/private-audio"
    if s.env["PULSE_SERVER"] != server or not (s.root / "private-audio").is_socket():
        raise RuntimeError("private server required")
    return server


def ctl(s, *args):
    return s.run("pactl", "--server", private_server(s), *args)


def add_devices(s):
    for suffix in ("a", "b"):
        ctl(s, "load-module", "module-null-sink", "sink_name=out_" + suffix, "channels=2",
            "sink_properties=device.description=扬声器_" + MARKER + suffix)
        ctl(s, "load-module", "module-null-source", "source_name=in_" + suffix,
            "description=Mic_" + MARKER + suffix)
    ctl(s, "set-default-sink", "out_a")
    ctl(s, "set-default-source", "in_a")
    ctl(s, "set-sink-volume", "out_a", "50%", "25%")
    ctl(s, "set-sink-volume", "out_b", "38%")
    ctl(s, "set-source-volume", "in_a", "41%")


def expect(s, **fields):
    def valid(st):
        audio = st["services"]["audio"]
        return all(audio.get(key) == val for key, val in fields.items())
    st = s.wait(valid, f"audio {fields}")
    assert MARKER not in json.dumps(st)
    return st


def panel(s, name):
    s.ses("open", name)
    st = s.wait(lambda st: st["keyboardFocus"] and st["panel"] == name, name)
    time.sleep(0.1)
    return st["outputs"][0]["panel"]


def shot(s, shots, name):
    if shots:
        shots.mkdir(parents=True, exist_ok=True)
        s.shot(shots / f"private-{name}.png")


def wheel_up(s, x, y=12):
    # Sway turns both press and release of button4 into a full axis event.
    # Exactly one event should produce one two-point adjustment.
    s.swaymsg(f"seat seat0 cursor set {x} {y}")
    s.swaymsg("seat seat0 cursor press button4")


def exercise_stream(s, shots):
    # Hold a private sink input open past panel close. Only the audio details
    # page should list streams, and changing one must leave the sink alone.
    pcm = s.root / "silence.raw"
    with pcm.open("wb") as out:
        out.truncate(44100 * 2 * 2 * 30)
    stream = s.spawn("pacat", "--server", private_server(s), "--playback", "--raw",
                     "--device=out_b", "--volume=13107", "--client-name=" + MARKER, pcm)
    expect(s, apps=1, volume=38)
    assert "20%" in ctl(s, "list", "sink-inputs")
    s.key("End", "Right")
    until(lambda: "22%" in ctl(s, "list", "sink-inputs"), message="private stream volume")
    expect(s, apps=1, volume=38)
    shot(s, shots, "audio-stream")
    s.ses("close")
    expect(s, apps=0, volume=38)
    assert stream.poll() is None
    return stream


def exercise_monitor(s):
    def clients():
        return ctl(s, "list", "clients").count('application.name = "SES"')

    assert clients() == 1
    s.add_monitor()
    assert expect(s, volume=50)["services"]["subscriptions"] == 1
    assert clients() == 1
    # Scroll over the second, fractionally scaled bar. Both bars share the
    # same sink and keep the same subscription after hot-unplug.
    wheel_up(s, 1366 + 1536 - 66)
    expect(s, volume=52)
    s.unplug()
    assert expect(s, volume=52)["services"]["subscriptions"] == 1
    assert clients() == 1
    ctl(s, "set-sink-volume", "out_a", "50%", "25%")
    expect(s, volume=50)


def exercise(s, shots):
    s.seat()
    s.swaymsg("seat seat0 cursor set 100 600")
    daemon = start(s)
    s.start(config=CONFIG)
    expect(s, status="ready", outputs=0, inputs=0, volume=None)
    panel(s, "audio")
    shot(s, shots, "no-audio")
    add_devices(s)
    expect(s, outputs=2, inputs=2, volume=50, micOn=True, micVolume=41)
    shot(s, shots, "audio-devices")
    controls = panel(s, "control-center")
    wheel_up(s, controls["x"] + controls["width"] // 2, controls["y"] + 36)
    expect(s, micVolume=43, micOn=True, muted=False, volume=50)
    assert "43%" in ctl(s, "get-source-volume", "in_a")
    assert "no" in ctl(s, "get-source-mute", "in_a").lower()
    assert "50%" in ctl(s, "get-sink-volume", "out_a")
    s.ses("close")
    before = expect(s, muted=False)
    wheel_up(s, 1300)
    expect(s, volume=52)
    after = s.wait(lambda st: st["frames"] > before["frames"], "wheel redraw")
    assert 0 < after["damagePixels"] - before["damagePixels"] < 1366 * 26
    s.click(1300, 12, 2)
    expect(s, muted=True)
    ctl(s, "set-sink-mute", "out_a", "0")
    expect(s, muted=False)
    p = panel(s, "audio")
    # A real virtual pointer drag in the private compositor. Use only null sinks.
    x, y = p["x"] + 54, p["y"] + 29
    s.run(Path("target/debug/examples/test-seat").resolve(strict=True),
          s.root / s.env["WAYLAND_DISPLAY"], "--drag", str(x + 24), str(y), str(x + 238),
          "1366", "768")
    expect(s, volume=62)
    volume = ctl(s, "get-sink-volume", "out_a")
    assert "62%" in volume and "31%" in volume
    s.key("Home", "Down", "Down", "Return")
    expect(s, volume=38)
    assert ctl(s, "get-default-sink") == "out_b"
    s.key("Home", "Down", "Down", "Down", "Return")
    expect(s, micOn=False)
    s.key("End", "Return")
    until(lambda: ctl(s, "get-default-source") == "in_b", message="input switch")
    expect(s, micOn=True)
    stream = exercise_stream(s, shots)
    s.change(COLLECTED)
    panel(s, "control-center")
    expect(s, volume=38, apps=0)
    s.key("Home", "Right")
    expect(s, volume=40)
    s.key("End", "Return")
    expect(s, micOn=False, apps=0)
    assert stream.poll() is None
    stream.terminate()
    stream.wait(timeout=4)
    s.change(CONFIG + "\nreadOnly=true")
    panel(s, "audio")
    expect(s, volume=40)
    s.key("Home", "Right", "Return")
    s.click(x + 12, y)
    time.sleep(0.15)
    assert "40%" in ctl(s, "get-sink-volume", "out_b")
    assert ctl(s, "get-default-sink") == "out_b"
    s.change(CONFIG)
    expect(s, status="ready", volume=40)
    daemon.terminate()
    daemon.wait(timeout=4)
    expect(s, status="unavailable", volume=None, outputs=0, inputs=0)
    start(s)
    add_devices(s)
    expect(s, volume=50, micOn=True)
    exercise_monitor(s)
    s.change("[bar]\nleft=[]\nright=[]")
    expect(s, status="disabled", outputs=0)
    s.wait(lambda st: st["services"]["subscriptions"] == 0, "no consumers")
    until(lambda: len(list(Path(f"/proc/{s.daemon.pid}/task").iterdir())) == 1, message="worker exit")
    log = next(log for proc, log in s.children if proc is s.daemon)
    assert MARKER not in log.read_text(errors="replace")
    s.stop()
    s.start("--mock", config=CONFIG)
    wheel_up(s, 1300)
    s.click(1300, 12, 2)
    assert "50%" in ctl(s, "get-sink-volume", "out_a")
    assert "no" in ctl(s, "get-sink-mute", "out_a").lower()
    assert s.ses("stats")["services"]["subscriptions"] == 0
    print("Null devices, hotplug, mute, wheel, drag, cap, routes, streams, control center, "
          "restart, shared outputs and isolation OK")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, default=Path("target/release/ses"))
    parser.add_argument("--shots", type=Path)
    args = parser.parse_args()
    with Session(args.binary) as session:
        session.env["LC_MESSAGES"] = "C"
        exercise(session, args.shots)


if __name__ == "__main__":
    main()
