"""A small reader of ARMv6-M (Thumb) code, enough to run parts of the dial's program on the PC.

It knows the instructions a Cortex-M0+ program uses in normal code. Anything else stops with an
error, so a gap in this file cannot pass as a good test. `memory` gives read(address, size) and
write(address, size, value).
"""

M = 0xFFFFFFFF


class Fault(Exception):
    """The chip would have stopped here, or this file does not know the instruction."""


def signed(value, bits):
    return value - (1 << bits) if value >> (bits - 1) & 1 else value


class Cpu:
    def __init__(self, memory, stack):
        self.memory, self.r = memory, [0] * 16
        self.r[13] = self.deepest = stack
        self.n = self.z = self.c = self.v = 0
        self.at = 0  # address of the instruction being run
        self.steps = 0
        self.quick = {}  # address of a routine: a Python function that does the same, for speed

    def run(self, start, end, limit):
        """Runs from `start` until `end` is next. More than `limit` instructions is a fault."""
        self.r[15] = start
        while self.r[15] != end:
            if self.steps >= limit:
                raise Fault(f"still running after {limit} instructions, at {self.r[15]:#x}")
            if self.r[15] in self.quick:
                self.quick[self.r[15]](self)
                self.r[15] = self.r[14] & ~1
            else:
                self.step()

    def flags(self, value):
        self.n, self.z = value >> 31 & 1, int(value & M == 0)
        return value & M

    def add(self, a, b, carry=0):
        """a + b + carry with all flags. A subtraction is add(a, ~b, 1)."""
        b &= M
        total = a + b + carry
        result = self.flags(total & M)
        self.c = total >> 32
        self.v = (~(a ^ b) & (a ^ result)) >> 31 & 1
        return result

    def shift(self, kind, value, by):
        if by == 0:
            return value
        if kind == 0:
            self.c = value << by >> 32 & 1 if by <= 32 else 0
            return value << by & M if by < 32 else 0
        if kind == 1:
            self.c = value >> (by - 1) & 1 if by <= 32 else 0
            return value >> by if by < 32 else 0
        if kind == 2:
            value = signed(value, 32)
            by = min(by, 32)
            self.c = value >> (by - 1) & 1
            return value >> by & M
        by &= 31
        value = (value >> by | value << (32 - by)) & M
        self.c = value >> 31
        return value

    def holds(self, condition):
        n, z, c, v = self.n, self.z, self.c, self.v
        yes = [z, c, n, v, c and not z, n == v, n == v and not z][condition >> 1]
        return bool(yes) != bool(condition & 1)

    def load(self, address, size):
        if address % size:
            raise Fault(f"unaligned read of {address:#x} at {self.at:#x}")
        return self.memory.read(address, size)

    def store(self, address, size, value):
        if address % size:
            raise Fault(f"unaligned write of {address:#x} at {self.at:#x}")
        self.memory.write(address, size, value & (1 << 8 * size) - 1)

    def jump(self, to):
        if not to & 1:
            raise Fault(f"jump out of Thumb at {self.at:#x}")
        self.r[15] = to & ~1

    def step(self):
        r, at = self.r, self.r[15]
        self.at = at
        self.steps += 1
        op = self.load(at, 2)
        r[15] = at + 2
        pc = at + 4
        d, m, k = op & 7, op >> 3 & 7, op >> 6 & 31
        top = op >> 11
        if top < 3:  # shift by a number
            by = k if k or top == 0 else 32
            r[d] = self.flags(self.shift(top, r[m], by))
        elif top == 3:  # add, sub with three registers or a small number
            b = op >> 6 & 7 if op >> 10 & 1 else r[op >> 6 & 7]
            r[d] = self.add(r[m], ~b, 1) if op >> 9 & 1 else self.add(r[m], b)
        elif top < 8:
            d, b = op >> 8 & 7, op & 0xFF
            if top == 4:
                r[d] = self.flags(b)
            elif top == 5:
                self.add(r[d], ~b, 1)
            else:
                r[d] = self.add(r[d], b) if top == 6 else self.add(r[d], ~b, 1)
        elif op >> 10 == 0x10:
            self.logic(op >> 6 & 15, d, m)
        elif op >> 10 == 0x11:
            self.high(op, pc)
        elif top == 9:
            r[op >> 8 & 7] = self.load((pc & ~3) + (op & 0xFF) * 4, 4)
        elif op >> 12 == 5:
            self.by_register(op >> 9 & 7, d, r[m] + r[op >> 6 & 7] & M)
        elif 12 <= top < 18:
            size = {6: 4, 7: 1, 8: 2}[top >> 1]
            address = r[m] + k * size & M
            if top & 1:
                r[d] = self.load(address, size)
            else:
                self.store(address, size, r[d])
        elif top in (18, 19):
            address = r[13] + (op & 0xFF) * 4
            if top & 1:
                r[op >> 8 & 7] = self.load(address, 4)
            else:
                self.store(address, 4, r[op >> 8 & 7])
        elif top in (20, 21):
            r[op >> 8 & 7] = ((r[13] if top & 1 else pc & ~3) + (op & 0xFF) * 4) & M
        elif op >> 12 == 0xB:
            self.others(op, d, m)
        elif op >> 12 == 0xC:
            self.many(op)
        elif op >> 12 == 0xD and op >> 8 & 15 < 14:
            if self.holds(op >> 8 & 15):
                r[15] = pc + signed(op & 0xFF, 8) * 2 & M
        elif top == 28:
            r[15] = pc + signed(op & 0x7FF, 11) * 2 & M
        elif top == 30 and (low := self.load(at + 2, 2)) >> 14 == 3 and low >> 12 & 1:
            s = op >> 10 & 1
            i1, i2 = 1 ^ (low >> 13 & 1) ^ s, 1 ^ (low >> 11 & 1) ^ s
            off = s << 24 | i1 << 23 | i2 << 22 | (op & 0x3FF) << 12 | (low & 0x7FF) << 1
            r[14] = at + 4 | 1
            r[15] = pc + signed(off, 25) & M
        else:
            raise Fault(f"unknown instruction {op:#06x} at {at:#x}")
        self.deepest = min(self.deepest, r[13])

    def logic(self, kind, d, m):
        r, a, b = self.r, self.r[d], self.r[m]
        if kind in (2, 3, 4, 7):
            r[d] = self.flags(self.shift({2: 0, 3: 1, 4: 2, 7: 3}[kind], a, b & 0xFF))
        elif kind == 5:
            r[d] = self.add(a, b, self.c)
        elif kind == 6:
            r[d] = self.add(a, ~b, self.c)
        elif kind == 9:
            r[d] = self.add(0, ~b, 1)
        elif kind == 10:
            self.add(a, ~b, 1)
        elif kind == 11:
            self.add(a, b)
        else:
            value = {0: a & b, 1: a ^ b, 8: a & b, 12: a | b, 13: a * b, 14: a & ~b, 15: ~b}[kind]
            self.flags(value & M)
            if kind != 8:
                r[d] = value & M

    def high(self, op, pc):
        kind, d, m = op >> 8 & 3, op & 7 | op >> 4 & 8, op >> 3 & 15
        b = pc if m == 15 else self.r[m]
        if kind == 3:
            if op >> 7 & 1:
                self.r[14] = self.at + 2 | 1
            self.jump(b)
        elif kind == 1:
            self.add(self.r[d], ~b, 1)
        else:
            value = b if kind == 2 else (pc if d == 15 else self.r[d]) + b & M
            self.r[d] = value & ~1 if d == 15 else value & ~3 if d == 13 else value

    def by_register(self, kind, d, address):
        if kind < 3:
            self.store(address, (4, 2, 1)[kind], self.r[d])
        else:
            size = (1, 4, 2, 1, 2)[kind - 3]
            value = self.load(address, size)
            self.r[d] = signed(value, 8 * size) & M if kind in (3, 7) else value

    def others(self, op, d, m):
        r, kind = self.r, op >> 8 & 15
        if kind == 0:
            r[13] += (op & 0x7F) * (-4 if op >> 7 & 1 else 4)
        elif kind == 2:
            value = r[m]
            value = [signed(value & 0xFFFF, 16), signed(value & 0xFF, 8), value & 0xFFFF, value & 0xFF][op >> 6 & 3]
            r[d] = value & M
        elif kind in (4, 5):
            regs = [i for i in range(8) if op >> i & 1] + [14] * (kind & 1)
            r[13] -= 4 * len(regs)
            for i, reg in enumerate(regs):
                self.store(r[13] + 4 * i, 4, r[reg])
        elif kind in (12, 13):
            for reg in [i for i in range(8) if op >> i & 1]:
                r[reg] = self.load(r[13], 4)
                r[13] += 4
            if kind & 1:
                self.jump(self.load(r[13], 4))
                r[13] += 4
        elif kind == 10 and op >> 6 & 3 != 2:
            b = r[m].to_bytes(4, "little")
            turned = [b[::-1], b[1::-1] + b[:1:-1], b[1::-1] + (b"\xff\xff" if b[0] >> 7 else b"\0\0")][min(op >> 6 & 3, 2)]
            r[d] = int.from_bytes(turned, "little")
        elif op != 0xBF00:
            raise Fault(f"unknown instruction {op:#06x} at {self.at:#x}")

    def many(self, op):
        r, base = self.r, op >> 8 & 7
        regs, address = [i for i in range(8) if op >> i & 1], self.r[base]
        for reg in regs:
            if op >> 11 & 1:
                r[reg] = self.load(address, 4)
            else:
                self.store(address, 4, r[reg])
            address += 4
        if not (op >> 11 & 1 and base in regs):
            r[base] = address & M
