// Things a key can do on the PC, as blocks in a row: what each kind is called, what a block says, and
// the controls to change it.
"use strict";

const taskName = (id) => DATA.tasks.find((t) => t[0] === id)?.[1];
const obsName = (id) => DATA.obs.find((o) => o[0] === id);

// `touched` hears of every change, and `again` of one that needs the controls drawn anew.
const field = (type, value, set, props) => make("input", { type, value, className: "text", ...props,
  oninput: (e) => set(type === "number" ? +e.target.value : e.target.value) });
const number = (value, set, min, max, unit) => [field("number", value, set, { min, max, ariaLabel: unit }), make("span", { className: "muted", textContent: unit })];
function pickOne(name, options, value, set) {
  const s = select(name, options, set);
  s.value = value;
  return s;
}

const ACTS = {
  open: { name: "Open a program, file or web page", fresh: "", say: (v) => ["Open", fileName(v) || "..."], ready: (v) => v.trim(),
    edit: (act, touched, again) => {
      const ask = (what) => () => { waiting = (path) => { act.open = path; touched(); again(); }; send(what); };
      return [field("text", act.open, (v) => { act.open = v; touched(); }, { placeholder: "Path or web address", ariaLabel: "What to open" }),
        button("File...", ask("choose-file")), button("Folder...", ask("choose-folder"))];
    } },
  type: { name: "Type text", fresh: "", say: (v) => ["Type", v.trim().slice(0, 24) || "..."], ready: (v) => v.trim(),
    edit: (act, touched) => [make("textarea", { value: act.type, rows: 2, maxLength: 2000, className: "text", ariaLabel: "Text to type",
      oninput: (e) => { act.type = e.target.value; touched(); } })] },
  press: { name: "Press keys", fresh: { code: "KeyC", modifiers: 1 }, say: (v) => ["Press", shortcutName(v)], ready: () => true,
    edit: (act, touched, again) => shortcutControls(act.press, touched, again) },
  profile: { name: "Switch profile", fresh: 1, say: (v) => ["Switch to", state.profiles[v - 1]?.name ?? "Profile " + v], ready: () => true,
    edit: (act, touched) => [pickOne("Profile", state.profiles.map((p, n) => option(n + 1, p.name)), act.profile, (v) => { act.profile = +v; touched(); })] },
  timer: { name: "Start or stop a timer", fresh: 5, say: (v) => ["Timer", v + " minutes"], ready: (v) => v >= 1 && v <= 600,
    edit: (act, touched) => number(act.timer, (v) => { act.timer = v; touched(); }, 1, 600, "minutes") },
  wait: { name: "Wait", fresh: 500, say: (v) => ["Wait", v + " ms"], ready: (v) => v >= 0 && v <= 60000,
    edit: (act, touched) => number(act.wait, (v) => { act.wait = v; touched(); }, 0, 60000, "ms") },
};
const MOST_ACTS = 20;

const actKind = (act) => act.do ? "do:" + act.do : act.obs ? "obs:" + act.obs.request : Object.keys(act)[0];
function newAct(kind) {
  const [what, id] = kind.split(":");
  if (what === "do") return { do: id };
  if (what === "obs") return { obs: { request: id, name: "" } };
  return { [what]: structuredClone(ACTS[what].fresh) };
}
// Two short parts, such as "Open" and "Notepad".
function actWords(act) {
  if (act.do) return ["Do", taskName(act.do)];
  if (act.obs) return ["OBS", [obsName(act.obs.request)[1], act.obs.name].filter(Boolean).join(": ")];
  const [kind] = Object.keys(act);
  return ACTS[kind].say(act[kind]);
}
function actReady(act) {
  if (act.do) return true;
  if (act.obs) return !obsName(act.obs.request)[2] || !!act.obs.name.trim();
  const [kind] = Object.keys(act);
  return !!ACTS[kind].ready(act[kind]);
}

// The answer of the program's own file window, for whichever act asked last.
let waiting = null;
function useChosen(path) {
  waiting?.(path);
  waiting = null;
}

// The controls for one act in `list`. They write to it directly.
function actEditor(list, n, touched, again, removed) {
  const act = list[n];
  const kinds = pickOne("What this step does", [group("With details", Object.entries(ACTS).map(([id, a]) => option(id, a.name))),
    group("Windows and Cairn", DATA.tasks.map(([id, name]) => option("do:" + id, name))),
    group("OBS Studio", DATA.obs.map(([id, name]) => option("obs:" + id, name)))],
  actKind(act), (v) => { list[n] = newAct(v); touched(); again(); });
  const details = act.do ? [] : act.obs
    ? obsName(act.obs.request)[2] ? [field("text", act.obs.name, (v) => { act.obs.name = v; touched(); }, { placeholder: "Its name in OBS", ariaLabel: "Name in OBS" })] : []
    : ACTS[Object.keys(act)[0]].edit(act, touched, again);
  return make("div", { className: "edit line" }, kinds, ...details, button("Remove", () => { list.splice(n, 1); removed(); }));
}

function shortcutControls(s, touched, again) {
  const held = several("Held with it", MODIFIERS, (now) => {
    s.modifiers = MODIFIERS.reduce((sum, [bit]) => sum | (now[bit] ? bit : 0), 0);
    touched();
  });
  held.show(Object.fromEntries(MODIFIERS.map(([bit]) => [bit, s.modifiers & bit])));
  return [held, pickOne("Key", keyOptions(), s.code, (v) => { s.code = v; touched(); }),
    catcher((code, modifiers) => { Object.assign(s, { code, modifiers }); touched(); again(); })];
}
// A button that takes the next key that is not a modifier, with the modifiers that are down.
function catcher(then) {
  const name = "Press it", b = button(name, () => {
    const stop = () => {
      removeEventListener("keydown", listen, true);
      removeEventListener("pointerdown", stop, true);
      b.textContent = name;
    };
    const listen = (e) => {
      e.preventDefault();
      e.stopPropagation();
      if (/^(Control|Shift|Alt|Meta)/.test(e.code) || !KEY.has(e.code)) return;
      stop();
      // AltGr arrives as Ctrl and Alt together, which is also how programs see it.
      then(e.code, (e.ctrlKey ? 1 : 0) | (e.shiftKey ? 2 : 0) | (e.altKey ? 4 : 0) | (e.metaKey ? 8 : 0));
    };
    b.textContent = "Press the keys now";
    addEventListener("keydown", listen, true);
    addEventListener("pointerdown", stop, true);
  });
  return b;
}
