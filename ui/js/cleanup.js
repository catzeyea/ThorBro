// ThorBro UI – library cleanup (cleanup.rs in Rust): size per console, duplicates, broken archives
// and junk in a games folder on the Thor. Everything is a preview; nothing is removed unless the
// user ticks it and presses "Move to Trash" (files go to the Trash and can be restored there).
"use strict";

/** Opens the cleanup dialog for a games folder (the first one when none is given). */
async function openCleanup(libPath) {
  const libs = S.libs || [];
  if (!libs.length) { toast("No games folder found yet.", true); return; }
  await modal((box, close) => {
    box.append(el(`<div class="modal-head"><h2>Clean up the library</h2>
      <p class="dim">Shows sizes, duplicates, broken archives and junk. Nothing is removed until you tick it and press <b>Move to Trash</b>; the Trash keeps it until you empty it.</p></div>`));
    const body = el(`<div class="modal-body cleanup"></div>`);
    box.append(body);
    const foot = el(`<div class="modal-foot"><button id="cleanup-trash" class="danger" disabled>Move to Trash</button><span class="cleanup-sel dim"></span><span style="flex:1"></span><button id="cleanup-rescan">Scan again</button><button id="cleanup-close">Close</button></div>`);
    box.append(foot);
    const picker = el(`<select id="cleanup-lib" aria-label="Games folder"></select>`);
    for (const lib of libs) picker.append(new Option(lib.path, lib.path));
    picker.value = libs.some((lib) => lib.path === libPath) ? libPath : libs[0].path;
    const status = el(`<p class="dim cleanup-status" aria-live="polite"></p>`);
    const results = el(`<div class="cleanup-results"></div>`);
    body.append(...(libs.length > 1 ? [picker] : []), status, results);
    $("#cleanup-close", foot).onclick = () => close();

    const ticked = () => [...results.querySelectorAll("input.cleanup-pick:checked")];
    const updateFoot = () => {
      const picks = ticked();
      const size = picks.reduce((sum, input) => sum + Number(input.dataset.size || 0), 0);
      $("#cleanup-trash", foot).disabled = !picks.length;
      $(".cleanup-sel", foot).textContent = picks.length ? `${picks.length} ticked, ${human(size)}` : "";
    };

    const fileRow = (file, extra = "") => {
      const row = el(`<label class="cleanup-row"><input type="checkbox" class="cleanup-pick"><span class="cleanup-path"></span><span class="dim cleanup-size"></span></label>`);
      const input = row.querySelector("input");
      input.dataset.path = file.path;
      input.dataset.size = file.size;
      input.onchange = updateFoot;
      row.querySelector(".cleanup-path").textContent = file.path.slice(picker.value.length + 1);
      row.querySelector(".cleanup-size").textContent = extra ? `${human(file.size)} · ${extra}` : human(file.size);
      return row;
    };
    const section = (title, note, count) => {
      const sec = el(`<section class="cleanup-sec"><h3></h3><p class="dim"></p></section>`);
      sec.querySelector("h3").textContent = `${title} (${count})`;
      sec.querySelector("p").textContent = note;
      return sec;
    };
    const tickAll = (sec, label) => {
      const btn = el(`<button type="button" class="flat">${esc(label)}</button>`);
      btn.onclick = () => { sec.querySelectorAll("input.cleanup-pick").forEach((i) => { i.checked = true; }); updateFoot(); };
      sec.querySelector("p").after(btn);
    };

    const render = (report) => {
      const parts = [];
      const sizes = section("Size per console", `${report.files} files, ${human(report.bytes)} in total.`, report.systems.length);
      const max = Math.max(1, ...report.systems.map((s) => s.bytes));
      for (const sys of report.systems) {
        const row = el(`<div class="cleanup-size-row"><span class="cleanup-sys"></span><span class="cleanup-bar"><i></i></span><span class="dim cleanup-n"></span></div>`);
        row.querySelector(".cleanup-sys").textContent = sys.folder;
        row.querySelector("i").style.width = `${Math.max(1, Math.round((sys.bytes / max) * 100))}%`;
        row.querySelector(".cleanup-n").textContent = `${human(sys.bytes)} · ${sys.files} files`;
        sizes.append(row);
      }
      parts.push(sizes);

      const dups = section("Duplicates", "Identical: same size and checksum. Same name: the same game name and file type with another region or version. Keep one per group.", report.duplicates.length);
      report.duplicates.forEach((group) => {
        const g = el(`<div class="cleanup-group"><div class="cleanup-group-head"></div></div>`);
        g.querySelector(".cleanup-group-head").textContent = group.kind === "identical" ? "Identical content" : "Same name, different file";
        group.files.forEach((file) => g.append(fileRow(file)));
        const extras = el(`<button type="button" class="flat">Tick all but the first</button>`);
        extras.onclick = () => { g.querySelectorAll("input.cleanup-pick").forEach((i, n) => { i.checked = n > 0; }); updateFoot(); };
        g.append(extras);
        dups.append(g);
      });
      if (report.hash_skipped) dups.append(el(`<p class="dim">${report.hash_skipped} group${report.hash_skipped === 1 ? "" : "s"} of equal-size files were too big to compare by content.</p>`));
      parts.push(dups);

      const broken = section("Broken archives", "Empty files and archives with a wrong header or a missing end (often unfinished downloads). This looks at the header and the end of the file; it can't check every byte.", report.broken.length);
      report.broken.forEach((b) => broken.append(fileRow(b, b.reason)));
      if (report.broken.length) tickAll(broken, "Tick all");
      parts.push(broken);

      const junk = section("Junk next to games", "Files like .nfo, .txt and .url directly inside a console folder. systeminfo.txt is never listed.", report.junk.length);
      report.junk.forEach((f) => junk.append(fileRow(f)));
      if (report.junk.length) tickAll(junk, "Tick all");
      parts.push(junk);
      results.replaceChildren(...parts);
      updateFoot();
    };

    let busy = false;
    const scan = async () => {
      if (busy) return;
      busy = true;
      $("#cleanup-rescan", foot).disabled = true;
      results.replaceChildren();
      status.textContent = "Looking through the games folder on the Thor … this can take a minute for large libraries.";
      try {
        const report = await invoke("cleanup_scan", { root: picker.value }); // → commands::cleanup_scan → cleanup::scan
        status.textContent = "";
        render(report);
      } catch (e) {
        status.textContent = `Couldn't scan: ${e}`;
      }
      busy = false;
      $("#cleanup-rescan", foot).disabled = false;
    };
    picker.onchange = scan;
    $("#cleanup-rescan", foot).onclick = scan;
    $("#cleanup-trash", foot).onclick = async () => {
      const paths = ticked().map((input) => input.dataset.path);
      if (!paths.length) return;
      // No extra question: the Trash keeps everything until it is emptied (same as Del in Files).
      try {
        const done = await invoke("trash_paths", { paths, confirmed: false }); // → commands::trash_paths → trash::move_in
        const errors = done.filter((r) => r.error);
        errors.forEach((r) => toast(r.error, true));
        const ok = done.length - errors.length;
        if (ok) toast(`${ok} file${ok === 1 ? "" : "s"} moved to the Trash`);
        if (typeof loadCatalog === "function") loadCatalog();
      } catch (e) {
        toast(`Couldn't move to the Trash: ${e}`, true);
      }
      scan();
    };
    scan();
  }, { wide: true });
}
