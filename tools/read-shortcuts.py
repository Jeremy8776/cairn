"""Writes src/hints/lists.rs: the keys that have a shortcut with Ctrl in each program.

    python tools/read-shortcuts.py

Reads the default shortcuts that come with the installed programs, never the user's own, and changes
nothing in them. Run it again after a new version of a program. Uses only the standard library.
"""

import re
import textwrap
import xml.etree.ElementTree as ET
from pathlib import Path

ADOBE = Path(r"C:\Program Files\Adobe")
OUT = Path(__file__).parent.parent / "src" / "hints" / "lists.rs"
CTRL, SHIFT, ALT = 1, 2, 4
# In the order of the lists in the program: Ctrl, then with Shift, with Alt, and with both.
LEVELS = [CTRL, CTRL | SHIFT, CTRL | ALT, CTRL | SHIFT | ALT]

# What a character on the UK keyboard is called in Cairn.
SIGNS = {"`": "Backquote", "-": "Minus", "=": "Equal", "+": "Equal", "[": "BracketLeft", "]": "BracketRight",
         ";": "Semicolon", "'": "Quote", "#": "Backslash", "\\": "IntlBackslash", ",": "Comma", ".": "Period",
         "/": "Slash"}
INDESIGN = {"Page Up": "PageUp", "Page Down": "PageDown", "Left Arrow": "ArrowLeft", "Right Arrow": "ArrowRight",
            "Up Arrow": "ArrowUp", "Down Arrow": "ArrowDown", "Num +": "NumpadAdd", "Num -": "NumpadSubtract",
            "Num Enter": "NumpadEnter"}
PREMIERE = {1: "Space", 2: "Backspace", 35: "Delete", 36: "Home", 37: "End", 38: "PageUp", 39: "PageDown",
            42: "ArrowLeft", 43: "ArrowRight", 44: "ArrowUp", 45: "ArrowDown"}


def named(sign):
    """The key for one character, or for a name such as F4 or Tab."""
    if re.fullmatch("[A-Za-z]", sign):
        return "Key" + sign.upper()
    if re.fullmatch("[0-9]", sign):
        return "Digit" + sign
    return SIGNS.get(sign) or sign


def split(text):
    """`Shift+Ctrl+A` as its key and modifiers. The key itself may be a plus sign."""
    *held, key = re.split(r"\+(?=.)", text)
    return key, sum({"Ctrl": CTRL, "Shift": SHIFT, "Alt": ALT}[m] for m in held)


def photoshop():
    folder = ADOBE / "Adobe Photoshop 2027/Locales/en_GB/Support Files/Shortcuts/Win"
    root = ET.parse(folder / "Default Keyboard Shortcuts.kys").getroot()
    texts = [s.text for s in root.findall("command/shortcut") if s.text]
    texts += (folder / "OS Shortcuts.txt").read_text().split()
    for text in texts:
        key, held = split(text)
        yield named(key), held


def illustrator():
    text = next(ADOBE.glob("Adobe Illustrator*/Presets/en_GB/Keyboard Shortcuts/Illustrator Defaults.kys")).read_text(
        encoding="utf-8", errors="replace")
    entry = r"/(\S(?:[^\n]*\S)?) \{\s*/Context (\d+)\s*/Modifiers (\d+)\s*/Represent \d+\s*/Key (\d+)"
    for name, context, held, key in re.findall(entry, text):
        key, held = int(key), int(held)
        # Context 1 is only for typing text.
        if key == 0 or context != "0" or name == "debugPalette":
            continue
        sign = f"F{key - 13}" if key < 32 else named(chr(key))
        yield sign, (CTRL if held & 64 else 0) | (SHIFT if held & 32 else 0) | (ALT if held & 128 else 0)


def indesign():
    root = ET.parse(ADOBE / "Adobe InDesign 2027/Presets/InDesign Shortcut Sets/en_GB/Default.indk").getroot()
    for s in root:
        # The numpad only applies styles that were given a shortcut, so it is left dark.
        if s.findtext("context") != "DefaultContext" or "ApplyStyle" in s.find("action-id").get("name"):
            continue
        key, held = split(s.findtext("string").replace("#Keyboard_", "").replace("_Win", ""))
        yield INDESIGN.get(key) or named(key), held


def premiere():
    root = ET.parse(ADOBE / "Adobe Premiere Pro 2027/Keyboard Shortcuts/en/Adobe Premiere Pro Defaults.kys").getroot()
    edit = root.find("shortcuts/mode.Edit")
    for item in [*edit.find("context.global"), *edit.find("context.timeline")]:
        key = item.findtext("virtualkey")
        if key is None:
            continue
        # Characters have the highest bit set. Other keys are numbered by Adobe.
        key = int(key)
        sign = named(chr(key - 0x80000000)) if key >= 0x80000000 else PREMIERE.get(key)
        on = lambda name: item.findtext("modifier." + name) == "true"
        held = CTRL * on("ctrl") | SHIFT * on("shift") | ALT * on("alt")
        if sign:
            yield sign, held
        elif held & CTRL:
            print("Premiere Pro: key", key, "is not known")


def rust(program, shortcuts):
    levels = {level: set() for level in LEVELS}
    for key, held in shortcuts:
        if held in levels:
            levels[held].add(key)
    print(program, [len(keys) for keys in levels.values()])
    lines = [f'    (\n        "{program}",\n        [']
    for keys in levels.values():
        text = textwrap.wrap(" ".join(sorted(keys)), 90)
        lines.append('            "' + " \\\n             ".join(text) + '",')
    return "\n".join(lines + ["        ],\n    ),"])


if __name__ == "__main__":
    programs = [("photoshop", photoshop), ("illustrator", illustrator), ("indesign", indesign),
                ("adobe premiere pro", premiere)]
    OUT.write_text(
        "//! Written by `tools/read-shortcuts.py` from the default shortcuts that come with each program.\n\n"
        "/// Each program's file name, and its keys with Ctrl, Ctrl+Shift, Ctrl+Alt and all three.\n"
        f"pub const LISTS: [(&str, super::Levels); {len(programs)}] = [\n"
        + "\n".join(rust(name, read()) for name, read in programs) + "\n];\n",
        encoding="utf-8", newline="\n")
