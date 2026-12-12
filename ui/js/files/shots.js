// ThorBro UI – screenshots and screen recordings of the Thor (shots.rs in Rust): a gallery of the
// usual screenshot / recording folders, "Take screenshot" per screen, copy the ticked ones to a PC
// folder through the normal copy queue, and optionally move them to the Thor's Trash afterwards
// (only after the whole copy finished without an error; the Trash can be restored).
"use strict";

const SHOTS = { items: [], picked: new Set(), trashAfter: null };

/** Opens the gallery. */
async function openShots() {
  if (!S.connected) return toast("Thor is not connected", true);
  await modal((box, close) => {
    box.append(el(`<div class="modal-head"><h2>Screenshots and recordings</h2>
      <p class="dim">From the Thor's screenshot and screen recording folders, newest first. Tick what you want, then copy it to a folder on the PC.</p></div>`));
    const body = el(`<div class="modal-body shots"></div>`);
    box.append(body);
    const foot = el(`<div class="modal-foot"><button id="shots-copy" class="primary" disabled>Copy to PC …</button><label class="shots-trash"><input type="checkbox" id="shots-trash"> then move to the Thor's Trash</label><span class="dim shots-sel"></span><span style="flex:1"></span><button id="shots-close">Close</button></div>`);
    box.append(foot);
    $("#shots-close", foot).onclick = () => close();

    const takeRow = el(`<div class="media-row"></div>`);
    const status = el(`<p class="dim" aria-live="polite"></p>`);
    const grid = el(`<div class="shots-grid"></div>`);
    body.append(takeRow, status, grid);
    SHOTS.picked.clear();

    const updateFoot = () => {
      const n = SHOTS.picked.size;
      $("#shots-copy", foot).disabled = !n;
      $(".shots-sel", foot).textContent = n ? `${n} selected` : "";
    };
    const draw = () => {
      grid.replaceChildren(...SHOTS.items.map((s) => {
        const tile = el(`<label class="shot"><input type="checkbox"><span class="shot-img"></span><span class="shot-name"></span><span class="dim shot-info"></span></label>`);
        const input = tile.querySelector("input");
        input.dataset.path = s.path;
        input.checked = SHOTS.picked.has(s.path);
        input.onchange = () => { input.checked ? SHOTS.picked.add(s.path) : SHOTS.picked.delete(s.path); updateFoot(); };
        tile.querySelector(".shot-name").textContent = s.name;
        tile.querySelector(".shot-info").textContent = `${human(s.size)} · ${new Date(s.mtime * 1000).toLocaleString()}`;
        const img = tile.querySelector(".shot-img");
        if (s.video) img.textContent = "▶ video";
        else img.dataset.path = s.path;
        return tile;
      }));
      thumbs();
    };
    /** Thumbnails of the pictures, a batch at a time (the cover cache of the Files grid). */
    async function thumbs() {
      const pics = SHOTS.items.filter((s) => !s.video).slice(0, 60);
      if (!pics.length) return;
      let keys = [];
      try { keys = await invoke("thumbnails", { pictures: pics.map((s) => ({ path: s.path, mtime: s.mtime, size: s.size })) }); } catch (_) { return; } // → commands::thumbnails
      pics.forEach((s, i) => {
        const holder = [...grid.querySelectorAll(".shot-img")].find((n) => n.dataset.path === s.path);
        if (holder && keys[i]) { const im = document.createElement("img"); im.alt = ""; im.src = coverUrl(keys[i]); holder.replaceChildren(im); } // catalog.js
      });
    }
    async function load() {
      status.textContent = "Looking in the screenshot and recording folders …";
      try { SHOTS.items = await invoke("shots_list"); } catch (e) { status.textContent = String(e); return; } // → commands::shots_list
      status.textContent = SHOTS.items.length ? `${SHOTS.items.length} items.` : "No screenshots or recordings found in the usual folders.";
      draw();
      updateFoot();
    }

    (async () => {
      let ids = [];
      try { ids = await invoke("shots_displays"); } catch (_) { /* default screen only */ } // → commands::shots_displays
      const targets = ids.length ? ids.map((id, i) => [`Take screenshot: screen ${i + 1}`, id]) : [["Take screenshot", null]];
      for (const [label, id] of targets) {
        const b = el(`<button type="button" class="shots-take"></button>`);
        b.textContent = label;
        b.onclick = async () => {
          b.disabled = true;
          try { const path = await invoke("shots_take", { display: id }); status.textContent = `Saved ${basename(path)} on the Thor.`; await load(); } // → commands::shots_take
          catch (e) { status.textContent = String(e); }
          b.disabled = false;
        };
        takeRow.append(b);
      }
    })();

    $("#shots-copy", foot).onclick = async () => {
      const paths = SHOTS.items.map((s) => s.path).filter((p) => SHOTS.picked.has(p));
      SHOTS.trashAfter = $("#shots-trash", foot).checked ? paths : null;
      close();
      const started = await saveToPc(paths.map((path) => ({ path }))); // pool.js
      if (!started) SHOTS.trashAfter = null;
    };
    load();
  });
}

/** After a copy to the PC finished cleanly: the ticked screenshots go to the Trash (see transfer.js). */
async function shotsAfterTransfer(progress) {
  const paths = SHOTS.trashAfter;
  if (!paths) return;
  SHOTS.trashAfter = null;
  if (progress.error || progress.cancelled) { toast("Not moved to the Trash because the copy didn't finish cleanly."); return; }
  try { await invoke("trash_paths", { paths, confirmed: true }); toast(`Copied. ${paths.length} item${paths.length === 1 ? "" : "s"} moved to the Trash on the Thor.`); } // → commands::trash_paths
  catch (e) { toast(String(e), true); }
}
