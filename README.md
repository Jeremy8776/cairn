<p align="center">
  <img src="docs/art/banner.svg" alt="Cairn. Runs the Everest Max keyboard from the tray. The letters are keys, a dial turns, and its light runs out over the board." width="100%">
</p>

# Cairn

A small Windows app for the Mountain Everest Max keyboard, in place of Base Camp. It sits in the tray, works offline
and is written in Rust.

- **Lighting:** the keyboard's own effects, seven more that Cairn draws (sound, fire, rain, PC load and others), and your own painted keys.
- **Keys:** functions, shortcuts, macros, and things on the PC: open programs, type text, control OBS Studio. Pictures for the four display keys.
- **Profiles:** five, and each can belong to a program.
- **Signals:** the keys show how far ComfyUI is, whether a build runs, when Claude Code waits for you, and the shortcuts of Adobe's programs.
- **The dial:** live pages with the time, the PC's load, and a figure made of letters that turns with the sound. This part needs an addition
  to the dial's firmware, see below.

## Before you use it

- It was made for and tried on **one keyboard: UK layout, firmware 57**. With any other firmware version it refuses to connect.
- Close Base Camp first. Two programs must not drive the keyboard at once.
- Macros are kept as plain text beside the program, so do not record passwords.
- **The live pages change the program of the dial.** `firmware/install.py` does that, and only when you tell it to. It worked every time
  on that one keyboard, but it can go wrong, and nobody knows whether a dial that does not start can be rescued. Everything
  else in Cairn works without it. Mountain's own firmware is not in this repository.

## Build

Needs Windows, Rust and the Windows SDK. The window uses the WebView2 that comes with Windows.

    cargo build --release
    powershell -ExecutionPolicy Bypass -File tools/install.ps1

The second line puts Cairn in `Apps\cairn` of your user folder and opens it.

[START HERE.md](START%20HERE.md) has everything it can do and how the code is laid out. [firmware/README.md](firmware/README.md)
explains the dial.

## Licence

[MIT](LICENSE). What comes from others is in [THIRD-PARTY.md](THIRD-PARTY.md). "Mountain", "Everest" and "Base Camp" belong to their
owner. Cairn has no connection to them.
