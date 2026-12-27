// The Lighting tab: the effect is the title, its settings stand beside it, and every effect is under
// it as a small live keyboard. "Your own" adds a row for painting single keys on the drawing.
"use strict";

const SPEEDS = ["slowest", "slow", "medium", "fast", "fastest"];
const DIRECTIONS = [["left", "To the left", "M19 12H5M12 19l-7-7 7-7"], ["right", "To the right", "M5 12h14M12 5l7 7-7 7"],
  ["up", "Up", "M12 19V5M5 12l7-7 7 7"], ["down", "Down", "M12 5v14M19 12l-7 7-7-7"]];
// Which settings mean something for which effect. All but "off" have a brightness.
const USES = {
  static: "color rainbow", wave: "color color2 rainbow direction speed", tornado: "color rainbow direction speed",
  breathing: "color color2 rainbow speed", reactive: "color rainbow background speed", matrix: "color rainbow background speed",
  yeti: "color background speed", off: "", custom: "color", rainbow: "speed", aurora: "color color2 rainbow speed",
  fire: "speed", rain: "color rainbow background speed", stars: "color rainbow background speed",
  sound: "color color2 rainbow", load: "color color2",
};
const NOTES = {
  reactive: "Press keys to try it.", off: "The keys stay dark until you pick an effect.",
  custom: "Click or drag over the keys to paint them. Click a key again to clear it.",
  sound: "Follows whatever the PC plays while Cairn runs.",
  load: "One bar on each row, from the top: processor, graphics, memory and disk.",
};
const GROUPS = {
  "All keys": () => true, "Letters": (c) => /^Key/.test(c), "Numbers": (c) => /^Digit/.test(c), "F keys": (c) => /^F\d/.test(c),
  "WASD": (c) => /^Key[WASD]$/.test(c), "Arrows": (c) => /^Arrow/.test(c), "Numpad": (c) => /^Num/.test(c),
  "Shift, Ctrl, Alt and Win": (c) => /^(Shift|Control|Alt|Meta)/.test(c),
};
const KEY_EFFECT_NAMES = { static: "Stay lit", breathing: "Breathe", reactive: "Light up when pressed", matrix: "Run Matrix" };

let light = { effect: "reactive", color: [0, 68, 255], color2: null, rainbow: false, direction: "right",
  background: [0, 0, 0], speed: 50, brightness: 100 };
let paint = { keys: {}, effects: {}, sides: [0, 0, 0] };
const isDark = (c) => c.every((v) => v === 0);
const painting = () => light.effect === "custom" && !$("light").querySelector("fieldset").disabled;

// ---- The settings beside the title ----

function moveLight(change) {
  light = { ...light, ...change };
  drawLight();
}
function setLight(change) {
  // While painting, the colour is only the brush.
  const brush = light.effect === "custom" && Object.keys(change).join() === "color";
  if (!brush) Board.show({ ...light, ...change }, paint, true);
  moveLight(change);
  if (!brush) send("lighting", { lighting: light });
}
const plainColour = (hex) => ({ color: fromHex(hex), rainbow: false });
const swatches = radioGroup("Colour", { className: "swatches" });
swatches.append(...Object.entries(SWATCHES).map(([name, hex]) => swatch(name, hex, (v) => setLight(pickedColour(v)))));
const rainbowSwatch = swatch("Rainbow", "rainbow", () => setLight({ rainbow: true }));
rainbowSwatch.classList.add("rainbow");
rainbowSwatch.style.background = "";
swatches.append(rainbowSwatch);
const pickedColour = (hex) => light.effect === "custom" ? { color: fromHex(hex) } : plainColour(hex);

const ownColour = colourField("Your own colour", { moved: (v) => moveLight(pickedColour(v)), done: (v) => setLight(pickedColour(v)) });
const second = colourField("Second colour", { without: "None",
  moved: (v) => moveLight({ color2: fromHex(v) }), done: (v) => setLight({ color2: v && fromHex(v) }) });
const background = colourField("Background", { without: "Unlit",
  moved: (v) => moveLight({ background: fromHex(v) }), done: (v) => setLight({ background: v ? fromHex(v) : [0, 0, 0] }) });
const direction = segments("Direction", DIRECTIONS.map(([id, name]) => [id, name]), (id) => setLight({ direction: id }));
radios(direction).forEach((b, n) => {
  b.innerHTML = `<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="${DIRECTIONS[n][2]}"/></svg>`;
  b.ariaLabel = b.dataset.tip = DIRECTIONS[n][1];
});
const speed = slider("Speed", [0, 100, 25], (v) => moveLight({ speed: v }), (v) => setLight({ speed: v }));
const brightness = slider("Brightness", [5, 100, 5], (v) => moveLight({ brightness: v }), (v) => setLight({ brightness: v }));

const settings = {
  color: setting("Colour", make("div", { className: "line" }, swatches, ownColour)), color2: setting("Second", second),
  background: setting("Background", background), direction: setting("Direction", direction),
  speed: setting("Speed", speed), brightness: setting("Brightness", brightness),
};
$("light-settings").append(...Object.values(settings));

// ---- The effects ----

const effects = radioGroup("Effect", { id: "effects" });
const minis = DATA.effects.map(({ id }) => {
  const canvas = make("canvas", { width: 260, height: 96, ariaHidden: true });
  const b = radio(make("button", { type: "button", onclick: () => setLight({ effect: id }) }, canvas, effectName(id)));
  b.dataset.value = id;
  effects.append(b);
  return { id, canvas };
});
$("light").querySelector("fieldset").append(effects);
// In your colours, but always bright enough to tell them apart.
const drawMinis = Frames.add({
  every: 80, shown: () => isOpen("light"), moves: (still) => !still,
  draw: (t) => { for (const { id, canvas } of minis) {
    const l = { ...light, effect: id, brightness: 100 };
    Light.demo(t, l, paint);
    Light.mini(canvas, t, l, paint);
  } },
});

function drawLight() {
  const { effect, color, color2 } = light;
  const uses = USES[effect].split(" "), rainbow = light.rainbow && uses.includes("rainbow");
  $("effect-name").textContent = effectName(effect);
  $("light-note").textContent = NOTES[effect] ?? (DATA.effects.find((e) => e.id === effect).live ? "Plays while Cairn runs." : "Stays on the keyboard, even with Cairn closed.");
  for (const [id, e] of Object.entries(settings)) e.hidden = !(uses.includes(id) || id === "brightness" && effect !== "off");
  if (rainbow) settings.color2.hidden = true;
  rainbowSwatch.hidden = !uses.includes("rainbow");
  swatches.show(rainbow ? "rainbow" : toHex(color));
  ownColour.show(toHex(color));
  second.show(color2 && toHex(color2));
  background.show(isDark(light.background) ? null : toHex(light.background));
  direction.show(light.direction);
  speed.show(light.speed);
  settings.speed.say(SPEEDS[Math.round(light.speed / 25)]);
  brightness.show(light.brightness);
  settings.brightness.say(light.brightness + "%");
  effects.show(effect);
  $("painting").hidden = effect !== "custom";
  sides.show(isDark(paint.sides) ? null : toHex(paint.sides));
  Board.show(light, paint);
  drawMinis();
}

// ---- Painting ----

let keyEffect = "static";
const keyEffects = segments("Painted keys", DATA.keyEffects.map((e) => [e.id, KEY_EFFECT_NAMES[e.id] ?? e.name]), (id) => { keyEffect = id; keyEffects.show(id); });
keyEffects.show(keyEffect);
const paintWhat = select("Keys to paint", [group("Several", Object.keys(GROUPS).map((g) => option("group " + g, g))),
  group("One key", DATA.keys.map((k) => option(k.code, keyName(k.code))))], () => {});
const sides = colourField("Side strips", { without: "Unlit",
  moved: (v) => { paint = { ...paint, sides: fromHex(v) }; Board.show(light, paint); },
  done: (v) => { paint = { ...paint, sides: v ? fromHex(v) : [0, 0, 0] }; sendPaint(); } });
$("painting").append(setting("Painted keys", keyEffects),
  setting("Paint without the mouse", make("div", { className: "line" }, paintWhat, button("Paint", () => paintChosen(light.color), { id: "paint-it" }), button("Clear", () => paintChosen(null)))),
  setting("Side strips", sides));

let stroke = null; // While the pointer is down: whether it puts colour on or takes it off.
function putPaint(code, color) {
  if (!KEY.has(code)) return;
  const { [code]: _, ...keys } = paint.keys;
  const { [code]: __, ...effects } = paint.effects;
  if (color) keys[code] = color;
  if (color && keyEffect !== "static") effects[code] = keyEffect;
  paint = { ...paint, keys, effects };
}
function paintKey(code, phase) {
  if (phase === "up") {
    if (stroke) sendPaint();
    stroke = null;
    return;
  }
  if (phase === "down") {
    const has = same(paint.keys[code], light.color) && (paint.effects[code] || "static") === keyEffect;
    stroke = { color: has ? null : light.color };
  }
  if (!stroke) return;
  putPaint(code, stroke.color);
  Board.show(light, paint);
}
function sendPaint() {
  drawLight();
  send("paint", { paint });
}
function paintChosen(color) {
  const what = paintWhat.value, picks = GROUPS[what.replace("group ", "")];
  for (const k of DATA.keys) if (what.startsWith("group ") ? picks(k.code) : k.code === what) putPaint(k.code, color);
  sendPaint();
}

panels.push((s) => {
  // Do not pull a control from under the pointer, or a stroke from under the brush.
  if (stroke || document.querySelector("#light input:active, #mixer input:active")) return;
  // The brush is not a setting, so it stays as it is.
  const brush = light.effect === "custom" && s.lighting?.effect === "custom" ? { color: light.color } : {};
  const next = s.lighting ? { ...s.lighting, ...brush } : light;
  if (!same(next, light)) Board.show(next, s.paint, true);
  [light, paint] = [next, s.paint];
  Board.lights(s.lightsOn);
  drawLight();
});
