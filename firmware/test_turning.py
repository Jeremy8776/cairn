"""Runs turns and presses on our pages: the volume, its page, and the next face.

    python test_turning.py <folder with the images and keyboard-stock.bin> <test names>

test_dash.py runs all of these too. The keyboard's own program is here as well, because it makes a step of
the volume out of the byte that a turn leaves for it.
"""
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))  # python -I leaves it out
from chips import JOB, STATE, DialChip, KeyboardChip
from faces import *

KEYBOARD = (IMAGES / "keyboard-stock.bin").read_bytes()
PAGE_UP, COUNT = OURS + 10, OURS + 12  # which page is on the screen, and the calls since the last turn
UP, DOWN = 0xE9, 0xEA  # what the media keys "volume up" and "volume down" say to a PC


def shown(dial):
    """Our page as it is now, drawn from nothing: what is left of an older one would show as a hole."""
    dial.pixels = [None] * (WIDE * HIGH)
    dial.set(SCREEN + 3, STALE)
    draw(dial)
    return dial.pixels


def face(pages, page, **values):
    """What a page looks like when no one has turned."""
    dial = faced(with_volume(pages, **values), screen=0x61 + page)
    return dial.pixels


def loud(**values):
    """What the page of the volume looks like, drawn as an ordinary one."""
    return faced(with_the_volume_as_a_face(**values)).pixels


def with_the_volume_as_a_face(loud=54):
    board = a_board(pages=[LOUD_PAGE])
    b.set_value(board, LOUD, loud)
    return board


def over(before, after):
    """The pixels of `after` where it drew any, else those of `before`."""
    return [old if new is None else new for old, new in zip(before, after)]


class Case(unittest.TestCase):
    def same(self, a, b):
        """For whole screens: unittest would look for minutes for the best way to tell two apart."""
        self.assertEqual(len(a), len(b))
        wrong = [i for i in range(len(a)) if a[i] != b[i]]
        self.assertFalse(wrong, f"{len(wrong)} pixels differ, the first at {divmod(wrong[0], WIDE) if wrong else 0}")


class Volume(Case):
    def test_a_turn_is_left_for_the_keyboard_on_every_face(self):
        for page in range(5):
            for back, step in ((False, 0x0F), (True, 0xF0)):
                dial = faced(with_volume(5), screen=0x61 + page)
                turn_dial(dial, back)
                self.assertEqual((dial.get(VOLUME), dial.get(TURNS), dial.sent), (step, 0, []))
                self.assertEqual((dial.get(SCREEN), dial.get(SCREEN + 1)), (0x61 + page,) * 2)

    def test_it_is_what_mountains_volume_screen_leaves(self):
        for back in (False, True):
            ours, theirs = faced(with_volume()), Dial(STOCK)
            enter(theirs, 0x41, 33)
            for dial in (ours, theirs):
                turn_dial(dial, back)
            self.assertEqual(ours.get(VOLUME), theirs.get(VOLUME))
            self.assertEqual(ours.get(TURNS), theirs.get(TURNS))

    def test_what_a_turn_writes(self):
        dial = faced(with_volume(3))
        turn_dial(dial)
        ours = {address for address, _, by in dial.wrote if by >= ADDED and not STACK - DEEP <= address < STACK}
        self.assertEqual(ours, {VOLUME, COUNT})

    def test_a_turn_shows_the_page_of_the_volume(self):
        for page in (0, 2):
            dial = faced(with_volume(3), screen=0x61 + page)
            before = list(dial.pixels)
            turn_dial(dial)
            draw(dial)
            self.same(dial.pixels, over(before, loud()))
            self.assertEqual(dial.get(SCREEN + 3), OUR_FACE)

    def test_a_new_volume_shows_while_it_is_up(self):
        dial, board = faced(with_volume()), with_volume(loud=56)
        turn_dial(dial)
        draw(dial)
        dial.send(board, 0)
        draw(dial)
        self.same(shown(dial), loud(loud=56))

    def until_the_face_is_back(self, dial, most=2000):
        for count in range(1, most):
            dial.turn()
            if dial.get(PAGE_UP) != self.volume_page:
                return count
        raise AssertionError("the face does not come back")

    def test_the_face_comes_back_after_the_time_on_the_board(self):
        for hold in (100, 300, 667):
            dial = faced(with_volume(3, hold=hold), screen=0x62)
            before, self.volume_page = list(dial.pixels), 3
            turn_dial(dial)
            self.assertEqual(self.until_the_face_is_back(dial), hold)
            draw(dial)
            self.same(dial.pixels, before)
            self.assertEqual(dial.get(SCREEN), 0x62)

    def test_each_turn_starts_the_time_again(self):
        dial, self.volume_page = faced(with_volume(hold=100)), 1
        for back in (False, False, True, False):
            turn_dial(dial, back)
            for _ in range(80):
                dial.turn()
                self.assertEqual(dial.get(PAGE_UP), self.volume_page)
        self.assertEqual(self.until_the_face_is_back(dial), 20)

    def test_a_new_time_on_the_board_counts_at_once(self):
        dial, self.volume_page = faced(with_volume(hold=100)), 1
        dial.send(with_volume(hold=150), 2 * HOLD - 6)
        dial.turn()
        turn_dial(dial)
        self.assertEqual(self.until_the_face_is_back(dial), 150)

    def test_quick_turns_while_the_page_is_half_drawn(self):
        """Every step goes out, and the page is whole in the end."""
        dial = faced(with_volume(2))
        before = list(dial.pixels)
        for back in (False, False, True, True, True, False):
            turn_dial(dial, back)
            self.assertEqual(dial.get(VOLUME), 0xF0 if back else 0x0F)
            dial.set(VOLUME, 0)  # the keyboard took it
            dial.turn()
        draw(dial)
        self.same(dial.pixels, over(before, loud()))

    def test_both_ways_before_the_keyboard_asks(self):
        dial = faced(with_volume())
        turn_dial(dial)
        turn_dial(dial, back=True)
        self.assertEqual(dial.get(VOLUME), 0xFF)

    def test_a_board_without_that_page_or_time(self):
        """As an older Cairn sends it: the volume still goes, and the face stays."""
        for board in (small(2), with_volume(2, hold=0)):
            dial = faced(board)
            before = list(dial.pixels)
            turn_dial(dial)
            self.assertEqual(dial.get(VOLUME), 0x0F)
            for _ in range(20):
                dial.turn()
            self.same(dial.pixels, before)
            self.assertEqual(dial.get(SCREEN), 0x61)

    def test_chance_in_our_memory_ends_with_the_time(self):
        """After a power cut the count of calls can be anything."""
        for still in (0, 50, 99, 100, 0x7FFF, 0xFFFF):
            dial = faced(with_volume(hold=100))
            before = list(dial.pixels)
            dial.set(COUNT, still & 0xFF, still >> 8)
            for _ in range(100):
                dial.turn()
            draw(dial)
            self.same(dial.pixels, before)
            self.assertEqual(dial.get(PAGE_UP), 0)

    def test_new_pages_while_the_volume_is_up(self):
        """Half of a changed board: Mountain's screen, where a turn is Mountain's. Then ours again."""
        dial, other = faced(with_volume(2)), with_volume(3)
        turn_dial(dial)
        draw(dial)
        dial.set(VOLUME, 0)
        end = int.from_bytes(other[b.PAGES + 4 : b.PAGES + 6], "little")
        places = [p for p in range(b.PAGES, end, b.LOAD)]
        for place in places[1:]:
            dial.send(other, place)
            dial.turn()
        self.assertNotIn(dial.get(SCREEN + 3), (OUR_FACE, STALE))
        turn_dial(dial)
        self.assertEqual((dial.get(VOLUME), dial.get(SCREEN)), (0, 0x62))
        dial.send(other, places[0])
        for _ in range(300):
            dial.turn()
        self.same(shown(dial), shown(faced(with_volume(3), screen=0x62)))

    def test_when_the_marker_goes_the_dial_is_mountains(self):
        dial = faced(with_volume(3))
        turn_dial(dial)
        draw(dial)
        dial.set(VOLUME, 0)
        dial.set(SENT, 0)
        dial.turn()
        self.assertNotIn(dial.get(SCREEN + 3), (OUR_FACE, STALE))
        turn_dial(dial)
        self.assertEqual((dial.get(VOLUME), dial.get(SCREEN)), (0, 0x62))

    def test_while_a_picture_comes_in(self):
        """Nothing is drawn, and the volume still goes."""
        dial = faced(with_volume())
        dial.set(0x20000084, 0xFB)
        turn_dial(dial)
        dial.turn()
        self.assertEqual((dial.get(VOLUME), dial.sent), (0x0F, []))


class Press(Case):
    def test_it_brings_the_next_face(self):
        """No picture of Mountain's in between: the press itself draws nothing, and the next page is ours."""
        for pages in (1, 2, 5):
            dial = faced(with_volume(pages))
            for n in range(1, pages + 2):
                press(dial, 1)
                self.assertEqual((dial.sent, dial.get(0x20000073)), ([], 0))
                self.assertEqual((dial.get(SCREEN), dial.get(SCREEN + 1)), (0x61 + n % pages,) * 2)
                self.same(shown(dial), face(pages, n % pages))

    def test_it_ends_the_page_of_the_volume(self):
        dial = faced(with_volume(3))
        turn_dial(dial)
        draw(dial)
        press(dial, 1)
        draw(dial)
        self.assertEqual((dial.get(SCREEN), dial.get(PAGE_UP)), (0x62, 1))
        self.same(shown(dial), face(3, 1))

    def test_on_a_screen_without_a_page_of_its_own(self):
        """It shows the first page, and goes on from there."""
        dial = faced(with_volume(3), screen=0x65)
        self.same(dial.pixels, face(3, 0))
        press(dial, 1)
        self.assertEqual(dial.get(SCREEN), 0x62)

    def test_what_it_writes(self):
        dial = faced(with_volume(3))
        press(dial, 1)
        ours = {address for address, _, by in dial.wrote if by >= ADDED and not STACK - DEEP <= address < STACK}
        self.assertEqual(ours, {SCREEN, SCREEN + 1, SCREEN + 3, COUNT})

    def test_two_presses_bring_the_first_face(self):
        """From any face and from the page of the volume, without Mountain's menu in between."""
        for page in range(5):
            for turned in (False, True):
                dial = faced(with_volume(5), screen=0x61 + page)
                if turned:
                    turn_dial(dial)
                    draw(dial)
                press(dial, 2)
                self.assertEqual((dial.sent, dial.get(0x20000073)), ([], 0))
                self.assertEqual((dial.get(SCREEN), dial.get(SCREEN + 1)), (0x61, 0x61))
                self.same(shown(dial), face(5, 0))

    def without_our_pages(self, times, part):
        """The same bytes to the screen and the same memory on every screen."""
        for screen in range(part, 256, 4):
            dials = [Dial(image) for image in (STOCK, DASH)]
            for dial in dials:
                enter(dial, screen, 33)
                press(dial, times)
            a, b_ = dials
            self.assertTrue(a.sent == b_.sent and a.pixels == b_.pixels, hex(screen))
            self.assertEqual(a.ram[: 0x28E0 - DEEP], b_.ram[: 0x28E0 - DEEP], hex(screen))
            self.assertEqual(a.ram[0x28E0:], b_.ram[0x28E0:], hex(screen))


class TheFirstFaceIsHome(Case):
    """While the PC sends, no screen of Mountain's stays."""

    def every_screen(self, part):
        """Whatever is up, and whatever Mountain's program left in the byte that says whose picture it is."""
        board = with_volume(3)
        whole = [face(3, page) for page in range(3)]
        for screen in range(part, 256, 8):
            for digits in (0, 1, STALE, OUR_FACE):
                dial = faced(board)
                enter(dial, screen, 33)
                dial.set(SCREEN + 3, digits)
                dial.set(PAGE_UP, 4)
                dial.turn()
                page = screen - 0x61 if 0x61 <= screen < 0x64 else 0
                self.assertEqual((dial.get(SCREEN), dial.get(SCREEN + 1)), (0x61 + page,) * 2, hex(screen))
                dial.pixels = [None] * (WIDE * HIGH)
                dial.set(SCREEN + 3, STALE)
                draw(dial)
                self.assertEqual((dial.get(SCREEN + 3), dial.get(PAGE_UP)), (OUR_FACE, page))
                self.same(dial.pixels, whole[page])

    def test_the_screensaver_gives_way(self):
        """Mountain's own routine starts it, with each thing it can show. It was up when the PC started to send."""
        for shows in range(15):
            dial = Dial(DASH)
            enter(dial, 0x60, 33)
            dial.set(SCREEN + 0x22, shows << 4 | 1)
            dial.set(SCREEN, 0)
            dial.call(0x9968, 0x4000, r14=0x4001)
            dial.load(with_volume(3))
            draw(dial)
            self.assertIn(dial.get(SCREEN), (0x61, 0x62, 0x63))
            self.same(shown(dial), face(3, dial.get(SCREEN) - 0x61))

    def test_when_the_pc_starts_to_send(self):
        """The menu is up. Nothing changes until the whole board is there, then the first face comes."""
        dial = Dial(DASH)
        enter(dial, 0x60, 33)
        dial.turn()
        self.assertEqual(dial.get(SCREEN), 0x60)
        dial.load(with_volume(3))
        draw(dial)
        self.assertEqual(dial.get(SCREEN), 0x61)
        self.same(shown(dial), face(3, 0))

    def test_the_menu_is_there_without_the_pc(self):
        """The marker goes, two presses bring Mountain's menu, and with the PC the first face is back."""
        dial = faced(with_volume(3), screen=0x62)
        dial.set(SENT, 0)
        dial.turn()
        press(dial, 2)
        for _ in range(20):
            dial.turn()
        self.assertEqual(dial.get(SCREEN), 0x60)
        dial.send(with_volume(3), 0)
        draw(dial)
        self.assertEqual(dial.get(SCREEN), 0x61)
        self.same(shown(dial), face(3, 0))

    def test_after_the_screen_was_off(self):
        """The first turn or press brings back the light, by Mountain's own way, and the same face."""
        dial = faced(with_volume(3), screen=0x62)
        dial.call(0x74B8, 0x4000, r14=0x4001)
        draw(dial)
        self.assertEqual((dial.get(SCREEN), dial.get(VOLUME)), (0x62, 0))
        self.same(shown(dial), face(3, 1))

    def test_a_face_that_is_taken_off(self):
        """The fifth is up when the PC sends a board of three."""
        dial = faced(with_volume(5), screen=0x65)
        dial.load(with_volume(3))
        draw(dial)
        self.assertEqual(dial.get(SCREEN), 0x61)
        self.same(shown(dial), face(3, 0))


for part in range(8):  # as separate tests they run at the same time
    setattr(TheFirstFaceIsHome, f"test_every_screen_gives_way_{part}", lambda self, part=part: self.every_screen(part))
    setattr(Press, f"test_{part // 4 + 1}_without_our_pages_is_mountains_{part % 4}", lambda self, part=part: self.without_our_pages(part // 4 + 1, part % 4))


class Talking(DialChip):
    """The dial while it answers the keyboard. It dims its own light then too, which is left out here."""

    LIGHT = range(0x4006E000, 0x4006F000)

    def other_read(self, address, size):
        return 0 if address in self.LIGHT else super().other_read(address, size)

    def other_write(self, address, size, value):
        if address not in self.LIGHT:
            super().other_write(address, size, value)


class Keys(KeyboardChip):
    """The keyboard's side: its talk with the dial, its look at the keys, and what it tells the PC."""

    START, SCAN, REPORT, SEND = 0x1B0B8, 0x1AF40, 0x1BBCC, 0x191A4
    TOLD, READY, PROFILE = 0x200002B3, 0x20000030, 0x200000F2
    STORED, FOUND, PARCEL = 0x134B0, 0x20001160, 0x20002943

    def __init__(self, dial):
        chip = Talking(DASH)
        chip.ram = dial.ram  # the same dial, for its talk with the keyboard
        super().__init__(KEYBOARD, chip)
        self.said = []
        self.put(self.PROFILE, 1)
        self.call(self.START, {}, 0x20006000)
        self.keep(bytes(dial.ram[SENT - RAM_AT :][:20]))

    def keep(self, parcel):
        """The last parcel from the PC. The keyboard tells the dial one byte of it with a poll, over and over."""
        at = self.PARCEL - RAM_AT
        self.ram[at : at + 20] = parcel

    def stored(self, cpu):
        """The keyboard looks up what the user made of a key. Nothing: the store is empty."""
        self.ram[self.FOUND - RAM_AT : self.FOUND - RAM_AT + cpu.r[1]] = b"\xff" * cpu.r[1]

    def poll(self, screen):
        """One question to the dial, then the keyboard's look at its keys, then the reports to the PC."""
        self.put(self.TOLD, screen)
        self.put(self.TOLD + 1, screen)  # a new screen is a story of its own
        self.put(STATE, 0xA300, 2)
        self.put(JOB, 0xA300, 2)
        self.call(self.LOOP, {self.TELL_AND_HEAR: self.tell_and_hear}, 0x20006000)
        self.call(self.SCAN, {self.STORED: self.stored}, 0x20006000)
        for _ in range(3):
            self.put(self.READY, 1, 4)
            self.call(self.REPORT, {self.SEND: lambda cpu: self.said.append(self.bytes(cpu.r[1], cpu.r[2]))}, 0x20006000)


class TheKeyboard(Case):
    def steps(self, dial, turns):
        """What the PC hears when the dial is turned, one poll after each step and one without."""
        keys = Keys(dial)
        for back in turns:
            turn_dial(dial, back)
            keys.poll(dial.get(SCREEN))
            self.assertEqual(dial.get(VOLUME), 0)
            dial.turn()
            keys.poll(dial.get(SCREEN))
        return [said[1] | said[2] << 8 for said in keys.said if said[0] == 1]

    def test_a_turn_is_a_step_of_the_volume_on_every_face(self):
        for page in range(5):
            dial = faced(with_volume(5), screen=0x61 + page)
            heard = self.steps(dial, [False, False, True, False, True, True])
            self.assertEqual([h for h in heard if h], [UP, UP, DOWN, UP, DOWN, DOWN])

    def test_the_board_comes_through_the_keyboard_meanwhile(self):
        """A new volume from the PC, while the dial is turned: byte by byte over the keyboard's own round."""
        dial = faced(with_volume(hold=400))
        keys = Keys(dial)
        turn_dial(dial)
        keys.poll(0x61)
        keys.keep(b.parcel(with_volume(hold=400, loud=56), 0, dial.phase ^ 1))
        for _ in range(60):
            keys.poll(0x61)
            dial.turn()
        self.same(shown(dial), loud(loud=56))
        self.assertEqual([said.hex() for said in keys.said], ["01e900", "010000"])

    def test_nothing_is_heard_without_a_turn(self):
        dial = faced(with_volume())
        keys = Keys(dial)
        for _ in range(40):
            keys.poll(0x61)
            dial.turn()
        self.assertEqual((keys.said, dial.get(SCREEN + 3)), ([], OUR_FACE))


if __name__ == "__main__":
    unittest.main()
