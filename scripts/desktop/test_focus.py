"""Use a real terminal as the external pointer target in private compositors."""
from pathlib import Path
import argparse
import sys
import subprocess
import time

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from headless import Session, until


def exercise(s, nested):
    s.seat()
    if nested:
        s.nest_niri()
    else:
        s.swaymsg("create_output")
        s.swaymsg("output HEADLESS-2 mode 1024x768 position 1366 0")
        s.swaymsg("focus output HEADLESS-2")
    # Foot reports the actual click to the child through its private pty.
    s.spawn("foot", "--config=/dev/null", "sh", "-c",
            r"printf '\033[?1000h'; stty raw -echo; cat > keys")
    keys = s.root / "keys"
    until(keys.exists, message="terminal with mouse reporting")
    s.start("--read-only", config="[bar]\nright=['audio']")
    s.wait(lambda st: st["outputs"][0]["bar"], "bar")
    if nested:
        s.ses("open", "audio")
        s.wait(lambda st: st["keyboardFocus"], "shortcut focus")
        s.run("niri", "msg", "action", "screenshot")
        s.wait(lambda st: not st["keyboardFocus"] and not st["panel"], "screenshot focus")
        def physical(command):
            subprocess.run([Path("target/debug/examples/test-ime").resolve(),
                            s.root / s.outer_display, "--physical"],
                           input=command + "\n", text=True, check=True, env=s.env, timeout=4)
        physical("select")
        time.sleep(.3)
        assert "image/png" in s.run("wl-paste", "--list-types").splitlines()
        # After the capture the next printable key reaches Foot.
        physical("pinyin")
        until(lambda: b"nihao" in keys.read_bytes(), message="terminal after capture")
    for x in (1347, 1348):
        s.swaymsg(f"seat seat0 cursor set {x} 12")
        time.sleep(.09)
    s.click(1348, 12)
    st = s.wait(lambda st: st["panel"] == "audio", "pointer-opened audio panel")
    assert st["auxiliary"] == 0
    s.click(1120, 50)
    s.wait(lambda st: st["keyboardFocus"], "focus on demand")
    x = 500 if nested else 1680
    s.swaymsg(f"seat seat0 cursor set {x} 400")
    time.sleep(.09)
    assert s.ses("stats")["panel"] == "audio"
    s.click(x, 400)
    until(lambda: b"\x1b[M " in keys.read_bytes(), message="first press reached Foot")
    s.wait(lambda st: not st["panel"], "external focus closes panel")
    s.stop()
    print("niri capture and pointer" if nested else "Sway cross-output pointer", "OK")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", default="target/debug/ses")
    args = parser.parse_args()
    for nested in (False, True):
        with Session(args.binary) as s:
            exercise(s, nested)
