"""Stand-ins for the dial's parts, to run its screen code on the PC: memory, round screen, picture store.

Mountain's own code does the talking: the screen and the store are on one serial line and are told
apart by two pins, as on the board. Every write is kept, so a test can say what was touched.
"""
from board import PAGES, SIZE, parcel
from thumb import Cpu, Fault

IMAGE_AT, RAM_AT, RAM_SIZE = 0x3800, 0x20000000, 0x4000
STACK = 0x200028E0  # where Mountain's program starts its stack
SERIAL, PINS_A, PINS_B = 0x40004000, 0x400B0000, 0x400B2000
STORE_PIN, DATA_PIN, SCREEN_PIN = 0x80, 0x100, 0x8000
WIDE, HIGH = 240, 204
HOOK, AFTER = 0xB892, 0xB896
SCREEN, SENT, OURS, MOVING = 0x200000C4, 0x20000960, 0x20003000, 0x20000084


# Mountain's routines that wait for the serial line, byte by byte. Most of the time goes there, so a
# test may have them done in Python. Each has the instructions it takes for one of its `count`.
TELL, SEND, SEND_PIXELS, FETCH = 0x9B64, 0x820C, 0x8248, 0x81C8
COST = {TELL: 70, SEND: 32, SEND_PIXELS: 47, FETCH: 41}


class Dial:
    def __init__(self, image, noise=0, quick=True):
        self.image, self.quick = image, quick
        self.ram = bytearray(RAM_SIZE)
        self.ram[0x28E0:] = bytes((i * 37 + noise * 91) & 0xFF for i in range(RAM_SIZE - 0x28E0))  # as after a power cut
        self.pins = {PINS_A: STORE_PIN | DATA_PIN, PINS_B: SCREEN_PIN}
        self.pixels = [None] * (WIDE * HIGH)
        self.reply, self.command, self.args, self.ask = 0, None, [], []
        self.sent, self.wrote, self.painted, self.outside = [], [], 0, 0
        self.cpu, self.phase = None, 0

    # Memory, as the program sees it.
    def read(self, address, size):
        if IMAGE_AT <= address and address + size <= IMAGE_AT + len(self.image):
            at = address - IMAGE_AT
            return int.from_bytes(self.image[at : at + size], "little")
        if RAM_AT <= address and address + size <= RAM_AT + RAM_SIZE:
            at = address - RAM_AT
            return int.from_bytes(self.ram[at : at + size], "little")
        if address == SERIAL + 0x14:
            return 5  # ready to send, and a byte is in
        if address == SERIAL + 0x10:
            return self.reply
        raise Fault(f"read of {address:#x} at {self.cpu.at:#x}")

    def write(self, address, size, value):
        self.wrote.append((address, size, self.cpu.at))
        if RAM_AT <= address and address + size <= RAM_AT + RAM_SIZE:
            at = address - RAM_AT
            self.ram[at : at + size] = value.to_bytes(size, "little")
        elif address == SERIAL + 0x10:
            self.serial(value & 0xFF)
        elif address & ~0xFF in self.pins and address & 0xFF in (0x24, 0x28) and size == 4:
            port = address & ~0xFF
            before = self.pins[port]
            self.pins[port] = before | value if address & 0xFF == 0x24 else before & ~value
            if port == PINS_A and before & STORE_PIN and not self.pins[port] & STORE_PIN:
                self.ask = []
        else:
            raise Fault(f"write to {address:#x} at {self.cpu.at:#x}")

    # The serial line.
    def serial(self, byte):
        if not self.pins[PINS_A] & STORE_PIN:
            self.ask.append(byte)
            if self.ask[0] != 3:
                raise Fault(f"the picture store was told {self.ask[0]:#x}, not to read")
            if len(self.ask) > 4:
                self.reply = self.stored(int.from_bytes(bytes(self.ask[1:4]), "big") + len(self.ask) - 5)
        elif not self.pins[PINS_B] & SCREEN_PIN:
            data = bool(self.pins[PINS_A] & DATA_PIN)
            self.sent.append((data, byte))
            self.screen(data, byte)

    def serial_loop(self, cpu):
        kind, at, count = cpu.r[15], cpu.r[0] - RAM_AT, cpu.r[1]
        cpu.steps += COST[kind] * (1 if kind == TELL else count)
        cpu.deepest = min(cpu.deepest, cpu.r[13] - (24 + 24 if kind == TELL else 32 if kind == SEND_PIXELS else 24))
        data, cpu.r[:4] = cpu.r[0], [0] * 4
        if kind == TELL:  # one byte to the screen: 0 a command, 1 data
            self.pins[PINS_A] = self.pins[PINS_A] & ~DATA_PIN | (DATA_PIN if data else 0)
            self.pins[PINS_B] &= ~SCREEN_PIN
            self.ram[0x98] = count & 0xFF
            self.serial(count & 0xFF)
            self.pins[PINS_B] |= SCREEN_PIN
            return
        if kind == FETCH:
            for i in range(at, at + count):
                self.serial(0xFF)
                self.ram[i] = self.reply
        elif kind == SEND:
            for byte in self.ram[at : at + count]:
                self.serial(byte)
        else:
            for i in range(at, at + 2 * count, 2):
                self.serial(self.ram[i + 1])
                self.serial(self.ram[i])

    @staticmethod
    def stored(address):
        """Not Mountain's pictures, which we do not have: a pattern that tells one place from another."""
        return (address >> 1) * 7 + (address >> 13) * 29 + (address & 1) * 11 & 0xFF

    def screen(self, data, byte):
        if not data:
            if byte not in (0x2A, 0x2B, 0x2C):
                raise Fault(f"the screen was told {byte:#x}")
            self.command, self.args = byte, []
            if byte == 0x2C:
                self.next = 0
            return
        self.args.append(byte)
        if self.command in (0x2A, 0x2B):
            if len(self.args) == 4:
                first, last = self.args[0] << 8 | self.args[1], self.args[2] << 8 | self.args[3]
                if first > last:
                    raise Fault(f"a window turned round: {first} to {last}")
                setattr(self, "across" if self.command == 0x2A else "down", (first, last))
        elif len(self.args) == 2:
            wide, high = self.across[1] - self.across[0] + 1, self.down[1] - self.down[0] + 1
            if self.next >= wide * high:
                raise Fault("more pixels than the window holds")
            x, y = self.across[0] + self.next % wide, self.down[0] + self.next // wide
            if x < WIDE and y < HIGH:
                self.pixels[y * WIDE + x] = self.args[0] << 8 | self.args[1]
            else:
                self.outside += 1  # Mountain's own ring has a few of these at x = 240
            self.next, self.args, self.painted = self.next + 1, [], self.painted + 1

    # What a test does.
    def set(self, address, *values):
        self.ram[address - RAM_AT : address - RAM_AT + len(values)] = bytes(values)

    def get(self, address):
        return self.ram[address - RAM_AT]

    def send(self, board, place):
        """A new parcel from the PC, all of it there at once."""
        self.phase ^= 1
        self.set(SENT, *parcel(board, place, self.phase))

    def load(self, board):
        """A whole board at once, for speed. Only the first bytes of its pages come as a parcel, and make it good."""
        wrong = bytearray(board)
        wrong[PAGES] ^= 1
        self.set(OURS + 0x240, *wrong)
        self.set(OURS + 7, 0)
        self.send(board, PAGES)
        self.turn()

    def figure(self, screen, value):
        """A figure from the PC the way Mountain's software sends it."""
        self.set(SCREEN + 0x4D - 0x80 + 0x1F + screen, value)

    def call(self, start, end, limit=40_000_000, quick=None, **registers):
        """Runs from one address to another on Mountain's stack. Gives the number of instructions."""
        self.cpu = Cpu(self, STACK - 0x40)
        for name, value in registers.items():
            self.cpu.r[int(name[1:])] = value
        self.sent, self.wrote = [], []
        if self.quick:
            self.cpu.quick = {at: self.serial_loop for at in COST}
        self.cpu.quick.update(quick or {})
        self.cpu.run(start, end, limit)
        return self.cpu.steps

    def turn(self):
        """One pass of the place in the main loop where the call was changed."""
        return self.call(HOOK, AFTER, r4=RAM_AT)
