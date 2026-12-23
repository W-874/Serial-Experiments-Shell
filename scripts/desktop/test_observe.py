"""Read-only SES IPC against disposable sockets and private Pulse fixtures."""
import argparse
import asyncio
from contextlib import contextmanager
import json
from pathlib import Path
from select import select
import socket
import subprocess
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from headless import Session, until
from devices import test_audio as pulse
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "devices"))
from private_bus import private_system_bus
from test_power import Battery, CELL, cell

CONF = """
[bar]
left=[]
center=["clock"]
right=[]
[modules]
notifications=false
network=false
"""


@contextmanager
def subscribe(s, name):
    process = subprocess.Popen([s.binary, "subscribe", name], env=s.env, cwd=s.root,
                               stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                               stderr=subprocess.PIPE, bufsize=0)
    try:
        yield process
    finally:
        if process.poll() is None:
            process.terminate()
        process.wait(timeout=4)
        process.stdout.close()
        process.stderr.close()


def update(proc, name, **properties):
    assert select([proc.stdout], [], [], 6)[0], "no snapshot"
    line = proc.stdout.readline()
    assert line and pulse.MARKER.encode() not in line, line
    value = json.loads(line)
    assert value["topic"] == name and value["status"] == "ready", value
    assert all(value[k] == expected for k, expected in properties.items()), value
    return value


def raw(s, message):
    path = s.root / ("ses-" + s.env["WAYLAND_DISPLAY"]) / "v1.events"
    with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as client:
        client.settimeout(4)
        client.connect(str(path))
        message = message if isinstance(message, bytes) else json.dumps(message).encode()
        client.sendall(message[:10])
        client.sendall(message[10:] + b"\n")
        return json.loads(client.recv(4096))


def idle(s):
    s.wait(lambda st: st["readers"] == 0 and st["services"]["subscriptions"] == 0,
           "queries release the last device consumer")


def protocol(s):
    base = {"v": 1, "op": "get", "topic": "battery", "requestId": 101}
    reply = raw(s, base)
    assert reply["v"] == 1 and reply["requestId"] == 101 and reply["ok"]
    assert reply["result"] == s.ses("get", "battery", "--json")
    for override, reason in [
        ({"v": 0}, "unsupported-version"),
        ({"v": 2}, "unsupported-version"),
        ({"topic": "clipboard"}, "invalid-topic"),
        ({"topic": "network"}, "disabled"),
        ({"exec": "exit"}, "invalid-frame"),
        ({"op": "set"}, "invalid-frame"),
    ]:
        reply = raw(s, {**base, **override})
        assert not reply["ok"] and reply["error"] == reason, reply
    assert raw(s, b"x"*1024)["error"] == "invalid-frame"
    assert "invalid-topic" in s.run(s.binary, "get", "clipboard", success=False)
    idle(s)


async def cold_battery(s):
    private_system_bus(s)
    battery = await Battery().start(s)
    try:
        battery.insert(CELL, cell(14.0, 28.0))
        s.start("--read-only", "--fixed-time", config=CONF)
        idle(s)
        response = await asyncio.to_thread(s.ses, "get", "battery", "--json")
        assert response["percent"] == 66 and response["health"] == 50, response
        idle(s)
        assert not battery.errors and not battery.writes
        s.stop()
    finally:
        await battery.close()


def run(binary):
    with Session(binary) as s:
        s.start("--mock", "--fixed-time", config=CONF)
        assert s.ses("get", "battery", "--json")["mode"] == "mock"
        protocol(s)
        stats = s.ses("stats")["services"]
        for key in ("network", "notifications", "power-profiles", "tray"):
            assert stats[key]["status"] == "disabled" and "count" not in stats[key], stats[key]
        shared = CONF + "audio=false\npower=false\npower-profiles=true\n"
        stats = s.change(shared)["services"]
        assert stats["audio"]["status"] == stats["session"]["status"] == "ready"
        assert stats["power-profiles"]["status"] == "ready"
        assert "disabled" in s.run(s.binary, "get", "audio", success=False)
        assert s.ses("get", "microphone")["status"] == "ready"
        stats = s.change(shared + "microphone=false\nlock=false\n")["services"]
        assert stats["audio"]["status"] == stats["session"]["status"] == "disabled"
        assert stats["connections"] == stats["subscriptions"] == 0
        s.stop()
        pulse.start(s)
        pulse.add_devices(s)
        s.start("--read-only", "--fixed-time", config=CONF)
        idle(s)
        unavailable = s.run(s.binary, "get", "battery", success=False)
        assert any(reason in unavailable for reason in ("unavailable", "error")), unavailable
        idle(s)
        result = s.ses("get", "audio")
        assert result["mode"] == "readOnly" and result["volume"] == 50, result
        assert "micVolume" not in result and pulse.MARKER not in json.dumps(result)
        idle(s)
        with subscribe(s, "audio") as audio, subscribe(s, "microphone") as mic:
            update(audio, "audio", volume=50, muted=False)
            update(mic, "microphone", micVolume=41)
            s.wait(lambda st: st["readers"] == 2 and st["services"]["subscriptions"] == 1,
                   "two topics share one Pulse connection")
            pulse.ctl(s, "set-sink-volume", "out_a", "37%")
            update(audio, "audio", volume=37)
            pulse.ctl(s, "set-source-mute", "in_a", "1")
            update(mic, "microphone", micOn=False)
            assert not select([audio.stdout, mic.stdout], [], [], 0.1)[0], "duplicate state"
            mic.stdout.close()
            assert mic.wait(timeout=3) == 0
            s.wait(lambda st: st["readers"] == 1, "closed consumer releases the CLI")
            s.change(CONF + "audio=false\n")
            assert audio.wait(timeout=4) != 0 and b"disabled" in audio.stderr.read()
        idle(s)
        s.change(CONF)
        with subscribe(s, "audio") as audio:
            update(audio, "audio", volume=37)
            # Abruptly lose this test daemon only. The next daemon clears
            # stale sockets and the CLI must receive another initial snapshot.
            s.daemon.kill()
            s.daemon.wait(timeout=4)
            s.daemon = s.spawn(s.binary, "daemon", "--config", s.config,
                               "--read-only", "--fixed-time")
            update(audio, "audio", volume=37)
            until(lambda: s.ses("stats")["readers"] == 1, message="reattached client")
            s.stop()
            assert audio.wait(timeout=4) == 0
        assert not list(s.root.glob("ses-*/v1.events"))
    with Session(binary) as s:
        asyncio.run(cold_battery(s))
    print("Read-only JSON, redaction, subscriptions, shared demand, reconnect and teardown OK")


if __name__ == "__main__":
    cli = argparse.ArgumentParser()
    cli.add_argument("--binary", type=Path, default=Path("target/release/ses"))
    run(cli.parse_args().binary)
