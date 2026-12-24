"""Power profile choices on a private bus, with fake UPower and PPD owners."""
import argparse
import asyncio
import json
from pathlib import Path

from dbus_next import Message, Variant as V

from private_bus import MARKER, PROPS, Fixture, calls, expect, open_panel, private_system_bus
from test_agents import PrivateSession
from test_power import Battery, CELL, cell

NAME = "org.freedesktop.UPower.PowerProfiles"
LEGACY = "net.hadess.PowerProfiles"
KEY = "power-profiles"
MODES = ["power-saver", "balanced", "performance"]
DEFAULT = """
[bar]
left=[]
center=[]
right=["battery"]
[modules]
brightness=false
audio=false
microphone=false
bluetooth=false
network=false
media=false
notifications=false
"""
CONFIG = DEFAULT + "power-profiles=true\n"
STANDALONE = CONFIG.replace('right=["battery"]', "right=[]") + "battery=false\n"


def choices(modes):
    return V("aa{sv}", [{"Driver": V("s", MARKER), "Profile": V("s", mode)} for mode in modes])


class Profiles(Fixture):
    def __init__(self, interface, modes, active):
        root = "/org/freedesktop/UPower/PowerProfiles" if interface == NAME else "/net/hadess/PowerProfiles"
        self.props = {
            "ActiveProfile": V("s", active),
            "Profiles": choices(modes),
            "PerformanceDegraded": V("s", ""),
            "ActiveProfileHolds": V("aa{sv}", [{"ApplicationId": V("s", MARKER),
                                                 "Reason": V("s", MARKER)}]),
        }
        super().__init__(interface, root, {root: {interface: self.props}})
        self.requested = []
        self.ignore = False

    def dispatch(self, msg):
        assert (msg.path, msg.interface, msg.member, msg.signature) == (self.root, PROPS, "Set", "ssv")
        assert msg.body[:2] == [self.name, "ActiveProfile"]
        value = msg.body[2]
        assert value.signature == "s" and value.value in MODES
        assert value.value in [item["Profile"].value for item in self.props["Profiles"].value]
        self.requested.append(value.value)
        if not self.ignore:
            self.change(self.root, self.name, ActiveProfile=value)
        return Message.new_method_return(msg)

    def offer(self, modes, active):
        self.change(self.root, self.name, Profiles=choices(modes), ActiveProfile=V("s", active))


async def choose(s, fixture, key):
    # A positive handshake with our own daemon is required before any input.
    s.check_seat()
    if (not fixture.calls["GetAll"] or fixture.errors or not fixture.bus.connected
            or s.ses("stats")["panel"] not in ("battery", KEY)):
        raise RuntimeError("private power panel and PPD fixture required")
    # The first battery row opens details. Standalone starts at profile 1.
    keys = (key, "Down") if key == "Home" and s.ses("stats")["panel"] == "battery" else (key,)
    await asyncio.to_thread(s.key, *keys, "Return")


async def settings(s, config):
    if s.ses("stats")["panel"]:
        s.ses("close")
        await expect(s, KEY, status="disabled", count=0, active=None)
    await asyncio.to_thread(s.change, config)
    await open_panel(s, "battery")


async def delayed_check(s, fixture, key):
    # Pause only the read immediately preceding the write.
    fixture.hold = "GetAll"
    n = fixture.calls["GetAll"]
    await choose(s, fixture, key)
    await calls(fixture, "GetAll", n + 1)
    assert fixture.held
    fixture.hold = None


def disabled(s):
    assert "disabled" in s.run(s.binary, "open", KEY, success=False)
    assert "disabled" in s.run(s.binary, "get", KEY, "--json", success=False)


async def snapshot(s, mode, active):
    result = await asyncio.to_thread(s.ses, "get", KEY, "--json")
    assert result["mode"] == mode and result["topic"] == KEY and result["status"] == "ready"
    assert result["count"] == 3 and result["active"] == active and not result["degraded"]
    assert MARKER not in json.dumps(result)


async def control_center(s, shots):
    # A control with no current service owner has no button, but must
    # keep its owner-change subscription while the panel remains open.
    await asyncio.to_thread(s.change, "version=2\nlayout.control-center=['power-profiles']")
    await open_panel(s, "control-center")

    async def controls(description, matches):
        def visible(st):
            panel = st["outputs"][0]["panel"]
            return st["panel"] == "control-center" and panel and matches(panel["height"])
        state = await asyncio.to_thread(s.wait, visible, description)
        assert state["services"]["subscriptions"] == 1
        assert state["services"]["battery"]["status"] == "disabled"
        return state["outputs"][0]["panel"]["height"]

    await expect(s, KEY, status="unavailable", feedback="noOwner")
    empty = await controls("no available controls", lambda height: height == 56)
    owner = await Profiles(NAME, MODES, "balanced").start(s)
    await expect(s, KEY, status="ready", count=3)
    row = await controls("profile picker available", lambda height: height > empty)
    await asyncio.to_thread(s.key, "Home", "Return")
    await controls("profile choices", lambda height: height > row)
    if shots:
        shots.mkdir(exist_ok=True, parents=True)
        s.shot(shots / "profiles-from-controls.png")
    await asyncio.to_thread(s.key, "Escape")
    await controls("return to control center", lambda height: height == row)
    assert not owner.requested
    await owner.close()
    await expect(s, KEY, status="unavailable", feedback="noOwner")
    await controls("profile picker removed", lambda height: height == empty)
    s.ses("close")
    await expect(s, KEY, status="disabled")


async def standalone(s, fixture, shots):
    await asyncio.to_thread(s.change, STANDALONE)
    await expect(s, "battery", status="disabled")
    assert "disabled" in s.run(s.binary, "open", "battery", success=False)
    await open_panel(s, KEY)
    st = await expect(s, KEY, status="ready", count=3, active="performance")
    assert st["services"]["subscriptions"] == 1
    await snapshot(s, "native", "performance")
    if shots:
        s.shot(shots / "profiles-standalone.png")
    await choose(s, fixture, "Home")
    st = await expect(s, KEY, active="power-saver", feedback="success")
    panel = st["outputs"][0]["panel"]
    s.check_seat()
    s.click(panel["x"] + panel["width"] // 2, panel["y"] + 72)
    await expect(s, KEY, active="balanced", feedback="success")
    await snapshot(s, "native", "balanced")
    assert fixture.requested == MODES[:2]
    s.ses("close")
    await asyncio.to_thread(s.wait, lambda st: st["services"]["subscriptions"] == 0
                            and st["readers"] == 0, "standalone consumers released")
    await asyncio.to_thread(s.change, STANDALONE.replace("power-profiles=true", "power-profiles=false"))
    disabled(s)
    s.stop()

    # The same independent panel must work in Mock without a battery or
    # any traffic to the still-present private daemon.
    reads = fixture.calls["GetAll"]
    s.spawn("wtype", "-s", "3600000", "-k", "Shift_L")
    s.start("--mock", "--fixed-time", config=STANDALONE)
    await open_panel(s, KEY)
    await snapshot(s, "mock", "balanced")
    s.key("End", "Return")
    await snapshot(s, "mock", "performance")
    assert fixture.calls["GetAll"] == reads and fixture.requested == MODES[:2]
    s.stop()


async def exercise(s, shots):
    private_system_bus(s)
    s.seat()
    s.check_seat()
    battery = await Battery().start(s)
    battery.objects[CELL] = cell(32., 45.)
    s.start("--fixed-time", config=DEFAULT)
    await expect(s, "battery", status="ready", count=1)
    await open_panel(s, "battery")
    await expect(s, KEY, status="disabled")
    s.ses("close")
    disabled(s)
    await control_center(s, shots)
    await asyncio.to_thread(s.change, CONFIG)
    await expect(s, KEY, status="disabled")
    await open_panel(s, "battery")
    await expect(s, KEY, status="unavailable", count=0, active=None)

    legacy = await Profiles(LEGACY, MODES[:2], "balanced").start(s)
    state = await expect(s, KEY, status="ready", count=2, active="balanced", degraded=False)
    assert state["services"]["subscriptions"] == 2 and state["services"]["connections"] == 1
    if shots:
        shots.mkdir(exist_ok=True, parents=True)
        s.shot(shots / "profiles-legacy.png")
    await choose(s, legacy, "Home")
    await expect(s, KEY, active="power-saver", feedback="success")
    assert legacy.requested == ["power-saver"]
    await choose(s, legacy, "End")
    await expect(s, KEY, active="balanced", feedback="success")
    assert legacy.requested == MODES[:2]

    # Both names exist. Only the newer owner may supply controls or signals.
    modern = await Profiles(NAME, MODES, "power-saver").start(s)
    await expect(s, KEY, status="ready", count=3, active="power-saver")
    before = modern.calls["GetAll"]
    legacy.signal(modern.root, PROPS, "PropertiesChanged", "sa{sv}as",
                  [NAME, {"ActiveProfile": V("s", "performance")}, []])
    modern.change(modern.root, NAME, ActiveProfileHolds=V("aa{sv}", []))
    await asyncio.sleep(.15)
    assert modern.calls["GetAll"] == before
    await choose(s, modern, "End")
    await expect(s, KEY, active="performance", feedback="success")
    assert modern.requested == ["performance"] and legacy.requested == MODES[:2]
    modern.change(modern.root, NAME, PerformanceDegraded=V("s", MARKER))
    await expect(s, KEY, active="performance", degraded=True)
    if shots:
        s.shot(shots / "profiles-degraded.png")
    modern.props["PerformanceDegraded"] = V("s", "")
    modern.change(modern.root, NAME, invalid=["PerformanceDegraded"])
    await expect(s, KEY, degraded=False)

    # A denied Set or a reply that did not actually change the active
    # profile cannot be displayed as success.
    modern.deny = "Set"
    await choose(s, modern, "Home")
    await expect(s, KEY, active="performance", feedback="denied")
    modern.deny = None
    modern.ignore = True
    await choose(s, modern, "Home")
    await expect(s, KEY, active="performance", feedback="failed")
    modern.ignore = False
    assert modern.requested == ["performance", "power-saver"]

    # Unknown, duplicate and withdrawn profiles must not create extra rows.
    modern.offer(["power-saver", MARKER, "balanced", "balanced"], "performance")
    await expect(s, KEY, count=2, active=None)
    modern.offer([MARKER], MARKER)
    await expect(s, KEY, status="unsupported", count=0, active=None)
    modern.offer(MODES, "balanced")
    await expect(s, KEY, status="ready", count=3, active="balanced")
    nsets = modern.calls["Set"]
    await delayed_check(s, modern, "End")
    modern.offer(MODES[:2], "balanced")
    modern.flush()
    await expect(s, KEY, count=2, active="balanced", feedback="stale")
    assert modern.calls["Set"] == nsets

    # Keep the previous unique connection alive but revoke its public name.
    # Neither the old endpoint nor its successor may receive a pending click.
    await delayed_check(s, modern, "Home")
    await modern.bus.release_name(NAME)
    await expect(s, KEY, count=2, active="balanced", feedback="idle")
    replacement = await Profiles(NAME, MODES, "performance").start(s)
    await expect(s, KEY, count=3, active="performance")
    modern.flush()
    await asyncio.sleep(.12)
    assert modern.calls["Set"] == nsets and legacy.requested == MODES[:2]
    assert not replacement.calls["Set"]

    await settings(s, CONFIG + "[services]\nreadOnly=true\n")
    state = await expect(s, KEY, status="ready", count=3, active="performance")
    assert state["services"]["mode"] == "readOnly"
    await snapshot(s, "readOnly", "performance")
    await choose(s, replacement, "Home")
    await asyncio.sleep(.12)
    assert not replacement.calls["Set"]
    await settings(s, CONFIG)
    await expect(s, KEY, status="ready", active="performance")
    await delayed_check(s, replacement, "Home")
    s.ses("close")
    state = await expect(s, KEY, status="disabled", count=0, active=None)
    assert state["services"]["subscriptions"] == 1
    replacement.flush()
    await asyncio.sleep(.12)
    assert not replacement.calls["Set"]
    await settings(s, DEFAULT)
    await expect(s, KEY, status="disabled", count=0)
    s.ses("close")
    await standalone(s, replacement, shots)
    assert not battery.writes
    for fixture in (replacement, modern, legacy, battery):
        await fixture.close()
    assert all(MARKER.encode() not in log.read_bytes() for _, log in s.children)
    print("Power profiles passed private legacy/modern, lifecycle, read-only, standalone, IPC and Mock")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, default=Path("target/debug/ses"))
    parser.add_argument("--shots", type=Path)
    args = parser.parse_args()
    with PrivateSession(args.binary) as s:
        asyncio.run(exercise(s, args.shots))


if __name__ == "__main__":
    main()
