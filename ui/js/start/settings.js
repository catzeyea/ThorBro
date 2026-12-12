// ThorBro UI – Settings tab (issue #126): every option in one place, in sections on the left.
// The controls themselves (language, theme, Wi-Fi, Save-Watch, setup backup, debug info) keep their ids and
// their code in the files they always had; this file only switches the sections, wires the few
// new buttons that open existing dialogs, shows the version and resets a section.
// A change applies at once (there is no Save button). No animation.
"use strict";

/** Shows one section of the Settings tab. */
function showSettingsSection(id) {
  document.querySelectorAll("#set-nav button").forEach((button) => button.classList.toggle("active", button.dataset.sec === id));
  document.querySelectorAll(".set-sec").forEach((sec) => sec.classList.toggle("hidden", sec.dataset.sec !== id));
}

document.querySelectorAll("#set-nav button").forEach((button) => (button.onclick = () => showSettingsSection(button.dataset.sec)));
// Arrow keys move between the sections while the list has focus.
$("#set-nav").onkeydown = (e) => {
  if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
  const buttons = [...document.querySelectorAll("#set-nav button")];
  const next = buttons[(buttons.findIndex((b) => b.classList.contains("active")) + (e.key === "ArrowDown" ? 1 : buttons.length - 1)) % buttons.length];
  showSettingsSection(next.dataset.sec);
  next.focus();
  e.preventDefault();
};

$("#set-pick-device").onclick = () => pickDevice(); // device.js
$("#set-games-folder").onclick = () => setGamesFolder(); // files.js

// "Reset section": only the options that live in this PC app's own storage can be reset here.
document.querySelectorAll(".set-reset").forEach((button) => (button.onclick = () => {
  if (button.dataset.reset === "appearance") {
    applyTheme("forest", { save: true });
    try { localStorage.removeItem("thorbro.theme.custom"); } catch (_) { /* nothing stored */ }
    setupThemePicker(); // themes.js: show the reset values
    if (I18N.choice() !== "auto") I18N.set("auto"); // i18n.js: reloads the page
  }
}));

/** Fills the About section. Quiet if the version can't be read. */
(async () => {
  try { $("#set-version").textContent = await T.app.getVersion(); } catch (_) { $("#set-version").textContent = ""; }
})();
