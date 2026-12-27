// The Keys tab: the chosen key is the title, what it does stands under it, and the drawing shows the
// new job of every changed key on its cap. Nothing is sent until "Save to the key", so a row of
// things to do can be put together first.
"use strict";

const KINDS = { normal: "Normal", function: "Function", key: "Another key", shortcut: "Shortcut", macro: "Macro", pc: "On the PC" };
const PLAYBACK = { once: "Plays once", whileheld: "Repeats while held", loop: "Repeats until pressed again" };
const EMPTY = { function: 195, key: "Enter", shortcut: { code: "KeyC", modifiers: 1 }, macro: "", pc: { tap: [], hold: [], on_release: false } };

// `step` is the act that is open for changing: which list it is in, and where.
const key = { code: "D1", profile: 0, job: { kind: "unknown" }, dirty: false, step: null };

function chooseKey(code) {
  if (code === "Fn") return;
  if (code !== key.code && state?.learning) send("learn", { key: null });
  Object.assign(key, { code, dirty: false, step: null });
  if (state) showKeys(state);
}
function openKey(code) {
  if (code === "Fn") return;
  if (!isOpen("jobs")) openTab("jobs");
  chooseKey(code);
}

// ---- Between the program's form of an action and the one edited here ----

function toJob(action) {
  if (typeof action === "string") return { kind: action };
  const [kind] = Object.keys(action);
  return { kind, value: structuredClone(action[kind]) };
}
const toAction = ({ kind, value }) => value === undefined ? kind : { [kind]: value };
const actionOf = (code) => state.keys[code] ?? (DISPLAY.includes(code) ? "unknown" : "normal");

const functionName = (n) => DATA.functions.find((f) => f[0] === n)?.[1] ?? "Something else";
function actionName({ kind, value }, code) {
  switch (kind) {
    case "function": return functionName(value);
    case "key": return keyName(value);
    case "shortcut": return shortcutName(value);
    case "macro": return value;
    case "pc": {
      const all = [...value.tap, ...value.hold];
      if (!all.length) return "Nothing yet";
      return actWords(all[0]).join(" ") + (all.length > 1 ? `, and ${all.length - 1} more` : "");
    }
    case "normal": return KEY.has(code) ? "Does what is printed on it." : "Does its own job.";
    default: return "As set in the keyboard.";
  }
}
// The same in the few letters that fit on a cap: one or two lines.
const SHORT = { 183: "Play", 180: "Next", 181: "Prev", 182: "Stop", 184: "Mute", 187: "Vol +", 188: "Vol -", 195: "Calc", 129: "Sleep",
  128: "Off", 210: "Prof", 212: "Prof +", 211: "Prof -", 257: "Left click", 258: "Right click", 259: "Mid click", 260: "Fwd", 261: "Back",
  304: "Scroll up", 305: "Scroll down", 0: "None" };
const SIGNS = { 1: "Ctrl", 2: "\u21e7", 4: "Alt", 8: "Win" };
const legend = (code) => KEY.get(code)?.legend || keyName(code);
function capLines({ kind, value }) {
  switch (kind) {
    case "function": return (SHORT[value] ?? functionName(value).replace("Profile ", "Prof ")).split(" ");
    case "key": return [legend(value)];
    case "shortcut": {
      const held = MODIFIERS.filter(([bit]) => value.modifiers & bit).map(([bit]) => SIGNS[bit]).join("");
      return held ? [held, legend(value.code)] : [legend(value.code)];
    }
    case "macro": return [value.length > 8 ? value.slice(0, 7) + "\u2026" : value];
    default: return ["PC"];
  }
}

// ---- The controls that stay ----

$("key").addEventListener("change", (e) => chooseKey(e.target.value));
const keyLists = [["Display keys", DISPLAY], ["Media dock", DATA.dockKeys.map((k) => k[0])], ["Keys", DATA.keys.map((k) => k.code).filter((c) => c !== "Fn")]];
const keyLines = new Map(); // what each key does, beside its name in the list
$("key").append(...keyLists.map(([name, codes]) => group(name, codes.map((code) => {
  const does = make("span");
  keyLines.set(code, does);
  return make("option", { value: code }, make("b", { textContent: keyName(code) }), does);
}))));

const kinds = segments("What it does", Object.entries(KINDS), (kind) => {
  const value = structuredClone(EMPTY[kind]);
  key.job = kind === "macro" ? { kind, value: state.macros[0]?.name ?? "" } : value === undefined ? { kind } : { kind, value };
  key.step = null;
  touchJob();
  drawJob();
});
$("job").before(kinds);

let side = "does";
const sidesOfKey = segments("Side", [["does", "What it does"], ["shows", "What it shows"]], (v) => { side = v; drawSide(); });
$("key-side").append(sidesOfKey, button("Put all keys back...", () => send("reset-keys"), { id: "reset-keys" }));
let draft = null; // a picture that is being made, for the drawing
const keyPicture = pictureEditor([72, 72], 2, (canvas, dirty) => {
  draft = dirty ? canvas : null;
  markBoard();
});
$("shows").append(keyPicture.body, foot(...keyPicture.actions));

function drawSide() {
  const screen = DISPLAY.indexOf(key.code), shows = side === "shows" && screen >= 0;
  sidesOfKey.hidden = screen < 0;
  sidesOfKey.show(shows ? "shows" : "does");
  $("does").hidden = shows;
  $("shows").hidden = !shows;
  if (screen >= 0) keyPicture.show(screen, state.pictures[screen], state.profile);
  markBoard();
}

const saveKey = button("Save to the key", () => {
  key.dirty = false;
  send("key", { key: key.code, action: toAction(key.job) });
}, { id: "job-save", className: "act main" });
const undoKey = button("Undo", () => { Object.assign(key, { dirty: false, step: null }); showKeys(state); }, { id: "job-undo" });
$("does").append(foot(saveKey, undoKey));

// ---- One part for each kind of job ----

const PARTS = {
  function: (value) => [...new Set(DATA.functions.map((f) => f[2]))].map((head) => {
    const list = choices(head, DATA.functions.filter((f) => f[2] === head).map(([n, name]) => [n, name]), (n) => { key.job.value = n; touchJob(); drawJob(); });
    list.show(value);
    return make("div", { className: "named" }, make("span", { className: "muted", textContent: head }), list);
  }),
  key: (value) => [make("div", { className: "line" }, make("span", { textContent: "Acts as" }),
    pickOne("Acts as", keyOptions(), value, (v) => { key.job.value = v; touchJob(); }),
    catcher((code) => { key.job.value = code; touchJob(); drawJob(); }))],
  shortcut: (value) => {
    const [, list] = DATA.presets.find((p) => p[0] === presets);
    const ready = choices(presets, list.map(([name, code, modifiers]) => [`${modifiers} ${code}`, name]), (v) => {
      const [modifiers, code] = v.split(" ");
      key.job.value = { code, modifiers: +modifiers };
      touchJob();
      drawJob();
    });
    radios(ready).forEach((b, n) => { b.dataset.tip = shortcutName({ code: list[n][1], modifiers: list[n][2] }); });
    ready.show(`${value.modifiers} ${value.code}`);
    const programs = segments("Ready-made for", DATA.presets.map(([p]) => [p, p]), (p) => { presets = p; drawJob(); });
    programs.show(presets);
    return [make("div", { className: "line" }, ...shortcutControls(value, touchJob, drawJob)), make("div", { className: "line" }, make("span", { className: "muted", textContent: "Ready-made for" }), programs), ready];
  },
  macro: (value) => {
    const list = choices("Macro", state.macros.map((m) => [m.name, m.name]), (v) => { key.job.value = v; touchJob(); drawJob(); });
    list.show(value);
    return [...(state.macros.length ? [list] : []), make("div", { className: "line" },
      button("Record a new macro", () => openMacros(true)), button("Change macros", () => openMacros(), { hidden: !state.macros.length }))];
  },
  pc: (value) => [...chain(value.hold.length ? "When tapped" : "When pressed", "tap", value.tap), ...chain("When held down", "hold", value.hold),
    row("Wait until the key comes up", "", toggle((on) => { value.on_release = on; touchJob(); }, { checked: value.on_release }))],
};
let presets = DATA.presets[0][0];

let blocks = []; // what each block on screen says, kept right while its act is typed in
function chain(title, name, list) {
  const at = key.step?.list === name ? key.step.n : -1;
  const steps = list.map((act, n) => {
    const kind = make("span"), what = make("b");
    const b = make("button", { type: "button", className: "step", onclick: () => { key.step = n === at ? null : { list: name, n }; drawJob(); } }, kind, what);
    b.setAttribute("aria-expanded", n === at);
    blocks.push(() => { [kind.textContent, what.textContent] = actWords(act); });
    return b;
  });
  const add = button("Add a step", () => {
    list.push(newAct("open"));
    key.step = { list: name, n: list.length - 1 };
    touchJob();
    drawJob();
    $("job").querySelector(".edit select").focus();
  }, { className: "step add", disabled: list.length >= MOST_ACTS });
  add.dataset.list = name;
  const row = make("div", { className: "chain", ariaLabel: title }, ...steps, add);
  row.setAttribute("role", "group");
  const removed = () => { key.step = null; touchJob(); drawJob(); };
  return [make("div", { className: "set" }, make("span", { textContent: title }), row), ...(list[at] ? [actEditor(list, at, touchJob, drawJob, removed)] : [])];
}

function drawJob() {
  const { kind, value } = key.job;
  blocks = [];
  kinds.show(kind);
  refill($("job"), ...(PARTS[kind]?.(value) ?? []));
  $("job").dataset.kind = kind;
  drawSave();
}
function complete() {
  const { kind, value } = key.job;
  if (kind === "macro") return state.macros.some((m) => m.name === value);
  if (kind === "pc") return value.tap.length + value.hold.length > 0 && [...value.tap, ...value.hold].every(actReady);
  return kind !== "unknown";
}
function drawSave() {
  for (const say of blocks) say();
  const { kind, value } = key.job;
  saveKey.disabled = !key.dirty || !complete();
  saveKey.hidden = !key.dirty;
  undoKey.hidden = !key.dirty;
  const macro = kind === "macro" && state.macros.find((m) => m.name === value);
  $("key-does").textContent = kind === "macro" && !value ? "There are no macros yet." : actionName(key.job, key.code)
    + (kind === "pc" ? ". Works while Cairn runs." : macro ? `. ${PLAYBACK[macro.playback]}, ${macro.length} steps.` : "");
  if (state) markBoard();
}
function touchJob() {
  key.dirty = true;
  drawSave();
}

// ---- Showing the state ----

function markBoard() {
  if (!state) return;
  const said = {};
  for (const [code, action] of Object.entries(state.keys)) if (!["normal", "unknown"].includes(action)) said[code] = capLines(toJob(action));
  if (key.dirty) {
    if (["normal", "unknown"].includes(key.job.kind)) delete said[key.code]; else said[key.code] = capLines(key.job);
  }
  Board.keys(isOpen("jobs") ? key.code : null, isOpen("jobs") ? said : null);
  Board.draft(DISPLAY.indexOf(key.code), isOpen("jobs") ? draft : null);
}
function showKeys(s) {
  if (key.profile !== s.profile) Object.assign(key, { profile: s.profile, dirty: false, step: null });
  $("key").value = key.code;
  for (const [code, does] of keyLines) {
    const job = toJob(actionOf(code));
    does.textContent = ["normal", "unknown"].includes(job.kind) ? "" : actionName(job, code);
  }
  if (!key.dirty) {
    const job = toJob(actionOf(key.code));
    if (!same(job, key.job)) key.step = null;
    key.job = job;
    drawJob();
  } else drawSave();
  showFinding(s);
  drawSide();
  $("reset-keys").hidden = !Object.values(s.keys).some((a) => a !== "normal");
}
// A key other than D1 to D4 has to be pressed once before Cairn can notice it.
const findKey = button("", () => send("learn", { key: state.learning === key.code ? null : key.code }));
$("find").append(findKey);
function showFinding(s) {
  const lost = !key.dirty && key.job.kind === "pc" && !DISPLAY.includes(key.code) && !s.found.includes(key.code);
  $("find").hidden = !lost;
  if (!lost) return;
  const now = s.learning === key.code;
  $("find-text").textContent = now ? `Press ${keyName(key.code)} once, so that Cairn learns to recognise it.` : `Cairn cannot recognise ${keyName(key.code)} yet, so it does nothing.`;
  findKey.textContent = now ? "Not now" : "Find it";
}
panels.push(showKeys);
opened.push(markBoard);
Board.listen((code, phase) => {
  if (isOpen("light") && painting()) { if (phase !== "down" || KEY.has(code)) return code === "dial" ? undefined : paintKey(code, phase); }
  if (phase !== "down") return;
  if (code === "dial") openTab("dial"); else openKey(code);
}, (code, place) => {
  const job = isOpen("jobs") && code && code !== "dial" && state ? toJob(actionOf(code)) : { kind: "normal" };
  showTip(["normal", "unknown"].includes(job.kind) ? "" : `${keyName(code)}: ${actionName(job, code)}`, place);
});
