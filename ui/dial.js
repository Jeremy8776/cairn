// The Dial tab: the dial large on the stage, the timer on its left, and its settings as rows. While the
// dashes are on, none of Mountain's own screens come up, so their settings show only without the dashes:
// the menus on the right, and the rows in `mountains`. Pointing at a menu shows it on the dial.
"use strict";

let dock = null, figures = {}, minutes = 25;

// ---- Timer ----

const PRESET_MINUTES = [5, 10, 25, 60], MOST_MINUTES = 600;
const minutesField = $("minutes");
const presetMinutes = segments("Minutes", PRESET_MINUTES.map((m) => [m, String(m)]), (m) => setMinutes(m));
const timerButton = button("Start timer", () => send("timer", { minutes: figures.timer ? null : minutes }), { id: "timer-go", className: "act main" });
$("timer").append(presetMinutes, timerButton);
const clockOf = (seconds) => `${String(Math.floor(seconds / 60)).padStart(2, "0")}:${String(seconds % 60).padStart(2, "0")}`;
function setMinutes(m) {
  minutes = within(m, 1, MOST_MINUTES);
  minutesField.value = minutes;
  minutesField.style.width = String(minutes).length + "ch";
  presetMinutes.show(minutes);
  drawTimer();
}
minutesField.addEventListener("input", () => { minutesField.style.width = Math.max(1, minutesField.value.length) + "ch"; });
minutesField.addEventListener("change", () => setMinutes(minutesField.value));
minutesField.addEventListener("keydown", (e) => { if (e.key === "Enter") { setMinutes(minutesField.value); timerButton.click(); } });
function drawTimer() {
  const left = figures.timer;
  $("planned").hidden = presetMinutes.hidden = !!left;
  $("left").hidden = !left;
  $("left").textContent = left ? clockOf(left) : "";
  timerButton.textContent = left ? "Stop" : "Start timer";
  Face.set({ count: clockOf(left || minutes * 60) });
}

// ---- Menus ----

const MENUS = [["clock", "Clock"], ["profile", "Profile"], ["lighting", "Lighting"], ["volume", "Volume"],
  ["brightness", "Brightness"], ["figures", "PC figures"], ["actions", "Key presses"], ["custom", "Your own"]];
const menus = several("Menus on the dial", MENUS, (now) => changeDock({ menus: now }), "menus");
$("menus").append(menus);
function previews(host, view) {
  for (const type of ["pointerenter", "focusin"]) host.addEventListener(type, () => Face.view(view()));
  for (const type of ["pointerleave", "focusout"]) host.addEventListener(type, () => Face.view());
  return host;
}
for (const b of menus.children) previews(b, () => b.dataset.value);

// ---- Rows ----

function changeDock(change) {
  if (!dock) return;
  dock = { ...dock, ...change };
  drawDock();
  send("dock", { dock });
}
let faceNow = { digital: false, twelve_hour: false };
const sendFace = (change) => { faceNow = { ...faceNow, ...change }; drawFaceRows(); send("face", { face: faceNow }); };
const faceKind = segments("Clock face", [["hands", "Hands"], ["digital", "Digital"]], (v) => sendFace({ digital: v === "digital" }));
const faceHours = segments("Hours", [["24", "24"], ["12", "12"]], (v) => sendFace({ twelve_hour: v === "12" }));
function drawFaceRows() {
  faceKind.show(faceNow.digital ? "digital" : "hands");
  faceHours.show(faceNow.twelve_hour ? "12" : "24");
  Face.set({ digital: faceNow.digital, twelve: faceNow.twelve_hour });
}

const WAITS = [5, 15, 30, 60, 120, 300, 600, 900, 1800];
const waitName = (s) => s < 60 || s % 60 ? `${s} seconds` : s === 60 ? "1 minute" : `${s / 60} minutes`;
function waitSelect(name, change) {
  const s = select(name, [], (v) => change(+v));
  s.show = (now) => {
    const all = [...new Set([...WAITS, now])].sort((a, b) => a - b);
    if (all.length !== s.options.length || !all.includes(+s.options[0]?.value)) s.replaceChildren(...all.map((v) => option(v, waitName(v))));
    s.value = now;
  };
  return s;
}
const saver = select("What the screensaver shows", DATA.savers.map(([n, name]) => option(n, name)), (v) => changeDock({ saver: +v }));
const saverWait = waitSelect("Screensaver after", (v) => changeDock({ saver_seconds: v }));
const saverOn = toggle((on) => changeDock({ saver_on: on }), { id: "saver-on", ariaLabel: "Screensaver" });
const offWait = waitSelect("Screen off after", (v) => changeDock({ off_seconds: v }));
const offOn = toggle((on) => changeDock({ off_on: on }), { id: "off-on", ariaLabel: "Screen off" });
const after = () => make("span", { className: "muted", textContent: "after" });
const saverDetails = make("div", { className: "line" }, saver, after(), saverWait), offDetails = make("div", { className: "line" }, after(), offWait);
const SAVER_VIEWS = { 0: "custom", 3: "timer", 4: "stopwatch", 7: "volume", 8: "brightness", 9: "cpu", 10: "gpu", 11: "disk", 12: "ram", 13: "network", 14: "actions" };

const dialColour = colourField("Colour of the dial", { moved: (v) => Face.set({ color: v }), done: (v) => changeDock({ color: fromHex(v) }) });
const dialPicture = pictureEditor([240, 204], 1);
// Work on a picture stays while its sheet is closed.
const openDialPicture = () => sheet("Your own picture", { className: "wide" }, dialPicture.body,
  foot(...dialPicture.actions, gap(), button("Close", (e) => e.target.closest("dialog").leave())));
const feeds = several("Kept up to date by Cairn", [["clock", "Clock"], ["volume", "Volume"], ["gauges", "PC figures"], ["dashes", "Dashes"]], (now) => send("dial", { dial: now }));
const dockProfiles = several("Profiles to go through", [1, 2, 3, 4, 5].map((n) => [n - 1, "Profile " + n]),
  (now) => changeDock({ profiles: Object.values(now) }));

const READINGS = [["cpu", "Processor", "%"], ["gpu", "Graphics", "%"], ["ram", "Memory", "%"], ["disk", "Disk", "%"],
  ["network", "Network", " MB/s"], ["volume", "Volume", "%"], ["actions", "Keys a minute", ""]];
const changePicture = button("Change...", openDialPicture, { id: "dial-picture" }), ownPicture = row("Your own", " ", changePicture);
const mountains = [row("Clock face", "", faceKind), row("Hours", "", faceHours),
  previews(row("Screensaver", "", saverDetails, saverOn), () => SAVER_VIEWS[dock?.saver] ?? "clock"),
  row("Colour", "Of the dial's menus", dialColour), previews(ownPicture, () => "custom")];
const instead = row("Mountain's own screens", "Its menus, clock and screensaver come up only while Dashes is off or Cairn is closed. Switch Dashes off to change them.");
const needsKeyboard = make("fieldset", { className: "needs rows wide" }, ...mountains, row("Screen off", "", offDetails, offOn),
  Object.assign(row("Profiles to go through", "With the profile keys", dockProfiles), { id: "dock-profiles" }));
const kept = row("Kept up to date by Cairn", " ", feeds);
$("dial").append(dashRows, needsKeyboard, make("div", { className: "rows" }, kept, instead));

function drawDock() {
  if (!dock) return;
  menus.show(dock.menus);
  dockProfiles.show(dock.profiles);
  dialColour.show(toHex(dock.color));
  [saverOn.checked, offOn.checked] = [dock.saver_on, dock.off_on];
  [saverDetails.hidden, offDetails.hidden] = [!dock.saver_on, !dock.off_on];
  saver.value = dock.saver === 1 ? 2 : dock.saver; // a digital clock is still the clock
  saverWait.show(dock.saver_seconds);
  offWait.show(dock.off_seconds);
  Face.set({ color: toHex(dock.color) });
}
function showFigures(f) {
  figures = f;
  kept.note.textContent = READINGS.filter(([id]) => typeof f[id] === "number").map(([id, name, unit]) => `${name}\u00a0${f[id]}${unit}`).join("   ");
  Face.set({ figures: f });
  drawTimer();
  drawDashes();
}

Face.set({ color: "#0044ff", figures, count: "" });
setMinutes(minutes);
opened.push((id) => {
  $("dial-stage").hidden = id !== "dial";
  $("keys").hidden = $("spill").hidden = id === "dial";
});
panels.push((s) => {
  dock = s.dock;
  faceNow = s.face;
  if (!dock) $("menus").disabled = needsKeyboard.disabled = true;
  drawFaceRows();
  drawDock();
  feeds.show(s.dial);
  for (const e of [$("menus"), ...mountains]) e.hidden = s.dial.dashes;
  instead.hidden = !s.dial.dashes;
  changePicture.hidden = s.shapes === true;
  ownPicture.note.textContent = s.shapes ? "The figures of the Spinner have taken its place, so as a menu or the screensaver it shows only noise"
    : "A picture as a menu or the screensaver";
  [...dockProfiles.children].forEach((b, n) => { b.lastChild.textContent = s.profiles[n].name; });
  dialPicture.show(4, s.pictures[4]);
  Face.set({ profile: s.profile, profileName: s.profiles[s.profile - 1].name, lighting: s.lighting ? effectName(s.lighting.effect) : "-",
    brightness: s.lighting?.brightness ?? 100, picture: s.pictures[4] });
});
