"""Run the three generated Nix examples without installing a user profile."""
import argparse
import asyncio
from pathlib import Path
import tomllib

import test_daily as daily


def profiles(root):
    # Only these exact fixtures, never an arbitrary user's generated config.
    themed = tomllib.loads(daily.DAILY)
    for key in ("background", "accent"):
        del themed["theme"][key]
    themed["theme"]["preset"] = "catppuccin-mocha"
    themed["compositor"] = {"adapter": "auto"}
    themed["launcher"]["terminal"] = ["foot", "--"]
    themed["clipboard"]["shortNumberFilter"] = "strict"
    expected = {
        "minimal": {"bar": {"left": [], "center": ["clock"], "right": []},
                    "modules": {"media": False, "calendar": False}},
        "panels": tomllib.loads((daily.ROOT / "examples/standalone.toml").read_text()),
        "daily": themed,
    }
    paths = {}
    for name, settings in expected.items():
        path = (root / f"{name}.toml").resolve(strict=True)
        if (not path.is_relative_to("/nix/store") or not path.is_file()
                or tomllib.loads(path.read_text()) != settings):
            raise RuntimeError(f"expected immutable example {name}")
        paths[name] = path
    return paths


def lightweight(s, files):
    daily.private_system_bus(s)
    daily.media.private_session_bus(s)
    daily.pulse.start(s)
    daily.pulse.add_devices(s)
    s.seat()
    s.env["XDG_DATA_DIRS"] = str(s.root / "empty")
    daily.start_desktop(s, files["minimal"])

    def idle(bar):
        def detached(st):
            output, = st["outputs"]
            return (bool(output["bar"]) == bar and output["surfaces"] == int(bar)
                    and not st["panel"] and not st["keyboardFocus"]
                    and not st["clipboard"]["listening"] and not st["niriListening"]
                    and not any(st["services"][k] for k in ("subscriptions", "matches", "connections", "calls"))
                    and len(list(Path(f"/proc/{s.daemon.pid}/task").iterdir())) == 1)
        return s.wait(detached, "idle example after XDG link change")

    def switch(name):
        link = s.config.with_suffix(".new")
        link.symlink_to(files[name])
        link.replace(s.config)  # replace the private link, never the store file

    idle(True)
    switch("panels")
    assert not any(idle(False)["timers"].values())
    assert daily.pulse.panel(s, "audio")["y"] == 0
    daily.pulse.expect(s, status="ready", outputs=2, inputs=2, volume=50)
    switch("minimal")
    assert idle(True)["fontReloads"] == 0


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, default=Path("target/debug/ses"))
    parser.add_argument("--profiles", type=Path, required=True)
    parser.add_argument("--shots", type=Path)
    args = parser.parse_args()
    files = profiles(args.profiles)
    with daily.PrivateSession(args.binary) as session:
        lightweight(session, files)
    print("Generated clock and panel profiles, XDG link changes and device release OK")
    for nested in (False, True):
        display = "niri" if nested else "sway"
        with daily.PrivateSession(args.binary) as session:
            asyncio.run(daily.compose(session, args.shots and args.shots / display, files["daily"], nested))
        print(f"Generated Mocha daily desktop on private {display} OK")
