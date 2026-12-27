// The macro sheet: recording, changing and keeping macros. Recording listens to this window only, so
// nothing typed anywhere else is ever picked up.
"use strict";

const LONGEST = 999, LONGEST_PAUSE = 60000;
const BY_ID = new Map(DATA.keys.map((k) => [k.id, k.code]));
const BUTTONS = { 0: 1, 2: 2, 1: 3 }; // the browser's numbers for the mouse buttons to the keyboard's
const BUTTON_NAMES = { 1: "Left button", 2: "Right button", 3: "Middle button" };
const RELEASE = 1, PRESS = 2, WHEEL = 3, UP = 48, DOWN = 49;

let macro = null; // { old, name, playback, steps } while one is open
let macroDirty = false, saving = null, recording = null;
let macroForKey = false; // whether the next one that is saved goes on the chosen key

function stepName(s) {
  if (s.action === WHEEL) return s.key === UP ? "Scroll up" : "Scroll down";
  const what = s.page === 1 ? BUTTON_NAMES[s.key] || "Mouse button " + s.key : BY_ID.has(s.key) ? keyName(BY_ID.get(s.key)) : "Key number " + s.key;
  return `${what} ${s.action === PRESS ? "down" : "up"}`;
}
// Keys that go down and never come up would stay stuck.
function stuck(steps) {
  const down = new Map();
  for (const s of steps) if (s.action === PRESS) down.set(`${s.page} ${s.key}`, s); else down.delete(`${s.page} ${s.key}`);
  return [...down.values()];
}

// ---- The sheet ----

const macroList = radioGroup("Macro", { className: "choices" });
const macroName = make("input", { type: "text", className: "text", maxLength: 60, ariaLabel: "Name", oninput: (e) => { macro.name = e.target.value; macroTouched(); } });
const playback = segments("When pressed", [["once", "Once"], ["whileheld", "While held"], ["loop", "Until pressed again"]], (v) => { macro.playback = v; playback.show(v); macroTouched(); });
const recordButton = button("Record", () => recording ? stopRecording() : startRecording(), { id: "record" });
const withMouse = toggle(() => drawMacro(), { id: "mouse" });
const pad = make("div", { id: "pad", textContent: "Click or scroll here to record the mouse. Type anywhere in this window." });
const pause = make("input", { type: "number", className: "text", min: 0, max: LONGEST_PAUSE, value: 20, ariaLabel: "Pause in ms" });
const allPauses = (ms) => { for (const s of macro.steps) s.delay_ms = ms; macroTouched(); drawMacro(); };
const steps = make("ol", { id: "steps" });
const macroNote = make("p", { className: "muted" });
macroNote.setAttribute("role", "status");
const saveMacro = button("Save macro", () => {
  const { old, name, playback, steps } = macro;
  saving = name.trim();
  send("save-macro", { old, content: { name: saving, playback, steps } });
}, { id: "macro-save" });
const exportMacro = button("Export...", () => send("export-macro", { name: macro.old }));
const deleteMacro = button("Delete...", () => send("delete-macro", { name: macro.old }));
const clearSteps = button("Clear", () => { macro.steps = []; if (recording) recording.since = 0; macroTouched(); drawMacro(); });
const pauses = make("div", { className: "line" }, make("span", { textContent: "Pauses" }), pause, make("span", { className: "muted", textContent: "ms" }),
  button("Set all", () => allPauses(within(pause.value, 0, LONGEST_PAUSE))), button("None", () => allPauses(0), { ariaLabel: "No pauses" }));
const macroEditor = make("div", { id: "macro-editor" },
  make("div", { className: "settings" }, setting("Name", macroName), setting("When pressed", playback)),
  make("div", { className: "line" }, recordButton, clearSteps, make("label", { className: "line" }, withMouse, "Mouse as well"), gap(), pauses),
  pad, macroNote, steps);

function openMacros(fresh = false) {
  macroForKey = fresh;
  sheet("Macros", { className: "wide", leave: mayLeave, closed: () => editMacro(null) },
    make("p", { className: "muted", textContent: "Kept as plain text, so do not record passwords." }),
    macroList, macroEditor,
    foot(deleteMacro, exportMacro, button("Import...", () => send("import")), gap(), button("Close", (e) => e.target.closest("dialog").leave()), saveMacro));
  drawMacro();
  const first = key.job.kind === "macro" && key.job.value || state.macros[0]?.name;
  if (fresh || !first) newMacro(); else send("open-macro", { name: first });
}
function editMacro(m, old) {
  stopRecording();
  macro = m && { old, name: m.name, playback: m.playback, steps: m.steps };
  macroDirty = !!m && !old;
  drawMacro();
}
function macroTouched() {
  macroDirty = true;
  drawMacroSave();
}
function drawMacro() {
  macroEditor.hidden = !macro;
  if (state) drawMacroList();
  drawMacroSave();
  if (!macro) return;
  if (document.activeElement !== macroName) macroName.value = macro.name;
  playback.show(macro.playback);
  pad.hidden = !(recording && withMouse.checked);
  refill(steps, ...macro.steps.map((s, n) => {
    const wait = make("input", { type: "number", className: "text", min: 0, max: LONGEST_PAUSE, value: s.delay_ms, ariaLabel: `Pause after step ${n + 1}, ${stepName(s)}, in ms`,
      onchange: () => { s.delay_ms = within(wait.value, 0, LONGEST_PAUSE); wait.value = s.delay_ms; macroTouched(); } });
    const drop = button("\u00d7", () => { macro.steps.splice(n, 1); macroTouched(); drawMacro(); }, { className: "drop", ariaLabel: `Remove step ${n + 1}, ${stepName(s)}` });
    return make("li", {}, make("span", { textContent: stepName(s) }), wait, drop);
  }));
}
function drawMacroSave() {
  const name = macro?.name.trim(), count = macro?.steps.length ?? 0;
  saveMacro.disabled = !macroDirty || !!recording || !name || !count;
  exportMacro.hidden = deleteMacro.hidden = !macro?.old;
  exportMacro.disabled = macroDirty;
  // One filled button at a time: recording comes first, then saving.
  recordButton.textContent = recording ? "Stop" : "Record";
  recordButton.className = recording || !count ? "act main" : "act";
  saveMacro.className = recording || !count ? "act" : "act main";
  clearSteps.hidden = pauses.hidden = !count;
  if (!macro) return;
  const held = stuck(macro.steps);
  macroNote.textContent = recording ? `Recording: ${count} steps. Windows keeps some for itself, such as Alt + Tab and the Windows key.`
    : held.length ? `${stepName(held[0])}, but never up. The key would stay down.`
      : count ? `${count} steps. The number is the pause after each one, in ms.` : "Press Record, type, then press Stop.";
}
const mayLeave = async () => {
  stopRecording();
  return !macro || !macroDirty || !macro.steps.length || ask(`Leave ${macro.name} without saving it?`, "Leave it");
};
async function newMacro() {
  if (!await mayLeave()) return;
  const taken = new Set(state.macros.map((m) => m.name));
  let n = 1;
  while (taken.has("Macro " + n)) n++;
  editMacro({ name: "Macro " + n, playback: "once", steps: [] }, null);
  macroName.value = macro.name;
  macroName.select();
}
function drawMacroList() {
  const open = async (name) => { if (await mayLeave()) send("open-macro", { name }); };
  refill(macroList, ...state.macros.map((m) => choice(m.name, m.name, open)), button("New macro", newMacro, { id: "macro-new", className: "choice add" }));
  macroList.show(macro?.old ?? "");
}

// ---- Recording ----

function record(step) {
  const now = performance.now();
  const last = macro.steps.at(-1);
  if (last && recording.since) last.delay_ms = Math.min(LONGEST_PAUSE, Math.round(now - recording.since));
  recording.since = now;
  macro.steps.push({ ...step, delay_ms: 0 });
  macroDirty = true;
  if (macro.steps.length >= LONGEST) stopRecording();
  else recordLater();
}
// Fast typing would draw a long list again for every key, so it is drawn at most once a frame.
let drawing = false;
function recordLater() {
  if (drawing) return;
  drawing = true;
  requestAnimationFrame(() => {
    drawing = false;
    drawMacro();
    steps.lastElementChild?.scrollIntoView({ block: "nearest" });
  });
}
function onKey(e) {
  e.preventDefault();
  e.stopPropagation();
  if (e.repeat || !KEY.has(e.code)) return;
  const id = KEY.get(e.code).id, down = e.type === "keydown";
  // The release of a key that was down before recording began says nothing.
  if (!down && !recording.down.delete(id)) {
    // Windows reports Print Screen only when it comes up.
    if (e.code !== "PrintScreen") return;
    record({ key: id, page: 0, action: PRESS });
  }
  if (down) recording?.down.add(id);
  if (recording) record({ key: id, page: 0, action: down ? PRESS : RELEASE });
}
function onPad(e) {
  if (!recording) return;
  e.preventDefault();
  if (e.type === "wheel") record({ key: e.deltaY < 0 ? UP : DOWN, page: 1, action: WHEEL });
  else if (e.button in BUTTONS) record({ key: BUTTONS[e.button], page: 1, action: e.type === "pointerdown" ? PRESS : RELEASE });
}
function startRecording() {
  if (!macro) return;
  recording = { down: new Set(), since: 0 };
  document.activeElement?.blur();
  addEventListener("keydown", onKey, true);
  addEventListener("keyup", onKey, true);
  drawMacro();
}
function stopRecording() {
  if (!recording) return;
  // Let go of whatever is still down, so that nothing stays stuck.
  for (const s of stuck(macro.steps).slice(0, LONGEST - macro.steps.length)) macro.steps.push({ ...s, action: RELEASE, delay_ms: 0 });
  recording = null;
  removeEventListener("keydown", onKey, true);
  removeEventListener("keyup", onKey, true);
  drawMacro();
}
addEventListener("blur", stopRecording);
for (const type of ["pointerdown", "pointerup", "wheel"]) pad.addEventListener(type, onPad, { passive: false });
pad.addEventListener("contextmenu", (e) => e.preventDefault());

panels.push((s) => {
  const has = (name) => s.macros.some((m) => m.name === name);
  if (macro && saving !== null) {
    // The program answers a save with a new state. A refused one leaves the work here as it is.
    const kept = s.macros.find((m) => m.name === saving);
    if (kept && kept.length === macro.steps.length && !(macro.old !== saving && has(macro.old))) {
      Object.assign(macro, { old: saving, name: saving });
      macroDirty = false;
      if (macroForKey) {
        key.job = { kind: "macro", value: saving };
        touchJob();
        macroForKey = false;
      }
      drawJob();
    }
    saving = null;
  }
  // Gone, because it was deleted or the settings were replaced.
  if (macro?.old && !has(macro.old)) return editMacro(null);
  drawMacroList();
  if (macro && !recording) drawMacroSave();
});
