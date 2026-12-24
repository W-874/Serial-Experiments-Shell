"""Live configuration, click targets and managed images in disposable sessions."""
import argparse
import json
from pathlib import Path
import subprocess
import sys

from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from headless import Session, until

CLOCK = '[layout]\ncenter=["clock"]\n'
WALL = 'modules.wallpaper.enable=true\n' + CLOCK


def save(s, shots, name):
    if shots:
        shots.mkdir(parents=True, exist_ok=True)
        s.shot(shots / f"{name}.png")


def outputs(st):
    return {o["name"]: o for o in st["outputs"]}


def pixels(s, wanted, output="HEADLESS-1"):
    def ready():
        path = s.root / "actual.png"
        s.run("grim", "-o", output, "-s", "1", path)
        with Image.open(path) as frame:
            got = frame.getpixel((200, 300))[:3]
            return max(abs(a-b) for a, b in zip(got, wanted)) <= 3
    until(ready, message=f"{output} background {wanted}")


def clock(s, shots):
    s.env["XDG_DATA_DIRS"] = str(s.root / "empty-share")
    s.seat()
    s.start(config=CLOCK)
    state = s.wait(lambda st: st["outputs"][0]["bar"], "clock")
    assert state["services"]["subscriptions"] == 0
    assert state["outputs"][0]["surfaces"] == 1 and not state["panel"]
    save(s, shots, "clock-only")
    s.change("")
    s.wait(lambda st: st["outputs"][0]["surfaces"] == 0, "no reserved area")
    until(lambda: s.query("get_workspaces")[0]["rect"]["y"] == 0)
    s.change('modules.launcher.enable=true\nlayout.hidden=["launcher"]')
    s.ses("toggle", "launcher")
    s.wait(lambda st: st["outputs"][0]["panel"] and not st["outputs"][0]["bar"], "hidden launcher")
    s.config.write_text('modules.wallpapper.enable=true')
    s.wait(lambda st: st["rejected"] and st["outputs"][0]["osd"] and st["panel"] == "launcher",
           "in-process error with previous panel")
    save(s, shots, "reload-feedback")
    s.change(CLOCK)
    s.wait(lambda st: not st["panel"] and not st["outputs"][0]["osd"], "recovery")
    s.stop()
    print("Clock only, empty file, hidden launcher, rejected reload and recovery OK")


def layout(s, shots):
    s.seat()
    s.start("--fixed-time", config="""
[layout]
left=["clock"]
center=["workspaces"]
right=["control-center","audio"]
control-center=["launcher","calendar","power"]
""")
    for w, h, scale in [(1024, 768, 1), (1280, 800, 1), (1366, 768, 1), (1920, 1080, 1),
                        (1920, 1080, 1.25), (1920, 1080, 2)]:
        s.swaymsg(f"output HEADLESS-1 mode {w}x{h} scale {scale}")
        width = int(w / scale)
        s.wait(lambda st: (b := st["outputs"][0]["bar"]) and b["width"] == width
               and b["scale120"] == scale*120, "scaled layout")
        for pos, name in [(20, "clock"), (width-12, "audio"), (width-48, "control-center")]:
            s.click(pos, 12)
            state = s.wait(lambda st: st["panel"] == name and st["outputs"][0]["panel"], name)
            rect = state["outputs"][0]["panel"]
            assert rect["x"] <= pos <= rect["x"] + rect["width"] <= width
            if name == "control-center":
                save(s, shots, f"controls-{w}-{scale}")
            s.ses("close")
            s.wait(lambda st: not st["outputs"][0]["panel"], "closed")
    s.stop()
    print("Left clock, right audio and ordered controls at six sizes/scales OK")


def centered_workspaces(s, shots):
    s.seat()
    s.nest_niri()
    config = 'layout.left=["clock"]\nlayout.center=["workspaces"]\nlayout.right=["audio"]'
    s.start("--fixed-time", config=config)
    s.spawn("foot", "-c", "/dev/null", "sleep", "45")
    st = s.wait(lambda st: st["niri"] and st["outputs"][0]["workspaces"] >= 2, "nested workspaces")
    count = st["outputs"][0]["workspaces"]
    x = (1366 - count * 32) // 2 + 48
    second = next(w["id"] for w in s.niri_msg("workspaces") if w["idx"] == 2)
    for pos in (x-4, x-1, x):
        s.swaymsg(f"seat seat0 cursor set {pos} 12")
    s.click(x, 12)
    s.wait(lambda st: st["outputs"][0]["activeWorkspace"] == second, "center workspace click")
    assert next(w["id"] for w in s.niri_msg("workspaces") if w["is_focused"]) == second
    save(s, shots, "niri-centered")
    s.stop()
    print("Nested niri switched workspace using the center group")


def wallpaper(s, shots):
    s.seat()
    daily = (Path(__file__).resolve().parents[2] / "examples/daily.toml").read_text()
    s.start(config=daily)

    def cli(*args, **kwargs):
        return s.run(s.binary, "wallpaper", *args, **kwargs)

    def state(name="HEADLESS-1"):
        return json.loads(cli("get", "--output", name, "--json"))["outputs"][0]

    pixels(s, (0, 0, 0))
    assert state()["source"] == "fallback"
    assert not json.loads(cli("get", "--output", "DP-99", "--json"))["outputs"]
    red, green, blue = (187, 50, 56), (49, 134, 95), (47, 86, 137)
    for ext, color in [("png", red), ("jpg", green), ("webp", blue)]:
        source = s.root / f"湖面 #1 $[雨].{ext}"
        Image.new("RGB", (80, 60), color).save(source)
        result = json.loads(cli("set", source, "--json"))
        assert result["running"] and Path(result["saved"]).read_bytes() == source.read_bytes()
        assert result["outputs"][0]["state"] == "pending"
        source.unlink()
        pixels(s, color)
        live = state()
        assert live["source"] == "managed" and live["state"] == "active"
        assert live["image"] == result["saved"]
    current = Path(cli("get"))
    data = current.read_bytes()
    cli("set", current)
    bad = s.root / "broken.png"
    bad.write_bytes(b"invalid")
    assert "invalid" in cli("set", bad, success=False) and current.read_bytes() == data
    s.ses("reload")
    pixels(s, blue)
    s.stop()
    offline = json.loads(cli("get", "--json"))
    assert not offline["running"] and offline["saved"] == str(current) and not offline["outputs"]
    s.start(config=daily)
    pixels(s, blue)
    # Install a generation by atomic symlink swap, including an absent output.
    generation = s.root / "generation"
    generation.write_text(WALL + """
[outputs.HEADLESS-2.layout]
left=["clock"]
center=[]
height=32
[outputs.DP-99.modules.wallpaper]
image="/unmounted/missing.png"
""")
    link = s.root / "new"
    link.symlink_to(generation)
    link.replace(s.config)
    s.wait(lambda st: st["reloads"] and not st["wallpaper"]["error"], "new generation")
    pixels(s, blue)
    s.add_monitor()
    pixels(s, blue, "HEADLESS-2")
    image = s.root / "second.png"
    Image.new("RGB", (8, 8), green).save(image)
    cli("set", image, "--output", "HEADLESS-2")
    pixels(s, green, "HEADLESS-2")
    pixels(s, blue)
    assert state("HEADLESS-2")["source"] == "output-managed"
    assert outputs(json.loads(cli("get", "--json")))["HEADLESS-2"]["policy"] == "output-managed"
    assert outputs(s.ses("stats"))["HEADLESS-2"]["bar"]["height"] == 32
    save(s, shots, "two-outputs")
    s.change(generation.read_text() + "\n[outputs.HEADLESS-2]\nenable=false")
    s.wait(lambda st: not outputs(st)["HEADLESS-2"]["surfaces"], "second disabled")
    pixels(s, blue)
    assert state("HEADLESS-2")["source"] == "disabled"
    s.unplug()
    s.change(generation.read_text())
    s.swaymsg("create_output")
    s.wait(lambda st: len(st["outputs"]) == 2, "hotplug")
    second = next(o for o in outputs(s.ses("stats")) if o != "HEADLESS-1")
    pixels(s, green if second == "HEADLESS-2" else blue, second)
    cli("reset", "--output", "HEADLESS-2")
    assert image.exists()
    s.change('modules.wallpaper.image="wall.png"\n' + CLOCK)
    s.wait(lambda st: st["wallpaper"]["error"] and st["outputs"][0]["bar"], "missing file")
    wall = s.root / "wall.png"
    image.replace(wall)
    pixels(s, green)
    wall.write_bytes(b"corrupt")
    s.wait(lambda st: st["wallpaper"]["error"], "broken")
    pixels(s, green)
    Image.new("RGB", (8, 8), red).save(wall)
    pixels(s, red)
    Image.new("RGB", (8, 8), green).save(image)
    link.symlink_to(image.name)
    link.replace(wall)
    pixels(s, green)
    # Change just the target of a relative symlink. Exercise direct writes,
    # an atomic replacement and dangling-link recovery, without a reload.
    Image.new("RGB", (8, 8), blue).save(image)
    pixels(s, blue)
    pixels(s, blue, second)
    Image.new("RGB", (8, 8), red).save(link, format="PNG")
    link.replace(image)
    pixels(s, red)
    image.unlink()
    until(lambda: state()["state"] == "error", message="dangling image")
    pixels(s, red)
    Image.new("RGB", (8, 8), green).save(image)
    pixels(s, green)
    live = state()
    assert live["source"] == "declarative" and live["image"] == live["declared"] == str(wall)
    assert str(wall) not in json.dumps(s.ses("stats"))
    result = subprocess.run([s.binary, "wallpaper", "set", image], env=s.env, text=True,
                            capture_output=True, check=True, timeout=8)
    assert "overrides" in result.stderr
    cli("reset")
    assert not current.exists() and image.exists()
    pixels(s, green)
    s.change('modules.wallpaper.mode="solid"\nmodules.wallpaper.color="#bb3238"\n' + CLOCK)
    pixels(s, red)
    snapshot = json.loads(cli("set", image, "--json"))
    assert snapshot["policy"] == "declarative" and snapshot["saved"] == str(current)
    assert state()["source"] == "solid"
    pixels(s, red)
    s.change(CLOCK)
    assert state()["source"] == "disabled"
    s.stop()
    print("Daily preset, PNG/JPEG/WebP, saved vs live state, restart, generations, hotplug, symlink targets and reset OK")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, default=Path("target/debug/ses"))
    parser.add_argument("--shots", type=Path)
    args = parser.parse_args()
    for scenario in [clock, layout, centered_workspaces, wallpaper]:
        with Session(args.binary) as session:
            scenario(session, args.shots)
