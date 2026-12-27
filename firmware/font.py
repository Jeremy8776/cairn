"""Makes src/dash/signs.rs: the digits, labels and letters of the dashes as small bitmaps, two bits for each pixel.

Cairn puts words of one's own together from the letters, see src/dash/words.rs.

The shapes are Inter Medium (SIL Open Font License, see THIRD-PARTY.md). Run it only to change them:
python font.py [path to Inter-Medium.ttf]. Made with Pillow 11.1 (FreeType 2.13). Pillow 12.3 (FreeType 2.14) draws some digits wider and stops.
"""
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

FINE = 8
# Name, size of the letters, box of one digit, and the lines of it that are kept. The dial has little room, so
# empty lines go. LARGE is also drawn at twice its size, where each line is mixed with the one next to it, so
# one empty line stays between two digits. After the last digit comes the end of the board, which counts as empty.
DIGITS = [("LARGE", 32, (22, 26), (0, 25)), ("SMALL", 17, (13, 15), (1, 14))]
LABEL_SIZE, LABEL_HIGH, SPACING = 13, 10, 0.6  # space between letters, in pixels
LABELS = [
    ("CPU", "CPU"), ("GPU", "GPU"), ("RAM", "RAM"), ("DISK", "DISK"), ("NET", "NET"), ("MBS", "MB/s"),
    ("CLAUDE", "CLAUDE"),
]
LETTERS = "".join(map(chr, range(32, 127))) + "£°"
LETTER_HIGH = 13  # as a label, with three lines more for what goes below the line


def packed(big, box, edge=False, keep=None):
    """Brought down to four levels. A sign drawn at twice its size needs an empty edge, or its lines run into each other."""
    wide, high = box
    levels = [min(3, (p * 3 + 127) // 255) for p in big.resize(box, Image.BOX).tobytes()]
    for y in range(high):
        for x in range(wide):
            if edge and (x in (0, wide - 1) or y in (0, high - 1)):
                assert levels[y * wide + x] == 0, "a sign touches the edge of its box"
    first, end = keep or (0, high)
    assert not any(levels[: first * wide] + levels[end * wide :]), "a line that goes is not empty"
    levels = levels[first * wide : end * wide]
    levels += [0] * (-len(levels) % 4)
    return [sum(levels[at + i] << 2 * i for i in range(4)) for at in range(0, len(levels), 4)]


def digit(font, sign, box, keep):
    wide, high = (n * FINE for n in box)
    left, _, right, _ = font.getbbox(sign, anchor="ls")
    top = -font.getbbox("0", anchor="ls")[1]
    big = Image.new("L", (wide, high))
    ImageDraw.Draw(big).text(((wide - right - left) / 2, (high + top) / 2), sign, 255, font, anchor="ls")
    return packed(big, box, True, keep)


def label(font, text):
    places, x = [], 1.0
    for sign in text:
        places.append(x)
        x += font.getlength(sign) / FINE + SPACING
    box = (int(x - SPACING) + 2, LABEL_HIGH)
    big = Image.new("L", (box[0] * FINE, box[1] * FINE))
    top = -font.getbbox("C", anchor="ls")[1]
    for sign, at in zip(text, places):
        ImageDraw.Draw(big).text((at * FINE, (box[1] * FINE + top) / 2), sign, 255, font, anchor="ls")
    return box, packed(big, box)


def letter(font, sign):
    """One letter in a box as wide as the step to the next one."""
    length = font.getlength(sign) / FINE
    box = (max(1, round(length + SPACING)), LETTER_HIGH)
    big = Image.new("L", (box[0] * FINE, box[1] * FINE))
    top = -font.getbbox("C", anchor="ls")[1]
    at = ((box[0] - length) / 2 * FINE, (LABEL_HIGH * FINE + top) / 2)
    ImageDraw.Draw(big).text(at, sign, 255, font, anchor="ls")
    return box[0], packed(big, box)


def main():
    path = sys.argv[1] if len(sys.argv) > 1 else "C:/Windows/Fonts/Inter-Medium.ttf"
    signs, bits = [], []
    for name, size, box, keep in DIGITS:
        font = ImageFont.truetype(path, size * FINE)
        signs.append((name, (box[0], keep[1] - keep[0]), 10, len(bits), "Ten digits, one after the other."))
        for sign in "0123456789":
            bits += digit(font, sign, box, keep)
    font = ImageFont.truetype(path, LABEL_SIZE * FINE)
    for name, text in LABELS:
        box, more = label(font, text)
        signs.append((name, box, 1, len(bits), text))
        bits += more
    letters = []
    for sign in LETTERS:
        wide, more = letter(font, sign)
        letters.append((sign, wide, len(bits)))
        bits += more
    lines = [
        "//! Made by firmware/font.py from Inter Medium (SIL Open Font License). Do not edit.",
        "",
        "use super::board::Sign;",
        "",
    ]
    for name, (wide, high), count, at, note in signs:
        size = f"wide: {wide}, high: {high}, count: {count}, at: {at}"
        lines += [f"/// {note}", f"pub const {name}: Sign = Sign {{ {size} }};"]
    lines += ["", f"pub const LETTER_HIGH: u8 = {LETTER_HIGH};"]
    lines += ["/// Each letter, how wide it is and where it starts.", "#[rustfmt::skip]"]
    lines += [f"pub const LETTERS: [(char, u8, u16); {len(letters)}] = ["]
    each = ["(" + ", ".join(["'" + {"'": "\\'", "\\": "\\\\"}.get(sign, sign) + "'", str(wide), str(at)]) + ")" for sign, wide, at in letters]
    lines += ["    " + ", ".join(each[at : at + 7]) + "," for at in range(0, len(each), 7)] + ["];"]
    rows = [", ".join(f"{b}" for b in bits[at : at + 26]) + "," for at in range(0, len(bits), 26)]
    lines += ["", "#[rustfmt::skip]", f"pub const BITS: [u8; {len(bits)}] = [", *("    " + r for r in rows), "];", ""]
    (Path(__file__).resolve().parents[1] / "src/dash/signs.rs").write_text("\n".join(lines), encoding="utf-8", newline="\n")
    print(len(bits), "bytes of signs")


if __name__ == "__main__":
    main()
