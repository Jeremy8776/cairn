// The window's own controls, so that nothing on it is drawn by the browser: segments, toggles,
// sliders, rows, sheets, questions and tips. Each control that holds a value has `show(value)`.
"use strict";

const option = (value, text) => make("option", { value, textContent: text });
const group = (label, options) => make("optgroup", { label }, ...options);
const button = (text, onclick, props = {}) => make("button", { type: "button", textContent: text, onclick, className: "act", ...props });
function select(name, options, change) {
  return make("select", { ariaLabel: name, onchange: (e) => change(e.target.value) }, ...options);
}
const keyOptions = () => DATA.keys.filter((k) => k.code !== "Fn").map((k) => option(k.code, keyName(k.code)));

// ---- Groups of buttons. Arrow keys only move the focus: picking everything on the way would write
// each one to the keyboard. ----

function arrows(host, items, choose = () => {}) {
  host.addEventListener("keydown", (e) => {
    const step = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[e.key];
    const at = items().indexOf(document.activeElement);
    if (!step || at < 0) return;
    e.preventDefault();
    const next = items()[(at + step + items().length) % items().length];
    next.focus();
    choose(next);
  });
}
arrows($("tabs"), () => tabs, (t) => t.click());

function check(items, chosen) {
  items.forEach((b, n) => {
    b.setAttribute("aria-checked", b === chosen);
    b.tabIndex = b === chosen || !chosen && n === 0 ? 0 : -1;
  });
}
const radio = (b) => { b.setAttribute("role", "radio"); return b; };
const radios = (host) => [...host.querySelectorAll("[role=radio]")];
function radioGroup(name, props = {}) {
  const host = make("div", { ariaLabel: name, ...props });
  host.setAttribute("role", "radiogroup");
  arrows(host, () => radios(host));
  host.show = (value) => check(radios(host), radios(host).find((b) => b.dataset.value === String(value)));
  return host;
}
function choice(value, text, pick, className = "choice") {
  const b = radio(button(text, () => pick(value), { className }));
  b.dataset.value = value;
  return b;
}
// One of a few: `entries` are [value, text].
function segments(name, entries, pick) {
  const host = radioGroup(name, { className: "seg" });
  host.append(...entries.map(([value, text]) => choice(value, text, pick, "")));
  host.show();
  return host;
}
// The same for longer lists, which wrap.
function choices(name, entries, pick) {
  const host = radioGroup(name, { className: "choices" });
  host.append(...entries.map(([value, text]) => choice(value, text, pick)));
  return host;
}
const TICK = '<svg class="tick" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M20 6 9 17l-5-5"/></svg>';
// Any of a few: `entries` are [id, text], and `changed` hears { id: on } of all of them.
function several(name, entries, changed, className = "several") {
  const host = make("div", { className, ariaLabel: name });
  host.setAttribute("role", "group");
  const boxes = entries.map(([id, text]) => {
    const b = make("button", { type: "button", innerHTML: TICK, onclick: () => {
      b.setAttribute("aria-checked", b.ariaChecked !== "true");
      changed(host.now());
    } }, make("span", { textContent: text }));
    b.setAttribute("role", "checkbox");
    b.setAttribute("aria-checked", false);
    b.dataset.value = id;
    host.append(b);
    return [id, b];
  });
  host.now = () => Object.fromEntries(boxes.map(([id, b]) => [id, b.ariaChecked === "true"]));
  host.show = (values) => { for (const [id, b] of boxes) b.setAttribute("aria-checked", !!values[id]); };
  return host;
}

// ---- Rows, switches and sliders ----

const toggle = (changed, props = {}) => make("input", { type: "checkbox", className: "switch", onchange: (e) => changed(e.target.checked), ...props });
function row(name, note, ...controls) {
  const small = make("small", { textContent: note, hidden: !note });
  const whole = controls.length === 1 && controls[0].type === "checkbox";
  const item = make(whole ? "label" : "div", { className: "item" }, make("div", {}, make("b", { textContent: name }), small), ...controls);
  item.note = small;
  return item;
}
// A setting beside a title: its name, what it is set to in words, and the control.
function setting(name, control) {
  const said = make("output");
  const e = make("div", { className: "set" }, make("span", {}, name + " ", said), make("div", { className: "line" }, control));
  e.say = (text) => { said.value = text; };
  return e;
}
// `moved` hears of every step while it moves, `done` of the value it is let go at.
function slider(name, [min, max, step], moved, done = () => {}) {
  const bar = make("input", { type: "range", min, max, step, ariaLabel: name });
  const fill = () => bar.style.setProperty("--at", (bar.value - min) / (max - min) * 100 + "%");
  bar.addEventListener("input", () => { fill(); moved(+bar.value); });
  bar.addEventListener("change", () => done(+bar.value));
  bar.show = (value) => { bar.value = value; fill(); };
  fill();
  return bar;
}

// Fills a part of the page again without taking the focus from whoever uses the keyboard.
function refill(host, ...nodes) {
  const nameOf = (e) => e.ariaLabel || e.textContent;
  const had = host.contains(document.activeElement) ? nameOf(document.activeElement) : null;
  host.replaceChildren(...nodes);
  if (had) [...host.querySelectorAll("button, input, select, textarea")].find((e) => nameOf(e) === had)?.focus();
}

// ---- Sheets and questions ----

// Escape closes only what is in front. Left to the browser it could close a question and the sheet
// under it together, and lose what the question was about.
addEventListener("keydown", (e) => {
  const box = [...document.querySelectorAll("dialog[open]")].at(-1), mixer = document.querySelector("#mixer:popover-open");
  if (e.key !== "Escape" || document.querySelector("select:open") || !mixer && !box) return;
  e.preventDefault();
  if (mixer) mixer.hidePopover(); else box.leave();
});

// `leave` may refuse, or ask first. The lines about errors and sending move to the sheet in front.
function sheet(name, { leave = () => true, closed = () => {}, className = "" }, ...content) {
  const box = make("dialog", { className, ariaLabel: name }, make("h1", { textContent: name }), ...content);
  const lines = $("lines"), home = lines.parentElement;
  box.leave = async () => { if (await leave()) box.close(); };
  box.addEventListener("cancel", (e) => { if (e.target === box) { e.preventDefault(); box.leave(); } });
  box.addEventListener("close", () => {
    home.prepend(lines);
    box.remove();
    closed();
  });
  document.body.append(box);
  box.firstChild.after(lines);
  box.showModal();
  Frames.wake();
  return box;
}
const foot = (...content) => make("div", { className: "foot" }, ...content);
const gap = () => make("span", { className: "gap" });

function ask(text, yes) {
  return new Promise((answer) => {
    const box = make("dialog", { className: "question", ariaLabel: text }, make("p", { textContent: text }),
      foot(gap(), button("Cancel", () => box.close()), button(yes, () => box.close("yes"), { className: "act main" })));
    box.leave = () => box.close();
    box.addEventListener("close", () => { box.remove(); answer(box.returnValue === "yes"); });
    document.body.append(box);
    box.showModal();
  });
}

// ---- Tips. Elements say what theirs is with `data-tip`, and screen readers have the same words from
// the name. ----

// Puts a pop-up under a place, or above it where there is no room, and always inside the window.
function placeBy(pop, r) {
  const high = pop.offsetHeight, below = r.bottom + 6;
  pop.style.left = Math.max(8, Math.min(r.left, innerWidth - pop.offsetWidth - 8)) + "px";
  pop.style.top = Math.max(8, below + high > innerHeight - 8 ? r.top - 6 - high : below) + "px";
}
const tip = make("div", { id: "tip", popover: "manual", ariaHidden: true });
document.body.append(tip);
const hideTip = () => { if (tip.matches(":popover-open")) tip.hidePopover(); };
function showTip(text, place) {
  hideTip();
  if (!text) return;
  tip.textContent = text;
  tip.showPopover();
  placeBy(tip, place);
}
for (const type of ["pointerover", "focusin"]) document.addEventListener(type, (e) => {
  const from = e.target.closest?.("[data-tip]");
  showTip(from?.dataset.tip, from?.getBoundingClientRect());
});
for (const type of ["pointerdown", "scroll", "pointerleave", "focusout"]) document.addEventListener(type, hideTip, true);
