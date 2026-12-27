"""Draws what the dial would show, by running the patched program itself on the PC with Cairn's own parcels.

    cargo run --example dash_parcels -- PARCELS
    python preview.py <patched dial image> PARCELS <picture to write.png>

The parcels go in one after the other, then each page is drawn, and at the end the volume as a turn shows it. The round shape and its
size are close to the real dial, the colours are the numbers sent to it. Needs Pillow.
"""
import sys
from pathlib import Path

from PIL import Image, ImageDraw

sys.path.insert(0, str(Path(__file__).resolve().parent))  # python -I leaves it out
from board import PAGES
from dial import HIGH, OURS, SCREEN, SENT, WIDE, Dial

SCALE, GAP, ACROSS = 2, 40, 3
FIGURES, FILMS = Path(__file__).resolve().parent.parent / "assets/shapes.bin", 0x576000  # in the picture store, as in dash.c
STILL = OURS + 12  # how long ago the last turn was, see dash.c


def dials(image, parcels):
    """The first page is there once the board is whole. Drawing starts then, to save time."""
    dial = Dial(image)
    figures = FIGURES.read_bytes()
    dial.stored = lambda at: figures[at - FILMS]
    dial.set(SCREEN, 0x60, 0x60)
    for at in range(0, len(parcels), 20):
        dial.set(SENT, *parcels[at : at + 20])
        dial.turn()
    if dial.get(OURS + 7) != 0x6D:
        raise SystemExit("The dial does not take these pages.")
    pages = dial.get(OURS + 0x240 + PAGES + 7)
    for page in range(pages + 1):
        shown = 0x61 + page % pages
        dial.set(SCREEN, shown, shown, 0, 0)
        dial.set(STILL, *([0, 0] if page == pages else [0xFF, 0xFF]))
        dial.pixels, dial.outside = [None] * (WIDE * HIGH), 0
        while dial.turn() > 2000 or dial.sent:
            pass
        if None in dial.pixels or dial.outside:
            raise SystemExit(f"Page {page + 1} leaves a part of the screen as it was, or goes past its edge.")
        yield dial.pixels


def picture(pixels):
    image = Image.new("RGB", (WIDE, WIDE))
    for i, p in enumerate(pixels):
        image.putpixel((i % WIDE, i // WIDE), ((p >> 11) * 255 // 31, (p >> 5 & 63) * 255 // 63, (p & 31) * 255 // 31))
    return image


def on_the_dial(picture):
    """In the round glass, whose lowest part has no screen behind it."""
    fine, side = 4, WIDE * SCALE
    rim = Image.new("L", (side * fine, side * fine))
    ImageDraw.Draw(rim).ellipse((0, 0, side * fine - 1, side * fine - 1), fill=255)
    metal = Image.new("RGB", (side + 24, side + 24), "#1b1d1f")
    ring = Image.new("L", ((side + 24) * fine,) * 2)
    ImageDraw.Draw(ring).ellipse((0, 0, (side + 24) * fine - 1, (side + 24) * fine - 1), fill=255)
    metal.paste(Image.new("RGB", metal.size, "#8d9397"), mask=ring.resize(metal.size, Image.LANCZOS))
    metal.paste(picture.resize((side, side), Image.NEAREST), (12, 12), rim.resize((side, side), Image.LANCZOS))
    return metal


def main():
    image, parcels = (Path(p).read_bytes() for p in sys.argv[1:3])
    faces = [on_the_dial(picture(p)) for p in dials(image, parcels)]
    side, rows = faces[0].width + GAP, -(-len(faces) // ACROSS)
    sheet = Image.new("RGB", (GAP + side * ACROSS, GAP + side * rows), "#1b1d1f")
    for i, face in enumerate(faces):
        row = i // ACROSS
        left = (ACROSS - min(ACROSS, len(faces) - row * ACROSS)) * side // 2  # a short last row in the middle
        sheet.paste(face, (GAP + left + i % ACROSS * side, GAP + row * side))
    sheet.save(sys.argv[3])


if __name__ == "__main__":
    main()
