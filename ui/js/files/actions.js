// ThorBro UI – file manager tab, part 2: clipboard (cut / copy / paste), rename in place, new
// folder, move, delete, the context menus, mouse selection (click, Ctrl/Shift click, rubber band)
// and dragging rows: into a folder (move, Ctrl = copy) or into the file pool (pool.js, collects
// only). Rows can't be dragged out of the window: files reach the PC only through the file pool.
//
// Changes are optimistic: the listing is updated first (mutateListing), then adb runs. A failed
// part is rolled back and shown as error. beginOp/endOp (files.js) hold back background refreshes
// of the affected folders until the change is done, then the open folder is listed again.
"use strict";

// ---------------------------------------------------------------- Helpers

/** The selected entries, or a hint toast if nothing is selected. */
function selectedOrHint() {
  const entries = selectedEntries();
  if (!entries.length) toast("Select an entry first");
  return entries;
}

/** "name" for one entry, "3 items" for more. */
function itemsLabel(entries) {
  return entries.length === 1 ? entries[0].name : `${entries.length} items`;
}

/** Shows the first error of a batch, with the count of the others. */
function toastErrors(errors) {
  if (!errors.length) return;
  toast(errors[0] + (errors.length > 1 ? ` (and ${errors.length - 1} more)` : ""), true);
}

/** Refreshes game counts a moment after changes inside a games folder (several changes → one refresh). */
let libRefreshTimer = 0;
function afterChange(dirs) {
  if (!dirs.some(inLibrary)) return;
  clearTimeout(libRefreshTimer);
  libRefreshTimer = setTimeout(async () => { await refreshLibs(); renderFiles(); }, 800);
}

/** Why `name` can't be used in the open folder (null if it can). `except` = the entry being renamed. */
function nameProblem(name, except = null) {
  if (name.includes("/")) return "A name can't contain “/”";
  if (name === "." || name === "..") return "That name isn't allowed";
  // Shared storage ignores case: "Wii" and "wii" clash, except when renaming "Wii" to "wii".
  const lower = name.toLowerCase();
  const clash = S.entries.some((entry) => entry.name !== except && entry.name.toLowerCase() === lower);
  return clash ? `“${name}” already exists here` : null;
}

/** "New folder", "New folder 2", … whichever is free in the open folder. */
function freeName(base) {
  for (let n = 1; ; n++) {
    const name = n === 1 ? base : `${base} ${n}`;
    if (!nameProblem(name)) return name;
  }
}

// ---------------------------------------------------------------- Clipboard

/** Ctrl+X / Ctrl+C: remembers the selected entries. Cut entries are shown dimmed until pasted. */
function setClip(mode) {
  const entries = selectedOrHint();
  if (!entries.length) return;
  const items = entries.filter((entry) => !entry.pending).map((entry) => ({ path: joinPath(S.cwd, entry.name), entry: { ...entry } }));
  FM.clip = { mode, items, paths: new Set(items.map((item) => item.path)) };
  toast(`${mode === "cut" ? "Cut" : "Copied"} ${itemsLabel(entries)} – paste with Ctrl+V`);
  renderRows();
}

/** Drops paths from the clipboard (after they were moved or deleted). */
function forgetClipPaths(paths) {
  if (!FM.clip) return;
  const gone = new Set(paths);
  FM.clip.items = FM.clip.items.filter((item) => !gone.has(item.path));
  FM.clip.paths = new Set(FM.clip.items.map((item) => item.path));
  if (!FM.clip.items.length) FM.clip = null;
}

/** Ctrl+V: pastes the clipboard into `dest`. */
function pasteInto(dest) {
  if (!FM.clip || !FM.clip.items.length) return toast("Nothing to paste");
  const { mode, items } = FM.clip;
  if (mode === "cut") FM.clip = null; // a cut is pasted once, like in Explorer / Nautilus
  guardedTransfer(dest, items, mode === "cut"); // pool.js: asks first when it is a lot
  renderRows();
}

/**
 * Moves (move = true) or copies entries into the Thor folder `dest`.
 * - Move inside one storage: plain `mv`, instant, optimistic (moveInto).
 * - Move to another storage, or any copy: a job in the copy queue with progress and cancel
 *   (files::thor_copy_one). The list is refreshed when the queue reports it's done.
 * Resolves when the instant part is done (the queued part runs on in the background).
 * Callers that act on a user's drop or a paste of a lot of data go through guardedTransfer (pool.js).
 */
async function transferInto(dest, items, move) {
  const intoItself = (item) => dest === item.path || dest.startsWith(item.path + "/");
  if (items.some(intoItself)) toast("A folder can't be put into itself", true);
  items = items.filter((item) => !intoItself(item));
  if (!items.length) return;
  // Protected places (Android/, Azahar data, the library …): a warning to confirm, not a block.
  const confirmed = await confirmProtected(items.map((item) => item.path), dest, move, move ? "Move anyway" : "Copy anyway");
  if (confirmed === null) return;
  const { instant, queued } = splitTransfer(dest, items, move); // pool.js
  // Undo log of this batch on the Thor (movelog.rs, same format as the Thor app). Ctrl+Z undoes it.
  // Started in parallel, so the optimistic rows of an instant move still appear at once.
  const label = `${move ? "move" : "copy"} of ${itemsLabel(items.map((item) => item.entry || { name: basename(item.path) }))} to ${basename(dest) || dest}`;
  const logReady = Promise.resolve(invoke("begin_batch", { op: move ? "move" : "copy", folder: dirname(items[0].path), target: dest }))
    .then((log) => { FM.undo = { log, label }; return log; }, (e) => { console.warn("no undo log:", e); return null; });
  if (queued.length) {
    // Field names as in files::Job (Rust, snake_case).
    const log = await logReady;
    enqueue(queued.map((item) => ({ ...job(item.path, dest), thor_copy: true, move_after: move, log })), confirmed);
  }
  if (instant.length) await moveInto(dest, instant, logReady, confirmed);
  if (move) prunePool(); // pool.js: moved items are no longer where the pool remembers them
}

/**
 * Ctrl+Z: undoes the last move or copy on the Thor (movelog.rs). Moves go back where they came
 * from (never overwriting), copies go to the Trash. Works once per batch.
 */
async function undoLast() {
  if (!FM.undo) return toast("Nothing to undo");
  const { log, label } = FM.undo;
  FM.undo = null;
  try {
    const result = await invoke("undo_batch", { log }); // → commands::undo_batch → movelog::undo
    toastErrors(result.problems);
    toast(result.restored ? `Undone: ${label}` : `Nothing could be undone (${label})`, !result.restored);
    for (const dir of new Set([...result.dirs, S.cwd])) refreshListing(dir);
    afterChange(result.dirs);
    prunePool();
  } catch (e) {
    toast(`Couldn't undo: ${e}`, true);
  }
}

// ---------------------------------------------------------------- Optimistic changes

/**
 * Asks before an action touches a protected place (protection.rs, `protection_warnings`): the warning
 * says what can go wrong, nothing is blocked. Resolves with false if there is nothing to ask,
 * true if the user confirmed, null if they cancelled.
 */
async function confirmProtected(paths, dest, takesAway, goLabel) {
  const warnings = await invoke("protection_warnings", { sources: paths, dest, takesAway }).catch(() => []);
  if (!warnings.length) return false;
  const choice = await dialog({
    title: "Careful",
    html: true,
    body: warnings.map(esc).join("<br><br>"),
    buttons: [["Cancel", null, ""], [goLabel, "go", "danger solid"]],
    defaultValue: null,
  });
  return choice === "go" ? true : null;
}

/** Moves entries (all on dest's storage) into `dest` with one adb call; failed ones are rolled back. */
async function moveInto(dest, items, logReady = null, confirmed = false) {
  items = items.filter((item) => dirname(item.path) !== dest); // already there
  if (!items.length) return;
  // A taken name is never overwritten: Rust gives the entry a counter ("a (2).txt", files::keep_both)
  // and reports its new path as `target`. Known clashes are only added to dest once that name is
  // known; the others appear there right away.
  const destEntries = dest === S.cwd && FM.status === "ready" ? S.entries : DIR_CACHE.get(dest);
  const taken = new Set((destEntries || []).map((entry) => entry.name.toLowerCase()));
  const clashes = (item) => taken.has(basename(item.path).toLowerCase());

  const sourceDirs = [...new Set(items.map((item) => dirname(item.path)))];
  const removeFrom = (dir, names) => mutateListing(dir, (list) => list.filter((entry) => !names.has(entry.name)));
  const namesIn = (dir, list) => new Set(list.filter((item) => dirname(item.path) === dir).map((item) => basename(item.path)));
  const addTo = (dir, list) => mutateListing(dir, (entries) => [...entries, ...list.map((item) => ({ ...item.entry, name: basename(item.path) }))]);

  for (const dir of sourceDirs) removeFrom(dir, namesIn(dir, items));
  addTo(dest, items.filter((item) => !clashes(item)));
  const dirs = [...sourceDirs, dest];
  beginOp(dirs);
  try {
    // → commands::move_paths → files::move_paths (one result per entry)
    const log = await logReady; // the batch's undo log (transferInto), null without one
    const results = await invoke("move_paths", { sources: items.map((item) => item.path), dest, log, confirmed });
    const failedPaths = new Set(results.filter((result) => result.error).map((result) => result.path));
    const failed = items.filter((item) => failedPaths.has(item.path));
    // Entries that got a counter appear under their new name, next to the one that was there.
    const renamed = results.filter((result) => !result.error && result.target && basename(result.target) !== basename(result.path));
    if (renamed.length) {
      const byPath = new Map(items.map((item) => [item.path, item]));
      const optimistic = new Set(renamed.map((result) => byPath.get(result.path)).filter((item) => item && !clashes(item)).map((item) => basename(item.path)));
      removeFrom(dest, optimistic);
      mutateListing(dest, (list) => [...list, ...renamed.map((result) => ({ ...byPath.get(result.path).entry, name: basename(result.target) }))]);
      toast(renamed.length === 1 ? `Name taken, kept both: ${basename(renamed[0].target)}` : `${renamed.length} names were taken, kept both`);
    }
    if (failed.length) {
      removeFrom(dest, new Set(failed.filter((item) => !clashes(item)).map((item) => basename(item.path))));
      for (const dir of sourceDirs) addTo(dir, failed.filter((item) => dirname(item.path) === dir));
      toastErrors(results.filter((result) => result.error).map((result) => result.error));
    }
    forgetClipPaths(items.filter((item) => !failedPaths.has(item.path)).map((item) => item.path));
  } catch (e) {
    removeFrom(dest, new Set(items.filter((item) => !clashes(item)).map((item) => basename(item.path))));
    for (const dir of sourceDirs) addTo(dir, items.filter((item) => dirname(item.path) === dir));
    toast(`Couldn't move: ${e}`, true);
  } finally {
    endOp(dirs);
    afterChange(dirs);
  }
}

/** Renames an entry of the open folder (case-only renames are handled in files::rename). */
async function renameEntry(oldName, newName) {
  const dir = S.cwd;
  const confirmed = await confirmProtected([joinPath(dir, oldName)], null, true, "Rename anyway");
  if (confirmed === null) return;
  const swap = (from, to) => (list) => list.map((entry) => (entry.name === from ? { ...entry, name: to } : entry));
  mutateListing(dir, swap(oldName, newName));
  if (FM.index.has(newName)) { selectOnly(newName); scrollToRow(FM.index.get(newName)); }
  beginOp([dir]);
  try {
    // → commands::rename → files::rename
    await invoke("rename", { from: joinPath(dir, oldName), to: joinPath(dir, newName), confirmed });
    if (FM.clip && FM.clip.paths.has(joinPath(dir, oldName))) forgetClipPaths([joinPath(dir, oldName)]);
  } catch (e) {
    mutateListing(dir, swap(newName, oldName));
    if (dir === S.cwd && FM.index.has(oldName)) selectOnly(oldName);
    toast(`Couldn't rename ${oldName}: ${e}`, true);
  } finally {
    endOp([dir]);
    afterChange([dir]);
  }
}

/**
 * New folder: a row appears at once and its name is edited in place. The folder is created on
 * the Thor when the name is confirmed; Escape removes the row again without touching the Thor.
 */
function newFolder() {
  if (!S.connected) return toast("Thor is not connected", true);
  if (FM.status !== "ready") return toast("The folder is still loading");
  if (FM.edit) return;
  const name = freeName("New folder");
  const entry = { name, dir: true, size: 0, mtime: Math.floor(Date.now() / 1000), pending: true };
  mutateListing(S.cwd, (list) => [...list, entry]);
  selectOnly(name);
  startRename(name, { isNew: true });
}

/** Creates the folder for a placeholder row (see newFolder) under its final name. */
async function createFolder(tempName, name) {
  const dir = S.cwd;
  const confirmed = await confirmProtected([], dir, false, "Create anyway");
  if (confirmed === null) {
    mutateListing(dir, (list) => list.filter((entry) => entry.name !== tempName));
    return;
  }
  if (name !== tempName) mutateListing(dir, (list) => list.map((entry) => (entry.name === tempName ? { ...entry, name } : entry)));
  if (FM.index.has(name)) selectOnly(name);
  beginOp([dir]);
  try {
    await invoke("make_dir", { path: joinPath(dir, name), confirmed }); // → commands::make_dir → files::mkdir
    mutateListing(dir, (list) => list.map((entry) => (entry.name === name ? { ...entry, pending: false } : entry)));
  } catch (e) {
    mutateListing(dir, (list) => list.filter((entry) => entry.name !== name));
    toast(`Couldn't create ${name}: ${e}`, true);
  } finally {
    endOp([dir]);
  }
}

/** Removes a placeholder row whose name editing was cancelled. */
function dropPlaceholder(name) {
  mutateListing(S.cwd, (list) => list.filter((entry) => !(entry.pending && entry.name === name)));
}

/** F2: rename the focused entry (or the only selected one). */
function renameFocused() {
  const entries = selectedEntries();
  const entry = focusedEntry() || (entries.length === 1 ? entries[0] : null);
  if (!entry) return toast("Select an entry first");
  if (!entry.pending) startRename(entry.name);
}

/**
 * Edits the name of a row in place. Enter or clicking elsewhere confirms, Escape cancels.
 * isNew: the row is a "New folder" placeholder (confirm creates it, cancel removes it).
 */
function startRename(name, { isNew = false } = {}) {
  if (FM.edit || !FM.index.has(name)) return;
  let finished = false;
  const finish = (commit, refocus) => {
    if (finished) return;
    finished = true;
    FM.edit = null;
    const value = input.value.trim();
    input.remove();
    row._content = null; // let renderRows rewrite the name cell
    renderRows();
    if (refocus) $("#filelist").focus({ preventScroll: true });
    if (commit) submitName(name, value, isNew);
    else if (isNew) dropPlaceholder(name);
  };
  FM.edit = { name, isNew, cancel: () => finish(false, false) };
  scrollToRow(FM.index.get(name));
  const row = ROWS.get(name);
  if (!row) { FM.edit = null; return; }
  const cell = row.children[1];
  const input = document.createElement("input");
  input.type = "text";
  input.className = "rename";
  input.spellcheck = false;
  input.value = name;
  cell.textContent = "";
  cell.append(input);
  input.onkeydown = (e) => {
    e.stopPropagation();
    if (e.key === "Enter") { e.preventDefault(); finish(true, true); }
    else if (e.key === "Escape") { e.preventDefault(); finish(false, true); }
  };
  input.onblur = () => finish(true, false);
  input.onmousedown = (e) => e.stopPropagation();
  input.ondblclick = (e) => e.stopPropagation();
  input.focus();
  // Files: preselect the name without extension, like Explorer.
  const dot = name.lastIndexOf(".");
  input.setSelectionRange(0, !isNew && dot > 0 && !S.entries.find((entry) => entry.name === name)?.dir ? dot : name.length);
}

/** Checks the edited name and starts the rename / folder creation. */
function submitName(oldName, value, isNew) {
  if (!value || value === oldName) {
    if (isNew) createFolder(oldName, oldName);
    return;
  }
  const problem = nameProblem(value, oldName);
  if (problem) {
    toast(problem, true);
    setTimeout(() => startRename(oldName, { isNew }), 0); // let the user fix it
    return;
  }
  if (isNew) createFolder(oldName, value);
  else renameEntry(oldName, value);
}

/**
 * Del: moves the selected entries into the Trash of their storage (trash.rs, shared with the Thor
 * app), at once and without asking: they can be restored from the Trash. Only folders outside the
 * storages (no Trash there) are deleted for good, after asking.
 */
async function deleteSelected() {
  const entries = selectedOrHint().filter((entry) => !entry.pending);
  if (!entries.length) return;
  if (!storageOf(S.cwd)) return deleteForGood(entries);
  const dir = S.cwd;
  const names = new Set(entries.map((entry) => entry.name));
  const paths = entries.map((entry) => joinPath(dir, entry.name));
  const confirmed = await confirmProtected(paths, null, true, "Move to Trash anyway");
  if (confirmed === null) return;
  mutateListing(dir, (list) => list.filter((entry) => !names.has(entry.name)));
  beginOp([dir]);
  try {
    const results = await invoke("trash_paths", { paths, confirmed }); // → commands::trash_paths → trash::move_in
    const errors = results.filter((result) => result.error);
    const failedNames = new Set(errors.map((result) => basename(result.path)));
    if (errors.length) mutateListing(dir, (list) => [...list, ...entries.filter((entry) => failedNames.has(entry.name))]);
    toastErrors(errors.map((result) => result.error));
    const trashed = entries.filter((entry) => !failedNames.has(entry.name));
    if (trashed.length) toast(`${itemsLabel(trashed)} moved to the Trash`);
    forgetClipPaths(trashed.map((entry) => joinPath(dir, entry.name)));
  } catch (e) {
    mutateListing(dir, (list) => [...list, ...entries]);
    toast(`Couldn't move to the Trash: ${e}`, true);
  } finally {
    endOp([dir]);
    afterChange([dir]);
  }
}

/** Deletes entries outside the storages for good, after asking (there is no Trash there). */
async function deleteForGood(entries) {
  const choice = await dialog({
    title: entries.length === 1 ? `Really delete “${entries[0].name}”?` : `Really delete ${entries.length} items?`,
    body: "This folder has no Trash – this can't be undone.",
    buttons: [["Cancel", null, ""], ["Delete", "rm", "danger solid"]],
    defaultValue: null,
  });
  if (choice !== "rm") return;
  const dir = S.cwd;
  const names = new Set(entries.map((entry) => entry.name));
  const paths = entries.map((entry) => joinPath(dir, entry.name));
  const confirmed = await confirmProtected(paths, null, true, "Delete anyway");
  if (confirmed === null) return;
  mutateListing(dir, (list) => list.filter((entry) => !names.has(entry.name)));
  beginOp([dir]);
  try {
    const results = await invoke("delete_paths", { paths, confirmed }); // → commands::delete_paths → files::delete_paths
    const errors = results.filter((result) => result.error);
    const failedNames = new Set(errors.map((result) => basename(result.path)));
    if (errors.length) mutateListing(dir, (list) => [...list, ...entries.filter((entry) => failedNames.has(entry.name))]);
    toastErrors(errors.map((result) => result.error));
    const deleted = entries.filter((entry) => !failedNames.has(entry.name));
    if (deleted.length) toast(`${itemsLabel(deleted)} deleted`);
    forgetClipPaths(deleted.map((entry) => joinPath(dir, entry.name)));
  } catch (e) {
    mutateListing(dir, (list) => [...list, ...entries]);
    toast(`Couldn't delete: ${e}`, true);
  } finally {
    endOp([dir]);
    afterChange([dir]);
  }
}

/** "Extract": unpacks the selected archive on the Thor into the open folder (via the copy queue). */
function extractSelected() {
  const entry = focusedEntry();
  if (!entry) return toast("Select an entry first");
  if (entry.dir || !ARCHIVE_RE.test(entry.name)) return toast("That's not an archive (zip, 7z, rar, tar …)", true);
  // Inside a game folder: skip single wrapper folders in the archive.
  const inLib = S.libs.some((lib) => S.cwd.startsWith(lib.path + "/"));
  enqueue([job(joinPath(S.cwd, entry.name), S.cwd, true, inLib, true)]);
}

$("#btn-mkdir").onclick = newFolder;

// ---------------------------------------------------------------- Context menu

/** The open context menu element (null if none). */
const MENU = { el: null };

function closeMenu() {
  if (!MENU.el) return;
  MENU.el.remove();
  MENU.el = null;
}

/**
 * Shows a context menu at (x, y). items: { label, kbd, run, disabled, danger } or "-" for a
 * separator. Arrow keys move between items, Enter runs one, Escape closes.
 */
function showMenu(x, y, items) {
  closeMenu();
  // No separator at the start, at the end or twice in a row.
  items = items.filter((item, i, all) => item !== "-" || (i > 0 && i < all.length - 1 && all[i - 1] !== "-"));
  const menu = el(`<div class="ctx" role="menu"></div>`);
  for (const item of items) {
    if (item === "-") { menu.append(el(`<div class="ctx-sep"></div>`)); continue; }
    const button = el(`<button class="ctx-item${item.danger ? " danger" : ""}" role="menuitem"><span></span><kbd></kbd></button>`);
    button.children[0].textContent = item.label;
    button.children[1].textContent = item.kbd || "";
    button.disabled = !!item.disabled;
    button.onclick = () => { closeMenu(); item.run(); };
    menu.append(button);
  }
  menu.onkeydown = (e) => {
    e.stopPropagation();
    const buttons = [...menu.querySelectorAll("button:not(:disabled)")];
    const at = buttons.indexOf(document.activeElement);
    if (e.key === "ArrowDown") buttons[(at + 1) % buttons.length]?.focus();
    else if (e.key === "ArrowUp") buttons[(at - 1 + buttons.length) % buttons.length]?.focus();
    else if (e.key === "Escape" || e.key === "Tab") { closeMenu(); $("#filelist").focus({ preventScroll: true }); }
    else return;
    e.preventDefault();
  };
  document.body.append(menu);
  const box = menu.getBoundingClientRect();
  menu.style.left = `${Math.max(4, Math.min(x, innerWidth - box.width - 4))}px`;
  menu.style.top = `${Math.max(4, Math.min(y, innerHeight - box.height - 4))}px`;
  MENU.el = menu;
  menu.querySelector("button:not(:disabled)")?.focus({ preventScroll: true });
}

document.addEventListener("mousedown", (e) => { if (MENU.el && !MENU.el.contains(e.target)) closeMenu(); }, true);
window.addEventListener("blur", closeMenu);
window.addEventListener("resize", closeMenu);
$("#filelist").addEventListener("scroll", closeMenu, { passive: true });

/**
 * Menu for the selected rows (DESIGN-UPDATE-5): Add to file pool | Cut, Copy, Paste | Rename,
 * Move to Trash (Delete outside the storages). Two entries that used to be in the toolbar's "More" menu are added only where they
 * apply: "Extract here" for one archive, "Use as games folder …" for one folder.
 */
function rowMenuItems() {
  const entries = selectedEntries().filter((entry) => !entry.pending);
  const one = entries.length === 1 ? entries[0] : null;
  const folder = one && one.dir ? joinPath(S.cwd, one.name) : null;
  const items = [
    { label: "Add to file pool", run: addSelectionToPool, disabled: !entries.length },
    "-",
    { label: "Cut", kbd: "Ctrl+X", run: () => setClip("cut"), disabled: !entries.length },
    { label: "Copy", kbd: "Ctrl+C", run: () => setClip("copy"), disabled: !entries.length },
    { label: "Paste", kbd: "Ctrl+V", run: () => pasteInto(S.cwd), disabled: !FM.clip },
    "-",
  ];
  if (one && !one.dir && ARCHIVE_RE.test(one.name)) items.push({ label: "Extract here", run: extractSelected });
  if (folder && storageOf(folder)) items.push({ label: "Scan for games …", run: () => scanForGames(folder) }); // scan.js
  if (folder && storageOf(folder) && scanFolder(storageOf(folder)) !== folder) items.push({ label: "Set as default scan folder", run: () => setScanFolder(folder) }); // scan.js
  if (folder && storageOf(folder) === "/sdcard" && scanFolder("/sdcard") === folder) {
    items.push({ label: SCAN.startHere ? "Don't open Files here at start" : "Open Files here at start", run: () => setStartInScan(!SCAN.startHere) }); // scan.js
  }
  if (folder) {
    const lib = libAt(folder);
    if (!lib) items.push({ label: "Use as games folder …", run: () => setGamesFolder() });
    else if (lib.custom) items.push({ label: "Stop using as games folder …", run: () => setGamesFolder() });
  }
  items.push("-");
  if (one) items.push({ label: "Rename", kbd: "F2", run: renameFocused });
  items.push({ label: "Properties", kbd: "Alt+Enter", run: showProperties, disabled: !entries.length }); // properties.js
  items.push({ label: storageOf(S.cwd) ? "Move to Trash" : "Delete", kbd: "Del", run: deleteSelected, danger: true, disabled: !entries.length });
  return items;
}

/**
 * Menu for the empty area of the list (DESIGN-UPDATE-5): Add files …, Add folder …, Paste (only
 * when something is cut or copied), New folder. Inside a games folder also "Import ES-DE info …"
 * (formerly in "More").
 */
function backgroundMenuItems() {
  const items = [
    { label: "Add files …", kbd: "Ctrl+O", run: pickFilesToSend }, // transfer.js
    { label: "Add folder …", run: pickFoldersToSend },
  ];
  if (FM.clip) items.push({ label: "Paste", kbd: "Ctrl+V", run: () => pasteInto(S.cwd) });
  items.push({ label: "New folder", kbd: "Ctrl+Shift+N", run: newFolder });
  if (storageOf(S.cwd)) items.push("-", { label: "Scan this folder for games …", run: () => scanForGames(S.cwd) }); // scan.js
  if (inLibrary(S.cwd)) items.push("-", { label: "Import ES-DE info …", run: importEsdeInfo }); // esde.js
  return items;
}

$("#filelist").addEventListener("contextmenu", (e) => {
  e.preventDefault();
  if (!S.connected || e.target.closest("input.rename")) return;
  const row = e.target.closest(".row");
  if (row) {
    if (!FM.picked.has(row._entry.name)) selectOnly(row._entry.name);
    else { FM.focus = row._entry.name; afterSelection(); }
    showMenu(e.clientX, e.clientY, rowMenuItems());
  } else {
    clearSelection();
    showMenu(e.clientX, e.clientY, backgroundMenuItems());
  }
});

/** Context menu key / Shift+F10: menu for the focused row (or the background). */
function openMenuForFocus() {
  const row = FM.focus !== null && ROWS.get(FM.focus);
  if (row && FM.picked.has(FM.focus)) {
    const box = row.getBoundingClientRect();
    showMenu(box.left + 40, box.bottom, rowMenuItems());
  } else {
    const box = $("#filelist").getBoundingClientRect();
    showMenu(box.left + 40, box.top + 20, backgroundMenuItems());
  }
}

// ---------------------------------------------------------------- Mouse: click and selection

/**
 * Mouse state:
 * start:    where the left button went down on a row ({ x, y, name }), null otherwise
 * deferred: a press on an already selected row: collapse the selection to it (or toggle it with
 *           Ctrl) on release, unless the press turned into a drag of the whole selection
 * down:     left button is held
 * items:    rows being dragged inside the window ([{ path, entry }]), null otherwise
 */
const DRAG = { start: null, deferred: null, down: false, items: null };

/** Minimum mouse movement (px) before a press on a row counts as a drag. */
const DRAG_THRESHOLD_PX = 8;

$("#filelist").addEventListener("mousedown", (e) => {
  if (e.target.closest(".mini, input.rename")) return;
  const row = e.target.closest(".row");
  $("#filelist").focus({ preventScroll: true });
  if (!row) {
    // A press on the scrollbar also lands on the list element; that must not start a band.
    const onScrollbar = e.clientX - $("#filelist").getBoundingClientRect().left >= $("#filelist").clientWidth;
    if (e.button === 0 && !FM.edit && !onScrollbar) startBand(e);
    return;
  }
  const name = row._entry.name;
  const ctrl = e.ctrlKey || e.metaKey;
  if (e.button !== 0) return; // right button: handled by "contextmenu"
  if (e.shiftKey) selectRange(name, ctrl);
  else if (ctrl && !FM.picked.has(name)) toggleSelect(name);
  else if (ctrl || FM.picked.has(name)) { DRAG.deferred = { name, toggle: ctrl }; FM.focus = name; afterSelection(); }
  else selectOnly(name);
  if (!row._entry.pending) DRAG.start = { x: e.clientX, y: e.clientY, name };
});

$("#filelist").addEventListener("dblclick", (e) => {
  if (e.target.closest(".mini, input.rename")) return;
  const row = e.target.closest(".row");
  if (row) openEntry(row._entry);
});

$("#filelist").addEventListener("click", (e) => {
  const button = e.target.closest(".mini");
  if (!button || !FM.lib) return;
  const name = button.closest(".row")._entry.name;
  pickSystem(joinPath(S.cwd, name), FM.lib.systems[name]);
});

document.addEventListener("mousedown", (e) => { if (e.button === 0) DRAG.down = true; }, true);
document.addEventListener("mouseup", (e) => {
  if (e.button !== 0) return;
  DRAG.down = false;
  if (DRAG.items) finishInternalDrag(e);
  else if (DRAG.deferred && FM.index.has(DRAG.deferred.name)) {
    if (DRAG.deferred.toggle) toggleSelect(DRAG.deferred.name);
    else selectOnly(DRAG.deferred.name);
  }
  if (BAND.active) endBand();
  DRAG.start = null;
  DRAG.deferred = null;
}, true);

document.addEventListener("mousemove", (e) => {
  if (BAND.active) return updateBand(e);
  if (DRAG.items) return moveInternalDrag(e);
  const start = DRAG.start;
  if (!start || !DRAG.down || S.modalOpen) return;
  if (Math.hypot(e.clientX - start.x, e.clientY - start.y) < DRAG_THRESHOLD_PX) return;
  DRAG.start = null;
  DRAG.deferred = null;
  beginInternalDrag(e);
});

// ---------------------------------------------------------------- Rubber band selection

/** Rubber band: start point in list content coordinates, selection before it started, last event. */
const BAND = { active: false, x0: 0, y0: 0, base: null, moved: false, last: null };

function startBand(e) {
  const list = $("#filelist");
  const box = list.getBoundingClientRect();
  BAND.active = true;
  BAND.moved = false;
  BAND.x0 = e.clientX - box.left + list.scrollLeft;
  BAND.y0 = e.clientY - box.top + list.scrollTop;
  // Ctrl: add to / toggle in the existing selection; otherwise start fresh.
  BAND.base = e.ctrlKey || e.metaKey ? new Set(FM.picked) : new Set();
  if (!(e.ctrlKey || e.metaKey)) clearSelection();
}

function updateBand(e) {
  BAND.last = e;
  const list = $("#filelist");
  const box = list.getBoundingClientRect();
  const x = Math.min(Math.max(e.clientX - box.left, 0), list.clientWidth) + list.scrollLeft;
  const y = Math.min(Math.max(e.clientY - box.top, 0), list.clientHeight) + list.scrollTop;
  if (!BAND.moved && Math.hypot(x - BAND.x0, y - BAND.y0) < 4) return;
  BAND.moved = true;
  const band = $("#band");
  const top = Math.min(BAND.y0, y);
  const bottom = Math.max(BAND.y0, y);
  band.classList.remove("hidden");
  band.style.left = `${Math.min(BAND.x0, x)}px`;
  band.style.top = `${top}px`;
  band.style.width = `${Math.abs(x - BAND.x0)}px`;
  band.style.height = `${bottom - top}px`;
  // Rows (and grid tiles) have a fixed size, so the covered ones follow from the band's edges.
  const count = S.shown.length;
  const { cols, w, h } = layout(); // files.js
  const firstLine = Math.floor(top / h);
  const lastLine = Math.floor(Math.max(top, bottom - 1) / h);
  const left = Math.min(BAND.x0, x);
  const right = Math.max(BAND.x0, x);
  const firstCol = w ? Math.min(cols - 1, Math.floor(left / w)) : 0;
  const lastCol = w ? Math.min(cols - 1, Math.floor(Math.max(left, right - 1) / w)) : 0;
  const covered = [];
  for (let line = firstLine; line <= lastLine; line++) {
    for (let col = firstCol; col <= lastCol; col++) {
      const i = line * cols + col;
      if (i < count) covered.push(i);
    }
  }
  const picked = new Set(BAND.base);
  for (const i of covered) {
    const name = S.shown[i].name;
    if (BAND.base.has(name)) picked.delete(name);
    else picked.add(name);
  }
  FM.picked = picked;
  if (covered.length) FM.focus = S.shown[y > BAND.y0 ? covered[covered.length - 1] : covered[0]].name;
  afterSelection();
  autoScroll(e, true);
}

function endBand() {
  BAND.active = false;
  $("#band").classList.add("hidden");
  stopAutoScroll();
}

// ---------------------------------------------------------------- Auto-scroll while dragging

/** Scrolls the list while the mouse is near its top or bottom edge during a drag or rubber band. */
const AUTOSCROLL = { frame: 0, speed: 0, last: null };
const AUTOSCROLL_EDGE_PX = 28;
const AUTOSCROLL_MAX_PX = 30;

/** outsideToo: also scroll when the mouse is above/below the list (rubber band). */
function autoScroll(e, outsideToo) {
  const box = $("#filelist").getBoundingClientRect();
  const inside = e.clientX >= box.left && e.clientX <= box.right && e.clientY >= box.top && e.clientY <= box.bottom;
  let speed = 0;
  if (inside || outsideToo) {
    if (e.clientY < box.top + AUTOSCROLL_EDGE_PX) speed = -Math.ceil((box.top + AUTOSCROLL_EDGE_PX - e.clientY) / 2);
    else if (e.clientY > box.bottom - AUTOSCROLL_EDGE_PX) speed = Math.ceil((e.clientY - box.bottom + AUTOSCROLL_EDGE_PX) / 2);
  }
  AUTOSCROLL.speed = Math.max(-AUTOSCROLL_MAX_PX, Math.min(AUTOSCROLL_MAX_PX, speed));
  AUTOSCROLL.last = e;
  if (AUTOSCROLL.speed && !AUTOSCROLL.frame) AUTOSCROLL.frame = requestAnimationFrame(stepAutoScroll);
}

function stepAutoScroll() {
  AUTOSCROLL.frame = 0;
  if (!AUTOSCROLL.speed || !(BAND.active || DRAG.items)) return;
  const list = $("#filelist");
  const before = list.scrollTop;
  list.scrollTop += AUTOSCROLL.speed;
  if (list.scrollTop === before) return; // reached the end
  renderRows();
  // Re-run the move handler: it updates the band / drop target and schedules the next step.
  if (BAND.active) updateBand(AUTOSCROLL.last);
  else moveInternalDrag(AUTOSCROLL.last);
}

function stopAutoScroll() {
  AUTOSCROLL.speed = 0;
  cancelAnimationFrame(AUTOSCROLL.frame);
  AUTOSCROLL.frame = 0;
}

// ---------------------------------------------------------------- Dragging rows inside the window
//
// Dragging selected rows onto a folder row or a breadcrumb moves them there (hold Ctrl to copy);
// onto the file pool in the sidebar collects them. Outside the window nothing happens: the drag
// simply has no target there (drag-out to other programs was removed in DESIGN-UPDATE-5).

function beginInternalDrag(e) {
  const entries = selectedEntries().filter((entry) => !entry.pending);
  if (!entries.length) return;
  DRAG.items = entries.map((entry) => ({ path: joinPath(S.cwd, entry.name), entry: { ...entry } }));
  DRAG.label = itemsLabel(entries);
  document.body.classList.add("dragging");
  $("#drag-ghost").classList.remove("hidden");
  moveInternalDrag(e);
}

/** The folder under the mouse that the dragged rows could go into: { path, row } or null. */
function dropTargetAt(x, y) {
  const under = document.elementFromPoint(x, y);
  if (!under) return null;
  // The file pool only collects, it never moves anything.
  if (under.closest("#pool")) return { pool: true };
  const row = under.closest("#filelist .row");
  if (row) {
    const entry = row._entry;
    const path = joinPath(S.cwd, entry.name);
    if (!entry.dir || entry.pending || DRAG.items.some((item) => item.path === path)) return null;
    return { path, row: entry.name };
  }
  const crumb = under.closest("#crumbs button[data-path]");
  if (crumb && crumb.dataset.path !== S.cwd) return { path: crumb.dataset.path, crumb };
  return null;
}

function moveInternalDrag(e) {
  if (!e) return;
  const copy = e.ctrlKey || e.metaKey;
  const target = dropTargetAt(e.clientX, e.clientY);
  const ghost = $("#drag-ghost");
  ghost.style.transform = `translate(${e.clientX + 14}px, ${e.clientY + 14}px)`;
  if (target && target.pool) ghost.textContent = `Add ${DRAG.label} to the file pool (the Thor stays untouched)`;
  else ghost.textContent = target ? `${copy ? "Copy" : "Move"} ${DRAG.label} to ${basename(target.path) || target.path}` : DRAG.label;
  ghost.classList.toggle("copy", copy);
  const rowName = target && target.row ? target.row : null;
  if (FM.dropTarget !== rowName) { FM.dropTarget = rowName; renderRows(); }
  document.querySelectorAll("#crumbs button.drop").forEach((button) => button !== (target && target.crumb) && button.classList.remove("drop"));
  if (target && target.crumb) target.crumb.classList.add("drop");
  $("#pool").classList.toggle("drop", !!(target && target.pool));
  autoScroll(e, false);
}

function endInternalDrag() {
  DRAG.items = null;
  document.body.classList.remove("dragging");
  $("#drag-ghost").classList.add("hidden");
  document.querySelectorAll("#crumbs button.drop").forEach((button) => button.classList.remove("drop"));
  $("#pool").classList.remove("drop");
  stopAutoScroll();
  if (FM.dropTarget !== null) { FM.dropTarget = null; renderRows(); }
}

function finishInternalDrag(e) {
  const items = DRAG.items;
  const target = dropTargetAt(e.clientX, e.clientY);
  endInternalDrag();
  if (!target) return;
  if (target.pool) return reportPoolAdd(addToPool(items), items.length); // collects only
  // Direct drop onto a folder: asks first if it is a lot, or if a folder would be moved
  // (see guardedTransfer in pool.js).
  guardedTransfer(target.path, items, !(e.ctrlKey || e.metaKey), true);
}

// Selecting text or starting a browser drag of text must not happen while rows are pressed, dragged
// or rubber-banded. (CSS user-select: none already covers this; this is the second line of defence
// for engines that ignore it. Text fields are left alone.)
const inTextField = (node) => !!(node && (node.nodeType === 1 ? node : node.parentElement)?.closest("input, textarea"));
document.addEventListener("selectstart", (e) => {
  if ((DRAG.start || DRAG.deferred || DRAG.items || BAND.active) && !inTextField(e.target)) e.preventDefault();
}, true);
document.addEventListener("dragstart", (e) => { if (!inTextField(e.target)) e.preventDefault(); }, true);
