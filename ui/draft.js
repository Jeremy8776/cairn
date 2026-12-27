// The sheet that changes one dash. It keeps a sketch, and asks the program after every change how it looks,
// where its items are and what is wrong with it. So the drawing here is the one that the dial will show.
"use strict";

let sketch = null; // { old, name, parts } while one is open
let drafted = null; // the program's last answer about it
let chosenPart = 0, draftDirty = false, keeping = null, draftAsked = false, draftWaits = false;
let staysMiddle = false; // the chosen item was in the middle of the dial before its size changed
const DRAFT = 328; // px across

const MIDDLE = 120, SCREEN = 240, DEEPEST = 204, OUTERMOST = 118;
const colours = { ink: [242, 244, 245], quiet: [150, 156, 162], blue: [90, 169, 240] };
// What each kind is called and how a new one starts, with the room it takes.
const ITEM_KINDS = {
  number: { name: "Number", room: [66, 26], fresh: { value: "cpu", size: "medium", stands: "middle", colour: colours.ink } },
  label: { name: "Label", room: [31, 10], fresh: { text: "CPU", large: false, colour: colours.quiet } },
  bar: { name: "Bar", room: [120, 8], fresh: { wide: 120, high: 8, value: "cpu", colour: null } },
  ring: { name: "Ring", fresh: { outer: 112, inner: 102, value: "cpu", colour: null } },
  graph: { name: "Graph", room: [120, 32], fresh: { wide: 120, high: 32, value: "cpu", colour: colours.blue } },
  block: { name: "Block", room: [120, 2], fresh: { wide: 120, high: 2, colour: colours.quiet, timer: false } },
  claude: { name: "Claude", room: [58, 10], fresh: {} },
  film: { name: "Figure", fixed: true, fresh: {} }, // always in the same place, so one is enough
};
const valuesOf = { number: DATA.dashes.figures, graph: DATA.dashes.series, bar: DATA.dashes.shares, ring: DATA.dashes.shares };
const isFixed = (p) => !!p && !!ITEM_KINDS[p.kind].fixed;
function partName(p) {
  const value = valuesOf[p.kind]?.find(([id]) => id === p.value)?.[1] ?? (p.kind === "label" ? p.text.trim() : "");
  return ITEM_KINDS[p.kind].name + (value && ` (${value})`);
}

// ---- The sheet ----

const draftName = make("input", { type: "text", className: "text", maxLength: DATA.dashes.name, ariaLabel: "Name", id: "draft-name", oninput: (e) => { sketch.name = e.target.value; draftTouched(); } });
const draftDial = make("canvas", { id: "draft-dial", tabIndex: 0, ariaLabel: "The dash. Drag its items, or move the chosen one with the arrow keys" });
draftDial.setAttribute("role", "application");
const adds = make("div", { className: "choices", ariaLabel: "Add" }, ...Object.entries(ITEM_KINDS).map(([kind, { name }]) => button(name, () => addPart(kind), { className: "choice add", ariaLabel: "Add " + name.toLowerCase() })));
adds.setAttribute("role", "group");
const partPick = select("Item", [], (v) => choosePart(+v));
const copyPart = button("Copy", () => {
  const p = structuredClone(sketch.parts[chosenPart]);
  sketch.parts.push({ ...p, y: Math.min(p.y + 14, DEEPEST - 14) });
  choosePart(sketch.parts.length - 1);
  draftTouched();
}, { ariaLabel: "Copy this item" });
const dropPart = button("Remove", () => {
  sketch.parts.splice(chosenPart, 1);
  choosePart(Math.max(0, chosenPart - 1));
  draftTouched();
}, { ariaLabel: "Remove this item" });
const partFields = make("div", { className: "settings", id: "part" });
const draftNote = make("p", { className: "muted", id: "draft-note" });
draftNote.setAttribute("role", "status");
const saveDraft = button("Save dash", () => {
  const { old } = sketch, name = sketch.name.trim(), own = ownNow(), at = own.findIndex((l) => l.name === old);
  keeping = { name, parts: sketch.parts };
  own.splice(at < 0 ? own.length : at, 1, keeping);
  sendDashes({ own, shown: onNow().map((n) => n === old ? name : n) });
}, { id: "draft-save", className: "act main" });
const draftEditor = make("div", { id: "draft" },
  make("div", { className: "page" }, draftDial, setting("Name", draftName), draftNote),
  make("div", { className: "page" }, setting("Add", adds), make("div", { className: "line" }, partPick, copyPart, dropPart), partFields));

function openDraft(look, old = null) {
  sketch = { old, name: look.name, parts: structuredClone(look.parts) };
  [drafted, draftDirty, keeping, chosenPart] = [null, false, null, 0];
  draftName.value = sketch.name;
  sheet(old ? "Change a dash" : "New dash", { className: "wide", leave: mayLeaveDraft, closed: () => { sketch = null; } }, draftEditor,
    foot(gap(), button("Close", (e) => e.target.closest("dialog").leave()), saveDraft));
  draftName.focus({ focusVisible: false });
  if (!old) draftName.select();
  choosePart(0);
  askDraft();
  draftDirty = !old && !!sketch.parts.length; // a copy can be kept as it is
  drawDraftSave();
}
const mayLeaveDraft = async () => !draftDirty || !sketch.parts.length || ask(`Leave ${sketch.name} without saving it?`, "Leave it");

function draftTouched() {
  draftDirty = true;
  drawPartList();
  askDraft();
}
// One question at a time: a drag would send more of them than there are answers.
function askDraft() {
  if (draftAsked) { draftWaits = true; return; }
  draftAsked = true;
  send("draft", { old: sketch.old, look: { name: sketch.name, parts: sketch.parts } });
}
function useDrafted(answer) {
  draftAsked = false;
  if (!sketch) { draftWaits = false; return; }
  // Without a board there is nothing new to draw, so the last drawing stays.
  drafted = { ...answer, board: answer.board ?? drafted?.board };
  if (draftWaits) { draftWaits = false; askDraft(); } else if (staysMiddle) backToMiddle();
  drawDraftSave();
  redrawDraft();
}
// Only the program knows how wide a text is, so this comes after its answer.
const offMiddle = () => { const room = drafted?.rooms[chosenPart]; return room ? MIDDLE - (room[0] + room[2]) / 2 : NaN; };
function backToMiddle() {
  const p = sketch.parts[chosenPart], by = Math.round(offMiddle());
  if (Number.isNaN(by)) return; // it cannot be drawn just now, for instance without a text
  staysMiddle = false;
  if (!by) return;
  p.x = within(p.x + by, 0, SCREEN);
  placeFields?.x.show(p.x);
  askDraft();
}
function drawDraftSave() {
  const empty = !sketch.parts.length;
  saveDraft.disabled = !draftDirty || !drafted || !!drafted.problem;
  const room = typeof drafted?.free === "number" ? `This dash is on the dial, with ${drafted.free} bytes free.` : "";
  draftNote.textContent = empty ? "Add an item, then drag it to its place." : drafted?.problem ?? [drafted?.note, room].filter(Boolean).join(" ");
}

// ---- Items ----

function choosePart(n) {
  staysMiddle = false;
  chosenPart = n;
  drawPartList();
  drawPart();
  redrawDraft();
}
function drawPartList() {
  const names = sketch.parts.map(partName), seen = {};
  refill(partPick, ...names.map((name, n) => option(n, names.indexOf(name) === names.lastIndexOf(name) ? name : `${name} ${seen[name] = (seen[name] ?? 0) + 1}`)));
  if (names.length) partPick.value = chosenPart;
  partPick.hidden = copyPart.hidden = dropPart.hidden = !names.length;
  const full = names.length >= DATA.dashes.parts, addFigure = adds.lastChild;
  for (const b of adds.children) b.disabled = full;
  copyPart.disabled = full || isFixed(sketch.parts[chosenPart]);
  addFigure.hidden = !state.shapes;
  addFigure.disabled ||= sketch.parts.some(isFixed);
}

function addPart(kind) {
  const { room, fresh, fixed } = ITEM_KINDS[kind], place = fixed ? {} : room ? freePlace(room) : { x: MIDDLE, y: MIDDLE };
  const p = { kind, ...place, ...structuredClone(fresh) };
  if (kind === "ring") {
    // Inside the ones there are.
    const inside = sketch.parts.filter((o) => o.kind === "ring" && o.x === MIDDLE && o.y === MIDDLE).map((o) => o.inner);
    p.outer = Math.min(p.outer, ...inside.map((r) => r - 6));
    if (p.outer < 20) p.outer = 112;
    p.inner = p.outer - 10;
  }
  sketch.parts.push(p);
  choosePart(sketch.parts.length - 1);
  draftTouched();
}
// In the middle, as near to it as nothing else is.
function freePlace([wide, high]) {
  const x = Math.round(MIDDLE - wide / 2), taken = sketch.parts.map((p, n) => p.kind === "ring" || isFixed(p) ? null : drafted?.rooms[n]).filter(Boolean);
  const free = (y) => taken.every(([left, top, right, bottom]) => right <= x || left >= x + wide || bottom + 4 <= y || top >= y + high + 4);
  for (let by = 0; by < 76; by += 4) for (const y of [MIDDLE - high / 2 + by, MIDDLE - high / 2 - by]) if (y + high < 200 && free(y)) return { x: Math.round(x), y: Math.round(y) };
  return { x: Math.round(x), y: Math.round(MIDDLE - high / 2) };
}

// The controls of the chosen item. They write to it directly.
let placeFields = null;
function drawPart() {
  const p = sketch.parts[chosenPart];
  placeFields = null;
  if (!p) return partFields.replaceChildren();
  const set = (change) => {
    staysMiddle = !("x" in change) && (staysMiddle || Math.abs(offMiddle()) < 2);
    Object.assign(p, change);
    draftTouched();
  };
  const measure = (name, id, [min, max, step = 1], take = (v) => ({ [id]: v })) => {
    const bar = slider(name, [min, max, step], (v) => { field.say(v); set(take(v)); }), field = setting(name, bar);
    field.show = (v) => { bar.show(v); field.say(v); };
    field.show(p[id]);
    return field;
  };
  const oneOf = (name, id, entries) => {
    const s = segments(name, entries, (v) => { s.show(v); set({ [id]: v }); });
    s.show(p[id]);
    return setting(name, s);
  };
  const colour = (name, without) => {
    const show = (hex) => { p.colour = hex && fromHex(hex); draftTouched(); };
    const c = colourField(name, { without, moved: show, done: show });
    c.show(p.colour && toHex(p.colour));
    c.classList.toggle("heat", !!without);
    return setting(name, c);
  };
  const values = valuesOf[p.kind], heat = "Green to red";
  const shows = values && setting("Shows", pickOne("Shows", values.map(([id, name]) => option(id, name)), p.value, (v) => { set({ value: v }); drawPart(); }));
  const wide = (most, step) => measure("Width", "wide", [step ?? 2, most, step]), high = (most) => measure("Height", "high", [1, most]);
  const kinds = {
    number: () => [shows, colour("Colour", heat), oneOf("Size", "size", [["small", "Small"], ["medium", "Medium"], ["large", "Large"]]),
      ...["hour", "minute", "timer-seconds"].includes(p.value) ? [] : [oneOf("Stands", "stands", [["left", "Left"], ["middle", "Middle"], ["right", "Right"]])]],
    label: () => [setting("Text", field("text", p.text, (v) => set({ text: v }), { maxLength: DATA.dashes.text, ariaLabel: "Text" })), colour("Colour"),
      oneOf("Size", "large", [[false, "Small"], [true, "Large"]])],
    bar: () => [shows, colour("Colour", heat), wide(236), high(60)],
    graph: () => [shows, colour("Colour"), wide((DATA.dashes.steps - 1) * 4, 4), high(120)],
    ring: () => [shows, colour("Colour", heat), measure("Size", "outer", [8, OUTERMOST], (outer) => ({ outer, inner: Math.max(1, outer - (p.outer - p.inner)) })),
      measure("Thickness", "thick", [2, 60], (v) => ({ inner: Math.max(1, p.outer - v) }))],
    block: () => [colour("Colour"), setting("Only while the timer runs", toggle((on) => set({ timer: on }), { checked: p.timer, ariaLabel: "Only while the timer runs" })), wide(236), high(200)],
    claude: () => [make("p", { className: "muted", textContent: "Shows only while Claude waits: amber for a question, green when it has finished." })],
    film: () => [make("p", { className: "muted", textContent: "Turns with the sound, always in this place. Which figure it is you choose on the Dial tab, for all dashes." })],
  };
  const fields = kinds[p.kind]();
  if (p.kind === "ring") fields.at(-1).show(p.outer - p.inner);
  if (isFixed(p)) return refill(partFields, ...fields);
  placeFields = { x: measure("Across", "x", [0, SCREEN]), y: measure("Down", "y", [0, DEEPEST]) };
  refill(partFields, ...fields, placeFields.x, placeFields.y);
}

// ---- The dial: click to choose, drag or use the arrow keys to move ----

const redrawDraft = Frames.add({
  every: 1000, shown: () => draftDial.isConnected && !!sketch, moves: () => false,
  draw: () => drawDial(draftDial, DRAFT, drafted?.board, (pen) => {
    const room = drafted?.rooms[chosenPart];
    if (!room || document.activeElement?.closest("#mixer")) return;
    const [left, top, right, bottom] = room.map((v) => (v - MIDDLE) / MIDDLE), edge = 3 / MIDDLE;
    const [wide, high] = [right - left + 2 * edge, bottom - top + 2 * edge];
    pen.strokeStyle = "#fff";
    pen.lineWidth = 1.5 / (DRAFT / 2);
    pen.setLineDash([4 / (DRAFT / 2), 4 / (DRAFT / 2)]);
    pen.beginPath();
    // Round a ring that fills the glass the line has to stay inside its edge.
    if (sketch.parts[chosenPart].kind === "ring") pen.arc((left + right) / 2, (top + bottom) / 2, Math.min(wide / 2, 0.99), 0, 7);
    else pen.rect(left - edge, top - edge, wide, high);
    pen.stroke();
    pen.setLineDash([]);
  }),
});
function placeOnDial(e) {
  const r = draftDial.getBoundingClientRect();
  return [(e.clientX - r.left) / r.width * SCREEN, (e.clientY - r.top) / r.height * SCREEN];
}
function partAt(x, y) {
  const hit = (p, n) => {
    if (p.kind === "ring") return Math.abs(Math.hypot(x - p.x, y - p.y) - (p.outer + p.inner) / 2) <= (p.outer - p.inner) / 2 + 3;
    const [left, top, right, bottom] = drafted?.rooms[n] ?? [0, 0, 0, 0];
    return x >= left - 4 && x <= right + 4 && y >= top - 4 && y <= bottom + 4;
  };
  // The chosen one first, so that it can be dragged from under another. A figure covers nearly all, so it is last.
  const all = [chosenPart, ...sketch.parts.keys()].filter((n) => sketch.parts[n]), under = (n) => isFixed(sketch.parts[n]);
  return [...all.filter((n) => !under(n)), ...all.filter(under)].find((n) => hit(sketch.parts[n], n)) ?? -1;
}
function movePart(x, y) {
  const p = sketch.parts[chosenPart];
  if (isFixed(p)) return;
  staysMiddle = false;
  Object.assign(p, { x: within(x, 0, SCREEN), y: within(y, 0, DEEPEST) });
  placeFields?.x.show(p.x);
  placeFields?.y.show(p.y);
  draftTouched();
}
let dragged = null;
draftDial.addEventListener("pointerdown", (e) => {
  const [x, y] = placeOnDial(e), n = partAt(x, y);
  if (n < 0 || e.button) return;
  if (n !== chosenPart) choosePart(n);
  const p = sketch.parts[n], [left, , right] = drafted.rooms[n];
  // From the item's own place to the middle of its room, to help it to the middle of the dial.
  dragged = { x: x - p.x, y: y - p.y, middle: (left + right) / 2 - p.x, moved: false, from: [x, y] };
  try { draftDial.setPointerCapture(e.pointerId); } catch { /* a made-up pointer in the check */ }
});
draftDial.addEventListener("pointermove", (e) => {
  if (!dragged || !sketch) return;
  const [x, y] = placeOnDial(e);
  if (!dragged.moved && Math.hypot(x - dragged.from[0], y - dragged.from[1]) < 2) return;
  dragged.moved = true;
  const to = x - dragged.x, middle = MIDDLE - dragged.middle;
  movePart(Math.abs(to - middle) < 3 ? middle : to, y - dragged.y);
});
for (const type of ["pointerup", "pointercancel"]) draftDial.addEventListener(type, () => { dragged = null; });
draftDial.addEventListener("keydown", (e) => {
  const step = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[e.key], p = sketch.parts[chosenPart];
  if (!step || !p) return;
  e.preventDefault();
  movePart(p.x + step[0] * (e.shiftKey ? 10 : 1), p.y + step[1] * (e.shiftKey ? 10 : 1));
});

// The program answers a save with a new state. A refused one leaves the work here as it is.
panels.push(() => {
  if (!keeping || !sketch) return;
  const sorted = (parts) => JSON.stringify(parts.map((p) => Object.entries(p).sort()));
  const kept = looks().find((l) => l.own && l.name === keeping.name);
  if (kept && sorted(kept.parts) === sorted(keeping.parts)) {
    draftDirty = false;
    chosenDash = keeping.name;
    draftEditor.closest("dialog")?.leave();
    chooseDash(chosenDash);
  }
  keeping = null;
});
