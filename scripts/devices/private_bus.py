"""Minimal system-bus fixtures. Never reuse any inherited address."""
import asyncio
from collections import Counter
import json
from pathlib import Path
import sys

from dbus_next import Message, MessageType
from dbus_next.aio import MessageBus
from dbus_next.constants import MessageFlag, RequestNameReply

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from headless import until

OM = "org.freedesktop.DBus.ObjectManager"
PROPS = "org.freedesktop.DBus.Properties"
MARKER = "SES_FIXTURE_PRIVATE"


def address(s):
    if s.root != Path(s.tempdir.name) or s.env["XDG_RUNTIME_DIR"] != str(s.root):
        raise RuntimeError("a disposable headless Session is required")
    return f"unix:path={s.root}/test-system-bus"


def private_system_bus(s):
    where = address(s)
    config = s.root / "system-dbus.conf"
    config.write_text(f"""<busconfig>
  <type>system</type><listen>{where}</listen><auth>EXTERNAL</auth>
  <policy context="default">
    <allow user="*"/><allow own="*"/>
    <allow send_destination="*"/><allow receive_sender="*"/>
  </policy>
</busconfig>""")
    daemon = s.spawn("dbus-daemon", "--nofork", "--nopidfile", f"--config-file={config}")
    s.socket("test-system-bus", daemon)
    s.env["DBUS_SYSTEM_BUS_ADDRESS"] = where
    return daemon


class Fixture:
    """Respond on the wire, optionally delaying or rejecting selected calls."""
    def __init__(self, name, root, objects):
        self.name, self.root, self.objects = name, root, objects
        self.calls = Counter()
        self.writes = []
        self.held = []
        self.errors = []
        self.hold = self.deny = None

    async def start(self, s):
        where = address(s)
        if s.env["DBUS_SYSTEM_BUS_ADDRESS"] != where or not (s.root / "test-system-bus").is_socket():
            raise RuntimeError("start a private bus before creating a system fixture")
        self.bus = await MessageBus(bus_address=where).connect()
        self.bus.add_message_handler(self.receive)
        owner = await self.bus.request_name(self.name)
        if owner != RequestNameReply.PRIMARY_OWNER:
            raise RuntimeError("failed to acquire a synthetic system service")
        return self

    async def close(self):
        self.bus.disconnect()
        await self.bus.wait_for_disconnect()
        assert not self.errors, self.errors

    def signal(self, path, interface, member, signature, body):
        self.bus.send(Message.new_signal(path, interface, member, signature, body))

    def change(self, path, interface, invalid=(), **values):
        self.objects[path][interface].update(values)
        self.signal(path, PROPS, "PropertiesChanged", "sa{sv}as", [interface, values, list(invalid)])

    def add(self, path, interfaces):
        self.objects[path] = interfaces
        self.signal(self.root, OM, "InterfacesAdded", "oa{sa{sv}}", [path, interfaces])

    def remove(self, path):
        interfaces = self.objects.pop(path)
        self.signal(self.root, OM, "InterfacesRemoved", "oas", [path, list(interfaces)])
        return interfaces

    def flush(self):
        self.hold = None
        for response in self.held:
            self.bus.send(response)
        self.held.clear()

    def receive(self, msg):
        if msg.message_type != MessageType.METHOD_CALL:
            return None
        self.calls[msg.member] += 1
        try:
            assert msg.destination == self.bus.unique_name
            if msg.member == self.deny:
                return Message.new_error(msg, "org.freedesktop.DBus.Error.AccessDenied", MARKER)
            if (msg.interface, msg.member) == (OM, "GetManagedObjects"):
                assert msg.path == self.root
                response = Message.new_method_return(msg, "a{oa{sa{sv}}}", [self.objects])
            elif (msg.interface, msg.member) == (PROPS, "GetAll"):
                response = Message.new_method_return(msg, "a{sv}", [self.objects[msg.path][msg.body[0]]])
            elif (msg.interface, msg.member) == (PROPS, "Get"):
                props = self.objects[msg.path][msg.body[0]]
                response = Message.new_method_return(msg, "v", [props[msg.body[1]]])
            else:
                if msg.member not in ("GetSettings", "EnumerateDevices", "GetDisplayDevice"):
                    self.writes.append(msg.member)
                response = self.dispatch(msg)
            if msg.flags & MessageFlag.NO_REPLY_EXPECTED:
                return True
            if msg.member == self.hold:
                self.held.append(response)
                return True
            return response
        except Exception as error:
            self.errors.append((msg.interface, msg.member, repr(error)))
            return Message.new_error(msg, "org.freedesktop.DBus.Error.InvalidArgs", "fixture mismatch")


async def expect(s, module, **wanted):
    def matches(state):
        fields = state["services"][module]
        return all(fields[name] == value for name, value in wanted.items())

    state = await asyncio.to_thread(s.wait, matches, f"{module} {wanted}")
    assert MARKER not in json.dumps(state)
    return state


async def calls(fixture, method, expected, timeout=6):
    await asyncio.to_thread(until, lambda: fixture.calls[method] >= expected or fixture.errors,
                            timeout=timeout, message=f"{method} x {expected}")
    assert not fixture.errors, fixture.errors
    assert fixture.calls[method] == expected, method


async def open_panel(s, name):
    s.ses("open", name, "--output", "HEADLESS-1")
    await asyncio.to_thread(s.wait, lambda state: state["panel"] == name and state["keyboardFocus"]
                            and state["outputs"][0]["panel"], f"mapped {name}")
