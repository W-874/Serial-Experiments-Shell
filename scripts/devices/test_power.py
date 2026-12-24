"""UPower and logind contract checks. Never send a write to a host bus.

The process sees a private, empty or synthetic sysfs tree. Every brightness
write goes to an authenticated private logind owner.
"""
import argparse
import asyncio
from pathlib import Path

from dbus_next import Message, Variant as V
from PIL import Image
from private_bus import MARKER, Fixture, address, expect, open_panel, private_system_bus
from headless import Session, until

POWER = "org.freedesktop.UPower"
DEVICE = POWER + ".Device"
ROOT = "/org/freedesktop/UPower"
DISPLAY = ROOT + "/devices/DisplayDevice"
CELL = ROOT + "/devices/plug_in_slot"
EXTRA = ROOT + "/devices/second_supply"
LINE = ROOT + "/devices/ac"
MOUSE = ROOT + "/devices/peripheral"
LOGIN = "org.freedesktop.login1"
MANAGER = "/org/freedesktop/login1"
CONFIG = """
[bar]
left=[]
center=[]
right=["brightness","battery"]
[modules]
audio=false
microphone=false
network=false
bluetooth=false
media=false
"""


def cell(full, design, supply=True):
    return {DEVICE: {
        "Type": V("u", 2), "IsPresent": V("b", True), "PowerSupply": V("b", supply),
        "EnergyFull": V("d", full), "EnergyFullDesign": V("d", design),
        "Capacity": V("d", 0.0), "Serial": V("s", MARKER),
    }}


class Battery(Fixture):
    def __init__(self):
        super().__init__(POWER, ROOT, {
            ROOT: {POWER: {"OnBattery": V("b", False)}},
            DISPLAY: {DEVICE: {
                "Percentage": V("d", 65.6), "IsPresent": V("b", True),
                "State": V("u", 1), "TimeToFull": V("x", 1300),
                "TimeToEmpty": V("x", 0), "Capacity": V("d", 0.0),
            }},
            LINE: {DEVICE: {"Type": V("u", 1), "PowerSupply": V("b", True), "Online": V("b", True)}},
            MOUSE: cell(2, 3, False),
        })

    def dispatch(self, msg):
        assert msg.path == ROOT and msg.interface == POWER and not msg.body
        if msg.member == "EnumerateDevices":
            return Message.new_method_return(msg, "ao", [[p for p in self.objects if p not in (ROOT, DISPLAY)]])
        assert msg.member == "GetDisplayDevice"
        return Message.new_method_return(msg, "o", [DISPLAY])

    def insert(self, path, props):
        self.objects[path] = props
        self.signal(ROOT, POWER, "DeviceAdded", "o", [path])

    def unplug(self, path):
        self.objects.pop(path)
        self.signal(ROOT, POWER, "DeviceRemoved", "o", [path])


class Logind(Fixture):
    def __init__(self):
        super().__init__(LOGIN, MANAGER, {})
        self.levels = []

    def dispatch(self, msg):
        assert msg.path == MANAGER + "/session/auto"
        assert (msg.interface, msg.member, msg.signature) == (LOGIN + ".Session", "SetBrightness", "ssu")
        kind, device, level = msg.body
        assert kind == "backlight" and device and "/" not in device
        self.levels.append(level)
        return Message.new_method_return(msg)


def bar_color(s, expected, percent):
    """Observe centering and color before a panel selection overrides them."""
    shot = s.root / "battery.png"
    width = 50 if percent < 10 else 58 if percent < 100 else 66

    def visible():
        s.run("grim", "-o", "HEADLESS-1", "-t", "png", shot)
        with Image.open(shot) as image:
            area = image.crop((image.width - width, 0, image.width, 26)).convert("RGB")
            ink = area.getbbox()
            if not ink or abs(ink[0] - (width - ink[2])) > 2:
                return False
            # Thin glyphs can be antialiased on every pixel. Check the
            # strongest ink of the icon and the label separately on black.
            for box in [(0, 0, 23, 26), (26, 0, width, 26)]:
                actual = max((rgb for _, rgb in area.crop(box).getcolors(4096)), key=sum)
                opacity = max(actual) / max(expected)
                if not 0.65 <= opacity <= 1 or any(
                    abs(want * opacity - got) > 2 for want, got in zip(expected, actual)
                ):
                    return False
            return True

    until(visible, message=f"battery ink {expected} at {percent}% in {width}px")


async def test_battery(s, service, login, shots):
    await expect(s, "battery", status="unsupported", count=0, percent=None)
    service.insert(CELL, cell(15.6, 47.88))
    st = await expect(s, "battery", status="ready", ac=True, count=1, percent=66, charging=True,
                      health=33, seconds=1300)
    assert st["services"]["subscriptions"] == 2
    assert st["services"]["connections"] == 1
    accent, normal, danger = (125, 207, 255), (229, 229, 229), (247, 118, 142)
    await asyncio.to_thread(bar_color, s, accent, 66)
    service.change(DISPLAY, DEVICE, State=V("u", 4), Percentage=V("d", 100.))
    await expect(s, "battery", ac=True, charging=False, percent=100)
    await asyncio.to_thread(bar_color, s, accent, 100)
    service.change(LINE, DEVICE, Online=V("b", False))
    await expect(s, "battery", ac=False, percent=100)
    await asyncio.to_thread(bar_color, s, normal, 100)
    for n, expected in ((99, normal), (21, normal), (20, danger), (9, danger), (0, danger)):
        service.change(DISPLAY, DEVICE, State=V("u", 2), Percentage=V("d", float(n)))
        await expect(s, "battery", percent=n, ac=False)
        await asyncio.to_thread(bar_color, s, expected, n)
    service.change(DISPLAY, DEVICE, Percentage=V("d", 26.), WarningLevel=V("u", 3))
    await expect(s, "battery", ac=False, percent=26)
    await asyncio.to_thread(bar_color, s, danger, 26)
    service.change(LINE, DEVICE, Online=V("b", True))
    await expect(s, "battery", ac=True)
    await asyncio.to_thread(bar_color, s, accent, 26)
    service.change(DISPLAY, DEVICE, WarningLevel=V("u", 1))
    await open_panel(s, "battery")
    await asyncio.to_thread(s.key, "Home", "Return")
    service.insert(EXTRA, cell(12., 12.))
    await expect(s, "battery", count=2, health=46)
    service.change(LINE, DEVICE, Online=V("b", False))
    service.change(DISPLAY, DEVICE, State=V("u", 2), TimeToEmpty=V("x", 5770), Percentage=V("d", 43.))
    await expect(s, "battery", percent=43, charging=False, ac=False, seconds=5770)
    if shots:
        shots.mkdir(exist_ok=True, parents=True)
        s.shot(shots / "fixture-batteries.png")
    service.unplug(CELL)
    service.change(EXTRA, DEVICE, Capacity=V("d", 73.0))
    await expect(s, "battery", count=1, health=73)
    service.unplug(LINE)
    service.change(ROOT, POWER, OnBattery=V("b", True))
    service.change(DISPLAY, DEVICE, TimeToEmpty=V("x", 0))
    await expect(s, "battery", ac=False, seconds=None)
    service.unplug(EXTRA)
    await expect(s, "battery", count=0, status="unsupported", percent=None)
    service.insert(CELL, cell(30, 40))
    await expect(s, "battery", status="ready", count=1, health=75)
    # No update from the wrong unique owner. Sleep events are authenticated too.
    reads = service.calls["EnumerateDevices"]
    login.signal(DISPLAY, "org.freedesktop.DBus.Properties", "PropertiesChanged", "sa{sv}as",
                 [DEVICE, {"Percentage": V("d", 5.)}, []])
    service.signal(MANAGER, LOGIN + ".Manager", "PrepareForSleep", "b", [False])
    login.signal(MANAGER, LOGIN + ".Manager", "PrepareForSleep", "b", [True])
    await asyncio.sleep(0.25)
    assert service.calls["EnumerateDevices"] == reads
    # Miss a property change during sleep, then resynchronize from a full read.
    for percent in (91, 89, 87):
        service.objects[DISPLAY][DEVICE]["Percentage"] = V("d", float(percent))
        login.signal(MANAGER, LOGIN + ".Manager", "PrepareForSleep", "b", [False])
        await expect(s, "battery", percent=percent)
    service.deny = "GetAll"
    service.change(DISPLAY, DEVICE, Percentage=V("d", 12.))
    await expect(s, "battery", feedback="denied", status="error", percent=None)
    service.deny = None
    await expect(s, "battery", percent=12, status="ready")
    service.hold = "GetAll"
    service.change(DISPLAY, DEVICE, Percentage=V("d", 1.))
    await asyncio.to_thread(until, lambda: service.held, message="delayed old battery")
    await service.bus.release_name(POWER)
    await expect(s, "battery", status="unavailable", percent=None)
    replacement = await Battery().start(s)
    replacement.insert(CELL, cell(30., 40.))
    await expect(s, "battery", percent=66)
    service.flush()
    await asyncio.sleep(0.2)
    await expect(s, "battery", percent=66)
    assert not service.writes and not replacement.writes
    s.ses("close")
    await replacement.close()
    await expect(s, "battery", status="unavailable", percent=None)
    print("UPower hotplug, composite, health, permission, resume and owner replacement OK")


async def test_brightness(s, login, shots):
    st = await expect(s, "brightness", status="ready", percent=42, maximum=100)
    info = st["services"]["brightness"]
    assert s.env["DBUS_SYSTEM_BUS_ADDRESS"] == address(s)
    assert (s.root / "test-system-bus").is_socket()
    assert login.bus.connected and not login.writes
    await expect(s, "brightness", status="ready", writable=True)
    await login.bus.release_name(LOGIN)
    await expect(s, "brightness", status="ready", writable=False)
    await login.bus.request_name(LOGIN)
    await open_panel(s, "brightness")
    st = await expect(s, "brightness", status="ready", writable=True)
    panel = st["outputs"][0]["panel"]
    x, y = panel["x"] + 54, panel["y"] + 29
    login.deny = "SetBrightness"
    await asyncio.to_thread(s.click, x + 210, y)
    await expect(s, "brightness", feedback="denied", current=info["current"])
    if shots:
        s.shot(shots / "backlight-denied.png")
    login.deny = None
    login.hold = "SetBrightness"
    await asyncio.to_thread(s.click, x, y)
    await asyncio.to_thread(until, lambda: login.held, message="held private logind request")
    assert login.levels == [max(1, (info["maximum"] * 5 + 50) // 100)]
    for i in range(7):
        await asyncio.to_thread(s.click, x + 24 + i * 24, y)
    # Wait through the UI's 30 ms trailing-edge coalescing window. The
    # first acknowledgement must still be held when the final level arrives.
    await asyncio.sleep(0.15)
    assert len(login.held) == 1 and len(login.levels) == 1
    login.flush()
    await asyncio.to_thread(until, lambda: len(login.levels) >= 2, message="coalesced level")
    await expect(s, "brightness", feedback="success", current=info["current"])
    await asyncio.sleep(0.1)
    # Final press at logical x=168 on a 238-pixel track rounds to 71%.
    assert len(login.levels) == 2 and login.levels[-1] == max(1, (info["maximum"] * 71 + 50) // 100), login.levels
    await asyncio.to_thread(s.change, CONFIG + "\n[services]\nreadOnly = true")
    await open_panel(s, "brightness")
    await expect(s, "brightness", writable=False)
    await asyncio.to_thread(s.click, x + 12, y)
    await asyncio.to_thread(s.key, "Home", "Left")
    await asyncio.sleep(0.15)
    assert len(login.levels) == 2
    print("Private logind floor, single in-flight write, latest value, denial and read-only OK")


async def exercise(s, shots):
    daemon = private_system_bus(s)
    s.seat()
    s.swaymsg("seat seat0 cursor set 100 500")

    def start(*devices):
        s.config.write_text(CONFIG)
        s.daemon = s.spawn("umockdev-run", *devices, "--", s.binary, "daemon",
                           "--fixed-time", "--config", s.config)
        s.socket("ses-*/v1.sock", s.daemon)
        s.wait(lambda st: st["firstFrameUs"], "first bar")

    start()
    await expect(s, "battery", status="unavailable", feedback="noOwner")
    await expect(s, "brightness", status="unsupported", percent=None, writable=False)
    # Neither of the two configured controls may leave a phantom icon.
    bar = s.root / "no-devices.png"

    def empty():
        s.run("grim", "-o", "HEADLESS-1", "-t", "png", bar)
        with Image.open(bar) as image:
            return image.crop((0, 0, image.width, 26)).convert("RGB").getbbox() is None

    await asyncio.to_thread(until, empty, message="empty hardware bar")
    s.stop()
    device = s.root / "backlight.umockdev"
    device.write_text("""P: /devices/virtual/backlight/synthetic
E: SUBSYSTEM=backlight
A: type=raw
A: max_brightness=100
A: brightness=42
""")
    start("--device", device)
    await expect(s, "battery", status="unavailable")
    service = await Battery().start(s)
    login = await Logind().start(s)
    await test_battery(s, service, login, shots)
    await test_brightness(s, login, shots)
    log = next(log for child, log in s.children if child is s.daemon)
    assert MARKER not in log.read_text(errors="replace")
    await login.close()
    await service.close()
    # Restart the bus itself, not just an individual service.
    daemon.terminate()
    daemon.wait(timeout=4)
    await asyncio.to_thread(s.wait, lambda st: st["services"]["connections"] == 0, "disconnected bus")
    private_system_bus(s)
    service = await Battery().start(s)
    service.insert(EXTRA, cell(12., 12.))
    await expect(s, "battery", status="ready", health=100)
    await asyncio.to_thread(s.change, "[bar]\nright=[]\nleft=[]")
    await asyncio.to_thread(s.wait, lambda st: st["services"]["subscriptions"] == 0
                            and st["services"]["connections"] == 0, "disabled worker")
    await service.close()
    s.stop()
    print("Private system bus restart and last-consumer release OK")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, default=Path("target/release/ses"))
    parser.add_argument("--shots", type=Path)
    args = parser.parse_args()
    with Session(args.binary) as session:
        asyncio.run(exercise(session, args.shots))


if __name__ == "__main__":
    main()
