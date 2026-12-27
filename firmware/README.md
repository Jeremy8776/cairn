# The dashes on the dial

An addition of 2,304 bytes to Mountain's own dial program (version 24, from `Mountain_Everest_57.24.20.zip`). Cairn describes up
to five pages, the dial draws them, a turn is the volume, a press goes to the next page and two go to the first. The keyboard's program stays as it is.

**Only `install.py` with `--install` writes to the keyboard, and every such run needs its own yes from the owner of the keyboard.** It can go
wrong, and nobody knows whether a dial whose program does not start can be rescued. You do this at your own risk. Mountain's file and the images are in `keep/dial`, which git ignores. They must not go into git.

## How it works

- Four calls are changed. "Redraw the screen" (0xb892), "the dial was turned" (0xc5f2), "pressed once" (0x703a) and "pressed twice"
  (0x702c) go to our code first, which passes them on to Mountain's routines unless one of our pages is up.
- Our pages show only while the PC sends, and only on the five PC figure screens (0x61 to 0x65), one page on each.
- **The first page is home.** While the PC sends, every other screen gives way to it: Mountain's menu, clock and screensaver, and a figure
  screen without a page. Mountain never starts the screensaver on a figure screen, so it can only be up before the PC sends.
- **Turning** is the volume, on every page. Our code puts the step at 0x20000086, the byte that Mountain's own volume screen uses. The
  dial sends it with its next answer, and the keyboard presses volume up or down for it, whichever figure screen is up. Several steps
  between two answers count as one.
- **While turning** the dial shows the page of the volume instead of the one that is up, until HOLD (value 17) has passed after the
  last turn. Cairn sends that time, so it can change without an install. The number itself comes from Cairn like every other one.
- **Pressing once** goes to the next page. The dial does that by itself, without the PC and without a picture of Mountain's in between.
- **Pressing twice** goes to the first page, without Mountain's menu in between.
- If the screen was off, the first turn only brings back the light, as Mountain's program does it.
- Everything comes through the keyboard's unused equaliser command, `11 82`. Nothing is written to flash.
- If nothing new comes for about 12 seconds, or the marker goes, the dial shows Mountain's screens again, also when turned or pressed.
- If a drawing ever hangs, the dial's watchdog restarts it after 2 seconds, and our code then stays off until the power is cut.

## Why it is not "two orders"

The first idea was that Cairn sends drawing orders: fill a rectangle, copy a piece of a stored picture. That does not hold. The
keyboard passes one byte on every 3 ms, so 20 bytes take 81 ms, and an order for each rectangle makes about 12 a second. A ring or a
graph has hundreds. A turn would also have to go to the PC and back. So there is one order, "put these 14 bytes on the board", and
the dial keeps the pages, signs and history in its own memory and draws from there. No stored picture is needed.

## The parcel

The 20 bytes after `11 82 00 00`. The dial sees them change one by one, so a parcel must show when all of it is there.

| Byte | Low 7 bits |
| --- | --- |
| 0 | `35`, the marker |
| 1, 2 | Place on the board, low part first |
| 3 | Sum of each other byte times its number, counted from 1 |
| 4 to 19 | 14 bytes for the board, as one row of bits, lowest first |

The top bit of all 20 is the same and turns over with every parcel. There is no answer, so parcels can get lost. In a model of the
keyboard's order with a parcel every 120 ms nearly none are, and 3 to 15 in 100 when the keyboard has other news for the dial. So
Cairn sends the whole board twice, about half a minute each time, and then one part of it each second for ever. Changed values go first. If the
dial shows none of our screens, as after it was pulled out and put back, all of it goes at full speed again.

## The board

3,520 bytes at 0x20003240, to the end of the chip's memory. Numbers are low byte first.

| Place | What |
| --- | --- |
| 0 to 0xFF | Values, two bytes each, and the history, one byte for each sample from 0 to 100. A value from 1000 on is not shown |
| 0x100 | Sum over the rest, 4 bytes: start with the end, then for each byte times 31 plus the byte. Without it nothing is drawn |
| 0x104 | Where the pages end, 2 bytes |
| 0x106 | Steps in the history |
| 0x107 | Pages, 1 to 5, without the one of the volume |
| 0x108 | The first item of each page and of the volume's, which comes last, and one more for the end |
| 0x110 | Items of 12 bytes, at most 24 on a page |
| at the end | Signs: two bits for each pixel, lowest first, line after line. The free room lies before them, so a change moves few bytes |

An item is kind, x, y, wide, high, number of its value, colour, second colour (2 bytes each, 5-6-5 bits) and data (2 bytes). It is
drawn again when its value changes. Items are drawn in their order, so a page starts with a black bar over everything.

| Kind | What | Data |
| --- | --- | --- |
| 0 bar | Filled from the left with the value in percent. The second colour is the rest | |
| 1 sign | Bits 3, 4: digits, or 0 for a label. Bits 5, 6: left, middle, right, with noughts. Bit 7: twice the size, smoothed. One digit can be any picture: a value of 0, 60 or 100 shows it, and picks its colour | Place of the sign |
| 2 graph | The value is the newest step. Four pixels a step, the newest on the right | Place of the first sample, bytes from step to step |
| 3 ring | Three quarters, open at the bottom. x and y are the middle, wide and high the outer and inner radius | |
| 4 film | Version 5 only. A frame made of letters, from the picture store, see "The film". 168 by up to 192, Cairn uses 184. The value is the frame plus 256 times the tone | |

Colour 1 means "from green to red with the value".

Value 17 is HOLD, in rounds of the dial's main loop, about 3 ms each. Version 2 of our program does not know it or the page of the volume, and
leaves both alone: there a turn goes from page to page and a press does nothing. Version 3 is as version 4, but Mountain's
screens stay there, and two presses bring its menu. With an older Cairn, both change the volume without showing it.

`src/dash/board.rs` packs a list of pages into this, with only the signs they use. `ui/dash.js` draws from it in Cairn's window. A new
page is made in the window and needs no code. A new kind of item needs work in `dash.c` (and an install), `board.rs`, `parts.rs`,
`dash.js` and `draft.js`.

A label can be any text of up to 24 letters. `src/dash/words.rs` puts it together from the letters in `signs.rs`, and the dial gets it as
one picture. A letter takes about 25 bytes, and the same text twice is kept once.

The board is nearly full: Cairn's four pages and the volume's leave 117 bytes, or 213 with the film in place of the rings. So signs have no empty edges, except where twice the size
needs one. The large digits have one empty line above each digit and none below the last one, because the dial takes what lies past the
end of the board for empty. So they must stay the last thing on it, and a test looks after that.

When the dashes change while Cairn runs, only the parcels that differ are sent, the sum last. Until all of it is there the dial draws nothing
of ours, and Cairn keeps sending as always.

## The film

For moving figures (version 5, seen on the real dial). A parcel is far too slow for frames, so they are in the store, in
the place of the dial's own picture: 97,920 bytes at 0x576000. They get there as that picture does (`set_picture` in `src/device.rs`), once, and
again only when the figures change, because that writes to flash. While they are there, the dial has no picture of its own.

| Place, from 0x576000 | What |
| --- | --- |
| tone x 512 | A tone: 8 lines of 64 bytes, one for each line of a letter. In each, 16 letters of 4 bytes: colour (2), bits of this line, lowest left (1), empty (1) |
| frame x 384 | A frame: 24 rows of 16 bytes. The first 14 are 28 letters, four bits each, the lower half first |

Tones and frames share the room. With tones 0 to 47, frames are 64 to 254. A letter is 6 by 8 pixels. A tone holds the shapes of the letters too, so
a louder tone can have denser letters. Cairn moves a figure by sending another value. The dial draws the newest one when it is ready with the last.

One frame takes 12 rounds of the main loop and 2.8 million instructions. The chip's speed is not known, so the frames a second are not either: 6 to 9
is a guess. It looks right on the real dial. Whatever is in the store, the dial never writes past its line of pixels, and a test looks after that.

Cairn sends it as value 18, FILM, about every 120 ms and only while its page is up. The history starts at 38, so it has 43 steps. The dial draws the
first item with a new value, and a film always has one, so it is the last item of its page. Out of four parcels one is for the other values, if one waits.
The figures are in `assets/shapes.bin`, made by `tools/make-shapes.py`: six figures with tones 0 to 47 and frames 64 to 247, 46 for a
whole turn.

The dial cannot be asked which version it has. So `install.py` writes it to `dial.json` beside Cairn after a good run (0 for Mountain's, or when the dial
did not come back), and Cairn offers the film only from version 5 on, and only when that file also says that the figures are there.

## Making and testing it

Needs clang for ARM (the Android NDK 27.1 has it) and Python with Pillow. `OUT` is a folder outside the repo.

```
python build.py <BIN_140.res from Mountain's updater> OUT
python check.py OUT/dial-stock.bin OUT/dial-dash.bin
python test_dash.py OUT
cargo run --example dash_parcels -- OUT/parcels.bin [a dash of your own, as examples/own-dash.json]
python preview.py OUT/dial-dash.bin OUT/parcels.bin OUT/preview.png
python test_install.py OUT
python install.py OUT stock
```

`test_install.py` also needs `OUT/keyboard-stock.bin`: 113,392 bytes of `BIN_140.res` from 0x2c400. The last line only checks the
image and sends nothing. `test_dash.py` also runs `test_pages.py` and `test_turning.py`, which needs the keyboard's program too. When all
of them are good it writes `OUT/tested.txt`, and the installer refuses our image without it.

| File | What it does |
| --- | --- |
| `dash.c`, `dash.ld` | The added code, and the addresses of Mountain's routines it calls |
| `font.py` | Makes the digits, labels and letters, `src/dash/signs.rs` |
| `build.py` | Puts the code behind Mountain's program and changes the four calls |
| `check.py` | Proves that nothing else differs |
| `thumb.py`, `dial.py` | A stand-in for the chip, its screen and its picture store |
| `board.py`, `faces.py` | Boards and parcels for the tests |
| `test_dash.py` | Runs both programs and compares them: Mountain's screens stay as they were, and come back |
| `test_pages.py` | Our pages: parcels, drawing, and boards of pure chance |
| `test_turning.py` | Turning, pressing and the way home, and that a step becomes a volume key in the keyboard's own program |
| `preview.py` | Draws what the dial would show, from Cairn's own parcels |
| `install.py` | Installs Mountain's dial program or ours |
| `usb.py` | Finds the keyboard in Windows and passes reports to and fro |
| `chips.py` | A stand-in for the keyboard and the dial together, run by Mountain's own code |
| `test_install.py` | Runs the installer against `chips.py`, and breaks the transfer in many ways |
| `parallel.py` | Runs each test in a process of its own, ten at a time for each file |

## Installing

Cairn and Base Camp must be closed. Mountain's own unchanged program goes first (`stock`), to prove the route. Ours (`dash`) is
refused until `install.log` in the same folder says that this worked. Versions 2, 3 and 4 can be put back from `keep/dial/image2`, `image3` and
`image4` without `check.py`, which knows only the newest: the installer knows those images by their sums.

| Step | Report | Answer |
| --- | --- | --- |
| Choose the dial | `AA 55 21 01` | `FA` when it is there |
| Read the choice back | `AA 55 22` | `FA 01`. Anything else stops the run |
| Ask who it is | `AA 55 80` | `FA 0B 06 1F 7A 24 00`: the dial, version 24. The keyboard itself would say `82 32 01 00` |
| Start | `AA 55 10`, size (3 bytes), sum (2 bytes) | `FA` |
| Send | Blocks of 64 bytes | `FA` and the count of bytes so far, after the last one also the sum and `FA` |

The reasons for the rules in `install.py`:

- **Read the choice back.** If the dial is not ready, the keyboard keeps its older choice. That can be the keyboard itself, and a
  start would then write over the keyboard's own program. So the dial is chosen and read back again right before the start.
- **One report at a time, a question every 10 ms.** After "busy" (`FB`) the keyboard takes the next report as a question. After
  "done" (`FA`) it takes it as data. A report sent too early replaces the one before it.
- **Stopping early is safe.** The dial fills a spare place at 0x11a00. Only when it has everything and the sum is right does it mark
  the copy, and only its start program then puts the copy over the old program.
- **The last two blocks count as the end.** If the cable brings a block twice, the program can be complete one block early. From there
  on a failed run says that the dial may be changing its program, not that it still has the old one.
- **Pull the plug at the end.** The start also puts the key lights in an update state. That is in memory only, and a replug ends it.

## What the tests do not show

- The real chip: timing, interrupts, and the update link while we draw.
- The program that starts the dial. It is not in Mountain's file, so nobody here has read it.
  It copies the new program into place, and `chips.py` only imitates that.

## Seen on the real dial

Six installs on one keyboard, each about half a minute, and the dial came back every time: Mountain's own, then our versions 1 to 5.
So the copy is made, and the memory from 0x20003000 is there.
