"""Compose the daily TOML in a private Sway or nested niri session with both buses.

No access to the login seat or its clipboard, notification service, tray, Pulse
server or device controllers. Only synthetic fixtures are used for input.
"""
import argparse
import asyncio
import json
from pathlib import Path
import sys
import tomllib

from dbus_next import Variant
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts"))
sys.path.insert(0, str(ROOT / "scripts" / "phase2"))
from private_bus import expect, private_system_bus
from test_agents import PrivateSession
import test_audio as pulse
import test_media as media
from test_power import Battery, CELL, cell
from test_profiles import Profiles, NAME
from test_radios import BlueZ, NetworkManager
import test_clipboard as clip
from test_session import Desktop
import test_notifications as notices
import test_tray as tray


DAILY = (ROOT / "examples/daily.toml").read_text()
OFF = """[bar]
left=[]
center=[]
right=[]
[modules]
launcher=false
notifications=false
clipboard=false
tray=false
osd=false
wallpaper=false
power-profiles=false
"""


def symbol(index, color):
    # Small, generated hicolor fixtures. No file from the host's icon themes.
    icon = Image.new("RGBA", (32, 32))
    draw = ImageDraw.Draw(icon)
    if index == 0:
        draw.rectangle((6, 3, 25, 28), fill=color)
        for y in (10, 15, 20):
            draw.line((10, y, 21, y), fill="#101919", width=2)
    elif index == 1:
        draw.rectangle((3, 6, 28, 28), fill=color)
        draw.line((4, 12, 27, 12), fill="#101919", width=2)
        for x in (8, 21):
            draw.rectangle((x, 3, x + 2, 9), fill=color)
        for x in (8, 14, 20):
            for y in (16, 22):
                draw.rectangle((x, y, x + 2, y + 2), fill="#101919")
    elif index == 2:
        draw.polygon([(2, 6), (12, 6), (16, 10), (29, 10), (29, 26), (2, 26)], fill=color)
        draw.line((3, 13, 28, 13), fill="#14283a", width=2)
    else:
        draw.rectangle((2, 5, 29, 26), fill=color)
        draw.ellipse((20, 9, 24, 13), fill="#151521")
        draw.polygon([(4, 24), (12, 14), (17, 19), (20, 17), (27, 24)], fill="#151521")
    return icon


def install_apps(s):
    root = Path(s.env["XDG_DATA_HOME"])
    s.env["XDG_DATA_DIRS"] = str(s.root / "empty")
    entries = root / "applications"
    icons = root / "icons/hicolor/32x32/apps"
    entries.mkdir(parents=True)
    icons.mkdir(parents=True)
    for i, (name, desc, color) in enumerate([
            ("Notes", "笔记", "#b58548"), ("Calendar", "日历", "#469a92"),
            ("Files", "浏览文件", "#7dcfff"), ("Viewer", "查看图片", "#9174b4")]):
        # This scenario opens and dismisses the launcher. No application
        # process is started. test_launcher verifies execution separately.
        (entries / f"test{i}.desktop").write_text(
            f"[Desktop Entry]\nName={name}\nComment={desc}\nType=Application\n"
            f"Icon=daily{i}\nExec=ses-example-unavailable\n")
        symbol(i, color).save(icons / f"daily{i}.png")


def start_desktop(s, generated):
    s.check_seat()
    if generated is None:
        s.start(config=DAILY)
        return
    # Home Manager installs an immutable file through an XDG symlink. Make
    # only the link in the private HOME. Never write through to the store.
    s.env["XDG_CONFIG_DIRS"] = str(s.root / "empty")
    s.config = Path(s.env["XDG_CONFIG_HOME"]) / "ses/config.toml"
    if s.config.parent.parent != s.root / "config":
        raise RuntimeError("private XDG configuration required")
    s.config.parent.mkdir(parents=True)
    s.config.symlink_to(generated)
    s.daemon = s.spawn(s.binary, "daemon")
    s.socket("ses-*/v1.sock", s.daemon)
    s.wait(lambda st: st["firstFrameUs"], "first Bar frame from XDG configuration")


async def compose(s, shots, generated, nested):
    private_system_bus(s)
    media.private_session_bus(s)
    pulse.start(s)
    pulse.add_devices(s)
    s.seat()
    if nested:
        s.nest_niri()
    s.check_seat()
    s.swaymsg("seat seat0 cursor set 100 600")
    install_apps(s)
    battery = await Battery().start(s)
    battery.insert(CELL, cell(38, 48))
    login = await Desktop().start(s)
    profiles = await Profiles(NAME, ["power-saver", "balanced", "performance"], "balanced").start(s)
    network = await NetworkManager().start(s)
    bluetooth = await BlueZ().start(s)
    player = await media.Fixture("Daily", playing=True).start(s)
    player.values["Metadata"].value["xesam:album"] = Variant("s", "夜行")
    player.values["Metadata"].value["xesam:title"] = Variant("s", "远方的灯")
    player.values["Metadata"].value["xesam:artist"] = Variant("as", ["合成测试"])
    notifier = await notices.Client.connect(s)
    item = await tray.Peer.start(s)
    # SNI pixmaps use network byte order (ARGB).
    pixmap = b"".join(bytes((a, r, g, b)) for r, g, b, a in symbol(3, "#7dcfff").get_flattened_data())
    item.props.update(ItemIsMenu=Variant("b", True), Menu=Variant("o", tray.MENU_PATH),
                      IconPixmap=Variant("a(iiay)", [[32, 32, pixmap]]))
    wait = lambda fn, note: asyncio.to_thread(s.wait, fn, note)

    async def shot(name):
        if shots:
            shots.mkdir(parents=True, exist_ok=True)
            await asyncio.to_thread(s.shot, shots / f"daily-{name}.png")

    async def show(panel, output="winit" if nested else "HEADLESS-1"):
        await asyncio.to_thread(s.ses, "open", panel, "--output", output)
        return await wait(lambda st: st["keyboardFocus"] and st["panel"] == panel
                          and st["panelOutput"] == output
                          and any(o["name"] == output and o["panel"] for o in st["outputs"]),
                          f"active {panel} on {output}")

    try:
        await asyncio.to_thread(start_desktop, s, generated)
        if nested:
            await wait(lambda st: st["niri"] and st["outputs"][0]["activeWorkspace"] is not None,
                       "live niri workspace and output")
        for service in ("battery", "audio", "network", "bluetooth", "notifications", "tray"):
            await expect(s, service, status="ready")
        await tray.rpc(item.bus, tray.REGISTER, "s", [item.path])
        st = await expect(s, "tray", count=1)
        assert st["services"]["connections"] == 2
        await wait(lambda st: st["clipboard"]["listening"] and st["outputs"][0]["wallpaper"],
                   "clipboard + background")
        await asyncio.to_thread(clip.copy, s, "示例笔记 · 整理照片".encode())
        await wait(lambda st: st["clipboard"]["count"] == 1, "private selection")
        await show("launcher")
        await wait(lambda st: (st["launcher"] or {}).get("count") == 4, "indexed applications")
        notice = await notifier.notify(summary="文件已送达", body="收到 3 项内容", actions=("open", "查看"))
        await wait(lambda st: st["keyboardFocus"] and st["outputs"][0]["popup"]
                   and st["panel"] == "launcher", "non-focusing notification")
        await asyncio.to_thread(pulse.ctl, s, "set-sink-volume", "out_a", "42%")
        await wait(lambda st: st["keyboardFocus"] and st["outputs"][0]["osd"]
                   and st["outputs"][0]["popup"] and st["panel"] == "launcher",
                   "launcher + tray + OSD + notification")
        await shot("desktop")
        # A popup created before the panel's click-away layer must remain
        # clickable. The action must reach only its originating app.
        await asyncio.to_thread(s.ses, "close")
        await wait(lambda st: st["panel"] is None and st["outputs"][0]["popup"], "popup alone")
        await show("launcher")
        state = await wait(lambda st: st["outputs"][0]["popup"] and st["keyboardFocus"],
                           "launcher over pre-existing notification")
        popup = state["outputs"][0]["popup"]
        await asyncio.to_thread(s.click, popup["x"] + 40, popup["y"] + popup["height"] - 20)
        await notifier.event("ActionInvoked", notice, "open")
        await notifier.event("NotificationClosed", notice, 2)
        await wait(lambda st: not st["outputs"][0]["popup"] and st["keyboardFocus"]
                   and st["panel"] == "launcher", "notification action preserves editor focus")
        await notifier.notify(summary="文件已送达", body="收到 3 项内容", actions=("open", "查看"))
        await asyncio.to_thread(s.key, "Escape")
        await wait(lambda st: not st["keyboardFocus"] and not st["osd"], "focus restored")
        await show("clock")
        await expect(s, "media", playing=True, count=1)
        await wait(lambda st: st["outputs"][0]["popup"] is None, "notification in hub history")
        await shot("hub")
        await show("battery")
        await expect(s, "power-profiles", active="balanced")
        await shot("battery")
        await show("control-center")
        await shot("controls")
        await show("tray")
        await asyncio.to_thread(s.key, "Home", "Return")
        await expect(s, "tray", menu=True)
        await shot("tray")
        await show("clipboard")
        await shot("clipboard")
        await show("power")
        await expect(s, "session", active=True)
        await shot("session")
        await asyncio.to_thread(s.ses, "close")
        state = await wait(lambda st: st["panel"] is None and not st["keyboardFocus"],
                           "dismiss without session action")
        if not nested:
            shared = state["services"]["subscriptions"]
            await asyncio.to_thread(s.add_monitor)
            state = await show("launcher", "HEADLESS-2")
            assert state["services"]["subscriptions"] == shared
            assert state["services"]["connections"] == 2 and state["services"]["tray"]["count"] == 1
            await wait(lambda st: all(o["wallpaper"] for o in st["outputs"]), "hotplug background")
            await asyncio.to_thread(s.unplug)
            await wait(lambda st: not st["keyboardFocus"] and st["launcher"] is None,
                       "unplug tears down focused editor")
        else:
            # winit has one output. The workspace feed should stay live with
            # no panels, then go away once all consumers are disabled.
            assert state["niriListening"] and state["services"]["connections"] == 2
        for key in (pulse.MARKER, media.MARKER, "示例笔记", "文件已送达", "远方的灯", "Notes"):
            assert key not in json.dumps(state, ensure_ascii=False)
        await asyncio.to_thread(s.change, OFF)

        def detached(st):
            out, = st["outputs"]
            sv = st["services"]
            tasks = Path(f"/proc/{s.daemon.pid}/task")
            return (not st["clipboard"]["listening"] and st["clipboard"]["count"] == 0
                    and not any(sv[k] for k in ("subscriptions", "matches", "connections", "calls"))
                    and not st["wallpaper"]["loading"] and not any(st["timers"].values())
                    and out["surfaces"] == 1 and out["bar"] and not st["readers"]
                    and not st["niriListening"]
                    and len(list(tasks.iterdir())) == 1)

        await wait(detached, "only the static Bar remains after disabling services")
        assert not await notices.owners(notifier.bus) and not await tray.owners(item.bus)
        assert not login.actions and not player.writes and not profiles.requested
        # The generic fixture records logind's capability queries in writes.
        assert not login.errors and set(login.writes) <= {
            "GetSession", "CanReboot", "CanHibernate", "CanSuspend", "CanPowerOff"}
        for fixture in (battery, network, bluetooth, profiles):
            assert not fixture.errors and not fixture.writes, (fixture.name, fixture.errors)
        assert not item.errors
        await asyncio.to_thread(s.stop)
    finally:
        await player.stop()
        for peer in (notifier, item, login, battery, network, bluetooth, profiles):
            await peer.close()


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, default=Path("target/release/ses"))
    parser.add_argument("--shots", type=Path)
    parser.add_argument("--nested", action="store_true", help="run in a nested niri on private Sway")
    parser.add_argument("--generated", type=Path, help="Nix-generated equivalent of examples/daily.toml")
    args = parser.parse_args()
    generated = args.generated.resolve(strict=True) if args.generated else None
    if generated and (not generated.is_relative_to("/nix/store") or not generated.is_file()
                      or tomllib.loads(generated.read_text()) != tomllib.loads(DAILY)):
        parser.error("expected an immutable Nix store equivalent of examples/daily.toml")
    with PrivateSession(args.binary) as session:
        asyncio.run(compose(session, args.shots, generated, args.nested))
    display = "nested niri" if args.nested else "two Sway outputs"
    print(f"Daily config, {display}, simultaneous roles, focus routing, redaction and teardown OK")
