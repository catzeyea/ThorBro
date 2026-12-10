// ThorBro UI – compare the games folder on the PC with the one on the Thor (compare.rs in Rust):
// per console which games are only on the PC, only on the Thor, on both, and which "both" have
// another size. One click queues the copy of what is missing either way (normal copy queue:
// progress, Cancel, never overwrites). Nothing is hashed; "same" means same name and same size.
"use strict";

/** Opens the compare dialog. */
async function openCompare() {
  if (!S.connected) return toast("Thor is not connected", true);
  const libs = S.libs || [];
  if (!libs.length) return toast("No games folder found on the Thor yet.", true);
  await modal((box, close) => {
    box.append(el(`<div class="modal-head"><h2>Compare PC and Thor</h2>
      <p class="dim">Choose the games folder on the PC (one folder per console inside, like ES-DE's ROMs). Games count as the same when the console, the name (without region tags) and the size match. Contents are not compared.</p></div>`));
    const body = el(`<div class="modal-body compare"></div>`);
    box.append(body);
    const foot = el(`<div class="modal-foot"><button id="cmp-to-thor" class="primary" disabled>Copy missing to the Thor</button><button id="cmp-to-pc" disabled>Copy missing to the PC</button><span class="dim cmp-note"></span><span style="flex:1"></span><button id="cmp-close">Close</button></div>`);
    box.append(foot);
    $("#cmp-close", foot).onclick = () => close();

    const pcInput = el(`<input id="cmp-pc" placeholder="Games folder on the PC" aria-label="Games folder on the PC">`);
    const pcPick = el(`<button type="button" class="flat">Choose …</button>`);
    const thorSel = el(`<select id="cmp-thor" aria-label="Games folder on the Thor"></select>`);
    for (const lib of libs) thorSel.append(new Option(lib.path, lib.path));
    const run = el(`<button type="button" id="cmp-run">Compare</button>`);
    const status = el(`<p class="dim" aria-live="polite"></p>`);
    const list = el(`<div class="cmp-list"></div>`);
    const row = el(`<div class="media-row"></div>`);
    row.append(pcInput, pcPick);
    body.append(el(`<div><b>On the PC</b></div>`), row, el(`<div><b>On the Thor</b></div>`), thorSel, run, status, list);
    let report = null;

    pcPick.onclick = async () => {
      const dir = await T.dialog.open({ directory: true, title: "Games folder on the PC" });
      if (dir) { pcInput.value = dir; go(); }
    };
    run.onclick = () => go();
    const word = (n) => `${n} game${n === 1 ? "" : "s"}`;

    function refreshFoot() {
      const toThor = report ? report.consoles.reduce((n, c) => n + c.only_pc.length, 0) : 0;
      const toPc = report ? report.consoles.reduce((n, c) => n + c.only_thor.length, 0) : 0;
      $("#cmp-to-thor", foot).disabled = !toThor;
      $("#cmp-to-pc", foot).disabled = !toPc;
      $("#cmp-to-thor", foot).textContent = toThor ? `Copy ${word(toThor)} to the Thor (${human(report.bytes_to_thor)})` : "Copy missing to the Thor";
      $("#cmp-to-pc", foot).textContent = toPc ? `Copy ${word(toPc)} to the PC (${human(report.bytes_to_pc)})` : "Copy missing to the PC";
      const notes = [];
      if (report && report.folders_unsized) notes.push(`${report.folders_unsized} folder${report.folders_unsized === 1 ? "" : "s"} not counted in the sizes`);
      if (report && report.thor_free != null) notes.push(`${human(report.thor_free)} free on the Thor`);
      $(".cmp-note", foot).textContent = notes.join(" · ");
    }

    async function go() {
      if (!pcInput.value.trim()) { status.textContent = "Choose the games folder on the PC first."; return; }
      status.textContent = "Comparing … (reading both folders)";
      list.replaceChildren();
      report = null;
      refreshFoot();
      try { report = await invoke("compare_plan", { pcRoot: pcInput.value.trim(), thorRoot: thorSel.value }); } // → commands::compare_plan
      catch (e) { status.textContent = String(e); return; }
      const differ = report.consoles.reduce((n, c) => n + c.differ.length, 0);
      status.textContent = report.consoles.some((c) => c.only_pc.length || c.only_thor.length || c.differ.length)
        ? `${differ ? `${differ} with another size on each side. ` : ""}Open a console to see the games.` : "Both sides have the same games.";
      for (const c of report.consoles) list.append(consoleRow(c));
      refreshFoot();
    }

    function consoleRow(c) {
      const det = el(`<details class="cmp-console"><summary></summary></details>`);
      det.querySelector("summary").textContent = `${c.console}: ${c.only_pc.length} only on the PC · ${c.only_thor.length} only on the Thor · ${c.both} on both${c.differ.length ? ` · ${c.differ.length} differ` : ""}`;
      const part = (title, items, fmt) => {
        if (!items.length) return;
        det.append(el(`<div class="dim cmp-title"></div>`));
        det.lastChild.textContent = title;
        const ul = el(`<ul class="cmp-games"></ul>`);
        for (const g of items) { const li = document.createElement("li"); li.textContent = fmt(g); ul.append(li); }
        det.append(ul);
      };
      const sz = (g) => (g.size == null ? "folder" : human(g.size));
      part("Only on the PC", c.only_pc, (g) => `${g.name} (${sz(g)})`);
      part("Only on the Thor", c.only_thor, (g) => `${g.name} (${sz(g)})`);
      part("Different size", c.differ, (d) => `${d.pc.name}: PC ${sz(d.pc)}, Thor ${sz(d.thor)}`);
      return det;
    }

    const queue = (toThor) => {
      if (!report) return;
      const thorRoot = thorSel.value.replace(/\/$/, "");
      const pcRoot = pcInput.value.trim();
      const jobs = [];
      for (const c of report.consoles) {
        if (toThor) for (const g of c.only_pc) jobs.push(job(g.path, `${thorRoot}/${c.console}`));
        else for (const g of c.only_thor) jobs.push({ ...job(g.path, `${pcRoot}/${c.console}`), pull: true });
      }
      enqueue(jobs); // transfer.js
      toast(`${word(jobs.length)} queued. Watch the progress at the bottom of Files.`);
      close();
    };
    $("#cmp-to-thor", foot).onclick = () => queue(true);
    $("#cmp-to-pc", foot).onclick = () => queue(false);
  });
}
