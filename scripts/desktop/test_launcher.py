"""Application launcher tests with only private entries, IPC, state and input.

Run inside the test dev shell with SES and test-seat already built. Every
desktop file either intercepts activation, fails, or runs the recorder below.
"""
import argparse
import asyncio
import json
import os
from pathlib import Path
import stat
import sys

from dbus_next import Message, MessageType
from dbus_next.aio import MessageBus
from dbus_next.constants import RequestNameReply
from PIL import Image, ImageDraw

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "devices"))
from test_media import private_session_bus
from headless import Session, until

BUS_NAME = "org.example.Ses-Private"
NAME = "蓝晶编辑器"
MARKER = "sapphireprivate"
EXTRAS = [
    ("Archive Manager", "浏览压缩文件"), ("Aurora Paint", "绘画和图像标注"),
    ("Blueprint", "查看图纸"), ("Calculator", "科学计算器"),
    ("Calendar", "查看日程"), ("Camera", "拍摄照片和视频"),
    ("Dictionary", "查询单词"), ("Files", "文件管理器"),
    ("Mail", "收发邮件"), ("Music", "播放音乐"),
    ("Notes", "记录灵感"), ("Photos", "整理照片"),
]
TOTAL = 8 + len(EXTRAS)
APP_COLOR, ACTION_COLOR = (33, 81, 139), (30, 103, 94)
CONFIG = """
[bar]
left = ["launcher"]
center = []
right = []
[modules]
launcher = true
notifications = false
media = false
[launcher]
"""

RECORDER = """
from pathlib import Path
import json, os, sys, time
root = Path(__file__).parent
assert root == Path(os.environ["XDG_RUNTIME_DIR"]) == Path(os.environ["HOME"])
data = dict(args=sys.argv[1:], cwd=os.getcwd(), pid=os.getpid(), group=os.getpgrp())
out = root / "events" / str(os.getpid())
out.write_text(json.dumps(data))
out.replace(out.with_suffix(".json"))
if sys.argv[1] == "linger":
    deadline = time.monotonic() + 8
    while not (root / "release").exists() and time.monotonic() < deadline:
        time.sleep(.05)
    (root / "alive").write_text("yes")
"""


class Apps:
    def __init__(self, s, shots):
        self.s = s
        root = s.root
        if root != Path(s.tempdir.name) or Path(s.env["XDG_RUNTIME_DIR"]) != root:
            raise RuntimeError("expected a disposable session")
        self.shots = shots
        self.user = root / "apps" / "applications"
        self.system = root / "system" / "applications"
        self.history = root / "state" / "ses" / "launcher.json"
        self.work = root / "work directory"
        self.events = root / "events"
        self.script = root / "record.py"
        self.script.write_text(RECORDER)
        for path in (self.user, self.system, self.events, self.work):
            path.mkdir(parents=True)
        # Local PNG fixtures, one theme name and one absolute action path.
        icons = self.user.parent / "icons" / "hicolor" / "48x48" / "apps"
        icons.mkdir(parents=True)
        image = Image.new("RGB", (48, 48), APP_COLOR)
        draw = ImageDraw.Draw(image)
        for y, end in ((12, 37), (22, 37), (32, 29)):
            draw.line((10, y, end, y), fill="white", width=4)
        image.save(icons / "private-icon.png")
        image = Image.new("RGB", (48, 48), ACTION_COLOR)
        draw = ImageDraw.Draw(image)
        draw.line((10, 24, 38, 24), fill="white", width=4)
        draw.line((24, 10, 24, 38), fill="white", width=4)
        image.save(root / "new document.png")
        s.env.pop("LC_ALL", None)
        s.env.update(XDG_DATA_HOME=str(self.user.parent), XDG_DATA_DIRS=str(self.system.parent),
                     XDG_STATE_HOME=str(root / "state"), XDG_CURRENT_DESKTOP="seslab:secondary",
                     LC_MESSAGES="zh_CN.UTF-8", LC_CTYPE="C.UTF-8")
        # Nix sessions frequently have twelve or more prefixes before the
        # final system profile. The launcher and the icon resolver must agree.
        late_root = root / "profile"
        s.env["XDG_DATA_DIRS"] += ":" + ":".join(str(root / f"xdg-{i}") for i in range(14))
        s.env["XDG_DATA_DIRS"] += ":" + str(late_root)
        self.data_roots = s.env["XDG_DATA_DIRS"]
        vector_dir = late_root / "icons/hicolor/scalable/apps"
        vector_dir.mkdir(parents=True)
        (vector_dir / "late-icon.svg").write_text(
            '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16">'
            '<rect width="16" height="16" fill="#487baa"/></svg>')
        self.exec = f"{sys.executable} -I {self.script}"
        term = json.dumps([sys.executable, "-I", str(self.script), "terminal", "--"])
        self.config = CONFIG + f"terminal={term}\nhistory=true\n"
        self.writer = self.entry("writer", "Sapphire Writer", 'writer "two words" %c %k %i %% %F',
                                 f"""Name[zh_CN]={NAME}
Comment=An editor
Comment[zh]=新建和编辑文档
Icon=private-icon
Keywords={MARKER};writer;
Keywords[zh]=文档;写作;
Path={self.work}
TryExec={sys.executable}
OnlyShowIn=seslab;
NotShowIn=secondary;
Actions=New;Missing;Empty;
[Desktop Action New]
Name=New Document
Name[zh]=新建文档
Icon={root}/new document.png
Exec={self.exec} action %c
[Desktop Action Empty]
Name=Empty
[Desktop Action Unlisted]
Name=Unlisted
Exec={self.exec} wrong
""")
        self.entry("cli", "Console Lab", 'cli "kept separate" %u', "Terminal=true")
        self.entry(BUS_NAME, "Basket App", "wrong", f"""DBusActivatable=true
Actions=Compose;
[Desktop Action Compose]
Name=Write
Exec={self.exec} wrong
""")
        self.entry("replace", "Zigzag", "initial")
        self.entry("linger", "Evergreen", "linger")
        self.entry("missing", "NoSuchProgram", None, f"Exec={root}/absent")
        self.entry("child-tool", "Old Version", "wrong", system=True)
        self.entry("child/tool", "Nested Tool", "nested")
        original = self.entry("link", "Profile Symlink", "symlink")
        source = root / "store-entry"
        original.replace(source)
        original.symlink_to(source)
        for n, (name, description) in enumerate(EXTRAS):
            self.entry(f"nav{n}", name, f"nav-{n}", f"Comment={description}")
        # Higher-priority tombstone, visibility, unknown field code, invalid
        # groups, missing executable and special files must all be ignored.
        self.entry("hidden", "Hidden Entry", "wrong", system=True)
        (self.user / "hidden.desktop").write_text("[Desktop Entry]\nHidden=true\n")
        for n, fields in enumerate(("NoDisplay=true", "NotShowIn=seslab;", "OnlyShowIn=absent;",
                                    f"TryExec={root}/absent", "Name=Duplicate", "Hidden=true")):
            self.entry(f"ignored{n}", "Wrong Entry", "wrong", fields)
        self.entry("bad-code", "Bad Code", "wrong %Z")
        (self.user / "large.desktop").write_bytes(b"x" * (257 * 1024))
        (self.user / "loop").symlink_to(self.user, target_is_directory=True)
        os.mkfifo(self.user / "pipe.desktop")
        self.check()

    def entry(self, key, name, args, fields="", *, system=False):
        path = (self.system if system else self.user) / f"{key}.desktop"
        path.parent.mkdir(parents=True, exist_ok=True)
        command = f"Exec={self.exec} {args}\n" if args else ""
        path.write_text(f"[Desktop Entry]\nType=Application\nName={name}\n{command}{fields}\n")
        return path

    def check(self):
        s = self.s
        expected = {
            "XDG_RUNTIME_DIR": str(s.root), "HOME": str(s.root),
            "XDG_DATA_HOME": str(self.user.parent), "XDG_DATA_DIRS": self.data_roots,
            "XDG_STATE_HOME": str(s.root / "state"), "DBUS_SESSION_BUS_ADDRESS": f"unix:path={s.root}/media-bus",
        }
        if (s.root != Path(s.tempdir.name) or any(s.env.get(k) != v for k, v in expected.items())
                or not (s.root / "media-bus").is_socket() or
                Path(s.env["WAYLAND_DISPLAY"]).name != s.env["WAYLAND_DISPLAY"] or
                not (s.root / s.env["WAYLAND_DISPLAY"]).is_socket() or
                Path(s.env["SWAYSOCK"]).parent != s.root):
            raise RuntimeError("launcher fixture lost private session")

    def state(self, **fields):
        def matches(st):
            launcher = st.get("launcher") or {}
            return (st["panel"] == "launcher" and st["keyboardFocus"] and st["outputs"][0]["panel"]
                    and launcher.get("loading") is False
                    and all(launcher.get(k) == v for k, v in fields.items()))
        result = self.s.wait(matches, f"launcher {fields}")
        serialized = json.dumps(result, ensure_ascii=False)
        assert not any(value in serialized for value in [MARKER, NAME, "writer.desktop", str(self.script)])
        return result["launcher"]

    def open(self, query=None, count=TOTAL):
        self.check()
        if self.s.ses("stats")["panel"]:
            self.s.ses("close")
        self.s.ses("open", "launcher")
        self.state(count=count, selected=0)
        if query:
            self.type(query)
            self.state(count=1, selected=0)

    def type(self, text):
        self.check()
        self.s.run("wtype", "-s", "65", "-d", "15", text)

    def key(self, *keys):
        self.check()
        self.s.key(*keys)

    def closed(self):
        self.s.wait(lambda st: st["panel"] is None, "launcher closed")

    def shot(self, name, color=None):
        if not self.shots and not color:
            return
        directory = self.shots or self.s.root
        directory.mkdir(parents=True, exist_ok=True)
        path = directory / f"{name}.png"

        def ready():
            self.s.shot(path)
            if color is None:
                return True
            with Image.open(path) as frame:
                return frame.getpixel((17, 94))[:3] == color

        until(ready, timeout=3, message=f"{name} local application icon")

    def run(self, expected, *, linger=False, pointer=False):
        before = set(self.events.glob("*.json"))
        if pointer:
            self.check()
            panel = self.s.ses("stats")["outputs"][0]["panel"]
            self.s.click(panel["x"] + 110, panel["y"] + 75)
        else:
            self.key("Return")
        path = until(lambda: next(iter(set(self.events.glob("*.json")) - before), None),
                     message="private recorder activation")
        event = json.loads(path.read_text())
        assert event["args"] == expected, event
        assert event["pid"] == event["group"]
        self.closed()
        if pointer:
            self.s.swaymsg("seat seat0 cursor set 1150 650")
        if not linger:
            # This PID was just returned by our own disposable child.
            until(lambda: not Path(f"/proc/{event['pid']}").exists(), message="child reaped")
        return event

    def refuse(self):
        before = set(self.events.glob("*.json"))
        self.key("Return")
        self.state(error=True, launching=False)
        assert set(self.events.glob("*.json")) == before

    def activate(self, service, name):
        # Hold a reply long enough to see the actual pending frame. A launch
        # must not insert a status row, shift a target or accept another Enter.
        def panel():
            path = self.s.root / "panel.png"
            self.s.shot(path)
            rect = self.s.ses("stats")["outputs"][0]["panel"]
            x, y = rect["x"], rect["y"]
            with Image.open(path) as image:
                return rect, image.crop((x, y, x + rect["width"], y + rect["height"])).tobytes()

        before = panel()
        calls = len(service.calls)
        self.key("Return")
        until(lambda: service.held, message=name + " bus activation")
        self.state(launching=True, error=False)
        self.key("Return")
        assert panel() == before, name + " pending activation changed the launcher"
        assert len(service.calls) == calls + 1
        service.accept()
        self.closed()


class Application:
    def __init__(self, bus):
        self.bus = bus
        self.loop = asyncio.get_running_loop()
        self.held = None
        self.calls = []
        self.deny = False

    def accept(self):
        self.loop.call_soon_threadsafe(self.bus.send, Message.new_method_return(self.held))
        self.held = None

    def handle(self, msg):
        if msg.message_type != MessageType.METHOD_CALL or msg.interface != "org.freedesktop.Application":
            return None
        self.calls.append((msg.path, msg.member, msg.signature, msg.body))
        if self.deny:
            return Message.new_error(msg, "org.freedesktop.DBus.Error.AccessDenied", MARKER)
        self.held = msg
        return True


def exercise(apps, service):
    a, s = apps, apps.s
    a.check()
    s.start("--fixed-time", config=a.config)
    a.open()
    a.shot("launcher")
    a.key("Down")
    a.state(selected=1)
    a.key("Up")
    a.state(selected=0)
    a.key("End")
    a.state(selected=TOTAL-1)
    a.key("Home", "Page_Down")
    assert a.state()["selected"] > 0
    a.key("Page_Up")
    a.state(selected=0)
    # Core Wayland selection works with history disabled.
    def chord(key, shift=False):
        modifiers = ["-M", "shift"] if shift else []
        s.run("wtype", "-s", "75", "-M", "ctrl", *modifiers, "-k", key,
              *(["-m", "shift"] if shift else []), "-m", "ctrl")
    a.type("蓝器 hello")
    chord("Left", True)
    a.shot("editor-selection")
    updated = a.config
    for change in ("\n[theme]\naccent='#7dcfff'", "\n[services]\nvolumeLimit=85"):
        updated += change
        s.change(updated)
        a.state(count=0)
    updated = updated.replace("[bar]", "[bar]\nheight=32")
    s.change(updated)
    updated = updated.replace("[modules]", "[modules]\nwallpaper=true")
    s.change(updated + "\n[wallpaper]\nmode='solid'\ncolor='#282830'")
    a.state(count=0)
    chord("x")
    s.change(a.config)
    until(lambda: s.run("wl-paste", "-n") == "hello", message="cut selected word")
    a.key("BackSpace")
    a.state(count=1)
    chord("v")
    a.state(count=0)
    chord("a")
    chord("c")
    until(lambda: s.run("wl-paste", "-n") == "蓝器hello", message="copy mixed text")
    a.type("蓝器")
    a.state(count=1)
    a.shot("launcher-chinese", APP_COLOR)
    a.key("Escape")
    a.closed()
    original = a.writer.read_text()
    a.writer.write_text(original.replace("Icon=private-icon", "Icon=late-icon"))
    a.open("蓝器")
    a.shot("launcher-vector", (72, 123, 170))
    a.key("Escape")
    a.closed()
    a.writer.write_text(original)
    a.open("蓝器")
    a.type("无")
    a.state(count=0)
    a.key("BackSpace")
    a.state(count=1)
    a.key("Tab")
    a.state(actions=1)
    a.shot("launcher-actions", ACTION_COLOR)
    a.key("Left")
    a.state(actions=0)
    a.key("Tab", "Escape")
    a.state(actions=0)
    a.key("BackSpace")
    a.state(count=1)
    a.key("Escape")
    a.closed()
    assert not a.history.exists()

    # Default language, localized keywords and initials all find the same
    # entry. The localized name and quoted arguments each remain one arg.
    a.open("sapwri")
    event = a.run(["writer", "two words", NAME, str(a.writer), "--icon", "private-icon", "%"])
    assert event["cwd"] == str(a.work)
    a.open("写作")
    a.key("Tab")
    a.state(actions=1)
    a.run(["action", NAME])
    a.open("console")
    a.run(["terminal", "--", sys.executable, "-I", str(a.script), "cli", "kept separate"])
    assert stat.S_IMODE(a.history.stat().st_mode) == 0o600
    history = json.loads(a.history.read_text())
    assert set(history) == {"writer.desktop", "cli.desktop"}
    assert all(set(row) == {"order", "count"} for row in history.values())
    assert history["writer.desktop"]["count"] == 2
    a.open()
    a.run(["writer", "two words", NAME, str(a.writer), "--icon", "private-icon", "%"])

    a.open("nested")
    a.run(["nested"])
    a.open("symlink")
    a.run(["symlink"], pointer=True)
    a.open("zigzag")
    a.entry("replace", "Zigzag", "wrong")
    a.refuse()
    a.open("nosuchprogram")
    a.refuse()
    a.shot("launcher-failure")
    a.open()
    a.type("not-an-installed-app-12345")
    a.state(count=0)
    a.key("Return")
    a.state(count=0)
    a.key("Escape")
    a.closed()

    # Reuse an unchanged index across opens. Installing and removing entries
    # must still take effect, including when the missing service has a valid Exec.
    for _ in range(6):
        s.ses("open", "launcher")
        s.ses("close")
    a.open()
    a.key("Escape")
    a.closed()
    extra = a.entry("org.example.Absent", "UnavailableTarget", "fallback",
                    f"""DBusActivatable=true
Actions=Write;
[Desktop Action Write]
Name=New
Exec={a.exec} action-fallback
""")
    a.open("unavailabletarget", count=TOTAL + 1)
    a.run(["fallback"])
    a.open("unavailabletarget", count=TOTAL + 1)
    a.key("Tab")
    a.state(actions=1)
    a.run(["action-fallback"])
    extra.unlink()

    # A delivered or explicitly denied activation must never be replayed.
    before = set(a.events.glob("*.json"))
    a.open("basket")
    a.activate(service, "default")
    a.open("basket")
    a.key("Tab")
    a.state(actions=1)
    a.activate(service, "desktop action")
    print("Pending launches keep identical pixels, geometry and one activation per selection OK")
    path = "/org/example/Ses_Private"
    assert service.calls == [(path, "Activate", "a{sv}", [{}]),
                             (path, "ActivateAction", "sava{sv}", ["Compose", [], {}])]
    service.deny = True
    a.open("basket")
    a.refuse()
    assert len(service.calls) == 3 and service.calls[-1] == service.calls[0]
    assert set(a.events.glob("*.json")) == before
    log = next(path for proc, path in s.children if proc is s.daemon)
    assert not any(value in log.read_text(errors="replace")
                   for value in (MARKER, NAME, "writer.desktop", str(a.script)))

    s.ses("close")
    saved = a.history.read_bytes()
    # Private state must not follow or replace an unexpected symlink.
    backup = a.history.with_suffix(".saved")
    a.history.replace(backup)
    a.history.symlink_to(backup)
    a.open("nested")
    a.run(["nested"])
    s.run(s.binary, "launcher", "clear-history", success=False)
    assert a.history.is_symlink() and backup.read_bytes() == saved
    a.history.unlink()
    backup.replace(a.history)
    s.change(a.config.replace("history=true", "history=false"))
    a.open()
    a.run(["nav-0"])  # Alphabetical first, despite an existing usage file.
    a.open(MARKER)
    a.run(["writer", "two words", NAME, str(a.writer), "--icon", "private-icon", "%"])
    assert a.history.read_bytes() == saved

    # The separate process group and closed streams allow an application to
    # continue after SES exits. The child also has its own bounded timeout.
    a.open("evergreen")
    try:
        a.run(["linger"], linger=True)
        s.stop()
    finally:
        (s.root / "release").touch()
    until(lambda: (s.root / "alive").is_file(), message="child survived SES exit")
    print("Launcher indexing, language, search, actions, terminal, activation, history and reaping OK")

    # After a one-shot virtual keyboard disconnects Sway can leave the
    # next daemon without keyboard focus. Give it a fresh virtual device.
    s.spawn("wtype", "-s", "3600000", "-k", "Shift_L")
    s.start("--read-only", "--fixed-time", config=a.config)
    a.open("sapwri")
    before = set(a.events.glob("*.json"))
    a.refuse()
    assert set(a.events.glob("*.json")) == before and a.history.read_bytes() == saved
    s.stop()

    s.spawn("wtype", "-s", "3600000", "-k", "Shift_L")
    s.start("--mock", "--fixed-time", config=a.config)
    s.ses("open", "launcher")
    st = s.wait(lambda st: st["panel"] == "launcher" and st["keyboardFocus"], "mock launcher")
    assert not (st.get("launcher") or {}).get("count")
    a.key("Return")
    assert set(a.events.glob("*.json")) == before
    s.stop()

    s.start("--fixed-time", config=a.config.replace("launcher = true", "launcher = false"))
    s.run(s.binary, "open", "launcher", success=False)
    assert not (s.ses("stats").get("launcher") or {}).get("count")
    s.stop()
    s.run(s.binary, "launcher", "clear-history")
    assert not a.history.exists()
    for directory in (a.user, a.system):
        directory.rename(directory.with_name("away"))
        directory.mkdir()
    s.spawn("wtype", "-s", "3600000", "-k", "Shift_L")
    s.start("--fixed-time", config=a.config)
    a.open(count=0)
    a.key("Escape")
    a.closed()
    s.stop()
    print("Read-only, mock, disabled and empty launch isolation OK")


async def run(s, shots):
    private_session_bus(s)
    apps = Apps(s, shots)
    s.seat()
    s.swaymsg("seat seat0 cursor set 1150 650")
    bus = await MessageBus(bus_address=f"unix:path={s.root}/media-bus").connect()
    service = Application(bus)
    try:
        bus.add_message_handler(service.handle)
        reply = await bus.request_name(BUS_NAME)
        assert reply == RequestNameReply.PRIMARY_OWNER
        await asyncio.to_thread(exercise, apps, service)
    finally:
        bus.disconnect()
        await bus.wait_for_disconnect()


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, default=Path("target/debug/ses"))
    parser.add_argument("--shots", type=Path)
    args = parser.parse_args()
    with Session(args.binary) as s:
        asyncio.run(run(s, args.shots))


if __name__ == "__main__":
    main()
