"""Pairing and profile connection on a private BlueZ bus and headless seat only."""
import argparse
import asyncio
from pathlib import Path

from dbus_next import Message, Variant as V
from PIL import Image
from private_bus import MARKER, calls, expect, open_panel, private_system_bus
from headless import until
from test_agents import (
    CONFIG, Login, NativeBlueZ, PrivateSession, accepted, approval, callback, denied,
)
from test_radios import ADAPTER, BT, DEVICE, HEADSET, PHONE, RADIO, BlueZ, activate


class Peer(NativeBlueZ):
    def __init__(self):
        super().__init__()
        self.connect_error = self.pair_error = None
        del self.objects[HEADSET]
        self.objects[RADIO][ADAPTER]["Address"] = V("s", "02:00:00:00:00:01")
        self.objects[PHONE][DEVICE].update(
            Alias=V("s", "蓝牙测试耳机"), Icon=V("s", "audio-headset"),
            Address=V("s", "02:00:00:00:00:02"), AddressType=V("s", "public"),
            Connected=V("b", True), ServicesResolved=V("b", False), Trusted=V("b", False))

    def dispatch(self, msg):
        if msg.interface == ADAPTER:
            return BlueZ.dispatch(self, msg)
        if msg.interface == DEVICE:
            assert msg.path == PHONE and msg.signature == ""
            assert self.discovery_owner is None
            if msg.member == "Pair" and self.pair_error:
                return Message.new_error(msg, BT + ".Error." + self.pair_error, MARKER)
            if msg.member == "Connect":
                assert self.objects[PHONE][DEVICE]["Paired"].value is True
                if self.connect_error:
                    return Message.new_error(msg, BT + ".Error." + self.connect_error, MARKER)
                return Message.new_method_return(msg)
            if msg.member == "Disconnect":
                self.change(PHONE, DEVICE, Connected=V("b", False), ServicesResolved=V("b", False))
                return Message.new_method_return(msg)
        return super().dispatch(msg)


async def approve(s, task):
    await approval(s, True)
    assert not task.done(), "no implicit acceptance"
    await asyncio.to_thread(s.key, "Home", "Return")
    await accepted(task)
    await approval(s, False)


async def authorize_service(s, peer):
    # A connection may need service authorization. It is not a new pairing.
    assert peer.endpoint
    await denied(callback(peer, peer.endpoint, "RequestPinCode", "o", [PHONE]), BT + ".Error.Rejected")
    await approval(s, False)
    await approve(s, callback(peer, peer.endpoint, "AuthorizeService", "os",
                              [PHONE, "0000110b-0000-1000-8000-00805f9b34fb"]))


async def exercise(s, shots):
    private_system_bus(s)
    s.check_seat()
    s.seat()
    s.swaymsg("seat seat0 cursor set 100 500")
    login = await Login().start(s)
    peer = await Peer().start(s)
    s.start("--fixed-time", config=CONFIG)
    await open_panel(s, "bluetooth")
    state = await expect(s, "bluetooth", powered=True, count=1, paired=0)
    assert not state["services"]["bluetooth"]["connected"], "a temporary ACL link is not pairing or profile readiness"

    # Select a discovery result while the scan is still in progress.
    await activate(s, 1)
    await calls(peer, "StartDiscovery", 1)
    await expect(s, "bluetooth", feedback="scanning")
    await activate(s, 1)
    await calls(peer, "StopDiscovery", 1, timeout=2)
    await expect(s, "bluetooth", feedback="cancelled")
    assert not peer.calls["Pair"]
    await asyncio.to_thread(s.wait, lambda st: st["outputs"][0]["panel"]["height"] > 150,
                            "explicit pairing choices")
    if shots:
        shots.mkdir(parents=True, exist_ok=True)
        await asyncio.to_thread(s.shot, shots / "unpaired-link.png")

    # Pair can announce a temporary low-level connection before authentication.
    peer.hold = "Pair"
    await asyncio.to_thread(s.key, "End", "Return")
    await calls(peer, "Pair", 1)
    await expect(s, "bluetooth", feedback="pairing", paired=0, connected=False)
    await approve(s, callback(peer, peer.endpoint, "RequestConfirmation", "ou", [PHONE, 416029]))
    await accepted(callback(peer, peer.endpoint, "DisplayPasskey", "ouq", [PHONE, 416029, 6]))
    await approval(s, True)
    peer.change(PHONE, DEVICE, Paired=V("b", True), ServicesResolved=V("b", True))
    await expect(s, "bluetooth", feedback="pairing", paired=1, connected=False)
    assert not peer.calls["Connect"], "wait for the Pair method reply as well as Paired"
    peer.flush()
    peer.hold = "Connect"
    await calls(peer, "Connect", 1)
    await expect(s, "bluetooth", feedback="connecting", connected=False)
    await authorize_service(s, peer)
    peer.change(PHONE, DEVICE, ServicesResolved=V("b", False))
    peer.flush()
    await asyncio.sleep(0.1)
    await expect(s, "bluetooth", feedback="connecting", connected=False)
    peer.change(PHONE, DEVICE, ServicesResolved=V("b", True))
    await expect(s, "bluetooth", feedback="success", connected=True, paired=1)
    await calls(peer, "UnregisterAgent", 1)
    print("Private temporary link, scan selection, user approval, Pair, Connect and service discovery OK")
    await activate(s, 2, confirm=True)
    await calls(peer, "Disconnect", 1)
    await expect(s, "bluetooth", feedback="success", connected=False, paired=1)

    # Pair alone may leave a live transport. It must not call Connect.
    peer.change(PHONE, DEVICE, Paired=V("b", False))
    await expect(s, "bluetooth", paired=0, connected=False)
    await activate(s, 2)
    await asyncio.to_thread(s.key, "End", "Up", "Return")
    await calls(peer, "Pair", 2)
    await expect(s, "bluetooth", feedback="pairing", paired=0)
    peer.change(PHONE, DEVICE, Paired=V("b", True), Connected=V("b", True), ServicesResolved=V("b", True))
    await calls(peer, "UnregisterAgent", 2)
    await expect(s, "bluetooth", feedback="success", paired=1, connected=False)
    assert peer.calls["Connect"] == 1

    # A failed profile connection cannot be overridden by the ACL flags.
    peer.connect_error = "Failed"
    await activate(s, 2, confirm=True)
    await calls(peer, "Connect", 2)
    await calls(peer, "UnregisterAgent", 3)
    await expect(s, "bluetooth", feedback="serviceConnectionFailed", paired=1, connected=False)
    assert peer.calls["Disconnect"] == 1
    s.ses("close")
    await expect(s, "bluetooth", status="ready", feedback="idle", count=1, paired=1, connected=False)
    await open_panel(s, "bluetooth")
    await expect(s, "bluetooth", status="ready", paired=1, connected=False)
    await activate(s, 2)
    if shots:
        await asyncio.to_thread(s.shot, shots / "retry-services.png")
    # BlueZ may report AlreadyConnected after pairing. It is only an
    # acknowledgement, never a substitute for actual link and service state.
    peer.hold = "Connect"
    peer.connect_error = "AlreadyConnected"
    peer.change(PHONE, DEVICE, ServicesResolved=V("b", False))
    await asyncio.to_thread(s.key, "End", "Return")
    await calls(peer, "Connect", 3)
    await authorize_service(s, peer)
    peer.flush()
    await expect(s, "bluetooth", feedback="connecting", connected=False)
    peer.change(PHONE, DEVICE, ServicesResolved=V("b", True))
    await expect(s, "bluetooth", feedback="success", paired=1, connected=True)
    await calls(peer, "UnregisterAgent", 4)
    peer.connect_error = None
    print("Pair-only choice, separate disconnect, failed attempt, retry and AlreadyConnected OK")

    peer.change(PHONE, DEVICE, Paired=V("b", False), Connected=V("b", False), ServicesResolved=V("b", False))
    await expect(s, "bluetooth", paired=0, connected=False)
    peer.deny = "Pair"
    await activate(s, 2, confirm=True)
    await calls(peer, "Pair", 3)
    await calls(peer, "UnregisterAgent", 5)
    await expect(s, "bluetooth", feedback="denied", paired=0, connected=False)
    peer.deny = None
    peer.hold = "Pair"
    await activate(s, 2, confirm=True)
    await calls(peer, "Pair", 4)
    # The object path and the displayed name stay the same. The peer does not.
    peer.change(PHONE, DEVICE, Paired=V("b", True), Address=V("s", "02:00:00:00:00:03"))
    await expect(s, "bluetooth", feedback="stale", paired=1, connected=False)
    await calls(peer, "UnregisterAgent", 6)
    peer.flush()
    peer.change(PHONE, DEVICE, Paired=V("b", False))
    await expect(s, "bluetooth", paired=0, connected=False)
    peer.hold = "Pair"
    await activate(s, 2, confirm=True)
    await calls(peer, "Pair", 5)
    s.ses("close")
    await calls(peer, "UnregisterAgent", 7)
    peer.change(PHONE, DEVICE, Paired=V("b", True))
    peer.flush()
    await open_panel(s, "bluetooth")
    await expect(s, "bluetooth", paired=1, connected=False)
    # A reused path can precede its signal. Change the object only in the
    # GetAll reply, without informing SES before the handoff.
    peer.change(PHONE, DEVICE, Paired=V("b", False))
    await expect(s, "bluetooth", paired=0)
    peer.hold = "Pair"
    await activate(s, 2, confirm=True)
    await calls(peer, "Pair", 6)
    peer.change(PHONE, DEVICE, Paired=V("b", True))
    await expect(s, "bluetooth", feedback="pairing", paired=1)
    peer.objects[PHONE][DEVICE]["Address"] = V("s", "02:00:00:00:00:04")
    peer.flush()
    await calls(peer, "UnregisterAgent", 8)
    await expect(s, "bluetooth", feedback="stale", paired=1, connected=False)
    peer.change(PHONE, DEVICE, Paired=V("b", False), Address=V("s", "02:00:00:00:00:04"))
    await expect(s, "bluetooth", paired=0)
    for n, (error, label) in enumerate((("AuthenticationFailed", "pairingFailed"),
                                        ("AuthenticationRejected", "pairingRejected")), start=7):
        peer.pair_error = error
        await activate(s, 2, confirm=True)
        await calls(peer, "Pair", n)
        await calls(peer, "UnregisterAgent", n + 2)
        await expect(s, "bluetooth", feedback=label, paired=0, connected=False)
    peer.pair_error = None

    # Pair returns before Paired. Close the panel during the fresh read,
    # then deliver the delayed read. Neither event may start Connect.
    await activate(s, 2, confirm=True)
    await calls(peer, "Pair", 9)
    await expect(s, "bluetooth", feedback="pairing", paired=0)
    assert peer.calls["Connect"] == 3
    peer.hold = "GetAll"
    before = peer.calls["GetAll"]
    peer.change(PHONE, DEVICE, Paired=V("b", True))
    await calls(peer, "GetAll", before + 1)
    s.ses("close")
    await calls(peer, "UnregisterAgent", 11)
    peer.flush()
    await open_panel(s, "bluetooth")
    await expect(s, "bluetooth", paired=1, connected=False)
    # An out-of-order success reply cannot stand in for an outstanding
    # confirmation. Never continue to Connect in this case.
    peer.change(PHONE, DEVICE, Paired=V("b", False))
    await expect(s, "bluetooth", paired=0)
    peer.hold = "Pair"
    await activate(s, 2, confirm=True)
    await calls(peer, "Pair", 10)
    pending = callback(peer, peer.endpoint, "RequestConfirmation", "ou", [PHONE, 416029])
    await approval(s, True)
    peer.change(PHONE, DEVICE, Paired=V("b", True))
    peer.flush()
    await denied(pending)
    await calls(peer, "UnregisterAgent", 12)
    await expect(s, "bluetooth", feedback="cancelled", paired=1, connected=False)
    assert peer.calls["Connect"] == 3 and peer.calls["Disconnect"] == 1
    assert peer.calls["RegisterAgent"] == peer.calls["UnregisterAgent"] == 12

    # The link can be usable long before BlueZ finishes discovery. Stop
    # blocking the panel after the grace period but never claim readiness
    # without ServicesResolved. A late signal needs no second write.
    await activate(s, 2, confirm=True)
    await calls(peer, "Connect", 4)
    peer.change(PHONE, DEVICE, Connected=V("b", True), ServicesResolved=V("b", False))
    await expect(s, "bluetooth", feedback="connecting", paired=1, connected=False)
    await calls(peer, "UnregisterAgent", 13, timeout=9)
    await expect(s, "bluetooth", feedback="idle", paired=1, connected=False)
    peer.change(PHONE, DEVICE, ServicesResolved=V("b", True))
    await expect(s, "bluetooth", feedback="idle", paired=1, connected=True)
    assert peer.calls["Connect"] == 4 and peer.calls["Disconnect"] == 1
    assert peer.calls["RegisterAgent"] == peer.calls["UnregisterAgent"] == 13
    assert not peer.calls["CancelPairing"] and not peer.calls["RemoveDevice"]
    assert not peer.calls["Set"] and not peer.calls["RequestDefaultAgent"]
    await asyncio.to_thread(s.stop)
    await peer.close()
    await login.close()
    print("Denied, changed peer and panel closure prevent follow-up and release the agent OK")


async def pointer_on_niri(s):
    """Use the private Sway pointer to drive a nested niri and a new, unlinked peer."""
    private_system_bus(s)
    s.check_seat()
    s.seat()
    s.nest_niri()
    s.check_seat()
    login = await Login().start(s)
    peer = Peer()
    peer.objects[PHONE][DEVICE]["Connected"] = V("b", False)
    await peer.start(s)
    s.start("--fixed-time", config=CONFIG + '\n[theme]\nhover="#161616"\n')
    await asyncio.to_thread(s.ses, "open", "bluetooth", "--output", "winit")

    async def click(y, *, end=False, minimum=0):
        def mapped(st):
            panel = st["outputs"][0]["panel"]
            return (st["keyboardFocus"] and st["panelOutput"] == "winit" and
                    st["panel"] == "bluetooth" and panel and panel["height"] > max(minimum, y))
        st = await asyncio.to_thread(s.wait, mapped, "private niri Bluetooth target")
        rect = st["outputs"][0]["panel"]
        s.check_seat()
        right = rect["x"] + rect["width"]
        x = right - 26 if end else rect["x"] + 110
        top = rect["y"] + y
        # A submitted resize can still be waiting for the nested compositor.
        # Observe hover in the empty margin before sending a single press.
        probe = f"{right - 5},{top - 14} 1x1"
        frame = s.root / "hover.png"

        def hovered():
            s.swaymsg(f"seat seat0 cursor set {x - 1} {top}")
            s.swaymsg(f"seat seat0 cursor set {x} {top}")
            s.run("grim", "-g", probe, str(frame))
            with Image.open(frame) as image:
                return image.getpixel((0, 0))[:3] == (22, 22, 22)

        await asyncio.to_thread(until, hovered, timeout=3, message=f"niri hover at {y}")
        await asyncio.to_thread(s.click, x, top)

    await expect(s, "bluetooth", status="ready", paired=0, connected=False, count=1)
    await click(24, end=True)
    await calls(peer, "StartDiscovery", 1)
    await expect(s, "bluetooth", feedback="scanning")
    await click(67)
    await calls(peer, "StopDiscovery", 1, timeout=2)
    # The mock sees StopDiscovery before SES can accept the next command.
    # Wait for the cancellation to reach the panel, not just the mock.
    await expect(s, "bluetooth", feedback="cancelled")
    peer.hold = "Pair"
    await click(155)
    await calls(peer, "Pair", 1)
    task = callback(peer, peer.endpoint, "RequestConfirmation", "ou", [PHONE, 416029])
    await approval(s, True)
    assert not task.done() and not peer.calls["Connect"]
    await click(146, minimum=200)
    await accepted(task)
    await approval(s, False)
    peer.flush()
    await expect(s, "bluetooth", feedback="pairing", paired=0, connected=False)
    assert not peer.calls["Connect"]
    peer.change(PHONE, DEVICE, Paired=V("b", True))
    await calls(peer, "Connect", 1)
    await expect(s, "bluetooth", feedback="connecting", paired=1, connected=False)
    peer.change(PHONE, DEVICE, Connected=V("b", True), ServicesResolved=V("b", True))
    await expect(s, "bluetooth", feedback="success", paired=1, connected=True)
    await calls(peer, "UnregisterAgent", 1)
    assert not peer.calls["Set"] and not peer.calls["RequestDefaultAgent"]
    await asyncio.to_thread(s.stop)
    await peer.close()
    await login.close()
    print("Nested niri pointer scan, peer selection, confirmation and delayed paired state OK")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, default=Path("target/debug/ses"))
    parser.add_argument("--shots", type=Path)
    args = parser.parse_args()
    with PrivateSession(args.binary) as session:
        asyncio.run(exercise(session, args.shots))
    with PrivateSession(args.binary) as session:
        asyncio.run(pointer_on_niri(session))
