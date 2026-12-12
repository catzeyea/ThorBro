// ThorBro UI – back up and restore the Thor's setup (saves/setup.rs in Rust): ES-DE gamelists,
// favorites, collections, settings and ticked emulator settings go into one dated zip on the PC.
// Restore shows a preview first, makes a safety backup of the current state, then merges the zip
// into the Thor. Saves are not part of it (they have their own sync); covers and videos are not either.
"use strict";

/** Opens the dialog with the two parts "Back up" and "Restore". */
async function openSetupBackup() {
  if (!S.connected) return toast("Thor is not connected", true);
  await modal((box, close) => {
    box.append(el(`<div class="modal-head"><h2>Back up and restore the Thor setup</h2>
      <p class="dim">ES-DE gamelists, favorites and collections, plus the settings of emulators you tick. One zip on the PC. Saves have their own sync; covers and videos are not included.</p></div>`));
    const body = el(`<div class="modal-body setupbk"></div>`);
    box.append(body);
    const foot = el(`<div class="modal-foot"><span class="dim setupbk-msg"></span><span style="flex:1"></span><button id="setupbk-close">Close</button></div>`);
    box.append(foot);
    $("#setupbk-close", foot).onclick = () => close();
    const msg = (text) => { $(".setupbk-msg", foot).textContent = text; };

    const backupSec = el(`<section class="setupbk-sec"><h3>Back up</h3><p class="dim setupbk-loading">Looking at the Thor …</p><div class="setupbk-list"></div><div class="setupbk-actions"></div></section>`);
    const restoreSec = el(`<section class="setupbk-sec"><h3>Restore</h3><p class="dim">Pick a backup. You see what would change before anything is written, and the current state is backed up first.</p><div class="setupbk-files"></div><div class="setupbk-preview"></div></section>`);
    body.append(backupSec, restoreSec);

    // ---- backup
    (async () => {
      let list;
      try { list = await invoke("setup_candidates"); } // → commands::setup_candidates
      catch (e) { $(".setupbk-loading", backupSec).textContent = `Couldn't look at the Thor: ${e}`; return; }
      $(".setupbk-loading", backupSec).textContent = list.length ? "Tick what to include." : "No ES-DE or emulator settings folders found on the Thor.";
      const holder = $(".setupbk-list", backupSec);
      for (const c of list) {
        const row = el(`<label class="cleanup-row"><input type="checkbox" class="setupbk-pick"><span class="cleanup-path"></span><span class="dim cleanup-size"></span></label>`);
        const input = row.querySelector("input");
        input.dataset.id = c.id;
        input.checked = c.default_on;
        row.querySelector(".cleanup-path").textContent = c.label;
        row.title = c.path + (c.checked ? "" : "\nThe usual location, not yet confirmed on a Thor.");
        row.querySelector(".cleanup-size").textContent = human(c.size);
        holder.append(row);
      }
      if (!list.length) return;
      const btn = el(`<button class="primary">Create backup</button>`);
      btn.onclick = async () => {
        const ids = [...holder.querySelectorAll("input:checked")].map((i) => i.dataset.id);
        if (!ids.length) return toast("Tick something first.", true);
        btn.disabled = true;
        msg("Copying from the Thor … this can take a minute.");
        try {
          const made = await invoke("setup_backup", { ids }); // → commands::setup_backup
          msg("");
          toast(`Backup created: ${made.name}`);
          loadFiles();
        } catch (e) { msg(""); toast(String(e), true); }
        btn.disabled = false;
      };
      $(".setupbk-actions", backupSec).append(btn);
    })();

    // ---- restore
    const files = $(".setupbk-files", restoreSec);
    const preview = $(".setupbk-preview", restoreSec);
    async function loadFiles() {
      let backups = [];
      try { backups = await invoke("setup_backups"); } catch { /* none */ } // → commands::setup_backups
      files.replaceChildren();
      for (const b of backups) {
        const row = el(`<div class="setupbk-file"><span class="cleanup-path"></span><span class="dim"></span><button class="flat">Preview restore</button></div>`);
        row.querySelector(".cleanup-path").textContent = b.name;
        row.querySelector(".dim").textContent = human(b.size);
        row.querySelector("button").onclick = () => showPreview(b.path, b.name);
        files.append(row);
      }
      if (!backups.length) files.append(el(`<p class="dim">No backups yet.</p>`));
      const other = el(`<button class="flat">Choose another backup file …</button>`);
      other.onclick = async () => {
        const path = await T.dialog.open({ title: "Choose a ThorBro setup backup", filters: [{ name: "Zip", extensions: ["zip"] }] });
        if (path) showPreview(path, basename(path));
      };
      files.append(other);
    }
    async function showPreview(archive, name) {
      preview.replaceChildren(el(`<p class="dim">Comparing with the Thor …</p>`));
      let items;
      try { items = await invoke("setup_preview", { archive }); } // → commands::setup_preview
      catch (e) { preview.replaceChildren(el(`<p class="warn"></p>`)); preview.firstChild.textContent = String(e); return; }
      const head = el(`<h4></h4>`);
      head.textContent = `Restore from ${name}`;
      const rows = items.map((it) => {
        const row = el(`<label class="cleanup-row"><input type="checkbox" class="setupbk-rpick"><span class="cleanup-path"></span><span class="dim cleanup-size"></span></label>`);
        const input = row.querySelector("input");
        input.dataset.id = it.id;
        input.disabled = it.missing_root;
        input.checked = !it.missing_root;
        row.querySelector(".cleanup-path").textContent = it.label;
        row.querySelector(".cleanup-size").textContent = it.missing_root
          ? "storage not available, skipped"
          : `${it.new} new · ${it.changed} overwritten · ${it.same} same`;
        if (it.changed_examples.length) row.title = `Overwritten, e.g.:\n${it.changed_examples.join("\n")}`;
        return row;
      });
      const note = el(`<p class="dim">Files from the backup replace files with the same name. Files that are only on the Thor stay. Your current state is backed up first.</p>`);
      const go = el(`<button class="danger">Restore ticked</button>`);
      go.onclick = async () => {
        const ids = [...preview.querySelectorAll("input.setupbk-rpick:checked")].map((i) => i.dataset.id);
        if (!ids.length) return toast("Tick something first.", true);
        go.disabled = true;
        msg("Backing up the current state, then restoring …");
        try {
          const safety = await invoke("setup_restore", { archive, ids }); // → commands::setup_restore
          msg("");
          toast(safety ? "Restored. The previous state is in the backup list." : "Restored.");
          loadFiles();
          preview.replaceChildren(el(`<p>Done. Restart ES-DE on the Thor to see the changes.</p>`));
        } catch (e) { msg(""); toast(String(e), true); go.disabled = false; }
      };
      preview.replaceChildren(head, ...rows, note, go);
    }
    loadFiles();
  }, { wide: true });
}
