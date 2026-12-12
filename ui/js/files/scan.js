// ThorBro UI – folder scan (scan.rs in Rust, a port of the Thor app's "Scan this folder"): looks at
// the files directly in one Thor folder and shows where each would go. Nothing moves until "Move";
// then all of it is one undo batch, so Ctrl+Z (actions.js: undoLast) puts the whole scan back.
// Entry points: the sidebar button (the default scan folder, Download unless changed here) and
// "Scan for games …" in the Files context menus.
"use strict";

const SCAN_DEFAULT = "/sdcard/Download";

/** Groups in the order the preview lists them. `moves`: rows can be switched on and moved. */
const SCAN_GROUPS = [
  { id: "ask", title: "Switch: game, update or DLC?" },
  { id: "games", title: "Games", moves: true },
  { id: "updates", title: "Updates", moves: true },
  { id: "dlc", title: "DLC", moves: true },
  { id: "mods", title: "Mods & patches" },
  { id: "in_place", title: "Already in place" },
  { id: "review", title: "Unclear: stays where it is" },
  { id: "skipped", title: "Still downloading" },
];

/**
 * Default scan folder per storage (issue #123): kept in settings.json (commands::scan_defaults), like on
 * Android. A storage without a choice scans its Download folder. `startHere`: Files opens in the
 * default scan folder of the internal storage at start-up.
 */
const SCAN = { folders: {}, startHere: false };

/** Loads the choices from settings.json (no Thor needed). */
async function loadScanDefaults() {
  const loaded = await call("scan_defaults", {}, true).catch(() => null); // → commands::scan_defaults
  if (!loaded) return;
  SCAN.folders = loaded.folders;
  SCAN.startHere = loaded.start_in_scan;
  renderScanButton();
}

/** The storage the open folder is on (internal storage before any listing). */
function scanStorage() {
  return storageOf(S.cwd) || S.root || "/sdcard";
}

/** The folder the sidebar button scans for `storage` (default: the open one). */
function scanFolder(storage = scanStorage()) {
  return SCAN.folders[storage] || `${storage}/Download`;
}

/** "Set as default scan folder": remembered for the storage the folder is on. */
async function setScanFolder(path) {
  const storage = storageOf(path);
  if (!storage) return;
  const saved = await call("set_default_scan", { storage, path }).catch(() => null); // → commands::set_default_scan
  if (!saved) return;
  SCAN.folders = saved.folders;
  renderScanButton();
  toast(`${path} is now the default scan folder`);
}

/** "Open Files here at start": Files opens in the default scan folder of the internal storage instead of the last folder. */
async function setStartInScan(on) {
  await call("set_start_in_scan", { on }).catch(() => null); // → commands::set_start_in_scan
  SCAN.startHere = on;
  toast(on ? "Files now opens in the default scan folder at start" : "Files opens in the last folder at start again");
}

function renderScanButton() {
  const button = $("#side-scan");
  if (!button) return;
  const folder = scanFolder();
  $(".side-name", button).textContent = `Scan ${basename(folder) || folder}`;
  button.title = `Look for games in ${folder} and sort them into the games folder`;
  // The same action in the quick actions on Start.
  $("#quick-scan").textContent = `Scan ${basename(folder) || folder}`;
  $("#quick-scan").title = button.title;
}

/** What the scan does, shown once before the first scan on this PC. Resolves false if cancelled. */
async function scanInfoSeen() {
  try { if (localStorage.getItem("scanInfoSeen") === "1") return true; } catch (_) { /* ask */ }
  const choice = await dialog({
    title: "Scan a folder for games",
    html: true,
    body: `<p>The scan looks at the files directly in the folder (not in sub folders) and shows where each one would go in your games folder. Nothing moves until you press <b>Move</b>, and <b>Ctrl+Z</b> puts the whole scan back.</p>
      <ul class="scan-info">
        <li>Games, updates and DLC are recognized like files you drop in. Sure guesses are switched on, unsure ones are off.</li>
        <li>Switch files without a title ID: you answer game, update or DLC.</li>
        <li>Saves, cheats, mods, apps, firmware and folders stay where they are.</li>
        <li>Unfinished downloads are skipped. .7z and .rar are not looked into.</li>
      </ul>`,
    buttons: [["Cancel", null, ""], ["Scan", "scan", "primary"]],
  });
  if (choice !== "scan") return false;
  try { localStorage.setItem("scanInfoSeen", "1"); } catch (_) { /* asked again next time */ }
  return true;
}

/** Scans `folder` on the Thor and shows the preview. */
async function scanForGames(folder = null) {
  if (!S.connected) return toast("Thor is not connected", true);
  // The default folder may be gone (renamed, trashed): then the storage's Download is scanned.
  if (!folder) folder = await invoke("resolve_scan_folder", { storage: scanStorage() }).catch(() => scanFolder()); // → commands::resolve_scan_folder
  if (!(await scanInfoSeen())) return;
  toast(`Scanning ${basename(folder) || folder} …`);
  let result;
  try {
    result = await invoke("scan_folder", { folder }); // → commands::scan_folder → scan::scan
  } catch (e) {
    return toast(`Couldn't scan ${folder}: ${e}`, true);
  }
  const moves = await scanPreview(result);
  if (moves && moves.length) await runScanMoves(result.folder, moves);
}

/** Applies the answer to a Switch question (key = ask_key) to all its files. kind: "game" | "update" | "dlc" | "". */
function answerScanQuestion(result, key, kind) {
  for (const item of result.items) {
    if (item.ask_key !== key) continue;
    if (!kind || !result.switch_dir) {
      Object.assign(item, { group: "ask", target: null, on: false, reason: "Switch file without title ID: game, update or DLC?" });
      continue;
    }
    const target = kind === "game" ? result.switch_dir : `${result.switch_dir}/update`;
    if (sameFolder(result.folder, target)) {
      Object.assign(item, { group: "in_place", target: null, on: false, reason: "Already there" });
      continue;
    }
    const [group, what] = { game: ["games", "game"], update: ["updates", "update"], dlc: ["dlc", "DLC"] }[kind];
    Object.assign(item, { group, target, on: true, reason: `Your answer: ${what}` });
  }
}

/** Same folder, however internal storage is spelled (like scan::same_folder). */
function sameFolder(a, b) {
  const spelled = (path) => path.replace(/\/+$/, "").replace(/^\/storage\/(emulated\/0|self\/primary)(?=\/|$)/, "/sdcard");
  return spelled(a) === spelled(b);
}

/** The preview dialog. Resolves with the chosen moves [{ path, target }] or null. */
function scanPreview(result) {
  const answers = new Map(); // ask_key -> kind
  return modal((box, close) => {
    const head = el(`<div class="modal-head"><h2></h2><p class="dim"></p></div>`);
    $("h2", head).textContent = `Scan of ${basename(result.folder) || result.folder}`;
    $("p", head).textContent = result.library
      ? `${result.folder} → games folder ${result.library}. Switched-on files move; Ctrl+Z puts them back.`
      : `${result.folder}: no games folder found, nothing can be moved.`;
    box.append(head);
    const body = el(`<div class="modal-body scan-list"></div>`);
    box.append(body);
    const foot = el(`<div class="modal-foot">
        <button class="flat" id="scan-default">Scan this folder by default</button>
        <span style="flex:1"></span>
        <button id="scan-cancel">Cancel</button>
        <button id="scan-move" class="primary">Move</button></div>`);
    box.append(foot);
    const isDefault = sameFolder(result.folder, scanFolder());
    $("#scan-default", foot).classList.toggle("hidden", isDefault);
    $("#scan-default", foot).onclick = (e) => {
      setScanFolder(result.folder);
      e.currentTarget.classList.add("hidden");
    };

    const chosen = () => result.items.filter((item) => item.target && item.on);
    const updateMove = () => {
      const count = chosen().length;
      $("#scan-move", foot).textContent = count ? `Move ${count === 1 ? "1 file" : `${count} files`}` : "Move";
      $("#scan-move", foot).disabled = !count;
    };

    const row = (item) => {
      const line = el(`<label class="scan-row"><input type="checkbox"><div style="min-width:0"><div class="nm"></div><div class="why"></div></div><span class="dim scan-meta"></span></label>`);
      $(".nm", line).textContent = item.name;
      $(".why", line).textContent = item.target ? `${item.reason} → ${item.target}` : item.reason;
      $(".why", line).title = $(".why", line).textContent;
      $(".scan-meta", line).textContent = item.dir ? "folder" : human(item.size);
      const check = $("input", line);
      if (item.target) {
        check.checked = item.on;
        check.onchange = () => { item.on = check.checked; updateMove(); };
      } else {
        check.disabled = true;
        line.classList.add("still");
      }
      return line;
    };

    const question = (key, items) => {
      const card = el(`<div class="scan-ask"><div class="scan-ask-head"><b></b><select>
          <option value="">Don't know (stays)</option><option value="game">Game</option>
          <option value="update">Update</option><option value="dlc">DLC</option></select></div></div>`);
      $("b", card).textContent = items[0].ask_name || items[0].name;
      const select = $("select", card);
      select.value = answers.get(key) || "";
      select.onchange = () => {
        answers.set(key, select.value);
        answerScanQuestion(result, key, select.value);
        render();
      };
      for (const item of items) card.append(row(item));
      return card;
    };

    const render = () => {
      body.replaceChildren();
      if (!result.items.length) body.append(el(`<p class="dim">The folder is empty.</p>`));
      for (const group of SCAN_GROUPS) {
        // Answered questions stay in the Switch card, so the answer can be changed again.
        const inGroup = group.id === "ask"
          ? result.items.filter((item) => item.ask_key)
          : result.items.filter((item) => item.group === group.id && !item.ask_key);
        if (!inGroup.length) continue;
        const section = el(`<section class="scan-group"><h3></h3></section>`);
        $("h3", section).textContent = `${group.title} (${inGroup.length})`;
        if (group.id === "ask") {
          const keys = [...new Set(inGroup.map((item) => item.ask_key))];
          for (const key of keys) section.append(question(key, inGroup.filter((item) => item.ask_key === key)));
        } else {
          for (const item of inGroup) section.append(row(item));
        }
        body.append(section);
      }
      updateMove();
    };

    $("#scan-cancel", foot).onclick = () => close(null);
    $("#scan-move", foot).onclick = () => close(chosen().map((item) => ({ path: item.path, target: item.target })));
    render();
    setTimeout(() => $("#scan-move", foot).focus(), 0);
  }, { wide: true });
}

/** Moves the chosen files; one undo batch for all of them. */
async function runScanMoves(folder, moves) {
  let done;
  try {
    done = await invoke("scan_move", { folder, moves }); // → commands::scan_move
  } catch (e) {
    return toast(`Couldn't move: ${e}`, true);
  }
  const moved = done.results.filter((result) => !result.error);
  toastErrors(done.results.filter((result) => result.error).map((result) => `${basename(result.path)}: ${result.error}`));
  if (done.log && moved.length) FM.undo = { log: done.log, label: `scan of ${basename(folder) || folder}` };
  if (moved.length) toast(`Moved ${moved.length === 1 ? "1 file" : `${moved.length} files`}${done.log ? " (Ctrl+Z puts them back)" : ""}`);
  const dirs = [...new Set([folder, ...moves.map((move) => move.target)])];
  for (const dir of dirs) refreshListing(dir);
  afterChange(dirs);
  if (moved.length) prunePool(); // pool.js
}

$("#side-scan").onclick = () => scanForGames();
renderScanButton();
loadScanDefaults();
