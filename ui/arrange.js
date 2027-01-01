// Dragging the small dials in the sheet with all dashes: into another order, onto the dial or off it. The
// others make room on the way, and nothing is sent before it is let go. The same can be done with the
// buttons under them. Those that are not on the dial have no order of their own.
"use strict";

let lifted = null; // { b: the button, host: where it was pressed, grab: where on it, at: how far it is moved, moving }

const corner = () => { const r = lifted.b.getBoundingClientRect(); return [r.left - lifted.at[0], r.top - lifted.at[1]]; };
// Whether the program would take it there: all of them have to fit, and one has to stay.
const mayGo = (host, l) => host === onDial ? l.on || !l.why : !l.on || onNow().length > 1;

// Puts it among the others where the pointer is, by the nearest place.
function makeRoom(x, y) {
  const { b } = lifted, split = (onDial.getBoundingClientRect().bottom + offDial.getBoundingClientRect().top) / 2;
  const host = offDial.hidden || y < split ? onDial : offDial;
  if (!mayGo(host, lookOf(b.dataset.value))) return;
  if (b.parentElement !== host) host.append(b);
  if (host === offDial) return;
  const far = (e) => {
    const r = e.getBoundingClientRect(), [left, top] = e === b ? corner() : [r.left, r.top];
    return Math.hypot(left + r.width / 2 - x, top + r.height / 2 - y);
  };
  const all = radios(onDial), nearest = all.reduce((a, e) => far(e) < far(a) ? e : a, b);
  if (nearest !== b) nearest[all.indexOf(b) < all.indexOf(nearest) ? "after" : "before"](b);
}
// Under the pointer, but never outside the two groups, or the sheet would begin to scroll.
function follow(x, y) {
  const { b, grab } = lifted, [left, top] = corner(), r = b.getBoundingClientRect();
  const room = onDial.getBoundingClientRect(), last = (offDial.hidden ? onDial : offDial).getBoundingClientRect();
  const to = [Math.max(room.left, Math.min(x - grab[0], room.right - r.width)), Math.max(room.top, Math.min(y - grab[1], last.bottom - r.height))];
  lifted.at = [to[0] - left, to[1] - top];
  b.style.translate = lifted.at.map((v) => v + "px").join(" ");
}
function letGo(keep) {
  if (!lifted) return;
  const { b, moving } = lifted, shown = radios(onDial).map((e) => e.dataset.value);
  lifted = null;
  if (!moving) return;
  b.classList.remove("lifted");
  b.style.translate = "";
  // The answer to what is sent draws them again.
  if (keep && !same(shown, onNow())) { b.focus(); sendDashes({ shown }); } else drawGallery();
}

for (const host of [onDial, offDial]) {
  host.addEventListener("pointerdown", (e) => {
    const b = e.target.closest("[role=radio]");
    if (!b || e.button || lifted) return;
    const r = b.getBoundingClientRect();
    lifted = { b, host, grab: [e.clientX - r.left, e.clientY - r.top], from: [e.clientX, e.clientY], at: [0, 0], moving: false };
  });
  host.addEventListener("pointermove", (e) => {
    if (!lifted) return;
    if (!lifted.moving) {
      if (!e.buttons || !lifted.b.isConnected) { lifted = null; return; } // let go somewhere else, or drawn again
      if (Math.hypot(e.clientX - lifted.from[0], e.clientY - lifted.from[1]) < 5) return;
      lifted.moving = true;
      lifted.b.classList.add("lifted");
      chooseDash(lifted.b.dataset.value);
      try { lifted.host.setPointerCapture(e.pointerId); } catch { /* a made-up pointer in the check */ }
    }
    makeRoom(e.clientX, e.clientY);
    follow(e.clientX, e.clientY);
  });
  host.addEventListener("pointerup", () => letGo(true));
  for (const type of ["pointercancel", "lostpointercapture"]) host.addEventListener(type, () => letGo(false));
}
