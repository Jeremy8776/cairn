// What the program calls, and the start of the page. This runs last.
"use strict";

$("lights-on").addEventListener("change", (e) => send("lights", { on: e.target.checked }));

window.cairn = {
  show(next) {
    state = next;
    const { status } = state;
    const connected = status.kind === "connected", busy = status.progress !== null;
    // Said only when something is not as it should be.
    $("status").textContent = connected ? "" : status.text;
    $("status").dataset.tip = connected ? "" : status.text;
    $("error").hidden = !status.error;
    $("error").textContent = status.error ? "The last change did not go through. " + status.error : "";
    $("sending").hidden = !busy;
    $("progress").value = status.progress || 0;
    // Those in a closed sheet are not in the page, so each part keeps its own list of them.
    for (const f of needing) f.disabled = !connected || busy;
    $("lights-on").checked = state.lightsOn;
    $("lights-on").disabled = !connected;
    Board.pictures(state.pictures);
    for (const panel of panels) panel(state);
  },
  figures: showFigures,
  picture({ screen, image }) { (screen === DISPLAY.length ? dialPicture : keyPicture).useImage(screen, image); },
  macro(m) { editMacro(m, m.name); },
  chosen: useChosen,
  drafted: useDrafted,
};

const needing = [...document.querySelectorAll("fieldset.needs"), ...[...profileSheet, ...settingsSheet].filter((e) => e.matches("fieldset.needs"))];
openTab("light");
Board.size();
Face.size();
drawLight();
send("ready");
