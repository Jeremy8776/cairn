// The dial's own screen, drawn large. It shows what a menu or the screensaver would show, close to
// the real thing, in the colour the dial has.
"use strict";

const Face = (() => {
  const canvas = $("face"), pen = canvas.getContext("2d");
  const INK = "#f2f3f3", QUIET = "#a9aeb2", RING = "#33373a", FONT = 'Bahnschrift, "Segoe UI", sans-serif';
  const FIGURES = { cpu: ["Processor", "%"], gpu: ["Graphics", "%"], ram: ["Memory", "%"], disk: ["Disk", "%"], volume: ["Volume", "%"] };
  let shown = null, now = {}, picture = null, address = null, loud = 0;
  // Left alone it shows one of our dashes while the dial has them, and the clock otherwise.
  const view = () => {
    const name = shown ?? (now.figures.dash ? "dash" : "clock");
    return name === "figures" && now.figures.dash ? "dash" : name;
  };

  function size() {
    const across = Math.round(parseFloat(getComputedStyle(document.documentElement).getPropertyValue("--stage")) * 0.82);
    canvas.style.width = canvas.style.height = across + "px";
    canvas.width = canvas.height = Math.round(across * (devicePixelRatio || 1));
    redraw();
  }
  function line(angle, from, to, wide) {
    pen.lineWidth = wide;
    pen.beginPath();
    pen.moveTo(Math.sin(angle) * from, -Math.cos(angle) * from);
    pen.lineTo(Math.sin(angle) * to, -Math.cos(angle) * to);
    pen.stroke();
  }
  function text(words, y, high, colour = INK, weight = 300) {
    const font = (px) => `${weight} ${px}px ${FONT}`;
    pen.font = font(high);
    pen.font = font(Math.min(high, high * 1.5 / Math.max(0.01, pen.measureText(words).width)));
    pen.fillStyle = colour;
    pen.fillText(words, 0, y);
  }
  const words = (large, small) => { text(large, -0.04, 0.5); text(small, 0.36, 0.14, QUIET, 400); };
  function level(value) {
    pen.lineWidth = 0.05;
    for (const [colour, part] of [[RING, 1], [now.color, value]]) {
      pen.strokeStyle = colour;
      pen.beginPath();
      pen.arc(0, 0, 0.82, 2.36, 2.36 + 4.71 * part);
      pen.stroke();
    }
  }
  function hands() {
    const d = new Date(), minutes = d.getMinutes() + d.getSeconds() / 60;
    pen.strokeStyle = INK;
    for (let i = 0; i < 60; i++) line(i * Math.PI / 30, i % 5 ? 0.88 : 0.8, 0.92, i % 5 ? 0.008 : 0.02);
    line((d.getHours() % 12 + minutes / 60) * Math.PI / 6, -0.1, 0.46, 0.05);
    line(minutes * Math.PI / 30, -0.1, 0.72, 0.032);
    pen.strokeStyle = now.color;
    line(d.getSeconds() * Math.PI / 30, -0.14, 0.78, 0.012);
  }
  const VIEWS = {
    clock: () => now.digital ? words(clockTime(now.twelve), new Date().toLocaleDateString("en-GB", { weekday: "long" })) : hands(),
    profile: () => words(String(now.profile), now.profileName),
    lighting: () => { text(now.lighting, -0.02, 0.3); text("Lighting", 0.36, 0.14, QUIET, 400); },
    brightness: () => { level(now.brightness / 100); words(now.brightness + "%", "Brightness"); },
    dash: () => Dashes.draw(pen, loud ? DATA.dashes.volume : now.dash, now.figures.dash, 0.975),
    figures: () => figure("cpu"),
    network: () => words(String(now.figures.network ?? "-"), "MB/s"),
    actions: () => words(String(now.figures.actions ?? "-"), "keys a minute"),
    timer: () => words(now.count, "Timer"),
    stopwatch: () => words("00:00", "Stopwatch"),
    custom: () => {
      if (!picture) return text("Your picture", 0, 0.16, QUIET, 400);
      pen.save();
      pen.beginPath();
      pen.arc(0, 0, 0.955, 0, 7);
      pen.clip();
      const wide = Math.max(1.91, 1.91 * picture.width / picture.height), high = wide * picture.height / picture.width;
      pen.drawImage(picture, -wide / 2, -high / 2, wide, high);
      pen.restore();
    },
  };
  function figure(id) {
    const [name, unit] = FIGURES[id], value = now.figures[id];
    level((value ?? 0) / 100);
    words(value === null || value === undefined ? "-" : value + unit, name);
  }
  function draw() {
    const r = canvas.width / 2;
    pen.setTransform(r, 0, 0, r, r, r);
    pen.textAlign = "center";
    pen.textBaseline = "middle";
    for (const [colour, across] of [["#8d9397", 1], ["#000000", 0.975]]) {
      pen.fillStyle = colour;
      pen.beginPath();
      pen.arc(0, 0, across, 0, 7);
      pen.fill();
    }
    const what = view();
    if (what in VIEWS) VIEWS[what](); else figure(what);
  }
  // The dial shows the volume while it is turned and for a moment after. Here any change of it does that.
  function louder() {
    clearTimeout(loud);
    loud = setTimeout(() => { loud = 0; redraw(); }, DATA.dashes.hold);
  }
  const redraw = Frames.add({ every: 120, shown: () => !$("dial-stage").hidden, moves: () => view() === "clock" && !now.digital || view() === "dash" && !loud && Dashes.moves(now.dash), draw });
  addEventListener("resize", size);

  return {
    size,
    // What the views read: `color`, `digital`, `twelve`, `profile`, `profileName`, `lighting`,
    // `brightness`, `figures`, `count`, `picture`, and the board of a `dash`.
    set(change) {
      const before = now.figures?.volume, after = change.figures?.volume;
      if (typeof before === "number" && typeof after === "number" && before !== after) louder();
      now = { ...now, ...change };
      if ("picture" in change && change.picture !== address) {
        address = change.picture;
        picture = null;
        if (address) {
          const image = new Image();
          image.onload = () => { picture = image; redraw(); };
          image.src = address;
        }
      }
      redraw();
    },
    // Shows something else for a moment, or what it shows by itself again.
    view(name = null) { shown = name; redraw(); },
  };
})();
