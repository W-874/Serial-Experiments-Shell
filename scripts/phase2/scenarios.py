"""Boundary conditions checked both at capture and during offline review."""
if not __debug__:
    raise RuntimeError("Measurement validation requires Python assertions")

GROUPS = {
    "readonly": ("reader",),
    "full": ("bar", "playing", "paused", "closed"),
    "outputs": ("single", "dual", "unplugged"),
    "media": ("standalone-playing", "standalone-paused", "standalone-closed"),
    "recovery": ("churn",),
}


def validate(case, st):
    solo = case.startswith("standalone-") or case == "churn"
    hub = case in ("playing", "paused", "standalone-playing", "standalone-paused", "churn")
    progress = case in ("playing", "standalone-playing")
    bars = 0 if solo else 2 if case == "dual" else 1
    expected = [[1366, 768], [1536, 864]] if case == "dual" else [[1366, 768]]
    assert st["outputs"] == expected and st["bars"] == bars
    assert st["mode"] == ("readOnly" if case == "reader" else "native")
    assert st["hub"] == st["focused"] == hub
    assert st["surfaces"] == bars + 2 * int(hub)
    assert st["playing"] == st["timers"]["progress"] == progress
    assert st["timers"]["minute"] == (bars > 0)
    assert st["niri"] == st["niriListening"] == (case == "reader")
    assert st["subscriptions"] == (0 if solo else 5) + int(hub)
    assert st["connections"] == int(not solo or hub) + int(hub)
    if not solo:
        assert st["hardwareReady"]
    if hub:
        assert st["hasTrack"] and st["mediaCount"] == 1 and st["media"] == "ready"
    else:
        assert not st["hasTrack"] and st["media"] == "disabled"
    if not bars and not hub:
        assert not any(st["timers"].values()) and st["shmBytes"] == st["slots"] == st["matches"] == 0
