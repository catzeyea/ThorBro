// ThorBro UI – "a new version is out" (update.rs in Rust): a quiet line on the Start page.
// Channel "release" (default, Settings > About): a link to the release page of ThorBro and of the
// Thor app, nothing is downloaded, so it never gets in the way of a transfer or sync.
// Channel "nightly": the newest build of main, no release needed. The line has an "Update now"
// button that downloads and installs it, but only while nothing is being copied or synced.
// Checked once per launch, and once more when a Thor connects.
"use strict";

const UPDATES = { pc: null, thorApp: null, checkedPc: false, checkedThor: false };

/** The chosen update channel, remembered on this PC (localStorage "thorbro.updates"). */
function updateChannel() {
  try { return localStorage.getItem("thorbro.updates") === "nightly" ? "nightly" : "release"; } catch { return "release"; }
}

/** Asks Rust (→ commands::check_updates) and shows the hint. Quiet on any error. */
async function checkUpdates() {
  const askThor = S.connected && !UPDATES.checkedThor;
  if (UPDATES.checkedPc && !askThor) return;
  UPDATES.checkedPc = true;
  if (askThor) UPDATES.checkedThor = true;
  let found;
  try { found = await invoke("check_updates", { connected: askThor, channel: updateChannel() }); } catch { return; }
  if (found.pc) UPDATES.pc = found.pc;
  if (found.thor_app) UPDATES.thorApp = found.thor_app;
  renderUpdateHint();
}

/** One line per newer release, each with a button to its release page. */
function renderUpdateHint() {
  const box = $("#update-hint");
  const rows = [];
  const row = (what, update, note) => {
    const nightly = update.channel === "nightly";
    const line = el(`<div class="update-row"><span><b></b> <span class="dim"></span></span><button class="flat">Release page</button></div>`);
    line.querySelector("b").textContent = nightly ? `${what}: new nightly build ${update.latest}` : `${what} ${update.latest} is out`;
    line.querySelector(".dim").textContent = nightly
      ? `(you have ${update.current}). ${update.asset_url ? "Update now installs it." : "No download for this system yet."}`
      : `(you have ${update.current}${update.asset ? `; download ${update.asset}` : ""}). ${note}`;
    const button = line.querySelector("button");
    if (nightly && update.asset_url) {
      button.textContent = "Update now";
      button.onclick = () => installUpdate(update, what === "The Thor app", button);
    } else {
      button.onclick = () => invoke("open_release", { url: update.url }).catch((e) => toast(String(e), true)); // → commands::open_release
    }
    rows.push(line);
  };
  if (UPDATES.pc) row("ThorBro", UPDATES.pc, "Install it after closing ThorBro.");
  if (UPDATES.thorApp) row("The Thor app", UPDATES.thorApp, "Install the APK on the Thor while no copy is running.");
  box.replaceChildren(...rows);
  box.classList.toggle("hidden", !rows.length);
}

/** Downloads and installs a nightly build (→ commands::install_update). Not while a copy or sync runs. */
async function installUpdate(update, thor, button) {
  if (S.busyTransfer) return toast("A copy or sync is running. Update when it is done.", true);
  if (thor && !S.connected) return toast("Connect the Thor first.", true);
  button.disabled = true;
  button.textContent = "Updating …";
  try {
    toast(await invoke("install_update", { url: update.asset_url, thor }));
    if (thor) { UPDATES.thorApp = null; renderUpdateHint(); }
  } catch (e) {
    toast(String(e), true);
  }
  button.disabled = false;
  if (UPDATES.pc || UPDATES.thorApp) renderUpdateHint();
}

// Settings > About: the channel select. Changing it checks again right away.
(() => {
  const select = $("#update-channel");
  if (!select) return;
  select.value = updateChannel();
  select.onchange = () => {
    try { localStorage.setItem("thorbro.updates", select.value); } catch { /* not remembered */ }
    UPDATES.pc = UPDATES.thorApp = null;
    UPDATES.checkedPc = UPDATES.checkedThor = false;
    renderUpdateHint();
    checkUpdates();
  };
})();

/** Settings > About "Check for updates": asks again now (ignores the once-per-launch rule) and says what it found. */
async function checkUpdatesNow() {
  const button = $("#btn-check-updates"), status = $("#update-status");
  button.disabled = true;
  status.textContent = "Checking …";
  UPDATES.pc = UPDATES.thorApp = null;
  let found;
  try {
    found = await invoke("check_updates", { connected: !!S.connected, channel: updateChannel() });
  } catch {
    status.textContent = "Could not check. Are you online?";
    button.disabled = false;
    return;
  }
  UPDATES.checkedPc = true;
  if (S.connected) UPDATES.checkedThor = true;
  UPDATES.pc = found.pc || null;
  UPDATES.thorApp = found.thor_app || null;
  renderUpdateHint();
  const news = [UPDATES.pc && `ThorBro ${UPDATES.pc.latest}`, UPDATES.thorApp && `Thor app ${UPDATES.thorApp.latest}`].filter(Boolean);
  status.textContent = news.length ? `New: ${news.join(", ")}. See the hint on Start.` : `Up to date${S.connected ? "" : " (Thor app is only checked while the Thor is connected)"}.`;
  button.disabled = false;
}
(() => { const b = $("#btn-check-updates"); if (b) b.onclick = checkUpdatesNow; })();
