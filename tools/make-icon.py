"""Draws the Cairn icon: a UK Enter key with the keyboard's round dial sitting in its notch.

    <python with Pillow> tools/make-icon.py

Writes assets/cairn.svg (to reuse or edit by eye) and assets/cairn.ico (what the program uses).
Both come from the shapes below, in a 256 unit square, so change them here.

The straight edges sit on multiples of 128 and the gap is 16 units, which is one whole pixel in the 16 pixel tray
icon. Keep to that grid or the small sizes go soft. There is no tile behind the mark: the key is the outline.
"""

import io
import math
import struct
from pathlib import Path

from PIL import Image, ImageDraw

OUT = Path(__file__).parents[1] / "assets"
RED, AMBER, PLUM = "#E8384F", "#FFB400", "#5B1230"
# The key, clockwise: each corner and how far it is rounded. The inner corner follows the dial's edge.
KEY = [(0, 0, 36), (256, 0, 36), (256, 256, 36), (128, 256, 20), (128, 128, 72), (0, 128, 36)]
DIAL = (56, 200, 56)  # centre and radius
HAND = ((56, 200), (84, 172), 15)  # start, end and width
HAND_FROM = 24  # smaller icons than this leave the hand out
SIZES = (16, 20, 24, 32, 40, 48, 64, 128, 256)


def corners():
    """Each corner of the key as (where its curve starts, where it ends, centre, radius, inner corner or not)."""
    for i, (x, y, r) in enumerate(KEY):
        (px, py, _), (nx, ny, _) = KEY[i - 1], KEY[(i + 1) % len(KEY)]
        before, after = math.dist((x, y), (px, py)), math.dist((x, y), (nx, ny))
        ax, ay = (px - x) / before, (py - y) / before
        bx, by = (nx - x) / after, (ny - y) / after
        start, end = (x + ax * r, y + ay * r), (x + bx * r, y + by * r)
        yield start, end, (x + (ax + bx) * r, y + (ay + by) * r), r, ax * by - ay * bx > 0


def outline(steps=48):
    points = []
    for start, end, (cx, cy), r, _ in corners():
        a, b = math.atan2(start[1] - cy, start[0] - cx), math.atan2(end[1] - cy, end[0] - cx)
        turn = (b - a + math.pi) % (2 * math.pi) - math.pi
        points += [(cx + r * math.cos(a + turn * i / steps), cy + r * math.sin(a + turn * i / steps))
                   for i in range(steps + 1)]
    return points


def draw(size):
    scale = 8 if size > 64 else 16
    big = 256 * scale
    # Each colour gets its own mask, so no edge picks up a fringe of another colour.
    image = Image.new("RGBA", (size, size), RED + "00")

    def paint(colour, shape):
        mask = Image.new("L", (big, big), 0)
        shape(ImageDraw.Draw(mask))
        layer = Image.new("RGBA", (size, size), colour)
        layer.putalpha(mask.resize((size, size), Image.BOX))
        image.alpha_composite(layer)

    def disc(d, x, y, r):
        d.ellipse([(x - r) * scale, (y - r) * scale, (x + r) * scale - 1, (y + r) * scale - 1], fill=255)

    def hand(d):
        a, b, width = HAND
        d.line([(x * scale, y * scale) for x, y in (a, b)], fill=255, width=width * scale)
        disc(d, *a, width / 2)
        disc(d, *b, width / 2)

    # Pillow fills the end pixel of a polygon too, so the far edges stop one short.
    paint(RED, lambda d: d.polygon([(min(x * scale, big - 1), min(y * scale, big - 1)) for x, y in outline()], fill=255))
    paint(AMBER, lambda d: disc(d, *DIAL))
    if size >= HAND_FROM:
        paint(PLUM, hand)
    return image


def write_ico(path):
    pictures = []
    for size in SIZES:
        b = io.BytesIO()
        draw(size).save(b, "PNG")
        pictures.append(b.getvalue())
    at = 6 + 16 * len(SIZES)
    head = struct.pack("<HHH", 0, 1, len(SIZES))
    for size, data in zip(SIZES, pictures):
        head += struct.pack("<BBBBHHII", size % 256, size % 256, 0, 0, 1, 32, len(data), at)
        at += len(data)
    path.write_bytes(head + b"".join(pictures))


def write_svg(path):
    d = ""
    for (x, y), (ex, ey), _, r, inner in corners():
        d += f"{'L' if d else 'M'}{x:g} {y:g}A{r} {r} 0 0 {int(not inner)} {ex:g} {ey:g}"
    (ax, ay), (bx, by), width = HAND
    path.write_text(f"""<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256">
<path d="{d}Z" fill="{RED}"/>
<circle cx="{DIAL[0]}" cy="{DIAL[1]}" r="{DIAL[2]}" fill="{AMBER}"/>
<path d="M{ax} {ay}L{bx} {by}" stroke="{PLUM}" stroke-width="{width}" stroke-linecap="round"/>
</svg>
""", encoding="utf-8", newline="\n")


if __name__ == "__main__":
    OUT.mkdir(exist_ok=True)
    write_ico(OUT / "cairn.ico")
    write_svg(OUT / "cairn.svg")
    print("Wrote", OUT / "cairn.ico", "and cairn.svg")
