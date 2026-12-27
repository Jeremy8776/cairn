// What every tab shares: talking to the program, names for keys, and the tabs. The program owns
// every setting. This page shows what `cairn.show` is given and sends back what the user picks.
// Changes go out when a control is let go, not while it moves, because each one is written to the
// keyboard.
"use strict";

const $ = (id) => document.getElementById(id);
const send = (what, extra = {}) => window.ipc.postMessage(JSON.stringify({ do: what, ...extra }));
const make = (tag, props = {}, ...children) => {
  const e = Object.assign(document.createElement(tag), props);
  e.append(...children);
  return e;
};
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
const toHex = (c) => "#" + c.map((v) => v.toString(16).padStart(2, "0")).join("");
const fromHex = (h) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16));
const within = (v, min, max) => Math.min(max, Math.max(min, Math.round(+v) || 0));
const fileName = (path) => path.split(/[\\/]/).filter(Boolean).pop() ?? "";

let state = null;
// Each tab adds a function that takes in a new state.
const panels = [];

// ---- Keys and what to call them ----

const KEY = new Map(DATA.keys.map((k) => [k.code, k]));
const DISPLAY = DATA.displayKeys.map((k) => k[0]);
const spaced = (code) => code.replace(/([a-z])([A-Z0-9])/g, "$1 $2");
function keyName(code) {
  const k = KEY.get(code);
  const plain = k && k.legend.length === 1 && !/^(Numpad|Arrow)/.test(code);
  return plain ? k.legend : spaced(code);
}
const MODIFIERS = [[1, "Ctrl"], [2, "Shift"], [4, "Alt"], [8, "Win"]];
const shortcutName = (s) => [...MODIFIERS.filter(([bit]) => s.modifiers & bit).map((m) => m[1]), keyName(s.code)].join(" + ");
const effectName = (id) => id === "custom" ? "Your own" : DATA.effects.find((e) => e.id === id).name;

// ---- Tabs ----

const tabs = [...document.querySelectorAll("[role=tab]")];
const isOpen = (id) => !$(id).hidden;
const opened = []; // functions to call when another tab opens
function openTab(id) {
  for (const t of tabs) {
    const on = t.dataset.tab === id;
    t.setAttribute("aria-selected", on);
    t.tabIndex = on ? 0 : -1;
    $(t.dataset.tab).hidden = !on;
  }
  document.querySelector("main").scrollTop = 0;
  for (const f of opened) f(id);
  Frames.wake();
}
tabs.forEach((t) => t.addEventListener("click", () => openTab(t.dataset.tab)));
