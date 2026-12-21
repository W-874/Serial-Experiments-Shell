"""Exercise real allocation and teardown without a performance sampling window.

All clients use an ephemeral Sway session, private buses, local silent mpv
and an empty Pulse server. Never target a login session.
"""
import argparse
from pathlib import Path

from private_bus import private_system_bus
from test_audio import add_devices, start
from test_media import private_session_bus, start_player
from headless import Session, until

CONFIG = """
[bar]
left = []
center = []
right = []
[modules]
notifications = false
calendar = false
"""


def exercise(s):
    s.seat()
    s.swaymsg("seat seat0 cursor set 100 600")
    private_system_bus(s)
    private_session_bus(s)
    start(s)
    add_devices(s)
    start_player(s, paused=True, seconds=30)
    s.start("--fixed-time", "--read-only", config=CONFIG)
    proc = Path("/proc") / str(s.daemon.pid)

    def settled():
        st = s.ses("stats")
        output, = st["outputs"]
        services = st["services"]
        if (st["panel"] or st["keyboardFocus"] or any(st["timers"].values())
                or any(services[k] for k in ("subscriptions", "matches", "connections", "calls", "reconnects"))
                or output["surfaces"] != 1 or len(list((proc / "task").iterdir())) != 1):
            return None
        return (len(list((proc / "fd").iterdir())), output["slots"], output["shmBytes"])

    base = until(settled, message="no idle driver")
    for i in range(100):
        panel, adapter = [("hub", "media"), ("audio", "audio"), ("bluetooth", "bluetooth"),
                          ("network", "network"), ("brightness", "brightness")][i % 5]
        s.ses("open", panel)

        def mapped(st):
            output, = st["outputs"]
            info = st["services"][adapter]
            if adapter == "media":
                observed = info["hasTrack"] and not info["playing"]
            elif adapter == "audio":
                observed = info["status"] == "ready" and info["outputs"] == 2
            elif adapter == "brightness":
                observed = info["status"] in ("ready", "unsupported")
            else:
                # Private bus deliberately has no owner for these names.
                observed = info["status"] == "unavailable" and st["services"]["connections"] == 1
            return (observed and st["keyboardFocus"] and output["panel"] and output["slots"] > base[1]
                    and output["surfaces"] == 3 and st["services"]["subscriptions"] == 1)

        s.wait(mapped, f"live {adapter} mapping")
        s.ses("close")
        until(lambda: settled() == base, message=f"retained resources after {panel} cycle {i+1}")
    s.stop()
    print("100 open/close cycles, all workers and observers released, original FD count and Bar buffers restored")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, default=Path("target/release/ses"))
    args = parser.parse_args()
    with Session(args.binary) as session:
        exercise(session)
