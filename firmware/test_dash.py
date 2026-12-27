"""Runs the patched dial program on the PC and compares it with Mountain's.

    python test_dash.py <folder with dial-stock.bin and dial-dash.bin, made by build.py> [test names]

Without names every test of this file, test_pages.py and test_turning.py runs in a process of its own, eight at a time.
This file is about Mountain's program: that it stays as it was, and comes back. Our pages are in the others.
"""
import hashlib
import sys
import unittest
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))  # python -I leaves it out
from build import LIMIT, LOADS_AT, SIZE, call
from check import goes_to, problems
from dial import MOVING
from faces import *
from parallel import everything
from thumb import Cpu, Fault

PARCEL = b.parcel(a_board(), b.PAGES, 1)


class TheReader(unittest.TestCase):
    """The stand-in chip must itself be right: Mountain's own division is the check."""

    def test_division(self):
        for a in (0, 1, 9, 10, 99, 100, 255, 1000, 65535, 0x7FFFFFFF, 0xFFFFFFFF):
            for b in (1, 3, 10, 100, 1000, 0x10000):
                dial = Dial(STOCK)
                dial.call(0x3CF8, 0x4000, r0=a, r1=b, r14=0x4001)
                self.assertEqual((dial.cpu.r[0], dial.cpu.r[1]), divmod(a, b))

    def test_flags(self):
        cpu = Cpu(None, 0)
        for a in (0, 1, 0x7FFFFFFF, 0x80000000, 0xFFFFFFFF):
            for b in (0, 1, 0x7FFFFFFF, 0x80000000, 0xFFFFFFFF):
                cpu.add(a, ~b, 1)
                signed = lambda v: v - (1 << 32) if v >> 31 else v
                told = [cpu.holds(c) for c in (0, 2, 8, 10, 12)]
                self.assertEqual(told, [a == b, a >= b, a > b, signed(a) >= signed(b), signed(a) > signed(b)])


    def test_the_quick_way_is_the_same(self):
        dials = [Dial(DASH, quick=quick) for quick in (True, False)]
        for dial in dials:
            enter(dial, 0x61, 12)
            dial.load(a_board())
            dial.turn()
            dial.set(SENT, 0)  # and give the screen back: the store, the digits and the ring
            dial.turn()
        self.assertGreater(dials[0].painted, WIDE * HIGH)
        self.assertEqual(dials[0].sent, dials[1].sent)
        self.assertEqual(dials[0].pins, dials[1].pins)
        self.assertEqual(dials[0].cpu.deepest, dials[1].cpu.deepest)
        self.assertEqual(dials[0].ram[:0x28E0 - DEEP], dials[1].ram[:0x28E0 - DEEP])
        print(f"\ninstructions: quick {dials[0].cpu.steps}, real {dials[1].cpu.steps}")


class TheImage(unittest.TestCase):
    def test_only_the_calls_and_the_end_differ(self):
        self.assertEqual(problems(STOCK, DASH), [])

    def test_the_checker_sees_a_change(self):
        for at in (0, 0x400, 0x3839, 0x383E, 0x8091, 0x8096, 0x8DF1, 0x8DF6, SIZE - 1):
            bad = bytearray(DASH)
            bad[at] ^= 1
            self.assertTrue(problems(STOCK, bytes(bad)), hex(at))
        self.assertTrue(problems(STOCK, DASH.ljust(LIMIT + 20, b"\0")))
        self.assertTrue(problems(STOCK, DASH.replace(call(0xB892, ADDED), call(0xB892, ADDED + 4))))
        for hook in (0xC5F2, 0x703A):
            at = hook - LOADS_AT
            handled = goes_to(hook, DASH[at : at + 4])
            for wrong in (ADDED, handled + 2, 0x77C4, 0x7050, LOADS_AT + len(DASH)):
                bad = DASH[:at] + call(hook, wrong) + DASH[at + 4 :]
                self.assertTrue(problems(STOCK, bad), hex(wrong))

    def test_reading_a_call(self):
        for to in (0x4000, 0x77C4, 0xC5F4, 0x10AEC, 0x11A00):
            self.assertEqual(goes_to(0xC5F2, call(0xC5F2, to)), to)
        self.assertIsNone(goes_to(0xC5F2, bytes(4)))


class WithoutTheMarker(unittest.TestCase):
    """The same bytes to the screen, the same memory, the same registers as Mountain's program."""

    def same(self, screen, value, sent=(), digits=0, moving=0):
        dials = [Dial(image) for image in (STOCK, DASH)]
        for dial in dials:
            enter(dial, screen, value)
            dial.set(SCREEN + 3, digits)
            dial.set(MOVING, moving)
            dial.set(SENT, *sent)
            dial.turn()
        a, b = dials
        self.assertEqual(a.sent, b.sent)
        self.assertEqual(a.ram[:0x28E0 - DEEP], b.ram[:0x28E0 - DEEP])  # all but the stack
        self.assertEqual(a.ram[0x28E0:], b.ram[0x28E0:])
        self.assertEqual(a.cpu.r[4:14], b.cpu.r[4:14])
        return a

    def test_every_figure_screen(self):
        for screen in FIGURES:
            for value in (0, 9, 10, 99, 100):
                self.assertGreater(self.same(screen, value).painted, 0)

    def test_every_other_screen(self):
        for screen in set(range(256)) - set(FIGURES):
            self.same(screen, 5)

    def test_near_markers(self):
        """Among them the parcels of the dash that was on the dial before this one."""
        for sent in [(0x34,), (0, 0x35), (0xB4,) * 20, (100,) * 20, (0xFF,) * 20, (0xCA, 0x1D, 1, 2, 3)]:
            self.same(0x65, 42, sent)

    def test_while_a_picture_comes_in(self):
        self.same(0x65, 42, moving=0xFB)

    def through_the_screens(self, back):
        """Mountain's own way through the screens: the same bytes and memory from the first step on."""
        dials = [Dial(image) for image in (STOCK, DASH)]
        for dial in dials:
            enter(dial, 0x61, 42)
            for _ in range(5):
                turn_dial(dial, back)
                dial.turn()
            press(dial, 2)
            turn_dial(dial, back)
        a, b_ = dials
        self.assertEqual(a.pixels, b_.pixels)
        self.assertEqual(a.ram[:0x28E0 - DEEP], b_.ram[:0x28E0 - DEEP])

    def test_turning_on(self):
        self.through_the_screens(False)

    def test_turning_back(self):
        self.through_the_screens(True)


class WithoutGoodPages(WithoutTheMarker):
    """The marker alone changes nothing on the screen or in Mountain's memory: only our own memory is written."""

    def same(self, screen, value, sent=PARCEL, digits=0, moving=0):
        dials = [Dial(image) for image in (STOCK, DASH)]
        for dial in dials:
            enter(dial, screen, value)
            dial.set(SCREEN + 3, digits)
            dial.set(MOVING, moving)
            dial.set(SENT, *sent)
            dial.turn()
        a, b_ = dials
        self.assertEqual(a.sent, b_.sent)
        self.assertEqual(a.ram[:0x28E0 - DEEP], b_.ram[:0x28E0 - DEEP])
        self.assertEqual(a.ram[0x28E0:0x3000], b_.ram[0x28E0:0x3000])
        self.assertEqual(a.cpu.r[4:14], b_.cpu.r[4:14])
        return a

    test_near_markers = test_turning_on = test_turning_back = None


class GivingTheScreenBack(unittest.TestCase):
    def back(self, dial, screen, value):
        """The figure and the ring must be drawn afresh over Mountain's own picture."""
        base = 0x240000 + (screen & 15) * 0x18000
        corner = Dial.stored(base) | Dial.stored(base + 1) << 8
        self.assertEqual(dial.pixels[0], corner)
        self.assertNotEqual(dial.get(SCREEN + 3), OUR_FACE)
        self.assertEqual(dial.get(SCREEN + 4), value)
        plain = Dial(STOCK)
        enter(plain, screen, value)
        plain.turn()
        for ours, theirs in zip(dial.pixels, plain.pixels):
            if theirs is not None:
                self.assertEqual(ours, theirs)

    def test_when_the_marker_goes(self):
        for screen in FIGURES:
            for value in (0, 9, 33, 100):
                dial = faced(small(5), screen=screen)
                dial.figure(screen, value)
                dial.set(SENT, 0)
                dial.turn()
                self.back(dial, screen, value)

    def test_when_the_marker_goes_right_after_a_press(self):
        dial = faced(small(3), screen=0x61)
        press(dial, 1)
        dial.figure(0x62, 44)
        dial.set(SENT, 0)
        dial.turn()
        self.back(dial, 0x62, 44)

    def test_when_the_pc_goes_quiet(self):
        dial = faced(small(5), screen=0x65)
        for count in range(TOO_OLD + 10):
            dial.turn()
            if dial.get(SCREEN + 3) != OUR_FACE:
                break
        self.assertTrue(TOO_OLD - 200 < count <= TOO_OLD, count)
        self.back(dial, 0x65, 33)
        for _ in range(50):  # and it stays so while the keyboard repeats the old bytes
            dial.turn()
            self.assertNotEqual(dial.get(SCREEN + 3), OUR_FACE)
        turn_dial(dial)  # and the dial is Mountain's again
        self.assertEqual(dial.get(SCREEN), 0x61)
        self.assertLess(dial.get(SCREEN + 3), STALE)
        dial.send(small(5), 0)
        dial.turn()
        self.assertEqual(dial.get(SCREEN + 3), OUR_FACE)

    def test_a_page_that_breaks_goes_away(self):
        """The sum no longer fits: Mountain's screen comes up, and ours again once it is mended."""
        dial, bad = faced(small(5), screen=0x65), small(5)
        bad[b.ITEMS + 3] ^= 4
        dial.send(bad, b.ITEMS)
        dial.turn()
        self.back(dial, 0x65, 33)
        dial.send(small(5), b.ITEMS)
        dial.turn()
        self.assertEqual(dial.get(SCREEN + 3), OUR_FACE)

    def way_in(self, way, screen, **before):
        """Runs Mountain's own routine that brings a screen up, over our page. Ours must follow it."""
        dial = faced(small(5))
        for place, value in before.items():
            dial.set(SCREEN + int(place[1:], 16), value)
        dial.call(way, 0x4000, r14=0x4001)
        self.assertEqual(dial.get(SCREEN), screen)
        self.assertNotEqual(dial.get(SCREEN + 3), OUR_FACE)
        self.assertGreaterEqual(dial.painted, WIDE * HIGH)
        draw(dial)
        self.assertEqual(dial.get(SCREEN + 3), OUR_FACE)
        for mine, first in zip(dial.pixels, faced(small(5), screen=screen).pixels):
            if first is not None:
                self.assertEqual(mine, first)

    def test_in_by_the_menu(self):
        self.way_in(0x7050, 0x61, _0=0x60)

    def test_in_by_coming_back(self):
        for screen in FIGURES:
            self.way_in(0x74B8, screen, _0=0, _1=screen)

    def test_in_by_the_screensaver(self):
        for screen in FIGURES:
            self.way_in(0x9968, screen, _22=(screen - 0x58) << 4)

    def test_nothing_is_drawn_while_a_picture_comes_in(self):
        for place in (0, b.PAGES):  # new values, and new pages
            dial, new = faced(small()), small()
            b.set_value(new, CPU, 99)
            new[b.PAGES + 8] = 1
            b.put_total(new, b.PAGES + 4) if place else None
            dial.set(MOVING, 0xFB)
            dial.send(new, place)
            dial.turn()
            dial.turn()
            self.assertEqual(dial.sent, [])


class WhenItGoesWrong(unittest.TestCase):
    def restart(self, dial):
        """The watchdog restarts the dial. Mountain's start clears its memory, but not ours."""
        dial.ram[:0x28E0] = bytes(0x28E0)
        dial.pins = Dial(DASH).pins
        enter(dial, 0x65, 33)

    def test_a_drawing_that_hung_is_not_tried_again(self):
        dial = Dial(DASH)
        enter(dial, 0x61, 33)
        dial.load(a_board())
        with self.assertRaises(Fault):
            dial.call(HOOK, AFTER, limit=5000, r4=RAM_AT)
        self.restart(dial)
        for _ in range(5):
            dial.send(a_board(), b.PAGES)
            dial.turn()
            self.assertNotEqual(dial.get(SCREEN + 3), OUR_FACE)
            turn_dial(dial)
            press(dial, 1)
            self.assertNotEqual(dial.get(SCREEN + 3), STALE)
            self.assertEqual(dial.get(VOLUME), 0)

    def test_after_another_restart_the_page_comes_back(self):
        dial = faced(small(5), screen=0x65)
        self.restart(dial)
        dial.send(small(5), 0)
        dial.turn()
        self.assertEqual(dial.get(SCREEN + 3), OUR_FACE)

    def test_any_start_of_our_memory_is_fine(self):
        whole = faced(small()).pixels
        for noise in range(1, 40):
            self.assertEqual(faced(small(), noise=noise).pixels, whole)


def main():
    """All tests. When all are good the installer may use this image, and tested.txt says so."""
    import test_pages
    import test_turning

    note = IMAGES / "tested.txt"
    note.unlink(missing_ok=True)
    here = Path(__file__).resolve()
    files = [(here, sys.modules[__name__]), (here.with_name("test_pages.py"), test_pages), (here.with_name("test_turning.py"), test_turning)]
    with ThreadPoolExecutor(len(files)) as pool:  # thirty at a time in all
        good = list(pool.map(lambda f: everything(*f, IMAGES), files))
    if not all(good):
        sys.exit(1)
    note.write_text(hashlib.sha256(DASH).hexdigest())


if __name__ == "__main__":
    unittest.main() if len(sys.argv) > 1 else main()
