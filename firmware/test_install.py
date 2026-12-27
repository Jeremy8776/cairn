"""Tests the installer against Mountain's own keyboard and dial code. Sends nothing to a keyboard.

    python test_install.py <folder with dial-stock.bin, dial-dash.bin and keyboard-stock.bin> [test names]

The rule behind most tests: whatever goes wrong, the dial ends with its old program or with the
whole new one, and the keyboard's own flash is never written (chips.py stops at the first try).
"""
import contextlib
import ctypes
import hashlib
import json
import shutil
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import usb
from build import stock
from chips import FLAGS, HERE, IDLE, JOB, PROGRAM, SPARE, STATE, Cable, DialChip, KeyboardChip
from install import START, Installer, Refused, Stopped, read_images, rivals, run, version
from parallel import everything

IMAGES = Path(sys.argv.pop(1)) if len(sys.argv) > 1 else Path(".")
STOCK = stock(IMAGES / "dial-stock.bin")
DASH = (IMAGES / "dial-dash.bin").read_bytes()
KEYBOARD = (IMAGES / "keyboard-stock.bin").read_bytes()
KEYBOARD_SHA256 = "1931665d56f4414d0d44d189e8d78a481f8d99a3bc251be861154484e117c21a"
SHORT = DASH[:300]  # five blocks, the last one not full
KEYS = 0x200011E0  # not zero: a key is held down
QUIET = '"explorer.exe","1","Console","1","1 K"\n'


def bench(cable=Cable):
    dial = DialChip(STOCK)
    keyboard = KeyboardChip(KEYBOARD, dial)
    wire = cable(keyboard)
    return dial, keyboard, wire, Installer(wire, lambda text: None, keyboard.sleep)


def mend(program):
    """Without the words the dial fills in itself: size, sum, header sum, and the two marks after them."""
    return program[:0x14] + bytes(8) + program[0x1C:0x60] + bytes(12) + program[0x6C:]


def starts(wire):
    return [i for i, data in enumerate(wire.sent) if data[:3] == bytes([0xAA, 0x55, START])]


class Case(unittest.TestCase):
    def has(self, dial, program):
        self.assertEqual(mend(bytes(dial.flash[PROGRAM : PROGRAM + len(program)])), mend(program))

    def old_or_whole(self, dial, keyboard, image):
        """Lets time pass and restarts the dial, as pulling the plug does. True if it has the new program."""
        keyboard.sleep(3)
        dial.restart()
        new = hasattr(dial, "installed")
        self.has(dial, image if new else STOCK)
        self.assertTrue(all(at >= SPARE or FLAGS <= at < FLAGS + 8 for at in dial.touched))
        return new


class ItWorks(Case):
    def whole(self, image):
        dial, keyboard, wire, installer = bench()
        installer.install(image)
        self.has(dial, STOCK)
        self.assertTrue(installer.back())
        self.has(dial, image)
        self.assertEqual(dial.installed, (len(image), sum(image) & 0xFFFF))
        self.assertEqual(keyboard.late, 0)

    def test_mountains_own(self):
        self.whole(STOCK)

    def test_ours(self):
        self.whole(DASH)

    def test_the_keyboard_image_is_the_one_we_read(self):
        self.assertEqual(hashlib.sha256(KEYBOARD).hexdigest(), KEYBOARD_SHA256)

    def test_the_dial_is_chosen_and_read_back_right_before_the_start(self):
        _, _, wire, installer = bench()
        installer.install(SHORT)
        (start,) = starts(wire)
        self.assertEqual(wire.sent[start - 2][:4], b"\xaa\x55\x21\x01")
        self.assertEqual(wire.sent[start - 1][:3], b"\xaa\x55\x22")

    def test_a_key_held_down_only_makes_it_wait(self):
        dial, keyboard, wire, installer = bench()
        keyboard.put(KEYS, 4)
        turn = keyboard.turn

        def let_go():
            if keyboard.passes == 700:
                keyboard.put(KEYS, 0)
            turn()

        keyboard.turn = let_go
        installer.install(SHORT)
        self.assertGreater(len(starts(wire)), 1)
        self.assertTrue(installer.back())
        self.has(dial, SHORT)


class ItDoesNotStart(Case):
    def refused(self, prepare, image=SHORT):
        dial, keyboard, wire, installer = bench()
        prepare(dial, keyboard)
        with self.assertRaises(Stopped):
            installer.install(image)
        self.assertEqual(dial.touched, set())
        return wire

    def test_without_a_dial(self):
        self.assertEqual(starts(self.refused(lambda dial, keyboard: keyboard.put(HERE, 0))), [])

    def test_while_the_dial_comes_up_and_the_keyboard_itself_is_still_chosen(self):
        """The dangerous one: the keyboard answers "busy", keeps the old choice and would write itself."""

        def prepare(dial, keyboard):
            keyboard.put(IDLE + 3, 0)
            keyboard.put(STATE, 2, 2)
            keyboard.put(JOB, 0xA300, 2)
            keyboard.call = lambda start, *rest, call=keyboard.call: call(start, *rest) if start == keyboard.ANSWER else None

        self.assertEqual(starts(self.refused(prepare)), [])

    def test_when_another_part_is_read_back(self):
        for part in (0, 2, 3, 4, 0xFF):

            class Wrong(Cable):
                def get(self):
                    answer = bytearray(super().get())
                    if answer[2] == 0x22:
                        answer[4] = part
                    return bytes(answer)

            dial, _, wire, installer = bench(Wrong)
            with self.assertRaises(Stopped):
                installer.install(SHORT)
            self.assertEqual((starts(wire), dial.touched), ([], set()))

    def test_when_the_dial_has_another_name_or_version(self):
        for said in (b"\x82\x32\x01\x00\x24\x00", b"\x0b\x06\x1f\x7a\x25\x00", bytes(6), b"\xff" * 6):

            def prepare(dial, keyboard):
                dial.answer_with = lambda command, real: said if command == 0xA100 else real

            self.assertEqual(starts(self.refused(prepare)), [])

    def test_while_a_key_stays_down(self):
        self.refused(lambda dial, keyboard: keyboard.put(KEYS, 4))

    def test_with_an_image_the_dial_cannot_hold(self):
        self.assertEqual(starts(self.refused(lambda dial, keyboard: None, STOCK + bytes(5000))), [])
        self.assertEqual(starts(self.refused(lambda dial, keyboard: None, bytes(300))), [])


class ItBreaks(Case):
    def every_report(self, spoil):
        """Spoils each report in turn. `spoil` gets the cable's own put, and what was to be sent."""
        ends = []
        for victim in range(100):
            hit = []

            class Bad(Cable):
                def put(self, data):
                    if len(self.sent) == victim and not hit:
                        hit.append(self.sent.append(bytes(data)))
                        spoil(super().put, self.keyboard, data)
                    else:
                        super().put(data)

            dial, keyboard, _, installer = bench(Bad)
            good = True
            try:
                installer.install(SHORT)
            except (Stopped, OSError):
                good = False
            new = self.old_or_whole(dial, keyboard, SHORT)
            if good:
                self.assertTrue(new)
            elif new:  # then the installer must know that this can be
                self.assertTrue(installer.last_sent)
            ends.append((good, new))
            if not hit:
                break
        self.assertGreater(len(ends), 12)
        self.assertEqual(ends[-1], (True, True))
        return ends

    def test_a_lost_report(self):
        self.every_report(lambda put, keyboard, data: None)

    def test_a_report_that_comes_twice(self):
        def twice(put, keyboard, data):
            put(data)
            keyboard.sleep(0.002)
            put(data)

        self.every_report(twice)

    def test_a_late_report(self):
        def late(put, keyboard, data):
            keyboard.sleep(0.05)
            put(data)

        self.assertTrue(all(good for good, _ in self.every_report(late)))

    def test_a_damaged_report(self):
        def damaged(put, keyboard, data):
            put(bytes([data[0] ^ 1]) + data[1:])

        self.every_report(damaged)

    def test_a_cable_that_fails(self):
        def fails(put, keyboard, data):
            raise OSError("gone")

        self.assertFalse(any(good for good, _ in self.every_report(fails)[:-1]))

    def test_a_block_with_other_contents_is_refused_by_the_dial(self):
        class Bad(Cable):
            def put(self, data):
                super().put(data.replace(SHORT[128:136], bytes(8)) if data == SHORT[128:192] else data)

        dial, keyboard, _, installer = bench(Bad)
        with self.assertRaises(Refused):
            installer.install(SHORT)
        self.assertFalse(self.old_or_whole(dial, keyboard, SHORT))

    def test_the_plug_pulled_in_the_middle(self):
        for count in (1, 40, 400, 840):
            dial, keyboard, wire, installer = bench()

            class Pulled(Exception):
                pass

            def put(data, real=wire.put):
                if len([1 for sent in wire.sent if sent[:2] != b"\xaa\x55"]) > count * 2:
                    raise Pulled
                real(data)

            wire.put = put
            with self.assertRaises(Pulled):
                installer.install(DASH)
            dial.restart()
            self.has(dial, STOCK)

    def test_a_keyboard_that_is_slow(self):
        for pace in (300, 120, 60, 30):
            dial, keyboard, _, installer = bench()
            keyboard.pace = pace
            with contextlib.suppress(Stopped):
                installer.install(SHORT)
            self.old_or_whole(dial, keyboard, SHORT)


class TheRun(Case):
    def setUp(self):
        self.folder = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.folder)
        (self.folder / "dial-stock.bin").write_bytes(STOCK)
        (self.folder / "dial-dash.bin").write_bytes(DASH)
        self.said = []
        self.opened = 0

    def mark_as_tested(self):
        (self.folder / "tested.txt").write_text(hashlib.sha256(DASH).hexdigest())

    def go(self, which, install=True, listing=QUIET, prepare=lambda dial, keyboard: None):
        self.dial, keyboard, wire, _ = bench()
        prepare(self.dial, keyboard)

        def open_channel():
            self.opened += 1
            return wire

        return run(self.folder, which, install, open_channel, keyboard.sleep, listing, self.said.append, self.folder / "dial.json")

    def test_without_the_word_install_nothing_is_even_opened(self):
        self.assertEqual((self.go("stock", install=False), self.opened), (0, 0))

    def test_ours_only_after_mountains_own(self):
        self.mark_as_tested()
        self.assertEqual((self.go("dash"), self.opened), (1, 0))
        self.assertEqual(self.go("stock"), 0)
        self.assertEqual(self.go("dash"), 0)
        self.has(self.dial, DASH)

    def test_a_failed_first_run_does_not_open_the_way_for_ours(self):
        self.mark_as_tested()
        self.assertEqual(self.go("stock", prepare=lambda dial, keyboard: keyboard.put(HERE, 0)), 1)
        self.assertIn("old program", self.said[-1])
        self.assertEqual(self.go("dash"), 1)

    def test_cairn_hears_which_version_is_on_the_dial(self):
        self.mark_as_tested()
        known = lambda: json.loads((self.folder / "dial.json").read_text())
        self.go("stock", install=False)
        self.assertFalse((self.folder / "dial.json").exists())
        self.go("stock")
        self.assertEqual(known(), {"program": 0})
        (self.folder / "dial.json").write_text('{"program": 4, "shapes": 7}')
        self.assertEqual(self.go("stock", prepare=lambda dial, keyboard: keyboard.put(HERE, 0)), 1)
        self.assertEqual(known(), {"program": 4, "shapes": 7})  # nothing has changed
        self.go("dash")
        self.assertEqual(known(), {"program": 5, "shapes": 7})
        self.assertEqual([version("dash", b"new"), version("stock", STOCK)], [5, 0])

    def test_not_while_cairn_or_base_camp_is_open(self):
        for name in ("Cairn.exe", "BaseCamp.Service.exe", "Base Camp.exe", "BaseCamp.UI.exe"):
            listing = QUIET + f'"{name}","77","Console","1","9 K"\n'
            self.assertEqual(rivals(listing), [name.lower()])
            self.assertEqual((self.go("stock", listing=listing), self.opened), (1, 0))

    def test_only_the_two_images(self):
        with self.assertRaises(SystemExit):
            read_images(self.folder, "dash")  # not tested yet
        self.mark_as_tested()
        self.assertEqual(read_images(self.folder, "dash"), DASH)
        for name, which in (("dial-dash.bin", "dash"), ("dial-stock.bin", "stock")):
            path = self.folder / name
            data = bytearray(path.read_bytes())
            data[0x9000] ^= 1
            path.write_bytes(data)
            with self.assertRaises(SystemExit):
                read_images(self.folder, which)


class Windows(Case):
    def test_sizes_windows_expects(self):
        sizes = [ctypes.sizeof(kind) for kind in (usb.Guid, usb.Interface, usb.Attributes, usb.Caps)]
        self.assertEqual(sizes, [16, 32, 12, 64])


if __name__ == "__main__":
    if len(sys.argv) > 1:
        unittest.main()
    sys.exit(not everything(__file__, sys.modules[__name__], IMAGES))
