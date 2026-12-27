// Colours: the fields that show one, and the one picker they all share. A field calls `moved` while a
// slider moves and `done` when it is let go. The picker also keeps the colours you saved.
"use strict";

const SWATCHES = { White: "#ffffff", Red: "#ff1e1e", Orange: "#ff7800", Yellow: "#ffd200", Green: "#00d246",
  Cyan: "#00c8ff", Blue: "#0044ff", Purple: "#8c1eff", Pink: "#ff28a0" };

function swatch(name, hex, pick) {
  const b = radio(make("button", { type: "button", className: "swatch", ariaLabel: name, onclick: () => pick(hex) }));
  b.dataset.tip = name;
  b.dataset.value = hex;
  b.style.background = hex;
  return b;
}

const Mixer = (() => {
  const bar = (name, max) => make("input", { type: "range", min: 0, max, ariaLabel: name });
  const bars = { Hue: bar("Hue", 359), Strength: bar("Strength", 100), Lightness: bar("Lightness", 100) };
  const { Hue: hue, Strength: strength, Lightness: lightness } = bars;
  const code = make("input", { type: "text", className: "text", maxLength: 7, spellcheck: false });
  const ready = radioGroup("Ready-made colours", { className: "swatches" });
  const none = button("", () => { field.done(null); box.hidePopover(); });
  const keep = button("", () => {
    const own = state?.colors ?? [], hex = code.value;
    send("colors", { colors: own.some((c) => toHex(c) === hex) ? own.filter((c) => toHex(c) !== hex) : [...own, fromHex(hex)].slice(-24) });
  });
  const box = make("div", { id: "mixer", popover: "auto", ariaLabel: "Choose a colour" }, ready,
    ...Object.entries(bars).map(([name, control]) => make("label", {}, name, control)), make("label", {}, "Colour code", code), foot(keep, gap(), none));
  box.setAttribute("role", "dialog");
  document.body.append(box);

  let field = null;
  const now = () => fromHsv(+hue.value, strength.value / 100, lightness.value / 100);

  function paintBars() {
    const [h, s, v] = [+hue.value, strength.value / 100, lightness.value / 100];
    const across = (...colours) => `linear-gradient(90deg, ${colours.map(toHex).join()})`;
    hue.style.background = across(...[0, 60, 120, 180, 240, 300, 360].map((at) => fromHsv(at, 1, 1)));
    strength.style.background = across(fromHsv(h, 0, v), fromHsv(h, 1, v));
    lightness.style.background = across([0, 0, 0], fromHsv(h, s, 1));
    box.style.setProperty("--now", toHex(now()));
    ready.show(code.value);
    keep.textContent = (state?.colors ?? []).some((c) => toHex(c) === code.value) ? "Forget this colour" : "Keep this colour";
  }
  function take(hex) {
    const [h, s, v] = toHsv(fromHex(hex));
    // A grey has no hue, and black has no strength either, so those sliders stay where they were.
    if (s && v) hue.value = h;
    if (v) strength.value = s * 100;
    lightness.value = v * 100;
    code.value = hex;
    paintBars();
  }
  function choose(hex) {
    take(hex);
    field.done(hex);
  }
  for (const control of Object.values(bars)) {
    control.addEventListener("input", () => {
      code.value = toHex(now());
      paintBars();
      field.moved(code.value);
    });
    control.addEventListener("change", () => field.done(code.value));
  }
  code.addEventListener("change", () => {
    const typed = /^#?([0-9a-f]{6})$/i.exec(code.value.trim());
    if (typed) choose("#" + typed[1].toLowerCase()); else take(toHex(now()));
  });
  function drawReady() {
    const own = (state?.colors ?? []).map((c) => ["Your colour " + toHex(c), toHex(c)]);
    ready.replaceChildren(...[...Object.entries(SWATCHES), ...own].map(([name, hex]) => swatch(name, hex, choose)));
  }

  return {
    // `without` is the word for having no colour here, if that is possible.
    open(anchor, hex, { without, moved, done }) {
      field = { moved, done };
      none.hidden = !without;
      none.textContent = without ?? "";
      drawReady();
      take(hex ?? "#ffffff");
      // Everything outside a sheet is out of reach while it is open.
      (anchor.closest("dialog") ?? document.body).append(box);
      box.showPopover();
      placeBy(box, anchor.getBoundingClientRect());
      hue.focus({ focusVisible: false });
    },
    isOpen: () => box.matches(":popover-open"),
    refresh() { if (this.isOpen()) { drawReady(); paintBars(); } },
  };
})();
panels.push(() => Mixer.refresh());

function colourField(name, { without = null, moved = () => {}, done }) {
  let hex = null;
  const b = make("button", { type: "button", className: "colour", onclick: () => Mixer.open(b, hex, { without,
    moved: (v) => { b.show(v); moved(v); }, done: (v) => { b.show(v); done(v); } }) }, make("span"));
  b.setAttribute("aria-haspopup", "dialog");
  b.show = (value) => {
    hex = value;
    b.classList.toggle("none", !value);
    b.style.setProperty("--colour", value ?? "transparent");
    b.ariaLabel = `${name}: ${value ?? without}`;
  };
  b.show(null);
  return b;
}

// Hue 0 to 360, strength and lightness 0 to 1, and back.
function fromHsv(h, s, v) {
  return [5, 3, 1].map((n) => {
    const k = (n + h / 60) % 6;
    return Math.round(255 * v * (1 - s * Math.max(0, Math.min(k, 4 - k, 1))));
  });
}
function toHsv([r, g, b]) {
  const v = Math.max(r, g, b), c = v - Math.min(r, g, b);
  const h = !c ? 0 : v === r ? (g - b) / c : v === g ? 2 + (b - r) / c : 4 + (r - g) / c;
  return [(h * 60 + 360) % 360, v ? c / v : 0, v / 255];
}
