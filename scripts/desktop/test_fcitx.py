"""Opt-in real Fcitx5/Rime on an isolated Wayland display and session bus.

Uses a new Rime profile with the stock luna_pinyin_simp schema. Never
connect an input method, send keystrokes, or change a profile on a login seat.
"""
import argparse
from contextlib import ExitStack
import json
from pathlib import Path
import select
import shutil
import subprocess
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "devices"))
from test_media import private_session_bus
from headless import Session, until
from test_ime import CONF


def check_private(s):
    path = (s.root / s.env["WAYLAND_DISPLAY"]).resolve(strict=True)
    if (path.parent != s.root or not path.is_socket() or s.env.get("WLR_BACKENDS") != "headless"
            or "DISPLAY" in s.env or "WAYLAND_SOCKET" in s.env or s.sway.poll() is not None
            or s.env.get("DBUS_SESSION_BUS_ADDRESS") != f"unix:path={s.root}/media-bus"
            or not (s.root / "media-bus").is_socket() or s.root != Path(s.tempdir.name)
            or s.env["HOME"] != str(s.root) or s.env["XDG_RUNTIME_DIR"] != str(s.root)):
        raise RuntimeError("private Wayland display, home and session bus required")


def physical_keyboard(s, nested, stack):
    check_private(s)
    sender = Path("target/debug/examples/test-ime").resolve(strict=True)
    target = s.root / (s.outer_display if nested else s.env["WAYLAND_DISPLAY"])
    keyboard = stack.enter_context(subprocess.Popen(
        [sender, target, "--physical"], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
        env=s.env, cwd=s.root, text=True,
    ))
    stack.callback(keyboard.stdin.close)

    def send(word):
        check_private(s)
        print(word, file=keyboard.stdin, flush=True)
        ready, _, _ = select.select([keyboard.stdout], [], [], 4)
        if not ready or keyboard.stdout.readline().strip() != "sent":
            raise RuntimeError("private key sender failed")

    return keyboard, send


def profile(s, schema):
    for key in list(s.env):
        if key.startswith(("FCITX", "RIME", "IBUS")):
            del s.env[key]
    root = s.root / "config/fcitx5"
    root.mkdir(parents=True)
    s.env.update(XDG_CONFIG_DIRS=str(s.root / "config-empty"), XDG_CURRENT_DESKTOP="sway",
                 LANG="C.UTF-8", LC_ALL="C.UTF-8", TMPDIR=str(s.root))
    (root / "profile").write_text("""[Groups/0]
Name=Test
Default Layout=us
DefaultIM=rime

[Groups/0/Items/0]
Name=keyboard-us
Layout=

[Groups/0/Items/1]
Name=rime
Layout=

[GroupOrder]
0=Test
""")
    rime = s.root / "data/fcitx5/rime"
    rime.mkdir(parents=True)
    (rime / "default.custom.yaml").write_text(f'patch:\n  schema_list:\n    - schema: {schema}\n')
    apps = s.root / "data/applications"
    apps.mkdir()
    for index, name in enumerate(("你好世界", "你好", "记事本", "你", "好")):
        (apps / f"test{index}.desktop").write_text(
            f"[Desktop Entry]\nName={name}\nType=Application\nExec=ses-unavailable\n")
    return rime


def exercise(s, fcitx, shots, nested, stack, shuangpin=False):
    private_session_bus(s)
    s.seat()
    if nested:
        s.nest_niri()
    check_private(s)
    schema = "double_pinyin_flypy" if shuangpin else "luna_pinyin_simp"
    rime = profile(s, schema)
    s.env["XDG_DATA_DIRS"] = str(fcitx.parent.parent / "share")
    peer = s.spawn(fcitx, "-D", "--disable", "all", "--enable",
                   "keyboard,wayland,waylandim,dbus,classicui,rime")
    remote = fcitx.with_name("fcitx5-remote")

    def control(*args):
        check_private(s)
        if peer.poll() is not None:
            raise RuntimeError("private Fcitx exited")
        return s.run(remote, *args)

    # The first dictionary appears before the end of Rime's initial
    # deployment. Until user.yaml exists the engine forwards raw keys.
    def deployed():
        if peer.poll() is not None:
            raise RuntimeError("private Fcitx exited while deploying Rime")
        return ((rime / "user.yaml").is_file() and
                (rime / f"build/{schema}.prism.bin").is_file())

    until(deployed, timeout=75, message="private Rime deployment")
    s.env["XDG_DATA_DIRS"] = str(s.root / "empty")
    s.start("--fixed-time", "--read-only", config=CONF)
    s.ses("open", "launcher")

    def matches(count):
        return s.wait(lambda st: st["keyboardFocus"] and
                      (st.get("launcher") or {}).get("count") == count, f"{count} matches")

    matches(5)
    # Keyboard focus and the text-input-v3 context reach different clients.
    # Fcitx ignores a switch while it has no focused input context (state 0).
    until(lambda: control() in ("1", "2"), message="Fcitx focus on private launcher")
    control("-s", "rime")
    until(lambda: control("-n") == "rime", message="private input method")
    control("-o")
    until(lambda: control() == "2", message="active private Rime")
    keyboard, send = physical_keyboard(s, nested, stack)
    initial = matches(5)
    send("shuangpin" if shuangpin else "pinyin")
    if shots:
        shots.mkdir(parents=True, exist_ok=True)
        s.shot(shots / "fcitx-candidates.png")
    s.wait(lambda st: st["frames"] > initial["frames"] and st["keyboardFocus"]
           and (st.get("launcher") or {}).get("count") == 5, "preedit without filtering")
    s.change(s.config.read_text() + "\n[theme]\naccent=\"#7dcfff\"\n")
    send("select")
    st = matches(2)
    assert "你好" not in json.dumps(st, ensure_ascii=False)
    if shots:
        s.shot(shots / "fcitx-commit.png")
    send("erase")
    matches(3)
    send("erase")
    matches(5)
    s.ses("close")
    s.wait(lambda st: not st["keyboardFocus"] and not st["launcher"], "editor released")
    keyboard.stdin.close()
    assert keyboard.wait(timeout=3) == 0
    s.stop()
    print("Real Fcitx5/Rime preedit, search, candidate commit, deletion and focus release OK")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, default=Path("target/release/ses"))
    parser.add_argument("--fcitx", type=Path, default=Path(shutil.which("fcitx5") or "fcitx5"))
    parser.add_argument("--shots", type=Path)
    parser.add_argument("--nested", action="store_true")
    parser.add_argument("--shuangpin", action="store_true")
    args = parser.parse_args()
    with Session(args.binary) as session, ExitStack() as stack:
        exercise(session, args.fcitx.resolve(strict=True), args.shots, args.nested, stack, args.shuangpin)
