"""Measure geometry in the exported 04 pages, independent of SES internals.

Only reads the reference and program PNGs. Excludes wallpaper and icon
silhouettes; compares the opaque panel and active Bar slot edges instead.
"""
from pathlib import Path
import argparse
import csv
import sys

from PIL import Image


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


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--reference", type=Path, default=Path("assets"))
    parser.add_argument("--rendered", type=Path, default=Path("docs/screenshots/review"))
    args = parser.parse_args()
    fields = ["x", "y", "width", "height", "slotX", "slotWidth"]
    writer = csv.writer(sys.stdout, lineterminator="\n")
    writer.writerow(["page", "component", *("ref_" + f for f in fields), *("ses_" + f for f in fields)])
    for n, samples in enumerate(PAGES, 1):
        name = f"04-{n:02}.png"
        ref = Image.open(args.reference / name)
        actual = Image.open(args.rendered / ("ses-" + name))
        if ref.size != actual.size:
            raise ValueError(f"{name} page dimensions differ")
        for top, component in samples:
            a, b = measure(ref, top), measure(actual, top)
            writer.writerow([n, component, *a, *b])
            if max(abs(x - y) for x, y in zip(a, b)) > 1:
                raise ValueError(f"{name} {component}: geometry differs by more than one export pixel")


if __name__ == "__main__":
    main()
