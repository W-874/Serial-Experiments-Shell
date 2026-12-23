"""Confirm BlueZ bond removal and independent trust changes using a private bus and headless Sway only."""
import argparse
import asyncio
import json
from pathlib import Path

from dbus_next import Message, Variant as V
from private_bus import MARKER, PROPS, address, calls, expect, open_panel, private_system_bus
import test_audio as audio
from test_radios import (
    ADAPTER, BASE, BT, DEVICE, HEADSET, PHONE, RADIO, BlueZ, Session, activate, shot, until,
)

CONFIG = BASE.replace('["bluetooth", "network"]', '["bluetooth"]') + "\nnetwork = false\n"
LOCAL, REMOTE, OTHER = ("02:00:00:00:00:0" + str(i) for i in (1, 2, 3))


class Details(BlueZ):
    def __init__(self):
        super().__init__()
        self.objects[RADIO][ADAPTER]["Address"] = V("s", LOCAL)
        for path, identity in ((HEADSET, REMOTE), (PHONE, OTHER)):
            self.objects[path][DEVICE].update(Address=V("s", identity), AddressType=V("s", "public"))
        self.delay_device = False
        self.remove_first = False
        self.removed = None

    def receive(self, msg):
        if (self.delay_device and msg.path == HEADSET and msg.interface == PROPS
                and msg.member == "GetAll" and msg.body == [DEVICE]):
            self.hold = "GetAll"
            self.delay_device = False
        return super().receive(msg)

    def dispatch(self, msg):
        # No discovery, Disconnect, Pair, Trusted, or adapter power writes
        # are part of removing a previously disconnected device.
        assert (msg.path, msg.interface, msg.member) == (RADIO, ADAPTER, "RemoveDevice")
        assert msg.signature == "o" and msg.body == [HEADSET]
        controller, peer = self.objects[RADIO][ADAPTER], self.objects[HEADSET][DEVICE]
        assert controller["Address"].value == LOCAL and controller["Powered"].value
        assert peer["Adapter"].value == RADIO and peer["Address"].value == REMOTE
        assert peer["Paired"].value and peer["Trusted"].value and not peer["Connected"].value
        if self.remove_first:
            self.removed = self.remove(HEADSET)
        return Message.new_method_return(msg)


class Trust(Details):
    def __init__(self):
        super().__init__()
        self.requested = []
        self.signal_first = True

    def dispatch(self, msg):
        assert (msg.path, msg.interface, msg.member) == (HEADSET, PROPS, "Set")
        assert msg.signature == "ssv" and msg.body[:2] == [DEVICE, "Trusted"]
        peer = self.objects[HEADSET][DEVICE]
        assert peer["Address"].value == REMOTE and peer["Paired"].value
        value = msg.body[2]
        assert value.signature == "b" and value.value is not peer["Trusted"].value
        self.requested.append(value.value)
        if self.signal_first:
            self.change(HEADSET, DEVICE, Trusted=value)
        return Message.new_method_return(msg)


def isolated(s):
    display = (s.root / s.env["WAYLAND_DISPLAY"]).resolve(strict=True)
    if (s.env["DBUS_SYSTEM_BUS_ADDRESS"] != address(s) or not (s.root / "test-system-bus").is_socket()
            or s.env.get("WLR_BACKENDS") != "headless" or s.sway.poll() is not None
            or display.parent != s.root or not display.is_socket() or "WAYLAND_SOCKET" in s.env):
        raise RuntimeError("a private test system bus and headless display are required")


async def keys(s, *names):
    isolated(s)
    await asyncio.to_thread(s.key, *names)


async def panel_height(s, check):
    def ready(st):
        panel = st["outputs"][0]["panel"]
        return st["panel"] == "bluetooth" and st["keyboardFocus"] and panel and check(panel["height"])
    st = await asyncio.to_thread(s.wait, ready, "Bluetooth page transition")
    return st["outputs"][0]["panel"]["height"]


async def show_list(s):
    await open_panel(s, "bluetooth")
    await expect(s, "bluetooth", status="ready", count=2, powered=True, paired=1, connected=False)


async def show_confirmation(s, shots=None):
    isolated(s)
    await activate(s, 2)
    detail = await panel_height(s, lambda h: h >= 175)
    shot(s, shots, "bluetooth-details")
    await activate(s, 1)
    await panel_height(s, lambda h: h < detail)
    shot(s, shots, "bluetooth-remove")
    return detail


async def stale_confirmation(s, bt, shots):
    await show_list(s)
    detail = await show_confirmation(s, shots)
    await keys(s, "Escape")
    await panel_height(s, lambda h: h == detail)
    assert not bt.calls["RemoveDevice"] and not bt.writes
    await activate(s, 1)
    await panel_height(s, lambda h: h < detail)
    bt.change(HEADSET, DEVICE, Connected=V("b", True))
    await expect(s, "bluetooth", connected=True)
    # The old confirmation has been retired. A fresh activation on the
    # list can only enter details, never remove or disconnect the headset.
    await keys(s, "End", "Return")
    assert not bt.calls["RemoveDevice"] and not bt.writes
    s.ses("close")
    bt.change(HEADSET, DEVICE, Connected=V("b", False))
    await show_list(s)


async def preflight(s, bt):
    # Silently change the fixture after the UI has confirmed its cached
    # identity. Both reads must be live, even without a PropertiesChanged.
    for path, interface, field, value in [
        (RADIO, ADAPTER, "Powered", V("b", False)),
        (RADIO, ADAPTER, "Address", V("s", OTHER)),
        (HEADSET, DEVICE, "Address", V("s", OTHER)),
        (HEADSET, DEVICE, "AddressType", V("s", "random")),
        (HEADSET, DEVICE, "Adapter", V("o", "/org/bluez/hci8")),
        (HEADSET, DEVICE, "Connected", V("b", True)),
        (HEADSET, DEVICE, "Paired", V("b", False)),
    ]:
        await show_confirmation(s)
        props = bt.objects[path][interface]
        original = props[field]
        props[field] = value
        expected = bt.calls["GetAll"] + (1 if path == RADIO else 2)
        await keys(s, "End", "Return")
        await calls(bt, "GetAll", expected)
        await expect(s, "bluetooth", feedback="stale", count=2)
        props[field] = original
        assert not bt.writes and not bt.calls["RemoveDevice"]


async def hold_check(s, bt):
    await show_confirmation(s)
    bt.delay_device = True
    await keys(s, "End", "Return")
    await asyncio.to_thread(until, lambda: bool(bt.held), message="BlueZ held peer properties")
    await expect(s, "bluetooth", feedback="applying")


async def invalidate(s, bt):
    await hold_check(s, bt)
    bt.change(HEADSET, DEVICE, Connected=V("b", True))
    await expect(s, "bluetooth", feedback="stale", connected=True)
    bt.flush()
    bt.change(HEADSET, DEVICE, Connected=V("b", False))
    await expect(s, "bluetooth", connected=False)
    # Keep the same destination path and identity, but change which row
    # occupies its original index before the delayed read completes.
    await hold_check(s, bt)
    bt.change(PHONE, DEVICE, Paired=V("b", True), Alias=V("s", "A second device"))
    await expect(s, "bluetooth", feedback="stale", paired=2)
    bt.flush()
    bt.change(PHONE, DEVICE, Paired=V("b", False))
    await expect(s, "bluetooth", paired=1)
    await hold_check(s, bt)
    s.ses("close")
    await expect(s, "bluetooth", feedback="cancelled", count=1)
    bt.flush()
    await show_list(s)
    await hold_check(s, bt)
    await bt.bus.release_name(BT)
    await expect(s, "bluetooth", status="unavailable", count=0)
    new = await Details().start(s)
    await expect(s, "bluetooth", status="ready", feedback="idle", count=2)
    bt.flush()
    bt.change(HEADSET, DEVICE, Connected=V("b", True))
    await asyncio.sleep(0.1)
    await expect(s, "bluetooth", connected=False)
    assert not bt.calls["RemoveDevice"] and not bt.writes and not new.writes
    await bt.close()
    print("BlueZ confirmation, identity, reconnection, reordering, panel exit and owner change OK")
    return new


async def confirmed(s, bt):
    bt.deny = "RemoveDevice"
    await show_confirmation(s)
    await keys(s, "End", "Return")
    await calls(bt, "RemoveDevice", 1)
    await expect(s, "bluetooth", feedback="denied", count=2, paired=1)
    bt.deny = None

    # An InterfacesRemoved by itself cannot acknowledge the method.
    bt.remove_first = True
    bt.hold = "RemoveDevice"
    await show_confirmation(s)
    await keys(s, "End", "Return")
    await calls(bt, "RemoveDevice", 2)
    await expect(s, "bluetooth", feedback="applying", count=1, paired=0)
    assert bt.held and bt.removed
    bt.flush()
    await expect(s, "bluetooth", feedback="success", count=1)
    bt.add(HEADSET, bt.removed)
    await expect(s, "bluetooth", count=2, paired=1)

    # A rediscovered object on the same path must not inherit the pending
    # operation, even when its new properties are byte-for-byte identical.
    bt.hold = "RemoveDevice"
    await show_confirmation(s)
    await keys(s, "End", "Return")
    await calls(bt, "RemoveDevice", 3)
    await expect(s, "bluetooth", feedback="applying", count=1, paired=0)
    bt.add(HEADSET, bt.removed)
    await expect(s, "bluetooth", feedback="stale", count=2, paired=1)
    bt.flush()
    await asyncio.sleep(0.1)
    await expect(s, "bluetooth", feedback="stale", count=2, paired=1)

    # Acknowledgement before the signal cannot create an optimistic success.
    bt.remove_first = False
    await show_confirmation(s)
    await keys(s, "End", "Return")
    await calls(bt, "RemoveDevice", 4)
    await expect(s, "bluetooth", feedback="applying", count=2, paired=1)
    bt.change(HEADSET, DEVICE, Paired=V("b", False))
    await expect(s, "bluetooth", feedback="applying", count=2, paired=0)
    removed = bt.remove(HEADSET)
    await expect(s, "bluetooth", feedback="success", count=1, paired=0)
    assert removed[DEVICE]["Trusted"].value
    assert bt.writes == ["RemoveDevice"] * 3
    removed[DEVICE]["Paired"] = V("b", True)
    bt.add(HEADSET, removed)
    await expect(s, "bluetooth", count=2, paired=1)
    print("BlueZ denial, path reuse and exact Adapter1.RemoveDevice in both reply orders OK")


async def restrictions(s, bt):
    await hold_check(s, bt)
    await asyncio.to_thread(s.change, CONFIG + "bluetooth = false\n")
    await expect(s, "bluetooth", status="disabled")
    bt.flush()
    await asyncio.to_thread(s.change, CONFIG + "\n[services]\nreadOnly = true\n")
    await show_list(s)
    before = bt.calls["GetAll"]
    await activate(s)  # read-only heading has no switch or discovery target
    await keys(s, "End", "Return")
    assert bt.calls["GetAll"] == before
    assert bt.calls["RemoveDevice"] == 4 and bt.writes == ["RemoveDevice"] * 3
    assert not bt.errors
    log = next(path for proc, path in s.children if proc is s.daemon)
    diagnostics = json.dumps(s.ses("stats")) + log.read_text(errors="replace")
    assert all(text not in diagnostics for text in (MARKER, HEADSET, LOCAL, REMOTE, OTHER))
    print("BlueZ pending disable, read-only guard, no trust writes and diagnostic redaction OK")


async def routing(s, bt, shots):
    isolated(s)
    audio.private_server(s)
    writes = list(bt.writes)
    await asyncio.to_thread(s.change, CONFIG.replace("audio = false", "audio = true"))
    await show_list(s)
    bt.change(HEADSET, DEVICE, Connected=V("b", True))
    await expect(s, "bluetooth", connected=True)
    await activate(s, 2)
    await panel_height(s, lambda h: h >= 175)
    await activate(s, 1)
    await expect(s, "audio", status="ready", outputs=2, volume=50)
    await panel_height(s, lambda h: h >= 134)
    shot(s, shots, "bluetooth-audio")
    await keys(s, "End", "Return")
    await expect(s, "audio", volume=38)
    assert audio.ctl(s, "get-default-sink") == "out_b"
    await keys(s, "Escape")
    await expect(s, "audio", status="disabled")
    await expect(s, "bluetooth", status="ready", connected=True, count=2)
    assert not bt.errors and bt.writes == writes
    print("Connected headset routes through the active Pulse output list without radio writes OK")


async def trust_changes(s, shots):
    private_system_bus(s)
    s.seat()
    isolated(s)
    s.swaymsg("seat seat0 cursor set 100 500")
    bt = await Trust().start(s)
    s.start("--fixed-time", config=CONFIG)
    await show_list(s)

    async def choose(connected=False):
        await activate(s, 2)
        await panel_height(s, lambda h: h > 175)
        await activate(s, 1 if connected else 2)
        await panel_height(s, lambda h: h == 142)

    await choose()
    await keys(s, "Escape")
    await panel_height(s, lambda h: h > 175)
    await keys(s, "Escape")
    assert not bt.calls["Set"]

    # A different owner or stale trust bit must invalidate the intent
    # instead of inverting an updated value. No optimistic status change.
    await choose()
    props = bt.objects[HEADSET][DEVICE]
    props["Trusted"] = V("b", False)
    await keys(s, "End", "Return")
    await expect(s, "bluetooth", feedback="stale")
    props["Trusted"] = V("b", True)
    assert not bt.calls["Set"]

    await choose()
    bt.delay_device = True
    await keys(s, "End", "Return")
    await asyncio.to_thread(until, lambda: bool(bt.held), message="held trust preflight")
    await expect(s, "bluetooth", feedback="applying")
    s.ses("close")
    await expect(s, "bluetooth", feedback="cancelled")
    bt.flush()
    await show_list(s)
    assert not bt.calls["Set"]

    await choose()
    bt.deny = "Set"
    await keys(s, "End", "Return")
    await calls(bt, "Set", 1)
    await expect(s, "bluetooth", feedback="denied")
    assert not bt.requested and props["Trusted"].value
    bt.deny = None

    await choose()
    bt.hold = "Set"
    await keys(s, "End", "Return")
    await calls(bt, "Set", 2)
    await expect(s, "bluetooth", feedback="applying")
    assert bt.held and bt.requested == [False]
    bt.flush()
    await expect(s, "bluetooth", feedback="success")

    bt.change(HEADSET, DEVICE, Connected=V("b", True))
    await expect(s, "bluetooth", connected=True)
    await choose(connected=True)
    shot(s, shots, "bluetooth-trust")
    bt.signal_first = False
    await keys(s, "End", "Return")
    await calls(bt, "Set", 3)
    await expect(s, "bluetooth", feedback="applying")
    assert bt.requested == [False, True]
    bt.change(HEADSET, DEVICE, Trusted=V("b", True))
    await expect(s, "bluetooth", feedback="success", connected=True, paired=1)
    assert bt.writes == ["Set", "Set"] and not bt.errors

    s.stop()
    await bt.close()
    print("Explicit BlueZ trust/revoke, cancellation, stale trust, denial and both reply orders OK")


async def exercise(s, shots):
    private_system_bus(s)
    audio.start(s)
    audio.add_devices(s)
    isolated(s)
    s.seat()
    s.swaymsg("seat seat0 cursor set 100 500")
    bt = await Details().start(s)
    s.start("--fixed-time", config=CONFIG)
    await calls(bt, "GetManagedObjects", 1)
    await expect(s, "bluetooth", status="ready", count=1, paired=1)
    await stale_confirmation(s, bt, shots)
    await preflight(s, bt)
    bt = await invalidate(s, bt)
    await confirmed(s, bt)
    await restrictions(s, bt)
    await routing(s, bt, shots)
    s.stop()
    await bt.close()


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, default=Path("target/release/ses"))
    parser.add_argument("--shots", type=Path)
    args = parser.parse_args()
    with Session(args.binary) as s:
        asyncio.run(exercise(s, args.shots))
    with Session(args.binary) as s:
        asyncio.run(trust_changes(s, args.shots))


if __name__ == "__main__":
    main()
