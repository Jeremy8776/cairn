"""Makes the patched dial image: Mountain's dial program, four changed calls and the dashes behind it.

    python build.py <BIN_140.res or the unchanged dial image> <folder for the result>

Nothing is installed and no keyboard is touched. Mountain's file and the result stay out of the repo.
Needs clang with an ARM target: set CAIRN_LLVM to its bin folder, or have the Android NDK 27.1.
"""
import hashlib
import os
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
NDK = "Android/Sdk/ndk/27.1.12297006/toolchains/llvm/prebuilt/windows-x86_64/bin"
AT, SIZE = 0x1F114, 0xD2EC  # the dial's part of Mountain's file, version 24
SHA256 = "4274791a3cad2d819031c68513d0c4534617430c231c7cc4aa286c0bb54625a4"
LOADS_AT = 0x3800  # address of the image's first byte: a header of 0x400, then the program
HOOK, REDRAW = 0xB892, 0x9280  # `bl` in the main loop to "redraw the screen"
TURN_HOOK, TURNED = 0xC5F2, 0x77C4  # `bl` to "the dial was turned", the only one
PRESS_HOOK, PRESSED = 0x703A, 0x7050  # `bl` to "pressed once", the only one
TWICE_HOOK, MENU = 0x702C, 0x76F8  # `bl` to "pressed twice", which brings Mountain's menu, the only one
CALLS = ((HOOK, REDRAW, "dash"), (TURN_HOOK, TURNED, "handled"), (PRESS_HOOK, PRESSED, "handled"), (TWICE_HOOK, MENU, "handled"))
LIMIT = 56320  # the dial refuses more


def stock(path):
    """Mountain's dial image, from their file or as it is. Any other version is refused."""
    data = Path(path).read_bytes()
    image = data if len(data) == SIZE else data[AT : AT + SIZE]
    if hashlib.sha256(image).hexdigest() != SHA256:
        raise SystemExit("This is not Mountain's dial program version 24.")
    return image


def call(at, to):
    """The four bytes of a Thumb `bl` at `at` to `to`."""
    off = to - (at + 4)
    s, i1, i2 = off >> 24 & 1, off >> 23 & 1, off >> 22 & 1
    high = 0xF000 | s << 10 | off >> 12 & 0x3FF
    low = 0xD000 | (1 ^ i1 ^ s) << 13 | (1 ^ i2 ^ s) << 11 | off >> 1 & 0x7FF
    return high.to_bytes(2, "little") + low.to_bytes(2, "little")


def compile_dash(out):
    """The added bytes, and the addresses of its ways in, by the names in CALLS."""
    tools = Path(os.environ.get("CAIRN_LLVM") or Path(os.environ["LOCALAPPDATA"]) / NDK)
    run = lambda tool, *args: subprocess.run([tools / tool, *map(str, args)], check=True, capture_output=True, text=True).stdout
    flags = "--target=thumbv6m-none-eabi -mcpu=cortex-m0plus -Oz -fomit-frame-pointer -ffreestanding -fno-builtin -fno-jump-tables -ffunction-sections -Wall -Wextra -Werror"
    # These two change no meaning, only which of several ways the compiler takes. Without them it is 148 bytes too large.
    flags = (flags + " -mllvm -disable-lsr -mllvm -enable-knowledge-retention").split()
    run("clang", *flags, "-c", HERE / "dash.c", "-o", out / "dash.o")
    run("ld.lld", "-T", HERE / "dash.ld", out / "dash.o", "-o", out / "dash.elf")
    run("llvm-objcopy", "-O", "binary", "-j", ".added", out / "dash.elf", out / "dash.bin")
    names = {line.split()[-1]: int(line.split()[0], 16) & ~1 for line in run("llvm-nm", out / "dash.elf").splitlines()}
    return (out / "dash.bin").read_bytes(), {name: names[name] for _, _, name in CALLS}


def patch(image, added, ways):
    result = bytearray(image)
    for hook, before, name in CALLS:
        at = hook - LOADS_AT
        if image[at : at + 4] != call(hook, before):
            raise SystemExit(f"The call to change is not at {hook:#x}.")
        result[at : at + 4] = call(hook, ways[name])
    result = bytes(result) + added
    # Whole blocks of 64 are added, so the last block of the transfer is as long as in Mountain's.
    return result + b"\xff" * (-(len(result) - len(image)) % 64)


def main():
    source, out = sys.argv[1], Path(sys.argv[2]).resolve()
    if HERE.parent in [out, *out.parents]:
        raise SystemExit("Keep the image out of the repo: most of it is Mountain's program.")
    out.mkdir(parents=True, exist_ok=True)
    image = stock(source)
    added, ways = compile_dash(out)
    result = patch(image, added, ways)
    if len(result) > LIMIT:
        raise SystemExit(f"Too large by {len(result) - LIMIT} bytes.")
    (out / "dial-stock.bin").write_bytes(image)
    (out / "dial-dash.bin").write_bytes(result)
    places = ", ".join(f"{name} at {at:#x}" for name, at in ways.items())
    print(f"{len(added)} bytes added, {places}, {LIMIT - len(result)} bytes free. sum16 {sum(result) & 0xFFFF:#06x}")


if __name__ == "__main__":
    main()
