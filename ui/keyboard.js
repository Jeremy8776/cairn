// The keyboard on the stage. Keys come from the program's own list (DATA.keys), with sizes in key
// units: a letter key is 1 by 1. Flat planes, and light only where the real one has it. The drawing
// is for the pointer. Everything it does can also be done with the controls under it.
"use strict";

const Board = (() => {
  // The keyboard itself, so these are the same in both themes.
  const METAL = "#8d9397", CASE = "#0e0f10", CAP = "#212427", DOCK = "#2d3033", DOCK_KEY = "#17191a", FRAME = "#3a3e41";
  const LIT = "#ffffff", FACE = "#f2f3f3", DARK = "#17191b", PALE = [150, 155, 159], UNLIT = 20;
  const TOP = 1.55, PAD = 0.32;
  const WIDTH = DATA.width + PAD * 2, HEIGHT = TOP + DATA.height + PAD * 2;
  const KNOB = { x: 16.95, y: 0.82, r: 0.8 };
  const WASH = 0.4; // seconds from one lighting to the next
  const BAR = 56, CONTENT = 372, AROUND = 32; // px: the bar, the least room for what is under the stage, and the stage's own edges
  const FONT = 'Bahnschrift, "Segoe UI", sans-serif';

  const { keys, mix, css } = Light;
  const byCode = new Map(keys.map((k) => [k.code, k]));
  const dock = DATA.dockKeys.map(([code], n) => ({ code, x: 11 + n * 1.14, y: 0.52, w: 0.9, h: 0.46 }));
  const screens = DISPLAY.map((code, n) => ({ code, x: PAD + 18.5 + n, y: TOP + PAD, w: 1, h: 1 }));
  const canvas = $("keys"), pen = canvas.getContext("2d");
  const spill = $("spill"), wet = spill.getContext("2d");

  let light = { effect: "off", color: [0, 0, 0], color2: null, background: [0, 0, 0], speed: 50, brightness: 100 };
  let paint = { keys: {}, effects: {}, sides: [0, 0, 0] };
  let on = true, wash = null;
  let chosen = null, jobs = null; // on the Keys tab: the key, and what the changed ones say
  let signal = null; // on the Signals tab: the one being shown
  let pictures = [], drafts = [];
  let unit = 40, listener = () => {}, hover = () => {};

  function size() {
    unit = Math.max(24, Math.min((innerWidth - 56) / WIDTH, (innerHeight - BAR - CONTENT) / HEIGHT, 56));
    const ratio = devicePixelRatio || 1, wide = unit * WIDTH, high = unit * HEIGHT;
    Object.assign(canvas.style, { width: wide + "px", height: high + "px" });
    [canvas.width, canvas.height] = [Math.round(wide * ratio), Math.round(high * ratio)];
    Object.assign(spill.style, { width: wide * 1.12 + "px", height: high * 1.16 + "px", top: unit * 0.6 + "px" });
    document.documentElement.style.setProperty("--stage", Math.round(high + AROUND) + "px");
    redraw();
  }

  function lightOf(k, t) {
    if (jobs) return k.code === chosen ? [255, 255, 255] : jobs[k.code] ? [150, 155, 160] : [0, 0, 0];
    let c = on ? Light.of(k, t, light, paint) : [0, 0, 0];
    if (wash) c = mix(Light.of(k, t, wash.light, wash.paint), c, (performance.now() / 1000 - wash.at) / WASH);
    return signal ? signal(k, t) ?? Light.dim(c, 0.25) : c;
  }

  const box = (p, x, y, w, h, r) => { p.beginPath(); p.roundRect(x, y, w, h, r); p.fill(); };
  function label(text, x, y, wide, high) {
    pen.font = `${high}px ${FONT}`;
    const long = pen.measureText(text).width;
    if (long > wide) pen.font = `${high * wide / long}px ${FONT}`;
    pen.fillText(text, x, y);
  }
  function round(colour, r) {
    pen.fillStyle = colour;
    pen.beginPath();
    pen.arc(KNOB.x, KNOB.y, r, 0, 7);
    pen.fill();
  }

  function draw(t) {
    if (wash && performance.now() / 1000 - wash.at > WASH) wash = null;
    if (!jobs) Light.demo(t, light, paint);
    const ratio = canvas.width / WIDTH;
    pen.setTransform(ratio, 0, 0, ratio, 0, 0);
    pen.clearRect(0, 0, WIDTH, HEIGHT);
    pen.textAlign = "center";
    pen.textBaseline = "middle";
    const lit = keys.map((k) => lightOf(k, t));

    wet.clearRect(0, 0, 120, 48);
    keys.forEach((k, n) => { wet.fillStyle = css(lit[n]); wet.fillRect(6 + k.x * 4.8, 9 + k.y * 4.8, k.w * 4.8 + 0.5, k.h * 4.8 + 0.5); });

    pen.fillStyle = DOCK;
    box(pen, 10.6, 0, 7.5, TOP + 0.4, 0.22);
    for (const b of dock) {
      pen.fillStyle = b.code === chosen ? LIT : jobs?.[b.code] ? METAL : DOCK_KEY;
      box(pen, b.x, b.y, b.w, b.h, 0.12);
    }
    // The machined edge, which on this keyboard is also where the side strips shine.
    const sides = light.effect === "custom" && on && !jobs && Math.max(...paint.sides) > 0;
    pen.fillStyle = sides ? css(Light.dim(paint.sides, light.brightness / 100)) : METAL;
    const edge = sides ? 0.08 : 0.035;
    box(pen, 0, TOP - edge, WIDTH, DATA.height + PAD * 2 + edge, 0.2);
    pen.fillStyle = CASE;
    box(pen, edge, TOP, WIDTH - edge * 2, DATA.height + PAD * 2 - edge, 0.18);

    if (signal?.edges) drawEdges(signal.edges(t));

    keys.forEach((k, n) => drawKey(k, lit[n]));
    screens.forEach((s, n) => {
      pen.fillStyle = s.code === chosen ? LIT : FRAME;
      box(pen, s.x + 0.03, s.y + 0.03, 0.94, 0.94, 0.13);
      pen.fillStyle = "#000000";
      box(pen, s.x + 0.08, s.y + 0.08, 0.84, 0.84, 0.09);
      const p = drafts[n] ?? pictures[n];
      if (p) pen.drawImage(p, s.x + 0.11, s.y + 0.11, 0.78, 0.78);
      else { pen.fillStyle = css(PALE); label(s.code, s.x + 0.5, s.y + 0.52, 0.6, 0.29); }
    });
    round(METAL, KNOB.r);
    round("#000000", KNOB.r - 0.045);
    pen.fillStyle = FACE;
    label(clockTime(), KNOB.x, KNOB.y + 0.02, 1.1, 0.42);
  }
  // The bars at the two ends, as in `src/edges.rs`: four lights each, filling upwards.
  function drawEdges(level) {
    const high = (DATA.height + PAD * 2 - 0.4) / 4;
    for (let n = 0; n < 4; n++) {
      const up = (n + 0.5) / 4, on = Math.min(1, Math.max(0, (level - up) * 4 + 0.5));
      pen.fillStyle = css(Light.dim(Light.hue(0.36 * (1 - up)), on));
      for (const x of [0, WIDTH - 0.12]) box(pen, x, TOP + 0.2 + (3 - n) * high, 0.12, high, 0);
    }
  }
  function drawKey(k, c) {
    const x = PAD + k.x, y = TOP + PAD + k.y, bright = Math.max(...c) / 255;
    pen.fillStyle = css(c.map((v) => Math.max(v, UNLIT))); // light around the cap
    box(pen, x + 0.015, y + 0.015, k.w - 0.03, k.h - 0.03, 0.13);
    const here = k.code === chosen;
    pen.fillStyle = here ? FACE : CAP;
    box(pen, x + 0.06, y + 0.055, k.w - 0.12, k.h - 0.13, 0.1);
    // Light through the lettering.
    pen.fillStyle = here ? DARK : css(mix(PALE, mix(c, [255, 255, 255], 0.35), bright * 1.6));
    const lines = jobs?.[k.code] ?? [k.legend];
    lines.forEach((text, n) => label(text, x + k.w / 2, y + k.h / 2 + (n - (lines.length - 1) / 2) * 0.3, k.w - 0.26, text.length > 1 || lines.length > 1 ? 0.29 : 0.4));
  }

  const redraw = Frames.add({
    every: 33,
    shown: () => !canvas.hidden,
    moves: (still) => !still && (!!wash || !!signal || !jobs && on && Light.moves(light, paint)),
    draw,
  });
  // The time on the dial.
  setInterval(redraw, 10000);

  // ---- The pointer ----

  const inside = (k, x, y) => x >= k.x && x < k.x + k.w && y >= k.y && y < k.y + k.h;
  function under(e) {
    const r = canvas.getBoundingClientRect();
    const x = (e.clientX - r.left) / unit, y = (e.clientY - r.top) / unit;
    if (Math.hypot(x - KNOB.x, y - KNOB.y) < KNOB.r) return "dial";
    const found = [...screens, ...dock].find((k) => inside(k, x, y)) ?? keys.find((k) => inside(k, x - PAD, y - TOP - PAD));
    return found?.code ?? null;
  }
  function placeOf(code) {
    const r = canvas.getBoundingClientRect(), k = byCode.get(code);
    const at = k ? { x: k.x + PAD, y: k.y + TOP + PAD, h: k.h } : [...screens, ...dock].find((b) => b.code === code);
    const top = r.top + at.y * unit;
    return { left: r.left + at.x * unit, top, bottom: top + at.h * unit };
  }
  // Tells the listener which key the pointer pressed, and which ones it was then dragged over.
  let last = null, over = null;
  canvas.addEventListener("pointerdown", (e) => {
    if (e.button !== 0) return;
    last = under(e);
    canvas.setPointerCapture(e.pointerId);
    if (last) listener(last, "down");
  });
  canvas.addEventListener("pointermove", (e) => {
    const code = under(e);
    canvas.style.cursor = code ? "pointer" : "";
    if (code !== over) {
      over = code;
      hover(code, code && code !== "dial" ? placeOf(code) : null);
    }
    if (!canvas.hasPointerCapture(e.pointerId) || !code || code === last) return;
    last = code;
    listener(code, "over");
  });
  canvas.addEventListener("pointerleave", () => { over = null; hover(null, null); });
  canvas.addEventListener("lostpointercapture", () => listener(null, "up"));
  addEventListener("resize", size);

  function load(address, n) {
    if (!address) { pictures[n] = null; return; }
    const image = new Image();
    image.onload = () => { pictures[n] = image; redraw(); };
    image.src = address;
  }

  return {
    size,
    show(nextLight, nextPaint, soft = false) {
      if (soft && (!same(light, nextLight))) wash = { light, paint, at: performance.now() / 1000 };
      [light, paint] = [nextLight, nextPaint];
      redraw();
    },
    lights(now) { on = now; redraw(); },
    // `said` has the lines that a changed key shows, by key. Without it the lighting is shown.
    keys(code, said) { [chosen, jobs] = [code, said]; redraw(); },
    signal(shown) { signal = shown; redraw(); },
    pictures(list) { list.slice(0, 4).forEach(load); redraw(); },
    // A picture that is being made, in place of the one in the keyboard.
    draft(n, image) { drafts = []; if (image) drafts[n] = image; redraw(); },
    listen(pressed, hovered) { [listener, hover] = [pressed, hovered]; },
  };
})();

function clockTime(twelve = false) {
  const d = new Date(), minutes = String(d.getMinutes()).padStart(2, "0");
  return twelve ? `${d.getHours() % 12 || 12}:${minutes}` : `${String(d.getHours()).padStart(2, "0")}:${minutes}`;
}
