// Run by `cargo run --example window -- check`. Goes through the four tabs and the three sheets, uses
// every control that asks the program for something, and reports what is cut off, unnamed or drawn by
// the browser.
(async () => {
  const wait = (ms) => new Promise((r) => setTimeout(r, ms));
  const out = new Set();
  window.found = { toJSON: () => [...out] }; // for when it stops half way
  const all = (what, from = document) => [...from.querySelectorAll(what)];
  const one = (what, from = document) => from.querySelector(what);
  const front = () => all("dialog").at(-1);
  const fits = (e) => { const r = e.getBoundingClientRect(); return r.width > 0 && r.left >= 0 && r.top >= 0 && r.right <= innerWidth && r.bottom <= innerHeight; };
  const expect = (ok, problem) => { if (!ok) out.add(problem); };
  const NAMED = "button, select, input, textarea";
  const seen = (e) => e.getBoundingClientRect().width > 0;

  // Nothing may be cut off, stick out, have no name, or lie over the row beside it.
  const measure = (where) => {
    const panel = front() ?? one("main");
    expect(panel.scrollWidth <= panel.clientWidth + 1, where + ": too wide by " + (panel.scrollWidth - panel.clientWidth));
    if (front()) expect(fits(front()), where + ": the sheet is not inside the window");
    const roots = front() ? [front()] : [one("#bar"), one("#stage"), panel];
    for (const e of roots.flatMap((r) => all(NAMED + ", output, small, p, b, label, .seg", r)).filter(seen)) {
      const r = e.getBoundingClientRect(), style = getComputedStyle(e);
      const shortened = style.textOverflow === "ellipsis" || ["SELECT", "INPUT", "TEXTAREA"].includes(e.tagName) || style.display === "inline";
      if (r.right > innerWidth + 1 || r.left < -1 || !shortened && e.scrollWidth > e.clientWidth + 1) out.add(`${where}: cut off: ${e.textContent.trim().slice(0, 40) || e.id || e.ariaLabel}`);
      if (e.matches(NAMED) && !(e.ariaLabel || e.textContent.trim() || e.labels?.[0]?.textContent.trim())) out.add(`${where}: no name: ${e.id || e.outerHTML.slice(0, 80)}`);
      if (e.matches("input[type=checkbox], input[type=range], select") && !["none", "base-select"].includes(style.appearance)) out.add(`${where}: in the browser's own style: ${e.id || e.ariaLabel}`);
    }
    // The foot stays in sight and never covers a control for good, so the page has to end above it.
    for (const e of roots.flatMap((r) => all(".head, .item", r)).filter(seen)) {
      const inner = [...e.children].filter(seen).map((c) => c.getBoundingClientRect());
      inner.forEach((a, n) => { for (const b of inner.slice(n + 1)) if (a.left < b.right - 1 && b.left < a.right - 1 && a.top < b.bottom - 1 && b.top < a.bottom - 1) out.add(`${where}: overlap in ${e.textContent.slice(0, 40)}`); });
    }
  };
  const press = (named, from = front() ?? document) => {
    const b = all("button", from).find((b) => (b.textContent.trim() === named || b.ariaLabel === named) && seen(b));
    if (!b) out.add("there is no button " + named); else if (b.disabled) out.add("cannot press " + named); else b.click();
    return wait(50);
  };
  const tab = async (id) => { $("tab-" + id).click(); await wait(60); measure(id); };
  const set = (e, value) => { e.value = value; e.dispatchEvent(new Event("input", { bubbles: true })); e.dispatchEvent(new Event("change", { bubbles: true })); return wait(50); };
  const closeSheet = async () => { await press(all("button", front()).some((b) => b.textContent === "Done") ? "Done" : "Close"); expect(!front(), "a sheet did not close"); };

  // The sheet with all dashes, and the one that changes a dash.
  const dashSheets = async () => {
    const on = () => state.dashes.looks.filter((l) => l.on).map((l) => l.name).join();
    const choose = async (name) => { all(".gallery button", front()).find((b) => b.textContent === name).click(); await wait(40); };
    const drag = async ([x, y], [to_x, to_y]) => {
      const r = $("draft-dial").getBoundingClientRect(), at = (type, x, y) => $("draft-dial").dispatchEvent(new PointerEvent(type, { clientX: r.left + x * r.width / 240, clientY: r.top + y * r.height / 240, pointerId: 1, button: 0, bubbles: true }));
      at("pointerdown", x, y); at("pointermove", (x + to_x) / 2, (y + to_y) / 2); at("pointermove", to_x, to_y); at("pointerup", to_x, to_y);
      await wait(120);
    };
    const problem = () => $("draft-save")?.disabled ? $("draft-note").textContent : "";
    const cut = all(".seg button", $("dashes")).filter((b) => b.scrollWidth > b.clientWidth).map((b) => b.textContent);
    expect(!cut.length, `the names of dashes are cut off: ${cut}`);
    await press("Change...", $("dashes"));
    measure("Dashes");
    await choose("Rings");
    await press("Earlier");
    expect(on() === "Overview,Rings,Load,Processor", "the order did not change: " + on());
    await press("Later");
    await choose("Processor");
    await press("Make first");
    expect(on() === "Processor,Overview,Load,Rings", "Processor did not become the first: " + on());
    expect(all("#dash-acts button").find((b) => b.textContent === "Make first").disabled, "the first one can be made first");
    measure("Dashes, another one first");
    for (let n = 0; n < 3; n++) await press("Later");
    expect(on() === "Overview,Load,Rings,Processor", "the order did not come back: " + on());
    // The same by dragging: into another order, off the dial and back, and one that does not fit.
    const small = (name) => all(".gallery button", front()).find((b) => b.textContent === name);
    const middle = (e) => { const r = e.getBoundingClientRect(); return [r.left + r.width / 2, r.top + r.height / 2]; };
    const carry = async (name, to, held = () => {}) => {
      const b = small(name), from = b.parentElement, [x, y] = middle(b), [to_x, to_y] = to();
      const at = (type, clientX, clientY, on = from) => on.dispatchEvent(new PointerEvent(type, { clientX, clientY, pointerId: 1, button: 0, buttons: type === "pointerup" ? 0 : 1, bubbles: true }));
      at("pointerdown", x, y, b); at("pointermove", (x + to_x) / 2, (y + to_y) / 2); at("pointermove", to_x, to_y);
      held(middle(b), [to_x, to_y]);
      at("pointerup", to_x, to_y);
      await wait(60);
      expect(!one(".lifted") && !all(".gallery button").some((b) => b.style.translate), name + " was not put down");
    };
    await carry("Processor", () => middle(small("Overview")), ([x, y], [to_x, to_y]) => {
      expect(Math.hypot(x - to_x, y - to_y) < 12, `the small dial is not under the pointer: ${[x, y, to_x, to_y].map(Math.round)}`);
      measure("Dashes, while one is dragged");
    });
    expect(on() === "Processor,Overview,Load,Rings", "dragging to the front did not work: " + on());
    await carry("Processor", () => middle(small("Load")));
    expect(on() === "Overview,Load,Processor,Rings", "dragging to the middle did not work: " + on());
    await carry("Processor", () => middle(small("Rings")));
    await carry("Rings", () => middle(small("Studio")));
    expect(on() === "Overview,Load,Processor", "dragging off the dial did not work: " + on());
    await carry("Rings", () => middle(small("Processor")));
    expect(on() === "Overview,Load,Rings,Processor", "dragging onto the dial did not work: " + on());
    await carry("Studio", () => middle(small("Overview")));
    expect(on() === "Overview,Load,Rings,Processor" && small("Studio").parentElement === offDial, "a dash that does not fit was dragged onto the dial: " + on());
    await choose("Studio");
    expect(one("#dash-why").textContent.includes("bytes more than the dial has"), "a dash that does not fit is not refused: " + one("#dash-why").textContent);
    await choose("Rings");
    await press("Take off the dial");
    await press("Put on the dial");
    expect(on() === "Overview,Load,Processor,Rings", "Rings did not come back: " + on());
    // Load has the most items, so without it there is room for one of everything.
    await choose("Load");
    await press("Take off the dial");

    // A new one, with one of everything.
    await press("New dash...");
    measure("New dash, empty");
    expect(problem(), "an empty dash can be saved");
    expect(!all("button", front()).some((b) => b.ariaLabel === "Add figure" && seen(b)), "a figure is offered before the dial has them");
    for (const kind of Object.keys(ITEM_KINDS).filter((k) => k !== "film")) { await press("Add " + kind); await wait(60); measure("New dash, " + kind); }
    expect(sketch.parts.length === 7 && drafted.rooms.length === 7, "not everything was added: " + JSON.stringify(sketch.parts));
    for (let n = 0; n < 7; n++) {
      await set(one("select[aria-label=Item]", front()), n);
      const p = sketch.parts[n], values = one("select[aria-label=Shows]", front());
      for (const o of values ? [...values.options] : []) { await set(one("select[aria-label=Shows]", front()), o.value); await wait(20); expect(!drafted.problem, `${partName(p)}: ${drafted.problem}`); }
      for (const b of all("#part input[type=range]")) { b.value = +b.value + (+b.step || 1); b.dispatchEvent(new Event("input", { bubbles: true })); }
      for (const b of all("#part .seg button")) b.click();
      await wait(60);
      measure("Changing a " + p.kind);
    }
    await wait(120);
    expect(!problem(), "what the controls made is refused: " + problem());
    // Dragging, the arrow keys, and the edge of the glass.
    await set(one("select[aria-label=Item]", front()), 6);
    const claude = sketch.parts[6], [left, top] = drafted.rooms[6];
    await drag([left + 5, top + 5], [left + 5, top - 5]);
    expect(claude.y === top - 10, `dragged to ${claude.y} and not ${top - 10}`);
    $("draft-dial").dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowDown", shiftKey: true, bubbles: true }));
    expect(claude.y === top, "the arrow keys do not move an item");
    await wait(120);
    await drag([left + 5, top + 5], [8, 8]);
    expect(problem().includes("outside the round glass"), "an item outside the glass is not refused: " + problem());
    measure("Outside the glass");
    await press("Remove this item");
    await press("Copy this item");
    await wait(120);
    await press("Remove this item");
    // A label with words of one's own, in a colour of one's own.
    await set(one("select[aria-label=Item]", front()), 1);
    await set(one("#part input[aria-label=Text]"), "");
    await wait(120);
    expect(problem().includes("no text"), "an empty label is not refused");
    await set(one("#part input[aria-label=Text]"), "Hey, Joe!");
    one("#part .colour").click();
    await wait(40);
    expect(fits($("mixer")), "the colours of an item are not inside the window");
    one(".swatch[aria-label=Red]", $("mixer")).click();
    $("mixer").hidePopover();
    expect(same(sketch.parts[1].colour, [255, 30, 30]), "the label did not get its colour");
    await set($("draft-name"), "Load");
    await wait(120);
    expect(problem().includes("already"), "a name that is taken is not refused");
    await set($("draft-name"), "A long name for mine");
    await wait(120);
    measure("New dash, complete");
    await press("Close");
    expect(front()?.matches(".question"), "an unsaved dash is left without a question");
    await press("Cancel");
    await press("Save dash");
    await wait(80);
    expect(all("dialog").length === 1 && state.dashes.looks.some((l) => l.own && l.name === "A long name for mine"), "the dash was not saved: " + problem());
    measure("Dashes, with a new one");
    await press("Put on the dial");
    expect(on().endsWith("A long name for mine"), "it did not go on the dial: " + one("#dash-why").textContent);
    measure("Dashes, one of one's own on the dial");

    // Changed while it is on the dial, copied, and deleted.
    await press("Change...");
    await wait(80);
    expect($("draft-note").textContent.includes("bytes free"), "it does not say what room is left: " + $("draft-note").textContent);
    await set($("draft-name"), "Mine");
    await wait(80);
    await press("Save dash");
    await wait(80);
    expect(on() === "Overview,Processor,Rings,Mine", "the new name did not go along: " + on());
    await choose("Time");
    await press("Copy...");
    await wait(80);
    measure("A copy of Time");
    await press("Save dash");
    await wait(80);
    expect(state.dashes.looks.some((l) => l.own && l.name === "Time 2" && !l.on), "the copy was not kept");
    await choose("Mine");
    await press("Delete...");
    await press("Delete it");
    expect(on() === "Overview,Processor,Rings", "it was not deleted: " + on());
    await press("Back to Cairn's own");
    expect(on() === state.dashes.first.join(), "Cairn's own did not come back: " + on());
    await closeSheet();
  };

  // The figures go to the dial, the spinner comes with them, and the dial's own picture has to give way.
  const spinner = async () => {
    const names = () => state.dashes.looks.filter((l) => l.on).map((l) => l.name).join();
    expect(!state.dashes.looks.some((l) => l.name === "Spinner"), "the spinner is offered before the dial has the figures");
    await press("Send the figures...");
    measure("Sending the figures?");
    await press("Send them");
    expect(names() === "Overview,Load,Spinner,Processor", "the spinner did not come: " + names());
    await press("Spinner", $("dial"));
    measure("Spinner");
    // By many pixels: two drawings of the same thing can differ by a few.
    const dots = () => $("face").getContext("2d").getImageData(0, 0, $("face").width, $("face").height).data;
    const differ = (a, b) => a.reduce((n, v, i) => n + (Math.abs(v - b[i]) > 60), 0) > 1500;
    const drawn = [];
    for (const { name } of DATA.dashes.film.shapes) { await press(name, $("dashes")); expect(state.dashes.shape === name, "the figure did not stay: " + name); drawn.push(dots()); }
    expect(drawn.every((a, i) => drawn.every((b, j) => i === j || differ(a, b))), "two figures look the same");
    const before = dots();
    await wait(700);
    expect(Frames.still() || differ(before, dots()), "the figure does not turn");
    // A copy with something more on it. The figure itself cannot be moved or doubled.
    await press("Change...", $("dashes"));
    measure("Dashes, with the spinner");
    all(".gallery button", front()).find((b) => b.textContent === "Spinner").click();
    await press("Copy...");
    await wait(100);
    await set(one("select[aria-label=Item]", front()), 1);
    measure("A figure in the editor");
    expect(copyPart.disabled && all("#draft .add").at(-1).disabled && !one("#part input"), "a figure can be doubled or moved");
    $("draft-dial").dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowDown", bubbles: true }));
    expect(same(sketch.parts[1], { kind: "film" }), "a figure has moved: " + JSON.stringify(sketch.parts[1]));
    await press("Remove this item");
    await press("Add figure");
    await wait(100);
    await press("Save dash");
    await wait(80);
    expect(state.dashes.looks.some((l) => l.own && l.name === "Spinner 2"), "the copy was not kept");
    await closeSheet();
    await press("Dashes", $("dial"));
    expect(!seen($("dial-picture")) && ownPicture.note.textContent.includes("taken its place"), "the dial's own picture does not give way");
    measure("Dial without dashes, with the figures");
    await press("Dashes", $("dial"));
  };

  expect(CSS.supports("appearance", "base-select"), "this WebView2 shows the lists in its own style");

  // The page can hear of a new size a little later than the window does.
  const sized = () => Math.abs(innerWidth * devicePixelRatio - window.wanted) < 2;
  for (let n = 0; n < 100 && !sized(); n++) await wait(50);
  expect(sized(), "the page did not follow the window's size");

  // ---- Lighting ----
  await tab("light");
  for (const { id } of DATA.effects) {
    one(`#effects [data-value=${id}]`).click();
    await wait(60);
    measure("Lighting " + id);
    expect(light.effect === id && $("effect-name").textContent === effectName(id), "could not choose " + id);
  }
  one("#effects [data-value=wave]").click();
  await wait(60);
  // The colour picker: opened from a field, moved, kept, and a tip on one of its colours.
  ownColour.click();
  await wait(40);
  const mixer = $("mixer"), hue = one("input[aria-label=Hue]", mixer);
  hue.value = 120;
  hue.dispatchEvent(new Event("input", { bubbles: true }));
  all("[data-tip]", mixer)[0].dispatchEvent(new PointerEvent("pointerover", { bubbles: true }));
  expect(mixer.matches(":popover-open") && fits(mixer), "the colour picker is not inside the window");
  expect(fits($("tip")), "the tip is not inside the window");
  expect(light.color[1] > light.color[0] && light.color[1] > light.color[2], "the colour picker did not set green but " + light.color);
  hue.dispatchEvent(new Event("change", { bubbles: true }));
  await wait(50);
  const kept = state.colors.length;
  await press("Keep this colour", mixer);
  expect(state.colors.length === kept + 1, "the colour was not kept");
  await press("Forget this colour", mixer);
  expect(state.colors.length === kept, "the colour was not forgotten");
  mixer.hidePopover();
  second.click();
  await wait(40);
  one(".swatch", mixer).click();
  await wait(50);
  expect(!!light.color2, "no second colour");
  second.click();
  await wait(40);
  await press("None", mixer);
  expect(!light.color2 && !mixer.matches(":popover-open"), "the second colour did not go");
  rainbowSwatch.click();
  await press("Up");
  await set(speed, 75);
  await set(brightness, 60);
  expect(light.rainbow && light.direction === "up" && light.speed === 75 && light.brightness === 60, "the settings did not stay: " + JSON.stringify(light));
  measure("Rainbow colours");

  // ---- Painting: with the controls, then on the drawing ----
  one("#effects [data-value=custom]").click();
  await wait(60);
  await set(paintWhat, "group WASD");
  await press("Paint");
  const painted = Object.keys(paint.keys).length;
  await press("Clear");
  sides.click();
  await wait(40);
  one(".swatch", mixer).click();
  mixer.hidePopover();
  await press("Breathe");
  const board = $("keys").getBoundingClientRect();
  const point = (type, x, y) => $("keys").dispatchEvent(new PointerEvent(type, { clientX: board.left + board.width * x, clientY: board.top + board.height * y, pointerId: 1, button: 0, buttons: 1, bubbles: true }));
  try { point("pointerdown", 0.3, 0.95); } catch { /* a made-up pointer cannot be captured */ }
  $("keys").dispatchEvent(new PointerEvent("lostpointercapture"));
  await wait(60);
  expect(paint.effects.Space === "breathing", "the space bar was not painted but " + JSON.stringify(paint));
  measure("Painting");

  // ---- Keys ----
  await tab("jobs");
  const jobs = [];
  for (const code of ["D1", "D2", "D4", "KeyA", "CapsLock", "KeyB", "DockMute"]) {
    await set($("key"), code);
    jobs.push(code + "=" + key.job.kind);
    measure("Key " + code);
    for (const kind of Object.keys(KINDS)) { one(`#does [data-value=${kind}]`).click(); measure(`Key ${code} ${kind}`); }
    await press("Undo");
  }
  await set($("key"), "KeyP");
  await press("Find it");
  cairn.show({ ...state, learning: "KeyP" });
  measure("Finding a key");
  await press("Not now");
  await set($("key"), "KeyB");
  await press("On the PC");
  await press("Add a step");
  await press("File...");
  cairn.chosen("C:\\x.exe");
  expect(key.job.value.tap[0].open === "C:\\x.exe", "the chosen file did not arrive");
  await press("Folder...");
  key.job.value.tap = DATA.tasks.slice(0, 1).map(([id]) => ({ do: id })).concat(Object.keys(ACTS).map(newAct), [newAct("obs:scene")]);
  key.job.value.tap.forEach((a) => { if ("open" in a) a.open = "x"; if ("type" in a) a.type = "y"; if (a.obs) a.obs.name = "z"; });
  touchJob();
  for (let n = 0; n < key.job.value.tap.length; n++) { key.step = { list: "tap", n }; drawJob(); measure("Act " + actWords(key.job.value.tap[n]).join(" ")); }
  await press("Save to the key");
  await press("Shortcut");
  await press("Zoom");
  await press("Mute or unmute");
  await press("Save to the key");
  expect(same(state.keys.KeyB, { shortcut: { code: "KeyA", modifiers: 4 } }), "the shortcut did not arrive: " + JSON.stringify(state.keys.KeyB));
  await press("Put all keys back...");
  await set($("key"), "D1");
  await press("What it shows");
  await press("Heart");
  measure("Picture of a key");
  await press("From a file...");
  cairn.picture({ screen: 0, image: state.pictures[1] ?? "data:," });
  await press("Send to the keyboard");
  await press("What it does");

  // ---- The macro sheet ----
  await press("Macro");
  await press("Change macros");
  await wait(150);
  measure("Macros");
  const steps = all("#steps li").length;
  await press("Export...");
  await press("Import...");
  await press("New macro");
  $("mouse").click();
  await press("Record");
  const type = (kind, code) => dispatchEvent(new KeyboardEvent(kind, { code, cancelable: true }));
  type("keydown", "KeyA"); type("keyup", "KeyA"); type("keydown", "ShiftLeft"); type("keydown", "KeyB");
  for (const kind of ["pointerdown", "pointerup"]) $("pad").dispatchEvent(new PointerEvent(kind, { button: 0, bubbles: true, cancelable: true }));
  await wait(80);
  measure("Recording");
  await press("Stop");
  const recorded = macro.steps.map((s) => `${s.page}/${s.key}/${s.action}`).join(" ");
  await press("Set all");
  await press("While held");
  measure("Recorded");
  await press("New macro");
  expect(front()?.matches(".question") && fits(front()), "unsaved steps are left without a question");
  dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", cancelable: true }));
  await wait(50);
  expect(all("dialog").length === 1 && macro?.steps.length >= 4, "Escape in the question lost the steps");
  await press("Save macro");
  expect(!macroDirty && macro.old === macro.name, "the macro was not saved");
  await press("Delete...");
  await closeSheet();
  await press("Undo");

  // ---- Dial ----
  await tab("dial");
  // Each dash is drawn, from the figures the example sent, and they are not all the same.
  const { dash } = figures, looks = new Set();
  expect(!!dash, "no dashes came with the figures");
  for (const name of state.dashes.first) { await press(name, $("dial")); measure("Dash " + name); looks.add($("face").toDataURL()); }
  expect(looks.size === state.dashes.first.length, `only ${looks.size} dashes look different`);
  await dashSheets();
  // Mountain's own screens come up only without the dashes, and so do their settings.
  const mountains = () => ["menus", "saver-on", "dial-picture"].filter((id) => seen($(id))).length;
  expect(mountains() === 0, "settings of Mountain's screens show beside the dashes");
  await press("Dashes", $("dial"));
  expect($("dashes").hidden && !state.dial.dashes, "the dashes cannot be switched off");
  expect(mountains() === 3, "the settings of Mountain's screens do not come up without the dashes");
  for (const b of all("#menus button")) { b.dispatchEvent(new PointerEvent("pointerenter")); await wait(60); b.dispatchEvent(new PointerEvent("pointerleave")); }
  one("#menus button").click();
  await press("Digital");
  await press("12");
  $("saver-on").click();
  await wait(50);
  measure("Dial without dashes, screensaver " + state.dock.saver_on);
  await press("Volume", $("dial"));
  await press("Change...");
  measure("Picture of the dial");
  await closeSheet();
  await press("Dashes", $("dial"));
  expect(mountains() === 0 && !$("dashes").hidden, "the dashes did not come back");
  await spinner();
  await press("60");
  await press("Start timer");
  cairn.figures({ cpu: 100, gpu: 100, ram: 100, disk: 100, network: 999, volume: 100, actions: 999, timer: 125, dash });
  measure("Dial with figures");
  // The volume just went from the example's to another one, so the dial shows it, and its dash again after that.
  const loud = $("face").toDataURL();
  await wait(DATA.dashes.hold + 200);
  expect(loud !== $("face").toDataURL(), "the page of the volume did not come or did not go");
  await press("Stop");
  cairn.figures({ cpu: null, timer: null, dash });

  // ---- Signals ----
  await tab("signals");
  for (const r of all(".preview")) { r.dispatchEvent(new PointerEvent("pointerenter")); await wait(40); r.dispatchEvent(new PointerEvent("pointerleave")); }
  const loadBefore = state.habits.show_load;
  for (const id of ["show_load", "show_caps_lock", "claude", "indicators"]) $(id).click();
  await press("15");
  expect(state.habits.off_after === 15, "the idle time did not stay");
  expect(state.habits.show_load === !loadBefore, "the switch for the PC load did not stay");
  await press("Show me on the keyboard");
  $("lights-on").click();

  // ---- The profile and settings sheets ----
  $("profile").click();
  await wait(60);
  measure("Profiles");
  one("#five [data-value='2']").click();
  await wait(60);
  expect(state.profile === 2, "the profile did not change");
  await set($("profile-name"), "A rather long name for a profile, longer than most");
  measure("Profiles, long name");
  await press("Copy...");
  await press("Export...");
  await press("Choose...");
  one("#five [data-value='1']").click();
  await wait(60);
  await press("Remove");
  await closeSheet();
  $("settings").click();
  await wait(60);
  $("startup").click();
  $("game-on").click();
  await wait(60);
  expect(state.game.on && state.game.windows, "game mode blocks nothing");
  measure("Settings");
  for (const b of ["Back up...", "Restore...", "Open folder", "Mountain's page"]) await press(b);
  await closeSheet();

  // ---- Without the keyboard, and while a picture is sent ----
  const now = state;
  cairn.show({ ...now, status: { kind: "standby", text: "Standing by while Base Camp runs", error: null, progress: null }, dock: null });
  for (const id of ["light", "jobs", "dial", "signals"]) { $("tab-" + id).click(); await wait(40); measure("Standing by, " + id); }
  cairn.show({ ...now, status: { ...now.status, progress: 40 } });
  measure("Sending");
  cairn.show(now);
  // The arrow keys go through the tabs.
  $("tab-signals").focus();
  document.activeElement.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowRight", bubbles: true }));
  expect(isOpen("light"), "the arrow keys do not change the tab");
  const b = $("keys").getBoundingClientRect();
  expect(document.body.scrollHeight <= innerHeight + 1, "page taller than window by " + (document.body.scrollHeight - innerHeight));
  await set($("key"), "D1");
  window.ipc.postMessage(`CHECK ${innerWidth}x${innerHeight} board ${Math.round(b.width)}x${Math.round(b.height)} painted ${painted} jobs ${jobs.join(",")} steps ${steps} recorded ${recorded} problems ${JSON.stringify([...out])}`);
})().catch((e) => window.ipc.postMessage("CHECK failed " + e + " " + (e.stack || "").slice(0, 600) + " problems " + JSON.stringify(window.found)));
