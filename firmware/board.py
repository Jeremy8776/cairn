"""The board: what the PC sends for the dial to draw, and the parcels it goes in. See README.md.

Cairn makes the real ones (src/dash/). These are for the tests, and to read Cairn's.
"""
SIZE, PAGES, ITEMS = 0xDC0, 0x100, 0x110  # as in dash.c
BAR, SIGN, GRAPH, ARC, FILM = range(5)
LEFT, MIDDLE, RIGHT, NOUGHTS = (n << 5 for n in range(4))
TWICE, HEAT, NO_FIGURE = 0x80, 1, 1000
MARK, LOAD = 0x35, 14


def places(count):
    """How many digits a sign has. Without it the sign is a label."""
    return count << 3


def item(kind, x, y, wide, high, value, on=0xFFFF, off=0, data=0):
    return bytes([kind, x, y, wide, high, value]) + b"".join(n.to_bytes(2, "little") for n in (on, off, data))


def total(board, end):
    sum_ = end
    for byte in board[PAGES + 4 : end]:
        sum_ = sum_ * 31 + byte & 0xFFFFFFFF
    return sum_


def put_total(board, end):
    board[PAGES + 4 : PAGES + 6] = end.to_bytes(2, "little")
    board[PAGES : PAGES + 4] = total(board, end).to_bytes(4, "little")


def make(pages, signs=b"", length=0, volume=()):
    """A board with empty values. An item's `data` counts from the first sign for signs. `volume` is the page
    that a turn shows. It comes after the others and is not counted."""
    items = [i for page in [*pages, volume] for i in page]
    at = ITEMS + 12 * len(items)
    placed = [i[:10] + (int.from_bytes(i[10:], "little") + at).to_bytes(2, "little") if i[0] & 7 == SIGN else i for i in items]
    starts, seen = [0], 0
    for page in [*pages, volume] if volume else pages:
        starts.append(seen := seen + len(page))
    board = bytearray(SIZE)
    board[PAGES + 6 : PAGES + 16] = bytes([length, len(pages), *starts]).ljust(10, b"\0")
    body = b"".join(placed) + signs
    board[ITEMS : ITEMS + len(body)] = body
    put_total(board, ITEMS + len(body))
    return board


def set_value(board, index, value):
    board[2 * index : 2 * index + 2] = value.to_bytes(2, "little")


def parcel(board, place, phase):
    """The 20 bytes that bring 14 bytes of the board from `place` on. `phase` turns over each time."""
    bits = int.from_bytes(board[place : place + LOAD], "little")
    low = [MARK, place & 0x7F, place >> 7, 0] + [bits >> 7 * i & 0x7F for i in range(16)]
    low[3] = sum(b * (i + 1) for i, b in enumerate(low)) & 0x7F
    return bytes(b | (phase & 1) << 7 for b in low)
