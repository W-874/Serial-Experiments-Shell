"""Check tray rule lifetimes and queue recovery on a disposable session bus."""
import argparse
import asyncio
from pathlib import Path

from dbus_next.constants import NameFlag, RequestNameReply

import test_tray as tray
from headless import Session

APP = "org.example.Scoped"
HOST = "RegisterStatusNotifierHost"
OTHER = tray.FDO + "Watcher"


async def flush(bus):
    # Flush all traffic from this peer through the daemon, even if the SES
    # watcher is still waiting for a deliberately withheld RPC result.
    await tray.rpc(bus, "ListNames", interface=tray.DBUS)


async def unrelated(bus):
    # More than twice the bounded signal queue, all unrelated to SNI.
    name = "org.example.Unrelated"
    for _ in range(160):
        assert await bus.request_name(name, NameFlag.DO_NOT_QUEUE) == RequestNameReply.PRIMARY_OWNER
        await bus.release_name(name)


async def external(s, app):
    first = await tray.Peer.start(s)
    flags = NameFlag.ALLOW_REPLACEMENT | NameFlag.DO_NOT_QUEUE
    assert await first.bus.request_name(tray.WATCH, flags) == RequestNameReply.PRIMARY_OWNER
    first.listing = [APP]
    first.hold = HOST
    await asyncio.to_thread(s.start, "--fixed-time", config=tray.CONFIG)
    await asyncio.wait_for(first.holding.wait(), 5)
    await unrelated(first.bus)
    first.flush()
    await tray.status(s, status="ready", count=1, icons=1)
    assert first.calls[HOST] == first.calls["Get"] == 1, first.calls
    print("Unrelated ownership bursts did not re-register or refresh the host")

    # Interleave actual membership traffic with a stale initial listing.
    # Membership overflow needs a second snapshot on the same host. A
    # simultaneous properties overflow must not release the watcher.
    second = await tray.Peer.start(s)
    second.hold = "Get"
    flags = NameFlag.REPLACE_EXISTING | NameFlag.DO_NOT_QUEUE
    assert await second.bus.request_name(tray.WATCH, flags) == RequestNameReply.PRIMARY_OWNER
    await asyncio.wait_for(second.holding.wait(), 5)
    await tray.status(s, count=0)
    second.listing = [APP]
    for _ in range(10):
        for _ in range(16):
            second.announce(APP)
            second.announce(APP, remove=True)
            app.signal("NewTitle")
        await flush(app.bus)
        await flush(second.bus)
    second.announce(APP)
    await flush(app.bus)
    await flush(second.bus)
    second.flush()
    await tray.status(s, count=1, icons=1)
    assert second.calls[HOST] == 1 and second.calls["Get"] == 2, second.calls
    assert not await tray.owners(app.bus, first.host[0])
    await first.close()
    await second.close()
    print("Overflow re-read the authoritative listing without restarting the host")


async def local(s, app):
    owner, = await tray.wait_owner(app.bus, OTHER, present=True)
    assert await tray.owners(app.bus) == [owner]
    state = await tray.status(s, status="ready", count=0)
    baseline = state["services"]["matches"]

    async def check(count, extra):
        await asyncio.to_thread(s.wait, lambda st: (
            st["services"]["tray"]["count"] == count
            and st["services"]["matches"] == baseline + extra
            and not st["services"]["calls"]
        ), f"{count} items and {extra} dynamic matches")
        assert await tray.owners(app.bus) == [owner]

    for invalid in ("org.example.Missing", "org.example.Bad',arg0='org.example.Injected"):
        await tray.rpc(app.bus, tray.REGISTER, "s", [invalid], error=True)
    await check(0, 0)
    await tray.rpc(app.bus, tray.REGISTER, "s", [APP])
    await check(1, 1)
    await tray.rpc(app.bus, tray.REGISTER, "s", [APP])
    await tray.rpc(app.bus, tray.REGISTER, "s", [tray.DEFAULT])
    await tray.rpc(app.bus, HOST, "s", [APP])
    await check(1, 1)
    await app.bus.release_name(APP)
    await check(0, 0)

    # A path-only registration belongs to the unique sender. Losing the
    # alias above did not disconnect that client.
    await tray.rpc(app.bus, tray.REGISTER, "s", [tray.DEFAULT])
    await check(1, 1)
    app.hold = "GetAll"
    app.signal("NewTitle")
    await asyncio.wait_for(app.holding.wait(), 5)
    for _ in range(10):
        for _ in range(32):
            app.signal("NewIcon")
        await flush(app.bus)
    app.status("NeedsAttention")
    await flush(app.bus)
    app.flush()
    await tray.status(s, count=1, attention=1)
    await check(1, 1)
    await app.close()
    await tray.status(s, count=0)
    await asyncio.to_thread(s.wait, lambda st: st["services"]["matches"] == baseline,
                            "released unique sender match")
    print("Duplicate paths, simultaneous item and host, alias loss and unique owner exit OK")


async def exercise(s):
    daemon = tray.private_session_bus(s)
    s.env["XDG_DATA_DIRS"] = str(s.root / "empty")
    app = await tray.Peer.start(s, name=APP)
    await external(s, app)
    await local(s, app)
    # No fixture clients are left on this private bus. Restart the bus
    # itself and require a new host that can accept fresh registrations.
    daemon.terminate()
    daemon.wait(timeout=4)
    await tray.status(s, status="unavailable", count=0)
    await asyncio.to_thread(s.wait, lambda st: (
        not st["services"]["matches"] and not st["services"]["connections"]
        and st["services"]["reconnects"] == 1
    ), "session bus reconnect scheduled")
    tray.private_session_bus(s)
    fresh = await tray.Peer.start(s, name=APP)
    await tray.status(s, status="ready", count=0)
    owner, = await tray.owners(fresh.bus)
    assert await tray.owners(fresh.bus, OTHER) == [owner]
    await tray.rpc(fresh.bus, tray.REGISTER, "s", [APP])
    await tray.status(s, count=1, icons=1)
    await asyncio.to_thread(s.change, tray.OFF)
    await tray.status(s, status="disabled", count=0)
    await asyncio.to_thread(s.wait, lambda st: st["services"]["matches"] == 0,
                            "no residual tray matches")
    for name in (tray.WATCH, OTHER):
        await tray.wait_owner(fresh.bus, name, present=False)
    await fresh.close()
    await asyncio.to_thread(s.stop)
    print("Watcher recovered after a private session bus restart and released all names")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, default=Path("target/release/ses"))
    parser.add_argument("--shots", type=Path)
    args = parser.parse_args()
    with Session(args.binary) as session:
        asyncio.run(exercise(session))
