"""Exercise only a synthetic, established Wi-Fi connection on a private bus."""
import argparse
import asyncio
from pathlib import Path

from dbus_next import Message, Variant as V
from private_bus import address, calls, open_panel, private_system_bus
from test_network_details import (
    ACTIVE, CARD, CONFIG, LINK, MANAGER, NM, OLD, OTHER, UUID, Manager,
    Session, activate, keys, state, until,
)


class Connected(Manager):
    def dispatch(self, msg):
        if (msg.interface, msg.member) == (NM, "DeactivateConnection"):
            assert msg.path == MANAGER and msg.signature == "o"
            assert msg.body == [LINK] and msg.body != [OLD]
            assert self.objects[LINK][ACTIVE]["Uuid"].value == UUID
            return Message.new_method_return(msg)
        return super().dispatch(msg)


async def select(s):
    await activate(s, 2)  # Current network
    await keys(s, "End", "Return")  # Disconnect opens a separate confirmation


async def confirm(s):
    await select(s)
    await keys(s, "End", "Return")


async def exercise(s):
    private_system_bus(s)
    s.seat()
    s.swaymsg("seat seat0 cursor set 100 500")
    nm = await Connected().start(s)
    try:
        nm.associate()
        s.start("--fixed-time", config=CONFIG)
        await open_panel(s, "network")
        await state(s, connected=True, saved=1, canDisconnect=True, editable=1)
        await select(s)
        await keys(s, "Escape", "Escape")
        assert not nm.calls["DeactivateConnection"]

        # A rejected method is not a successful disconnect. A changed link,
        # even without the PropertiesChanged signal, must fail preflight.
        nm.deny = "DeactivateConnection"
        await confirm(s)
        await state(s, connected=True, feedback="denied")
        nm.deny = None
        nm.objects[LINK][ACTIVE]["Uuid"] = V("s", OTHER)
        await confirm(s)
        await state(s, connected=True, feedback="stale")
        assert nm.calls["DeactivateConnection"] == 1
        nm.change(LINK, ACTIVE, Uuid=V("s", UUID), Devices=V("ao", [CARD, "/another"]))
        await state(s, canDisconnect=False)
        nm.change(LINK, ACTIVE, Devices=V("ao", [CARD]))
        await state(s, canDisconnect=True)

        # Never finish a delayed preflight after the panel loses ownership.
        nm.hold = "GetManagedObjects"
        await confirm(s)
        await asyncio.to_thread(until, lambda: bool(nm.held), message="disconnect preflight")
        s.ses("close")
        await state(s, canDisconnect=False)
        nm.flush()
        await open_panel(s, "network")
        await state(s, connected=True, canDisconnect=True, editable=1)
        assert nm.calls["DeactivateConnection"] == 1

        # Reply before signal. No optimistically cleared network.
        await confirm(s)
        await calls(nm, "DeactivateConnection", 2)
        await state(s, feedback="disconnecting", connected=True)
        nm.disassociate()
        await state(s, feedback="success", connected=False, saved=1, powered=True, vpn=True)

        # Signal before reply. Preserve the original active VPN and profile.
        nm.associate()
        await state(s, canDisconnect=True, connected=True, editable=1)
        nm.hold = "DeactivateConnection"
        await confirm(s)
        await calls(nm, "DeactivateConnection", 3)
        nm.disassociate()
        await state(s, connected=False, feedback="disconnecting")
        nm.flush()
        await state(s, connected=False, feedback="success", saved=1, vpn=True)

        await asyncio.to_thread(s.change, CONFIG + "\n[services]\nreadOnly=true\n")
        nm.associate()
        await open_panel(s, "network")
        await state(s, connected=True, saved=1, canDisconnect=False, editable=0)
        await activate(s, 2)
        await keys(s, "End", "Return")
        assert nm.calls["DeactivateConnection"] == 3
        assert all(w in ("GetPermissions", "DeactivateConnection") for w in nm.writes)
        print("Wi-Fi scoped disconnect, stale link, denial, cancel, ordering and read-only OK")
    finally:
        await nm.close()


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, default=Path("target/debug/ses"))
    session = Session(parser.parse_args().binary)
    session.env.update(DBUS_SYSTEM_BUS_ADDRESS=address(session),
                       DBUS_SESSION_BUS_ADDRESS=f"unix:path={session.root}/unused-session",
                       PULSE_SERVER=f"unix:{session.root}/unused-pulse")
    with session as s:
        asyncio.run(exercise(s))
