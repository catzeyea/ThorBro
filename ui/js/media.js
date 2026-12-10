// ThorBro UI – ES-DE media sync (media.rs in Rust): copies covers, marquees, videos … from the PC's
// ES-DE `downloaded_media` to the Thor, only for games that are on the Thor and only what is missing
// or has another size. The user sees a size estimate per media type first and picks the types.
// The copy itself runs in the normal copy queue (progress strip, Cancel).
"use strict";

/** Opens the media sync dialog. */
async function openMediaSync() {
  if (!S.connected) return toast("Thor is not connected", true);
  await modal((box, close) => {
    box.append(el(`<div class="modal-head"><h2>Copy ES-DE covers and media to the Thor</h2>
      <p class="dim">Only for games that are on the Thor, and only what is missing or has another size. You see the size first and choose the media types; videos are big.</p></div>`));
    const body = el(`<div class="modal-body mediasync"></div>`);
    box.append(body);
    const foot = el(`<div class="modal-foot"><button id="media-go" class="primary" disabled>Copy</button><span class="dim media-sel"></span><span style="flex:1"></span><button id="media-close">Close</button></div>`);
    box.append(foot);
    $("#media-close", foot).onclick = () => close();

    const pcInput = el(`<input id="media-pc" placeholder="PC folder, usually ~/ES-DE/downloaded_media" aria-label="PC media folder">`);
    const pcPick = el(`<button type="button" class="flat">Choose …</button>`);
    const thorSel = el(`<select id="media-thor" aria-label="Media folder on the Thor"></select>`);
    const status = el(`<p class="dim" aria-live="polite"></p>`);
    const list = el(`<div class="media-types"></div>`);
    const check = el(`<button type="button" id="media-check">Check what is missing</button>`);
    body.append(
      el(`<div><b>On the PC</b></div>`), el(`<div class="media-row"></div>`),
      el(`<div><b>On the Thor</b></div>`), thorSel, check, status, list,
    );
    body.querySelector(".media-row").append(pcInput, pcPick);

    pcPick.onclick = async () => {
      const dir = await T.dialog.open({ directory: true, title: "ES-DE downloaded_media folder on the PC" });
      if (dir) { pcInput.value = dir; runCheck(); }
    };
    const picked = () => [...list.querySelectorAll("input.media-pick:checked")];
    const updateFoot = () => {
      const picks = picked();
      const bytes = picks.reduce((sum, i) => sum + Number(i.dataset.bytes), 0);
      $("#media-go", foot).disabled = !picks.length;
      $(".media-sel", foot).textContent = picks.length ? `${human(bytes)} to copy` : "";
    };

    async function runCheck() {
      if (!pcInput.value.trim()) { status.textContent = "Choose the ES-DE media folder on the PC first."; return; }
      status.textContent = "Comparing the PC with the Thor …";
      list.replaceChildren();
      updateFoot();
      let plan;
      try { plan = await invoke("media_plan", { pcRoot: pcInput.value.trim(), thorRoot: thorSel.value }); } // → commands::media_plan
      catch (e) { status.textContent = String(e); return; }
      const todo = plan.types.filter((t) => t.files > 0);
      status.textContent = todo.length
        ? `${plan.games} games on the Thor. Tick the media types to copy.`
        : (plan.types.length ? "Everything for the games on the Thor is already there." : "No media on the PC matches the games on the Thor.");
      for (const t of plan.types) {
        const row = el(`<label class="cleanup-row"><input type="checkbox" class="media-pick"><span class="cleanup-path"></span><span class="dim cleanup-size"></span></label>`);
        const input = row.querySelector("input");
        input.dataset.id = t.id;
        input.dataset.bytes = t.bytes;
        input.disabled = t.files === 0;
        input.checked = t.files > 0 && t.id !== "videos" && t.id !== "manuals"; // the big ones are opt-in
        input.onchange = updateFoot;
        row.querySelector(".cleanup-path").textContent = t.label;
        row.querySelector(".cleanup-size").textContent = t.files ? `${t.files} files · ${human(t.bytes)}${t.up_to_date ? ` · ${t.up_to_date} already there` : ""}` : `${t.up_to_date} already there`;
        list.append(row);
      }
      updateFoot();
    }
    check.onclick = runCheck;

    $("#media-go", foot).onclick = async () => {
      const types = picked().map((i) => i.dataset.id);
      if (!types.length) return;
      $("#media-go", foot).disabled = true;
      try {
        const n = await invoke("media_start", { pcRoot: pcInput.value.trim(), thorRoot: thorSel.value, types }); // → commands::media_start → files::enqueue
        toast(`Copying media (${n} folder${n === 1 ? "" : "s"}) – see the progress bar`);
        close();
      } catch (e) { toast(String(e), true); $("#media-go", foot).disabled = false; }
    };

    (async () => {
      let d;
      try { d = await invoke("media_defaults"); } catch { d = { pc_root: null, thor_roots: ["/sdcard/ES-DE/downloaded_media"] }; } // → commands::media_defaults
      for (const root of d.thor_roots) thorSel.append(new Option(root, root));
      if (d.pc_root) { pcInput.value = d.pc_root; runCheck(); }
      else status.textContent = "No ~/ES-DE/downloaded_media found. Choose the folder where ES-DE on your PC keeps its media.";
    })();
  }, { wide: true });
}
