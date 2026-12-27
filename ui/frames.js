// One clock for everything that is drawn: the keyboard, the small keyboards and the dial. A painter
// is asked to draw when it is stale or while it moves, and nothing runs when nothing moves.
"use strict";

const Frames = (() => {
  const still = matchMedia("(prefers-reduced-motion: reduce)");
  const painters = [];
  let queued = 0;

  function frame(now) {
    queued = 0;
    let more = false;
    for (const p of painters) {
      if (!p.shown()) continue;
      const moving = p.moves(still.matches);
      if (p.stale || moving && now - p.last >= p.every) {
        [p.last, p.stale] = [now, false];
        p.draw(still.matches ? 1 : now / 1000);
      }
      more ||= moving;
    }
    if (more) wake();
  }
  function wake() {
    if (!queued && !document.hidden) queued = requestAnimationFrame(frame);
  }
  const all = () => { for (const p of painters) p.stale = true; wake(); };
  still.addEventListener("change", all);
  document.addEventListener("visibilitychange", all);

  return {
    wake,
    // Whether the person wants no movement.
    still: () => still.matches,
    // `every` is in ms. Returns what to call when the painter's own picture is out of date.
    add(painter) {
      const p = { last: 0, stale: true, ...painter };
      painters.push(p);
      return () => { p.stale = true; wake(); };
    },
  };
})();
