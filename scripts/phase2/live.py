"""Read real system services on a disposable display. Never drive login input.

Opt in explicitly. Only counters and non-identifying values leave the process.
Battery and brightness are the only panels eligible for public capture.
"""
import argparse
import asyncio
import json
import os
from pathlib import Path
import re
import subprocess
import sys

from dbus_next import Message, MessageType
from dbus_next.constants import MessageFlag
from dbus_next.aio import MessageBus

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from headless import Session, until

POWER = "org.freedesktop.UPower"
NM = "org.freedesktop.NetworkManager"
SERVICES = ("battery", "brightness", "network", "bluetooth", "audio")


def host_addresses():
    # Only the local system daemon and the inherited user's local Pulse socket.
    system = Path("/run/dbus/system_bus_socket")
    pulse = Path(os.environ["XDG_RUNTIME_DIR"]) / "pulse/native"
    if not system.is_socket() or not pulse.is_socket():
        raise RuntimeError("live checks require local system D-Bus and pulse/native")
    return dict(DBUS_SYSTEM_BUS_ADDRESS=f"unix:path={system}", PULSE_SERVER=f"unix:{pulse}")


def attach_readers(s):
    if s.root != Path(s.tempdir.name) or s.env["XDG_RUNTIME_DIR"] != str(s.root):
        raise RuntimeError("real services are allowed only on a disposable display here")
    if not (s.root / s.env["WAYLAND_DISPLAY"]).is_socket():
        raise RuntimeError("no private compositor")
    s.env.update(host_addresses())


async def get(bus, name, path, interface, field):
    response = await asyncio.wait_for(bus.call(Message(
        destination=name, path=path, interface="org.freedesktop.DBus.Properties",
        member="Get", signature="ss", body=[interface, field])), timeout=4)
    if response.message_type != MessageType.METHOD_RETURN:
        raise RuntimeError("property unavailable for independent check")
    return response.body[0].value


def pulse_level(name):
    # No unbounded command or arbitrary argument is accepted by this reader.
    if name not in ("sink", "source"):
        raise ValueError("invalid pulse endpoint")
    args = ["pactl", "--server", host_addresses()["PULSE_SERVER"]]
    values = []
    for key in ("volume", "mute"):
        data = subprocess.check_output(
            [*args, f"get-{name}-{key}", f"@DEFAULT_{name.upper()}@"],
            env={**os.environ, "LC_ALL": "C"}, text=True, timeout=4, stderr=subprocess.DEVNULL)
        if key == "volume":
            values.append(max(int(n) for n in re.findall(r"(\d+)%", data)))
        else:
            values.append(data.strip().endswith("yes"))
    return values


async def references():
    bus = await MessageBus(bus_address=host_addresses()["DBUS_SYSTEM_BUS_ADDRESS"]).connect()
    try:
        dev = "/org/freedesktop/UPower/devices/DisplayDevice"
        battery = lambda key: get(bus, POWER, dev, POWER + ".Device", key)
        nm = lambda key: get(bus, NM, "/org/freedesktop/NetworkManager", NM, key)
        result = await asyncio.wait_for(bus.call(Message(destination="org.bluez", path="/",
            interface="org.freedesktop.DBus.ObjectManager", member="GetManagedObjects")), timeout=5)
        if result.message_type != MessageType.METHOD_RETURN:
            raise RuntimeError("cannot inspect adapter power state")
        powered = any(v["org.bluez.Adapter1"]["Powered"].value for v in result.body[0].values()
                      if "org.bluez.Adapter1" in v)
        light, = Path("/sys/class/backlight").iterdir()
        get_value = lambda filename: int((light / filename).read_text())
        volume, muted = pulse_level("sink")
        mic, silenced = pulse_level("source")
        return {
            "battery": {"percent": int(await battery("Percentage") + 0.5),
                        "ac": not await get(bus, POWER, "/org/freedesktop/UPower", POWER, "OnBattery"),
                        "charging": await battery("State") == 1},
            "brightness": {"current": get_value("brightness"), "actual": get_value("actual_brightness"),
                           "maximum": get_value("max_brightness")},
            "audio": {"volume": volume, "muted": muted, "micOn": not silenced, "micVolume": mic},
            "network": {"online": await nm("State") == 70,
                        "powered": await nm("WirelessEnabled") and await nm("WirelessHardwareEnabled")},
            "bluetooth": {"powered": powered},
        }
    finally:
        bus.disconnect()
        await bus.wait_for_disconnect()


async def extra_services(s):
    """Check non-identifying, read-only values. Never start a missing daemon."""
    bus = await MessageBus(bus_address=host_addresses()["DBUS_SYSTEM_BUS_ADDRESS"]).connect()

    async def read(name, path, interface, member, signature, body):
        reply = await asyncio.wait_for(bus.call(Message(
            destination=name, path=path, interface=interface, member=member, signature=signature,
            body=body, flags=MessageFlag.NO_AUTOSTART)), timeout=4)
        if reply.message_type == MessageType.METHOD_RETURN:
            return reply.body[0]
        return None

    async def prop(name, path, interface, key):
        value = await read(name, path, "org.freedesktop.DBus.Properties", "Get", "ss", [interface, key])
        return None if value is None else value.value

    observations = {}
    try:
        name = "org.freedesktop.login1"
        path = await read(name, "/org/freedesktop/login1", name + ".Manager",
                          "GetSession", "s", ["auto"])
        if path:
            active = await prop(name, path, name + ".Session", "Active")
            locked = await prop(name, path, name + ".Session", "LockedHint")
            if active is not None and locked is not None:
                value = s.ses("get", "session")
                assert value["mode"] == "readOnly" and value["active"] == (active and not locked)
                observations["session"] = {"active": value["active"]}
        for name in ("org.freedesktop.UPower.PowerProfiles", "net.hadess.PowerProfiles"):
            path = "/" + name.replace(".", "/")
            profile = await prop(name, path, name, "ActiveProfile")
            if profile in ("balanced", "power-saver", "performance"):
                value = s.ses("get", "power-profiles")
                assert value["mode"] == "readOnly" and value["active"] == profile
                observations["power-profiles"] = {"active": profile, "count": value["count"]}
                break
    finally:
        bus.disconnect()
    return observations


def ready(st):
    return all(st["services"][name]["status"] == "ready" for name in SERVICES)


def verify(s):
    expected = asyncio.run(references())

    def equal(st):
        return ready(st) and all(st["services"][name][k] == v for name, fields in expected.items()
                                 for k, v in fields.items())
    st = s.wait(equal, "all private SES observations match independent hardware readers")
    services = st["services"]
    assert services["mode"] == "readOnly" and not services["brightness"]["writable"]
    assert services["subscriptions"] == 5 and services["connections"] == 1
    return {name: {key: services[name][key] for key in fields} for name, fields in expected.items()}


def shot(s, folder, module, scale):
    if not folder:
        return
    if module not in ("bar", "battery", "brightness"):
        raise RuntimeError("never capture personal names")
    status = s.ses("stats")
    assert status["panel"] == (None if module == "bar" else module)
    assert not status["niriListening"] and status["services"]["mode"] == "readOnly"
    folder.mkdir(parents=True, exist_ok=True)
    s.shot(folder / f"x280-{module}-{scale}.png")


def exercise(s, shots):
    s.seat()
    s.swaymsg("seat seat0 cursor set 100 600")
    attach_readers(s)
    s.start("--read-only", config=Path("examples/full.toml").read_text())
    result = verify(s)
    shot(s, shots, "bar", 120)
    for name in ("battery", "brightness", "audio", "network", "bluetooth", "control-center"):
        s.ses("open", name)
        st = s.wait(lambda st: st["keyboardFocus"] and st["outputs"][0]["panel"]
                    and st["panel"] == name, f"read-only {name} panel")
        output = st["outputs"][0]
        rect = output["panel"]
        assert rect["y"] == output["bar"]["height"] == 26
        assert rect["x"] >= 0 and rect["x"] + rect["width"] <= output["width"]
        assert 0 < rect["height"] <= output["height"] - 26
        if name in ("battery", "brightness"):
            shot(s, shots, name, 120)
        s.ses("close")
        s.wait(lambda st: st["outputs"][0]["surfaces"] == 1 and not st["keyboardFocus"], "focus release")
    s.ses("open", "battery")
    for scale in (1.25, 1.5, 2, 1):
        units = round(scale*120)
        s.swaymsg(f"output HEADLESS-1 scale {scale}")
        st = s.wait(lambda st: st["keyboardFocus"] and st["outputs"][0]["panel"]
                    and st["outputs"][0]["panel"]["scale120"] == units, "read-only scale")
        assert st["outputs"][0]["panel"]["y"] == 26
        if units != 120:
            shot(s, shots, "battery", units)
    s.ses("close")
    s.add_monitor()
    assert verify(s)
    s.unplug()
    assert verify(s)
    s.change("[bar]\nleft=[]\ncenter=[]\nright=[]")
    s.wait(lambda st: st["services"]["subscriptions"] == 0 and not any(st["timers"].values()),
           "live resources detach")
    until(lambda: len(list(Path(f"/proc/{s.daemon.pid}/task").iterdir())) == 1, message="one main thread")
    s.change("[services]\nreadOnly=false\n[modules]\npower-profiles=true")
    assert verify(s), "--read-only must survive configuration reload"
    result.update(asyncio.run(extra_services(s)))
    s.wait(lambda st: st["readers"] == 0 and st["services"]["subscriptions"] == 5,
           "extra read-only queries have detached")
    s.stop()
    print("Host observations agree, four scales, two outputs, CLI read-only override and cleanup OK")
    return result


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, default=Path("target/release/ses"))
    parser.add_argument("--host-read-only", action="store_true", required=True)
    parser.add_argument("--shots", type=Path)
    parser.add_argument("--out", type=Path)
    args = parser.parse_args()
    with Session(args.binary) as session:
        data = exercise(session, args.shots)
    if args.out:
        args.out.parent.mkdir(parents=True, exist_ok=True)
        args.out.write_text(json.dumps(data, indent=2) + "\n")


if __name__ == "__main__":
    main()
