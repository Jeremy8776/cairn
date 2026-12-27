// Our dashes, drawn as the dial draws them: from a board like the one it gets, see firmware/README.md. Each
// dash comes with a board of its own. Only a new kind of item needs work here and in firmware/dash.c.
"use strict";

const Dashes = (() => {
  const bytes = (hex) => Uint8Array.from(hex.match(/../g) ?? [], (two) => parseInt(two, 16));
  const sample = bytes(DATA.dashes.sample);
  let board = null, signs = null;
  const LENGTH = 0x106, STARTS = 0x108, ITEMS = 0x110, ITEM = 12;
  const HEAT = 1, HIDDEN = 1000, WIDE = 240, HIGH = 204, STEP = 4;
  const FILM = 4, { shapes, turn, slow } = DATA.dashes.film, LETTERS = 28, FRAME = 384, TONE = 512;
  const store = Uint8Array.from(atob(DATA.dashes.film.store), (c) => c.charCodeAt(0));
  let still = true; // the figure faces you and does not turn
  const word = (at) => board[at] | board[at + 1] << 8;
  // The screen has 5 bits for red and blue, and 6 for green.
  const parts = (c) => [(c >> 11) * 255 / 31, (c >> 5 & 63) * 255 / 63, (c & 31) * 255 / 31].map(Math.round);
  const css = (c) => `rgb(${parts(c)})`;
  const heat = (value) => Math.min(29, 6 + (value >> 1)) << 11 | Math.min(44, 104 - value) << 5 | 7;

  // The boards in use, by their bytes as text, each with its signs. A dash that is being dragged makes many.
  const boards = new Map();
  function open(look) {
    if (!boards.has(look)) {
      if (boards.size >= 60) boards.delete(boards.keys().next().value);
      boards.set(look, { board: bytes(look), signs: new Map() });
    }
    ({ board, signs } = boards.get(look));
  }

  // Signs have two bits for each pixel. Each one is made once for each colour.
  function sign(at, wide, high, colour) {
    const id = `${at} ${wide} ${colour}`;
    if (!signs.has(id)) {
      const canvas = make("canvas", { width: wide, height: high }), pen = canvas.getContext("2d"), image = pen.createImageData(wide, high);
      for (let i = 0; i < wide * high; i++) image.data.set([...parts(colour), (board[at + (i >> 2)] >> (i & 3) * 2 & 3) * 85], i * 4);
      pen.putImageData(image, 0, 0);
      signs.set(id, canvas);
    }
    return signs.get(id);
  }

  // The figure turns here by itself and in one tone, as the program does not send every picture of it.
  function picture() {
    const s = shapes.find((s) => s.name === state?.dashes.shape) ?? shapes[0];
    const at = still || Frames.still() ? 0 : Math.floor(performance.now() / 1000 * slow % 1 * turn);
    return { frame: (s.frame + at % s.frames) * FRAME, tone: (s.tone + 5) * TONE };
  }
  const reel = make("canvas");

  const KINDS = [
    function bar(pen, { x, y, wide, high, value, on, off }) {
      pen.fillStyle = css(off);
      pen.fillRect(x, y, wide, high);
      pen.fillStyle = css(on);
      pen.fillRect(x, y, value > 100 ? 0 : wide * value / 100, high);
    },
    function label(pen, { kind, x, y, wide, high, value, on, data }) {
      const places = kind >> 3 & 3, stands = kind >> 5 & 3, size = kind >> 7 ? 2 : 1, one = Math.ceil(wide * high / 4);
      // The dial draws the empty part of a sign too.
      pen.fillStyle = "#000";
      pen.fillRect(x, y, wide * size * (places || 1), high * size);
      if (places && value >= HIDDEN) return;
      let digits = places ? String(value % 10 ** places) : "0";
      if (stands === 3) digits = digits.padStart(places, "0"); else x += (places ? places - digits.length : 0) * wide * size * stands / 2;
      [...digits].forEach((d, n) => pen.drawImage(sign(data + d * one, wide, high, on), x + n * wide * size, y, wide * size, high * size));
    },
    function graph(pen, { x, y, wide, high, value, on, off, data }) {
      const steps = board[LENGTH], from = data & 255, apart = data >> 8, bottom = y + high;
      const line = new Path2D();
      for (let back = 0; back * STEP <= wide; back++) line.lineTo(x + wide - back * STEP, bottom - board[from + (value - back + steps) % steps * apart] * high / 100);
      const under = new Path2D(line);
      under.lineTo(x, bottom);
      under.lineTo(x + wide, bottom);
      pen.save();
      pen.beginPath();
      pen.rect(x, y, wide, high);
      pen.clip();
      pen.fillStyle = "#000";
      pen.fillRect(x, y, wide, high);
      pen.fillStyle = css(off);
      pen.fill(under);
      pen.fillRect(x, bottom - 1, wide, 1);
      pen.strokeStyle = css(on);
      pen.lineWidth = 2;
      pen.stroke(line);
      pen.restore();
    },
    function ring(pen, { x, y, wide: outer, high: inner, value, on, off }) {
      pen.lineWidth = outer - inner;
      for (const [colour, part] of [[off, 1], [on, value > 100 ? 0 : value / 100]]) {
        pen.strokeStyle = css(colour);
        pen.beginPath();
        pen.arc(x, y, (outer + inner) / 2, Math.PI * 0.75, Math.PI * (0.75 + 1.5 * part));
        if (part) pen.stroke();
      }
    },
    function film(pen, { x, y, wide, high }) {
      const { frame, tone } = picture(), small = reel.getContext("2d"), image = small.createImageData(wide, high);
      [reel.width, reel.height] = [wide, high];
      for (let i = 0; i < wide * high; i++) {
        const across = i % wide, down = Math.floor(i / wide), nth = Math.floor(across / 6);
        const letter = store[frame + (down >> 3) * 16 + (nth >> 1)] >> (nth & 1) * 4 & 15, at = tone + (down & 7) * 64 + letter * 4;
        const on = nth < LETTERS && store[at + 2] >> across % 6 & 1;
        image.data.set([...(on ? parts(store[at] | store[at + 1] << 8) : [0, 0, 0]), 255], i * 4);
      }
      small.putImageData(image, 0, 0);
      pen.drawImage(reel, x, y);
    },
  ];

  const items = () => Array.from({ length: board[STARTS + 1] - board[STARTS] }, (_, n) => ITEMS + (board[STARTS] + n) * ITEM);

  return {
    // Whether there is a figure on it that turns.
    moves(look) {
      if (!look || Frames.still()) return false;
      open(look);
      return items().some((at) => board[at] === FILM);
    },
    // Draws a dash on a pen that has the middle of the glass at 0, 0 and its edge at `edge`. `look` is its
    // board and `now` the figures, or nothing for made-up ones. With `awake` a timer that does not run and
    // Claude's name show as well, with made-up figures, and a figure
    // stands still.
    draw(pen, look, now, edge, awake = false) {
      if (!look) return;
      open(look);
      still = awake;
      board.set(now ? bytes(now) : sample);
      const asleep = awake && now ? DATA.dashes.asleep.filter(([tells]) => word(tells * 2) >= HIDDEN) : [];
      for (const [, id] of asleep) board.set(sample.subarray(id * 2, id * 2 + 2), id * 2);
      pen.save();
      pen.beginPath();
      pen.arc(0, 0, edge, 0, 7);
      pen.clip();
      pen.scale(edge / (WIDE / 2), edge / (WIDE / 2));
      pen.translate(-WIDE / 2, -WIDE / 2);
      pen.beginPath();
      pen.rect(0, 0, WIDE, HIGH);
      pen.clip();
      pen.imageSmoothingQuality = "high";
      for (const at of items()) {
        const [kind, x, y, wide, high, id] = board.subarray(at, at + 6), value = word(id * 2), on = word(at + 6);
        KINDS[kind & 7]?.(pen, { kind, x, y, wide, high, value, on: on === HEAT ? heat(Math.min(100, value)) : on, off: word(at + 8), data: word(at + 10) });
      }
      pen.restore();
    },
  };
})();
