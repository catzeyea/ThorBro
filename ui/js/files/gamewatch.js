// ThorBro UI – "Watch for new games" (issue #122, opt-in, off by default, like the Save-Watch badge).
// While a Thor is connected, the default scan folder (scan.js, Download unless changed) is looked at
// every few minutes, read-only (commands::watch_new_games → the same scan as "Scan Download", but
// only the names come back). Finished files that the scan would sort (games, updates, DLC, Switch
// files to ask about; no .part/.crdownload, nothing still growing) give a badge on the Files tab and
// one toast with "Sort now", which opens the normal scan preview. Nothing moves by itself. No animation.
// Not done: watching a PC folder to offer sending its files to the Thor.
"use strict";

/** How often the folder is looked at (ms). */
const GAMEWATCH_INTERVAL_MS = 3 * 60 * 1000;

const GW = { running: false, names: [], announced: new Set() };

const gameWatchOn = () => { try { return localStorage.getItem("gamesWatch") === "1"; } catch (_) { return false; } };

/** The sentence for the toast and badge tooltip, e.g. "3 new games in Download". */
function gameWatchText(count, folder) {
  return `${count} new ${count === 1 ? "game" : "games"} in ${basename(folder) || folder}`;
}

/** Badge with the number on the Files tab (removed when there is nothing to sort or the option is off). */
function renderGameWatchBadge() {
  const tab = document.querySelector('.tab[data-tab="files"]');
  if (!tab) return;
  let badge = tab.querySelector(".tab-badge");
  const count = gameWatchOn() && S.connected ? GW.names.length : 0;
  if (!count) { badge && badge.remove(); tab.title = ""; return; }
  if (!badge) { badge = document.createElement("span"); badge.className = "tab-badge"; tab.append(badge); }
  badge.textContent = String(count);
  tab.title = gameWatchText(count, scanFolder());
}

/** A toast with one button. It stays longer than a plain toast, so there is time to press it. */
function toastWithAction(text, label, action) {
  const node = el(`<div class="toast"><span></span> <button class="flat"></button></div>`);
  node.querySelector("span").textContent = text;
  const button = node.querySelector("button");
  button.textContent = label;
  button.onclick = () => { node.remove(); action(); };
  $("#toasts").appendChild(node);
  setTimeout(() => node.remove(), 15000);
}

/** One look at the folder. Safe to call often: one at a time, only when the option is on and a Thor is connected. */
async function watchGames() {
  if (!gameWatchOn() || !S.connected || GW.running) return renderGameWatchBadge();
  GW.running = true;
  const folder = scanFolder(); // scan.js
  try {
    const names = await invoke("watch_new_games", { folder }); // → commands::watch_new_games
    if (!gameWatchOn()) return;
    GW.names = names;
    const fresh = names.filter((name) => !GW.announced.has(name));
    fresh.forEach((name) => GW.announced.add(name));
    if (fresh.length) {
      toastWithAction(`${gameWatchText(names.length, folder)}. Sort them now?`, "Sort now", () => { showTab("files"); scanForGames(folder); });
    }
  } catch (_) {
    GW.names = []; // folder gone, Thor busy or unplugged: stay quiet
  } finally {
    GW.running = false;
    renderGameWatchBadge();
  }
}

(function initGameWatchSetting() {
  const box = document.querySelector("#games-watch");
  if (!box) return;
  box.checked = gameWatchOn();
  box.onchange = () => {
    try { localStorage.setItem("gamesWatch", box.checked ? "1" : "0"); } catch (_) { /* not remembered */ }
    GW.names = [];
    GW.announced.clear();
    if (box.checked) watchGames(); else renderGameWatchBadge();
  };
})();

// Every few minutes, and not while a dialog is open (it might be the scan itself).
setInterval(() => { if (!S.modalOpen) watchGames(); }, GAMEWATCH_INTERVAL_MS);
