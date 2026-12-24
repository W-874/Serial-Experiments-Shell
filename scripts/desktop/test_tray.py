"""StatusNotifier and DBusMenu through a disposable bus and headless Sway.

Run in the test shell after building SES and test-seat. All services, icons,
clicks, menus, owner transfers and optional screenshots are synthetic.
"""
import argparse
import asyncio
from collections import Counter
from pathlib import Path
import sys
import xml.etree.ElementTree as ET

from dbus_next import Message, MessageType, Variant as V
from dbus_next.aio import MessageBus
from dbus_next.constants import MessageFlag, NameFlag, RequestNameReply
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "devices"))
from private_bus import MARKER, PROPS, calls, expect, open_panel
from test_media import private_session_bus
from headless import Session, until

KDE = "org.kde.StatusNotifier"
FDO = "org.freedesktop.StatusNotifier"
DBUS = "org.freedesktop.DBus"
BUS_PATH = "/org/freedesktop/DBus"
WATCH = KDE + "Watcher"
WATCH_PATH = "/StatusNotifierWatcher"
DEFAULT = "/StatusNotifierItem"
MENU = "com.canonical.dbusmenu"
MENU_PATH = "/MenuBar"
ITEMS = "RegisteredStatusNotifierItems"
REGISTER = "RegisterStatusNotifierItem"
THEME_ICON = "ses-private-tray"
CONFIG = """
[bar]
left=[]
center=[]
right=["tray"]
[modules]
tray=true
audio=false
microphone=false
brightness=false
network=false
bluetooth=false
battery=false
notifications=false
media=false
[tray]
maxItems=1
"""
OFF = CONFIG.replace('right=["tray"]', 'right=[]').replace("tray=true", "tray=false")


async def rpc(bus, member, signature="", body=(), *, interface=WATCH, name=WATCH, error=False):
    daemon = interface == DBUS
    request = Message(destination=DBUS if daemon else name, path=BUS_PATH if daemon else WATCH_PATH,
                      interface=interface, member=member, signature=signature, body=list(body),
                      flags=MessageFlag.NO_AUTOSTART)
    result = await asyncio.wait_for(bus.call(request), 5)
    assert result.message_type == (MessageType.ERROR if error else MessageType.METHOD_RETURN), member
    return result.body


async def owners(bus, name=WATCH):
    active, = await rpc(bus, "NameHasOwner", "s", [name], interface=DBUS)
    if not active:
        return []
    values, = await rpc(bus, "ListQueuedOwners", "s", [name], interface=DBUS)
    return values


async def wait_owner(bus, name, *, present):
    for _ in range(150):
        values = await owners(bus, name)
        if bool(values) == present:
            return values
        await asyncio.sleep(0.03)
    raise RuntimeError("watcher ownership did not settle")


def row(number, label, **extra):
    return V("(ia{sv}av)", [number, {"label": V("s", label), **extra}, []])


class Peer:
    """One independently disconnectable app or watcher on the test bus."""

    def __init__(self, bus, api, path):
        self.bus = bus
        self.api = api
        self.path = path
        self.calls = Counter()
        self.errors = []
        self.actions = []
        self.events = []
        self.host = self.hold = None
        self.held = []
        self.holding = asyncio.Event()
        self.listing = []
        self.props = {
            "Status": V("s", "Active"), "Title": V("s", "通信 · 端末"),
            "Id": V("s", MARKER), "IconName": V("s", "network-transmit-receive"),
            "IconPixmap": V("a(iiay)", [[16, 16, bytes([255, 122, 204, 231]) * 256]]),
            "Menu": V("o", "/NO_DBUSMENU"), "ItemIsMenu": V("b", False),
        }
        self.pages = {
            0: [
                row(11, "_More", **{"children-display": V("s", "submenu")}),
                row(12, "通知", **{"toggle-type": V("s", "checkmark"), "toggle-state": V("i", 1)}),
                row(13, "hidden", visible=V("b", False)),
                row(14, "", type=V("s", "separator")),
                row(15, "Unavailable", enabled=V("b", False)),
            ],
            11: [row(21, "Open__window")],
        }
        self.version = 1
        bus.add_message_handler(self.receive)

    @classmethod
    async def start(cls, s, *, api=KDE, path=DEFAULT, name=None):
        socket = s.root / "media-bus"
        address = f"unix:path={socket}"
        if (s.root != Path(s.tempdir.name) or s.env["XDG_RUNTIME_DIR"] != str(s.root)
                or s.env["DBUS_SESSION_BUS_ADDRESS"] != address or not socket.is_socket()):
            raise RuntimeError("a private headless Session bus is required")
        peer = cls(await MessageBus(bus_address=address).connect(), api, path)
        if name:
            assert await peer.bus.request_name(name, NameFlag.DO_NOT_QUEUE) == RequestNameReply.PRIMARY_OWNER
        return peer

    def receive(self, msg):
        if msg.message_type != MessageType.METHOD_CALL:
            return None
        self.calls[msg.member] += 1
        try:
            assert msg.destination == self.bus.unique_name
            response = self.dispatch(msg)
            if self.hold == msg.member:
                self.held.append(response)
                self.holding.set()
                return True
            return response
        except Exception as error:
            self.errors.append((msg.interface, msg.member, repr(error)))
            return Message.new_error(msg, DBUS + ".Error.InvalidArgs", "fixture mismatch")

    def dispatch(self, msg):
        if msg.path == WATCH_PATH:
            if msg.member == "RegisterStatusNotifierHost":
                assert msg.interface == self.api + "Watcher" and msg.signature == "s"
                self.host = msg.body[0], msg.sender
                return Message.new_method_return(msg)
            assert msg.interface == PROPS and msg.member == "Get" and msg.body == [self.api + "Watcher", ITEMS]
            return Message.new_method_return(msg, "v", [V("as", self.listing)])
        if msg.path == MENU_PATH:
            assert msg.interface == MENU
            if msg.member == "AboutToShow":
                assert msg.signature == "i" and msg.body[0] in self.pages
                return Message.new_method_return(msg, "b", [True])
            if msg.member == "GetLayout":
                parent, depth, fields = msg.body
                assert msg.signature == "iias" and depth == 1
                assert "label" in fields and "icon-data" not in fields
                return Message.new_method_return(msg, "u(ia{sv}av)", [self.version, [parent, {}, self.pages[parent]]])
            assert msg.member == "Event" and msg.signature == "isvu"
            item, operation, data, stamp = msg.body
            assert operation == "clicked" and item in (12, 21)
            assert data.signature == "i" and data.value == 0 and isinstance(stamp, int)
            self.events.append(item)
            return Message.new_method_return(msg)
        assert msg.path == self.path
        if msg.interface == PROPS:
            assert msg.member == "GetAll" and msg.signature == "s"
            if msg.body != [self.api + "Item"]:
                return Message.new_error(msg, DBUS + ".Error.UnknownInterface", "fallback")
            return Message.new_method_return(msg, "a{sv}", [self.props.copy()])
        assert msg.interface == self.api + "Item"
        if msg.member == "Scroll":
            assert msg.signature == "is" and msg.body[0] and msg.body[1] == "vertical"
        else:
            assert msg.member in ("Activate", "SecondaryActivate", "ContextMenu")
            assert msg.signature == "ii" and msg.body == [0, 0]
        self.actions.append(msg.member)
        return Message.new_method_return(msg)

    def flush(self):
        self.hold = None
        for reply in self.held:
            self.bus.send(reply)
        self.held.clear()
        self.holding.clear()

    def signal(self, member, signature="", body=(), *, interface=None, path=None):
        self.bus.send(Message.new_signal(path or self.path, interface or self.api + "Item",
                                         member, signature, list(body)))

    def status(self, value):
        self.props["Status"] = V("s", value)
        self.signal("NewStatus", "s", [value])

    def change(self, **props):
        self.props.update(props)
        self.signal("PropertiesChanged", "sa{sv}as", [self.api + "Item", props, []], interface=PROPS)

    def announce(self, name, *, remove=False):
        self.signal("StatusNotifierItem" + ("Unregistered" if remove else "Registered"), "s", [name],
                    interface=self.api + "Watcher", path=WATCH_PATH)

    def layout(self):
        self.version += 1
        self.signal("LayoutUpdated", "ui", [self.version, 0], interface=MENU, path=MENU_PATH)

    def update(self, child, key, value):
        node = next(candidate for candidate in self.pages[0] if candidate.value[0] == child)
        node.value[1][key] = value
        self.signal("ItemsPropertiesUpdated", "a(ia{sv})a(ias)", [[[child, {key: value}]], []],
                    interface=MENU, path=MENU_PATH)

    async def close(self):
        self.bus.disconnect()
        await self.bus.wait_for_disconnect()
        assert not self.errors, self.errors


async def status(s, **fields):
    return await expect(s, "tray", **fields)


async def keys(s, *sequence):
    await asyncio.to_thread(s.key, *sequence)


def shot(s, shots, name):
    if shots:
        shots.mkdir(parents=True, exist_ok=True)
        s.shot(shots / f"private-tray-{name}.png")


async def external(s, app, other, shots):
    first = await Peer.start(s)
    replacement = await Peer.start(s)
    flags = NameFlag.ALLOW_REPLACEMENT | NameFlag.DO_NOT_QUEUE
    assert await first.bus.request_name(WATCH, flags) == RequestNameReply.PRIMARY_OWNER
    first.listing = ["org.example.Note" + DEFAULT]
    s.start("--fixed-time", config=CONFIG)
    await status(s, status="ready", count=1, icons=1, attention=0)
    assert await owners(app.bus) == [first.bus.unique_name] and not await owners(app.bus, FDO + "Watcher")
    host, sender = first.host
    assert host.startswith(KDE + "Host-") and await owners(app.bus, host) == [sender]
    # Only the watcher is authoritative. Neither a fake announcement nor
    # another application with the right path may update its peers.
    other.announce("org.example.Other")
    await asyncio.sleep(0.1)
    assert not other.calls["GetAll"]
    first.announce("org.example.Other")
    await status(s, count=2)
    first.announce("org.example.Other", remove=True)
    await status(s, count=1)
    app.status("Passive")
    await status(s, count=0)
    app.status("NeedsAttention")
    await status(s, count=1, attention=1)
    app.change(IconPixmap=V("a(iiay)", [[2147483647, 42, b""]]), IconName=V("s", "../untrusted"))
    await status(s, icons=0)
    # An exact XDG theme path is allowed, an arbitrary PNG is not.
    local_icon = Path(s.env["XDG_DATA_HOME"]) / "icons/hicolor/32x32/status" / f"{THEME_ICON}.png"
    reads = app.calls["GetAll"]
    app.change(IconName=V("s", str(local_icon)))
    await calls(app, "GetAll", reads + 1)
    await asyncio.sleep(0.1)
    await status(s, icons=1)
    cached = Path(s.env["XDG_CACHE_HOME"]) / "com.ccswitch.desktop/tray-icon/tray-icon-cc-switch-0.png"
    cached.parent.mkdir(parents=True)
    Image.new("RGBA", (1024,1024),(20,120,220,255)).save(cached)
    app.change(IconName=V("s", str(cached)))
    await calls(app, "GetAll", reads + 2)
    await status(s, icons=1)
    private = cached.parents[1] / "private.png"
    private.write_bytes(cached.read_bytes())
    app.change(IconName=V("s",str(private)))
    await status(s, icons=0)
    for side in (512,1024):
        app.change(IconPixmap=V("a(iiay)", [[side,side,bytes([255, 10, 30, 40])*side**2]]))
        await status(s,icons=1)
        app.change(IconPixmap=V("a(iiay)", []))
        await status(s,icons=0)
    export = s.root / "tray-icon" / "tray-icon-fixture-1.png"
    export.parent.mkdir()
    Image.new("RGBA", (256, 256), (55, 155, 205, 255)).save(export)
    app.change(IconName=V("s", str(export)), IconThemePath=V("s", str(export.parent)))
    state = await status(s, icons=1)
    assert str(export) not in str(state)

    def pixel(color):
        frame = s.root / "tray-cell.png"
        s.run("grim", "-g", "1344,5 16x16", str(frame))
        with Image.open(frame) as im:
            return im.getpixel((8, 8))[:3] == color

    await asyncio.to_thread(until, lambda: pixel((55, 155, 205)), message="runtime icon")
    Image.new("RGBA", (256, 256), (188, 70, 31, 255)).save(export)
    app.signal("NewIcon")
    await asyncio.to_thread(until, lambda: pixel((188, 70, 31)), message="replaced runtime icon")
    link = export.with_name("tray-icon-link.png")
    link.symlink_to(export)
    app.change(IconName=V("s", str(link)))
    await status(s, icons=0)
    app.change(IconName=V("s", THEME_ICON))
    await status(s, icons=1)
    app.change(IconPixmap=V("a(iiay)", [[32, 32, bytes([240, 62, 159, 126]) * 1024]]))
    await status(s, icons=1)
    # A client without a DBusMenu keeps its own primary and context actions.
    # Neither action creates a redundant SES panel.
    shot(s, shots, "item")
    x, y = 1352, 12
    await asyncio.to_thread(s.click, x, y)
    await calls(app, "Activate", 1)
    assert s.ses("stats")["panel"] is None
    s.ses("open", "tray")
    await calls(app, "ContextMenu", 1)
    for button, method in ((2, "SecondaryActivate"), (4, "Scroll"), (3, "ContextMenu")):
        state = await status(s, count=1)
        assert state["panel"] is None and state["outputs"][0]["trayVisible"] == 1
        previous = app.calls[method]
        if button == 4:
            # Sway turns both cursor press and cursor release of button4
            # into wheel events. Emit exactly one step.
            s.swaymsg(f"seat seat0 cursor set {x} {y}")
            s.swaymsg("seat seat0 cursor press button4")
        else:
            await asyncio.to_thread(s.click, x, y, button)
        await calls(app, method, previous + 1)
    s.ses("close")
    # A visible tray item has its own 28px target. The 8px group gap must
    # belong to neither it nor the adjacent 35px system status button.
    grouped = CONFIG.replace('right=["tray"]', 'right=["tray","bluetooth"]').replace(
        "bluetooth=false", "bluetooth=true")
    await asyncio.to_thread(s.change, grouped)
    await status(s, count=1)
    start = 1366 - 35
    await asyncio.to_thread(s.click, start - 9, 12)
    await calls(app, "Activate", 2)
    for edge in (start - 8, start - 1):
        await asyncio.to_thread(s.click, edge, 12)
        assert s.ses("stats")["panel"] is None
    await asyncio.to_thread(s.click, start, 12)
    await asyncio.to_thread(s.wait, lambda st: st["panel"] == "bluetooth", "adjacent radio")
    assert app.calls["Activate"] == 2
    await asyncio.to_thread(s.change, CONFIG)
    # Transfer directly to another external watcher. SES must never queue.
    replacement.listing = ["org.example.Other"]
    assert await replacement.bus.request_name(WATCH) == RequestNameReply.IN_QUEUE
    assert await owners(app.bus) == [first.bus.unique_name, replacement.bus.unique_name]
    await first.bus.release_name(WATCH)
    await calls(replacement, "RegisterStatusNotifierHost", 1)
    await status(s, count=1, attention=0)
    await wait_owner(app.bus, host, present=False)
    first.announce("org.example.Note")
    await asyncio.sleep(0.1)
    await status(s, count=1)
    assert await owners(app.bus) == [replacement.bus.unique_name]
    await replacement.bus.release_name(WATCH)
    await status(s, status="ready", count=0)
    local = await wait_owner(app.bus, WATCH, present=True)
    assert len(local) == 1 and local == await wait_owner(app.bus, FDO + "Watcher", present=True)
    await first.close()
    await replacement.close()
    print("Existing watcher, unique owners, status, bounded icons, mouse and keyboard actions OK")


async def per_output(s):
    # No manual limit. The second output has room for two cells, so only one
    # app is shown there alongside an arrow. Its wide peer still shows all three.
    third = await Peer.start(s, path="/ExtraApp")
    third.props.update(Menu=V("o", MENU_PATH))
    await rpc(third.bus, REGISTER, "s", [third.path])
    await status(s, count=3)
    await asyncio.to_thread(s.change, CONFIG.split("[tray]")[0].replace("center=[]", 'center=["clock"]'))
    await asyncio.to_thread(s.add_monitor)

    async def resize(width, visible):
        s.swaymsg(f"output HEADLESS-2 mode {width}x480 position 1366 0 scale 1")
        await asyncio.to_thread(s.wait, lambda st: {
            o["name"]: (o["width"], o["trayVisible"]) for o in st["outputs"]
        } == {"HEADLESS-1": (1366, 3), "HEADLESS-2": (width, visible)}, "per-output tray layout")

    await resize(200, 1)
    await asyncio.to_thread(s.click, 1366 + 186, 12)
    await asyncio.to_thread(s.wait, lambda st: st["keyboardFocus"] and any(
        o["name"] == "HEADLESS-2" and (o["panel"] or {}).get("height") == 139
        for o in st["outputs"]), "two folded items on narrow output")
    await resize(480, 3)
    await asyncio.to_thread(s.wait, lambda st: st["panel"] is None and not st["keyboardFocus"],
                            "empty overflow closes on resize")
    await asyncio.to_thread(s.unplug)
    await third.close()
    await status(s, count=2, icons=2)
    print("Independent wide and narrow trays, overflow resize and output removal OK")


async def local(s, app, other, shots):
    peer = await Peer.start(s, path="/MyTray")
    peer.props.update(ItemIsMenu=V("b", True), Menu=V("o", MENU_PATH))
    xml, = await rpc(app.bus, "Introspect", interface=DBUS + ".Introspectable")
    interfaces = {node.attrib["name"] for node in ET.fromstring(xml).findall("interface")}
    assert {WATCH, FDO + "Watcher", PROPS} <= interfaces
    fields, = await rpc(app.bus, "GetAll", "s", [WATCH], interface=PROPS)
    assert fields[ITEMS].value == [] and fields["IsStatusNotifierHostRegistered"].value
    assert fields["ProtocolVersion"].value == 0
    await rpc(app.bus, REGISTER, "s", ["not registered"], error=True)
    await rpc(app.bus, REGISTER, "s", ["org.example.DoesNotExist"], error=True)
    await rpc(peer.bus, REGISTER, "s", [peer.path])
    await rpc(peer.bus, REGISTER, "s", [peer.path])
    other.props.update(IconName=V("s", THEME_ICON), IconPixmap=V("a(iiay)", []),
                       Menu=V("o", MENU_PATH), Title=V("s", "另一应用"))
    other.pages[0] = [row(12, "通知")]
    await rpc(other.bus, REGISTER, "s", ["org.example.Other"], interface=FDO + "Watcher", name=FDO + "Watcher")
    await status(s, count=2, icons=1)
    items, = await rpc(app.bus, "Get", "ss", [WATCH, ITEMS], interface=PROPS)
    assert set(items.value) == {peer.bus.unique_name + peer.path, "org.example.Other" + DEFAULT}
    assert peer.calls["GetAll"] == 1
    # Service readiness can precede the frame callback publishing the
    # two-cell layout. Probe the newly added left cell before pressing once.
    def expanded():
        s.swaymsg("seat seat0 cursor set 1323 12")
        s.swaymsg("seat seat0 cursor set 1324 12")
        path = s.root / "tray-hover.png"
        s.run("grim", "-g", "1312,2 1x1", path)
        with Image.open(path) as image:
            return image.getpixel((0, 0))[:3] == (22, 22, 22)

    await asyncio.to_thread(until, expanded, message="published two-cell tray")
    # The first icon is visible. Only the other one may be in overflow.
    await asyncio.to_thread(s.click, 1352, 12)
    await status(s, count=2, icons=2)
    folded = await asyncio.to_thread(s.wait, lambda st: st["keyboardFocus"] and
                                     (st["outputs"][0]["panel"] or {}).get("height") == 96,
                                     "one hidden item, no duplicate visible item")
    assert folded["outputs"][0]["trayVisible"] == 1
    shot(s, shots, "overflow")
    await keys(s, "Home", "Right")
    await status(s, menu=True, entries=1, canBack=False)
    await calls(other, "AboutToShow", 1)
    await keys(s, "Escape")
    await status(s, menu=False, icons=2)
    await keys(s, "Home", "Return")
    await calls(other, "AboutToShow", 2)
    await status(s, menu=True, entries=1)
    # Switch from a folded app to the visible app with one click.
    await asyncio.to_thread(s.click, 1324, 12)
    await status(s, menu=True, entries=4, canBack=False)
    await calls(peer, "AboutToShow", 1)
    shot(s, shots, "menu")
    other.layout()
    await asyncio.sleep(0.12)
    assert peer.calls["GetLayout"] == 1
    peer.pages[0].append(row(16, "Status"))
    peer.layout()
    await status(s, entries=5)
    peer.update(16, "visible", V("b", False))
    await status(s, entries=4)
    await keys(s, "Home", "Right")
    await status(s, entries=1, canBack=True)
    shot(s, shots, "submenu")
    await keys(s, "Left")
    await status(s, entries=4, canBack=False)
    await keys(s, "Home", "Tab", "Return")
    await calls(peer, "Event", 1)
    assert peer.events == [12]
    reads = peer.calls["GetLayout"]
    peer.update(12, "toggle-state", V("i", 0))
    await calls(peer, "GetLayout", reads + 1)
    await status(s, menu=True, entries=4, feedback="success")
    await keys(s, "Home", "Return")
    await status(s, canBack=True, entries=1)
    await keys(s, "Home", "Tab", "Return")
    await calls(peer, "Event", 2)
    assert peer.events == [12, 21]
    await status(s, menu=False)
    await asyncio.to_thread(s.wait, lambda st: st["panel"] is None, "leaf closes direct menu")
    await asyncio.to_thread(s.click, 1324, 12, 3)
    await status(s, entries=4)
    await keys(s, "Escape")
    await asyncio.to_thread(s.wait, lambda st: st["panel"] is None, "no parent for inline menu")
    await status(s, menu=False, entries=0, icons=1)

    # With enough space both apps own one direct bar cell. In-flight DBusMenu
    # fetches must not bring the old application back after switching.
    await asyncio.to_thread(s.change, CONFIG.replace("maxItems=1", "maxItems=64"))
    state = await status(s, icons=2)
    assert state["outputs"][0]["trayVisible"] == 2
    peer.hold = "GetLayout"
    await asyncio.to_thread(s.click, 1324, 12)
    # Dispatch immediately on receipt of GetLayout. A polled wait can miss
    # the frame in which menu rows are stale but Bar targets are still valid.
    await asyncio.wait_for(peer.holding.wait(), timeout=5)
    reads = other.calls["GetLayout"]
    s.swaymsg("seat seat0 cursor set 1352 12; seat seat0 cursor press button1; "
              "seat seat0 cursor release button1")
    await calls(other, "GetLayout", reads + 1)
    await status(s, entries=1, menu=True)
    peer.flush()
    await asyncio.sleep(0.12)
    await status(s, entries=1, menu=True)
    await asyncio.to_thread(s.click, 1352, 12)
    await asyncio.to_thread(s.wait, lambda st: st["panel"] is None, "same app closes")
    # The shortcut lists both applications even when both fit the bar.
    # Do not send AboutToShow to an arbitrary application on open.
    requests = [item.calls["AboutToShow"] for item in (peer, other)]
    await open_panel(s, "tray")
    listed = await status(s, menu=False, entries=0)
    assert listed["outputs"][0]["panel"]["height"] == 139
    assert [item.calls["AboutToShow"] for item in (peer, other)] == requests
    await keys(s, "Home", "Return")
    await status(s, menu=True, entries=4)
    await keys(s, "Page_Down")
    await status(s, menu=True, entries=1)
    await keys(s, "Page_Up")
    await status(s, menu=True, entries=4)
    await keys(s, "Left")
    await status(s, menu=False, entries=0)
    await asyncio.to_thread(s.wait, lambda st: (st["outputs"][0]["panel"] or {}).get("height") == 139,
                            "back to all tray applications")
    await keys(s, "Escape")
    await asyncio.to_thread(s.wait, lambda st: st["panel"] is None, "keyboard tray list closed")
    await status(s, menu=False, entries=0, icons=2)
    reads = peer.calls["GetLayout"]
    peer.layout()
    await asyncio.sleep(0.15)
    assert peer.calls["GetLayout"] == reads
    # An explicit control-center entry remains usable when a subset of the
    # same applications is already on the bar. Back returns to the controls.
    await asyncio.to_thread(s.change, """
version=2
layout.right=["tray","control-center"]
layout.control-center=["tray"]
modules.tray.maxItems=1
""")
    await status(s, count=2, menu=False)
    await open_panel(s, "control-center")
    await keys(s, "Home", "Return")
    nested = await asyncio.to_thread(s.wait, lambda st: st["panel"] == "control-center"
                                    and (st["outputs"][0]["panel"] or {}).get("height") == 139,
                                    "complete nested tray list")
    assert nested["outputs"][0]["trayVisible"] == 1
    shot(s, shots, "control-center-list")
    panel = nested["outputs"][0]["panel"]
    await asyncio.to_thread(s.click, panel["x"] + 20, panel["y"] + 20)
    await asyncio.to_thread(s.wait, lambda st: st["panel"] == "control-center"
                            and (st["outputs"][0]["panel"] or {}).get("height") == 72,
                            "return to controls from tray")
    s.ses("close")
    await per_output(s)
    await peer.close()
    await status(s, count=1)
    # An alias can disappear while its unique connection still has a delayed
    # read. No late reply may change the item now owning that spelling.
    other.hold = "GetAll"
    other.signal("NewTitle")
    await asyncio.to_thread(until, lambda: bool(other.held), message="held old tray read")
    await other.bus.release_name("org.example.Other")
    await status(s, count=0)
    takeover = await Peer.start(s, name="org.example.Other")
    takeover.props["Status"] = V("s", "NeedsAttention")
    await rpc(takeover.bus, REGISTER, "s", ["org.example.Other"])
    await status(s, count=1, attention=1)
    other.flush()
    await asyncio.sleep(0.1)
    await status(s, count=1, attention=1)
    await takeover.close()
    await status(s, count=0)
    print("Fallback registrations, live DBusMenu, submenus, toggles and stale replies OK")


async def exercise(s, shots):
    private_session_bus(s)
    s.env["XDG_DATA_DIRS"] = str(s.root / "share")
    theme = Path(s.env["XDG_DATA_HOME"]) / "icons/hicolor/32x32/status"
    theme.mkdir(parents=True)
    Image.new("RGBA", (32, 32), (180, 91, 207, 240)).save(theme / f"{THEME_ICON}.png")
    s.seat()
    s.swaymsg("seat seat0 cursor set 100 500")
    app = await Peer.start(s, name="org.example.Note")
    other = await Peer.start(s, name="org.example.Other", api=FDO)
    await external(s, app, other, shots)
    await local(s, app, other, shots)
    await asyncio.to_thread(s.change, OFF)
    await status(s, status="disabled", count=0)
    for name in (WATCH, FDO + "Watcher"):
        await wait_owner(app.bus, name, present=False)
    await asyncio.to_thread(s.stop)
    for option in ("--read-only", "--mock"):
        s.spawn("wtype", "-s", "3600000", "-k", "Shift_L")
        s.start(option, "--fixed-time", config=CONFIG)
        await asyncio.sleep(0.15)
        assert not await owners(app.bus) and not await owners(app.bus, FDO + "Watcher")
        await asyncio.to_thread(s.stop)
    # No initial surface before registration, so wait for IPC instead of a frame.
    s.config.write_text('layout.right=["tray"]')
    s.daemon = s.spawn(s.binary, "daemon", "--config", s.config)
    s.socket("ses-*/v1.sock", s.daemon)
    await wait_owner(app.bus, WATCH, present=True)
    await rpc(app.bus, REGISTER, "s", [app.path])
    await status(s, status="ready", count=1)
    s.wait(lambda st: st["outputs"][0]["bar"], "layout-only tray")
    assert any("request system tray ownership" in log.read_text()
               for child, log in s.children if child == s.daemon)
    await asyncio.to_thread(s.change, 'layout.right=["tray"]\nmodules.tray.enable=false')
    await wait_owner(app.bus, WATCH, present=False)
    await status(s, status="disabled", count=0)
    await asyncio.to_thread(s.stop)
    print("Layout alone registers a real SNI item and explicit disable releases the watcher")
    await other.close()
    await app.close()
    print("Disable, read-only and mock leave the session registry alone")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, default=Path("target/release/ses"))
    parser.add_argument("--shots", type=Path)
    args = parser.parse_args()
    with Session(args.binary) as session:
        asyncio.run(exercise(session, args.shots))
