// A small editor for the pictures on the display keys and the dial: a background, a symbol and text,
// drawn on a canvas of exactly the size of the screen. Symbols come from the icon font in Windows.
"use strict";

const SYMBOLS = { Play: "E768", Pause: "E769", Stop: "E71A", Next: "E893", Previous: "E892", Mute: "E74F", Volume: "E767",
  Microphone: "E720", Headphones: "E7F6", Camera: "E722", Video: "E714", Chat: "E8BD", Phone: "E717", Mail: "E715",
  Globe: "E774", Folder: "E8B7", Document: "E8A5", Home: "E80F", Search: "E721", Settings: "E713", Calculator: "E8EF",
  Calendar: "E787", Clock: "E823", Lock: "E72E", Power: "E7E8", Moon: "E708", Sun: "E706", Light: "EA80", Game: "E7FC",
  Keyboard: "E765", Screen: "E7F4", Code: "E943", Prompt: "E756", Cut: "E8C6", Copy: "E8C8", Paste: "E77F", Save: "E74E",
  Undo: "E7A7", Redo: "E7A6", Colours: "E790", Brush: "E771", Eraser: "E75C", Edit: "E70F", Delete: "E74D", Add: "E710",
  Tick: "E73E", Cross: "E711", Refresh: "E72C", Share: "E72D", Download: "E896", Upload: "E898", Pin: "E718", Flag: "E7C1",
  Heart: "EB51", Star: "E735" };
const glyph = (code) => String.fromCharCode(parseInt(code, 16));

// [w, h] is the screen's size, and `zoom` how much larger it is shown here. `drawn` hears of the
// canvas whenever it changes, and whether it differs from what the keyboard has.
function pictureEditor([w, h], zoom, drawn = () => {}) {
  let screen = null, where = "", base = null, dirty = false, loading = 0;
  let picked = "", ink = "#ffffff", back = "#000000";
  const canvas = make("canvas", { width: w, height: h, className: "picture", ariaLabel: "The picture as it will look" });
  canvas.setAttribute("role", "img");
  canvas.style.width = w * zoom + "px";
  const pen = canvas.getContext("2d", { willReadFrequently: true });
  const symbols = radioGroup("Symbol", { className: "symbols" });
  const pick = (code) => { picked = code; symbols.show(code); change(); };
  symbols.append(...[["None", ""], ...Object.entries(SYMBOLS)].map(([name, code]) => {
    const b = choice(code, code && glyph(code), pick, "symbol");
    b.ariaLabel = b.dataset.tip = name;
    return b;
  }));
  symbols.firstChild.textContent = "None";
  const text = make("input", { type: "text", className: "text", maxLength: 24, ariaLabel: "Text", oninput: () => change() });
  const size = slider("Size", [20, 100, 5], () => change());
  const inkField = colourField("Colour", { moved: (v) => { ink = v; change(); }, done: (v) => { ink = v; change(); } });
  const backField = colourField("Background", { moved: (v) => { back = v; change(); }, done: (v) => { back = v; change(); } });
  const save = button("Send to the keyboard", () => {
    dirty = false;
    send("picture", { screen, image: canvas.toDataURL("image/png") });
    draw();
  }, { className: "act main" });
  const file = button("From a file...", () => send("open-picture", { screen }));
  const again = button("Start again", () => { base = null; reset(); change(); });

  function reset() {
    [text.value, picked, ink, back] = ["", "", "#ffffff", "#000000"];
    size.show(50);
    symbols.show("");
    inkField.show(ink);
    backField.show(back);
  }
  function change() {
    dirty = true;
    draw();
  }
  function draw() {
    pen.fillStyle = back;
    pen.fillRect(0, 0, w, h);
    if (base) pen.drawImage(base, 0, 0, w, h);
    pen.fillStyle = ink;
    pen.textAlign = "center";
    pen.textBaseline = "middle";
    const words = text.value.trim(), scale = size.value / 100;
    if (picked) {
      pen.font = `${h * scale * (words ? 0.75 : 0.95)}px "Segoe Fluent Icons", "Segoe MDL2 Assets"`;
      pen.fillText(glyph(picked), w / 2, words ? h * 0.38 : h / 2);
    }
    if (words) {
      // As large as asked for, or as large as fits.
      const wanted = h * scale * (picked ? 0.42 : 0.6);
      const font = (px) => `600 ${px}px Bahnschrift, "Segoe UI", sans-serif`;
      pen.font = font(wanted);
      pen.font = font(Math.min(wanted, wanted * (w - 6) / pen.measureText(words).width));
      pen.fillText(words, w / 2, picked ? h * 0.82 : h / 2 + 1);
    }
    save.disabled = !dirty;
    drawn(canvas, dirty);
  }
  function load(address, then) {
    const ticket = ++loading;
    if (!address) { base = null; then(); return; }
    const image = new Image();
    image.onload = () => { if (ticket === loading) { base = image; then(); } };
    image.src = address;
  }
  reset();
  return {
    body: make("div", { className: "editor" }, canvas, make("div", { className: "settings" },
      setting("Text", text), setting("Size", size), setting("Colour", inkField), setting("Background", backField)), symbols),
    actions: [save, file, again],
    // Shows what is on a screen, unless there is unsent work on that same screen. Each profile has
    // its own pictures on the display keys.
    show(next, address, profile = 0) {
      const there = `${profile}/${next}`;
      if (there === where && dirty) return;
      // After sending, the picture that comes back already has the symbol and text in it.
      reset();
      [screen, where, dirty] = [next, there, false];
      load(address, draw);
    },
    useImage(on, address) { if (on === screen) load(address, change); },
  };
}
