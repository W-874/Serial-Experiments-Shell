"""Wi-Fi profile management against a synthetic owner on a private bus only.

Every address is synthetic. The fixture has no credentials. No screenshots,
external network, host services, activation or inherited desktop input.
"""

import argparse
import asyncio
import copy
import ipaddress
import json
from pathlib import Path
import sys

from dbus_next import Message, Variant as V
from private_bus import MARKER, address, calls, expect, open_panel, private_system_bus
from test_radios import (
    ACTIVE, AP, APS, BASE, CARD, DEV, MANAGER, NM, OLD, PROFILE, SAVED, WIFI,
    NetworkManager, Session, activate, until,
)

CONFIG = BASE + "\nbluetooth = false\n"
SSID = MARKER.encode()
LINK = MANAGER + "/ActiveConnection/21"
V4 = MANAGER + "/IP4Config/12"
V6 = MANAGER + "/IP6Config/12"
IP4 = NM + ".IP4Config"
IP6 = NM + ".IP6Config"
SECOND = MANAGER + "/Settings/7"
UUID = "00000000-0000-4000-8000-000000000006"
OTHER = "00000000-0000-4000-8000-000000000007"
WIRELESS = "802-11-wireless"
SECURITY = WIRELESS + "-security"
SYSTEM = NM + ".settings.modify.system"
OWN = NM + ".settings.modify.own"


def endpoint(text, prefix=None):
    item = {"address": V("s", text)}
    if prefix is not None:
        item["prefix"] = V("u", prefix)
    return item


def metadata():
    return {PROFILE: {"VersionId": V("t", 40), "Flags": V("u", 0), "Unsaved": V("b", False)}}


def profile():
    return {
        "connection": {
            "id": V("s", MARKER), "type": V("s", WIRELESS), "uuid": V("s", UUID),
            "autoconnect": V("b", True), "permissions": V("as", []),
            "autoconnect-priority": V("i", -27), "timestamp": V("t", 1 << 35),
        },
        WIRELESS: {"ssid": V("ay", SSID), "mode": V("s", "infrastructure")},
        SECURITY: {"key-mgmt": V("s", "wpa-psk"), "psk-flags": V("u", 1)},
        "ipv4": {
            "address-data": V("aa{sv}", [endpoint("192.0.2.120", 24)]),
            "addresses": V("aau", []), "dns": V("au", []), "method": V("s", "manual"),
            "route-data": V("aa{sv}", [{"dest": V("s", "198.51.100.0"), "prefix": V("u", 24)}]),
        },
        "ipv6": {
            "method": V("s", "auto"), "addresses": V("a(ayuay)", []),
            "routes": V("a(ayuayu)", []), "address-data": V("aa{sv}", []),
            "dns": V("aay", [ipaddress.ip_address("2001:db8::53").packed]),
        },
        "proxy": {},
    }


class Manager(NetworkManager):
    def __init__(self):
        super().__init__()
        self.permissions = {SYSTEM: "yes", OWN: "no"}
        self.saved = {SAVED: profile()}
        self.conflict = False
        self.objects[SAVED] = metadata()
        self.objects[CARD][WIFI]["AccessPoints"] = V("ao", [APS[0]])
        self.objects[MANAGER][NM]["ActiveConnections"] = V("ao", [OLD])
        self.objects[OLD][ACTIVE].update({
            "Connection": V("o", MANAGER + "/Settings/99"),
            "Uuid": V("s", "00000000-0000-4000-8000-000000000099"),
        })
        self.objects[V4] = {IP4: {
            "AddressData": V("aa{sv}", [
                endpoint("192.0.2.120", 24), endpoint("192.0.2.120", 24),
                endpoint("invalid", 24), endpoint("2001:db8::4", 24), endpoint("192.0.2.1", 45),
            ]),
            "Gateway": V("s", "192.0.2.1"),
            "NameserverData": V("aa{sv}", [endpoint("192.0.2.53"), endpoint("192.0.2.53")]),
        }}
        self.objects[V6] = {IP6: {
            "AddressData": V("aa{sv}", [endpoint("2001:db8::2", 64)]),
            "Gateway": V("s", "2001:db8::1"),
            "Nameservers": V("aay", [ipaddress.ip_address("2001:db8::53").packed, bytes(15)]),
        }}

    def check_permissions(self):
        self.signal(MANAGER, NM, "CheckPermissions", "", [])

    def revised(self):
        version = self.objects[SAVED][PROFILE]["VersionId"].value
        self.change(SAVED, PROFILE, VersionId=V("t", version + 1))
        self.signal(SAVED, PROFILE, "Updated", "", [])

    def associate(self):
        self.add(LINK, {ACTIVE: {
            "Connection": V("o", SAVED), "Uuid": V("s", UUID), "Type": V("s", WIRELESS),
            "State": V("u", 2), "Devices": V("ao", [CARD]),
            "Ip4Config": V("o", V4), "Ip6Config": V("o", V6),
        }})
        self.change(MANAGER, NM, ActiveConnections=V("ao", [OLD, LINK]))
        self.change(CARD, DEV, State=V("u", 100), ActiveConnection=V("o", LINK),
                    Ip4Config=V("o", V4), Ip6Config=V("o", V6))
        self.change(CARD, WIFI, ActiveAccessPoint=V("o", APS[0]))

    def disassociate(self):
        self.change(CARD, DEV, State=V("u", 30), ActiveConnection=V("o", "/"),
                    Ip4Config=V("o", "/"), Ip6Config=V("o", "/"))
        self.change(CARD, WIFI, ActiveAccessPoint=V("o", "/"))
        self.change(MANAGER, NM, ActiveConnections=V("ao", [OLD]))
        self.remove(LINK)

    def dispatch(self, msg):
        if (msg.interface, msg.member) == (NM, "GetPermissions"):
            assert msg.path == MANAGER and not msg.body
            return Message.new_method_return(msg, "a{ss}", [self.permissions])
        assert msg.interface == PROFILE and msg.path in (SAVED, SECOND)
        if msg.member == "GetSettings":
            assert not msg.body
            if msg.path not in self.saved:
                return Message.new_error(msg, "org.freedesktop.DBus.Error.UnknownObject", MARKER)
            return Message.new_method_return(msg, "a{sa{sv}}", [self.saved[msg.path]])
        assert msg.path == SAVED and SAVED in self.saved
        acl = self.saved[SAVED]["connection"]["permissions"].value
        assert self.permissions[OWN if len(acl) == 1 else SYSTEM] == "yes"
        if msg.member == "Update2":
            assert msg.signature == "a{sa{sv}}ua{sv}"
            document, flags, args = msg.body
            assert flags == 0x41
            assert args == {"version-id": self.objects[SAVED][PROFILE]["VersionId"]}
            expected = copy.deepcopy(self.saved[SAVED])
            entry = expected["connection"]
            entry["autoconnect"] = V("b", not entry["autoconnect"].value)
            assert document == expected, "a non-target property or wire type changed"
            if self.conflict:
                return Message.new_error(msg, NM + ".Settings.VersionIdMismatch", MARKER)
            self.saved[SAVED] = document
            self.revised()
            return Message.new_method_return(msg, "a{sv}", [{}])
        elif msg.member == "Delete":
            assert not msg.body and LINK not in self.objects
            assert self.objects[CARD][DEV]["ActiveConnection"].value == "/"
            self.change(CARD, DEV, AvailableConnections=V("ao", []))
            self.signal(SAVED, PROFILE, "Removed", "", [])
            self.remove(SAVED)
            del self.saved[SAVED]
        else:
            raise AssertionError("unexpected profile operation")
        return Message.new_method_return(msg)


async def state(s, **wanted):
    snapshot = await expect(s, "network", **wanted)
    text = json.dumps(snapshot)
    for private in (UUID, MARKER, "192.0.2.", "2001:db8:", SAVED):
        assert private not in text, "private profile data in diagnostics"


async def keys(s, *items):
    assert s.env.get("DBUS_SYSTEM_BUS_ADDRESS") == address(s)
    await asyncio.to_thread(s.key, *items)


async def toggle(s):
    await activate(s, 2)
    await keys(s, "Home", "Down", "Return")


async def forget(s, confirm=True):
    await activate(s, 2)
    await keys(s, "Home", "Down", "Down", "Return")
    if confirm:
        await keys(s, "End", "Return")
    else:
        await keys(s, "Escape", "Escape")


async def permissions(s, nm):
    await toggle(s)
    await state(s, feedback="success", autoConnect=0, saved=1, editable=1, removable=1)
    assert nm.calls["Update2"] == 1
    nm.permissions[SYSTEM] = "auth"  # Permission changed without a signal.
    await toggle(s)
    await state(s, feedback="denied", autoConnect=0, saved=1)
    assert nm.calls["Update2"] == 1
    nm.check_permissions()
    await state(s, editable=0, removable=0, saved=1)
    nm.permissions[OWN] = "yes"
    nm.saved[SAVED]["connection"]["permissions"] = V("as", ["user:fixture:"])
    nm.revised()
    await state(s, editable=1, removable=1)
    nm.conflict = True
    await toggle(s)
    await state(s, feedback="stale", autoConnect=0, saved=1)
    assert nm.calls["Update2"] == 2 and not nm.calls["Update"]
    nm.conflict = False
    nm.deny = "Update2"
    await toggle(s)
    await state(s, feedback="denied", autoConnect=0, saved=1)
    nm.deny = None
    print("Versioned whole-profile update, permission changes and write rejection OK")


async def restrictions(s, nm):
    nm.change(SAVED, PROFILE, Flags=V("u", 4), Unsaved=V("b", True))
    await state(s, saved=1, editable=0, removable=0)
    nm.change(SAVED, PROFILE, Flags=V("u", 0), Unsaved=V("b", False))
    await state(s, editable=1, removable=1)
    nm.change(SAVED, PROFILE, VersionId=V("t", 0))
    await state(s, saved=1, editable=0, removable=0)
    nm.revised()
    await state(s, editable=1, removable=1)
    nm.saved[SAVED]["connection"]["read-only"] = V("b", True)
    nm.revised()
    await state(s, editable=0, removable=0, saved=1)
    del nm.saved[SAVED]["connection"]["read-only"]
    nm.revised()
    await state(s, editable=1, removable=1)
    nm.saved[SAVED]["802-1x"] = {"eap": V("as", ["tls"])}
    nm.revised()
    await state(s, saved=1, editable=0, removable=0)
    del nm.saved[SAVED]["802-1x"]
    nm.revised()
    await state(s, editable=1, removable=1)
    nm.saved[SECOND] = copy.deepcopy(nm.saved[SAVED])
    nm.saved[SECOND]["connection"]["uuid"] = V("s", OTHER)
    nm.add(SECOND, metadata())
    nm.change(CARD, DEV, AvailableConnections=V("ao", [SAVED, SECOND]))
    # The row no longer exposes a misleading Connect action. Unlike an
    # identity change after selection (races below), the invalid target is
    # known before the click and must never be submitted to the adapter.
    await state(s, saved=1, editable=0, removable=0, unavailableRows=1)
    before = s.ses("stats")["services"]["network"]["feedback"]
    await activate(s, 2, confirm=True)
    await state(s, feedback=before, saved=1, unavailableRows=1)
    assert not nm.calls["ActivateConnection"]
    # A restricted second profile still makes the first name ambiguous.
    nm.saved[SECOND][WIRELESS]["ssid"] = V("ay", b"another-fixture")
    nm.saved[SECOND]["connection"]["read-only"] = V("b", True)
    before = nm.calls["GetSettings"]
    nm.signal(SECOND, PROFILE, "Updated", "", [])
    await calls(nm, "GetSettings", before + 2)
    await state(s, saved=1, editable=0, removable=0)
    # Two byte-distinct SSIDs can become indistinguishable after replacement.
    del nm.saved[SECOND]["connection"]["read-only"]
    nm.saved[SECOND]["connection"]["id"] = V("s", MARKER + "_second")
    for i, path in enumerate((SAVED, SECOND)):
        ssid = V("ay", SSID + bytes([255 - i]))
        nm.saved[path][WIRELESS]["ssid"] = ssid
        nm.change(APS[i], AP, Ssid=ssid)
    nm.change(CARD, WIFI, AccessPoints=V("ao", APS[:2]))
    nm.revised()
    await state(s, count=2, saved=2, editable=0, removable=0, unavailableRows=2)
    nm.saved[SAVED][WIRELESS]["ssid"] = V("ay", SSID)
    nm.change(APS[0], AP, Ssid=V("ay", SSID))
    nm.change(CARD, WIFI, AccessPoints=V("ao", [APS[0]]))
    nm.change(CARD, DEV, AvailableConnections=V("ao", [SAVED]))
    nm.remove(SECOND)
    del nm.saved[SECOND]
    await state(s, editable=1, removable=1)
    print("Volatile, read-only, unversioned and ambiguous profile guards OK")


async def races(s, nm):
    writes = nm.calls["Update2"]
    nm.hold = "GetManagedObjects"
    await toggle(s)
    await asyncio.to_thread(until, lambda: nm.held, message="held final preflight")
    await state(s, feedback="applying")
    await activate(s)
    await state(s, feedback="cancelled")
    nm.flush()
    await asyncio.sleep(0.12)
    assert nm.calls["Update2"] == writes
    nm.hold = "GetPermissions"
    await toggle(s)
    await asyncio.to_thread(until, lambda: nm.held, message="held permission check")
    await state(s, feedback="applying")
    s.ses("close")
    await state(s, saved=0, editable=0)
    nm.flush()
    await open_panel(s, "network")
    await state(s, editable=1, removable=1)
    assert nm.calls["Update2"] == writes
    version = nm.objects[SAVED][PROFILE]["VersionId"]
    nm.objects[SAVED][PROFILE]["VersionId"] = V("t", version.value + 1)
    await toggle(s)
    await state(s, feedback="stale", saved=1, editable=1)
    assert nm.calls["Update2"] == writes
    nm.saved[SAVED]["connection"]["uuid"] = V("s", OTHER)
    before = nm.calls["GetSettings"]
    await forget(s)
    await asyncio.to_thread(until, lambda: nm.calls["GetSettings"] >= before + 2,
                            message="refresh after identity conflict")
    await state(s, feedback="stale", saved=1)
    nm.saved[SAVED]["connection"]["uuid"] = V("s", UUID)
    before = nm.calls["GetSettings"]
    nm.revised()
    await asyncio.to_thread(until, lambda: nm.calls["GetSettings"] > before,
                            message="restored profile")
    await state(s, editable=1, removable=1, saved=1)
    assert not nm.calls["Delete"]
    await forget(s, confirm=False)
    assert not nm.calls["Delete"]
    # A newly active connection cannot be deleted even if preflight captured
    # an older, idle object set and the method reply has not been delivered.
    nm.hold = "GetManagedObjects"
    await forget(s)
    await asyncio.to_thread(until, lambda: nm.held, message="held removal preflight")
    await state(s, feedback="applying")
    nm.associate()
    await state(s, feedback="stale", connected=True, removable=0)
    nm.flush()
    await state(s, connected=True, addresses=2, gateways=2, dns=2, editable=1)
    assert not nm.calls["Delete"]
    print("Cancelled preflight, silent identity replacement and late activation guards OK")


async def details(s, nm):
    await toggle(s)
    await state(s, autoConnect=1, connected=True, editable=1, removable=0, feedback="success")
    nm.change(V4, IP4, NameserverData=V("aa{sv}", [
        endpoint("192.0.2.53"), endpoint("192.0.2.54"),
    ]))
    await state(s, addresses=2, gateways=2, dns=3)
    nm.objects[V6][IP6]["Gateway"] = V("s", "")
    nm.change(V6, IP6, invalid=["Gateway"])
    await state(s, addresses=2, gateways=1, dns=3)
    nm.hold = "GetAll"
    nm.change(V4, IP4, Gateway=V("s", "192.0.2.2"))
    await asyncio.to_thread(until, lambda: nm.held, message="held IP refresh")
    s.ses("close")
    await state(s, connected=True, addresses=0, gateways=0, dns=0, editable=0, removable=0)
    nm.flush()
    before = nm.calls["GetAll"]
    nm.change(V4, IP4, Gateway=V("s", "192.0.2.9"))
    await asyncio.sleep(0.12)
    assert before == nm.calls["GetAll"], "background IP read with a closed panel"
    await asyncio.to_thread(s.change, CONFIG + "\n[services]\nreadOnly = true\n")
    await open_panel(s, "network")
    await state(s, saved=1, editable=0, removable=0, addresses=2, gateways=1, dns=3)
    await activate(s, 2, confirm=True)
    assert not nm.calls["Delete"]
    s.ses("close")
    await asyncio.to_thread(s.change, CONFIG)
    await open_panel(s, "network")
    await state(s, connected=True, editable=1, removable=0)
    nm.disassociate()
    await state(s, connected=False, addresses=0, gateways=0, dns=0, removable=1)
    print("Wi-Fi-only IPv4/IPv6, DNS refresh, privacy and read-only mode OK")


async def exercise(s):
    private_system_bus(s)
    s.seat()
    s.swaymsg("seat seat0 cursor set 100 500")
    nm = await Manager().start(s)
    try:
        s.start("--fixed-time", config=CONFIG)
        await state(s, status="ready", count=0, connected=False, addresses=0)
        assert not nm.calls["GetSettings"] and not nm.calls["GetPermissions"]
        await open_panel(s, "network")
        await state(s, count=1, saved=1, autoConnect=1, editable=1, removable=1)
        await permissions(s, nm)
        await restrictions(s, nm)
        await races(s, nm)
        await details(s, nm)
        nm.deny = "Delete"
        await forget(s)
        await state(s, saved=1, removable=1, feedback="denied")
        nm.deny = None
        await forget(s)
        await state(s, saved=0, removable=0, editable=0, feedback="success")
        assert nm.calls["Delete"] == 2 and not nm.saved
        assert set(nm.writes) <= {"GetPermissions", "Update2", "Delete"}
        for forbidden in ("GetSecrets", "ClearSecrets", "RegisterAgent", "DeactivateConnection"):
            assert not nm.calls[forbidden], forbidden
        logfile = next(path for child, path in s.children if child is s.daemon)
        output = logfile.read_text(errors="replace")
        assert all(t not in output for t in (MARKER, UUID, SAVED, "192.0.2.", "2001:db8:"))
        print("Confirmed inactive delete, policy denial, IPC and log redaction OK")
    finally:
        await nm.close()


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, default=Path("target/debug/ses"))
    session = Session(parser.parse_args().binary)
    session.env.update(DBUS_SYSTEM_BUS_ADDRESS=address(session),
                       DBUS_SESSION_BUS_ADDRESS=f"unix:path={session.root}/unused-session",
                       PULSE_SERVER=f"unix:{session.root}/unused-pulse")
    with session as s:
        asyncio.run(exercise(s))


if __name__ == "__main__":
    main()
