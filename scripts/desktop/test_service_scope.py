"""Verify service lifetimes on private Sway, Pulse and D-Bus instances only."""
import argparse
import asyncio
import json
import socket
import struct
import sys
import tempfile
from pathlib import Path

from dbus_next import Variant

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "devices"))
from private_bus import expect, private_system_bus
from test_power import Battery, CELL, DEVICE, DISPLAY, LOGIN, MANAGER, Logind, cell
from test_radios import BlueZ, NetworkManager
import test_audio as pulse
import test_media as media
import test_notifications as notices
import test_tray as tray
from test_observe import subscribe, update
from headless import until
from test_osd import PrivateSession, sandbox


def config(*right, roles=False, volume=97, agents=False, read_only=False, accent="#7dcfff"):
    return f"""
[bar]
left=[]
center=["clock"]
right={json.dumps(right)}
[modules]
notifications={json.dumps(roles)}
tray={json.dumps(roles)}
[theme]
accent="{accent}"
[services]
readOnly={json.dumps(read_only)}
volumeLimit={volume}
externalAgents={json.dumps(agents)}
"""


async def stable(s, subscriptions, connections):
    def settled(st):
        data = st["services"]
        return (data["subscriptions"] == subscriptions and data["connections"] == connections
                and not data["calls"] and not data["reconnects"]
                and (connections or data["matches"] == 0))

    return await asyncio.to_thread(s.wait, settled,
                                   f"{subscriptions} subscriptions, {connections} bus connections")


def audio_client(s):
    clients = json.loads(pulse.ctl(s, "--format=json", "list", "clients"))
    client, = [c for c in clients if c["properties"].get("application.name") == "SES"]
    return client["index"]


def start(s, sysfs):
    # Keep the production sysfs path and every service socket inside the
    # private mount namespace. No fallback to the login desktop is allowed.
    s.env["XDG_DATA_DIRS"] = str(s.root / "empty")
    s.config.write_text(config())
    s.daemon = s.spawn(*sandbox(s, sysfs, cli_peer=True), "--", "/ses", "daemon",
                       "--fixed-time", "--config", s.config)
    path = s.socket("ses-*/v1.events", s.daemon)
    s.wait(lambda st: st["firstFrameUs"], "sandboxed clock")
    # Obtain the child PID directly instead of inspecting the bwrap parent.
    with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as probe:
        probe.connect(str(path))
        pid, _, _ = struct.unpack("3i", probe.getsockopt(socket.SOL_SOCKET, socket.SO_PEERCRED, 12))
    assert pid > 0
    return Path("/proc") / str(pid)


def resume_fds(proc):
    count = 0
    for fd in (proc / "fdinfo").iterdir():
        try:
            info = dict(line.split(":", 1) for line in fd.read_text().splitlines() if ":" in line)
        except FileNotFoundError:
            continue
        # Linux exposes clockid, settime flags and interval for timerfds.
        if info.get("clockid", "").strip() == "0" and int(info.get("settime flags", "0"), 8) == 3:
            assert info["it_interval"].strip() == "(0, 0)", "periodic resume poll"
            count += 1
    return count


async def exercise(s, sysfs):
    system_bus = private_system_bus(s)
    media.private_session_bus(s)
    pulse.start(s)
    pulse.add_devices(s)
    battery = await Battery().start(s)
    battery.insert(CELL, cell(38, 48))
    network = await NetworkManager().start(s)
    bluetooth = await BlueZ().start(s)
    login = await Logind().start(s)
    notifier = await notices.Client.connect(s)
    item = await tray.Peer.start(s)
    player = await media.Fixture("Scope").start(s)
    change = lambda *args, **kwargs: asyncio.to_thread(s.change, config(*args, **kwargs))

    def no_driver():
        return len(list((proc / "task").iterdir())) == 1 and resume_fds(proc) == 0

    async def fallback(count):
        await asyncio.to_thread(until, lambda: resume_fds(proc) == count,
                                message=f"{count} nonperiodic clock listeners")

    try:
        device = sysfs / "synthetic"
        device.mkdir()
        (device / "type").write_text("raw\n")
        (device / "max_brightness").write_text("100\n")
        (device / "brightness").write_text("31\n")
        proc = await asyncio.to_thread(start, s, sysfs)
        await stable(s, 0, 0)
        assert no_driver() and not await tray.owners(item.bus) and not await notices.owners(notifier.bus)
        await change("audio")
        await expect(s, "audio", status="ready", outputs=2)
        await stable(s, 1, 0)
        await fallback(1)
        await change("brightness", read_only=True)
        await expect(s, "brightness", status="ready", percent=31, writable=False)
        await stable(s, 1, 0)
        await change("brightness")
        await expect(s, "brightness", status="ready", percent=31, writable=True)
        await stable(s, 1, 1)
        await fallback(0)
        await login.bus.release_name(LOGIN)
        await expect(s, "brightness", status="ready", writable=False)
        await fallback(1)
        await login.bus.request_name(LOGIN)
        await expect(s, "brightness", status="ready", writable=True)
        await fallback(0)
        # Removing the only writable backlight must stop logind observation,
        # while the sysfs subscription stays alive to see a future device.
        detached = device.rename(sysfs.parent / "detached")
        await expect(s, "brightness", status="unsupported", writable=False)
        await stable(s, 1, 0)
        detached.rename(device)
        await expect(s, "brightness", status="ready", writable=True)
        await stable(s, 1, 1)
        await change()
        await stable(s, 0, 0)

        with subscribe(s, "media") as reader:
            await asyncio.to_thread(update, reader, "media", hasTrack=True)
            await stable(s, 1, 1)
            await fallback(1)
            await change("tray", roles=True)
            await expect(s, "notifications", status="ready")
            await expect(s, "tray", status="ready")
            await stable(s, 3, 1)
            await tray.rpc(item.bus, tray.REGISTER, "s", [item.path])
            await notifier.notify()
            await expect(s, "tray", count=1)
            await expect(s, "notifications", count=1)
            owner, = await tray.owners(item.bus)
            assert [owner] == await notices.owners(notifier.bus)
            print("Clock-only, private audio, read-only backlight and session-only demand OK")

            bar = ("audio", "battery", "network", "bluetooth", "tray")
            await change(*bar, roles=True)
            for name in bar:
                await expect(s, name, status="ready")
            await stable(s, 7, 2)
            await asyncio.to_thread(s.add_monitor)
            await stable(s, 7, 2)
            await fallback(0)
            assert all(o["trayVisible"] == 1 for o in s.ses("stats")["outputs"])

            def observations():
                return (audio_client(s), battery.calls["EnumerateDevices"],
                        network.calls["GetManagedObjects"], bluetooth.calls["GetManagedObjects"],
                        item.calls["GetAll"], player.reads)

            before = observations()
            assert all(before[1:])
            await change(*bar, roles=True, accent="#96deff")
            await stable(s, 7, 2)
            assert observations() == before
            await change(*bar, roles=True, volume=56)
            await expect(s, "audio", status="ready", outputs=2)
            await stable(s, 7, 2)
            after = observations()
            assert after[0] != before[0] and after[1:] == before[1:]
            await change(*bar, roles=True, volume=56, agents=True)
            await expect(s, "network", status="ready")
            await expect(s, "bluetooth", status="ready")
            await stable(s, 7, 2)
            current = observations()
            assert current[:2] == after[:2] and current[4:] == after[4:]
            assert current[2:4] == (after[2] + 1, after[3] + 1)
            assert [owner] == await tray.owners(item.bus) == await notices.owners(notifier.bus)
            print("Two outputs share services. Theme, volume and agent edits stay scoped")

            # No property signal. Only a real owner-authenticated resume can
            # replace this cached observation. Never call a login service.
            battery.objects[DISPLAY][DEVICE]["Percentage"] = Variant("d", 87.0)
            login.signal(MANAGER, LOGIN + ".Manager", "PrepareForSleep", "b", [False])
            await expect(s, "battery", percent=87)
            await expect(s, "media", hasTrack=True)
            await expect(s, "notifications", count=1, active=1, popup=False)
            await expect(s, "tray", count=1)
            await stable(s, 7, 2)
            assert player.reads > before[5]
            assert [owner] == await tray.owners(item.bus) == await notices.owners(notifier.bus)

            # Take down the private daemon itself. Other services must
            # remain connected while the system link is in backoff.
            clients = (battery, network, bluetooth, login)
            private_audio = audio_client(s)
            for peer in clients:
                await peer.close()
            await expect(s, "battery", status="unavailable")
            await fallback(1)
            system_bus.terminate()
            system_bus.wait(timeout=4)
            await asyncio.to_thread(s.wait, lambda st: (
                st["services"]["connections"] == 1 and st["services"]["reconnects"] == 1
            ), "private system bus reconnect scheduled")
            assert [owner] == await tray.owners(item.bus) == await notices.owners(notifier.bus)
            await expect(s, "media", hasTrack=True)
            private_system_bus(s)
            for peer in clients:
                await peer.start(s)
            await expect(s, "battery", status="ready", percent=87)
            await expect(s, "network", status="ready")
            await expect(s, "bluetooth", status="ready")
            await stable(s, 7, 2)
            await fallback(0)
            assert audio_client(s) == private_audio
            assert [owner] == await tray.owners(item.bus) == await notices.owners(notifier.bus)
            print("Private system services and bus recovered without renewing Pulse or session names")
            await asyncio.to_thread(s.unplug)
            await change("tray", roles=True)
            await stable(s, 3, 1)
            await fallback(1)
            # These fixtures still exist on the private system bus. The last
            # consumer went away, so even logind must have been detached.
            assert not await has_extra_connection(battery, network, bluetooth, login)
            await change()
            await stable(s, 1, 1)
            for name in (tray.WATCH, tray.FDO + "Watcher", notices.NAME):
                await tray.wait_owner(item.bus, name, present=False)
            print("System bus detached without dropping the media observer or leaking names")
        await stable(s, 0, 0)
        await asyncio.to_thread(until, no_driver, message="final service worker teardown")
        await asyncio.to_thread(s.stop)
        assert not player.writes and not login.levels and not item.actions
        assert all(not peer.writes for peer in (battery, network, bluetooth, login))
    finally:
        await player.stop()
        for client in (item, notifier, login, bluetooth, network, battery):
            await client.close()


async def has_extra_connection(*fixtures):
    names, = await tray.rpc(fixtures[0].bus, "ListNames", interface=tray.DBUS)
    return {n for n in names if n.startswith(":")} - {peer.bus.unique_name for peer in fixtures}


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, default=Path("target/release/ses"))
    parser.add_argument("--shots", type=Path)
    args = parser.parse_args()
    with PrivateSession(args.binary) as session, tempfile.TemporaryDirectory(dir="/tmp") as root:
        sysfs = Path(root) / "backlight"
        sysfs.mkdir()
        asyncio.run(exercise(session, sysfs))
