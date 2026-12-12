// ThorBro UI – "How it works" cards (issue #125, like ThorBroAndroid): the ? button in the header (or F1)
// opens a short card for the tab that is open: what it does, the three most common actions, the two
// most common problems and a link to the matching section of docs/GUIDE.md (opened in the browser,
// → commands::open_guide). The Stream tab keeps its long Help page; its card points to it.
// Option "Show a tip the first time I open a tab": the card opens by itself once per tab, until it is
// switched off. All texts are plain English strings, so i18n.js translates them like the rest.
"use strict";

const HELP = {
  start: {
    title: "Start",
    what: "Shows your Thor at a glance: battery, storage and temperature, plus your games sorted by console.",
    actions: ["Drop games, updates or DLC anywhere in the window and ThorBro puts them in the right folder.", "Click a cover to open its console folder in Files.", "Pinned folders give you one-click access to places you use often."],
    problems: ["Nothing shows? Check that the Thor is plugged in and USB debugging is on, or use it over Wi-Fi.", "No covers? Press Fetch game art once, it copies them from your launcher."],
    guide: "2-connect",
  },
  files: {
    title: "Files",
    what: "A file manager for the Thor's internal storage and SD card. Nothing is deleted for good: removed files go to the Trash.",
    actions: ["Drag files in from your PC, or into the File pool and press Copy to PC.", "Scan Download sorts finished downloads into the console folders. Ctrl+Z puts a move back.", "Pin a folder you use often, or filter the open folder with Ctrl+F."],
    problems: ["A move went wrong? Press Ctrl+Z right away, or restore from the Trash.", "Games land in the wrong folder? Use Scan Download and change the suggested console before you confirm."],
    guide: "3-sort-games",
  },
  saves: {
    title: "Saves",
    what: "Moves game saves between the PC and the Thor. Every copy makes a backup first.",
    actions: ["Add a game save: search the game, pick the emulator, check the folder.", "Each game shows which side is newer; Continue on PC or Continue on Thor copies it.", "Sync all checks every save in one go."],
    problems: ["Emulator not found? Open it once on the Thor so it creates its save folder, then add the save again.", "Copied the wrong way? Open the game's backups and restore the older copy."],
    guide: "4-sync-saves",
  },
  stream: {
    title: "Stream",
    what: "Mirrors the Thor's screens on your PC, or plays PC games on the Thor through Sunshine and Moonlight.",
    actions: ["Mirror Thor screens: pick both screens, top or bottom and press the tile.", "Stream PC games: pair Moonlight once, then press Play on Thor.", "Forward keyboard, controller or mouse to the Thor while mirroring."],
    problems: ["No picture? Check that scrcpy is installed (Start shows a setup card if not).", "Pairing fails? Open the Help page of this tab for the step by step fix."],
    guide: "5-stream",
  },
  log: {
    title: "Log",
    what: "The Thor's system log (adb logcat) and ThorBro's own logs, for bug reports.",
    actions: ["Start an app on the Thor first, then pick it to see only its lines.", "Filter lines with the box and set the lowest level.", "Save log to PC writes what you see into a file you can attach to an issue."],
    problems: ["Empty? Press Start and check that the Thor is connected.", "Too much noise? Pick the app and raise the level to Warning."],
    guide: "troubleshooting",
  },
  settings: {
    title: "Settings",
    what: "Every option in one place: language, theme, device, library, saves and backup.",
    actions: ["Pick language and theme under Appearance, they change at once.", "Device: use the Thor over Wi-Fi or choose between several devices.", "Backup: back up or restore your setup, or copy debug info for a bug report."],
    problems: ["Wrong device used? Choose it under Device.", "Something odd? Copy debug info under Backup and attach it to an issue."],
    guide: "troubleshooting",
  },
};

const HELP_TIPS = {
  enabled() { try { return localStorage.getItem("thorbro.helptips") === "1"; } catch (_) { return false; } },
  setEnabled(on) { try { localStorage.setItem("thorbro.helptips", on ? "1" : "0"); } catch (_) { /* not remembered */ } },
  seen() { try { return new Set(JSON.parse(localStorage.getItem("thorbro.helptips.seen") || "[]")); } catch (_) { return new Set(); } },
  markSeen(tab) {
    const seen = this.seen(); seen.add(tab);
    try { localStorage.setItem("thorbro.helptips.seen", JSON.stringify([...seen])); } catch (_) { /* not remembered */ }
  },
};

/** The card of a tab as a DOM element. */
function helpCard(tab) {
  const help = HELP[tab] || HELP.start;
  const card = el(`<div class="help-card"></div>`);
  const section = (heading, body) => {
    const sec = el(`<div class="help-sec"><h3></h3></div>`);
    sec.querySelector("h3").textContent = heading;
    sec.append(body);
    return sec;
  };
  const list = (items) => { const ul = el(`<ul></ul>`); for (const item of items) { const li = document.createElement("li"); li.textContent = item; ul.append(li); } return ul; };
  const what = el(`<p></p>`); what.textContent = help.what;
  card.append(section("What it does", what), section("The most common actions", list(help.actions)), section("If something goes wrong", list(help.problems)));
  return card;
}

/** Opens the card for `tab` (default: the open tab). */
async function openTabHelp(tab = S.tab) {
  if (S.modalOpen) return;
  const help = HELP[tab] || HELP.start;
  HELP_TIPS.markSeen(tab);
  const result = await modal((box, close) => {
    box.append(el(`<div class="modal-head"><h2></h2></div>`));
    box.querySelector("h2").textContent = `How it works: ${help.title}`;
    const body = el(`<div class="modal-body"></div>`);
    body.append(helpCard(tab));
    const tips = el(`<label class="toggle"><input type="checkbox" id="help-tips"> Show a tip the first time I open a tab</label>`);
    const checkbox = tips.querySelector("input");
    checkbox.checked = HELP_TIPS.enabled();
    checkbox.onchange = () => HELP_TIPS.setEnabled(checkbox.checked);
    body.append(tips);
    box.append(body);
    const foot = el(`<div class="modal-foot"><button id="help-guide">Open the guide</button><button class="primary" id="help-close">Got it</button></div>`);
    foot.querySelector("#help-guide").onclick = () => close("guide");
    foot.querySelector("#help-close").onclick = () => close(null);
    box.append(foot);
    setTimeout(() => foot.querySelector("#help-close").focus(), 0);
  }, { wide: true });
  if (result === "guide") invoke("open_guide", { anchor: help.guide }).catch((e) => toast(String(e), true)); // → commands::open_guide
}

/** Called when a tab is shown: with the tip option on, the card opens once per tab. */
function maybeHelpTip(tab) {
  if (!HELP_TIPS.enabled() || HELP_TIPS.seen().has(tab) || !HELP[tab] || S.modalOpen) return;
  setTimeout(() => { if (S.tab === tab) openTabHelp(tab); }, 250);
}

$("#help-open").onclick = () => openTabHelp();
document.addEventListener("keydown", (e) => {
  if (e.key === "F1" && !e.ctrlKey && !e.altKey && !e.metaKey) { e.preventDefault(); openTabHelp(); }
});
