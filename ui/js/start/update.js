// ThorBro UI – "a new version is out" (update.rs in Rust): a quiet line on the Start page with a
// link to the release page of ThorBro and of the Thor app. Nothing is downloaded or installed:
// the user installs the new version when ThorBro is closed, so it never gets in the way of a
// transfer or sync. Checked once per launch, and once more when a Thor connects.
"use strict";

const UPDATES = { pc: null, thorApp: null, checkedPc: false, checkedThor: false };

/** Asks Rust (→ commands::check_updates) and shows the hint. Quiet on any error. */
async function checkUpdates() {
  const askThor = S.connected && !UPDATES.checkedThor;
  if (UPDATES.checkedPc && !askThor) return;
  UPDATES.checkedPc = true;
  if (askThor) UPDATES.checkedThor = true;
  let found;
  try { found = await invoke("check_updates", { connected: askThor }); } catch { return; }
  if (found.pc) UPDATES.pc = found.pc;
  if (found.thor_app) UPDATES.thorApp = found.thor_app;
  renderUpdateHint();
}

/** One line per newer release, each with a button to its release page. */
function renderUpdateHint() {
  const box = $("#update-hint");
  const rows = [];
  const row = (what, update, note) => {
    const line = el(`<div class="update-row"><span><b></b> <span class="dim"></span></span><button class="flat">Release page</button></div>`);
    line.querySelector("b").textContent = `${what} ${update.latest} is out`;
    line.querySelector(".dim").textContent = `(you have ${update.current}${update.asset ? `; download ${update.asset}` : ""}). ${note}`;
    line.querySelector("button").onclick = () => invoke("open_release", { url: update.url }).catch((e) => toast(String(e), true)); // → commands::open_release
    rows.push(line);
  };
  if (UPDATES.pc) row("ThorBro", UPDATES.pc, "Install it after closing ThorBro.");
  if (UPDATES.thorApp) row("The Thor app", UPDATES.thorApp, "Install the APK on the Thor while no copy is running.");
  box.replaceChildren(...rows);
  box.classList.toggle("hidden", !rows.length);
}
