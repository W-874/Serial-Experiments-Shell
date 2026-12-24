"""MPRIS black-box tests. All players, inputs, sockets and files are private.

Run from the repository in the test dev shell after building SES and test-seat.
The performance harness can reuse private_session_bus() and start_player().
"""
import argparse
import asyncio
import json
from pathlib import Path
import socket
import sys
import time
import wave

from dbus_next import Message, MessageType, Variant
from dbus_next.aio import MessageBus
from dbus_next.constants import RequestNameReply
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from headless import Session, until


ROOT = "org.mpris.MediaPlayer2"
PLAYER = ROOT + ".Player"
PROPS = "org.freedesktop.DBus.Properties"
PATH = "/org/mpris/MediaPlayer2"
MARKER = "SES_TEST_PRIVATE"
MEDIA_ONLY = """
[bar]
left = []
right = []
[modules]
audio = false
microphone = false
brightness = false
network = false
bluetooth = false
battery = false
notifications = false
"""


def _address(s):
    # Refuse any inherited address, including a host session forwarded through
    # an environment variable. This test owns its socket below Session.root.
    if s.root != Path(s.tempdir.name) or s.env["XDG_RUNTIME_DIR"] != str(s.root):
        raise RuntimeError("expected a disposable Session")
    return f"unix:path={s.root}/media-bus"


def private_session_bus(s):
    address = _address(s)
    config = s.root / "media-dbus.conf"
    # No service directories or auto-activated desktop components.
    config.write_text(f"""<busconfig>
  <type>session</type><listen>{address}</listen><auth>EXTERNAL</auth>
  <policy context="default">
    <allow own="*"/>
    <allow send_destination="*"/><allow receive_sender="*"/>
  </policy>
</busconfig>""")
    daemon = s.spawn("dbus-daemon", "--nofork", "--nopidfile", f"--config-file={config}")
    s.socket("media-bus", daemon)
    s.env["DBUS_SESSION_BUS_ADDRESS"] = address
    return daemon


def start_player(s, *, paused=False, seconds=1200):
    """Start real mpv + mpv-mpris on the private bus with silent local PCM."""
    if s.env.get("DBUS_SESSION_BUS_ADDRESS") != _address(s) or not (s.root / "media-bus").is_socket():
        raise RuntimeError("start the private Session bus before mpv")
    plugin = Path(s.env["SES_TEST_MPRIS_PLUGIN"]).resolve(strict=True)
    first, second = (s.root / f"SES test {i}.wav" for i in (1, 2))
    if not first.exists():
        with wave.open(str(first), "wb") as stream:
            stream.setparams((1, 2, 8000, 0, "NONE", ""))
            silent = bytes(16_000)
            for _ in range(seconds):
                stream.writeframesraw(silent)
        second.hardlink_to(first)
    s.mpv_socket = s.root / f"mpv-{len(s.children)}.sock"
    proc = s.spawn("mpv", "--no-config", "--no-terminal", "--stop-screensaver=no",
                   "--ao=null", "--no-video", "--audio-display=no", "--loop-playlist=inf",
                   "--pause=yes" if paused else "--pause=no", f"--script={plugin}",
                   f"--input-ipc-server={s.mpv_socket}", first, second)
    s.socket(s.mpv_socket.name, proc)
    until(lambda: mpv_property(s, "duration"), message="mpv loaded private PCM")
    return proc


def mpv_property(s, name):
    """Independent confirmation over only this test player's private IPC."""
    with socket.socket(socket.AF_UNIX) as conn:
        conn.settimeout(3)
        conn.connect(str(s.mpv_socket))
        conn.sendall(json.dumps({"command": ["get_property", name], "request_id": 1}).encode() + b"\n")
        with conn.makefile() as stream:
            for line in stream:
                msg = json.loads(line)
                if msg.get("request_id") == 1:
                    return msg.get("data")
    raise RuntimeError("mpv closed the private IPC channel")


def isolated(s, *args):
    s.seat()
    s.swaymsg("seat seat0 cursor set 100 500")
    s.env.update(DBUS_SYSTEM_BUS_ADDRESS=f"unix:path={s.root}/unused-system",
                 PULSE_SERVER=f"unix:{s.root}/unused-pulse")
    private_session_bus(s)
    s.start(*args, config=MEDIA_ONLY)
    s.ses("open", "hub")
    s.wait(lambda st: st["keyboardFocus"] and st["outputs"][0]["panel"], "mapped hub")


def metadata(index, art="https://example.invalid/never-fetch"):
    return Variant("a{sv}", {
        "mpris:trackid": Variant("o", f"/test/track/{index}"),
        "mpris:length": Variant("x", 200_000_000),
        "mpris:artUrl": Variant("s", art),
        "xesam:title": Variant("s", f"线路 {index}  記憶の音 🎵  Long track — {MARKER}"),
        "xesam:artist": Variant("as", ["測試", "Signal"]),
        "xesam:album": Variant("s", "私有测试夹具"),
    })


class Fixture:
    """Controllable MPRIS endpoint. Delay or reject replies on the real wire."""
    def __init__(self, suffix, *, playing=False, art=None):
        self.name = f"{ROOT}.{suffix}"
        self.values = {
            "PlaybackStatus": Variant("s", "Playing" if playing else "Paused"),
            "Rate": Variant("d", 1.0), "Position": Variant("x", 24_000_000),
            "Metadata": metadata(1, art) if art else metadata(1),
            **{k: Variant("b", True) for k in (
                "CanControl", "CanPlay", "CanPause", "CanGoNext", "CanGoPrevious", "CanSeek")},
        }
        self.reads = 0
        self.writes = []
        self.hold = self.deny = None
        self.held = []
        self.wrong_owner = False

    async def start(self, s):
        self.bus = await MessageBus(bus_address=_address(s)).connect()
        self.bus.add_message_handler(self.handle)
        reply = await self.bus.request_name(self.name)
        assert reply == RequestNameReply.PRIMARY_OWNER
        return self

    async def stop(self):
        self.bus.disconnect()
        await self.bus.wait_for_disconnect()

    def change(self, invalid=(), **fields):
        self.values.update(fields)
        self.bus.send(Message.new_signal(PATH, PROPS, "PropertiesChanged", "sa{sv}as",
                                         [PLAYER, fields, list(invalid)]))

    def flush(self, *, keep=False):
        if not keep:
            self.hold = None
        for reply in self.held:
            self.bus.send(reply)
        self.held.clear()

    def handle(self, msg):
        if msg.message_type != MessageType.METHOD_CALL or msg.path != PATH:
            return None
        self.wrong_owner |= msg.destination != self.bus.unique_name
        method = msg.member
        if msg.interface == PROPS:
            self.reads += 1
            if method == "Get" and msg.body == [ROOT, "Identity"]:
                reply = Message.new_method_return(msg, "v", [Variant("s", MARKER)])
            elif method == "Get" and msg.body == [PLAYER, "Position"]:
                reply = Message.new_method_return(msg, "v", [self.values["Position"]])
            elif method == "GetAll" and msg.body == [PLAYER]:
                reply = Message.new_method_return(msg, "a{sv}", [self.values.copy()])
            else:
                return None
        elif msg.interface == PLAYER:
            self.writes.append((method, msg.signature, msg.body))
            if method == self.deny:
                return Message.new_error(msg, "org.freedesktop.DBus.Error.AccessDenied", MARKER)
            if method in ("Play", "Pause"):
                self.change(PlaybackStatus=Variant("s", "Playing" if method == "Play" else "Paused"))
            elif method in ("Next", "Previous"):
                self.values["Position"] = Variant("x", 0)
                self.change(Metadata=metadata(2 if method == "Next" else 1))
            elif method == "SetPosition":
                self.values["Position"] = Variant("x", msg.body[1])
                self.bus.send(Message.new_signal(PATH, PLAYER, "Seeked", "x", [msg.body[1]]))
            else:
                return None
            reply = Message.new_method_return(msg)
        else:
            return None
        if self.hold == method:
            self.held.append(reply)
            return True
        return reply


def wait_media(s, *, playing=None, **fields):
    def check(st):
        media = st["services"]["media"]
        if media["hasTrack"]:
            panel = st["outputs"][0]["panel"]
            if not panel or (panel["x"], panel["y"], panel["width"]) != (323, 26, 720):
                return False
        if playing is not None and (st["playing"] != playing or st["timers"]["progress"] != playing):
            return False
        return all(media[k] == v for k, v in fields.items())
    return s.wait(check, f"media conditions {fields}, playing={playing}")


def shot(s, directory, name):
    if directory:
        directory.mkdir(parents=True, exist_ok=True)
        s.swaymsg("seat seat0 cursor set 100 500")
        s.shot(directory / f"{name}.png")


def assert_cover(s, rgb):
    path = s.root / "check-cover.png"
    s.shot(path)
    with Image.open(path) as frame:
        sample = frame.getpixel((323 + 54, 26 + 55))[:3]
        assert all(abs(actual - expected) <= 2 for actual, expected in zip(sample, rgb)), sample


def assert_redacted(s):
    assert MARKER not in json.dumps(s.ses("stats"))
    daemon_log = next(log for proc, log in s.children if proc is s.daemon)
    assert MARKER not in daemon_log.read_text(errors="replace")


async def delayed_reads(s, wait):
    # A player can advertise seeking before the decoder knows its duration.
    # The first reply is already in flight when the missing field becomes
    # available. No further property change is emitted in this case.
    opening = Fixture("opening", playing=True)
    opening.values["Metadata"].value.pop("mpris:length")
    opening.hold = "GetAll"
    await opening.start(s)
    await asyncio.to_thread(until, lambda: bool(opening.held))
    opening.values["Metadata"] = metadata(1)
    opening.flush(keep=True)
    await wait(status="ready", count=1, playing=True, canSeek=False)
    await asyncio.to_thread(until, lambda: bool(opening.held), timeout=2,
                            message="one follow-up for incomplete startup metadata")
    opening.flush()
    await wait(playing=True, canSeek=True)
    assert opening.reads == 3 and not opening.writes
    await opening.stop()
    await wait(status="unavailable", count=0)

    # A live stream may never have a duration. Never keep polling it.
    live = Fixture("live", playing=True)
    live.values["Metadata"].value.pop("mpris:length")
    await live.start(s)
    await wait(status="ready", count=1, playing=True, canSeek=False)
    await asyncio.to_thread(until, lambda: live.reads >= 3)
    await asyncio.sleep(0.6)
    await wait(playing=True, canSeek=False)
    assert live.reads == 3 and not live.writes
    await live.stop()
    await wait(status="unavailable", count=0)

    # Identity is optional. Other properties and controls must be usable
    # while the pending label still has no reply.
    slow = Fixture("slow_identity", playing=True)
    slow.hold = "Get"
    await slow.start(s)
    await asyncio.to_thread(until, lambda: bool(slow.held))
    await asyncio.to_thread(until, lambda: s.ses("stats")["services"]["media"]["canSeek"],
                            timeout=2, message="playback independent of Identity")
    for i in range(32):
        slow.change(CanSeek=Variant("b", i % 2 == 0))
    await wait(count=1, playing=True, canSeek=False)
    assert slow.reads == 2
    slow.flush()
    await slow.stop()
    await wait(status="unavailable", count=0)

    # The first GetAll captured the original 1/Playing snapshot. Keep any
    # retries blocked so a rapid burst must converge using just the deltas.
    stream = Fixture("stream", playing=True)
    stream.hold = "GetAll"
    await stream.start(s)
    await asyncio.to_thread(until, lambda: bool(stream.held))
    for i in range(2, 26):
        stream.change(Metadata=metadata(i), CanSeek=Variant("b", i % 2 == 0))
    stream.change(PlaybackStatus=Variant("s", "Paused"), Position=Variant("x", 8_000_000))
    stream.flush(keep=True)
    await wait(status="ready", count=1, playing=False, canSeek=False)
    await asyncio.sleep(0.5)
    assert stream.reads == 2 and not stream.held

    # This time a property is explicitly invalidated. A late snapshot may
    # not briefly restore the old track before the new response arrives.
    stream.change(PlaybackStatus=Variant("s", "Playing"))
    await asyncio.to_thread(until, lambda: bool(stream.held))
    for i in range(26, 43):
        stream.change(Metadata=metadata(i), CanSeek=Variant("b", i % 2 == 0))
    await wait(status="ready", canSeek=True)
    assert stream.reads == 3 and len(stream.held) == 1
    stream.values.update(PlaybackStatus=Variant("s", "Stopped"), Metadata=Variant("a{sv}", {}))
    stream.change(invalid=["Metadata", "PlaybackStatus"])
    await wait(status="loading", hasTrack=False)
    stream.flush(keep=True)
    await asyncio.to_thread(until, lambda: bool(stream.held))
    await wait(status="loading", hasTrack=False)
    stream.flush()
    await wait(status="unavailable", hasTrack=False)
    assert stream.reads == 4
    await stream.stop()

    # Reacquiring a name on the same connection reuses the unique bus name.
    # A response from before the release must still fail its request token.
    returning = Fixture("reacquire", playing=True)
    returning.hold = "GetAll"
    await returning.start(s)
    await asyncio.to_thread(until, lambda: bool(returning.held))
    await returning.bus.release_name(returning.name)
    returning.hold = None
    returning.values.update(PlaybackStatus=Variant("s", "Paused"), CanSeek=Variant("b", False))
    acquired = await returning.bus.request_name(returning.name)
    assert acquired == RequestNameReply.PRIMARY_OWNER
    await wait(status="ready", count=1, playing=False, canSeek=False)
    returning.flush()
    await asyncio.sleep(0.15)
    await wait(status="ready", count=1, playing=False, canSeek=False)
    await returning.stop()
    await wait(status="unavailable", count=0)


async def pending_seeks(s, wait, music):
    before = len(music.writes)
    music.hold = "SetPosition"
    s.click(519, 105)
    await asyncio.to_thread(until, lambda: bool(music.held))
    s.click(564, 105)
    s.click(474, 105)
    # Only the count changes. The pinned player's final drag value must
    # survive another player's appearance and disappearance.
    extra = await Fixture("unselected").start(s)
    await wait(count=3, playing=True, feedback="applying")
    await extra.stop()
    await wait(count=2, playing=True, feedback="applying")
    music.flush()
    await wait(feedback="success")
    assert music.writes[before:] == [
        ("SetPosition", "ox", ["/test/track/1", 100_000_000]),
        ("SetPosition", "ox", ["/test/track/1", 50_000_000]),
    ]
    assert not extra.writes

    # Changing the selected track must cancel that same queued gesture,
    # even when the old call completes on the still-live connection.
    music.hold = "SetPosition"
    s.click(519, 105)
    await asyncio.to_thread(until, lambda: bool(music.held))
    s.click(474, 105)
    await wait(feedback="applying")
    music.change(Metadata=metadata(4), Position=Variant("x", 0))
    await wait(feedback="idle")
    music.flush()
    await asyncio.sleep(0.15)
    assert len(music.writes) == before + 3
    s.click(474, 105)
    await wait(feedback="success")
    assert music.writes[-1] == ("SetPosition", "ox", ["/test/track/4", 50_000_000])


async def exercise_fixture(s, shots):
    async def wait(**fields):
        stats = await asyncio.to_thread(wait_media, s, **fields)
        # An owner or track replacement can reach diagnostics before the
        # compositor gives the panel its next frame. Input is intentionally
        # ignored during that interval to avoid controlling the wrong player.
        if stats["services"]["media"]["hasTrack"]:
            await asyncio.sleep(0.05)
        return stats

    # All pointer coordinates fall inside the SES-04 player of this private
    # 1366x768 output. Keep the calendar enabled for the two-column layout.
    await wait(status="unavailable", count=0, playing=False, hasTrack=False)
    shot(s, shots, "fixture-no-player")
    await delayed_reads(s, wait)
    art = s.root / "test cover.png"
    Image.new("RGB", (64, 48), (43, 101, 139)).save(art)
    music = await Fixture("music", art=art.as_uri()).start(s)
    await wait(status="ready", count=1, hasArt=True, hasTrack=True, canSeek=True, playing=False)
    assert_cover(s, (43, 101, 139))
    shot(s, shots, "fixture-local-art")
    s.click(608, 65)
    await wait(playing=True, feedback="success")
    assert music.writes[-1][0] == "Play"
    s.swaymsg("seat seat0 cursor set 100 500")
    await asyncio.sleep(0.6)
    reads, initial = music.reads, s.ses("stats")
    await asyncio.sleep(2.2)
    assert music.reads == reads, "progress must not poll the player"
    assert s.ses("stats")["frames"] > initial["frames"]
    s.click(608, 65)
    await wait(playing=False, feedback="success")
    assert music.writes[-1][0] == "Pause"
    s.click(647, 65)
    await wait(hasArt=False, feedback="idle")
    assert music.writes[-1][0] == "Next"
    s.click(569, 65)
    await asyncio.to_thread(until, lambda: music.writes[-1][0] == "Previous")
    await wait(feedback="idle")
    s.click(519, 105)
    await wait(feedback="success")
    assert music.writes[-1] == ("SetPosition", "ox", ["/test/track/1", 100_000_000])
    jpg = s.root / "art 測試.jpg"
    Image.new("RGB", (96, 96), (131, 79, 97)).save(jpg, quality=100)
    music.change(Metadata=metadata(1, jpg.as_uri()))
    await wait(hasArt=True)
    assert_cover(s, (131, 79, 97))
    music.change(CanControl=Variant("b", False))
    await wait(canSeek=False)
    before = len(music.writes)
    s.click(608, 65)
    s.click(519, 105)
    await asyncio.sleep(0.15)
    assert len(music.writes) == before
    music.values["CanControl"] = Variant("b", True)
    music.change(invalid=["CanControl"])
    await wait(canSeek=True)
    music.deny = "Play"
    s.click(608, 65)
    await wait(feedback="denied", playing=False)
    assert_redacted(s)
    music.deny = None

    web = await Fixture("browser.instance123", playing=True).start(s)
    await wait(count=2, playing=True)
    s.click(460, 57)
    await wait(count=2, playing=False, pinned=True)
    shot(s, shots, "fixture-manual-player")
    # Restore automatic playback without writing to either remote player.
    s.click(460, 80)
    await wait(count=2, playing=True, pinned=False)
    assert len(music.writes) == before + 1 and not web.writes
    s.click(460, 57)
    await wait(count=2, playing=False, pinned=True)
    web.change(Metadata=metadata(3))
    s.click(608, 65)
    await wait(playing=True, feedback="success")
    assert not web.writes and music.writes[-1][0] == "Play"
    await pending_seeks(s, wait, music)
    # Leave the old connection alive to deliver a late reply and a stale
    # signal from a sender that no longer owns its well-known name.
    music.hold = "SetPosition"
    s.click(519, 105)
    await asyncio.to_thread(until, lambda: bool(music.held))
    before = len(music.writes)
    s.click(474, 105)
    await wait(feedback="applying")
    await music.bus.release_name(music.name)
    await wait(count=1, pinned=False)
    replacement = await Fixture("music").start(s)
    await wait(count=2)
    await web.stop()
    await wait(count=1, playing=False)
    music.flush()
    music.change(PlaybackStatus=Variant("s", "Playing"))
    await asyncio.sleep(0.2)
    await wait(count=1, playing=False, feedback="idle")
    assert len(music.writes) == before and not replacement.writes
    await music.stop()

    # A disappearing, unresponsive owner must not block other players.
    blocked = Fixture("delayed", playing=True)
    blocked.hold = "GetAll"
    await blocked.start(s)
    await asyncio.to_thread(until, lambda: bool(blocked.held))
    s.click(608, 65)
    await wait(playing=True, feedback="success")
    assert replacement.writes[-1][0] == "Play"
    blocked.change(PlaybackStatus=Variant("s", "Paused"), Position=Variant("x", 0))
    blocked.flush()
    await wait(count=2, playing=True)
    assert blocked.reads == 2
    await blocked.bus.release_name(blocked.name)
    await blocked.stop()
    await wait(count=1)
    assert not any(p.wrong_owner for p in (music, web, replacement, blocked))

    s.ses("close")
    s.wait(lambda st: not st["timers"]["progress"] and st["services"]["subscriptions"] == 0,
           "no media consumer after close")
    s.change(MEDIA_ONLY + "\n[services]\nreadOnly=true\n")
    s.ses("open", "hub")
    await wait(playing=True, canSeek=False)
    before = len(replacement.writes)
    s.click(608, 65)
    s.click(647, 65)
    await asyncio.sleep(0.2)
    assert len(replacement.writes) == before
    s.change(MEDIA_ONLY + "\nmedia=false\n")
    s.ses("open", "hub")
    await wait(status="disabled", playing=False)
    assert_redacted(s)
    await replacement.stop()
    print("Private D-Bus MPRIS lifecycle, control, progress, late replies and redaction OK")


async def mock_isolation(s):
    player = await Fixture("must_not_be_called").start(s)
    s.click(608, 65)
    s.click(647, 65)
    s.click(519, 105)
    await asyncio.sleep(0.2)
    assert player.reads == 0 and not player.writes
    await player.stop()
    print("Mock does not access a live MPRIS name on the private bus")


def exercise_mpv(s, shots):
    player = start_player(s, seconds=120)
    wait_media(s, status="ready", count=1, playing=True, canSeek=True)
    time.sleep(0.1)
    s.click(608, 65)
    until(lambda: mpv_property(s, "pause") is True, message="real mpv pause")
    wait_media(s, playing=False, feedback="success")
    s.click(519, 105)
    until(lambda: abs((mpv_property(s, "time-pos") or 0) - 60) < 1, message="real mpv seek")
    wait_media(s, feedback="success")
    shot(s, shots, "mpv-paused")
    for x, idx in [(647, 1), (569, 0)]:
        s.click(x, 65)
        until(lambda: mpv_property(s, "playlist-pos") == idx, message="real mpv track switch")
        wait_media(s, count=1, hasTrack=True, playing=False)
        time.sleep(0.2)
    s.click(608, 65)
    until(lambda: mpv_property(s, "pause") is False, message="real mpv resume")
    wait_media(s, playing=True)
    shot(s, shots, "mpv-playing")
    player.terminate()
    player.wait(timeout=5)
    wait_media(s, status="unavailable", count=0, playing=False)
    start_player(s, paused=True, seconds=120)
    wait_media(s, status="ready", count=1, playing=False)
    print("Real mpv with null output, private MPRIS commands and restart OK")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, default=Path("target/release/ses"))
    parser.add_argument("--shots", type=Path)
    args = parser.parse_args()
    with Session(args.binary) as s:
        isolated(s)
        asyncio.run(exercise_fixture(s, args.shots))
    with Session(args.binary) as s:
        isolated(s, "--mock")
        asyncio.run(mock_isolation(s))
    with Session(args.binary) as s:
        isolated(s)
        exercise_mpv(s, args.shots)


if __name__ == "__main__":
    main()
