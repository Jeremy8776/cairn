"""Runs our pages on the PC: taking parcels in and drawing each kind of item. Turning and pressing
are in test_turning.py.

    python test_pages.py <folder with the images> <test names>

test_dash.py runs all of these too. The drawing is compared with a second, simpler one written here.
"""
import math
import random
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))  # python -I leaves it out
from faces import *

INK, UNDER = 0xFFFF, 0x2124


def show(*items, signs=SIGNS, **values):
    """A dial with only these items on its one page. No clear, so what is not drawn stays None."""
    board = b.make([list(items)], signs, LENGTH)
    for name, value in values.items():
        b.set_value(board, globals()[name], value)
    return faced(board), board


def box(dial, x, y, wide, high):
    return [dial.pixels[(y + j) * WIDE + x : (y + j) * WIDE + x + wide] for j in range(high)]


class Parcels(unittest.TestCase):
    def on_the_dial(self, dial):
        return dial.ram[BOARD - RAM_AT : OURS_END - RAM_AT]

    def test_a_whole_board_arrives(self):
        dial, board = Dial(DASH), a_board()
        end = int.from_bytes(board[b.PAGES + 4 : b.PAGES + 6], "little")
        enter(dial, 0x61, 33)
        for place in [*range(b.PAGES + b.LOAD, end, b.LOAD), *range(0, b.PAGES + b.LOAD, b.LOAD)]:
            self.assertNotEqual(dial.get(SCREEN + 3), OUR_FACE)
            dial.send(board, min(place, b.SIZE - b.LOAD))
            dial.turn()
        self.assertEqual(self.on_the_dial(dial)[:end], board[:end])
        self.assertEqual(dial.get(SCREEN + 3), OUR_FACE)

    def test_half_a_parcel_is_not_taken(self):
        """The bytes come one by one in the keyboard's order, from any byte on, with a turn after each."""
        old, new = small(), small()
        for i in range(b.LOAD):
            new[i] = 200 - i
        for first in range(20):
            dial = faced(old)
            dial.phase ^= 1
            coming = b.parcel(new, 0, dial.phase)
            for k in range(20):
                before = self.on_the_dial(dial)
                self.assertEqual(before[: b.LOAD], old[: b.LOAD])
                dial.set(SENT + (first + k) % 20, coming[(first + k) % 20])
                dial.turn()
            self.assertEqual(self.on_the_dial(dial)[: b.LOAD], new[: b.LOAD])

    def test_one_wrong_byte_is_seen(self):
        dial, new = faced(small()), small()
        new[0:4] = b"\x63\x00\x62\x00"
        good = b.parcel(new, 0, dial.phase ^ 1)
        for i in range(1, 20):
            for bit in range(7):
                if (i + 1) << bit & 0x7F:  # the sum cannot see the few others
                    bad = bytearray(good)
                    bad[i] ^= 1 << bit
                    dial.set(SENT, *bad)
                    dial.turn()
                    self.assertEqual(self.on_the_dial(dial)[:4], small()[:4])

    def test_a_place_outside_is_refused(self):
        dial = faced(small())
        wide = bytearray(0x4000)
        for place in (b.SIZE - b.LOAD + 1, b.SIZE, 0x3FFF - b.LOAD):
            before = dial.ram[0x3240:]
            dial.send(wide, place)
            dial.turn()
            self.assertEqual(dial.ram[0x3240:], before)
        dial.send(wide, b.SIZE - b.LOAD)
        dial.turn()
        self.assertEqual(dial.ram[-b.LOAD :], bytes(b.LOAD))

    def test_only_what_changed_is_drawn(self):
        dial, new = faced(a_board()), a_board()
        before = list(dial.pixels)
        dial.send(new, 0)
        self.assertLess(dial.turn(), IDLE + 2000)
        self.assertEqual(dial.sent, [])
        b.set_value(new, GPU, 71)
        dial.send(new, 0)
        draw(dial)
        changed = {i // WIDE for i in range(WIDE * HIGH) if before[i] != dial.pixels[i]}
        self.assertTrue(changed and min(changed) >= 90 and max(changed) < 110)


class Drawing(unittest.TestCase):
    def test_bars(self):
        for wide in (100, 160, 240):
            dial, board = show(b.item(b.BAR, 0, 9, wide, 2, CPU, INK, UNDER))
            for value in [*range(0, 101, 3), 100, 101, 999, b.NO_FIGURE]:
                b.set_value(board, CPU, value)
                dial.send(board, 0)
                draw(dial)
                lit = value * wide // 100 if value <= 100 else 0
                for row in box(dial, 0, 9, wide, 2):
                    self.assertEqual(set(row[:lit]) | {INK}, {INK})
                    self.assertEqual(set(row[lit + 1 :]) | {UNDER}, {UNDER})

    def test_heat_goes_from_green_to_red(self):
        dial, board = show(b.item(b.BAR, 0, 0, 100, 1, CPU, b.HEAT, 0))
        seen = []
        for value in range(1, 101):
            b.set_value(board, CPU, value)
            dial.send(board, 0)
            dial.turn()
            seen.append((dial.pixels[0] >> 11, dial.pixels[0] >> 5 & 63))
        self.assertEqual([r for r, _ in seen], sorted(r for r, _ in seen))
        self.assertEqual([g for _, g in seen], sorted((g for _, g in seen), reverse=True))
        self.assertTrue(seen[0][1] > 2 * seen[0][0] and seen[-1][0] > 3 * seen[-1][1])

    def sign(self, at, wide, high, x, y):
        k = y * wide + x
        return SIGNS[at + k // 4] >> k % 4 * 2 & 3

    def test_digits_stand_where_they_should(self):
        wide, high = DIGIT
        for value, stands, text in [
            (7, b.LEFT, "7  "), (7, b.RIGHT, "  7"), (0, b.RIGHT, "  0"), (42, b.RIGHT, " 42"), (100, b.LEFT, "100"),
            (999, b.RIGHT, "999"), (7, b.NOUGHTS, "007"), (b.NO_FIGURE, b.RIGHT, "   "), (0x7FFF, b.LEFT, "   "),
        ]:
            dial, _ = show(b.item(b.SIGN | b.places(3) | stands, 20, 30, wide, high, CPU, INK, 0), CPU=value)
            for place, digit in enumerate(text):
                for y, row in enumerate(box(dial, 20 + place * wide, 30, wide, high)):
                    want = [0 if digit == " " else self.sign(int(digit) * DIGIT_BYTES, wide, high, x, y) for x in range(wide)]
                    self.assertEqual([[0, 10, 21, 31][w] for w in want], [p & 31 for p in row], (value, stands, place))

    def test_the_middle(self):
        dial, _ = show(b.item(b.SIGN | b.places(3) | b.MIDDLE, 20, 30, *DIGIT, CPU, INK, 0), CPU=5)
        lit = [i for row in box(dial, 20, 30, 27, DIGIT[1]) for i, p in enumerate(row) if p]
        self.assertTrue(9 < min(lit) and max(lit) < 18)

    def test_twice_the_size_is_the_same_sign(self):
        wide, high = DIGIT
        dial, _ = show(b.item(b.SIGN | b.places(1) | b.TWICE, 20, 30, wide, high, CPU, INK, 0), CPU=4)
        rows = box(dial, 20, 30, 2 * wide, 2 * high)
        levels = [[self.sign(4 * DIGIT_BYTES, wide, high, x, y) for x in range(wide)] for y in range(high)]
        for y in range(2 * high):
            for x in range(2 * wide):
                nx, ny, fx, fy = x // 2, y // 2, x // 2 + (x % 2) * 2 - 1, y // 2 + (y % 2) * 2 - 1
                at = lambda i, j: levels[j][i] if 0 <= i < wide and 0 <= j < high else 0
                part = (9 * at(nx, ny) + 3 * at(fx, ny) + 3 * at(nx, fy) + at(fx, fy)) / 48
                self.assertLess(abs((rows[y][x] & 31) / 31 - part), 0.25, (x, y))

    def test_a_label_does_not_need_a_value(self):
        dial, _ = show(b.item(b.SIGN, 5, 5, *LABEL, STILL, INK, 0, 10 * DIGIT_BYTES), STILL=b.NO_FIGURE + 5)
        self.assertGreater(sum(p > 0 for row in box(dial, 5, 5, *LABEL) for p in row), 20)

    def test_graphs(self):
        """Each column's top is where the line between two samples is. The newest is on the right."""
        chance = random.Random(3)
        for head in (0, 7, LENGTH - 1):
            samples = [chance.randrange(101) for _ in range(LENGTH)]
            board = b.make([[b.item(b.GRAPH, 20, 30, 160, 50, HEAD, INK, 0x4208, HISTORY + 1 | SERIES << 8)]], b"", LENGTH)
            b.set_value(board, HEAD, head)
            for i, sample in enumerate(samples):
                board[HISTORY + 1 + SERIES * i] = sample
            rows = box(faced(board), 20, 30, 160, 50)
            for x in range(160):
                back, part = divmod(159 - x, 4)
                high = (samples[head - back] * (4 - part) + samples[head - back - 1] * part) / 400 * 50
                filled = sum(rows[y][x] > 0 for y in range(49))
                self.assertLess(abs(filled + 1 - max(high, 1)), 1.3, (x, high))

    def test_rings(self):
        x0, y0, outer, inner = 120, 100, 90, 78
        for value in (0, 1, 25, 49, 50, 51, 75, 99, 100, 500):
            dial, _ = show(b.item(b.ARC, x0, y0, outer, inner, CPU, INK, 0x0841), CPU=value)
            shown = value if value <= 100 else 0
            for i, pixel in enumerate(dial.pixels):
                x, y = i % WIDE + 0.5 - x0, i // WIDE + 0.5 - y0
                far, turn = math.hypot(x, y), (math.degrees(math.atan2(x, -y)) + 135) / 2.7
                if far > outer + 1 or far < inner - 1 or turn < -1 or turn > 101:
                    self.assertIsNone(pixel, (x, y))
                elif inner + 1 < far < outer - 1 and 1 < turn < 99 and abs(turn - shown) > 1:
                    self.assertEqual(pixel, INK if turn < shown else 0x0841, (value, x, y, turn))

    def test_everything_is_drawn_and_in_small_pieces(self):
        for screen in (0x61, 0x62, 0x63):
            dial = Dial(DASH)
            enter(dial, screen, 1)
            dial.load(a_board())
            most = max(dial.turn() for _ in range(200))
            self.assertLess(most, 300_000)
            self.assertNotIn(None, dial.pixels)
            self.assertLess(dial.turn(), IDLE)
            self.assertEqual((dial.sent, dial.outside), ([], 0))


FILMS = 0x576000  # in the picture store, as in dash.c


class Films(unittest.TestCase):
    """Frames made of letters: 24 rows of 28, each letter 6 by 8 with a colour of its own."""

    def film(self, store, value):
        board = b.make([[b.item(b.FILM, 36, 6, 168, 192, CPU)]])
        b.set_value(board, CPU, value)
        dial = Dial(DASH)
        dial.stored = lambda at: store[at - FILMS]
        enter(dial, 0x61, 33)
        dial.load(board)
        return dial, board

    def look(self, store, value):
        """The same picture, worked out the plain way."""
        frame, tone, rows = value & 255, value >> 8, []
        for y in range(192):
            row = store[(frame * 24 + y // 8) * 16 :][:14]
            line = store[(tone * 8 + y % 8) * 64 :][:64]
            letters = [byte >> shift & 15 for byte in row for shift in (0, 4)]
            rows.append([(line[4 * n] | line[4 * n + 1] << 8) if line[4 * n + 2] >> x & 1 else 0 for n in letters for x in range(6)])
        return rows

    def test_frames_and_tones(self):
        store = random.Random(8).randbytes(240 * 204 * 2)
        dial, board = self.film(store, 64)
        for value in (64, 65, 254, 47 << 8 | 100, 64):
            b.set_value(board, CPU, value)
            dial.send(board, 0)
            turns = draw(dial)
            self.assertEqual(box(dial, 36, 6, 168, 192), self.look(store, value), value)
            outside = [p for i, p in enumerate(dial.pixels) if not (36 <= i % WIDE < 204 and 6 <= i // WIDE < 198)]
            self.assertEqual(set(outside), {None})
        dial.send(board, 0)
        self.assertLess(dial.turn(), IDLE + 2000)  # the same value again draws nothing
        b.set_value(board, CPU, 90)
        dial.send(board, 0)
        steps = [dial.turn() for _ in range(turns)]
        print(f"\none frame: {turns} turns, {sum(steps)} instructions, at most {max(steps)} in one")
        self.assertLess(max(steps), 300_000)

    def test_nothing_in_the_store_goes_past_the_line(self):
        for fill in (0xFF, 0x00, 0x5A):
            dial, board = self.film(bytes([fill]) * (1 << 20), 0x7FFF)
            before = bytes(dial.ram[BOARD - RAM_AT :])
            draw(dial)
            self.assertEqual(before, bytes(dial.ram[BOARD - RAM_AT :]))


class Limits(unittest.TestCase):
    def watch(self, dial):
        """Writes: our memory, Mountain's screen bytes, the stack and the serial line's buffer. Nothing else."""
        for address, size, by in dial.wrote:
            if address >> 28 != 2 or STACK - DEEP <= address < STACK:
                continue
            if by >= ADDED:
                self.assertTrue(address in (SCREEN, SCREEN + 1, SCREEN + 3) or OURS <= address and address + size <= OURS_END, hex(address))
            else:
                self.assertTrue(0x20000098 <= address < 0x2000009C, hex(address))

    def test_what_is_written(self):
        for screen in (0x61, 0x62, 0x63):
            dial = Dial(DASH)
            enter(dial, screen, 1)
            dial.load(a_board())
            for _ in range(200):
                dial.turn()
                self.watch(dial)

    def test_the_stack(self):
        """Mountain's stack is the 2 KB up to 0x200028e0. Interrupts and the main loop need the rest."""
        stock = Dial(STOCK)
        enter(stock, 0x65, 100)
        stock.turn()
        deepest = STACK
        for screen in (0x61, 0x62, 0x63):
            dial = Dial(DASH)
            enter(dial, screen, 100)
            dial.load(a_board())
            for _ in range(200):
                dial.turn()
                deepest = min(deepest, dial.cpu.deepest)
        print(f"\nstack used here: Mountain's {STACK - 0x40 - stock.cpu.deepest}, ours {STACK - 0x40 - deepest}")
        self.assertGreaterEqual(deepest, STACK - DEEP + 0x40)

    def nonsense(self, seeds):
        """Boards of chance with a right sum: whatever they ask for, nothing breaks and every call ends."""
        for seed in seeds:
            chance = random.Random(seed)
            board = bytearray(chance.randbytes(b.SIZE))
            board[b.PAGES + 7] = chance.randrange(1, 6)
            starts = sorted(chance.randrange(256) for _ in range(6))
            if seed % 3:  # most have few enough items to be drawn
                starts = [min(255, starts[0] + n * chance.randrange(25)) for n in range(6)]
            board[b.PAGES + 8 : b.PAGES + 14] = bytes(starts)
            for i in range(255):  # and kinds that exist
                board[b.ITEMS + 12 * i] = board[b.ITEMS + 12 * i] & ~7 | chance.randrange(5)
            b.put_total(board, chance.choice([b.SIZE, b.SIZE, 0xFFFF]))
            dial = Dial(DASH, seed)
            enter(dial, chance.choice(FIGURES), 1)
            dial.load(board)
            self.assertEqual(dial.get(OURS + 7), 0x6D)
            for _ in range(12):
                self.assertLess(dial.turn(), 8_000_000)
                self.watch(dial)
                self.assertEqual(dial.outside, 0)
                board[: b.LOAD] = chance.randbytes(b.LOAD)
                dial.send(board, 0)
            turn_dial(dial, chance.random() < 0.5)
            for _ in range(3):
                self.assertLess(dial.turn(), 8_000_000)
                self.watch(dial)
                self.assertEqual(dial.outside, 0)
            press(dial, 1)
            self.assertIn(dial.get(SCREEN), FIGURES)

    def test_a_board_without_a_right_sum_is_not_drawn(self):
        for seed in range(30):
            dial = Dial(DASH, seed)
            enter(dial, 0x61, 1)
            dial.set(BOARD, *random.Random(seed).randbytes(b.SIZE))
            dial.set(OURS + 7, 0)
            dial.send(a_board(), 0)
            dial.turn()
            self.assertNotEqual(dial.get(SCREEN + 3), OUR_FACE)


for part in range(8):  # as separate tests they run at the same time
    setattr(Limits, f"test_nonsense_{part}", lambda self, part=part: self.nonsense(range(part, 64, 8)))


if __name__ == "__main__":
    unittest.main()
