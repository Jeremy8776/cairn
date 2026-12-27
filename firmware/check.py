"""Proves what the patched image changes: four calls and the bytes behind the end, nothing else.

    python check.py <unchanged dial image> <patched dial image>
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))  # python -I leaves it out
from build import CALLS, HOOK, LIMIT, LOADS_AT, PRESS_HOOK, TURN_HOOK, TWICE_HOOK, call, stock


def goes_to(at, code):
    """Where the `bl` with these four bytes goes, or None if it is something else."""
    high, low = int.from_bytes(code[:2], "little"), int.from_bytes(code[2:], "little")
    s, i1, i2 = high >> 10 & 1, 1 ^ low >> 13 & 1 ^ high >> 10 & 1, 1 ^ low >> 11 & 1 ^ high >> 10 & 1
    off = (i1 << 23 | i2 << 22 | (high & 0x3FF) << 12 | (low & 0x7FF) << 1) - (s << 24)
    to = at + 4 + off
    return to if code == call(at, to) else None


def problems(before, after):
    found = []
    end = len(before)
    if len(after) <= end or len(after) > LIMIT or (len(after) - end) % 64:
        found.append(f"the size is wrong: {len(after)}")
    ours = {hook - LOADS_AT + i for hook, _, _ in CALLS for i in range(4)}
    if any(before[i] != after[i] for i in range(min(end, len(after))) if i not in ours):
        found.append("bytes of Mountain's program differ outside the four calls")
    for hook, theirs, _ in CALLS:
        at = hook - LOADS_AT
        if before[at : at + 4] != call(hook, theirs):
            found.append(f"Mountain's call is not at {hook:#x}")
    at = HOOK - LOADS_AT
    if goes_to(HOOK, after[at : at + 4]) != LOADS_AT + end:
        found.append("the first call does not go to the first added byte")
    # The others must go to the start of a routine behind it: that saves the way back first.
    ways = [(goes_to(hook, after[hook - LOADS_AT :][:4]) or 0) - LOADS_AT for hook in (TURN_HOOK, PRESS_HOOK, TWICE_HOOK)]
    if len(set(ways)) != 1 or not end < ways[0] < len(after) - 1 or after[ways[0] + 1] != 0xB5:
        found.append("the other calls do not go to one added routine")
    return found


def main():
    before, after = stock(sys.argv[1]), Path(sys.argv[2]).read_bytes()
    found = problems(before, after)
    if found:
        raise SystemExit("\n".join(found))
    places = ", ".join(f"{hook:#x}" for hook, _, _ in CALLS)
    print(f"Good: only the calls at {places} and {len(after) - len(before)} added bytes differ. {len(after)} of {LIMIT} bytes used.")


if __name__ == "__main__":
    main()
