// The two sheets that open from the bar: the profiles, and the settings of the program itself.
"use strict";

// ---- Profiles ----

const profileList = radioGroup("Profile in use", { id: "five" });
const profileRows = [1, 2, 3, 4, 5].map((n) => {
  const canvas = make("canvas", { width: 264, height: 88, ariaHidden: true }), name = make("b"), program = make("small");
  const b = radio(make("button", { type: "button", onclick: () => send("profile", { profile: n }) }, canvas, make("div", {}, name, program), make("span", { className: "muted", textContent: n })));
  b.dataset.value = n;
  profileList.append(b);
  return { canvas, name, program, n };
});
const UNLIT = { effect: "off", color: [0, 0, 0], color2: null, background: [0, 0, 0], speed: 50, brightness: 100 };
const drawProfiles = Frames.add({
  every: 80, shown: () => profileList.isConnected, moves: (still) => !still,
  draw: (t) => { for (const { canvas, n } of profileRows) {
    const p = state.profiles[n - 1];
    Light.mini(canvas, t, p.lighting ?? UNLIT, p.paint);
  } },
});
const profileName = make("input", { type: "text", className: "text", maxLength: 60, ariaLabel: "Name", id: "profile-name", onchange: (e) => send("rename", { name: e.target.value }) });
const profileProgram = row("Program", "", button("Choose...", () => send("choose-program")), button("Remove", () => send("forget-program")));
const copyTo = select("Copy to", [], () => {});
const profileSheet = [
  make("fieldset", { className: "needs" }, profileList, row("Name", "", profileName), profileProgram,
    row("Copy to", "", copyTo, button("Copy...", () => send("copy-profile", { to: +copyTo.value }), { id: "copy" })),
    row("File", "The lighting, the keys and their macros, but not the pictures", button("Export...", () => send("export-profile")), button("Import...", () => send("import")))),
];
const done = () => foot(gap(), button("Done", (e) => e.target.closest("dialog").leave(), { className: "act main" }));
$("profile").addEventListener("click", () => {
  sheet("Profiles", {}, ...profileSheet, done());
  drawProfiles();
});
panels.push(({ profile, profiles }) => {
  $("profile").querySelector("span").textContent = profiles[profile - 1].name;
  profileRows.forEach(({ name, program, n }) => {
    const p = profiles[n - 1];
    name.textContent = p.name;
    program.textContent = p.program ? "On by itself with " + fileName(p.program) : "";
    program.hidden = !p.program;
  });
  profileList.show(profile);
  const now = profiles[profile - 1];
  if (document.activeElement !== profileName) profileName.value = now.name;
  profileProgram.note.hidden = false;
  profileProgram.note.textContent = now.program ? fileName(now.program) : "Pick one, and Cairn uses this profile while it is in front";
  if (now.program) profileProgram.note.dataset.tip = now.program; else delete profileProgram.note.dataset.tip;
  profileProgram.lastChild.hidden = !now.program;
  const target = copyTo.value;
  copyTo.replaceChildren(...profiles.map((p, n) => option(n + 1, p.name)).filter((_, n) => n + 1 !== profile));
  if ([...copyTo.options].some((o) => o.value === target)) copyTo.value = target;
  drawProfiles();
});

// ---- Settings ----

const startup = toggle((on) => send("startup", { on }), { id: "startup" });
let game = {};
const sendGame = (change) => {
  game = { ...game, ...change };
  // Switched on with nothing to block it would do nothing, so begin with the one people expect.
  if (game.on && !BLOCKS.some(([id]) => game[id])) game.windows = true;
  drawGame();
  send("game", { game });
};
const BLOCKS = [["windows", "Windows key"], ["alt_tab", "Alt + Tab"], ["alt_f4", "Alt + F4"], ["shift_tab", "Shift + Tab"]];
const gameOn = toggle((on) => sendGame({ on }), { id: "game-on" });
const blocked = several("Blocked in game mode", BLOCKS, sendGame);
function drawGame() {
  gameOn.checked = game.on;
  blocked.show(game);
  blocked.hidden = !game.on;
}
const settingsSheet = [
  row("Start with Windows", "Closing the window leaves Cairn in the tray. Quit from the tray icon", startup),
  make("fieldset", { className: "needs" }, row("Game mode", "Keeps keys from interrupting a game", gameOn), blocked),
  row("Backup", "Lighting, keys and macros", button("Back up...", () => send("export-settings")), button("Restore...", () => send("import")), button("Open folder", () => send("folder"))),
  row("Firmware", "Cairn never installs it", button("Mountain's page", () => send("firmware"))),
];
$("settings").addEventListener("click", () => sheet("Settings", {}, ...settingsSheet, done()));
panels.push((s) => {
  startup.checked = s.startup;
  game = s.game;
  drawGame();
});
