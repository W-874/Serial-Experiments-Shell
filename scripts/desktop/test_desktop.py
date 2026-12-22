"""Observe only private compositors. No host IPC, titles or workspace actions."""
import argparse
import json
from pathlib import Path
import socket
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from headless import Session, until

AUTO = "[bar]\nright=[]\n"
GENERIC = '[compositor]\nadapter="wayland"\n' + AUTO
EMPTY = "[bar]\nleft=[]\nright=[]\n"
MARKER = "PRIVATE-SES-FEED"


def entry(s, name="HEADLESS-1"):
    return next(o for o in s.ses("stats")["outputs"] if o["name"] == name)


def ready(s):
    state = s.wait(lambda st: st["compositor"].get("workspaces") and
                   st["compositor"].get("toplevels") and st["outputs"][0]["activeWorkspace"],
                   "workspace group, activated workspace and foreign toplevel list")
    assert state["compositor"]["adapter"] == "wayland"
    assert not state["niriListening"] and not state["timers"]["reconnect"]
    return state


def sway(s):
    s.seat()
    s.start("--fixed-time", config=AUTO)
    ready(s)
    assert Path(s.env["SWAYSOCK"]).parent == s.root and Path(s.env["XDG_RUNTIME_DIR"]) == s.root
    child = s.spawn("foot", "--config=/dev/null", "--title=" + MARKER, "sleep", "600")
    until(lambda: entry(s)["hasTitle"], message="active private toplevel")
    assert MARKER not in json.dumps(s.ses("stats"))
    first = entry(s)["activeWorkspace"]
    s.swaymsg("workspace number 2")
    s.wait(lambda st: st["outputs"][0]["workspaces"] == 2 and
           st["outputs"][0]["activeWorkspace"] != first and not st["outputs"][0]["hasTitle"],
           "atomic workspace switch")
    s.click(53, 12)
    until(lambda: entry(s)["hasTitle"] and entry(s)["activeWorkspace"] == first,
          message="ext-workspace activation and compositor confirmation")
    s.add_monitor()
    until(lambda: entry(s, "HEADLESS-2")["workspaces"] > 0,
          message="workspace membership on hotplug")
    assert entry(s, "HEADLESS-2")["activeWorkspace"] != first
    s.swaymsg("focus output HEADLESS-1")
    s.swaymsg("move container to output HEADLESS-2")
    s.swaymsg("focus output HEADLESS-2")
    until(lambda: entry(s, "HEADLESS-2")["hasTitle"] and not entry(s)["hasTitle"],
          message="activated window moved to second screen")
    s.unplug()
    until(lambda: entry(s)["hasTitle"], message="window reassigned after unplug")
    s.change(GENERIC + "left=['workspaces']\n")
    lean = s.wait(lambda st: not st["compositor"]["toplevels"] and
                  not st["outputs"][0]["hasTitle"], "drop title subscription")
    assert lean["compositor"]["workspaces"]
    s.change(EMPTY)
    empty = s.wait(lambda st: not st["compositor"]["workspaces"], "drop workspace subscription")
    assert empty["outputs"][0]["workspaces"] == 0 and empty["services"]["subscriptions"] == 0
    s.change(AUTO)
    ready(s)
    child.terminate()
    child.wait(timeout=5)
    until(lambda: not entry(s)["hasTitle"], message="destroyed toplevel")
    s.stop()

    # Explicit Wayland selection must ignore even a live NIRI_SOCKET.
    path = s.root / "decoy.sock"
    with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as decoy:
        decoy.bind(str(path))
        decoy.listen()
        decoy.setblocking(False)
        s.env["NIRI_SOCKET"] = str(path)
        s.start("--fixed-time", config=GENERIC)
        ready(s)
        try:
            decoy.accept()
            raise AssertionError("explicit Wayland mode opened an IPC socket")
        except BlockingIOError:
            pass
        s.stop()
        s.start("--mock", "--fixed-time", config=GENERIC)
        assert s.ses("stats")["compositor"] == {"adapter": "mock"}
        s.stop()
        # An inherited socket name alone is not proof of a niri session.
        # A silent peer must time out while local UI and IPC stay available.
        decoy.settimeout(4)
        s.start("--fixed-time", config=AUTO)
        connection, _ = decoy.accept()
        with connection:
            connection.settimeout(5)
            assert connection.makefile("rb").readline() == b'"EventStream"\n'
            assert s.ses("stats")["niriListening"]
            ready(s)
            assert not connection.recv(1)
        s.stop()
    assert path.is_socket()  # A stale filesystem entry with no listener.
    s.start("--fixed-time", config=AUTO)
    ready(s)
    s.stop()
    print("Wayland workspaces, actions, title revocation, multi-output and adapter isolation OK")


def nested(s):
    s.seat()
    s.nest_niri()
    s.start("--fixed-time", config=GENERIC)
    ready(s)
    explicit = '[compositor]\nadapter="niri"\n' + AUTO
    s.change(explicit)
    st = s.wait(lambda st: st["niri"], "explicit niri stream")
    assert st["compositor"]["adapter"] == "niri"
    child = s.spawn("foot", "--config=/dev/null", "--title=" + MARKER, "sleep", "600")
    s.wait(lambda st: st["outputs"][0]["hasTitle"], "niri title available")
    s.change(explicit + "left=['workspaces']\n")
    s.wait(lambda st: st["niri"] and st["outputs"][0]["activeWorkspace"] and
           not st["outputs"][0]["hasTitle"], "retain workspaces without window labels")
    s.change(explicit)
    st = s.wait(lambda st: st["niri"] and st["outputs"][0]["hasTitle"],
                "obtain a fresh window snapshot when labels return")
    assert MARKER not in json.dumps(st)
    child.terminate()
    child.wait(timeout=5)
    s.change(GENERIC)
    ready(s)
    s.change(AUTO)
    s.wait(lambda st: st["niri"], "auto-selected niri")
    s.stop()
    print("Nested niri live adapter replacement and auto-detection OK")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", required=True)
    args = parser.parse_args()
    for test in (sway, nested):
        with Session(args.binary) as session:
            test(session)
