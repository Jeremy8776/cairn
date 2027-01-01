# Cairn

A small Windows app for the Mountain Everest Max keyboard, in place of Base Camp. Working name.

Status on 27/12/2026: in daily use on one keyboard (UK layout, firmware 57), with the dashes on its dial. Not every item was checked
there. "Not seen yet" below lists what is left.

## Use it

Cairn lives in `Apps\cairn` of your user folder, on the system drive, so it needs neither this folder nor the drive it is on. Open
`cairn.exe` there. The window shows your keyboard, and a tray icon appears: a red Enter key with a yellow dial in
its corner. Click the tray icon, or open the program again, to bring the window back. Closing the window leaves
Cairn in the tray.

The line at the top only says something when Cairn is not connected. Turn on **Start with Windows** in the settings (the icon at the
top right), and it starts in the tray without opening the window.

If Base Camp runs, Cairn stands by and says so, because two programs must not drive the keyboard at once.

## What is where

The keyboard in the window is also how you use it: click a key to change it, or the dial to go to its settings.

| Where | What you can do |
|---|---|
| Lighting | 8 effects kept in the keyboard, 7 drawn by Cairn (Rainbow, Aurora, Fire, Rain, Stars, Sound, PC load), and **Your own**: click or drag over the keys to paint them |
| Keys | Click a key, or pick it from the list behind its name. Give it a keyboard function, another key, a shortcut, a macro, or something on the PC. Changed keys show their new job on the cap. D1 to D4 also have **What it shows**, for the picture |
| Keys, Macro | **Record a new macro** and **Change macros** open the macros: record, change, export, import |
| Dial | A timer (click the minutes to type others) and the dashes. With **Dashes** switched off, also Mountain's own screens: the menus, the clock, the screensaver, your own picture. Point at a menu to see it on the dial |
| Signals | Status lights, shortcut hints, Caps Lock and microphone signals, the lock lights, lights off when locked or idle. Point at a row to see it on the drawing |
| Profile name, top right | Five profiles: name, copy, export, import. Each can belong to a program, and Cairn switches when that program is in front |
| Settings icon, top right | Start with Windows, game mode, backup, firmware |

**Lights** at the top switches all key lights off and on.

**On the PC** can open programs, files and web pages, type text, press keys, switch the microphone or the
speaker, start a timer, control OBS Studio, and more. A key can do several things in a row, and something else when it
is held down. Any key other than D1 to D4 has to be pressed once first, so that Cairn learns to recognise it. The window
asks for that.

For OBS, switch on its WebSocket server first (in OBS: Tools, WebSocket Server Settings). Cairn reads the port and password
from OBS's own settings and keeps them nowhere else.

## Status lights

On the **Signals** tab. **Show me on the keyboard** plays them all once, in fourteen seconds.

- **ComfyUI:** the number row (1 to =) fills up, then flashes green or red. ComfyUI tells only its own page how far a
  render is, so Cairn counts the finished jobs in the queue and guesses the running one from how long the same workflow
  took last time. Without a last time the bar moves back and forth. It looks for ComfyUI on ports 8188, 8000, 8001 and 8189.
- **Builds:** the bar moves back and forth while cargo or ninja builds, and flashes if the build took ten seconds or more.
- **Claude Code:** Esc pulses, quickly when it needs an answer and slowly when it has finished. It stops when you write to
  Claude, or after 10 minutes (an hour for a question). Switching it on adds five hooks to `~/.claude/settings.json` that run
  `cairn.exe --claude`. They pass on only the session's number and what happened. The file as it was is kept once
  beside it as `settings.before-cairn.json`. Switch it off before you move or delete Cairn.
- **PC load:** the left edge of the keyboard shows the processor and the right edge graphics, filling upwards from green to
  red. A bar comes after three seconds at 70% or more and goes after three seconds below 60%, so most of the time there is
  none. Without the numpad there is no bar for graphics, because the right edge is the numpad's.
- **Your own scripts:** `cairn.exe --status 40` (percent), then `busy`, `done`, `failed` or `off`.

## Shortcut hints

Hold Ctrl for a third of a second in Photoshop, Illustrator, InDesign or Premiere Pro, and only the keys with a shortcut
stay lit. Add Shift or Alt to see that combination. A faint Shift or Alt key means that it has shortcuts too. Let go of
Ctrl and your lighting comes back. The switch is on the **Signals** tab.

The keys come from the shortcut files that Adobe installs with each program, so shortcuts you changed yourself are not
shown. `python tools/read-shortcuts.py` reads them again after an update of the programs.

## What needs Cairn running

- The keyboard stores its own effects, key functions, shortcuts, macros and pictures. They work with no app running, and
  Cairn changes them only when you pick something.
- Cairn has to run for the dial's clock, volume, PC figures and dashes, the effects it draws itself (Rainbow to PC load, see above), "On the PC" keys,
  the timer, the status lights, the shortcut hints, the Caps Lock and microphone signals, and switching profile with the program in front.
- The keyboard takes keys only for the profile in use. So a copied or restored profile is sent when you next switch to it.

## Files

These are beside the program, in `Apps\cairn` of your user folder:

- `cairn.json`: settings and macros. Macros are plain text there, so do not record passwords.
- `pictures`: a copy of each picture for the window, because the keyboard cannot be asked for them. The first ones
  came from Base Camp, so they can be out of date until you send a picture from Cairn.
- `dial.json`: what is in the dial's flash, because it cannot be asked: the version of our program (`firmware/install.py` writes it) and
  which figures it has. Without it Cairn does not offer the Spinner.
- `webview`: the window's own cache. It can be deleted while Cairn is closed.

These are beside the source, and not in git:

- `keep`: what Base Camp and Mountain leave behind and may be needed again. `keep/base-camp` has Base Camp's database, its pictures and
  the installer of version 1.9.9. `keep/dial` has Mountain's firmware 57 and the images for the dial.


## Firmware

Cairn writes only to firmware 57, the version it was made for, and has no way to install firmware. Use Mountain's
own updater. After an update to anything other than 57, Cairn refuses to connect until it has been checked.

`firmware/` holds our own addition to the dial's program, so that Cairn can put live pages on it, a turn is the volume and a press goes
to the next page. How it works is in `firmware/README.md`.

## A dash on the keyboard

Four live dashes on the dial: **Overview** (time, processor, graphics and memory), **Load** (those three, disk and network, each with
its last two minutes), **Spinner** and **Processor**. **CLAUDE** comes up on all of them while Claude Code waits: amber for a question, green
when it has finished. They are on the dial's **PC figures** screens.

**Spinner** is a figure made of letters (smiley, rose, skull, heart, alien or ghost) that turns, faster and brighter with the sound. It needs version 5
of our program on the dial, and then **Send the figures...** on the **Dial** tab, once. The figures take the place of the dial's own picture. Until
both are there, Rings (three loads as rings) stands in for it. In the window the figure turns by itself and does not follow the sound.

- **Turn** the dial for the volume. The whole dial shows it, and the dash comes back 2 seconds after the last turn.
- **Press once** for the next dash, **twice** for the first one.
- **The first dash is home.** While Cairn runs, none of Mountain's own screens stays up: the dial goes to the first dash. Mountain's menu, clock and
  screensaver are there only when Cairn is closed or **Dashes** is off, and so are their settings on the **Dial** tab.

After a power cut they need up to a minute. The switch is **Dashes** on the **Dial** tab, under "Kept up to date by Cairn". They need our
program on the dial, see "Firmware".

The **Dial** tab shows them live too. Under **Dashes** you choose which one is drawn there. It does not change the page on the dial.
When the volume changes, it shows that for a moment, as the dial does while you turn it.

**Change...** beside them opens all dashes. There you choose which ones are on the dial, five at most, and in which order. Drag
them into place, also onto the dial and off it, or use the buttons. **Make first** puts one at the front, so that it is home. It says how much
room is left. What does not fit is refused with the reason, and nothing is sent.

**A dash of your own:** choose **New dash...**, or **Copy...** to start from one of Cairn's. Add numbers, labels, bars, rings, graphs and blocks,
and Claude's name. Drag them on the dial, or move them with the arrow keys. A label can be any text of up to 24 letters. Saved dashes are in the
settings, up to 20 of them. A changed dash goes to the dial by itself within a minute, without an install or a restart. **Back to Cairn's own** puts the four
on the dial again and keeps yours. If saved dashes cannot be read or do not fit, the four show instead. Traffic and Time come with Cairn too, but
are not on the dial, because they do not fit beside the four.

The PC load also shows on the two edges of the keyboard, see "Status lights".

## What wears the keyboard

Measured on a real keyboard, and read in Mountain's firmware 57. Our dashes write nothing to flash.

- **Pictures go into the flash memory**, which wears with every write. That holds for the dial and for D1 to D4, so never refresh a
  picture on a timer. One display key takes 20 to 60 seconds (other projects), the dial's picture probably minutes. Cairn sends
  nothing else meanwhile.
- **The dial's settings are almost certainly in the flash too**, and the chosen screen is one of them. A write takes 820 to 855 ms, a
  figure that is only shown 3 ms. Flash of this kind often lasts about 100,000 writes, which a switch every ten seconds would use up in
  twelve days. So write them only when the user changes one, and never let the PC rotate Mountain's screens.
- **The clock is slow to set** (67 to 117 ms), and may be in the flash. So its hands cannot be needles, and Cairn sets it only every 30
  minutes, on connecting, after a change to the dial's settings, and when the PC's time jumps or the PC has slept. `src/clock.rs`
  decides that.
- **Without our program the dial draws nothing live**: Mountain's takes only numbers and stored pictures.

## Not seen yet

- The bars on the two edges on the real keyboard, above all whether they fill upwards. The order of the lights comes from
  `everest-mac`.
- The status lights with a real ComfyUI render. They were tested with a stand-in.
- **Switch to the next speaker**, which uses a part of Windows that Microsoft does not document.
- The ready-made shortcuts for DaVinci Resolve and Zoom on the Keys tab, written down from memory. The Adobe ones with Ctrl
  match Adobe's own files.

While any signal shows, Cairn draws Reactive itself, which may fade a little differently from the keyboard's own.

## Left out

- Installing firmware, see above.
- Twitch, YouTube and Spotify functions that need your accounts. Media keys work with all of them.
- Razer Chroma, other languages and other keyboard layouts.
- Base Camp's telemetry, feedback form and update check.
- One lighting for all profiles at once. Copy a profile instead.

## Build

    cargo test -j 8
    cargo build --release -j 8

Quit Cairn, then put the new build in its place and open it:

    powershell -ExecutionPolicy Bypass -File tools/install.ps1

- `cargo run --example window` opens the window with made-up settings, without the keyboard. Add `-- check` to try
  and measure everything at several sizes, out of sight. It also names any request that the window can no longer send.
  `-- check 0` to `-- check 3` do one size each, to run side by side.
- `python tools/make-icon.py` draws the icon again (needs Pillow). Change the shapes there, not in `assets`.
- `python tools/make-shapes.py` makes the figures of the Spinner again (needs numpy and Pillow). With a file name it also draws them as a moving
  picture. Change them in `tools/shapes.py`. The dial then needs them again.
- `cargo run --example check` asks the keyboard for its version and settings. It changes nothing.
- `cargo test --test news -- --ignored` tries the status lights with a stand-in for ComfyUI. Quit Cairn first.
- `cargo run --example dash_parcels -- FILE` writes what Cairn would send for our dashes on the dial, with a made-up load. Add
  `examples/own-dash.json` for a dash of your own.
  `firmware/preview.py` draws the pages from it. Neither touches the keyboard.
- `cargo run --example stats` prints the PC figures.

## How the code is laid out

- `src/worker.rs` is the only part that talks to the keyboard, on its own thread. `src/protocol/` builds the packets and
  `src/device.rs` sends them.
- `src/app.rs` owns the settings and joins the worker, the tray menu (`src/menu.rs`) and the window (`src/window.rs`).
- `src/news/` finds out about ComfyUI, builds and Claude Code, each on its own thread.
- `src/edges.rs` has the PC load on the two edges: when a bar shows and how it is drawn.
- `src/clock.rs` decides when the dial's clock is set. `src/feed.rs` sends it, with the volume and the PC figures.
- `src/dash/` has our own dashes on the dial: `parts.rs` is what a dash is made of, `pages.rs` those that come with Cairn and the page of the volume, `looks.rs`
  the saved ones and which are on the dial, with every check, `glass.rs` what is outside the round glass or lies over something else,
  `words.rs` texts, `film.rs` turns the figure of the Spinner with the sound, `board.rs` packs it all, `mod.rs` sends it in small parcels. In the window, `dashes.js` is the sheet with all of
  them, `arrange.js` dragging them there and `draft.js` the editor. They need our program on the dial, see `firmware/README.md`. Mountain's program ignores them. `ui/dash.js` draws them in
  the window from the same bytes.
- `src/flash.rs` knows what is in the dial's flash. `src/app/shapes.rs` sends the figures. `tools/make-shapes.py` makes them from `tools/shapes.py`, as
  `assets/shapes.bin` and `src/dash/shapes.rs`.
- `src/hints.rs` decides when shortcut hints show. `src/hints/lists.rs` is written by `tools/read-shortcuts.py`.
- `src/layout.rs` lists every key once, for the program and for the page.
- `ui/` is the window's page. `src/ui.rs` gives it the settings, and `src/request.rs` checks what it sends back. There,
  `light.js` has the colours of every effect, `keyboard.js` and `face.js` draw the keyboard and the dial, `controls.js` has
  the buttons, rows and sheets, and each tab has its own file.

Sources and licences: [THIRD-PARTY.md](THIRD-PARTY.md).
