// The Signals tab: what the key lights tell by themselves. Pointing at a row plays its signal on the
// drawing. "Show me" plays them on the real keyboard.
"use strict";

const NUMBER_ROW = ["1234567890"].flatMap((d) => [...d].map((n) => "Digit" + n)).concat("Minus", "Equal");
const BLUE = [0, 110, 255], GREEN = [0, 255, 60], AMBER = [255, 120, 0], DARK = [0, 0, 0];
const flash = (t, colour) => Math.floor(t * 4) % 2 ? colour : DARK;
const onRow = (paint) => (k, t) => NUMBER_ROW.includes(k.code) ? paint(NUMBER_ROW.indexOf(k.code), t) : null;
const onKeys = (test, colour) => (k) => test.test(k.code) ? colour : null;

// Its name in the settings, the row, and the light it gives a key: null leaves the key dim.
// `edges` is how full the bars at the two ends are.
const SIGNALS = [
  ["show_comfy", "ComfyUI", "The number row fills as it renders", onRow((n, t) => {
    const done = Light.part(t / 5) * 1.25;
    return done > 1 ? flash(t, GREEN) : Light.dim(BLUE, done * NUMBER_ROW.length - n);
  })],
  ["show_builds", "Builds", "The number row moves while cargo or ninja runs",
    onRow((n, t) => Light.dim(BLUE, 1 - Math.abs(n - 5.5 + 5.5 * Math.cos(t * 1.6)) / 2.5))],
  ["claude", "Claude Code", "Esc pulses when it waits. Adds hooks to Claude Code",
    (k, t) => k.code === "Escape" ? Light.dim([255, 80, 20], Light.wave(t * 4)) : null],
  ["show_load", "PC load", "Left edge processor, right edge graphics, from 70%",
    Object.assign(() => null, { edges: (t) => 0.5 - 0.5 * Math.cos(t * 1.2) })],
  ["show_hints", "Shortcut hints", "Hold Ctrl in an Adobe program to see its shortcuts",
    (k) => /^(Key|Digit|Bracket|Comma|Minus|Equal|Quote|Semicolon|Slash|Tab|Control)/.test(k.code) ? [255, 255, 255] : /^(Shift|Alt)/.test(k.code) ? [40, 40, 40] : DARK],
  ["show_caps_lock", "Caps Lock", "The letters turn amber", onKeys(/^(Key|CapsLock)/, AMBER)],
  ["show_microphone", "Microphone off", "Print Screen, Scroll Lock and Pause turn red", onKeys(/^(PrintScreen|ScrollLock|Pause)$/, [255, 0, 0])],
];

let habits = {};
function changeHabits(change) {
  habits = { ...habits, ...change };
  send("habits", { habits });
}
const signalSwitches = {}, signalRows = {};
for (const [id, name, note, shine] of SIGNALS) {
  const box = signalSwitches[id] = toggle((on) => id === "claude" ? send("claude", { on }) : changeHabits({ [id]: on }), { id });
  const e = signalRows[id] = row(name, note, box);
  e.classList.add("preview");
  for (const type of ["pointerenter", "focusin"]) e.addEventListener(type, () => Board.signal(shine));
  for (const type of ["pointerleave", "focusout"]) e.addEventListener(type, () => Board.signal(null));
}
const lockLights = toggle((on) => send("indicators", { on }), { id: "indicators" });
const offWhenLocked = toggle((on) => changeHabits({ off_when_locked: on }), { id: "off-when-locked" });
const IDLE = [0, 1, 5, 10, 15, 30, 60];
const offAfter = segments("Minutes until the lights go off", IDLE.map((m) => [m, m ? String(m) : "Never"]), (m) => { changeHabits({ off_after: m }); offAfter.show(m); });

$("signals").append(make("div", { className: "rows" }, ...Object.values(signalRows),
  row("Lock lights", "The small Caps Lock and Num Lock lights", lockLights), row("Lights off while the PC is locked", "", offWhenLocked),
  Object.assign(row("Lights off when idle", "Minutes without a key or the mouse", offAfter), { id: "off-after" })),
foot(button("Show me on the keyboard", () => send("demo"), { id: "demo", className: "act main" }),
  make("p", { className: "muted", textContent: "Plays the first four. The number row ends green if it worked and red if it failed." })));

opened.push(() => Board.signal(null));
panels.push((s) => {
  habits = s.habits;
  for (const [id, box] of Object.entries(signalSwitches)) box.checked = id === "claude" ? !!s.claude : habits[id];
  signalRows.claude.hidden = s.claude === null;
  offWhenLocked.checked = habits.off_when_locked;
  offAfter.show(habits.off_after);
  lockLights.checked = s.indicators;
  lockLights.disabled = s.status.kind !== "connected";
});
