"""What the tests of the dashes share: the two images, a board that uses everything, and ways onto the screen."""
import random
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))  # python -I leaves it out
import board as b
from build import LOADS_AT, SIZE
from dial import AFTER, HIGH, HOOK, OURS, RAM_AT, SCREEN, SENT, STACK, WIDE, Dial

IMAGES = Path(sys.argv.pop(1)) if len(sys.argv) > 1 else Path(".")
STOCK, DASH = ((IMAGES / name).read_bytes() for name in ("dial-stock.bin", "dial-dash.bin"))
ADDED = LOADS_AT + SIZE
TOO_OLD = 4000
IDLE = 2000  # instructions: more than a turn takes when there is nothing to draw
DEEP = 0x200  # what the stack may use, of its 2 KB. Left out when memory is compared
FIGURES = range(0x61, 0x66)
BOARD, OURS_END = OURS + 0x240, OURS + 0x240 + b.SIZE
OUR_FACE, STALE = 0xDA, 0xD9
CPU, GPU, RAM, HEAD, STILL, LOUD = range(6)  # values. STILL never changes
HOLD = 17  # and the one that the dial knows: how long the page of the volume stays
VOLUME, TURNS = 0x20000086, 0x200000C6  # what goes to the keyboard as volume, and a turn on its way there
HISTORY, SERIES, LENGTH = 0x40, 3, 60
DIGIT, LABEL = (9, 11), (20, 8)


def some_signs():
    """Ten digits and a label: any shapes will do, with the empty edge that real ones have."""
    chance, out = random.Random(5), b""
    for wide, high in [DIGIT] * 10 + [LABEL]:
        levels = [chance.randrange(4) if 0 < x < wide - 1 and 0 < y < high - 1 else 0 for y in range(high) for x in range(wide)]
        levels += [0] * (-len(levels) % 4)
        out += bytes(sum(levels[i + k] << 2 * k for k in range(4)) for i in range(0, len(levels), 4))
    return out


SIGNS = some_signs()
DIGIT_BYTES = (DIGIT[0] * DIGIT[1] + 3) // 4
CLEAR = b.item(b.BAR, 0, 0, WIDE, HIGH, STILL)


def three_pages():
    rows = [CLEAR]
    for i in (CPU, GPU, RAM):
        y = 50 + 40 * i
        rows.append(b.item(b.BAR, 60, y + 14, 120, 6, i, b.HEAT, 0x2124))
        rows.append(b.item(b.SIGN | b.places(3) | b.RIGHT, 153, y, *DIGIT, i, 0xFFFF))
        rows.append(b.item(b.SIGN, 60, y, *LABEL, STILL, 0xA534, data=10 * DIGIT_BYTES))
    rings = [CLEAR]
    for i in (CPU, GPU, RAM):
        rings.append(b.item(b.ARC, 120, 110, 80 - 14 * i, 70 - 14 * i, i, 0x07E0 + i, 0x2124))
    rings.append(b.item(b.SIGN | b.places(3) | b.MIDDLE | b.TWICE, 93, 99, *DIGIT, CPU, 0xFFFF))
    graphs = [CLEAR]
    for i in (CPU, GPU):
        graphs.append(b.item(b.GRAPH, 40, 40 + 70 * i, 160, 50, HEAD, 0xFFE0, 0x4200, HISTORY + i | SERIES << 8))
    return [rows, rings, graphs]


def a_board(cpu=12, gpu=34, ram=56, pages=None, volume=()):
    board = b.make(pages or three_pages(), SIGNS, LENGTH, volume)
    for index, value in ((CPU, cpu), (GPU, gpu), (RAM, ram), (HEAD, 7)):
        b.set_value(board, index, value)
    for i in range(SERIES * LENGTH):
        board[HISTORY + i] = i * 37 % 101
    return board


def small(pages=1):
    """Pages that are quick to draw, each with its own number of digits."""
    row = [b.item(b.BAR, 60, 60, 120, 6, CPU, b.HEAT, 0x2124), b.item(b.SIGN | b.places(3), 60, 80, *DIGIT, GPU)]
    return a_board(pages=[row + row[1:] * page for page in range(pages)])


LOUD_PAGE = [b.item(b.BAR, 60, 60, 120, 12, LOUD, 0x001F, 0x2124), b.item(b.SIGN | b.places(3), 60, 80, *DIGIT, LOUD)]


def with_volume(pages=1, hold=300, loud=54):
    """The same, and a page of the volume that stays for `hold` calls. Both cover the same places."""
    row = [b.item(b.BAR, 60, 60, 120, 12, CPU, b.HEAT, 0x2124), b.item(b.SIGN | b.places(3), 60, 80, *DIGIT, GPU)]
    board = a_board(pages=[row + row[1:] * page for page in range(pages)], volume=LOUD_PAGE)
    b.set_value(board, HOLD, hold)
    b.set_value(board, LOUD, loud)
    return board


def enter(dial, screen, value):
    """Mountain's own way into a figure screen by the screensaver, from its code at 0x9a4a."""
    dial.figure(screen, value)
    dial.set(SCREEN, screen, screen)
    dial.set(0x200000E5, 0xFF)  # every part of the menu is there
    dial.set(SCREEN + 3, 0, 0)
    dial.set(SCREEN + 0x48 - 0x80 + 0x1F + screen, value ^ 0xFF)


def draw(dial, most=400):
    """Turns of the main loop until our page is whole. Gives how many."""
    for count in range(most):
        if dial.turn() < IDLE and not dial.sent:
            return count
    raise AssertionError("the page never gets ready")


def faced(board=None, screen=0x61, noise=0, **values):
    """A dial with this board on it and its page on the screen."""
    dial = Dial(DASH, noise)
    enter(dial, screen, 33)
    dial.load(board or a_board(**values))
    draw(dial)
    return dial


def turn_dial(dial, back=False):
    """One step of the dial, by Mountain's own code from the interrupt's count on."""
    dial.set(0x2000012C, 0x64, 0)
    return dial.call(0xC59C, 0x4000, quick={0xAB4C: lambda cpu: cpu.r.__setitem__(0, 0x80 if back else 1)}, r14=0x4001)


def press(dial, times):
    """The main loop's part of a press, once the interrupt has counted it."""
    dial.set(0x20000073, times)
    return dial.call(0x701C, 0x4000, r14=0x4001)
