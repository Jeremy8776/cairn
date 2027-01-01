// The dashes: the row on the Dial tab, and the sheet with all of them, where you choose which ones are on
// the dial and in which order. Changing one is in draft.js. The program has the last word on what fits.
"use strict";

const { pages: MOST_ON, own: MOST_OWN } = DATA.dashes;
const looks = () => state?.dashes.looks ?? [];
const lookOf = (name) => looks().find((l) => l.name === name);

// ---- The row on the tab ----

let stageDash = null; // the one that is drawn large on the stage
const dashPick = make("div", { className: "line" });
const dashRows = make("div", { className: "rows wide", id: "dashes" },
  row("Dashes", "Press the dial for the next one, twice for the first. Turn it for the volume", dashPick, button("Change...", () => openDashes(), { id: "dashes-change" })));
// The figure that spins: which one it is, or that the dial does not have them yet.
const hasFilm = (l) => l.parts.some((p) => p.kind === "film");
const shapePick = segments("Figure", DATA.dashes.film.shapes.map(({ name }) => [name, name]), (shape) => { shapePick.show(shape); sendDashes({ shape }); });
const shapeRow = row("Spinner", "The figure that turns with the sound", shapePick);
const sendShapes = button("Send the figures...", async () => {
  if (await ask("Send the figures to the dial? They take the place of its own picture. It takes a few minutes, and the keyboard has to stay plugged in.", "Send them")) send("shapes");
}, { id: "shapes-send" });
const shapesRow = row("Spinner", "A dash with a figure made of letters that turns with the sound. The dial needs the figures first", sendShapes);
dashRows.append(shapeRow, shapesRow);
function showStageDash(name) {
  stageDash = name;
  dashPick.firstChild?.show(name);
  Face.set({ dash: lookOf(name)?.board });
}

// ---- The sheet ----

let chosenDash = null;
const THUMB = 108;
// All of them, those on the dial first. Moving from one to the next chooses it, as nothing is sent for that.
const gallery = (name) => {
  const host = radioGroup(name, { className: "gallery" });
  host.addEventListener("keydown", (e) => { if (e.key.startsWith("Arrow")) document.activeElement.click(); });
  return host;
};
const onDial = gallery("On the dial"), offDial = gallery("Not on the dial");
const dashRoom = make("p", { className: "muted", id: "dash-room" }), dashWhy = make("p", { className: "muted", id: "dash-why" });
dashWhy.setAttribute("role", "status");
const dashAct = (text, act) => button(text, () => act(lookOf(chosenDash)));
const [earlier, later] = [["Earlier", -1], ["Later", 1]].map(([text, by]) => dashAct(text, (l) => {
  const shown = onNow(), at = shown.indexOf(l.name);
  shown.splice(at, 1);
  shown.splice(at + by, 0, l.name);
  sendDashes({ shown });
}));
// The first one is home: the dial goes to it by itself, and two presses bring it back.
const makeFirst = dashAct("Make first", (l) => sendDashes({ shown: [l.name, ...onNow().filter((n) => n !== l.name)] }));
const putOn = dashAct("Put on the dial", (l) => sendDashes({ shown: [...onNow(), l.name] }));
const takeOff = dashAct("Take off the dial", (l) => sendDashes({ shown: onNow().filter((n) => n !== l.name) }));
const changeDash = dashAct("Change...", (l) => openDraft(l, l.name));
const copyDash = dashAct("Copy...", (l) => openDraft({ ...l, name: freeName(l.name) }));
const deleteDash = dashAct("Delete...", async (l) => {
  if (!await ask(`Delete the dash ${l.name}?`, "Delete it")) return;
  const shown = onNow().filter((n) => n !== l.name);
  sendDashes({ own: ownNow().filter((o) => o.name !== l.name), shown: shown.length ? shown : OURS() });
});
const newDash = button("New dash...", () => openDraft({ name: freeName("Dash"), parts: [] }), { id: "dash-new" });
const backToOurs = button("Back to Cairn's own", () => sendDashes({ shown: OURS() }));

const onNow = () => looks().filter((l) => l.on).map((l) => l.name);
const ownNow = () => looks().filter((l) => l.own).map(({ name, parts }) => ({ name, parts }));
const OURS = () => state.dashes.first;
const sendDashes = (change) => send("dashes", { dashes: { own: ownNow(), shown: onNow(), shape: state.dashes.shape, ...change } });
function freeName(wanted) {
  const taken = new Set(looks().map((l) => l.name.toLowerCase())), short = wanted.replace(/ \d+$/, "").slice(0, DATA.dashes.name - 3);
  let n = wanted === "Dash" ? 1 : 2;
  while (taken.has(`${short} ${n}`.toLowerCase())) n++;
  return `${short} ${n}`;
}

const dashSheet = [
  make("div", { className: "between" }, make("h2", { textContent: "On the dial" }), dashRoom), onDial,
  make("h2", { textContent: "Not on the dial" }), offDial,
  make("div", { className: "line", id: "dash-acts" }, putOn, takeOff, makeFirst, earlier, later, changeDash, copyDash, deleteDash), dashWhy,
];
function openDashes() {
  chosenDash = stageDash;
  sheet("Dashes", { className: "wide" }, ...dashSheet, foot(newDash, backToOurs, gap(), button("Done", (e) => e.target.closest("dialog").leave(), { className: "act main" })));
  drawGallery();
}
function chooseDash(name) {
  chosenDash = name;
  onDial.show(name);
  offDial.show(name);
  drawDashActs();
}

// A small dial. The large one is face.js.
function drawDial(canvas, across, look, then = () => {}) {
  const pen = canvas.getContext("2d"), side = Math.round(across * (devicePixelRatio || 1)), r = side / 2;
  if (canvas.width !== side) canvas.width = canvas.height = side;
  pen.setTransform(r, 0, 0, r, r, r);
  pen.fillStyle = "#000";
  pen.beginPath();
  pen.arc(0, 0, 1, 0, 7);
  pen.fill();
  Dashes.draw(pen, look, figures.dash, 1, true);
  then(pen);
}
const drawThumbs = Frames.add({
  every: 1000, shown: () => onDial.isConnected, moves: () => false,
  draw: () => { for (const b of [...radios(onDial), ...radios(offDial)]) drawDial(b.firstChild, THUMB, lookOf(b.dataset.value)?.board); },
});
function drawGallery() {
  if (lifted?.moving) return; // it is drawn when the small dial is let go, see arrange.js
  const fill = (host, on) => refill(host, ...looks().filter((l) => l.on === on).map((l) => {
    const b = radio(make("button", { type: "button", onclick: () => chooseDash(l.name) }, make("canvas", { ariaHidden: true }), make("span", { textContent: l.name })));
    b.dataset.value = l.name;
    return b;
  }));
  fill(onDial, true);
  fill(offDial, false);
  dashSheet[2].hidden = offDial.hidden = !offDial.children.length;
  const { room, free } = state.dashes;
  dashRoom.textContent = `Drag them into order. ${onNow().length} of ${MOST_ON}, with ${free} of ${room} bytes free`;
  backToOurs.hidden = same(onNow(), OURS());
  newDash.disabled = ownNow().length >= MOST_OWN;
  if (!lookOf(chosenDash)) chosenDash = looks()[0].name;
  chooseDash(chosenDash);
  drawThumbs();
}
function drawDashActs() {
  const l = lookOf(chosenDash), shown = onNow(), at = shown.indexOf(l.name);
  for (const b of [makeFirst, earlier, later, takeOff]) b.hidden = !l.on;
  [putOn.hidden, putOn.disabled] = [l.on, !!l.why];
  [makeFirst.disabled, earlier.disabled, later.disabled, takeOff.disabled] = [at === 0, at === 0, at === shown.length - 1, shown.length === 1];
  copyDash.disabled = newDash.disabled;
  changeDash.hidden = deleteDash.hidden = !l.own;
  dashWhy.textContent = l.why ? l.why + " Take one off first." : l.own ? "" : "This one comes with Cairn. Copy it to change it.";
}

// Everything that shows figures, once they are there.
function drawDashes() {
  drawThumbs();
  redrawDraft();
}
panels.push((s) => {
  const names = onNow();
  if (!same(names, radios(dashPick).map((b) => b.dataset.value))) {
    refill(dashPick, segments("Dashes", names.map((name) => [name, name]), showStageDash));
    for (const b of radios(dashPick)) b.dataset.tip = b.dataset.value;
  }
  showStageDash(names.includes(stageDash) ? stageDash : names[0]);
  dashRows.hidden = !s.dial.dashes;
  shapeRow.hidden = !looks().some((l) => l.on && hasFilm(l));
  shapesRow.hidden = s.shapes !== false;
  sendShapes.disabled = s.status.kind !== "connected" || s.status.progress !== null;
  shapePick.show(s.dashes.shape);
  if (onDial.isConnected) drawGallery();
});
