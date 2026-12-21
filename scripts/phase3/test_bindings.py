"""Check the public niri KDL on a nested seat and private Pulse devices."""
import argparse
from contextlib import ExitStack
import os
from pathlib import Path
import re

from test_daily import PrivateSession, ROOT, private_system_bus, pulse, media
from test_fcitx import check_private, physical_keyboard

CONF = """
[bar]
left = ["launcher", "workspaces"]
center = ["clock"]
right = ["audio", "control-center"]
[controlCenter]
pinned = ["microphone", "clipboard"]
autoCollect = false
[modules]
clipboard = true
media = false
brightness = false
osd = true
[launcher]
history = false
"""


def exercise(s, stack):
    private_system_bus(s)
    media.private_session_bus(s)
    pulse.start(s)
    pulse.add_devices(s)
    s.seat()
    s.check_seat()
    check_private(s)
    # Make sure every spawned command resolves to this exact build.
    bindir = s.root / "bin"
    bindir.mkdir()
    (bindir / "ses").symlink_to(s.binary)
    s.env.update(PATH=str(bindir) + os.pathsep + s.env["PATH"], XDG_DATA_DIRS=str(s.root / "empty"))
    bindings = (ROOT / "docs/phase3/bindings.kdl").read_text()
    # Only allow the documented form of a single non-shell SES command.
    block, *body, end = bindings.strip().splitlines()
    if (block != "binds {" or end != "}" or not body or
            any(not re.fullmatch(r'    [A-Za-z0-9+]+(?: repeat=false)? \{ spawn "ses" "(key|toggle)" "[a-z-]+"; \}',
                                 line) for line in body)):
        raise RuntimeError("unexpected test binding")
    s.nest_niri(bindings=bindings)
    s.check_seat()
    check_private(s)
    s.start("--fixed-time", config=CONF)
    s.wait(lambda st: st["niri"] and st["clipboard"]["listening"], "nested desktop")
    pulse.expect(s, volume=50)

    keyboard, send = physical_keyboard(s, True, stack)
    for key, panel in (("space", "launcher"), ("v", "clipboard"), ("n", "clock"), ("comma", "control-center")):
        # The winit backend uses Alt as Mod.
        send("mod-" + key)
        s.wait(lambda st: st["panel"] == panel and st["keyboardFocus"], f"niri Mod+{key}")
        if panel == "launcher":
            send("volume-up")
            st = s.wait(lambda st: (st["osd"] or {}).get("percent") == 55, "niri hardware key OSD")
            assert st["keyboardFocus"] and st["panel"] == panel
            pulse.expect(s, volume=55)
            send("volume-down")
            pulse.expect(s, volume=50)
        send("escape")
        s.wait(lambda st: st["panel"] is None and not st["keyboardFocus"], "focus returned")
    keyboard.stdin.close()
    assert keyboard.wait(timeout=3) == 0
    s.stop()
    print("Documented niri panel keys, audio keys, OSD and focus on the private seat OK")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, default=Path("target/release/ses"))
    args = parser.parse_args()
    with PrivateSession(args.binary) as session, ExitStack() as stack:
        exercise(session, stack)
