"""Opt-in real desktop clients on a fresh, private nested niri and user bus.

The terminal runs only a bounded cat process. No login desktop entry, session
address, Fcitx profile, notification daemon or tray name is used.
"""
import argparse
import json
from pathlib import Path

from PIL import Image

from test_fcitx import Session, check_private, private_session_bus, until

CONF = """
[bar]
left = ["launcher", "workspaces", "window-title"]
center = ["clock"]
right = ["tray"]
[modules]
notifications = true
tray = true
media = false
[launcher]
history = false
terminal = ["foot", "--config=/dev/null", "--title=SES-Terminal", "--"]
"""


def exercise(s, fcitx, notify, shots, adwaita):
    private_session_bus(s)
    s.seat()
    s.nest_niri()
    check_private(s)
    for key in list(s.env):
        if key.startswith(("FCITX", "RIME", "IBUS")):
            del s.env[key]
    s.env.update(XDG_CONFIG_DIRS=str(s.root / "empty"), XDG_DATA_DIRS=str(s.root / "empty"),
                 XDG_CURRENT_DESKTOP="niri", LANG="C.UTF-8", LC_ALL="C.UTF-8", TMPDIR=str(s.root))
    apps = s.root / "data/applications"
    apps.mkdir(parents=True)
    # Expose only the chosen icon directories from the local packages. Keep the user's
    # application list, configuration, input history and session bus isolated.
    icon_root = fcitx.parent.parent / "share/icons"
    if icon_root.is_dir():
        (s.root / "empty").mkdir(exist_ok=True)
        (s.root / "empty/icons").symlink_to(icon_root, target_is_directory=True)
    if adwaita:
        theme = apps.parent / "icons/Adwaita"
        theme.parent.mkdir()
        theme.symlink_to(adwaita.resolve(strict=True), target_is_directory=True)
    (apps / "terminal.desktop").write_text("""[Desktop Entry]
Name=Terminal Test
Type=Application
Terminal=true
Exec=timeout 45 cat
""")

    def shot(name):
        if shots:
            shots.mkdir(parents=True, exist_ok=True)
            s.shot(shots / f"client-{name}.png")

    def focused(title):
        check_private(s)
        return any(w["title"] == title and w["is_focused"] for w in s.niri_msg("windows"))

    s.start("--fixed-time", config=CONF)
    s.wait(lambda st: st["niri"] and all(st["services"][name]["status"] == "ready"
           for name in ("notifications", "tray")), "private notification server and tray watcher")
    s.ses("open", "launcher")
    s.wait(lambda st: st["keyboardFocus"] and (st["launcher"] or {}).get("count") == 1,
           "test terminal desktop entry")
    s.key("Return")
    s.wait(lambda st: st["panel"] is None and st["outputs"][0]["hasTitle"], "mapped foot")
    until(lambda: focused("SES-Terminal"), message="real terminal has focus")
    print("Terminal=true entry opened foot on private niri")
    client = s.spawn(notify, "-a", "SES-Test", "-A", "open=查看", "-t", "0",
                     "文档已保存", "查看当前文档")
    pop = s.wait(lambda st: st["outputs"][0]["popup"], "libnotify popup")
    assert focused("SES-Terminal") and "文档已保存" not in json.dumps(pop, ensure_ascii=False)
    shot("notification")
    rect = pop["outputs"][0]["popup"]
    s.click(rect["x"] + 32, rect["y"] + rect["height"] - 20)
    assert client.wait(timeout=5) == 0
    log = next(path for process, path in s.children if process is client)
    assert log.read_text().strip() == "open"
    s.wait(lambda st: not st["outputs"][0]["popup"], "notification acknowledged")
    assert focused("SES-Terminal")
    print("notify-send action received with terminal focus preserved")
    # End only the bounded cat instance with EOF before bringing up Fcitx.
    check_private(s)
    s.run("wtype", "-s", "70", "-M", "ctrl", "-k", "d", "-m", "ctrl")
    until(lambda: not s.niri_msg("windows"), message="terminal closed")
    s.env["XDG_DATA_DIRS"] = str(fcitx.parent.parent / "share")
    peer = s.spawn(fcitx, "-D", "--disable", "all", "--enable",
                   "keyboard,wayland,dbus,classicui,notificationitem")
    s.wait(lambda st: st["services"]["tray"]["count"] == 1, "Fcitx SNI registration")
    if adwaita:
        s.wait(lambda st: st["services"]["tray"]["icons"] == 1, "Fcitx named icon")

        def keyboard_visible():
            frame = s.root / "keyboard.png"
            s.run("grim", "-g", "1344,5 16x16", str(frame))
            with Image.open(frame) as im:
                return sum(min(rgb[:3]) > 150 for rgb in im.get_flattened_data()) >= 10

        until(keyboard_visible, message="light keyboard on the black Bar")
        shot("tray-icon")
    s.click(1352, 12)
    s.wait(lambda st: st["keyboardFocus"] and st["outputs"][0]["panel"], "direct tray menu")
    s.wait(lambda st: st["services"]["tray"]["menu"]
           and st["services"]["tray"]["entries"] > 0, "Fcitx DBusMenu")
    shot("tray")
    s.key("Escape")
    s.wait(lambda st: st["panel"] is None and not st["keyboardFocus"], "direct menu closed")
    peer.terminate()
    peer.wait(timeout=5)
    s.wait(lambda st: st["services"]["tray"]["count"] == 0, "Fcitx SNI removed")
    s.stop()
    print("Fcitx5 SNI registration, DBusMenu and owner exit OK")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, default=Path("target/release/ses"))
    parser.add_argument("--fcitx", type=Path, required=True)
    parser.add_argument("--notify", type=Path, required=True)
    parser.add_argument("--adwaita", type=Path, help="Adwaita theme directory for keyboard icon checks")
    parser.add_argument("--shots", type=Path)
    args = parser.parse_args()
    with Session(args.binary) as session:
        exercise(session, args.fcitx.resolve(strict=True), args.notify.resolve(strict=True), args.shots, args.adwaita)
