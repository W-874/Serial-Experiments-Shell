"""Wallpaper pixels and lifecycle on disposable Sway and nested niri."""
import argparse
from pathlib import Path
import shutil
import sys

from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from headless import Session, until

FIRST = "HEADLESS-1"
SECOND = "HEADLESS-2"
BACKGROUND = (23, 52, 75)
SWAY_BG = (35, 47, 73)  # scripts/headless.py solid color
JPEG = (45, 115, 175)
# Unequal outer and inner column widths reveal stretching and crop errors.
PALETTE = (
    (242, 122, 79), (229, 195, 110), (100, 191, 171), (74, 138, 173),
    (174, 76, 85), (152, 99, 148), (65, 95, 145), (33, 80, 114),
)


class WallpaperSession(Session):
    def ses(self, *cmd):
        # In a debug build, a full output repaint can exceed the CLI's 2s
        # response deadline. Only a read-only stats query may be repeated.
        for attempt in range(3):
            try:
                return super().ses(*cmd)
            except RuntimeError as exc:
                if cmd != ("stats",) or "os error 11" not in str(exc) or attempt == 2:
                    raise


def scene(mode, image="fixture.png", *, module=True, enabled=True, extra=""):
    return f"""
[bar]
left=[]
center=["clock"]
right=[]
[modules]
wallpaper={str(module).lower()}
media=false
notifications=false
[wallpaper]
enable={str(enabled).lower()}
mode="{mode}"
color="#17344b"
{f'image="{image}"' if mode != 'solid' else ''}
{extra}
"""


def pattern(path, colors):
    im = Image.new("RGB", (192, 64))
    for row in range(2):
        for col, (a, b) in enumerate(((0, 32), (32, 96), (96, 160), (160, 192))):
            im.paste(colors[row * 4 + col], (a, 32 * row, b, 32 * (row + 1)))
    im.save(path)


def samples(mode, width, height, colors):
    if mode in ("solid", "disabled", "jpeg"):
        rgb = {"solid": BACKGROUND, "disabled": SWAY_BG, "jpeg": JPEG}[mode]
        return {(x, y): rgb for x in (5, width // 2, width - 5)
                for y in (52, height // 2, height - 5)}
    if mode == "tile":
        return {(start + dx, y): colors[(y % 64 // 32) * 4 + col]
                for start in (0, 192, (width - 192) // 192 * 192)
                for col, dx in enumerate((14, 49, 118, 173))
                for y in (51, 75, 104, height - 49, height - 15)}
    if mode == "center":
        x0, y0 = width // 2 - 96, height // 2 - 32
        xs = (x0 - 5, x0 + 7, x0 + 42, x0 + 110, x0 + 182, x0 + 197)
        ys = (y0 - 5, y0 + 6, y0 + 55, y0 + 69)
        scale = 1
    else:
        xs = (8, width // 4, width * 3 // 4, width - 8)
        ys = (50, height // 3, height * 2 // 3, height - 12)
        scale = (min if mode == "fit" else max)(width / 192, height / 64)
    points = {}
    for x in xs:
        for y in ys:
            sx = (x + 0.5 - width / 2) / scale + 96
            sy = (y + 0.5 - height / 2) / scale + 32
            rgb = BACKGROUND
            if 0 <= sx < 192 and 0 <= sy < 64:
                rgb = colors[4 * int(sy >= 32) + sum(sx >= edge for edge in (32, 96, 160))]
            points[x, y] = rgb
    return points


def check(s, mode, colors=PALETTE, *, output=FIRST, save=None, error=False):
    """Check both the redacted surface geometry and real compositor pixels."""
    scale = 1 if output == FIRST else 1.25
    w, h = (1366, 768) if output == FIRST else (1536, 864)
    area = None if mode == "disabled" else {
        "x": 0, "y": 0, "width": w, "height": h, "scale120": int(120 * scale),
    }

    def ready(st):
        status = st["wallpaper"]
        return (not status["loading"] and status["error"] == error
                and any(o["name"] == output and o["wallpaper"] == area for o in st["outputs"]))

    state = s.wait(ready, f"{output} wallpaper {mode} error={error}")
    assert not state["keyboardFocus"] and state["panel"] is None
    size = int(w * scale), int(h * scale)
    expected = samples(mode, *size, colors)
    png = s.root / "capture.png"
    mismatch = None

    def painted():
        nonlocal mismatch
        s.run("grim", "-o", output, "-s", str(scale), "-t", "png", png)
        with Image.open(png) as frame:
            assert frame.size == size, (frame.size, size)
            for point, target in expected.items():
                got = frame.getpixel(point)[:3]
                if max(abs(a - b) for a, b in zip(got, target)) > 3:
                    mismatch = (point, got, target)
                    return False
        return True

    try:
        until(painted, message=f"{mode} pixels on {output}")
    except RuntimeError:
        print("Last wallpaper sample (point, actual, expected)", mismatch)
        raise
    if save:
        save.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(png, save)


def exercise(s, shots):
    def shot(label):
        return shots / f"wallpaper-{label}.png" if shots else None

    s.seat()
    s.swaymsg("seat seat0 cursor set 100 690")
    # Keep the image outside the daemon's working directory.
    s.config = s.root / "preferences" / "config.toml"
    s.config.parent.mkdir()
    png = s.config.parent / "fixture.png"
    s.config.write_text(scene("fit"))
    rejected = s.spawn(s.binary, "daemon", "--mock", "--config", s.config)
    assert rejected.wait(timeout=5) == 1
    assert "fixture.png" in s.children[-1][1].read_text()

    # Disabled consumers must never require the missing image.
    s.start("--fixed-time", "--mock", config=scene("fit", module=False))
    check(s, "disabled")
    s.change(scene("fit", enabled=False))
    check(s, "disabled")
    s.change(scene("solid"))
    check(s, "solid", save=shot("solid"))
    pattern(png, PALETTE)
    for mode in ("center", "tile", "fit", "fill"):
        s.change(scene(mode))
        check(s, mode, save=shot(mode))

    # Explicit reload invalidates the old pixels even at the same filename.
    revised = PALETTE[::-1]
    pattern(png, revised)
    s.ses("reload")
    check(s, "fill", revised, save=shot("reloaded"))
    # Changing a palette at the same time must not mask a same-path update.
    pattern(png, PALETTE)
    s.config.write_text(scene("fill", extra='[theme]\npreset="tokyo-night"'))
    s.ses("reload")
    check(s, "fill", PALETTE)
    pattern(png, revised)
    s.ses("reload")
    check(s, "fill", revised)
    valid = png.read_bytes()
    png.unlink()
    assert "fixture.png" in s.run(s.binary, "reload", success=False)
    check(s, "fill", revised)

    # Decode failures after config validation must retain prior pixels.
    def decode_error():
        s.run(s.binary, "check-config", "--config", s.config, success=False)
        s.ses("reload")
        check(s, "fill", revised, error=True)
        png.write_bytes(valid)
        s.ses("reload")
        check(s, "fill", revised)

    png.write_bytes(valid[:33])
    decode_error()
    Image.new("RGB", (8193, 1)).save(png)
    decode_error()
    # One bit per pixel keeps the fixture small. Neither dimension exceeds
    # the per-side limit, but the decoded area exceeds 33,554,432 pixels.
    Image.new("1", (8192, 4097)).save(png)
    decode_error()
    with png.open("r+b") as stream:
        stream.truncate(32 * 1024**2 + 1)
    s.run(s.binary, "reload", success=False)
    check(s, "fill", revised)
    png.write_bytes(valid)
    Image.new("RGB", (48, 64), JPEG).save(png.with_name("photo.jpg"), quality=100)
    s.change(scene("fill", "photo.jpg"))
    check(s, "jpeg", save=shot("jpeg"))

    # One input pixel must stay one physical pixel even at scale 1.25.
    override = """
[outputs.HEADLESS-2.wallpaper]
enable=true
mode="center"
image="fixture.png"
color="#17344b"
"""
    s.change(scene("solid", extra=override))
    s.add_monitor()
    check(s, "solid")
    check(s, "center", revised, output=SECOND, save=shot("fractional-center"))
    s.change(scene("solid", extra=override.replace("center", "tile")))
    check(s, "tile", revised, output=SECOND, save=shot("fractional-tile"))
    check(s, "solid")
    s.change(scene("solid", extra=override.replace("true", "false").replace("fixture", "absent")))
    check(s, "disabled", output=SECOND)
    s.change(scene("solid", extra=override))
    check(s, "center", revised, output=SECOND)
    s.unplug()
    check(s, "solid")

    # The background must leave focus and existing shell interactions alone.
    s.click(683, 12)
    s.wait(lambda st: st["keyboardFocus"] and st["panel"] == "clock", "clock above wallpaper")
    s.key("Escape")
    s.wait(lambda st: not st["keyboardFocus"] and st["panel"] is None, "focus restored")
    s.change(scene("tile", "absent.png", module=False))
    check(s, "disabled")
    s.stop()
    print("Wallpaper passed all modes, PNG/JPEG, reload, error recovery and fractional hotplug")


def backdrop(s, shots):
    """Run overview, window geometry and workspace motion on the throwaway socket."""
    s.nest_niri(bindings='layout { background-color "transparent"; }\n')
    s.start("--mock", "--fixed-time", config=scene("solid"))
    s.wait(lambda st: st["outputs"][0]["wallpaper"], "nested background")
    wrapper = s.root / "with-background.kdl"
    rule = Path(__file__).resolve().parents[2] / "examples/compositors/style.kdl"
    wrapper.write_text(f'include "niri.kdl"\ninclude "{rule}"\n')
    s.run("niri", "validate", "-c", wrapper)
    image = s.root / "overview.png"

    def drawn(fixed):
        s.run("grim", "-t", "png", image)
        with Image.open(image) as frame:
            colors = [frame.getpixel((x, y))[:3] for x in (7, frame.width - 8)
                      for y in (68, frame.height // 2, frame.height - 8)]
            return all((c == BACKGROUND) == fixed for c in colors)

    until(lambda: drawn(True), message="normal wallpaper")
    s.run("niri", "msg", "action", "open-overview")
    until(lambda: drawn(False), message="uncovered overview margin without rule")
    s.run("niri", "msg", "action", "load-config-file", "--path", wrapper)
    until(lambda: drawn(True), message="backdrop covered on all sides")
    if shots:
        shots.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(image, shots / "wallpaper-backdrop.png")
    s.run("niri", "msg", "action", "close-overview")
    s.wait(lambda st: not st["keyboardFocus"], "background does not take focus")
    for n in range(2):
        s.spawn("foot", "--title", f"Fixture {n}", "sleep", "45")
        until(lambda: len(s.niri_msg("windows")) == n + 1, message="nested fixture windows")

    accent, gray = (125, 207, 255), (119, 119, 119)

    def squares():
        s.run("grim", "-t", "png", image)
        with Image.open(image) as frame:
            frame = frame.convert("RGB")
            # Some clients size in character cells. Measure window boundaries
            # from the composited pixels instead of assuming half-screen widths.
            def stripe(x, y):
                return frame.getpixel((x, y))
            middle = frame.height // 2
            edges = [x for x in range(1, frame.width) if stripe(x, middle) in (accent, gray)
                     and stripe(x - 1, middle) != stripe(x, middle)]
            if len(edges) != 4 or edges[0] != 4 or edges[2] - edges[1] != 6:
                return False
            a, b, c, d = edges
            for start, end, color in [(a, b, gray), (c, d, accent)]:
                for x in [start, end]:
                    for y in (30, 31, 40, middle):
                        if any(stripe(x + i, y) != color for i in (0, 1)):
                            return False
                    if stripe(x - 1, middle) == color or stripe(x + 2, middle) == color:
                        return False
                if any(stripe(start + 10, y) != c for y, c in
                       [(26, BACKGROUND), (29, BACKGROUND), (30, color), (31, color)]):
                    return False
            return all(stripe(b + i, middle) == BACKGROUND for i in (2, 3, 4, 5))

    until(squares, message="2px square niri borders with 4px gaps")
    if shots:
        shutil.copyfile(image, shots / "niri-borders.png")
    # Slow only the private compositor's transition. Observe the actual moving
    # window border, not a guessed time offset or a settled workspace.
    animated = s.root / "animated.kdl"
    animated.write_text('animations { workspace-switch { duration-ms 2200; curve "linear"; }; }\n'
                        'hotkey-overlay { skip-at-startup; }\n'
                        'xwayland-satellite { off; }\n'
                        f'include "{rule}"\n')
    s.run("niri", "validate", "-c", animated)
    s.run("niri", "msg", "action", "load-config-file", "--path", animated)
    s.run("niri", "msg", "action", "focus-workspace-down")

    def moving():
        s.run("grim", "-t", "png", image)
        with Image.open(image) as frame:
            frame = frame.convert("RGB")
            borders = (accent, gray)
            edge = max((y for y in range(26, frame.height)
                        if frame.getpixel((4, y)) in borders), default=0)
            if not frame.height // 4 < edge < frame.height * 3 // 4:
                return False
            # No compositor strip can appear across the wallpaper, even
            # halfway through a workspace switch.
            for x in (1, frame.width // 2, frame.width - 2):
                for y in range(edge + 3, frame.height):
                    assert frame.getpixel((x, y)) == BACKGROUND, (x, y, frame.getpixel((x, y)))
        return True

    until(moving, message="wallpaper visible across a moving workspace boundary")
    if shots:
        shutil.copyfile(image, shots / "wallpaper-switch.png")
    s.stop()
    print("niri wallpaper covers moving workspace gaps and overview margins, 4px gaps and 2px borders OK")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, default=Path("target/debug/ses"))
    parser.add_argument("--shots", type=Path)
    args = parser.parse_args()
    with WallpaperSession(args.binary) as s:
        exercise(s, args.shots)
    with WallpaperSession(args.binary) as s:
        backdrop(s, args.shots)


if __name__ == "__main__":
    main()
