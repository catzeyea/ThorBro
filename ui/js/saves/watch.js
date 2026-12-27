// ThorBro UI – save watch (opt-in): when the Thor connects, every save is checked in the
// background (read-only, the same `game_status` as the cards) and the Saves tab gets a small badge,
// e.g. "3 games newer on the Thor". Nothing is copied: the user opens Saves and decides, and every
// overwrite is still backed up first. Off by default; the choice is remembered on this PC.
"use strict";

const WATCH = { running: false, result: null };

const watchOn = () => { try { return localStorage.getItem("savesWatch") === "1"; } catch (_) { return false; } };

/** What the check found as a sentence for the badge tooltip, and the number on the badge. */
function watchSummary(counts) {
  const parts = [];
  if (counts.thor) parts.push(`${counts.thor} game${counts.thor === 1 ? "" : "s"} newer on the Thor`);
  if (counts.pc) parts.push(`${counts.pc} game${counts.pc === 1 ? "" : "s"} newer on the PC`);
  if (counts.conflict) parts.push(`${counts.conflict} differ${counts.conflict === 1 ? "s" : ""} with the same age`);
  return { total: counts.thor + counts.pc + counts.conflict, text: parts.join(", ") };
}

/** Draws (or removes) the badge on the Saves tab. */
function renderWatchBadge() {
  const tab = document.querySelector('.tab[data-tab="saves"]');
  if (!tab) return;
  let badge = tab.querySelector(".tab-badge");
  const r = WATCH.result && watchOn() && S.connected ? watchSummary(WATCH.result) : null;
  if (!r || !r.total) { badge && badge.remove(); tab.title = ""; return; }
  if (!badge) { badge = document.createElement("span"); badge.className = "tab-badge"; tab.append(badge); }
  badge.textContent = String(r.total);
  tab.title = r.text;
}

/** Checks all saves (read-only) and updates the badge. Safe to call often: one check at a time. */
async function watchSaves() {
  if (!watchOn() || !S.connected || WATCH.running) return renderWatchBadge();
  WATCH.running = true;
  const counts = { thor: 0, pc: 0, conflict: 0 };
  try {
    for (const card of Object.values(cards).filter((c) => !c.pcOnly)) {
      if (!S.connected || !watchOn()) return;
      let st;
      try { st = await invoke("game_status", { name: card.name, connected: true }); } catch (_) { continue; } // → commands::game_status (read-only)
      const d = syncAllDecision(card, st); // all.js
      if (d.kind === "conflict") counts.conflict++;
      else if (d.kind === "copy") counts[d.target === "pc" ? "thor" : "pc"]++; // target = the side that gets overwritten
      else if (d.kind === "setup") counts.thor++; // newer on the Thor, only the PC folder is still missing
    }
    WATCH.result = counts;
  } finally {
    WATCH.running = false;
    renderWatchBadge();
  }
}

(function initWatchSetting() {
  const box = document.querySelector("#saves-watch");
  if (!box) return;
  box.checked = watchOn();
  box.onchange = () => {
    try { localStorage.setItem("savesWatch", box.checked ? "1" : "0"); } catch (_) { /* not remembered */ }
    WATCH.result = null;
    if (box.checked) watchSaves(); else renderWatchBadge();
  };
})();
