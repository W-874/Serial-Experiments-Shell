"""Exercise session confirmation against a private logind stand-in, never the login bus."""
import argparse
import asyncio
from pathlib import Path
import sys

from dbus_next import Message, Variant
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "devices"))
from private_bus import address, calls, expect, open_panel, private_system_bus
from test_agents import LOGIN, SESSION, LOGIND, FOREGROUND, Login, PrivateSession

CONF = """[bar]
left=[]
center=[]
right=["power"]
[modules]
notifications=false
"""
ACTIONS = ["Lock", "Suspend", "Hibernate", "Terminate", "Reboot", "PowerOff"]


class Desktop(Login):
    def __init__(self):
        super().__init__()
        self.actions = []
        self.locked = True
        self.hibernate = "yes"
        self.replaced = False

    def dispatch(self, msg):
        if msg.member == "GetSession":
            assert msg.body == ["auto"] and msg.path == LOGIND
            return Message.new_method_return(msg, "o", [FOREGROUND + ("2" if self.replaced else "")])
        if msg.member.startswith("Can"):
            assert msg.member[3:] in ACTIONS and msg.interface == LOGIN + ".Manager"
            return Message.new_method_return(msg, "s", [self.hibernate if msg.member == "CanHibernate" else "challenge"])
        assert msg.member in ACTIONS
        if msg.member in {"Lock", "Terminate"}:
            assert msg.path == FOREGROUND and msg.interface == SESSION and msg.body == []
        else:
            assert msg.path == LOGIND and msg.interface == LOGIN + ".Manager" and msg.body == [True]
        self.actions.append(msg.member)
        if msg.member == "Lock" and self.locked:
            self.change(FOREGROUND, SESSION, LockedHint=Variant("b", True))
        return Message.new_method_return(msg)


async def exercise(s, shots):
    private_system_bus(s)
    s.seat()
    s.check_seat()
    fixture = await Desktop().start(s)
    s.start("--fixed-time", config=CONF)
    assert s.ses("stats")["services"]["subscriptions"] == 0

    async def keys(*seq):
        s.check_seat()
        # Require positive identification of this particular daemon on our
        # bus before allowing ANY keyboard action.
        if not fixture.calls["GetSession"] or not fixture.calls["CanReboot"]:
            raise RuntimeError("no private logind handshake")
        await asyncio.to_thread(s.key, *seq)

    async def open_menu():
        if s.ses("stats")["panel"]:
            s.ses("close")
            await expect(s, "session", status="disabled")
        await open_panel(s, "power")
        await expect(s, "session", status="ready", active=True)
        await asyncio.sleep(.12)

    async def choose(index):
        await keys("Home", *(["Right"] * index), "Return")
        await asyncio.to_thread(s.wait, lambda st: (st["outputs"][0]["panel"] or {}).get("height") == 142,
                                "explicit confirmation page")

    await open_menu()
    await calls(fixture, "GetSession", 1)
    if shots:
        shots.mkdir(exist_ok=True, parents=True)
        s.shot(shots / "session.png")
    for index, method in enumerate(ACTIONS):
        if index:
            await open_menu()
        await choose(index)
        if shots and method == "PowerOff":
            s.shot(shots / "confirm.png")
        await keys("Escape")
        assert fixture.actions == ACTIONS[:index]
        await choose(index)
        await keys("End", "Return")
        await expect(s, "session", feedback="success")
        assert fixture.actions == ACTIONS[:index+1]
        if method == "Lock":
            await expect(s, "session", active=False)
            fixture.change(FOREGROUND, SESSION, LockedHint=Variant("b", False))
            await expect(s, "session", active=True)
    print("Six separate session confirmations, Escape, actual method names and arguments OK")

    fixture.locked = False
    await open_menu()
    await choose(0)
    await keys("End", "Return")
    await expect(s, "session", feedback="timeout")
    assert fixture.actions == ACTIONS + ["Lock"]
    fixture.deny = "PowerOff"
    await open_menu()
    await choose(5)
    await keys("End", "Return")
    await expect(s, "session", feedback="denied")
    fixture.deny = None
    await open_menu()
    await choose(3)
    fixture.replaced = True
    await keys("End", "Return")
    await expect(s, "session", feedback="stale")
    fixture.replaced = False
    fixture.hibernate = "na"
    await open_menu()
    await expect(s, "session", hibernate=False)
    await choose(4)
    fixture.change(FOREGROUND, SESSION, Active=Variant("b", False))
    await expect(s, "session", active=False)
    await keys("End", "Return")
    assert fixture.actions == ACTIONS + ["Lock"]
    fixture.change(FOREGROUND, SESSION, Active=Variant("b", True))
    await expect(s, "session", active=True)
    await choose(4)
    await fixture.close()
    await expect(s, "session", status="unavailable")
    replacement = await Desktop().start(s)
    await expect(s, "session", status="ready", active=True)
    await keys("Return")
    assert not replacement.actions
    await asyncio.to_thread(s.change, CONF + "\npower=false\nlock=false\n")
    await expect(s, "session", status="disabled")
    for panel in ("power", "lock"):
        assert "disabled" in s.run(s.binary, "open", panel, success=False)
    await asyncio.to_thread(s.change, CONF + "\n[services]\nreadOnly=true\n")
    await open_menu()
    await keys("Home", "Return", "End", "Return")
    assert not replacement.actions
    s.stop()
    before = replacement.calls.copy()
    # Reattach a live virtual keyboard for the new client. Sway can leave
    # a keyless seat after the last one-shot wtype keyboard disconnected.
    s.spawn("wtype", "-s", "3600000", "-k", "Shift_L")
    s.start("--mock", "--fixed-time", config=CONF)
    await open_panel(s, "power")
    await keys("End", "Return", "End", "Return")
    assert before == replacement.calls
    s.stop()
    await replacement.close()
    print("Absent locker, denied power, disabled capability, stale target, owner replacement, read-only and mock OK")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, default=Path("target/release/ses"))
    parser.add_argument("--shots", type=Path)
    args = parser.parse_args()
    session = PrivateSession(args.binary)
    session.env["DBUS_SYSTEM_BUS_ADDRESS"] = address(session)
    with session as s:
        asyncio.run(exercise(s, args.shots))


if __name__ == "__main__":
    main()
