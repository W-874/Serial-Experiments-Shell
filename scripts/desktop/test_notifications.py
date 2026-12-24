"""Freedesktop notification server through a private bus and headless Sway.

Run inside the test dev shell with SES and the test-seat example built.
All clients use an explicit socket below the disposable Session directory.
"""
import argparse
import asyncio
import json
from pathlib import Path
import sys
import xml.etree.ElementTree as ET

from PIL import Image
from dbus_next import Message, MessageType, Variant
from dbus_next.aio import MessageBus
from dbus_next.constants import MessageFlag, NameFlag, RequestNameReply

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "devices"))
from private_bus import MARKER, expect
from test_media import private_session_bus
from headless import Session

NAME = "org.freedesktop.Notifications"
PATH = "/org/freedesktop/Notifications"
DBUS = "org.freedesktop.DBus"
BUS_PATH = "/org/freedesktop/DBus"
CONFIG = """
[bar]
left=[]
right=[]
[modules]
media=false
notifications=true
[notifications]
historyLimit=3
timeoutMs=1500
quiet=false
popups=true
"""
DISABLED = CONFIG.replace("notifications=true", "notifications=false")
UNSET = CONFIG.replace("notifications=true", "")
SECRET = "action-" + MARKER


async def rpc(bus, member, signature="", body=(), *, interface=NAME, error=False):
    manager = interface == DBUS
    message = Message(destination=DBUS if manager else NAME, path=BUS_PATH if manager else PATH,
                      interface=interface, member=member, signature=signature, body=list(body),
                      flags=MessageFlag.NO_AUTOSTART)
    reply = await asyncio.wait_for(bus.call(message), 5)
    if error:
        assert reply.message_type == MessageType.ERROR, member
        return reply.error_name
    assert reply.message_type == MessageType.METHOD_RETURN, (member, reply.error_name)
    return reply.body


async def owners(bus):
    present, = await rpc(bus, "NameHasOwner", "s", [NAME], interface=DBUS)
    if not present:
        return []
    queued, = await rpc(bus, "ListQueuedOwners", "s", [NAME], interface=DBUS)
    return queued


class Client:
    def __init__(self, bus):
        self.bus = bus
        self.events = asyncio.Queue()
        self.bus.add_message_handler(self.receive)

    @classmethod
    async def connect(cls, s):
        path = s.root / "media-bus"
        address = f"unix:path={path}"
        if (s.root != Path(s.tempdir.name) or s.env["XDG_RUNTIME_DIR"] != str(s.root)
                or s.env["DBUS_SESSION_BUS_ADDRESS"] != address or not path.is_socket()):
            raise RuntimeError("start the Session's private test bus first")
        client = cls(await MessageBus(bus_address=address).connect())
        await rpc(client.bus, "AddMatch", "s", [f"type='signal',interface='{NAME}'"], interface=DBUS)
        return client

    async def close(self):
        self.bus.disconnect()
        await self.bus.wait_for_disconnect()

    def receive(self, msg):
        if msg.message_type == MessageType.SIGNAL and msg.interface == NAME:
            self.events.put_nowait(msg)

    async def event(self, member, notice, value):
        msg = await asyncio.wait_for(self.events.get(), 5)
        if msg.member == "ActivationToken":
            assert msg.destination == self.bus.unique_name and msg.body[0] == notice and msg.body[1]
            assert member == "ActionInvoked"
            msg = await asyncio.wait_for(self.events.get(), 5)
        assert msg.path == PATH and msg.destination == self.bus.unique_name
        assert msg.member == member and msg.body == [notice, value]
        assert msg.signature == ("uu" if member == "NotificationClosed" else "us")

    async def notify(self, *, replace=0, timeout=0, actions=(), hints=None, error=False,
                     summary="下载完成", body="项目文件已保存到本地"):
        result = await rpc(self.bus, "Notify", "susssasa{sv}i",
                           ["传输助手", replace, "file:///never-load", summary, body,
                            list(actions), hints or {}, timeout], error=error)
        if error:
            return result
        notice, = result
        assert 0 < notice < 2**32
        if replace:
            assert notice == replace
        return notice


async def status(s, **fields):
    return await expect(s, "notifications", **fields)


async def open_hub(s, panel="notifications"):
    s.ses("open", panel, "--output", "HEADLESS-1")
    expected = {"clock", "hub"} if panel == "hub" else {panel}
    await asyncio.to_thread(s.wait, lambda st: st["panel"] in expected and st["keyboardFocus"]
                            and st["outputs"][0]["panel"], "notification panel")


async def keys(s, *sequence):
    await asyncio.to_thread(s.key, *sequence)


def shot(s, shots, name):
    if shots:
        shots.mkdir(parents=True, exist_ok=True)
        s.shot(shots / f"private-{name}.png")


async def arbitration(s, client, other):
    # Even an owner that explicitly permits replacement must be left alone.
    flags = NameFlag.ALLOW_REPLACEMENT | NameFlag.DO_NOT_QUEUE
    assert await other.bus.request_name(NAME, flags) == RequestNameReply.PRIMARY_OWNER
    s.start("--fixed-time", config=CONFIG)
    await asyncio.to_thread(s.wait, lambda st: st["services"]["matches"] >= 1
                            and st["services"]["calls"] == 0, "notification owner watch")
    await status(s, status="unavailable", count=0)
    assert await owners(client.bus) == [other.bus.unique_name]
    s.change(DISABLED)
    await status(s, status="disabled", count=0)
    assert await owners(client.bus) == [other.bus.unique_name]
    s.change(CONFIG)
    await status(s, status="unavailable", count=0)
    await other.bus.release_name(NAME)
    await status(s, status="ready", count=0, active=0, quiet=False, popup=False)
    original, = await owners(client.bus)
    assert original not in (client.bus.unique_name, other.bus.unique_name)
    result = await other.bus.request_name(NAME, NameFlag.REPLACE_EXISTING | NameFlag.DO_NOT_QUEUE)
    assert result == RequestNameReply.EXISTS and await owners(client.bus) == [original]


async def protocol(s, client, other, shots):
    bus = client.bus
    xml, = await rpc(bus, "Introspect", interface="org.freedesktop.DBus.Introspectable")
    methods = ET.fromstring(xml).find(f"interface[@name='{NAME}']")
    assert {m.attrib["name"] for m in methods.findall("method")} == {
        "GetCapabilities", "GetServerInformation", "Notify", "CloseNotification"}
    capabilities, = await rpc(bus, "GetCapabilities")
    assert set(capabilities) == {"body", "actions", "action-icons"}
    name, vendor, version, spec = await rpc(bus, "GetServerInformation")
    assert name == "SES" and vendor and version and spec == "1.3"
    assert await rpc(bus, "GetCapabilities", "s", [MARKER], error=True) == DBUS + ".Error.InvalidArgs"
    assert await rpc(bus, "NotImplemented", error=True) == DBUS + ".Error.UnknownMethod"
    await client.notify(actions=["missing-label"], error=True)
    await client.notify(timeout=-2, error=True)
    await status(s, count=0)
    first = await client.notify(timeout=500, hints={
        "desktop-entry": Variant("s", MARKER), "image-data": Variant("ay", bytes(65536)),
    })
    await client.notify(replace=first, body="今日任务已完成", actions=["default", "打开", SECRET, "查看"])
    await status(s, count=1, active=1, popup=True)
    await asyncio.to_thread(s.wait, lambda st: bool(st["outputs"][0]["popup"]), "visible popup")
    shot(s, shots, "notification-popup")
    await other.notify(replace=first, error=True)
    await rpc(other.bus, "CloseNotification", "u", [first], error=True)
    await asyncio.sleep(0.55)
    await status(s, count=1, active=1)
    assert client.events.empty()
    await rpc(bus, "CloseNotification", "u", [first])
    await client.event("NotificationClosed", first, 3)
    await rpc(bus, "CloseNotification", "u", [first], error=True)
    await status(s, count=0, active=0, popup=False)
    await asyncio.to_thread(s.wait, lambda st: not st["outputs"][0]["popup"], "popup destroyed")
    transient = await client.notify(timeout=120, hints={"transient": Variant("b", True)})
    await client.event("NotificationClosed", transient, 1)
    await status(s, count=0, active=0)


async def urgency_colors(s, client, shots):
    # Identical messages on a private seat. Only the urgency byte differs.
    palette = [(162, 162, 162), (125, 207, 255), (247, 118, 142)]
    ids = []

    async def capture(name, surface):
        state = await asyncio.to_thread(s.wait, lambda st: st["outputs"][0][surface],
                                        "mapped private " + surface)
        rect = state["outputs"][0][surface]
        path = (shots or s.root) / f"private-urgency-{name}.png"
        path.parent.mkdir(exist_ok=True, parents=True)
        await asyncio.to_thread(s.shot, path)
        x, y = rect["x"], rect["y"]
        with Image.open(path) as im:
            return im.crop((x, y, x + rect["width"], y + rect["height"])).convert("RGB")

    def check_color(image, rect, expected):
        # Allow for antialiasing at glyph edges.
        colors = image.crop(rect).getcolors(maxcolors=65536)
        assert colors and any(max(abs(a - b) for a, b in zip(rgb, expected)) < 12
                              for _, rgb in colors), (rect, expected)

    # A body-only replacement stays in the same history slot and moves
    # its text to the first content row, with no empty title gutter.
    notice = await client.notify()
    await client.notify(replace=notice, summary="", body="正文 Body")
    await status(s, count=1, active=1, popup=True)
    await asyncio.to_thread(s.wait, lambda st: (st["outputs"][0]["popup"] or {}).get("height") == 72,
                            "body-only replacement")
    compact = await capture("body-only", "popup")
    assert compact.size == (360, 72)
    check_color(compact, (12, 38, 305, 62), palette[1])
    await rpc(client.bus, "CloseNotification", "u", [notice])
    await client.event("NotificationClosed", notice, 3)
    await status(s, count=0, active=0, popup=False)

    for level, name in enumerate(("low", "normal", "critical")):
        ids.append(await client.notify(hints={"urgency": Variant("y", level)}))
        await status(s, count=len(ids), active=len(ids), popup=True)
        await asyncio.to_thread(s.wait, lambda st: (st["outputs"][0]["popup"] or {}).get("height") == 96 * len(ids), "stack")
        stack = await capture(name, "popup")
        popup = stack.crop((0, level * 96, 360, (level+1) * 96))
        assert popup.size == (360, 96)
        check_color(popup, (10, 8, 41, 35), palette[level])
        check_color(popup, (12, 38, 305, 62), palette[level])
        if not level:
            original = popup
        else:
            for region in [(45, 0, 360, 36), (0, 63, 360, 96)]:
                assert popup.crop(region).tobytes() == original.crop(region).tobytes()

    await open_hub(s)
    history = await capture("history", "panel")
    for row, color in enumerate(reversed(palette)):
        y = 73 + row * 96
        check_color(history, (10, y - 14, 43, y + 12), color)
    await keys(s, "Home", "Tab", "Tab", "Return")
    await keys(s,"Home")
    expanded = await capture("expanded", "panel")
    check_color(expanded, (12, 89, 300, 113), palette[2])
    s.ses("close")
    for notice in ids:
        await rpc(client.bus, "CloseNotification", "u", [notice])
        await client.event("NotificationClosed", notice, 3)
    await status(s, count=0, active=0, popup=False)
    print("Low, normal and critical colors in popup, history and inline expansion OK")


async def popup_action(s, client):
    original = await owners(client.bus)
    await asyncio.to_thread(s.add_monitor)
    notice = await client.notify(actions=[SECRET, "查看"])
    state = await asyncio.to_thread(s.wait, lambda st: st["outputs"][0]["popup"]
                                    and st["outputs"][0]["popup"]["height"] == 136,
                                    "popup action on first output")
    assert sum(bool(out["popup"]) for out in state["outputs"]) == 1
    assert not state["keyboardFocus"] and not state["panel"]
    assert await owners(client.bus) == original
    popup = state["outputs"][0]["popup"]
    await asyncio.sleep(0.1)
    s.click(popup["x"] + 40, popup["y"] + popup["height"] - 20)
    await client.event("ActionInvoked", notice, SECRET)
    await client.event("NotificationClosed", notice, 2)
    await status(s, count=0, active=0, popup=False)
    await asyncio.to_thread(s.unplug)
    assert await owners(client.bus) == original
    s.swaymsg("seat seat0 cursor set 100 600")


async def inline(s, client, shots):
    for actions, target in [
        (["default", "打开"], "default"),
        (["default", "打开", "reply", "回复"], "reply"),
        (["default", "打开", "a", "已读", "b", "稍后"], None),
        (["default", "打开", "a", "回复", "b", "已读", "c", "稍后"], "a"),
        (sum(([str(i), "在文件管理器中打开所在目录 Open folder"] for i in range(20)), []), "0"),
    ]:
        hints = {"value": Variant("i", 56), "action-icons": Variant("b", True),
                 "image-data": Variant("(iiibiiay)", [2, 2, 8, True, 8, 4, b"\x80\xcf\xff\xff"*4])}
        notice = await client.notify(actions=actions, hints=hints, summary="文件同步 · Download" * 8,
                                     body="项目文件已保存到本地" * 12)
        state = await asyncio.to_thread(s.wait, lambda st: st["outputs"][0]["popup"], "card")
        await asyncio.sleep(.12)
        rect = state["outputs"][0]["popup"]
        if len(actions) == 8:
            shot(s, shots, "popup-actions")
        x, y = {"default": (65, 46), None: (338, 21)}.get(target, (40, 110))
        s.click(rect["x"]+x, rect["y"]+y)
        if target is not None:
            await client.event("ActionInvoked", notice, target)
        await client.event("NotificationClosed", notice, 2)
        await asyncio.to_thread(s.wait, lambda st: not st["outputs"][0]["popup"], "one click")
        assert client.events.empty()
    s.swaymsg("seat seat0 cursor set 20 600")
    print("Inline actions, image, progress, wrapping, default, close and single dispatch OK")


async def closed(s):
    await asyncio.to_thread(s.wait, lambda st: not st["panel"] and not st["keyboardFocus"],
                            "activation released panel and keyboard")


async def interactions(s, client, shots):
    await open_hub(s)
    await keys(s, "Home", "Return")
    await status(s, quiet=True)
    s.ses("close")
    expired = await client.notify(timeout=-1, body=MARKER)
    await status(s, count=1, active=1, quiet=True, popup=False)
    await client.event("NotificationClosed", expired, 1)
    await status(s, count=1, active=0, popup=False)
    await rpc(client.bus, "CloseNotification", "u", [expired], error=True)
    await open_hub(s, "hub")
    await keys(s, "Home", "Tab", "Return")
    await status(s, count=0)
    await keys(s, "Home", "Return")
    await status(s, quiet=False)
    s.ses("close")
    resident = await client.notify(actions=["default", "打开", SECRET, "显示文件"],
                                   hints={"resident": Variant("b", True)})
    await status(s, count=1, active=1)
    await open_hub(s)
    shot(s, shots, "notification-actions")
    await keys(s, "End", "Return")
    await client.event("ActionInvoked", resident, SECRET)
    await status(s, count=1, active=1)
    s.ses("close")
    normal = await client.notify(actions=["default", "打开", "alt", "预览"])
    await status(s, count=2, active=2)
    await open_hub(s)
    await keys(s, "Home", "Tab", "Tab", "Return")
    await client.event("ActionInvoked", normal, "default")
    await client.event("NotificationClosed", normal, 2)
    await status(s, count=1, active=1)
    await closed(s)
    await open_hub(s)
    await keys(s, "Home", "Tab", "Tab", "Tab", "Return")
    await client.event("NotificationClosed", resident, 2)
    await status(s, count=0, active=0)
    s.ses("close")


async def independent_entries(s, client, shots):
    # The clock is deliberately absent. The two entry points should both
    # open history and only the history itself should consume the badge.
    for region in ("right", "control-center"):
        s.change(f'version=2\nlayout.{region}=["notifications"]\n')
        first = await client.notify(summary="下载完成")
        await status(s, count=1, unread=1, popup=True)
        await asyncio.sleep(.12)
        if region == "right":
            shot(s, shots, "unread")
        s.click(1347, 12)
        if region == "control-center":
            controls = await asyncio.to_thread(s.wait, lambda st: st["outputs"][0]["panel"],
                                               "standalone control center")
            assert controls["services"]["notifications"]["unread"] == 1
            panel = controls["outputs"][0]["panel"]
            await asyncio.sleep(.1)
            s.click(panel["x"] + panel["width"] // 2, panel["y"] + 33)
        await asyncio.to_thread(s.wait, lambda st: st["panel"] == "notifications"
                                and st["outputs"][0]["panel"], "standalone history")
        await status(s, count=1, unread=0, popup=False)
        s.ses("close")
        await status(s, popup=False)
        await rpc(client.bus, "CloseNotification", "u", [first])
        await client.event("NotificationClosed", first, 3)
    s.change(CONFIG)


async def reading(s, client):
    first = await client.notify(actions=["default", "打开"])
    await open_hub(s)
    await keys(s, "Home", "Tab", "Tab")
    second = await client.notify(summary="其他任务")
    await status(s, count=2, unread=1)
    # While the reader has focus on the initial item, its original position
    # must remain safe to click even though the new message also fits.
    panel = s.ses("stats")["outputs"][0]["panel"]
    await asyncio.sleep(.1)
    s.click(panel["x"]+43, panel["y"]+83)
    await client.event("ActionInvoked", first, "default")
    await client.event("NotificationClosed", first, 2)
    await closed(s)
    await status(s, count=1, unread=1)
    await rpc(client.bus, "CloseNotification", "u", [second])
    await client.event("NotificationClosed", second, 3)
    await status(s, count=0)
    s.ses("close")


async def navigation(s, client, other, shots):
    # Only this disposable bus and XDG directory can handle the application.
    name = "org.example.SesInbox"
    hints = {"desktop-entry": Variant("s", name)}
    calls = asyncio.Queue()

    def activate(msg):
        if msg.message_type == MessageType.METHOD_CALL and msg.destination == name:
            calls.put_nowait(msg)
            return Message.new_method_return(msg)

    async def activated():
        msg = await asyncio.wait_for(calls.get(), 4)
        assert msg.interface == "org.freedesktop.Application" and msg.member == "Activate"
        assert msg.path == "/org/example/SesInbox" and msg.signature == "a{sv}"
        assert set(msg.body[0]) <= {"activation-token"}
        await closed(s)
        assert client.events.empty() and calls.empty()

    assert await other.bus.request_name(name) == RequestNameReply.PRIMARY_OWNER
    other.bus.add_message_handler(activate)
    apps = Path(s.env["XDG_DATA_HOME"]) / "applications"
    apps.mkdir(parents=True, exist_ok=True)
    entry = apps / (name + ".desktop")
    entry.write_text("[Desktop Entry]\nType=Application\nName=Inbox\nDBusActivatable=true\n")
    s.swaymsg("seat seat0 cursor set 100 600")
    notice = await client.notify(timeout=-1, actions=["default", "打开", SECRET, "归档"],
                                 hints=hints, body="A long message for the reader. " * 12)
    await status(s, count=1, active=1, popup=True)
    await status(s, count=1, active=1, popup=False)
    await open_hub(s)
    await asyncio.sleep(.12)
    panel = s.ses("stats")["outputs"][0]["panel"]
    s.click(panel["x"] + panel["width"] - 61, panel["y"] + 73)
    await asyncio.to_thread(s.wait, lambda st: st["outputs"][0]["panel"]["height"] > panel["height"],
                            "independent expand arrow")
    shot(s, shots, "notification-expanded-action")
    assert client.events.empty() and calls.empty()
    s.click(panel["x"] + 90, panel["y"] + 103)
    await client.event("ActionInvoked", notice, "default")
    await client.event("NotificationClosed", notice, 2)
    await closed(s)
    assert calls.empty()

    # The icon selects the app even when the body has a different action.
    notice = await client.notify(actions=["default", "打开"], hints=hints)
    await open_hub(s)
    await asyncio.sleep(.16)
    panel = s.ses("stats")["outputs"][0]["panel"]
    s.click(panel["x"] + 26, panel["y"] + 73)
    await activated()
    await rpc(client.bus, "CloseNotification", "u", [notice])
    await client.event("NotificationClosed", notice, 3)

    # Only the app can be activated after an explicit expiry. Never replay
    # the old action or assume the first named button is the default.
    notice = await client.notify(timeout=160, actions=["default", "打开"], hints=hints)
    await client.event("NotificationClosed", notice, 1)
    await status(s, active=0, count=1)
    await open_hub(s, "hub")
    await keys(s, "End", "Home")
    panel = s.ses("stats")["outputs"][0]["panel"]
    s.click(panel["x"] + 90, panel["y"] + 103)
    await activated()
    notice = await client.notify(actions=[SECRET, "归档"], hints=hints)
    await open_hub(s)
    await keys(s, "Home", "Tab", "Tab", "Return")
    await activated()
    await rpc(client.bus, "CloseNotification", "u", [notice])
    await client.event("NotificationClosed", notice, 3)

    sender = await Client.connect(s)
    await sender.notify(timeout=-1, actions=["default", "打开"], hints=hints)
    await sender.close()
    await open_hub(s)
    await keys(s, "Home", "Tab", "Tab", "Return")
    await activated()
    # Launch through a private stand-in for systemd-run. It records the
    # request but cannot start any program. Only the desktop file supplies argv.
    direct = apps / "ses-test-local.desktop"
    direct.write_text(f"[Desktop Entry]\nType=Application\nName=Local\nExec={sys.executable} --local\n")
    local = {"desktop-entry": Variant("s", direct.name)}
    notice = await client.notify(hints=local, body=MARKER)
    await open_hub(s)
    await keys(s, "Home", "Tab", "Tab", "Return")
    await closed(s)
    recorded = s.root / "test-launch"
    argv, inherited, exposed = json.loads(recorded.read_text())
    assert argv == [sys.executable, "--local"] and not inherited and not exposed
    assert client.events.empty() and calls.empty()
    await rpc(client.bus, "CloseNotification", "u", [notice])
    await client.event("NotificationClosed", notice, 3)
    recorded.unlink()
    direct.write_text(direct.read_text() + "Hidden=true\n")
    for hint in ("../applications/" + name, name + " --flag", "file://" + str(entry), direct.name):
        notice = await client.notify(hints={"desktop-entry": Variant("s", hint)})
        await open_hub(s)
        await keys(s, "Home", "Tab", "Tab", "Return")
        assert s.ses("stats")["panel"] == "notifications" and calls.empty()
        assert not recorded.exists()
        await rpc(client.bus, "CloseNotification", "u", [notice])
        await client.event("NotificationClosed", notice, 3)
        s.ses("close")
    await open_hub(s)
    await keys(s, "Home", "Tab", "Return")
    await status(s, count=0)
    s.ses("close")
    other.bus.remove_message_handler(activate)
    await other.bus.release_name(name)
    print("History actions, expansion, app icon, expiry, sender exit and unsafe hints OK")


async def lifecycle(s, client, other, shots):
    notices = [await client.notify(summary=f"任务 {n}") for n in range(4)]
    assert len(set(notices)) == 4
    await status(s, count=4, active=4, unread=4)
    assert client.events.empty()
    await open_hub(s, "hub")
    await status(s, count=4, active=4, unread=0, popup=False)
    shot(s, shots, "notification-history")
    await keys(s, "Home", "Tab", "Tab", "Delete")
    await client.event("NotificationClosed", notices[3], 2)
    await status(s, count=3, active=3)
    before = await owners(client.bus)
    s.change(CONFIG.replace("popups=true", "popups=false").replace("historyLimit=3", "historyLimit=1"))
    await status(s, count=3, active=3, popup=False)
    assert await owners(client.bus) == before
    latest = await client.notify()
    await status(s, count=4, active=4, popup=False)
    assert client.events.empty()
    await open_hub(s)
    await keys(s, "Home", "Tab", "Return")
    for notice in [latest, *reversed(notices[:3])]:
        await client.event("NotificationClosed", notice, 2)
    await status(s, count=0, unread=0)
    assert client.events.empty() and other.events.empty()
    s.change(UNSET)
    await status(s, status="disabled", count=0)
    await asyncio.to_thread(s.wait, lambda st: st["services"]["matches"] == 0, "release watches")
    assert await owners(client.bus) == []
    assert MARKER not in json.dumps(s.ses("stats"))
    log = next(log for proc, log in s.children if proc is s.daemon)
    assert MARKER not in log.read_text(errors="replace")
    s.change(CONFIG)
    await status(s, status="ready", count=0)
    await client.notify(timeout=0)
    await status(s, count=1, active=1)


async def exercise(s, shots):
    runner = s.root / "test-runner"
    runner.write_text(f"""#!{sys.executable}
import json, os, sys
from pathlib import Path
token = os.getenv("XDG_ACTIVATION_TOKEN")
args = sys.argv[sys.argv.index("--") + 1:]
Path("test-launch").write_text(json.dumps([args, token == "old-session",
    bool(token and any(token in arg for arg in sys.argv))]))
""")
    runner.chmod(0o700)
    s.env["SES_SYSTEMD_RUN"] = str(runner)
    s.env["XDG_ACTIVATION_TOKEN"] = "old-session"
    s.env["XDG_DATA_DIRS"] = str(s.root / "empty-data")
    s.seat()
    s.swaymsg("seat seat0 cursor set 100 600")
    daemon = private_session_bus(s)
    client, other = await Client.connect(s), await Client.connect(s)
    try:
        await arbitration(s, client, other)
        await protocol(s, client, other, shots)
        await urgency_colors(s, client, shots)
        await popup_action(s, client)
        await inline(s,client,shots)
        await interactions(s, client, shots)
        await independent_entries(s, client, shots)
        await reading(s, client)
        await navigation(s, client, other, shots)
        await lifecycle(s, client, other, shots)
    finally:
        await other.close()
        await client.close()
    daemon.terminate()
    daemon.wait(timeout=4)
    await status(s, status="unavailable", count=0, popup=False)
    private_session_bus(s)
    client = await Client.connect(s)
    try:
        await status(s, status="ready", count=0)
        assert len(await owners(client.bus)) == 1
        s.stop()
        assert not await owners(client.bus)
        for flag in ("--read-only", "--mock"):
            # A completed wtype key sequence removes the seat's active
            # keymap. New clients need one before their first keyboard enter.
            s.spawn("wtype", "-s", "3600000", "-k", "Shift_L")
            s.start("--fixed-time", flag, config=CONFIG)
            await open_hub(s, "hub")
            assert s.ses("stats")["services"]["subscriptions"] == 0
            assert not await owners(client.bus)
            s.stop()
    finally:
        await client.close()
    print("Private notifications: conflict, replacement, timeouts, actions, DND, history, "
          "reload, restart, privacy and isolation OK")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, default=Path("target/release/ses"))
    parser.add_argument("--shots", type=Path)
    args = parser.parse_args()
    with Session(args.binary) as s:
        asyncio.run(exercise(s, args.shots))


if __name__ == "__main__":
    main()
