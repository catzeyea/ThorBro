// ThorBro UI – the Trash (trash.rs in Rust): one per storage in <storage>/ThorBro/trash, shared with
// the Thor app. Del in Files moves entries there (files-actions.js: deleteSelected). This dialog lists
// everything in the Trash of all storages and offers Restore, Delete for good and Empty Trash.
// Emptying and "Delete for good" ask first and are the only ways to delete for good.
"use strict";

/** "5 Dec, 23:40" for a time in milliseconds (0 = unknown). */
function trashTime(millis) {
  if (!millis) return "unknown time";
  return new Date(millis).toLocaleString(undefined, { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" });
}

/** Opens the Trash dialog. */
async function openTrash() {
  if (!S.connected) return toast("Thor is not connected", true);
  let items;
  try {
    items = await invoke("trash_list"); // → commands::trash_list → trash::list
  } catch (e) {
    return toast(`Couldn't read the Trash: ${e}`, true);
  }
  modal((box, close) => {
    box.append(el(`<div class="modal-head"><h2>Trash</h2><p class="dim">Shared with the ThorBro app on the Thor. Restore puts an item back where it came from.</p></div>`));
    const body = el(`<div class="modal-body trash-list"></div>`);
    box.append(body);
    const foot = el(`<div class="modal-foot">
        <button class="danger flat" id="trash-empty">Empty Trash</button>
        <span style="flex:1"></span>
        <button class="danger" id="trash-delete">Delete for good</button>
        <button id="trash-restore" class="primary">Restore</button>
        <button id="trash-close">Close</button></div>`);
    box.append(foot);
    const checked = new Set();
    const buttons = () => {
      $("#trash-restore", foot).disabled = !checked.size;
      $("#trash-delete", foot).disabled = !checked.size;
      $("#trash-empty", foot).disabled = !items.length;
    };
    const render = () => {
      body.replaceChildren();
      if (!items.length) body.append(el(`<p class="dim trash-empty">The Trash is empty.</p>`));
      for (const item of items) {
        const row = el(`<label class="trash-row"><input type="checkbox"><span>${item.dir ? "📁" : "📄"}</span>
            <div style="min-width:0"><div class="nm"></div><div class="why"></div></div><span class="dim trash-meta"></span></label>`);
        $(".nm", row).textContent = item.name;
        $(".why", row).textContent = item.origin ? `from ${dirname(item.origin)}` : "origin unknown";
        $(".why", row).title = item.origin || item.path;
        $(".trash-meta", row).textContent = `${human(item.size)} · ${trashTime(item.deleted_at)}`;
        const box_ = $("input", row);
        box_.checked = checked.has(item.path);
        box_.onchange = () => { if (box_.checked) checked.add(item.path); else checked.delete(item.path); buttons(); };
        body.append(row);
      }
      buttons();
    };
    const drop = (paths) => {
      const gone = new Set(paths);
      items = items.filter((item) => !gone.has(item.path));
      for (const path of paths) checked.delete(path);
      render();
    };

    $("#trash-close", foot).onclick = () => close(null);
    $("#trash-restore", foot).onclick = async () => {
      const chosen = items.filter((item) => checked.has(item.path));
      const restored = await restoreTrashItems(chosen);
      drop(restored);
    };
    $("#trash-delete", foot).onclick = async () => {
      const chosen = items.filter((item) => checked.has(item.path));
      drop(await deleteTrashItems(chosen, box, close, false));
    };
    $("#trash-empty", foot).onclick = async () => {
      drop(await deleteTrashItems(items.slice(), box, close, true));
    };
    render();
  }, { wide: true });
}

/** Restores `items` one by one; asks for another folder when the saved place can't be used. Returns the restored paths. */
async function restoreTrashItems(items) {
  const restored = [];
  const changedDirs = new Set();
  for (const item of items) {
    try {
      // → commands::trash_restore → trash::restore
      const to = await invoke("trash_restore", { path: item.path, to: null });
      restored.push(item.path);
      changedDirs.add(dirname(to));
    } catch (e) {
      if (!(e && e.needs_location)) { toast(`${item.name}: ${(e && e.reason) || e}`, true); continue; }
      const here = S.cwd && storageOf(S.cwd) === storageOf(item.path) ? S.cwd : null;
      toast(`${item.name} can't go back: ${e.reason}${here ? "" : " – open a folder on the same storage in Files and try again"}`, true);
      if (!here) continue;
      try {
        const to = await invoke("trash_restore", { path: item.path, to: here });
        restored.push(item.path);
        changedDirs.add(dirname(to));
        toast(`${item.name} restored to ${here}`);
      } catch (e2) {
        toast(`${item.name}: ${(e2 && e2.reason) || e2}`, true);
      }
    }
  }
  if (restored.length) toast(`${restored.length === 1 ? "1 item" : `${restored.length} items`} restored`);
  for (const dir of changedDirs) refreshListing(dir);
  return restored;
}

/**
 * Deletes `items` from the Trash for good after asking (`all`: "Empty Trash"). The question is asked
 * in place of the Trash dialog, which is opened again afterwards. Returns the deleted paths.
 */
async function deleteTrashItems(items, box, close, all) {
  if (!items.length) return [];
  close(null);
  const what = all ? "everything in the Trash" : items.length === 1 ? `“${items[0].name}”` : `${items.length} items`;
  const choice = await dialog({
    title: all ? "Empty the Trash?" : `Delete ${what} for good?`,
    body: `This deletes ${what} for good (${human(items.reduce((sum, item) => sum + item.size, 0))}), also from the Trash on the Thor. It can't be undone.`,
    buttons: [["Cancel", null, ""], [all ? "Empty Trash" : "Delete for good", "rm", "danger solid"]],
    defaultValue: null,
  });
  let deleted = [];
  if (choice === "rm") {
    try {
      const results = await invoke("trash_delete", { paths: items.map((item) => item.path) }); // → trash::delete
      toastErrors(results.filter((result) => result.error).map((result) => result.error));
      deleted = results.filter((result) => !result.error).map((result) => result.path);
      if (deleted.length) toast(`${deleted.length === 1 ? "1 item" : `${deleted.length} items`} deleted for good`);
    } catch (e) {
      toast(`Couldn't delete: ${e}`, true);
    }
  }
  openTrash();
  return deleted;
}

$("#side-trash").onclick = openTrash;
