// ThorBro UI – sending files to the Thor: file dialogs, drag & drop onto the window, the
// "Where should it go?" sort dialog, the copy queue and its progress bar.
// The drop handler also feeds the import dialog (import.js) via S.importTarget.
"use strict";

// ---------------------------------------------------------------- Copy jobs

/** A copy job as expected by files::Job in Rust. */
const job = (src, dest, unpack = false, flatten = false, remote = false) => ({ src, dest, unpack, flatten, remote });

/** Archive file names (same list as unpack::EXTS in Rust). */
const ARCHIVE_RE = /\.(zip|7z|rar|tar|tgz|txz|tbz2|tar\.(gz|xz|bz2|zst))$/i;

/** Hands jobs to the Rust copy queue. Progress comes back as "transfer" events. */
function enqueue(jobs, confirmed = false) {
  if (!jobs.length) return;
  // → commands::enqueue → files::enqueue. Copies/moves on the Thor into or out of protected
  // folders (protection.rs) are left out; their reasons come back here.
  Promise.resolve(invoke("enqueue", { jobs, confirmed })).then((refused) => { if (refused && refused.length) toastErrors(refused); }, () => {});
}

// ---------------------------------------------------------------- Sending

/** Ctrl+O and right-click "Add files …": file picker, then like a drop into the open folder. */
async function pickFilesToSend() {
  const picked = await T.dialog.open({ multiple: true, title: "Files for the Thor" });
  if (picked) incoming([].concat(picked));
}

/** Right-click "Add folder …": folder picker, then like a drop into the open folder. */
async function pickFoldersToSend() {
  const picked = await T.dialog.open({ multiple: true, directory: true, title: "Folders for the Thor" });
  if (picked) incoming([].concat(picked));
}

/**
 * Local paths that should go to the Thor. Always shows the "Where should it go?" dialog, so
 * nothing lands in a wrong folder by accident (games and other files alike).
 */
async function incoming(paths) {
  paths = paths.filter(Boolean);
  if (!paths.length) return;
  if (!S.connected) {
    await pollDevice(true);
    if (!S.connected) return toast("Thor is not connected", true);
  }
  if (!S.libs.length) return askCopyWithoutLibrary(paths);
  // → commands::classify with force: true returns one item per path, also for non-games
  const items = await call("classify", { paths, cwd: S.cwd, lib: 0, force: true });
  sortDialog(paths, items);
}

/**
 * Without a games folder nothing can be sorted. Instead of silently copying into the current
 * folder, ask first and offer to set up the games folder.
 */
async function askCopyWithoutLibrary(paths) {
  const count = paths.length;
  const what = count === 1 ? "this file" : `these ${count} files`;
  const choice = await dialog({
    title: "No games folder set up",
    html: true,
    body: `<p>ThorBro can't sort games without a games folder, so ${what} would go into the open folder:</p>
      <p><b>${esc(S.cwd)}</b></p>
      <p class="dim">To set up your games folder, cancel, open or select it in the list (e.g. /sdcard/lisu/Roms)
      and press “Set games folder”. Or use the open folder as games folder right away.</p>`,
    buttons: [["Cancel", null, ""], ["Use open folder as games folder", "setup", ""], ["Copy here", "copy", "primary"]],
  });
  if (choice === "copy") enqueue(paths.map((path) => job(path, S.cwd)));
  if (choice === "setup" && await setGamesFolder(true)) incoming(paths);
}

// ---------------------------------------------------------------- Sort dialog

/**
 * "Where should it go?": one row per dropped file with a target drop-down (preselected by
 * Rust) and an optional "extract first" checkbox.
 * items: Incoming objects from commands::classify.
 */
function sortDialog(paths, items) {
  modal((box, close) => {
    const body = el(`<div class="modal-body"></div>`);
    let rows = [];
    const fill = (list) => {
      body.innerHTML = "";
      rows = list.map((item) => {
        const row = buildSortRow(item);
        body.append(row.element);
        return row;
      });
    };
    box.append(buildSortHead(paths, fill));
    box.append(body);
    fill(items);
    box.append(buildSortFoot(box, close, () => rows));
  }, { wide: true });
}

/** Title plus, with several libraries, a library drop-down that re-classifies the files. */
function buildSortHead(paths, fill) {
  const count = paths.length;
  const head = el(`<div class="modal-head" style="display:flex;gap:10px;align-items:center;flex-wrap:wrap">
      <div style="flex:1;min-width:200px"><h2>Where should it go?</h2><p class="dim">${count} ${count === 1 ? "file" : "files"} – check the target, change it if needed</p></div></div>`);
  if (S.libs.length > 1) {
    const librarySelect = el(`<select title="Game library"></select>`);
    librarySelect.innerHTML = S.libs.map((lib, i) => `<option value="${i}">${esc(lib.label)} (${lib.total} Games)</option>`).join("");
    librarySelect.onchange = async () => {
      // → commands::classify again, for the chosen library (force: always return all rows)
      fill(await call("classify", { paths, cwd: S.cwd, lib: +librarySelect.value, force: true }));
    };
    head.append(librarySelect);
  }
  return head;
}

/** One row of the sort dialog. Returns { element, it, sel, box } (box = unpack checkbox or null). */
function buildSortRow(item) {
  const whyClass = item.guess.system ? (item.guess.sure ? "" : "unsure") : "none";
  const row = el(`<div class="sort-row">
          <span>${item.dir ? "📁" : "🎮"}</span>
          <div style="min-width:0"><div class="nm"></div><div class="why ${whyClass}"></div></div>
          <select></select></div>`);
  row.querySelector(".nm").textContent = item.name;
  row.querySelector(".nm").title = item.path;
  const why = row.querySelector(".why");
  why.textContent = `${item.size} · ${item.guess.reason}`;
  why.title = item.guess.reason;
  const targetSelect = row.querySelector("select");
  targetSelect.innerHTML = item.targets.map((target, i) => `<option value="${i}">${esc(target.label)}</option>`).join("");
  targetSelect.value = String(item.selected);
  let unpackBox = null;
  if (item.archive) {
    const label = el(`<label class="unpack"><input type="checkbox"> Extract first (copy the contents instead of the archive)</label>`);
    unpackBox = label.querySelector("input");
    unpackBox.checked = item.unpack;
    row.append(label);
  }
  return { element: row, it: item, sel: targetSelect, box: unpackBox };
}

/**
 * Cancel / "All to current folder" / Copy. getRows() returns the current rows.
 * Enter anywhere in the modal box (except in a drop-down) presses Copy.
 */
function buildSortFoot(box, close, getRows) {
  const foot = el(`<div class="modal-foot">
      <button>Cancel</button><button title="${esc(S.cwd)}">All to current folder</button><button class="primary">Copy</button></div>`);
  const [cancel, allHere, copy] = foot.children;
  cancel.onclick = () => close(null);
  // Recognized games are flattened (single wrapper folders in archives are skipped).
  const makeJob = ({ it, box }, dest) => job(it.path, dest, !!(box && box.checked), !!it.guess.system);
  allHere.onclick = () => { close(1); enqueue(getRows().map((row) => makeJob(row, S.cwd))); };
  copy.onclick = () => { close(1); enqueue(getRows().map((row) => makeJob(row, row.it.targets[+row.sel.value].path))); };
  box.addEventListener("keydown", (e) => { if (e.key === "Enter" && e.target.tagName !== "SELECT") copy.click(); });
  setTimeout(() => copy.focus(), 0);
  return foot;
}

// ---------------------------------------------------------------- Progress strip
//
// The strip at the bottom of the Files view shows the "transfer" events Rust emits while copying
// (files.rs: the copy queue, incl. "Copy to PC…" from the file pool): mascot, what is being copied, "file X of Y",
// percent, the bar and Cancel. A finished batch stays visible for a moment, then the strip hides.

/** How long the "done" state of the strip stays visible (ms). */
const TRANSFER_DONE_MS = 6000;

/** Strip state. `since`/`key`: when the running job started (for the time left). */
const STRIP = { hideTimer: 0, key: "", since: 0 };

/** "about 2 min left" from the share done and the time it took so far; "" while it is too early to tell. */
function etaText(fraction, elapsedMs) {
  if (!(fraction >= 0.03 && fraction < 1) || elapsedMs < 3000) return "";
  const left = Math.round((elapsedMs * (1 - fraction)) / fraction / 1000);
  if (left < 10) return "a few seconds left";
  if (left < 90) return `about ${Math.round(left / 5) * 5} s left`;
  if (left < 5400) return `about ${Math.round(left / 60)} min left`;
  return `about ${Math.round(left / 360) / 10} h left`;
}

/** Shows one progress event (files::Progress) on the strip. */
function showTransfer(progress) {
  clearTimeout(STRIP.hideTimer);
  const strip = $("#progress");
  strip.classList.remove("hidden");
  const failed = !progress.busy && !!progress.error;
  strip.classList.toggle("done", !progress.busy && !failed);
  strip.classList.toggle("failed", failed);
  $("#p-mascot").src = `assets/mascot/thorbro-${progress.busy ? "busy" : failed ? "ask" : "done"}.svg`;
  $("#p-text").textContent = progress.text;
  $("#p-detail").textContent = failed ? progress.error : progress.detail;

  // "file X of Y": the copy queue sends its position.
  const meta = [];
  if (progress.busy && progress.count > 1) meta.push(`file ${progress.index} of ${progress.count}`);
  // fraction 0 while busy = unknown → animated bar at 30 %, no percent.
  const unknown = progress.busy && progress.fraction <= 0;
  if (progress.busy && !unknown) meta.push(`${Math.round(progress.fraction * 100)}%`);
  // time left for the running file: the clock restarts for every file of the batch
  const key = `${progress.index}|${progress.text}`;
  if (key !== STRIP.key || progress.fraction < 0.001) { STRIP.key = key; STRIP.since = Date.now(); }
  const eta = progress.busy && !unknown ? etaText(progress.fraction, Date.now() - STRIP.since) : "";
  if (eta) meta.push(eta);
  $("#p-meta").textContent = meta.join(" · ");
  $("#p-bar").parentElement.classList.toggle("indet", unknown);
  $("#p-bar").style.width = `${Math.round((unknown ? 0.3 : progress.fraction) * 100)}%`;
  $("#p-cancel").classList.toggle("hidden", !(progress.busy && progress.cancellable));
  if (!progress.busy) STRIP.hideTimer = setTimeout(hideTransfer, TRANSFER_DONE_MS);
}

function hideTransfer() {
  clearTimeout(STRIP.hideTimer);
  $("#progress").classList.add("hidden");
}

// Emitted by files.rs (emit_progress) while copying / extracting / fetching.
T.event.listen("transfer", async ({ payload: progress }) => {
  S.busyTransfer = !!progress.busy; // the nightly "Update now" button waits for this (update.js)
  showTransfer(progress);
  if (!progress.busy) await onTransferFinished(progress);
});

/**
 * After a batch: toast, refresh game counts, refresh the open folder in the background (keyed
 * diff, so nothing flickers). A copy job may also have removed its source (move across storages),
 * so the open folder is refreshed after every copy batch, not only when it was the target.
 */
async function onTransferFinished(progress) {
  if (typeof shotsAfterTransfer === "function") shotsAfterTransfer(progress); // shots.js: trash the copied screenshots
  if (progress.error) toast(progress.error, true);
  else toast(progress.text);
  if (progress.dests.length) {
    for (const dest of progress.dests) DIR_CACHE.delete(dest);
    refreshCurrent();
  }
  await refreshLibs(); // game counts changed
  if (progress.dests.length) renderFiles();
  prunePool(); // pool.js: items that were moved away are no longer in the pool
}

/** Cancel button next to the progress bar (only shown for copy jobs, see Progress.cancellable). */
$("#p-cancel").onclick = async () => {
  const choice = await dialog({
    title: "Cancel the transfer?",
    body: "The copy that is running is stopped and its partial copy removed. Nothing is lost: " +
      "an original is only removed after its copy was checked, so a cancelled move leaves it where it was. " +
      "Items that were already finished stay finished. " +
      "If an archive is being fetched or extracted right now, it stops before uploading.",
    buttons: [["Keep copying", null, ""], ["Cancel this one, copy the rest", "one", ""], ["Cancel everything", "all", "danger solid"]],
    defaultValue: null,
  });
  if (!choice) return;
  // → commands::cancel_transfer → files::cancel (false = nothing was running anymore)
  if (await call("cancel_transfer", { clearQueue: choice === "all" })) {
    $("#p-detail").textContent = "Cancelling …";
    $("#p-cancel").classList.add("hidden");
  }
};

// ---------------------------------------------------------------- Drag & drop onto the window
//
// Files dragged in from the PC: on the Files tab the list is dimmed and the drop card shows where
// they go, how many and how big (DESIGN-UPDATE-5, FilesClean4). Elsewhere (Start tab, the saves
// import dialog) the full-window overlay is used as before. Dropped files go into the open folder
// (games through the "Where should it go?" dialog, see incoming).

/** The open folder for the drop card: "ROMs / switch", or the storage name at its root. */
function dropDestLabel() {
  const parts = S.cwd.slice(S.root.length).split("/").filter(Boolean);
  if (parts.length) return parts.join(" / ");
  const place = S.places.find((p) => p.path === S.root);
  return place ? place.label : S.cwd;
}

/** Counter so a slow size answer for an earlier drag doesn't overwrite a newer one. */
let dropSizeSeq = 0;

/** Shows the drop card for `paths` (count at once, total size once Rust has added it up). */
function showDropCard(paths) {
  $("#drop-card-dest").textContent = dropDestLabel();
  const count = paths.length;
  const what = count ? ` · ${count} ${count === 1 ? "item" : "items"}` : "";
  $("#drop-card-what").textContent = what;
  $("#list-wrap").classList.add("dropping");
  $("#drop-card").classList.remove("hidden");
  if (!count) return;
  const seq = ++dropSizeSeq;
  // → commands::local_sizes (walks the dropped folders on the PC)
  invoke("local_sizes", { paths }).then((bytes) => {
    if (seq === dropSizeSeq && !$("#drop-card").classList.contains("hidden")) $("#drop-card-what").textContent = `${what} · ${human(bytes)}`;
  }).catch(() => {});
}

function hideDropCard() {
  dropSizeSeq++;
  $("#drop-card").classList.add("hidden");
  $("#list-wrap").classList.remove("dropping");
}

T.webview.getCurrentWebview().onDragDropEvent((ev) => {
  const type = ev.payload.type;
  const overlay = $("#drop-overlay");
  const onFiles = S.tab === "files" && !S.importTarget;
  if (type === "enter" || type === "over") {
    if (S.modalOpen && !S.importTarget) return;
    if (onFiles) {
      // "over" carries no paths: keep what "enter" showed.
      if (type === "enter" || $("#drop-card").classList.contains("hidden")) showDropCard(ev.payload.paths || []);
      return;
    }
    overlay.classList.remove("hidden");
    $("#drop-overlay div").textContent = S.importTarget ? "Drop to import" : "Drop to send";
  } else if (type === "leave") {
    overlay.classList.add("hidden");
    hideDropCard();
  } else if (type === "drop") {
    overlay.classList.add("hidden");
    hideDropCard();
    const paths = ev.payload.paths || [];
    if (!paths.length) return;
    if (S.importTarget) return S.importTarget(paths[0]);
    if (S.modalOpen) return;
    if (S.tab !== "files") showTab("files");
    incoming(paths);
  }
});
