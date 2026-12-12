// ThorBro UI – Properties dialog (issue #119): right-click → Properties or Alt+Enter, for one or
// several selected items. It opens at once with what the list already knows (name, type, size of a
// file, modified time), then fills in owner, permissions, storage and free space (commands::properties)
// and, for folders, the summed size and item counts with a spinner (commands::folder_totals, can take
// a while). Several items show total size and counts. "Copy path" puts the path(s) on the clipboard.
// Read-only, no animation (the spinner is the existing one).
"use strict";

function propTime(seconds) {
  return seconds ? new Date(seconds * 1000).toLocaleString() : "unknown";
}

/** Opens the dialog for the selected entries (or the one under the cursor). */
function showProperties() {
  const entries = selectedEntries().filter((entry) => !entry.pending);
  if (!entries.length) return toast("Select a file or folder first");
  if (!S.connected) return toast("Thor is not connected", true);
  const paths = entries.map((entry) => joinPath(S.cwd, entry.name));
  const one = entries.length === 1 ? entries[0] : null;
  const anyDir = entries.some((entry) => entry.dir);
  const knownSize = entries.reduce((sum, entry) => sum + (entry.dir ? 0 : entry.size || 0), 0);
  modal((box, close) => {
    box.append(el(`<div class="modal-head"><h2></h2></div>`));
    box.querySelector("h2").textContent = one ? `Properties: ${one.name}` : `Properties: ${entries.length} items`;
    const body = el(`<div class="modal-body props-grid"></div>`);
    const cells = {};
    const row = (key, label, value = "…") => {
      const line = el(`<div class="props-row"><span class="dim"></span><span class="props-val"></span></div>`);
      line.firstElementChild.textContent = label;
      cells[key] = line.lastElementChild;
      cells[key].textContent = value;
      body.append(line);
    };
    if (one) {
      row("name", "Name", one.name);
      row("path", "Path", paths[0]);
      row("type", "Type", one.dir ? "Folder" : "File");
    } else {
      row("path", "In", S.cwd);
      row("type", "Items", `${entries.filter((e) => e.dir).length} folders, ${entries.filter((e) => !e.dir).length} files`);
    }
    row("size", "Size", anyDir ? "…" : human(knownSize));
    if (anyDir) row("count", "Contains", "…");
    if (one) {
      row("mtime", "Modified", one.mtime ? propTime(one.mtime) : "…");
      row("owner", "Owner", "…");
      row("mode", "Permissions", "…");
    }
    row("storage", "Storage", "…");
    row("free", "Free space", "…");
    box.append(body);
    const foot = el(`<div class="modal-foot"><button id="props-copy">Copy path</button><span style="flex:1"></span><button class="primary" id="props-close">Close</button></div>`);
    foot.querySelector("#props-close").onclick = () => close(null);
    foot.querySelector("#props-copy").onclick = async () => {
      try { await navigator.clipboard.writeText(paths.join("\n")); toast("Path copied"); }
      catch (_) { toast(paths.join(" "), false); }
    };
    box.append(foot);
    setTimeout(() => foot.querySelector("#props-close").focus(), 0);

    // Quick facts first, the folder walk afterwards. The dialog may be closed meanwhile: the cells just keep their text.
    invoke("properties", { paths }).then((result) => { // → commands::properties
      const first = result.items[0];
      if (one && first && !first.error) {
        cells.owner.textContent = first.owner || "unknown";
        cells.mode.textContent = first.mode || "unknown";
        cells.mtime.textContent = propTime(first.mtime);
      } else if (one) {
        for (const key of ["owner", "mode"]) cells[key].textContent = "unknown";
      }
      const storage = result.storage;
      cells.storage.textContent = storage ? (storage.root === "/sdcard" ? "Internal storage" : `SD card (${storage.root.replace("/storage/", "")})`) : "unknown";
      cells.free.textContent = storage && storage.free != null ? human(storage.free) : "unknown";
    }).catch(() => { for (const key of ["owner", "mode", "storage", "free"]) if (cells[key]) cells[key].textContent = "unknown"; });
    if (anyDir) {
      cells.size.textContent = "calculating …";
      cells.count.innerHTML = `<span class="spin"></span>`;
      invoke("folder_totals", { paths }).then((totals) => { // → commands::folder_totals
        cells.size.textContent = human(totals.bytes);
        cells.count.textContent = `${totals.files} ${totals.files === 1 ? "file" : "files"}, ${totals.folders} ${totals.folders === 1 ? "folder" : "folders"}`;
      }).catch(() => { cells.size.textContent = "unknown"; cells.count.textContent = "unknown"; });
    }
  });
}
