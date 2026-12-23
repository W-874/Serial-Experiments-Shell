"""Native hardware shortcuts, OSD and ack ordering without access to host devices."""
import argparse
import asyncio
import json
from pathlib import Path
import tempfile

import test_osd as osd
import test_media as mpris
from test_observe import raw, idle
from test_power import Logind
from private_bus import expect
from headless import until


class Light(Logind):
    def __init__(self, path):
        super().__init__()
        self.path = path

    def dispatch(self, msg):
        response = super().dispatch(msg)
        assert msg.body[:2] == ["backlight", "synthetic"]
        self.path.write_text(f"{self.levels[-1]}\n")
        return response


def config(enabled=True):
    return osd.config(enabled=enabled).replace("media=false", "media=true") + """
[services]
volumeLimit=62
"""


def start(s, sysfs, *flags):
    # This is the same read-only sysfs mount and private network namespace
    # as test_osd. Only the fixture serving SetBrightness can change a file.
    s.config.write_text(config(False))
    cmd = osd.sandbox(s, sysfs, cli_peer=True)
    s.daemon = s.spawn(*cmd, "--", "/ses", "daemon", "--fixed-time",
                       "--config", s.config, *flags)
    s.socket("ses-*/v1.sock", s.daemon)
    idle(s)


async def key(s, name, expected="acknowledged", error=None):
    result = await asyncio.to_thread(s.run, s.binary, "key", name, "--json",
                                     success=error is None)
    if error:
        assert error in result, (name, result)
    else:
        assert json.loads(result) == {"key": name, "status": expected}, result


async def exercise(s, sysfs):
    device = sysfs / "synthetic"
    device.mkdir()
    (device / "type").write_text("raw\n")
    (device / "max_brightness").write_text("100\n")
    path = device / "brightness"
    path.write_text("31\n")
    s.env.update(LC_MESSAGES="C", XDG_DATA_DIRS=str(s.root / "empty"))
    osd.private_system_bus(s)
    osd.private_session_bus(s)
    osd.audio.start(s)
    osd.audio.add_devices(s)
    light = await Light(path).start(s)
    player = await mpris.Fixture("Hotkeys").start(s)
    try:
        await asyncio.to_thread(start, s, sysfs, "--mock")
        for name in ("brightness-up", "volume-up", "play-pause"):
            await key(s, name, "simulated")
        assert json.loads(s.run(s.binary, "get", "brightness"))["percent"] == 85
        s.stop()
        await asyncio.to_thread(start, s, sysfs, "--read-only")
        for name in ("brightness-up", "volume-up", "play-pause", "mic-mute"):
            await key(s, name, error="read-only")
        s.stop()
        assert not light.writes and not player.writes
        await asyncio.to_thread(start, s, sysfs)
        for name in ("shutdown", "lock", "wifi", "exec", "volume-up 100", "audio"):
            await key(s, name, error="invalid-key")
            reply = raw(s, {"v": 1, "requestId": 1, "op": "key", "topic": name})
            assert reply["error"] == "invalid-key"
        assert "unexpected argument" in s.run(s.binary, "key", "mute", "--output", "eDP-1", success=False)
        assert "missing key" in s.run(s.binary, "key", success=False)
        # Cold consumers must survive until the write reply, including a
        # brightness source whose initial snapshot precedes logind.
        await key(s, "volume-up")
        idle(s)
        assert json.loads(s.run(s.binary, "get", "audio"))["volume"] == 55
        await key(s, "brightness-up")
        idle(s)
        assert light.levels == [36]
        light.deny = "SetBrightness"
        await key(s, "brightness-down", error="denied")
        light.deny = None
        assert light.levels == [36]
        player.deny = "Next"
        await key(s, "next", error="denied")
        player.deny = None
        await key(s, "play-pause")
        await key(s, "next")
        await key(s, "previous")
        assert [m for m, _, _ in player.writes] == ["Next", "Play", "Next", "Previous"]
        assert not player.wrong_owner
        await player.stop()
        await key(s, "play-pause", error="unavailable")
        idle(s)
        print("Key allowlist, mock and read-only isolation, cold logind and MPRIS confirmations OK")

        await asyncio.to_thread(s.change, config())
        await expect(s, "audio", status="ready", volume=55, muted=False, micOn=True)
        await expect(s, "brightness", writable=True, percent=36)
        await key(s, "volume-up")
        osd.visible(s, "audio", 60)
        await key(s, "volume-up")
        osd.visible(s, "audio", 62)
        await key(s, "volume-up", expected="unchanged")
        osd.audio.ctl(s, "set-sink-volume", "out_a", "90%")
        await expect(s, "audio", volume=90)
        await key(s, "volume-up", expected="unchanged")
        await expect(s, "audio", volume=90)
        await key(s, "volume-down")
        await expect(s, "audio", volume=85)
        osd.audio.ctl(s, "set-sink-volume", "out_a", "62%")
        await expect(s, "audio", volume=62)
        await asyncio.gather(*(key(s, "volume-down") for _ in range(4)))
        osd.visible(s, "audio", 42)
        await key(s, "mute")
        osd.visible(s, "audio", 42, True)
        await key(s, "mic-mute")
        osd.visible(s, "microphone", 41, True)
        await key(s, "brightness-down")
        osd.visible(s, "brightness", 31)
        assert light.levels == [36, 31]
        await asyncio.to_thread(s.change, config().replace("audio=true", "audio=false"))
        await key(s, "mute", error="disabled")
        await key(s, "mic-mute")
        osd.visible(s, "microphone", 41, False)
        await asyncio.to_thread(s.change, config(False))
        idle(s)

        child = await asyncio.to_thread(mpris.start_player, s, paused=True, seconds=30)
        try:
            await key(s, "play-pause")
            await asyncio.to_thread(until, lambda: mpris.mpv_property(s, "pause") is False,
                                    message="mpv resumed via native key")
            await key(s, "next")
            await asyncio.to_thread(until, lambda: mpris.mpv_property(s, "playlist-pos") == 1,
                                    message="mpv next track")
            await key(s, "previous")
            await asyncio.to_thread(until, lambda: mpris.mpv_property(s, "playlist-pos") == 0,
                                    message="mpv previous track")
            await key(s, "play-pause")
            await asyncio.to_thread(until, lambda: mpris.mpv_property(s, "pause") is True,
                                    message="mpv paused")
        finally:
            child.terminate()
            child.wait(timeout=4)
        idle(s)
        assert not s.ses("stats")["keyboardFocus"]
        s.stop()
        print("Private shortcut bursts, limits, per-module guards, focus-free OSD and silent mpv OK")
    finally:
        await light.close()
        if player.bus.connected:
            await player.stop()


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, default=Path("target/release/ses"))
    args = parser.parse_args()
    with osd.PrivateSession(args.binary) as session, tempfile.TemporaryDirectory(dir="/tmp") as tree:
        asyncio.run(exercise(session, Path(tree)))
