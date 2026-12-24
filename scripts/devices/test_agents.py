"""Private D-Bus agents and keyboard approval on a disposable headless seat.

All challenge inputs are generated at runtime. Keep them out of command lines,
failure reports, files and screenshots. This script takes no live bus options.
"""
import argparse
import asyncio
import json
from pathlib import Path
import secrets
import subprocess
from uuid import UUID, uuid4

from dbus_next import Message, MessageType, Variant as V
from dbus_next.constants import MessageFlag
from private_bus import Fixture, address, calls, expect, open_panel, private_system_bus
from test_radios import (
    ACTIVE, AP, APS, BASE, BT, DEVICE, HEADSET, MANAGER, NEW, NM, PHONE,
    BlueZ, NetworkManager, Session, activate, until,
)

LOGIN = "org.freedesktop.login1"
SESSION = LOGIN + ".Session"
LOGIND = "/org/freedesktop/login1"
FOREGROUND = LOGIND + "/session/test"
PROFILE = MANAGER + "/Settings/501"
SECURITY = "802-11-wireless-security"
AGENT = NM + ".SecretAgent"
NM_PATH = MANAGER + "/SecretAgent"
BT_AGENT = BT + ".Agent1"
ADD = "AddAndActivateConnection2"
REGISTER = "RegisterWithCapabilities"
CONFIG = BASE + """
[services]
networkAgent = true
bluetoothAgent = true
externalAgents = true
"""


class PrivateSession(Session):
    """Never dump child logs or statistics on an assertion failure."""

    def __exit__(self, exc, value, tb):
        super().__exit__(None, None, None)

    def wait(self, predicate, message):
        def check():
            state = self.ses("stats")
            return state if predicate(state) else None
        return until(check, message=message)

    def check_seat(self):
        display = self.env["WAYLAND_DISPLAY"]
        if (self.env["DBUS_SYSTEM_BUS_ADDRESS"] != address(self)
                or not (self.root / "test-system-bus").is_socket()
                or "WAYLAND_SOCKET" in self.env or Path(display).name != display
                or not display.startswith("wayland-") or not (self.root / display).is_socket()
                or self.sway.poll() is not None):
            raise RuntimeError("private session required")

    def key(self, *keys):
        self.check_seat()
        super().key(*keys)

    def enter(self, text):
        self.check_seat()
        # wtype's stdin mode keeps the throwaway input out of process lists.
        subprocess.run(["wtype", "-s", "70", "-d", "25", "-"], input=text.encode(),
                       cwd=self.root, env=self.env, stdout=subprocess.DEVNULL,
                       stderr=subprocess.DEVNULL, timeout=5, check=True)
        stats = self.ses("stats")
        if stats["services"]["approval"] is not True:
            raise AssertionError("prompt disappeared before explicit submission")
        if len(text) >= 8 and (text in json.dumps(stats) or text in self.config.read_text()
                              or any(text.encode() in log.read_bytes() for _, log in self.children)):
            raise AssertionError("editable content escaped the private prompt")
        self.key("Return")


class Login(Fixture):
    def __init__(self):
        super().__init__(LOGIN, LOGIND, {
            FOREGROUND: {SESSION: {"Active": V("b", True), "LockedHint": V("b", False)}}
        })

    def dispatch(self, msg):
        assert msg.path == LOGIND and msg.interface == LOGIN + ".Manager"
        assert msg.member == "GetSession" and msg.body == ["auto"]
        return Message.new_method_return(msg, "o", [FOREGROUND])


class NativeNetwork(NetworkManager):
    endpoint = None

    def dispatch(self, msg):
        if msg.interface == NM + ".AgentManager":
            assert msg.path == MANAGER + "/AgentManager"
            if msg.member == REGISTER:
                assert self.endpoint is None and msg.signature == "su" and msg.body[1] == 0
                self.endpoint = msg.sender, NM_PATH, AGENT
            else:
                assert msg.member == "Unregister" and msg.signature == ""
                assert self.endpoint[0] == msg.sender
                self.endpoint = None
            return Message.new_method_return(msg)
        if msg.member == ADD:
            assert self.endpoint and self.endpoint[0] == msg.sender
            self.profile = msg.body[0]
            assert self.profile["connection"]["type"].value == "802-11-wireless"
            assert UUID(self.profile["connection"]["uuid"].value).version == 4
            response = super().dispatch(msg)
            return Message.new_method_return(msg, "ooa{sv}", [PROFILE, response.body[1], {}])
        return super().dispatch(msg)


class NativeBlueZ(BlueZ):
    endpoint = None

    def dispatch(self, msg):
        if msg.interface == BT + ".AgentManager1":
            assert msg.path == "/org/bluez"
            if msg.member == "RegisterAgent":
                assert self.endpoint is None and msg.signature == "os" and msg.body[1] == "KeyboardDisplay"
                self.endpoint = msg.sender, msg.body[0], BT_AGENT
            else:
                assert msg.member == "UnregisterAgent" and msg.signature == "o"
                assert self.endpoint[:2] == (msg.sender, msg.body[0])
                self.endpoint = None
            return Message.new_method_return(msg)
        assert msg.member == "Pair" and self.endpoint and self.endpoint[0] == msg.sender
        return super().dispatch(msg)


def callback(sender, endpoint, member, signature="", body=None):
    destination, path, interface = endpoint
    message = Message(destination=destination, path=path, interface=interface, member=member,
                      signature=signature, body=body or [], flags=MessageFlag.NO_AUTOSTART)
    return asyncio.create_task(asyncio.wait_for(sender.bus.call(message), 8))


def request(nm, *, sender=None, profile=None, endpoint=None, flags=5, hints=None,
            path=PROFILE, setting=SECURITY):
    return callback(sender or nm, endpoint or nm.endpoint, "GetSecrets", "a{sa{sv}}osasu",
                    [profile or nm.profile, path, setting, hints or [], flags])


async def denied(task, name=None):
    result = await task
    if result.message_type != MessageType.ERROR or (name and result.error_name != name):
        raise AssertionError("expected a declined agent request")


async def accepted(task, signature=""):
    result = await task
    if result.message_type != MessageType.METHOD_RETURN or result.signature != signature:
        raise AssertionError("agent response had the wrong type")
    return result.body


async def approval(s, visible):
    await asyncio.to_thread(s.wait, lambda state: state["services"]["approval"] is visible,
                            "private approval visibility")


async def enter(s, task, kind):
    await approval(s, True)
    await asyncio.to_thread(s.key, "Return")
    if task.done():
        raise AssertionError("empty input accepted")
    number = kind == "u"
    text = str(secrets.randbelow(900000) + 100000) if number else secrets.token_hex(7)
    await asyncio.to_thread(s.enter, text)
    body = await accepted(task, kind)
    if kind == "a{sa{sv}}":
        if list(body[0]) != [SECURITY] or list(body[0][SECURITY]) != ["psk"]:
            raise AssertionError("unexpected reply fields")
        returned = body[0][SECURITY]["psk"].value
    else:
        returned = str(body[0])
    if not secrets.compare_digest(text, returned):
        raise AssertionError("approval reply mismatch")
    await approval(s, False)


async def wifi(s, nm, bt, login):
    # After the saved profile, the stronger open lookalike precedes NEW.
    await open_panel(s, "network")
    await expect(s, "network", count=3, saved=1)
    assert not nm.calls[REGISTER] and not bt.calls["RegisterAgent"]
    login.change(FOREGROUND, SESSION, Active=V("b", False))
    await activate(s, 4, confirm=True)
    await expect(s, "network", feedback="denied")
    assert not nm.calls[REGISTER] and not nm.calls[ADD]
    login.change(FOREGROUND, SESSION, Active=V("b", True))
    nm.hold = REGISTER
    await activate(s, 4, confirm=True)
    await calls(nm, REGISTER, 1)
    await activate(s)
    await calls(nm, "Unregister", 1)
    nm.flush()
    await expect(s, "network", feedback="cancelled")
    assert not nm.calls[ADD] and not nm.calls["DeactivateConnection"]
    await activate(s, 4, confirm=True)
    await calls(nm, ADD, 1)
    endpoint = nm.endpoint
    old_uuid = nm.profile["connection"]["uuid"].value
    await denied(request(nm, sender=bt))
    await denied(request(nm, endpoint=(endpoint[0], "/other", AGENT)))
    await denied(request(nm, endpoint=(endpoint[0], NM_PATH, AGENT + ".Other")))
    wrong = dict(nm.profile)
    wrong["connection"] = dict(wrong["connection"], uuid=V("s", str(uuid4())))
    await denied(request(nm, profile=wrong), AGENT + ".NoSecrets")
    wrong = dict(nm.profile)
    wrong["802-11-wireless"] = {"ssid": V("ay", NEW + b"-")}
    await denied(request(nm, profile=wrong), AGENT + ".NoSecrets")
    for kwargs in ({"flags": 0}, {"flags": 1}, {"hints": ["other"]}, {"setting": "vpn"}):
        await denied(request(nm, **kwargs), AGENT + ".NoSecrets")
    for method in ("DeleteSecrets", "SaveSecrets"):
        await denied(callback(nm, endpoint, method, "a{sa{sv}}o", [{}, PROFILE]))
    await approval(s, False)
    pending = request(nm)
    await approval(s, True)
    await denied(request(nm))
    await denied(callback(nm, endpoint, "CancelGetSecrets", "os", [PROFILE + "2", SECURITY]))
    await approval(s, True)
    await accepted(callback(nm, endpoint, "CancelGetSecrets", "os", [PROFILE, SECURITY]))
    await denied(pending, AGENT + ".AgentCanceled")
    await approval(s, False)
    await denied(request(nm, path=PROFILE + "2"))
    await enter(s, request(nm, flags=7, hints=["psk"]), "a{sa{sv}}")
    nm.change(nm.active, ACTIVE, State=V("u", 2))
    await expect(s, "network", feedback="success")
    await calls(nm, "Unregister", 2)
    await denied(request(nm, endpoint=endpoint))
    await activate(s, 4, confirm=True)
    await calls(nm, ADD, 2)
    assert old_uuid != nm.profile["connection"]["uuid"].value
    pending = request(nm)
    await approval(s, True)
    login.signal(FOREGROUND, SESSION, "Lock", "", [])
    await denied(pending, AGENT + ".UserCanceled")
    await calls(nm, "Unregister", 3)
    await calls(nm, "DeactivateConnection", 1)
    await approval(s, False)
    # An AP changing security while the agent is registering invalidates the
    # pending request even if its display label and object path do not change.
    nm.hold = REGISTER
    await activate(s, 4, confirm=True)
    await calls(nm, REGISTER, 4)
    nm.change(APS[3], AP, RsnFlags=V("u", 0x400))
    await calls(nm, "Unregister", 4)
    nm.flush()
    await expect(s, "network", feedback="stale")
    assert nm.calls[ADD] == 2
    # The daemon may wait for a user response before returning the activation
    # object. A normal property-read RPC deadline must not dismiss the prompt.
    nm.hold = ADD
    await activate(s, 4, confirm=True)
    await calls(nm, ADD, 3)
    assert nm.profile[SECURITY]["key-mgmt"].value == "sae"
    pending = request(nm)
    await approval(s, True)
    await asyncio.sleep(4.2)
    await enter(s, pending, "a{sa{sv}}")
    nm.flush()
    nm.change(nm.active, ACTIVE, State=V("u", 2))
    await expect(s, "network", feedback="success")
    await calls(nm, "Unregister", 5)
    assert not nm.calls["GetSecrets"] and not nm.calls["SaveSecrets"]
    print("Private Wi-Fi registration, identity, cancellation, PSK/SAE and lock revocation OK")


async def pairing(s, bt, nm):
    await open_panel(s, "bluetooth")
    await expect(s, "bluetooth", count=2)
    bt.hold = "RegisterAgent"
    await activate(s, 3, confirm=True)
    await calls(bt, "RegisterAgent", 1)
    peer = bt.remove(PHONE)
    await calls(bt, "UnregisterAgent", 1)
    bt.flush()
    await expect(s, "bluetooth", count=1, feedback="stale")
    bt.add(PHONE, peer)
    await expect(s, "bluetooth", count=2)
    assert not bt.calls["Pair"] and not bt.calls["CancelPairing"]
    bt.hold = "Pair"
    await activate(s, 3, confirm=True)
    await calls(bt, "Pair", 1)
    endpoint = bt.endpoint
    await denied(callback(nm, endpoint, "RequestPinCode", "o", [PHONE]))
    await denied(callback(bt, endpoint, "RequestPinCode", "o", [HEADSET]), BT + ".Error.Rejected")
    await denied(callback(bt, endpoint, "RequestConfirmation", "ou", [PHONE, 1000000]))
    await approval(s, False)
    await accepted(callback(bt, endpoint, "DisplayPinCode", "os",
                            [PHONE, str(secrets.randbelow(900000) + 100000)]))
    await approval(s, True)
    number = secrets.randbelow(1000000)
    for entered in (0, 1, 6):
        await accepted(callback(bt, endpoint, "DisplayPasskey", "ouq", [PHONE, number, entered]))
        await approval(s, True)
    await accepted(callback(bt, endpoint, "Cancel"))
    await approval(s, False)
    await enter(s, callback(bt, endpoint, "RequestPinCode", "o", [PHONE]), "s")
    await enter(s, callback(bt, endpoint, "RequestPasskey", "o", [PHONE]), "u")
    for member, signature, body in (
            ("RequestConfirmation", "ou", [PHONE, secrets.randbelow(1000000)]),
            ("RequestAuthorization", "o", [PHONE]),
            ("AuthorizeService", "os", [PHONE, str(uuid4())])):
        task = callback(bt, endpoint, member, signature, body)
        await approval(s, True)
        assert not task.done(), "authorization requires an explicit decision"
        await asyncio.to_thread(s.key, "Home", "Return")
        await accepted(task)
        await approval(s, False)
    bt.change(PHONE, DEVICE, Paired=V("b", True))
    bt.flush()
    await calls(bt, "UnregisterAgent", 2)
    await expect(s, "bluetooth", feedback="success")
    await denied(callback(bt, endpoint, "RequestPinCode", "o", [PHONE]))
    bt.change(PHONE, DEVICE, Paired=V("b", False))
    await asyncio.sleep(0.1)
    bt.hold = "Pair"
    await activate(s, 3, confirm=True)
    await calls(bt, "Pair", 2)
    pending = callback(bt, bt.endpoint, "RequestAuthorization", "o", [PHONE])
    await approval(s, True)
    await asyncio.to_thread(s.key, "Escape")
    await denied(pending, BT + ".Error.Rejected")
    await calls(bt, "UnregisterAgent", 3)
    bt.flush()
    await approval(s, False)
    await expect(s, "bluetooth", feedback="cancelled")
    # Removing the panel invalidates an in-flight challenge, including if the
    # same panel is immediately opened again.
    bt.hold = "Pair"
    await activate(s, 3, confirm=True)
    await calls(bt, "Pair", 3)
    pending = callback(bt, bt.endpoint, "RequestPinCode", "o", [PHONE])
    await approval(s, True)
    s.ses("close")
    await open_panel(s, "bluetooth")
    await denied(pending, BT + ".Error.Rejected")
    await calls(bt, "UnregisterAgent", 4)
    bt.flush()
    await approval(s, False)
    # Release is an acknowledgement that the daemon has already unregistered
    # this unique endpoint. There must be no second unregister request.
    bt.hold = "Pair"
    await activate(s, 3, confirm=True)
    await calls(bt, "Pair", 4)
    endpoint = bt.endpoint
    pending = callback(bt, endpoint, "RequestConfirmation", "ou", [PHONE, secrets.randbelow(1000000)])
    await approval(s, True)
    await accepted(callback(bt, endpoint, "Release"))
    bt.endpoint = None
    await denied(pending, BT + ".Error.Canceled")
    await approval(s, False)
    await expect(s, "bluetooth", feedback="cancelled")
    bt.flush()
    await denied(callback(bt, endpoint, "RequestPinCode", "o", [PHONE]))
    assert bt.calls["UnregisterAgent"] == 4
    # The old unique owner is still connected, so this verifies cleanup
    # through a name change rather than relying on a socket disconnection.
    bt.hold = "Pair"
    await activate(s, 3, confirm=True)
    await calls(bt, "Pair", 5)
    pending = callback(bt, bt.endpoint, "RequestPasskey", "o", [PHONE])
    await approval(s, True)
    await bt.bus.release_name(BT)
    await denied(pending, BT + ".Error.Rejected")
    await calls(bt, "UnregisterAgent", 5)
    bt.flush()
    await approval(s, False)
    await expect(s, "bluetooth", status="unavailable", count=0)
    assert not bt.calls["RequestDefaultAgent"] and not bt.calls["CancelPairing"] and not bt.calls["Disconnect"]
    print("Private BlueZ pairing, hotplug, display, decisions, rejection, release and owner loss OK")


async def exercise(s):
    private_system_bus(s)
    s.check_seat()
    s.seat()
    s.swaymsg("seat seat0 cursor set 100 500")
    login = await Login().start(s)
    nm = await NativeNetwork().start(s)
    bt = await NativeBlueZ().start(s)
    s.start("--fixed-time", config=CONFIG)
    await calls(nm, "GetManagedObjects", 1)
    await calls(bt, "GetManagedObjects", 1)
    await wifi(s, nm, bt, login)
    await pairing(s, bt, nm)
    await asyncio.to_thread(s.stop)
    for fixture in (nm, bt, login):
        await fixture.close()


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, default=Path("target/release/ses"))
    with PrivateSession(parser.parse_args().binary) as session:
        asyncio.run(exercise(session))
