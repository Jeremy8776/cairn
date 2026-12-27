"""The keyboard and its dial on the PC, for testing the installer without either.

Mountain's own code does the work on both sides: the keyboard's answers to the PC, its talk with the
dial, and what the dial writes to its flash. Stand-ins only for the parts around them: the cable, the
flash, the pins, and the start program that copies the new dial program into place. The keyboard's
own flash is not here at all, so an attempt to write it stops the test.
"""
from thumb import Cpu, Fault

RAM = 0x20000000
PROGRAM, SPARE, FLAGS, PAGE = 0x3800, 0x11A00, 0x3864, 512
IDLE, HERE, STATE, JOB = 0x20000054, 0x20000002, 0x200002C0, 0x200002C2
INTO, OUT = 0x20007000, 0x20007100
OVER = 0xFFFFFFFE  # a return address that no program has


class Chip:
    """Memory and calls, the same for both."""

    def __init__(self, size):
        self.ram, self.steps = bytearray(size), 0

    def put(self, address, value, size=1):
        self.ram[address - RAM : address - RAM + size] = value.to_bytes(size, "little")

    def look(self, address, size=1):
        return int.from_bytes(self.ram[address - RAM : address - RAM + size], "little")

    def read(self, address, size):
        if RAM <= address <= RAM + len(self.ram) - size:
            return self.look(address, size)
        return self.other_read(address, size)

    def write(self, address, size, value):
        if RAM <= address <= RAM + len(self.ram) - size:
            self.put(address, value, size)
        else:
            self.other_write(address, size, value)

    def call(self, start, quick, stack):
        self.cpu = Cpu(self, stack)
        self.cpu.quick, self.cpu.r[14] = quick, OVER | 1
        self.cpu.run(start, OVER, 5_000_000)


class DialChip(Chip):
    TAKE, SAY, READY, HEAR, WATCHDOG = 0x8588, 0x81C2, 0x8144, 0x81AA, 0xAADC
    HEARD, FLASH = 0x200007B8, 0x40080000

    def __init__(self, program):
        super().__init__(0x4000)
        self.flash = bytearray(b"\xff" * PROGRAM + program).ljust(0x20000, b"\0")  # old bits, to be cleared first
        self.flash[FLAGS : FLAGS + 8] = b"\xff" * 8
        self.touched, self.where, self.what, self.order = set(), 0, 0, 0
        self.answer_with = None  # a test may change an answer: function(command, bytes) -> bytes
        self.heard = []

    def other_read(self, address, size):
        if address + size <= len(self.flash):
            return int.from_bytes(self.flash[address : address + size], "little")
        if address == self.FLASH + 0x10:
            return 0xC  # done
        if address in (self.FLASH + 0x14, self.FLASH + 0x18):
            return 0
        raise Fault(f"dial: read of {address:#x} at {self.cpu.at:#x}")

    def other_write(self, address, size, value):
        place = address - self.FLASH
        if place == 0:
            self.where = value
        elif place == 4:
            self.what = value
        elif place == 0xC:
            self.order = value
        elif place == 0x10:
            self.flash_job()
        elif place not in (0x14, 0x18):
            raise Fault(f"dial: write to {address:#x} at {self.cpu.at:#x}")

    def flash_job(self):
        at = self.where
        if self.order == 8:
            at -= at % PAGE
            self.flash[at : at + PAGE] = b"\xff" * PAGE
        elif self.order == 4 and at % 4 == 0:
            now = int.from_bytes(self.flash[at : at + 4], "little")
            self.flash[at : at + 4] = (now & self.what).to_bytes(4, "little")  # bits only go down
        else:
            raise Fault(f"dial: flash order {self.order} at {at:#x}")
        self.touched.add(at)

    def exchange(self, header, out):
        """The keyboard sends two bytes and then `out`. Gives what the dial says meanwhile."""
        command = int.from_bytes(header, "big")
        self.heard.append(command)
        self.ram[self.HEARD - RAM : self.HEARD - RAM + 2] = header
        coming, said = list(out), []

        def hear(cpu):
            if not coming:
                raise Fault(f"dial: waits for more after {command:#x}")
            cpu.r[0] = coming.pop(0)

        def ready(cpu):
            cpu.r[0] = 1

        quick = {self.SAY: lambda cpu: said.append(cpu.r[1] & 0xFF), self.READY: ready, self.HEAR: hear, self.WATCHDOG: lambda cpu: None}
        self.call(self.TAKE, quick, 0x200028A0)
        said = bytes(said)
        return self.answer_with(command, said) if self.answer_with else said

    def restart(self):
        """What the start program does: copy the spare place over the program if it is marked and right."""
        if self.flash[FLAGS : FLAGS + 8] != bytes(8):
            return False
        size, total = (int.from_bytes(self.flash[SPARE + at : SPARE + at + 4], "little") for at in (0x14, 0x18))
        self.flash[PROGRAM : PROGRAM + size] = self.flash[SPARE : SPARE + size]
        self.flash[FLAGS : FLAGS + 8] = b"\xff" * 8
        self.ram, self.installed = bytearray(len(self.ram)), (size, total)
        return True


class KeyboardChip(Chip):
    """Also the installer's channel and its clock: time passes only in sleep()."""

    ANSWER, LOOP, TELL, TELL_AND_HEAR = 0x3EE0, 0x1093C, 0x11024, 0x11070
    LINE = 0x40004000
    WAITING = 1500  # passes the dial is away for its restart

    def __init__(self, program, dial):
        super().__init__(0x8000)
        self.program, self.dial = program, dial
        self.pending, self.away, self.passes, self.pace = None, None, 0, 1000  # passes of the main loop per second
        self.puts, self.late, self.chatter = [], 0, True
        self.put(0x2000046C + 8, OUT, 4)
        self.put(0x2000047C + 8, INTO, 4)
        self.put(IDLE, 0xFF)
        self.put(HERE, 1)
        self.put(STATE, 5, 2)
        self.put(0x200000F6, 1)

    def other_read(self, address, size):
        if PROGRAM <= address and address + size <= PROGRAM + len(self.program):
            return int.from_bytes(self.program[address - PROGRAM : address - PROGRAM + size], "little")
        if 0x400B0000 <= address < 0x400B8000 or address == self.LINE + 0x10:
            return 0
        if address == self.LINE + 0x14:
            return 5  # ready
        raise Fault(f"keyboard: read of {address:#x} at {self.cpu.at:#x}")

    def other_write(self, address, size, value):
        if not 0x400B0000 <= address < 0x400B8000 and address != self.LINE + 0x10:  # pins, and the key lights
            raise Fault(f"keyboard: write to {address:#x} at {self.cpu.at:#x}")

    def tell(self, cpu):
        self.dial.exchange(self.bytes(cpu.r[0], 2), self.bytes(cpu.r[1], cpu.r[2]))
        if self.dial.heard[-1] == 0xA003:
            self.away = self.passes + self.WAITING

    def tell_and_hear(self, cpu):
        said = self.dial.exchange(self.bytes(cpu.r[0], 2), self.bytes(cpu.r[1], cpu.r[2]))
        count = self.look(cpu.r[13], 4)
        self.ram[cpu.r[3] - RAM : cpu.r[3] - RAM + count] = said[:count].ljust(count, b"\0")

    def bytes(self, address, count):
        return bytes(self.ram[address - RAM : address - RAM + count])

    def turn(self):
        """One pass of the main loop."""
        self.passes += 1
        if self.pending is not None:
            self.ram[INTO - RAM : INTO - RAM + 64], self.pending = self.pending, None
            self.call(self.ANSWER, {}, 0x20006000)
        if self.away and self.passes >= self.away:
            self.away = None
            self.dial.restart()
            self.put(HERE, 1)  # as the code at 0x8eea does when the dial's pin says it is there
            self.put(JOB, 0, 2)
            self.put(STATE, 1, 2)
        state, job = self.look(STATE, 2), self.look(JOB, 2)
        if state == 0xA300:  # the regular talk about the dial's ring, not the installer's business
            self.put(JOB, 0, 2)
            self.put(STATE, 5, 2)
        elif self.look(HERE) & 15 and (job or 0 < state < 5 or state >= 0xA000):
            self.call(self.LOOP, {self.TELL: self.tell, self.TELL_AND_HEAR: self.tell_and_hear}, 0x20006000)
        elif self.chatter and state == 5 and self.look(IDLE) != 0x10 and self.passes % 7 == 0:
            self.put(JOB, 0xA300, 2)
            self.put(STATE, 0xA300, 2)

    # What the installer sees.
    def sleep(self, seconds):
        for _ in range(max(1, round(seconds * self.pace))):
            self.turn()


class Cable:
    def __init__(self, keyboard):
        self.keyboard, self.sent = keyboard, []

    def put(self, data):
        data = bytes(data).ljust(64, b"\0")
        if len(data) != 64:
            raise Fault("a report of the wrong size")
        if self.keyboard.pending is not None:
            self.keyboard.late += 1  # it takes the place of one the keyboard has not seen
        self.sent.append(data)
        self.keyboard.pending = data

    def get(self):
        return self.keyboard.bytes(OUT, 64)

    def close(self):
        pass
