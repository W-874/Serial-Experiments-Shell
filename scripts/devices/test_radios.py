"""Exercise the native radio adapters in Sway against two private D-Bus owners.

All paths, names and actions here are synthetic. No service activation, real
radio, secret agent, desktop input or inherited bus is required or permitted.
Run from the repository root after building SES and the test-seat example.
"""
import argparse
import asyncio
from pathlib import Path
import sys

from dbus_next import Message, Variant as V
from private_bus import MARKER, PROPS, Fixture, address, calls, expect, open_panel, private_system_bus

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from headless import Session, until


NM = "org.freedesktop.NetworkManager"
DEV = NM + ".Device"
WIFI = DEV + ".Wireless"
AP = NM + ".AccessPoint"
ACTIVE = NM + ".Connection.Active"
PROFILE = NM + ".Settings.Connection"
NM_ROOT = "/org/freedesktop"
MANAGER = NM_ROOT + "/NetworkManager"
CARD = MANAGER + "/Devices/12"
SAVED = MANAGER + "/Settings/6"
APS = [MANAGER + "/AccessPoint/" + str(i) for i in range(4)]
OLD = MANAGER + "/ActiveConnection/4"
BT = "org.bluez"
ADAPTER = BT + ".Adapter1"
DEVICE = BT + ".Device1"
BATTERY = BT + ".Battery1"
RADIO = "/org/bluez/hci7"
HEADSET = RADIO + "/test_headset"
PHONE = RADIO + "/test_phone"
NEW = "A_通信試験🚃_SES".encode()
BASE = """
[bar]
left = []
center = []
right = ["bluetooth", "network"]
[modules]
audio = false
microphone = false
brightness = false
media = false
battery = false
notifications = false
"""


def access_point(ssid, strength, secure=True):
    return {AP: {
        "Ssid": V("ay", ssid), "Strength": V("y", strength),
        "Flags": V("u", int(secure)), "WpaFlags": V("u", 0),
        "RsnFlags": V("u", 0x100 if secure else 0), "Mode": V("u", 2),
    }}


class NetworkManager(Fixture):
    def __init__(self):
        super().__init__(NM, NM_ROOT, {
            MANAGER: {NM: {"State": V("u", 70), "WirelessEnabled": V("b", True),
                           "WirelessHardwareEnabled": V("b", True)}},
            CARD: {
                DEV: {"DeviceType": V("u", 2), "State": V("u", 30), "ActiveConnection": V("o", "/"),
                      "AvailableConnections": V("ao", [SAVED])},
                WIFI: {"AccessPoints": V("ao", APS), "LastScan": V("x", 14),
                       "ActiveAccessPoint": V("o", "/")},
            },
            MANAGER + "/Devices/99": {DEV: {"DeviceType": V("u", 1), "State": V("u", 100)}},
            OLD: {ACTIVE: {"State": V("u", 2), "Type": V("s", "vpn"), "Vpn": V("b", True)}},
            APS[0]: access_point(MARKER.encode(), 70),
            APS[1]: access_point(MARKER.encode(), 30),
            APS[2]: access_point(MARKER.encode(), 91, False),  # open lookalike
            APS[3]: access_point(NEW, 65),
        })
        self.active = None
        self.reuse_old = False

    def dispatch(self, msg):
        key = msg.interface, msg.member
        if key == (PROFILE, "GetSettings"):
            assert msg.path == SAVED
            return Message.new_method_return(msg, "a{sa{sv}}", [{
                "connection": {"type": V("s", "802-11-wireless"), "autoconnect": V("b", True)},
                "802-11-wireless": {"ssid": V("ay", MARKER.encode())},
                "802-11-wireless-security": {"key-mgmt": V("s", "wpa-psk")},
            }])
        if key == (WIFI, "RequestScan"):
            assert msg.path == CARD and msg.signature == "a{sv}" and msg.body == [{}]
            return Message.new_method_return(msg)
        assert msg.path == MANAGER
        if key == (PROPS, "Set"):
            assert msg.body[:2] == [NM, "WirelessEnabled"]
            self.change(MANAGER, NM, WirelessEnabled=msg.body[2])
        elif key == (NM, "DeactivateConnection"):
            assert msg.body == [self.active] and self.active != OLD
            assert self.objects[self.active][ACTIVE]["State"].value == 1
            self.remove(self.active)
        elif key in ((NM, "ActivateConnection"), (NM, "AddAndActivateConnection2")):
            saved = msg.member == "ActivateConnection"
            if saved:
                assert msg.signature == "ooo" and msg.body == [SAVED, CARD, APS[0]]
            else:
                profile, device, ap, options = msg.body
                assert device == CARD and ap == APS[3]
                assert profile["802-11-wireless"]["ssid"].value == NEW
                assert profile["connection"]["autoconnect"].value is False
                sec = profile["802-11-wireless-security"]
                assert sec["psk-flags"].value == 2 and "psk" not in sec
                assert options["persist"].value == "volatile"
            if self.reuse_old:
                return Message.new_method_return(msg, "o", [OLD])
            self.active = MANAGER + f"/ActiveConnection/{100 + len(self.writes)}"
            props = {"State": V("u", 1), "Devices": V("ao", [CARD])}
            if saved:
                props["Connection"] = V("o", SAVED)
            else:
                props["Uuid"] = profile["connection"]["uuid"]
            self.add(self.active, {ACTIVE: props})
            if saved:
                return Message.new_method_return(msg, "o", [self.active])
            return Message.new_method_return(msg, "ooa{sv}", [SAVED + "_volatile", self.active, {}])
        else:
            raise AssertionError("unexpected NetworkManager operation")
        return Message.new_method_return(msg)


class BlueZ(Fixture):
    def __init__(self):
        super().__init__(BT, "/", {
            RADIO: {ADAPTER: {"Powered": V("b", True), "Discovering": V("b", True)}},
            HEADSET: {
                DEVICE: {"Adapter": V("o", RADIO), "Alias": V("s", "耳机 " + MARKER),
                         "Icon": V("s", "audio-headset"), "Connected": V("b", False),
                         "Paired": V("b", True), "Trusted": V("b", True),
                         "ServicesResolved": V("b", True)},
                BATTERY: {"Percentage": V("y", 79)},
            },
            PHONE: {DEVICE: {"Adapter": V("o", RADIO), "Alias": V("s", "携帯電話📱" + "長名称" * 12),
                             "Icon": V("s", "phone"), "Connected": V("b", False), "Paired": V("b", False)}},
        })
        self.discovery_owner = None

    def dispatch(self, msg):
        if (msg.interface, msg.member) == (PROPS, "Set"):
            assert msg.path == RADIO and msg.body[:2] == [ADAPTER, "Powered"]
            self.change(RADIO, ADAPTER, Powered=msg.body[2])
        elif msg.interface == ADAPTER:
            assert msg.path == RADIO
            if msg.member == "StartDiscovery":
                assert self.discovery_owner is None
                self.discovery_owner = msg.sender
            else:
                assert msg.member == "StopDiscovery" and self.discovery_owner == msg.sender
                self.discovery_owner = None
        elif msg.interface == DEVICE:
            if msg.member in ("Connect", "Disconnect"):
                assert msg.path == HEADSET
                if msg.member == "Disconnect":
                    self.change(HEADSET, DEVICE, Connected=V("b", False))
            else:
                assert msg.path == PHONE and msg.member in ("Pair", "CancelPairing")
        else:
            raise AssertionError("unexpected BlueZ operation")
        return Message.new_method_return(msg)


async def activate(s, index=0, *, confirm=False):
    # The first action is power (cancel when busy), then scan, then rows.
    # Use the actual keyboard path so no output coordinates are assumed.
    if s.env.get("DBUS_SYSTEM_BUS_ADDRESS") != address(s) or not (s.root / "test-system-bus").is_socket():
        raise RuntimeError("refusing to drive a session without its own radio bus")
    await asyncio.to_thread(s.key, "Home", *(["Down"] * index), "Return")
    if confirm:
        await asyncio.to_thread(s.key, "End", "Return")


def shot(s, directory, name):
    if directory:
        directory.mkdir(parents=True, exist_ok=True)
        s.shot(directory / f"fixture-{name}.png")


async def wired_only(s, nm, shots):
    # The built-in jack lacks carrier, Wi-Fi is absent, and a tunnel is up.
    wifi = nm.remove(CARD)
    nm.change(MANAGER + "/Devices/99", DEV, State=V("u", 30))
    nm.change(MANAGER, NM, WirelessEnabled=V("b", False), State=V("u", 0), Connectivity=V("u", 0))
    await expect(s, "network", available=False, primary="unknown", connectivity="unknown")
    nm.change(MANAGER, NM, State=V("u", 20), Connectivity=V("u", 1))
    await expect(s, "network", primary="offline", wired=False)
    usb, link = MANAGER + "/Devices/23", MANAGER + "/ActiveConnection/23"
    nm.add(link, {ACTIVE: {
        "Type": V("s", "802-3-ethernet"), "State": V("u", 2),
        "Devices": V("ao", [usb]), "Id": V("s", "USB Ethernet"),
        "Default": V("b", True),
    }})
    nm.add(usb, {
        DEV: {"DeviceType": V("u", 1), "State": V("u", 100), "ActiveConnection": V("o", link),
              "Interface": V("s", "enx23")},
        DEV + ".Wired": {"Carrier": V("b", True), "Speed": V("u", 1000)},
    })
    nm.change(MANAGER, NM, PrimaryConnection=V("o", link), State=V("u", 60), Connectivity=V("u", 2))
    await expect(s, "network", primary="ethernet", connectivity="portal", wired=True, online=False)
    await open_panel(s, "network")
    await activate(s)
    await asyncio.sleep(0.1)
    shot(s, shots, "usb-ethernet")
    assert not nm.writes and not nm.calls["GetSettings"]
    s.ses("close")
    nm.remove(usb)
    nm.remove(link)
    nm.add(CARD, wifi)
    nm.change(MANAGER + "/Devices/99", DEV, State=V("u", 100))
    nm.change(MANAGER, NM, PrimaryConnection=V("o", "/"), WirelessEnabled=V("b", True),
              State=V("u", 70), Connectivity=V("u", 4))
    await expect(s, "network", primary="ethernet", powered=True, available=True, online=True)
    print("USB Ethernet with no Wi-Fi, portal, offline and unknown network state OK")


async def networks(s, nm, shots):
    await open_panel(s, "network")
    await expect(s, "network", count=3, saved=1, connected=False)
    shot(s, shots, "network")
    assert not nm.writes
    # A signal, not a poll, refreshes the matching profile.
    nm.signal(SAVED, PROFILE, "Updated", "", [])
    await calls(nm, "GetSettings", 2)
    await expect(s, "network", saved=1)
    await activate(s, 4, confirm=True)  # NEW follows the stronger open network
    assert not nm.writes, "external authentication must be opt-in"
    s.ses("close")
    await open_panel(s, "network")
    await expect(s, "network", saved=1)
    nm.deny = "RequestScan"
    await activate(s, 1)
    await expect(s, "network", feedback="denied", connected=False)
    nm.deny = None
    nm.hold = "RequestScan"
    await activate(s, 1)
    await expect(s, "network", feedback="scanning")
    await expect(s, "network", feedback="timeout")
    nm.flush()
    await asyncio.sleep(0.1)
    await expect(s, "network", feedback="timeout")
    await activate(s, 1)
    await expect(s, "network", feedback="scanning")
    await activate(s)
    await expect(s, "network", feedback="cancelled")
    await activate(s, 1)
    await expect(s, "network", feedback="scanning")
    nm.change(CARD, WIFI, LastScan=V("x", 15))
    await expect(s, "network", feedback="success")
    # Hold an activating link, cancel and confirm the exact object sent
    # to DeactivateConnection. Never send Device.Disconnect.
    await activate(s, 2, confirm=True)
    await expect(s, "network", feedback="connecting", connected=False)
    await activate(s)
    await expect(s, "network", feedback="cancelled")
    await calls(nm, "DeactivateConnection", 1)
    nm.reuse_old = True
    nm.change(OLD, ACTIVE, State=V("u", 1), Devices=V("ao", [CARD]))
    await expect(s, "network", vpn=False)
    await activate(s, 2, confirm=True)
    await expect(s, "network", feedback="connecting")
    await activate(s)
    await expect(s, "network", feedback="cancelled")
    assert nm.calls["DeactivateConnection"] == 1, "must leave pre-existing sessions alone"
    nm.reuse_old = False
    nm.change(OLD, ACTIVE, State=V("u", 2))
    await activate(s, confirm=True)
    await expect(s, "network", powered=False, feedback="success")
    await activate(s, confirm=True)
    await expect(s, "network", powered=True, feedback="success", saved=1)
    await activate(s, 2, confirm=True)
    await expect(s, "network", feedback="connecting", connected=False)
    nm.change(CARD, DEV, State=V("u", 100), ActiveConnection=V("o", nm.active))
    nm.change(CARD, WIFI, ActiveAccessPoint=V("o", APS[0]))
    nm.change(nm.active, ACTIVE, State=V("u", 2))
    await expect(s, "network", connected=True, feedback="success")
    shot(s, shots, "network-connected")
    assert not nm.calls["GetSecrets"] and not nm.calls["Disconnect"]
    # A completed reply to the old provider cannot confirm the next one.
    nm.hold = "RequestScan"
    await activate(s, 1)
    await asyncio.to_thread(until, lambda: bool(nm.held), message="held old-owner scan")
    await nm.bus.release_name(NM)
    await expect(s, "network", status="unavailable", count=0, connected=False)
    replacement = await NetworkManager().start(s)
    await expect(s, "network", status="ready", powered=True, connected=False)
    nm.flush()
    nm.change(MANAGER, NM, WirelessEnabled=V("b", False))
    await asyncio.sleep(0.12)
    await expect(s, "network", powered=True, feedback="idle")
    await nm.close()
    print("NetworkManager saved profiles, scans, cancellation, timeout and stale owner replies OK")
    return replacement


async def bluetooth(s, bt, shots):
    await open_panel(s, "bluetooth")
    await expect(s, "bluetooth", count=2, connected=False)
    assert not bt.writes
    await activate(s, 3, confirm=True)
    assert not bt.writes, "never register or use a pairing agent by default"
    s.ses("close")
    await open_panel(s, "bluetooth")
    await activate(s, 1)
    await expect(s, "bluetooth", feedback="scanning")
    await activate(s)
    await calls(bt, "StopDiscovery", 1)
    await expect(s, "bluetooth", feedback="cancelled")
    await activate(s, 1)
    await calls(bt, "StartDiscovery", 2)
    s.ses("close")
    await calls(bt, "StopDiscovery", 2)
    await open_panel(s, "bluetooth")
    await activate(s, 1)
    await calls(bt, "StartDiscovery", 3)
    await calls(bt, "StopDiscovery", 3, timeout=16)
    await expect(s, "bluetooth", feedback="success")
    assert bt.discovery_owner is None
    # Property change comes after an acknowledged Connect, then before an
    # acknowledged Disconnect. Both directions must use confirmed state.
    await activate(s, 2, confirm=True)
    await expect(s, "bluetooth", feedback="connecting", connected=False)
    bt.change(HEADSET, DEVICE, Connected=V("b", True))
    await expect(s, "bluetooth", feedback="success", connected=True)
    shot(s, shots, "bluetooth-connected")
    before = bt.calls["GetAll"]
    bt.objects[HEADSET][BATTERY]["Percentage"] = V("y", 47)
    bt.change(HEADSET, BATTERY, invalid=["Percentage"])
    await calls(bt, "GetAll", before + 1)
    await activate(s, 2, confirm=True)
    await expect(s, "bluetooth", feedback="success", connected=False)
    bt.hold = "Connect"
    await activate(s, 2, confirm=True)
    await asyncio.to_thread(until, lambda: bool(bt.held), message="pending Connect")
    await activate(s)
    await expect(s, "bluetooth", feedback="cancelled", connected=False)
    assert bt.calls["Disconnect"] == 1 and not bt.calls["CancelPairing"]
    bt.flush()
    phone = bt.remove(PHONE)
    await expect(s, "bluetooth", count=1, feedback="cancelled")
    bt.add(PHONE, phone)
    await expect(s, "bluetooth", count=2)
    await activate(s, confirm=True)
    await expect(s, "bluetooth", powered=False)
    await activate(s, confirm=True)
    await expect(s, "bluetooth", powered=True)
    adapter = bt.remove(RADIO)
    await expect(s, "bluetooth", status="unsupported", powered=False, count=0)
    bt.add(RADIO, adapter)
    await expect(s, "bluetooth", status="ready", powered=True)
    print("BlueZ discovery lifetime, connection confirmation, hotplug and cancellation OK")


async def configuration(s, nm, bt):
    await asyncio.to_thread(s.change, BASE + "\n[services]\nexternalAgents = true")
    await open_panel(s, "network")
    await expect(s, "network", status="ready", saved=1)
    await activate(s, 4, confirm=True)
    await calls(nm, "AddAndActivateConnection2", 1)
    await expect(s, "network", feedback="connecting")
    nm.change(nm.active, ACTIVE, State=V("u", 4))
    await expect(s, "network", feedback="failed", connected=False)
    await open_panel(s, "bluetooth")
    await expect(s, "bluetooth", status="ready", count=2)
    await activate(s, 3, confirm=True)
    await calls(bt, "Pair", 1)
    await expect(s, "bluetooth", feedback="pairing")
    bt.change(PHONE, DEVICE, Paired=V("b", True))
    await expect(s, "bluetooth", feedback="success")
    assert not bt.calls["RegisterAgent"] and not nm.calls["GetSecrets"]
    await activate(s, 1)
    await calls(bt, "StartDiscovery", 4)
    await asyncio.to_thread(s.change, BASE + "\nbluetooth = false")
    await calls(bt, "StopDiscovery", 4)
    await expect(s, "bluetooth", status="disabled")
    await asyncio.to_thread(s.change, BASE + "\n[services]\nreadOnly = true")
    for fixture, module in ((nm, "network"), (bt, "bluetooth")):
        previous = fixture.writes.copy()
        await open_panel(s, module)
        await expect(s, module, status="ready", powered=True)
        await activate(s, 0, confirm=True)
        await activate(s, 1, confirm=True)
        await asyncio.sleep(0.1)
        assert previous == fixture.writes, f"read-only {module} issued a write"
    log = next(path for child, path in s.children if child is s.daemon)
    assert MARKER not in log.read_text(errors="replace")
    print("Volatile external-agent handoff, disable cleanup, read-only and redaction OK")


async def exercise(s, shots, mock):
    private_system_bus(s)
    s.seat()
    s.swaymsg("seat seat0 cursor set 100 500")
    if not mock:
        s.start("--fixed-time", config=BASE)
        for module in ("network", "bluetooth"):
            await expect(s, module, status="unavailable")
    nm = await NetworkManager().start(s)
    bt = await BlueZ().start(s)
    if mock:
        s.start("--mock", "--fixed-time", config=BASE)
        for module in ("network", "bluetooth"):
            await open_panel(s, module)
            await activate(s, 1)
            await activate(s)
        await asyncio.sleep(0.15)
        assert not nm.calls and not bt.calls
        print("Mock performed no reads or writes on the private radio services")
    else:
        # Require both synthetic owners to have received actual read requests
        # before allowing keyboard interaction with this test daemon.
        for fixture in (nm, bt):
            await calls(fixture, "GetManagedObjects", 1)
        await expect(s, "network", status="ready", online=True, wired=True, vpn=True)
        await expect(s, "bluetooth", status="ready", powered=True)
        await asyncio.to_thread(s.add_monitor)
        assert not nm.calls["GetSettings"], "bar queried detailed profile data"
        assert nm.calls["GetManagedObjects"] == bt.calls["GetManagedObjects"] == 1
        await asyncio.to_thread(s.unplug)
        await wired_only(s, nm, shots)
        nm = await networks(s, nm, shots)
        await bluetooth(s, bt, shots)
        await configuration(s, nm, bt)
    await nm.close()
    await bt.close()


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, default=Path("target/release/ses"))
    parser.add_argument("--shots", type=Path)
    args = parser.parse_args()
    for mock in (False, True):
        session = Session(args.binary)
        session.env.update(DBUS_SYSTEM_BUS_ADDRESS=address(session),
                           DBUS_SESSION_BUS_ADDRESS=f"unix:path={session.root}/unused-session",
                           PULSE_SERVER=f"unix:{session.root}/unused-pulse")
        with session as s:
            asyncio.run(exercise(s, args.shots, mock))


if __name__ == "__main__":
    main()
