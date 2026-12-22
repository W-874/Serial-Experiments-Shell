"""Independent microphone, media and calendar panels on a disposable display."""
import argparse
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "devices"))
from private_bus import private_system_bus
from headless import Session, until
import test_audio as audio
import test_media as media

ALONE = """
[bar]
enable=false
[modules]
clock=false
audio=false
notifications=false
control-center=false
launcher=false
"""


def invisible(s):
    def idle(st):
        output, = st["outputs"]
        return (not st["keyboardFocus"] and not st["panel"] and not st["readers"]
                and not any(st["timers"].values()) and not st["niriListening"]
                and not output["surfaces"] and not output["shmBytes"]
                and not any(st["services"][k] for k in ("connections", "subscriptions", "matches", "calls")))
    s.wait(idle, "independent panel teardown")


def open_panel(s, name, height):
    s.ses("open", name)

    def ready(st):
        output, = st["outputs"]
        box = output["panel"]
        return (st["keyboardFocus"] and st["panel"] == name and box and not output["bar"] and
                box["width"] == 360 and box["height"] == height and box["y"] == 0)
    st = s.wait(ready, f"standalone {name}")
    assert st["services"]["subscriptions"] == int(name != "calendar")
    assert st["timers"]["minute"] == (name == "calendar")
    if name != "microphone":
        assert st["outputs"][0]["panel"]["x"] == 503
    return st


def exercise(s, shots):
    private_system_bus(s)
    media.private_session_bus(s)
    audio.start(s)
    audio.add_devices(s)
    s.seat()
    s.swaymsg("seat seat0 cursor set 100 620")
    s.config.write_text(ALONE)
    s.daemon = s.spawn(s.binary, "daemon", "--config", s.config)
    s.socket("ses-*/v1.sock", s.daemon)
    invisible(s)
    for parent in ("audio", "hub", "control-center"):
        assert "disabled" in s.run(s.binary, "open", parent, success=False)

    open_panel(s, "calendar", 300)
    before = s.ses("stats")["frames"]
    s.key("Right")
    s.wait(lambda st: st["frames"] > before, "keyboard month navigation")
    s.key("Escape")
    invisible(s)

    open_panel(s, "media", 60)
    media.start_player(s, paused=True, seconds=30)
    st = open_panel(s, "media", 110)
    assert st["services"]["media"]["hasTrack"] and not st["services"]["media"]["playing"]
    assert not st["playing"] and not st["timers"]["progress"]
    if shots:
        shots.mkdir(parents=True, exist_ok=True)
        s.shot(shots / "standalone-player.png")
    s.ses("key", "play-pause")
    s.wait(lambda st: st["playing"] and st["timers"]["progress"], "player progress")
    s.key("Escape")
    invisible(s)

    open_panel(s, "microphone", 138)
    audio.expect(s, micOn=True, micVolume=41)
    s.key("Home", "Return")
    audio.expect(s, micOn=False)
    s.key("End", "Return")
    until(lambda: audio.ctl(s, "get-default-source") == "in_b", message="standalone route")
    audio.expect(s, micOn=True)
    assert audio.ctl(s, "get-default-sink") == "out_a"
    s.change(ALONE + "calendar=false\nmicrophone=false\nmedia=false\n")
    invisible(s)
    for name in ("calendar", "media", "microphone"):
        assert "disabled" in s.run(s.binary, "open", name, success=False)
    s.stop()
    print("Bar-free media, calendar and microphone panels, independent controls and teardown OK")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, default=Path("target/release/ses"))
    parser.add_argument("--shots", type=Path)
    args = parser.parse_args()
    with Session(args.binary) as session:
        exercise(session, args.shots)
