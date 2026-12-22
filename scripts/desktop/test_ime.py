"""A real zwp_input_method_v2 peer on a new private Sway socket."""
import argparse
from pathlib import Path
import select
import subprocess
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from headless import Session, until
from test_clipboard import CONFIG as CLIPS, copy

CONF = """
[bar]
left = ["launcher"]
center = []
right = []
[modules]
notifications = false
[launcher]
history = false
"""


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, default=Path("target/release/ses"))
    parser.add_argument("--ime", type=Path, default=Path("target/debug/examples/test-ime"))
    parser.add_argument("--shots", type=Path)
    args = parser.parse_args()
    with Session(args.binary) as s:
        s.seat()
        s.env["XDG_DATA_DIRS"] = str(s.root / "empty")
        apps = s.root / "data/applications"
        apps.mkdir(parents=True)
        for i, name in enumerate(["天蓝", "计算器", "日历"]):
            (apps / f"test{i}.desktop").write_text(
                f"[Desktop Entry]\nType=Application\nName={name}\nExec=ses-test-unavailable\n")
        with subprocess.Popen([args.ime.resolve(strict=True), s.root / s.env["WAYLAND_DISPLAY"]],
                              stdin=subprocess.PIPE, stdout=subprocess.PIPE, env=s.env,
                              cwd=s.root, text=True) as peer:
            def exchange(command="state"):
                peer.stdin.write(command + "\n")
                peer.stdin.flush()
                if not select.select([peer.stdout], [], [], 3)[0]:
                    raise RuntimeError("no IME handshake")
                return tuple(map(int, peer.stdout.readline().split()))

            def state(count):
                return s.wait(lambda st: st["keyboardFocus"] and
                              (st.get("launcher") or {}).get("count") == count, f"{count} matches")
            try:
                assert exchange() == (0, 0)
                s.start("--fixed-time", "--read-only", config=CONF)
                s.ses("open", "launcher")
                state(3)
                until(lambda: exchange() == (1, 0), message="text input activated")
                frames = s.ses("stats")["frames"]
                exchange("preedit")
                s.wait(lambda st: st["frames"] > frames, "inline preedit")
                state(3)
                if args.shots:
                    args.shots.mkdir(parents=True, exist_ok=True)
                    s.shot(args.shots / "ime-preedit.png")
                exchange("commit")
                until(lambda: exchange() == (1, 3), message="CJK commit")
                state(1)
                exchange("replace")
                until(lambda: exchange() == (1, 6), message="byte-based replacement")
                state(1)
                if args.shots:
                    s.shot(args.shots / "ime-commit.png")
                exchange("clear")
                until(lambda: exchange() == (1, 0), message="clear")
                state(3)
                s.ses("open", "power")
                until(lambda: exchange()[0] == 0, message="IME disabled outside search")
                s.ses("open", "launcher")
                state(3)
                until(lambda: exchange() == (1, 0), message="fresh editor state")
                s.ses("close")
                until(lambda: exchange()[0] == 0, message="IME disabled on close")
                s.stop()

                # Test in a second, disposable, writable daemon. The IME may
                # commit characters but must not receive the clipboard query.
                s.start("--fixed-time", config=CLIPS)
                s.wait(lambda st: st["clipboard"]["listening"], "private data-control ready")
                copy(s, "蓝色".encode())
                s.wait(lambda st: st["clipboard"]["count"] == 1, "first selection")
                copy(s, "白色".encode())
                s.wait(lambda st: st["clipboard"]["count"] == 2, "second selection")
                s.ses("open", "clipboard")
                until(lambda: exchange() == (1, 0), message="private editor ready")
                exchange("commit")
                s.wait(lambda st: st["clipboard"]["matches"] == 1, "private CJK search")
                assert exchange() == (1, 0), "clipboard query leaked into surrounding text"
                s.key("F2")
                until(lambda: exchange()[0] == 0, message="IME released on privacy")
                s.wait(lambda st: not st["clipboard"]["listening"], "no privacy listener")
                s.config.write_text(CLIPS.replace("historyLimit=4", "historyLimit=2"))
                s.ses("reload")
                s.wait(lambda st: st["clipboard"]["privacy"] and not st["clipboard"]["listening"],
                       "manual pause survives a setting change")
                s.stop()
            finally:
                peer.stdin.close()
                assert peer.wait(timeout=3) == 0
    print("Wayland input-method-v2 → text-input-v3 preedit, UTF-8 commit, replacement and release OK")


if __name__ == "__main__":
    main()
