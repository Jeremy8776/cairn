// What colour each key has at a moment, for any lighting. It is close to the real effects, not a
// copy of them. The keyboard on the stage and every small one are drawn from this.
"use strict";

const Light = (() => {
  const MAIN = 15; // how wide the letters' block is, for the PC load bars
  const keys = DATA.keys.map((k, n) => ({ ...k, n, cx: k.x + k.w / 2, cy: k.y + k.h / 2, hit: -1e9 }));

  const mix = (a, b, t) => a.map((v, i) => v + (b[i] - v) * Math.min(1, Math.max(0, t)));
  const dim = (c, t) => mix([0, 0, 0], c, t);
  const css = (c) => `rgb(${c.map(Math.round).join(" ")})`;
  const part = (v) => v - Math.floor(v);
  const noise = (n, step) => part(Math.sin(n * 127.1 + step * 311.7) * 43758.5453);
  const wave = (v) => 0.5 + 0.5 * Math.sin(v);
  function hue(h) {
    const at = part(h) * 6;
    return [0, 4, 2].map((s) => 255 * Math.min(1, Math.max(0, Math.abs((at + s) % 6 - 3) - 1)));
  }
  const heat = (v) => v < 0.4 ? dim([190, 12, 0], v / 0.4)
    : v < 0.75 ? mix([190, 12, 0], [255, 110, 0], (v - 0.4) / 0.35)
      : mix([255, 110, 0], [255, 225, 110], (v - 0.75) / 0.25);

  // The colour under a key now, before brightness.
  function colour(k, t, l, paint) {
    const pace = 0.35 + l.speed / 100;
    const own = (h) => l.rainbow ? hue(h) : l.color;
    const x = k.cx / DATA.width, y = k.cy / DATA.height;
    const second = l.color2 || l.background;
    switch (l.effect) {
      case "static": return own(x);
      case "breathing": {
        const on = 0.5 - 0.5 * Math.cos(t * pace * 2.4);
        return l.color2 && !l.rainbow ? mix(l.color2, l.color, on) : dim(own(t * 0.05), on);
      }
      case "wave": {
        const [dx, dy] = { right: [1, 0], left: [-1, 0], down: [0, 2], up: [0, -2] }[l.direction || "right"];
        const phase = (k.cx * dx + k.cy * dy) * 0.55 - t * pace * 4;
        return l.rainbow ? hue(-phase / 9) : l.color2 ? mix(l.color2, l.color, wave(phase)) : dim(l.color, wave(phase));
      }
      case "tornado": {
        const turn = ["left", "up"].includes(l.direction) ? -1 : 1;
        const angle = Math.atan2(k.cy - 3.1, (k.cx - 11.3) * 0.4) * turn - t * pace * 2;
        return l.rainbow ? hue(angle / 6.283) : dim(l.color, 0.5 + 0.5 * Math.cos(angle * 2));
      }
      case "matrix": {
        const drop = (t * pace * 5 + (Math.floor(k.cx) * 7.31) % 11) % 11 - k.cy;
        return mix(l.background, own(x), drop < 0 ? 0 : 1 - drop / 3.5);
      }
      case "reactive":
      case "yeti": return mix(l.background, own(x), 1 - (t - k.hit) * (0.8 + pace));
      case "custom": {
        const c = paint.keys[k.code] || [0, 0, 0];
        return { breathing: dim(c, wave(t * 2)), reactive: dim(c, 1 - (t - k.hit) * 1.3), matrix: dim(c, 0.5) }[paint.effects[k.code]] || c;
      }
      case "rainbow": return hue(x * 0.8 + y * 0.15 - t * pace * 0.2);
      case "aurora": {
        const drift = Math.sin(x * 5 + t * pace * 0.5) + Math.sin(x * 9 - t * pace * 0.31 + y * 2);
        const base = l.rainbow ? hue(0.4 + 0.2 * drift) : mix(l.color, l.color2 || [0, 255, 130], 0.5 + 0.25 * drift);
        return dim(base, 0.3 + 0.7 * wave(x * 4 + y * 2.5 + t * pace * 0.6) * (1 - y * 0.4));
      }
      case "fire": return heat(Math.min(1, Math.max(0, y * 0.9 - 0.15 + 0.25 * noise(k.n, Math.floor(t * pace * 9))
        + 0.35 * wave(x * 17 + t * pace * 3) * wave(x * 6 - t * pace * 2))));
      case "rain": {
        const column = Math.floor(k.cx);
        const behind = part(t * pace * 0.4 * (0.6 + 0.8 * noise(column, 1)) + noise(column, 2)) * 1.6 - 0.2 - y;
        return mix(l.background, own(x), behind >= 0 && behind < 0.5 ? (1 - behind * 2) ** 2 : 0);
      }
      case "stars": {
        const turn = t * pace * (0.2 + 0.3 * noise(k.n, 3)) + noise(k.n, 4) * 7;
        return mix(l.background, own(noise(k.n, 5)), Math.max(0, Math.sin(turn * 6.283)) ** 10);
      }
      case "sound": {
        const reach = Math.abs(x - 0.5) * 2, loud = 0.35 + 0.3 * wave(t * 5) * wave(t * 1.7);
        return dim(l.rainbow ? hue(0.35 - reach * 0.35) : mix(l.color, second, reach), (loud * 1.15 - reach) * 8);
      }
      case "load": {
        const bar = { 1.25: 0.35, 2.25: 0.6, 3.25: 0.45, 4.25: 0.15 }[k.y], along = k.cx / MAIN;
        if (bar === undefined || along > 1) return dim(l.color, 0.15);
        const full = l.color2 ? mix(l.color, second, along) : hue(0.36 * (1 - along));
        return dim(full, Math.max(0.06, (bar - along) * 15 + 1));
      }
      default: return [0, 0, 0];
    }
  }

  const waitsForKeys = (l, paint) => ["reactive", "yeti"].includes(l.effect)
    || l.effect === "custom" && Object.values(paint.effects).includes("reactive");
  let nextDemo = 0;

  return {
    keys, mix, dim, css, part, wave, hue,
    of: (k, t, l, paint) => l.effect === "off" ? [0, 0, 0] : dim(colour(k, t, l, paint), l.brightness / 100),
    moves: (l, paint) => !["off", "static"].includes(l.effect) && (l.effect !== "custom" || Object.keys(paint.effects).length > 0),
    // Presses a key now and then, so an effect that waits for keys can be seen without typing.
    demo(t, l, paint) {
      if (t < nextDemo || !waitsForKeys(l, paint)) return;
      keys[Math.floor(Math.random() * keys.length)].hit = t;
      nextDemo = t + 0.16;
    },
    // The whole keyboard in miniature: a block for each key.
    mini(canvas, t, l, paint) {
      const p = canvas.getContext("2d"), r = canvas.width / 24.5;
      p.setTransform(r, 0, 0, r, 0, 0);
      p.clearRect(0, 0, 25, 25);
      const top = (canvas.height / r - DATA.height + 0.16) / 2;
      for (const k of keys) {
        p.fillStyle = css(this.of(k, t, l, paint).map((v) => Math.max(v, 30)));
        p.fillRect(1 + k.x, top + k.y, k.w - 0.16, k.h - 0.16);
      }
    },
  };
})();

addEventListener("keydown", (e) => {
  const k = Light.keys.find((k) => k.code === e.code);
  if (k && !e.repeat) k.hit = performance.now() / 1000;
}, true);
