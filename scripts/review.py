"""Measure geometry in the exported 04 pages, independent of SES internals.

Reads reference measurements or optional original PNGs. Excludes wallpaper and icon
silhouettes; compares the opaque panel and active Bar slot edges instead.
"""
from pathlib import Path
import argparse
import csv
import sys

from PIL import Image, ImageChops


PAGES = [
    [(0, "hub")],
    [(0, "hub-detail")],
    [(0, "controls"), (210, "collected"), (548, "network")],
    [(0, "bluetooth"), (438, "audio")],
    [(0, "brightness"), (264, "battery"), (645, "power")],
    [(0, "network-desktop")],
]


def measure(image, top):
    w, h = image.size
    pixels = image.load()

    def black(x, y):
        return max(pixels[x, y][:3]) < 3

    # The slice near the upper edge is above all text and icons. The active
    # control is the rightmost of the solid cyan spans (the other is the
    # selected workspace). The patch below starts at the first non-Bar row.
    bottom_bar = next(y for y in range(top, top + 50) if not black(6, y))
    left = next(x for x in range(w) if black(x, top + 45))
    right = next(x for x in reversed(range(w)) if black(x, top + 45)) + 1
    end = next(y for y in range(top + 45, h) if not black(left + 2, y))
    accent = [x for x in range(w) if pixels[x, top + 3][1] > 200]
    slot = max(x for x in accent if x - 1 not in accent)
    return left, bottom_bar, right - left, end - bottom_bar, slot, accent[-1] + 1 - slot


def compare_native(shots, panels):
    """Compare only like-for-like pixels. niri has its own workspace and wallpaper."""
    def read(directory, name):
        with Image.open(directory / f"{name}.png") as image:
            # Fractional scaling can round the last winit row down to 767.
            if image.size != (1366, 768) and not (name in ("niri-150", "niri-180") and image.size == (1366, 767)):
                raise ValueError(f"unexpected output size in {name}")
            return image.convert("RGB")

    for name, baseline, rect in [
        ("hub", "hub", (323, 26, 1043, 326)),
        ("network", "network", (1006, 26, 1366, 250)),
        ("keyboard", "network-focus", (1006, 26, 1366, 250)),
        ("collected", "collected", (1006, 26, 1366, 182)),
    ]:
        reference = read(panels, baseline)
        sway = read(shots, "sway-" + name)
        if name == "collected":
            # Previous tests intentionally changed volume and SSID.
            if ImageChops.difference(reference.crop(rect), sway.crop(rect)).getbbox():
                raise ValueError("Sway collected panel differs from the offline image")
            continue
        if ImageChops.difference(reference, sway).getbbox():
            raise ValueError(f"Sway {name} differs from the offline image")
        niri = read(shots, "niri-" + name)
        for box in (rect, (600, 0, 1366, 26)):
            if ImageChops.difference(reference.crop(box), niri.crop(box)).getbbox():
                raise ValueError(f"niri {name} differs from the offline image in {box}")

    # With a fixed physical output, the vertical split at 2× changes the
    # content. Fractional destination coordinates are compositor-rounded.
    for scale, box in [("120", (323, 26, 1043, 326)), ("150", (233, 33, 1133, 408)),
                       ("180", (143, 39, 1223, 489)), ("240", (322, 52, 1042, 768))]:
        screen = read(shots, "sway-" + scale)
        live = read(shots, "niri-" + scale)
        x1, y1, x2, y2 = box
        for x in (x1, x2 - 1):
            for y in (y1, y2 - 1):
                if max(screen.getpixel((x, y))) > 2:
                    raise ValueError(f"{scale} panel corner at {(x, y)}")
        # niri blends the fractional edge. Inspect the first fully covered
        # pixel on each side, and leave the compositor's edge coverage alone.
        for x in (x1 + 1, x2 - 2):
            for y in (y1 + 1, y2 - 2):
                if max(live.getpixel((x, y))) > 2:
                    raise ValueError(f"niri {scale} panel corner at {(x, y)}")
        for x, y in [(x1 - 1, y1 + 4), (x2, y1 + 4), (6, y1)] + (
                [(x1 + 2, y2)] if y2 < screen.height else []):
            if max(screen.getpixel((x, y))) < 10:
                raise ValueError(f"{scale} panel spill at {(x, y)}")
    if ImageChops.difference(read(shots, "niri-hub"), read(shots, "niri-120")).getbbox():
        raise ValueError("niri did not recover the original 1× image")
    for compositor in ("sway", "niri"):
        calendar = read(shots, compositor + "-240-scroll")
        if calendar.getpixel((375, 602)) != (125, 207, 255):
            raise ValueError("keyboard scrolling did not reveal the selected date")
    print("Wayland pixel and output geometry checks passed", file=sys.stderr)


def compare_goldens(reference, panels, rendered, native):
    """Compare the complete images, including labels and every Bar slot."""
    for part, directory in (("panels", panels), ("review", rendered),
                            ("variants", panels.parent / "variants"), ("wayland", native)):
        base = reference / part
        files = sorted(base.glob("*.png"))
        if not files or not directory or {p.name for p in files} != {p.name for p in directory.glob("*.png")}:
            raise ValueError(f"{part} needs a complete screenshot set")
        same = 0
        for old in files:
            new = directory / old.name
            if new.read_bytes() == old.read_bytes():
                same += 1
                continue
            with Image.open(old) as before, Image.open(new) as after:
                if before.size != after.size:
                    raise ValueError(f"resized screenshot: {new}")
                diff = ImageChops.difference(before.convert("RGB"), after.convert("RGB")).getbbox()
            if diff:
                raise ValueError(f"unexpected pixel difference in {new}: {diff}")
            print(f"{part}/{new.name} has identical pixels but a different encoding", file=sys.stderr)
        print(f"{part}: {same}/{len(files)} byte-identical, no unexpected pixel differences", file=sys.stderr)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--reference", type=Path, help="optional original design directory")
    parser.add_argument("--goldens", type=Path, help="also check all offline and Wayland baselines")
    parser.add_argument("--rendered", type=Path, default=Path("tests/fixtures/screenshots/review"))
    parser.add_argument("--native", type=Path, help="also check the Sway and niri capture directory")
    parser.add_argument("--panels", type=Path, default=Path("tests/fixtures/screenshots/panels"))
    args = parser.parse_args()
    if args.goldens:
        compare_goldens(args.goldens, args.panels, args.rendered, args.native)
    if args.native:
        compare_native(args.native, args.panels)
    fields = ["x", "y", "width", "height", "slotX", "slotWidth"]
    writer = csv.writer(sys.stdout, lineterminator="\n")
    writer.writerow(["page", "component", *("ref_" + f for f in fields), *("ses_" + f for f in fields)])
    baseline = Path("tests/fixtures/screenshots/geometry.csv")
    with baseline.open() as stream:
        saved = {(int(r["page"]),r["component"]): tuple(int(r["ref_" + f]) for f in fields)
                 for r in csv.DictReader(stream)}
    for n, samples in enumerate(PAGES, 1):
        name = f"04-{n:02}.png"
        ref = Image.open(args.reference / name) if args.reference else None
        actual = Image.open(args.rendered / ("ses-" + name))
        if ref and ref.size != actual.size:
            raise ValueError(f"{name} page dimensions differ")
        for top, component in samples:
            a = measure(ref, top) if ref else saved[n, component]
            b = measure(actual, top)
            writer.writerow([n, component, *a, *b])
            if max(abs(x - y) for x, y in zip(a, b)) > 1:
                raise ValueError(f"{name} {component}: geometry differs by more than one export pixel")


if __name__ == "__main__":
    main()
