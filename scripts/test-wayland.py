"""Native black-box tests in a throwaway wlroots session and nested niri."""
import argparse
import json
import os
from pathlib import Path
import socket
import time

from headless import Session, until

# The original hub goldens include two simulated notifications. A daemon
# launched with empty settings now correctly starts without a provider.
HUB_FIXTURE = "[modules]\nnotifications=true"


def nearby_config():
    path = Path("fixtures/nearby.json").resolve(strict=True)
    return f'[extensions.nearby]\nenable=true\nsnapshot={json.dumps(str(path))}'


def panel(s, name, height=None, index=0):
    def match(st):
        area = st["outputs"][index]["panel"]
        if name is None:
            return st["panel"] is None and area is None and not st["keyboardFocus"]
        return (st["panel"] == name and st["keyboardFocus"] and area
                and (height is None or area["height"] == height))
    result = s.wait(match, f"panel {name}, h={height}")
    time.sleep(0.06)  # let the compositor map the last buffer before sending input
    return result


def grab(s, name):
    if args.shots:
        args.shots.mkdir(exist_ok=True, parents=True)
        s.shot(args.shots / f"{name}.png")


def navigate(s, label):
    s.click(683, 12)
    info = panel(s, "clock", 300)
    assert info["outputs"][0]["panel"] == dict(x=323, y=26, width=720, height=300, scale120=120)
    grab(s, label + "-hub")
    s.click(1085, 12)
    panel(s, "network", 224)
    grab(s, label + "-network")
    s.key("Tab", "Down", "Down", "Down")
    grab(s, label + "-keyboard")
    s.click(1038, 12)
    panel(s, "bluetooth", 224)
    s.key("Escape")
    panel(s, None)
    s.click(683, 12)
    panel(s, "clock")
    s.click(683, 12)
    panel(s, None)
    s.click(1038, 12)
    panel(s, "bluetooth")
    # Empty wallpaper has no focusable client. No desktop-wide click grab.
    s.click(400, 500)
    assert s.ses("stats")["auxiliary"] == 0
    s.ses("close")
    panel(s,None)
    print(label, "single-click switching, repeated click, outside click and Escape OK")


def focus(s):
    output = s.root / "received.txt"
    foot = s.spawn(
        "foot", "--config=/dev/null", "--title=SES-Native-Input",
        "sh", "-c", 'read -r word && printf %s "$word" > received.txt && sleep 600',
    )
    if "NIRI_SOCKET" in s.env:
        s.wait(lambda st: st["outputs"][0]["hasTitle"] and
               st["outputs"][0]["workspaces"] >= 2, "real focused title and workspace")
    else:
        until(lambda: "SES-Native-Input" in json.dumps(s.query("get_tree")), message="terminal")
    s.ses("open", "network")
    panel(s, "network")
    s.key("Tab", "Escape")
    panel(s, None)
    s.key("o", "k", "Return")
    until(lambda: output.is_file() and output.read_text() == "ok", message="restored keyboard focus")
    assert foot.poll() is None
    print("Terminal received keys after the panel closed")


def hotplug(s):
    assert "disabled" in s.run(s.binary, "open", "notifications", success=False)
    s.change(HUB_FIXTURE)
    assert s.ses("get", "notifications")["count"] == 2
    for scale, expected in [(1.25, 150), (1.5, 180), (2, 240), (1, 120)]:
        s.swaymsg(f"output HEADLESS-1 scale {scale}")
        s.wait(lambda st: (st["outputs"][0]["bar"] or {}).get("scale120") == expected, f"scale {scale}")
        s.ses("open", "hub")
        data = panel(s, "clock")["outputs"][0]
        assert data["panel"]["scale120"] == expected
        assert data["panel"]["y"] == data["bar"]["height"] == 26
        assert data["panel"]["x"] + data["panel"]["width"] <= data["width"]
        grab(s, f"sway-{expected}")
        if expected == 240:
            # At 683×384 logical pixels the calendar is below the player.
            before = s.ses("stats")["frames"]
            s.key("End", *(["Page_Down"] * 7))
            s.wait(lambda st: st["frames"] > before, "keyboard scroll into calendar")
            grab(s, "sway-240-scroll")
        s.ses("close")
        panel(s, None)
    s.add_monitor()
    s.change("[outputs.HEADLESS-2]\nright=['network','audio','battery','control-center','power']")
    s.ses("open", "control-center", "--output", "HEADLESS-2")
    info = panel(s, "control-center", 156, 1)
    assert info["panelOutput"] == "HEADLESS-2" and info["outputs"][0]["panel"] is None
    assert info["outputs"][1]["panel"]["scale120"] == 150
    grab(s, "sway-two-outputs")
    s.ses("open", "control-center", "--output", "HEADLESS-1")
    panel(s, "control-center", 72, 0)
    assert s.ses("stats")["outputs"][1]["surfaces"] == 1
    s.click(1500, 360)
    s.ses("close")
    panel(s,None)
    s.ses("open", "bluetooth", "--output", "HEADLESS-2")
    panel(s, "bluetooth", 224, 1)
    s.unplug()
    panel(s, None)
    assert "output-unavailable" in s.run(s.binary, "open", "network", "--output", "HEADLESS-2", success=False)
    print("1x, 1.25x, 1.5x, 2x, per-output collection, cross-output close and hot-unplug OK")


def config(s):
    compact = Path("fixtures/legacy/compact.toml").read_text()
    s.change(compact)
    s.ses("toggle", "control-center")
    panel(s, "control-center", 156)
    grab(s, "sway-collected")
    s.click(1080, 48)
    panel(s, "control-center", 224)
    s.key("Escape")
    panel(s, "control-center", 156)
    s.ses("toggle", "control-center")
    panel(s, None)
    s.change(compact.replace("bluetooth = true", "bluetooth = false"))
    assert "disabled" in s.run(s.binary, "open", "bluetooth", success=False)
    s.ses("open", "control-center")
    panel(s, "control-center", 115)
    old = s.ses("stats")
    s.config.write_text("[bar]\nheight=1")
    s.wait(lambda st: st["rejected"] > old["rejected"], "rejected invalid config")
    assert panel(s, "control-center", 115)["reloads"] == old["reloads"]
    s.change("[bar]\nenable=false")
    s.wait(lambda st: st["outputs"][0]["bar"] is None, "Bar removal")
    s.ses("open", "audio")
    assert panel(s, "audio")["outputs"][0]["panel"]["y"] == 0
    s.key("Escape")
    panel(s, None)
    s.change(nearby_config())
    s.ses("open", "nearby")
    panel(s, "nearby", 182)
    s.key("Down", "Down", "Return")
    s.wait(lambda st: st["timers"]["operation"], "pending device selection")
    s.key("Escape")
    assert not panel(s, "nearby", 182)["timers"]["operation"]
    s.key("Return")
    s.wait(lambda st: st["timers"]["operation"], "restored device focus")
    s.key("End", "Return")
    panel(s, "nearby", 218)
    s.key("Escape")
    panel(s, None)
    s.change("version=1")
    print("Reload, rollback, hidden vs disabled, Bar off, Nearby Share keyboard focus OK")


def adaptive_bar(s):
    # Exercise both edges of the five adjacent icons after a live reload.
    modules = ["bluetooth", "network", "audio", "brightness", "battery"]
    base = f"[bar]\niconOnly={json.dumps(modules[1:])}"
    s.swaymsg("seat seat0 cursor set 400 500")
    s.change(base)
    grab(s, "sway-icon-only")
    end = 1366 - 2 * 35  # control center and power
    for i, root in enumerate(modules):
        x = end - (len(modules) - i) * 35
        s.click(x + 1, 12)
        panel(s, root)
        s.click(x + 33, 12)
        panel(s, None)

    # The per-output override restores the measured 58/58/58/66px cells.
    s.change(base + "\n[outputs.HEADLESS-1]\niconOnly=[]")
    x = end
    for root, width in zip(reversed(modules), [66, 58, 58, 58, 35]):
        x -= width
        s.click(x + 1, 12)
        panel(s, root)
    s.key("Escape")
    panel(s, None)
    s.change(HUB_FIXTURE)
    print("Icon-only, per-output percentage restoration and adjacent targets OK")


def stable_hover(s):
    s.swaymsg("seat seat0 cursor set 683 12")
    s.wait(lambda st: st["outputs"][0]["surfaces"] == 2 and not st["timers"]["tooltip"],
           "mapped clock tooltip")
    time.sleep(.12)
    before = s.ses("stats")
    for i in range(40):
        s.swaymsg(f"seat seat0 cursor set {676 + i % 15} 12")
    after = s.wait(lambda st: st["pointerMotions"] >= before["pointerMotions"] + 40,
                   "clock motions")
    for key in ("frameBuilds", "sceneBuilds", "draws", "frames", "damagePixels"):
        assert before[key] == after[key], (key, before[key], after[key])


def socket_tests(s):
    err = s.run(s.binary, "daemon", "--mock", success=False)
    assert "already running" in err, err
    path = next(s.root.glob("ses-*/v1.sock"))
    assert path.parent.stat().st_mode & 0o077 == 0
    with socket.socket(socket.AF_UNIX, socket.SOCK_DGRAM) as client:
        client.settimeout(2)
        client.bind(str(s.root / "test.sock"))
        client.connect(str(path))
        for msg, error in [
            (b"?" * 4096, "invalid-frame"),
            (b'{"v":4,"requestId":1,"op":"stats"}', "unsupported-version"),
            (b'{"v":1,"requestId":2,"op":"open","panel":"invalid"}', "invalid-panel"),
        ]:
            client.send(msg)
            response = json.loads(client.recv(65536))
            assert not response["ok"] and response["error"] == error
    print("Private socket, duplicate-daemon exclusion and invalid requests OK")


def radios_and_levels(s):
    s.click(1085, 12, 3)
    panel(s, "network", 142)
    s.key("End", "Return")
    panel(s, "network", 98)
    s.key("Home", "Return")
    panel(s, "network", 142)
    s.key("End", "Return")
    panel(s, "network", 224)
    s.click(1100, 136)
    panel(s, "network", 176)
    s.key("End", "Return")
    panel(s, "network", 215)
    s.key("a", "Return")
    panel(s, "network", 247)
    s.key("Escape")
    panel(s, "network", 224)
    s.click(1100, 136)
    panel(s, "network", 176)
    s.key("End", "Return")
    panel(s, "network", 215)
    s.run("wtype", "-s", "60", "testonly", "-k", "Return")
    panel(s, "network", 224)
    s.click(1100, 136)
    panel(s, "network", 274)
    s.key("Escape", "Escape")
    panel(s, None)
    s.click(1038, 12)
    panel(s, "bluetooth")
    s.click(1100, 136)
    # The extra row offers Pair and Connect alongside Pair Only.
    before_pair = panel(s, "bluetooth", 185)["services"]["bluetooth"]["paired"]
    s.key("End", "Return")
    after_pair = panel(s, "bluetooth", 224)["services"]["bluetooth"]["paired"]
    assert after_pair == before_pair + 1
    s.click(1100, 136)
    panel(s, "bluetooth", 185)
    s.key("Escape", "Escape")
    panel(s, None)
    before = s.ses("stats")
    s.click(1140, 12, 4)
    after = s.wait(lambda st: st["frames"] > before["frames"], "wheel event")
    assert after["damagePixels"] - before["damagePixels"] < 1366 * 26
    s.click(1140, 12, 2)
    s.click(1140, 12)
    panel(s, "audio")
    s.click(1200, 55)
    s.key("Tab", "Left", "Right")
    grab(s, "sway-audio-focus")
    s.ses("close")
    panel(s, None)
    print("Mock radio, discarded credentials, pairing, wheel, middle click and slider path OK")


def late_keymap(s):
    # wtype removes its transient keyboard after sending Escape. On this
    # seat Sway can then send enter to a new client before the next keymap.
    s.seat()
    for _ in range(2):
        s.start("--read-only", "--fixed-time", config="[bar]\nleft=[]\ncenter=[]\nright=['bluetooth']")
        s.ses("open", "bluetooth")
        panel(s, "bluetooth")
        s.key("Escape")
        panel(s, None)
        s.stop()
    print("Focus, late keymap and Escape across a same-seat daemon restart OK")


def default_session(s):
    # Start exactly as in the quick start, with no config or developer flags.
    # The private buses and audio socket deliberately have no listeners.
    s.env["XDG_CONFIG_DIRS"] = str(s.root / "etc")
    s.seat()
    s.daemon = s.spawn(s.binary, "daemon")
    s.socket("ses-*/v1.sock", s.daemon)
    absent = ("audio", "battery", "network", "bluetooth")
    state = s.wait(lambda st: st["firstFrameUs"] and st["outputs"][0]["activeWorkspace"]
                   and all(st["services"][m]["status"] not in ("loading", "disabled") for m in absent),
                   "default bar with no desktop services")
    output = state["outputs"][0]
    assert output["bar"]["height"] == 26 and state["timers"]["minute"]
    assert state["compositor"]["adapter"] == "wayland"
    assert not output["hasTitle"] and output["workspaces"] == len(s.query("get_workspaces"))
    assert output["popup"] is None and output["osd"] is None
    data = state["services"]
    assert data["mode"] == "native"
    assert data["audio"]["volume"] is None and data["audio"]["micVolume"] is None
    assert data["battery"]["percent"] is None and data["battery"]["count"] == 0
    assert not data["network"]["connected"] and data["network"]["count"] == 0
    assert not data["bluetooth"]["connected"] and data["bluetooth"]["count"] == 0
    assert data["notifications"]["count"] == 0 and data["tray"]["count"] == 0
    for name in ("nearby", "notifications", "tray", "clipboard"):
        assert "disabled" in s.run(s.binary, "open", name, success=False)
    s.ses("open", "hub")
    state = panel(s, "clock", 300)
    assert state["outputs"][0]["panel"]["width"] == 360
    assert not state["playing"] and not state["services"]["media"]["hasTrack"]
    s.ses("close")
    s.config = Path(s.env["XDG_CONFIG_HOME"]) / "ses/config.toml"
    s.config.parent.mkdir(parents=True)
    s.config.write_text("[bar]\nheight = 32\n")
    updated = s.wait(lambda st: st["outputs"][0]["bar"]["height"] == 32, "first user config")
    assert updated["services"]["mode"] == "native"
    s.stop()


def no_compositor_feed(s):
    s.seat()
    state = s.start("--fixed-time", "--read-only", config="[bar]\nleft=['launcher']")
    output = state["outputs"][0]
    assert not state["niriListening"] and not state["timers"]["reconnect"]
    assert not output["hasTitle"] and output["workspaces"] == 0
    assert state["services"]["mode"] == "readOnly"
    for module in ("audio", "brightness"):
        s.ses("open", module)
        panel(s, module)
        s.ses("close")
        panel(s, None)
    s.stop()
    # Use --mock for simulated devices. Endpoint clicks
    # must remain deterministic and unable to reach physical hardware.
    s.start("--fixed-time", "--mock", config="[bar]\nleft=['launcher']")
    for module in ("audio", "brightness"):
        s.ses("open", module)
        panel(s, module)
        s.click(1297, 55)
        s.ses("close")
        panel(s, None)
    grab(s, "sway-max")
    print("Missing NIRI_SOCKET, reachable local controls and slider endpoints OK")


def xdg_configuration(s):
    s.seat()
    s.config = Path(s.env["XDG_CONFIG_HOME"]) / "ses/config.toml"
    s.daemon = s.spawn(s.binary, "daemon", "--mock", "--fixed-time")
    s.socket("ses-*/v1.sock", s.daemon)
    s.wait(lambda st: st["firstFrameUs"] and st["outputs"][0]["bar"]["height"] == 26,
           "default XDG path with no configuration")
    assert not s.config.exists()
    s.config.parent.mkdir(parents=True)
    s.change("[bar]\nheight=30")
    until(lambda: s.query("get_workspaces")[0]["rect"]["y"] == 30, message="new XDG directory")
    s.ses("open", "audio")
    panel(s, "audio")
    s.change("[modules]\naudio=false")
    panel(s, None)
    assert "disabled" in s.run(s.binary, "open", "audio", success=False)
    old = s.ses("stats")
    changed = s.change("version=2\nlayout.height=32\nlayout.center=['clock']\n[theme]\naccent='#000000'")
    assert changed["rejected"] == old["rejected"]
    until(lambda: s.query("get_workspaces")[0]["rect"]["y"] == 32, message="accept low contrast")
    s.config.write_text("[theme]\naccent='#zzzzzz'")
    s.wait(lambda st: st["rejected"] > old["rejected"], "reject malformed accent")
    assert "#RRGGBB" in s.run(s.binary, "reload", success=False)
    assert "disabled" in s.run(s.binary, "open", "audio", success=False)
    s.change("version=1")
    s.ses("open", "audio")
    panel(s, "audio")
    s.key("Escape")
    panel(s, None)
    print("Late XDG config creation, panel invalidation, contrast override, invalid color rejection and recovery OK")


def declarative_links(s):
    """Install immutable generations via links, without touching the login HOME."""
    s.config = Path(s.env["XDG_CONFIG_HOME"]) / "ses/config.toml"
    s.config.parent.mkdir(parents=True)
    s.env["XDG_CONFIG_DIRS"] = str(s.root / "system")
    first, second, missing = [s.root / name for name in ("first", "second", "missing")]
    first.write_text("[bar]\nheight=31")
    second.write_text("[bar]\nheight=32")
    s.daemon = s.spawn(s.binary, "daemon", "--mock", "--fixed-time")
    s.socket("ses-*/v1.sock", s.daemon)

    def height(value):
        return s.wait(lambda st: st["firstFrameUs"] and
                      st["outputs"][0]["bar"]["height"] == value, f"linked generation {value}")

    height(26)
    s.config.symlink_to(first)
    old = height(31)
    # A non-atomic unlink followed by a new symlink has no CLOSE_WRITE.
    s.config.unlink()
    height(26)  # No file left. Restore built-in defaults.
    s.config.symlink_to(second)
    old = height(32)
    alias = s.config.with_suffix(".new")
    alias.symlink_to(missing)
    alias.replace(s.config)
    s.wait(lambda st: st["rejected"] > old["rejected"], "dangling XDG link rejected")
    assert height(32)["reloads"] == old["reloads"]
    assert s.run(s.binary, "check-config", success=False)
    # A link to a pipe must not block the UI thread or CLI on open.
    os.mkfifo(missing)
    assert "regular file" in s.run(s.binary, "check-config", success=False)
    assert "regular file" in s.run(s.binary, "reload", success=False)
    assert height(32)["reloads"] == old["reloads"]
    alias.symlink_to(first)
    alias.replace(s.config)
    height(31)
    # A renamed directory remains alive. Changes under the former directory
    # must no longer affect the active configuration.
    for i, (target, size) in enumerate([(second, 32), (first, 31)] * 4):
        stale = s.root / f"stale{i}"
        s.config.parent.rename(stale)
        s.config.parent.mkdir()
        s.config.symlink_to(target)
        height(size)
        # Keep all previous generations on disk. The user file watch must
        # refer to the new directory, even when mkdir raced re-registration.
        watches = []
        for fd in Path(f"/proc/{s.daemon.pid}/fdinfo").iterdir():
            try:
                watches.extend(line for line in fd.read_text().splitlines()
                               if line.startswith("inotify wd:"))
            except FileNotFoundError:
                continue
        assert len(watches) == 2 and any(f"ino:{s.config.parent.stat().st_ino:x} " in watch for watch in watches)
    old = s.ses("stats")
    (stale / "config.toml").unlink()
    s.ses("reload")
    assert height(31)["reloads"] == old["reloads"] + 1
    s.stop()
    print("Home Manager style symlink creation, gap, broken target and directory replacement OK")


def standalone(s):
    s.seat()
    s.config.write_text(Path("examples/standalone.toml").read_text())
    s.daemon = s.spawn(s.binary, "daemon", "--config", s.config, "--mock", "--fixed-time")
    s.socket("ses-*/v1.sock", s.daemon)
    state = s.wait(lambda st: st["outputs"], "initial outputs with Bar disabled")
    assert state["frames"] == 0 and state["outputs"][0]["surfaces"] == 0
    assert not any(state["timers"].values())
    assert s.query("get_workspaces")[0]["rect"]["y"] == 0
    s.ses("toggle", "audio")
    assert panel(s, "audio")["outputs"][0]["panel"]["y"] == 0
    s.key("Escape")
    assert panel(s, None)["outputs"][0]["surfaces"] == 0
    print("Standalone launch has no Bar, reserved area or running timer")


def asynchronous_fonts(s):
    """A blocked resolver must not prevent unrelated IPC or Wayland input."""
    import sys
    font = os.environ.get("SES_FONT")
    assert font and Path(font).is_file(), "run via scripts/with-test-fonts.sh"
    s.seat()
    # Install only for this subprocess in its disposable XDG_RUNTIME_DIR.
    resolver = s.root / "fc-match"
    resolver.write_text(f"""#!{sys.executable}
import os, sys, time
from pathlib import Path
root = Path(os.environ['XDG_RUNTIME_DIR'])
if sys.argv[-1] == "Hung Resolver":
    (root/'hung').write_text(str(os.getpid()))
    time.sleep(8)
(root/'entered').touch()
end = time.monotonic()+5
while not (root/'continue').exists() and time.monotonic() < end:
    time.sleep(0.02)
print(os.environ['SES_FONT'], end='')
""")
    resolver.chmod(0o700)
    s.env["PATH"] = str(s.root) + os.pathsep + s.env["PATH"]
    before = s.start("--mock", "--fixed-time")
    assert not (s.root / "entered").exists()
    s.config.write_text('[theme]\nfont = "Slow Resolver"\n')
    until(lambda: (s.root / "entered").exists(), message="private resolver reached")
    try:
        assert s.ses("stats")["reloading"]
        s.ses("open", "network")
        assert panel(s, "network", 224)["reloads"] == before["reloads"]
        s.key("Escape")
        panel(s, None)
        # Only the latest generation may become visible.
        s.config.write_text('[theme]\nfont = "Slow Resolver"\n[bar]\nheight=33\n')
    finally:
        (s.root / "continue").touch()
    st = s.wait(lambda v: not v["reloading"] and v["outputs"][0]["bar"]["height"] == 33,
                "latest font generation")
    assert st["fontReloads"] == 1 and st["coverChanges"] == 0
    assert st["reloads"] == before["reloads"] + 1
    s.config.write_text('[theme]\nfont = "Hung Resolver"\n')
    until(lambda: (s.root / "hung").exists(), message="hung private resolver reached")
    fallback = s.wait(lambda v: not v["reloading"] and v["reloads"] > st["reloads"],
                      "reap overdue resolver and use the fallback font")
    assert fallback["outputs"][0]["bar"]["height"] == 26
    assert fallback["rejected"] == st["rejected"]
    assert not (Path("/proc") / (s.root / "hung").read_text()).exists()
    s.change("[bar]\nheight=29\n")
    s.wait(lambda v: v["outputs"][0]["bar"]["height"] == 29, "reload after resolver timeout")
    print("Blocked fc-match leaves keyboard, panel and IPC responsive, obsolete reload skipped and overdue child reaped")


def external_files(s):
    """A bad file or font change must leave a running panel usable."""
    from PIL import Image, ImageColor

    cover = s.root / "user.png"
    check = s.root / "probe.png"
    data = s.root / "snapshot.json"
    seed = Path("fixtures/nearby.json").read_bytes()
    data.write_bytes(seed)
    base = """[modules]
notifications = true
[extensions.nearby]
enable = true
snapshot = "snapshot.json"
[theme]
mediaCover = "user.png"
"""

    def color_at_center(preset=None):
        s.shot(check)
        with Image.open(check) as image:
            pixels = image.convert("RGB")
        if preset:
            data = json.loads(s.run(s.binary, "theme", "export", "--preset", preset))
            for role, point in [("background", (0, 0)), ("accent", (683, 0)),
                                ("surface", (323, 26))]:
                assert pixels.getpixel(point) == ImageColor.getrgb(data["colors"][role]), (preset, role)
        return pixels.getpixel((377, 81))

    s.seat()
    first, second = (22, 135, 68), (190, 58, 140)
    Image.new("RGB", (8, 4), first).save(cover)
    s.start("--mock", "--fixed-time", config=base)
    s.ses("open", "hub")
    old = panel(s, "clock", 300)
    assert color_at_center() == first

    cover.write_bytes(b"invalid")
    s.ses("reload")
    assert panel(s, "clock")["reloads"] > old["reloads"]
    assert color_at_center() == first

    Image.new("RGB", (8, 4), second).save(cover)
    s.ses("reload")
    assert panel(s, "clock")["reloads"] > old["reloads"]
    assert color_at_center() == second
    after = s.ses("stats")
    assert after["fontReloads"] == old["fontReloads"] == 0
    assert after["coverChanges"] == old["coverChanges"] + 1
    s.ses("reload")
    unchanged = panel(s, "clock", 300)
    assert unchanged["fontReloads"] == 0 and unchanged["coverChanges"] == 1
    # A palette-only edit retains the panel and its exact position.
    changed = s.change(base + 'accent = "#88d0ff"\n')
    assert changed["fontReloads"] == 0 and changed["coverChanges"] == 1
    assert panel(s, "clock", 300)["outputs"][0]["panel"] == old["outputs"][0]["panel"]
    assert color_at_center() == second

    presets = s.run(s.binary, "theme", "list").splitlines()
    assert len(set(presets)) >= 10 and presets[0] == "ses"
    for preset in presets:
        st = s.change(base + f'preset = "{preset}"\n')
        assert st["fontReloads"] == 0 and st["coverChanges"] == 1
        assert panel(s, "clock", 300)["outputs"][0]["panel"] == old["outputs"][0]["panel"]
        assert color_at_center(preset) == second
    previous = s.ses("stats")
    s.config.write_text(base + 'preset = "missing-preset"\n')
    s.wait(lambda st: st["rejected"] > previous["rejected"], "invalid palette rollback")
    assert panel(s, "clock", 300)["reloads"] == previous["reloads"]
    assert color_at_center(presets[-1]) == second

    s.config.write_text(base + 'accent = "SYNTHETIC_VALUE" # PRIVATE_COMMENT\n')
    error = s.run(s.binary, "reload", success=False)
    assert "accent" in error and "SYNTHETIC_VALUE" not in error and "PRIVATE_COMMENT" not in error
    assert panel(s, "clock", 300)["reloads"] == previous["reloads"]
    assert color_at_center(presets[-1]) == second
    old = s.ses("stats")
    s.config.write_text(base + 'iconFont = "/no/such/SES-font.ttf"\n')
    s.wait(lambda st: st["reloads"] > old["reloads"], "icon font fallback")
    assert panel(s, "clock")["rejected"] == old["rejected"]
    assert color_at_center() == second
    s.change(base)

    s.ses("open", "nearby")
    panel(s, "nearby", 182)
    s.key("Down", "Down", "Return")
    s.wait(lambda st: st["timers"]["operation"], "nearby selection")
    data.write_bytes(b"{}")
    assert "snapshot" in s.run(s.binary, "reload", success=False)
    assert s.ses("stats")["timers"]["operation"]
    data.write_bytes(seed.replace(b"Xiaomi 15", b"Test device"))
    s.ses("reload")
    assert not panel(s, None)["timers"]["operation"]
    s.ses("open", "nearby")
    panel(s, "nearby", 182)
    s.key("Escape")
    panel(s, None)
    print("All preset colors, stable geometry, external cover, font and snapshot rollback OK")


def labels_and_reconfiguration(s):
    s.seat()
    s.start("--mock", "--fixed-time", "--no-icons", config=nearby_config())
    s.ses("open", "nearby")
    panel(s, "nearby", 182)
    s.key("Down", "Down")
    grab(s, "sway-nearby-labels")
    s.key("Return")
    s.wait(lambda st: st["timers"]["operation"], "label-only pending action")
    s.key("Escape", "Escape")
    panel(s, None)

    # Replace by rename, including a height change and an empty collection.
    s.change("[bar]\nheight=32\n[controlCenter]\nautoCollect=false\npinned=[]")
    until(lambda: s.query("get_workspaces")[0]["rect"]["y"] == 32, message="updated exclusive zone")
    s.ses("open", "network")
    assert panel(s, "network")["outputs"][0]["panel"]["y"] == 32
    s.key("Escape")
    panel(s, None)
    s.change("version=1")
    until(lambda: s.query("get_workspaces")[0]["rect"]["y"] == 26, message="restored exclusive zone")
    print("Fallback labels, keyboard activation and exclusive-zone reload OK")


def reconnect(s):
    # Interrupt the compositor feed without closing the Wayland connection.
    path = s.root / "isolated-ipc.sock"
    s.env["NIRI_SOCKET"] = str(path)
    with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as listener:
        listener.bind(str(path))
        listener.listen(1)
        listener.settimeout(6)
        s.start("--fixed-time")
        for workspace in (91, 92):
            connection, _ = listener.accept()
            with connection:
                connection.settimeout(2)
                assert connection.makefile("rb").readline() == b'"EventStream"\n'
                event = {"WorkspacesChanged": {"workspaces": [dict(
                    id=workspace, idx=1, name=None, output="HEADLESS-1", is_active=True,
                    is_focused=True, is_urgent=False, active_window_id=None,
                )]}}
                connection.sendall(b'{"Ok":"Handled"}\n' + json.dumps(event).encode() + b"\n")
                s.wait(lambda st: st["niri"] and st["outputs"][0]["activeWorkspace"] == workspace,
                       "replacement niri snapshot")
            s.wait(lambda st: not st["niri"] and not st["niriListening"] and
                   st["outputs"][0]["workspaces"] == 0, "disconnected niri")
        s.change("[bar]\nleft=[]")
        s.wait(lambda st: not st["timers"]["reconnect"], "backoff cancellation")
        s.ses("open", "network")
        s.wait(lambda st: st["outputs"][0]["panel"], "local controls after niri disconnect")
    print("Interrupted niri stream, fresh snapshot and reconnect cancellation OK")


def nested(s):
    s.seat()
    s.nest_niri()
    config = "[bar]\niconOnly=['brightness']"
    if args.shots:
        # The reference has an available, icon-only backlight. Hiding the
        # percentage alone cannot make this deterministic on a desktop PC.
        # umockdev only changes the test process's view of sysfs. It works
        # on CI hosts that disallow unprivileged user namespaces.
        device = s.root / "backlight.umockdev"
        device.write_text("""P: /devices/virtual/backlight/synthetic
E: SUBSYSTEM=backlight
A: type=raw
A: max_brightness=100
A: brightness=42
""")
        s.config.write_text(config)
        s.daemon = s.spawn("umockdev-run", "--device", device, "--", s.binary, "daemon",
                           "--fixed-time", "--config", s.config)
        s.socket("ses-*/v1.sock", s.daemon)
        s.wait(lambda st: st["services"]["brightness"]["percent"] == 42, "fixture backlight")
    else:
        s.start("--fixed-time", config=config)
    s.wait(lambda st: st["niri"], "niri EventStream")
    focus(s)
    grab(s, "niri-title")
    before = s.niri_msg("workspaces")
    second = next(w["id"] for w in before if w["idx"] == 2)
    # The first warp after keyboard use can wake the outer cursor without
    # delivering motion to the nested bar. Move inside the second workspace
    # until SES sees the hover, then send exactly one click.
    x = 83

    def hover(st):
        nonlocal x
        if st["timers"]["tooltip"] or st["outputs"][0]["surfaces"] == 2:
            return True
        x = 84 if x == 83 else 83
        s.swaymsg(f"seat seat0 cursor set {x} 12")
        return False

    s.wait(hover, "pointer entered nested workspace control")
    s.click(85, 12)
    s.wait(lambda st: st["outputs"][0]["activeWorkspace"] == second and
           not st["outputs"][0]["hasTitle"], "niri workspace switch")
    assert next(w["id"] for w in s.niri_msg("workspaces") if w["is_focused"]) == second
    # The niri feed is live but hosts no system services. Exercise the
    # same switching sequence with service-unavailable panels as well.
    # Keep the two icon-only targets independent of any backlight in /sys.
    s.change("[bar]\nright=['bluetooth','network']")
    for x, root in [(683, "clock"), (1348, "network"), (1313, "bluetooth")]:
        s.click(x, 12)
        panel(s, root)
    s.key("Escape")
    panel(s, None)
    s.click(53, 12)
    s.wait(lambda st: st["outputs"][0]["hasTitle"], "window title restoration")
    s.change("[bar]\nleft=[]")
    s.wait(lambda st: not st["niriListening"], "EventStream teardown")
    s.change("version=1")
    s.wait(lambda st: st["niri"] and st["outputs"][0]["hasTitle"], "niri resubscription")
    print("Actual niri EventStream, workspace action, title and resubscription OK")

    # Change scale while the panel remains open. The parent Sway output
    # stays fixed. Only the nested compositor receives these niri commands.
    s.click(85, 12)
    s.wait(lambda st: st["outputs"][0]["activeWorkspace"] == second, "empty workspace")
    nested_scale(s, live=True)
    s.stop()
    # This is still a real nested niri Wayland surface. --mock must use
    # its own desktop state and must never connect to niri IPC.
    s.start("--fixed-time", "--mock", config=HUB_FIXTURE)
    assert not s.ses("stats")["niriListening"]
    navigate(s, "niri")
    nested_scale(s, live=False)
    assert next(w["id"] for w in s.niri_msg("workspaces") if w["is_focused"]) == second


def nested_scale(s, live):
    s.swaymsg("seat seat0 cursor set 100 600")
    s.ses("open", "hub")
    panel(s, "clock", 300)
    for scale, width, height in [(1.25, 720, 300), (1.5, 720, 300), (2, 360, 358), (1, 720, 300)]:
        if live:
            # With neither a media player nor a notification provider, only
            # the calendar is present. It must keep its logical size.
            width, height = 360, 300
        units = round(120 * scale)
        s.run("niri", "msg", "output", "winit", "scale", str(scale))
        until(lambda: s.niri_msg("outputs")["winit"]["logical"]["scale"] == scale,
              message="niri output scale")
        def ready(st):
            output = st["outputs"][0]
            view = output["panel"]
            return (st["keyboardFocus"] and st["niri"] == live and view and output["bar"]
                    and output["bar"]["scale120"] == view["scale120"] == units
                    and view["y"] == 26 and view["width"] == width and view["height"] == height
                    and abs(output["width"] - (2 * view["x"] + width)) <= 1)
        s.wait(ready, "niri live panel resize")
        if not live:
            grab(s, f"niri-{units}")
        if units == 240 and not live:
            s.key("End", *(["Page_Down"] * 7))
            grab(s, "niri-240-scroll")
    s.key("Escape")
    panel(s, None)
    print("Nested niri keeps an open panel focused and centered across 1.25x, 1.5x, 2x and 1x")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", default="target/debug/ses")
    parser.add_argument("--shots", type=Path)
    parser.add_argument("--suite", choices=["sway", "niri", "both"], default="both")
    args = parser.parse_args()
    if args.suite in ("sway", "both"):
        with Session(args.binary) as s:
            s.seat()
            s.start("--mock", "--fixed-time", config=HUB_FIXTURE)
            until(lambda: s.query("get_workspaces")[0]["rect"]["y"] == 26, message="exclusive zone")
            socket_tests(s)
            stable_hover(s)
            navigate(s, "sway")
            adaptive_bar(s)
            radios_and_levels(s)
            config(s)
            hotplug(s)
            focus(s)
        with Session(args.binary) as s:
            late_keymap(s)
        with Session(args.binary) as s:
            default_session(s)
        with Session(args.binary) as s:
            no_compositor_feed(s)
        with Session(args.binary) as s:
            xdg_configuration(s)
        with Session(args.binary) as s:
            declarative_links(s)
        with Session(args.binary) as s:
            standalone(s)
        with Session(args.binary) as s:
            external_files(s)
        with Session(args.binary) as s:
            asynchronous_fonts(s)
        with Session(args.binary) as s:
            labels_and_reconfiguration(s)
        with Session(args.binary) as s:
            reconnect(s)
    if args.suite in ("niri", "both"):
        with Session(args.binary) as s:
            nested(s)
