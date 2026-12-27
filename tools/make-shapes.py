"""Makes what the dial needs for the spinning face, from the figures in shapes.py: letters with colours, and frames.

    <python with numpy and Pillow> tools/make-shapes.py              writes assets/shapes.bin and src/dash/shapes.rs
    <python with numpy and Pillow> tools/make-shapes.py moving.gif   also draws the figures as they move with a beat

shapes.bin goes into the dial's picture store byte for byte. Its layout is in firmware/README.md, "The film". The frames only say
how bright each letter is. What letter and colour that gives is up to the tone, and there is one for each step of loudness: louder
is brighter and denser. So the figure can turn and answer to the sound at the same time.

Figures that change here have to be sent to the dial again, which writes to its flash.
"""
import sys
from concurrent.futures import ProcessPoolExecutor
from math import ceil, hypot, pi
from pathlib import Path

import numpy as np

sys.dont_write_bytecode = True
from shapes import SHAPES, frame

ROOT = Path(__file__).resolve().parents[1]
STORE, TONE, FRAME, MOST_FRAMES = 240 * 204 * 2, 512, 384, 255  # bytes, and the last number a frame can have
WIDE, HIGH, CELL = 28, 24, (6, 8)  # letters, and the pixels of one
LEFT, TOP, MIDDLE, RADIUS = 36, 6, 120, 118  # where the film is behind the round glass
SHOWN = 23  # lines of letters. The last one stays free for Claude's name
LEVELS = 8  # of loudness
MOST_TURN = 96  # more frames for a turn than this look no smoother
# An empty one, then from thin to dense.
LETTERS = """
...... ...... ..##.. ...... .####. ##.##. ##.##. #####. .####.
...... ..##.. ..##.. #####. ##..## ##.##. #####. ##..## ######
...... ..##.. ###### #####. ...##. ...##. ##.##. ##..## ##..##
...... ###### ###### ...... ..##.. ..##.. ##.##. #####. .####.
...... ###### ..##.. #####. .##... .##... #####. ##..## ######
...... ..##.. ..##.. #####. ##..## ##.##. ##.##. ##..## ##..##
...... ..##.. ...... ...... ###### ##.##. ##.##. #####. ######
...... ...... ...... ...... ...... ...... ...... ...... .####.
"""
SIGNS = [[sum((row.split()[n][x] == "#") << x for x in range(CELL[0])) for row in LETTERS.split("\n")[1:-1]] for n in range(9)]


def shares(shape):
    """The 15 letters of a tone, shared out over the colours of a figure."""
    return [15] if len(shape.colours) == 1 else [8, 7]


def tone(shape, loud):
    """The letters for one step of loudness, 0 to 1. The first one is empty."""
    letters = [(0, SIGNS[0])]
    for colours, count in zip(shape.colours, shares(shape)):
        for n in range(count):
            light = n / (count - 1)
            # From the shadow through the colour itself to the shine. Louder brings the shine further down.
            at = light ** (1.1 - 0.3 * loud)
            at = at / 0.7 if at < 0.7 else 1 + (at - 0.7) / 0.3
            low, high = colours[int(at >= 1)], colours[int(at >= 1) + 1]
            power = (0.85 + 0.15 * light) * (0.85 + 0.15 * loud)
            r, g, b = (int((a + (z - a) * (at % 1 if at < 2 else 1)) * power + 0.5) for a, z in zip(low, high))
            dense = 1 + light * 5 + loud * 2.99
            letters.append((r >> 3 << 11 | g >> 2 << 5 | b >> 3, SIGNS[min(int(dense), 8)]))
    out = b"".join(c.to_bytes(2, "little") + bytes([sign[line], 0]) for line in range(CELL[1]) for c, sign in letters)
    assert len(out) == TONE
    return out


def packed(job):
    """A frame: for each place the number of its letter, four bits each."""
    shape, angle = job
    bright, second = frame(shape, angle, WIDE, HIGH, CELL)
    count = np.array(shares(shape) + [0])[second.astype(int)]
    first = 1 + second * shares(shape)[0]
    letters = np.where(bright > 0.03, first + np.minimum((bright * count).astype(int), count - 1), 0)
    for y, x in zip(*letters.nonzero()):
        far = max(hypot(LEFT + (x + i) * CELL[0] - MIDDLE, TOP + (y + k) * CELL[1] - MIDDLE) for i in (0, 1) for k in (0, 1))
        assert far <= RADIUS and y < SHOWN, f"{shape.name} is too large for the glass"
    rows = [bytes(int(a) | int(b) << 4 for a, b in zip(row[::2], row[1::2])).ljust(16, b"\0") for row in letters]
    return b"".join(rows)


def store():
    """All of it, and for each figure its first tone, first frame and number of frames."""
    tones = b"".join(tone(s, n / (LEVELS - 1)) for s in SHAPES for n in range(LEVELS))
    first = ceil(len(tones) / FRAME)
    parts = [1 if s.both_sides else 2 for s in SHAPES]  # halves of a turn
    half = min(MOST_TURN // 2, (MOST_FRAMES - first) // sum(parts))
    jobs, places = [], []
    for n, (s, part) in enumerate(zip(SHAPES, parts)):
        places.append((n * LEVELS, first + len(jobs), part * half))
        jobs += [(s, pi * i / half) for i in range(part * half)]
    with ProcessPoolExecutor() as pool:
        frames = b"".join(pool.map(packed, jobs, chunksize=8))
    data = (tones.ljust(first * FRAME, b"\0") + frames).ljust(STORE, b"\0")
    assert len(data) == STORE and sum(data) & 0xFFFF, "the keyboard takes a sum of 0 for none"
    return data, places, 2 * half


def rust(places, turn):
    lines = [
        "//! Made by tools/make-shapes.py. Do not edit.",
        "",
        "use super::film::Shape;",
        "",
        "/// Frames in a whole turn. A figure that looks the same from behind has half of them.",
        f"pub const TURN: u8 = {turn};",
        "/// Steps of loudness, each with a tone of its own.",
        f"pub const LEVELS: u8 = {LEVELS};",
        "#[rustfmt::skip]",
        f"pub const SHAPES: [Shape; {len(SHAPES)}] = [",
    ]
    for shape, (first_tone, first, count) in zip(SHAPES, places):
        lines.append(f'    Shape {{ name: "{shape.name}", tone: {first_tone}, frame: {first}, frames: {count} }},')
    return "\n".join([*lines, "];", ""])


def pixels(data, value):
    """What the dial draws of a value, as firmware/dash.c does."""
    rows, tone_at = (value & 255) * FRAME, (value >> 8) * TONE
    out = np.zeros((SHOWN * CELL[1], WIDE * CELL[0], 3), "uint8")
    for y in range(out.shape[0]):
        for x in range(out.shape[1]):
            two = data[rows + y // 8 * 16 + x // 12]
            at = tone_at + y % 8 * 64 + (two >> 4 if x // 6 % 2 else two & 15) * 4
            if data[at + 2] >> x % 6 & 1:
                c = data[at] | data[at + 1] << 8
                out[y, x] = (c >> 11) * 255 // 31, (c >> 5 & 63) * 255 // 63, (c & 31) * 255 // 31
    return out


def moving(data, places, turn, path):
    """The figures, three in a row, for five seconds: four of a beat, and then silence. Eight pictures a second."""
    from PIL import Image

    sys.path.insert(0, str(ROOT / "firmware"))
    from preview import on_the_dial

    pictures, at = [], 0.0
    for n in range(48):
        loud = (1, 0.62, 0.36, 0.18)[n % 4] * (1 if n % 8 < 4 else 0.8) if n < 32 else 0
        at += turn / 8 * (0.16 + 0.17 * loud)  # as src/dash/film.rs
        sheet = Image.new("RGB", (60 + 564 * min(len(places), 3), 60 + 564 * ceil(len(places) / 3)), "#1b1d1f")
        for i, (first_tone, first, count) in enumerate(places):
            face = Image.new("RGB", (240, 240))
            value = first + int(at) % count | first_tone + round(loud * (LEVELS - 1)) << 8
            face.paste(Image.fromarray(pixels(data, value)), (LEFT, TOP))
            sheet.paste(on_the_dial(face), (60 + 564 * (i % 3), 60 + 564 * (i // 3)))
        pictures.append(sheet.resize((sheet.width // 2, sheet.height // 2), Image.LANCZOS))
    pictures[0].save(path, save_all=True, append_images=pictures[1:], duration=125, loop=0)


def main():
    data, places, turn = store()
    (ROOT / "assets/shapes.bin").write_bytes(data)
    (ROOT / "src/dash/shapes.rs").write_text(rust(places, turn), encoding="utf-8", newline="\n")
    print(f"{turn} frames for a turn, up to frame {places[-1][1] + places[-1][2] - 1} of {MOST_FRAMES - 1}")
    if len(sys.argv) > 1:
        moving(data, places, turn, sys.argv[1])


if __name__ == "__main__":
    main()
