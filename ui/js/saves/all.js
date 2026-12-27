// ThorBro UI – "Sync all" (saves tab): checks every save, shows ONE list with the newer side per
// game (conflicts highlighted), and after one confirmation copies everything the user left on.
// Each game is copied by the same Rust code as the per-game buttons (→ commands::run_sync), so
// every overwrite is backed up first and verified afterwards. Any game can be skipped.
"use strict";

/**
 * What to do for one game from its status. `target` is the side that gets overwritten
 * ("pc" / "thor"), or null when there is nothing to do or the user has to decide.
 * `kind`: "same" | "copy" | "conflict" | "none" | "blocked" | "setup".
 * "setup": the Thor side should go to the PC, but no PC folder is chosen yet.
 */
function syncAllDecision(card, status) {
  const pcFiles = status.pc.files, thorFiles = status.thor.files;
  if (!pcFiles && !thorFiles) return { kind: "none", target: null, note: "No save on either side" };
  let target;
  let note;
  if (!pcFiles) { target = "pc"; note = "Only on the Thor"; }
  else if (!thorFiles) { target = "thor"; note = "Only on the PC"; }
  else if (status.same) return { kind: "same", target: null, note: "In sync" };
  else if (status.pc.newest === status.thor.newest) return { kind: "conflict", target: null, note: "Different, but the same age: decide for yourself" };
  else if (status.thor.newest > status.pc.newest) { target = "pc"; note = "Thor save is newer"; }
  else { target = "thor"; note = "PC save is newer"; }
  // run_sync needs both folders; the PC one is only asked for by "Continue on PC".
  if (target === "pc" && !card.cfg.pc) return { kind: "setup", target: null, note: "Use “Continue on PC” once to choose the PC folder" };
  if (target === "thor" && card.blocked) return { kind: "blocked", target: null, note: `Can't be written to the Thor: ${card.blocked}` };
  return { kind: "copy", target, note };
}

/** Opens the Sync all dialog. */
async function openSyncAll() {
  if (!S.connected) return toast("Thor is not connected", true);
  const all = Object.values(cards).filter((card) => !card.pcOnly);
  if (!all.length) return toast("No saves set up yet.");
  await modal((box, close) => {
    box.append(el(`<div class="modal-head"><h2>Sync all saves</h2>
      <p class="dim">The newer side of each game is preselected. Every overwrite is backed up first and checked afterwards. Untick or choose <b>Skip</b> for games you don't want to touch.</p></div>`));
    const body = el(`<div class="modal-body syncall"></div>`);
    box.append(body);
    const foot = el(`<div class="modal-foot"><button id="syncall-go" class="primary" disabled>Copy</button><span class="dim syncall-count"></span><span style="flex:1"></span><button id="syncall-close">Close</button></div>`);
    box.append(foot);
    $("#syncall-close", foot).onclick = () => close();
    const status = el(`<p class="dim" aria-live="polite">Checking all saves …</p>`);
    const list = el(`<div class="syncall-list"></div>`);
    body.append(status, list);
    const rows = [];

    const chosen = () => rows.filter((r) => r.select.value !== "skip");
    const updateFoot = () => {
      const n = chosen().length;
      $("#syncall-go", foot).disabled = !n || rows.some((r) => r.busy);
      $("#syncall-go", foot).textContent = n ? `Copy ${n} save${n === 1 ? "" : "s"}` : "Copy";
      $(".syncall-count", foot).textContent = "";
    };

    (async () => {
      for (const card of all) {
        let st;
        try { st = await invoke("game_status", { name: card.name, connected: true }); } // → commands::game_status
        catch (e) { rows.push(syncAllRow(card, { kind: "error", target: null, note: `Couldn't read: ${e}` }, updateFoot, list)); continue; }
        rows.push(syncAllRow(card, syncAllDecision(card, st), updateFoot, list));
      }
      status.textContent = rows.some((r) => ["copy", "conflict", "setup"].includes(r.decision.kind))
        ? "" : "Everything is in sync.";
      updateFoot();
    })();

    $("#syncall-go", foot).onclick = async () => {
      const todo = chosen();
      if (!todo.length) return;
      // Plan everything first (nothing is copied yet) so warnings are shown once, before the first copy.
      status.textContent = "Checking what will happen …";
      $("#syncall-go", foot).disabled = true;
      const jobs = [];
      for (const row of todo) {
        const target = row.select.value;
        try {
          const plan = await invoke("plan_sync", { name: row.card.name, target }); // → commands::plan_sync
          if (plan.same) { row.setResult("Already in sync", "ok"); continue; }
          if (plan.empty) { row.setResult(`No save on the ${plan.src_name}`, "warn"); continue; }
          if (plan.blocked) { row.setResult(plan.blocked, "warn"); continue; }
          if (plan.card && plan.card.refused) { row.setResult(plan.card.refused, "warn"); continue; }
          jobs.push({ row, target, plan });
        } catch (e) { row.setResult(`Couldn't plan: ${e}`, "warn"); }
      }
      status.textContent = "";
      if (!jobs.length) { updateFoot(); return; }
      const newer = jobs.filter((j) => j.plan.dst_newer);
      const running = [...new Set(jobs.map((j) => j.plan.running_pkg).filter(Boolean))];
      const cardsReplaced = jobs.filter((j) => j.plan.card);
      const lines = [`${jobs.length} save${jobs.length === 1 ? "" : "s"} will be copied. Each old save is backed up first and checked afterwards.`];
      if (newer.length) lines.push(`⚠ The target is newer for: ${newer.map((j) => j.row.card.title).join(", ")}. Those newer saves get overwritten (they go into the backup).`);
      if (running.length) lines.push(`⚠ Running on the Thor and will be closed: ${running.join(", ")}. Save in-game first!`);
      if (cardsReplaced.length) lines.push(`Memory cards (${cardsReplaced.map((j) => j.row.card.title).join(", ")}) are replaced as a whole.`);
      if (jobs.some((j) => j.target === "pc")) lines.push("Close the games on the PC first.");
      // Ask inline: the list gives way to the confirmation, so no second dialog replaces this one.
      const view = el(`<div class="syncall-confirm"><h3>Copy these saves?</h3></div>`);
      for (const line of lines) { const p = el(`<p></p>`); p.textContent = line; view.append(p); }
      const output = el(`<div class="syncall-out"></div>`);
      view.append(output);
      body.replaceChildren(view);
      const go = $("#syncall-go", foot);
      go.textContent = "Let's go";
      go.disabled = false;
      const back = el(`<button id="syncall-back">Back</button>`);
      foot.insertBefore(back, go);
      back.onclick = () => { body.replaceChildren(status, list); back.remove(); updateFoot(); };
      go.onclick = async () => {
        go.disabled = true;
        back.remove();
        let done = 0;
        const failed = [];
        for (const job of jobs) {
          const line = el(`<p class="dim"></p>`);
          line.textContent = `Copying ${job.row.card.title} …`;
          output.append(line);
          try {
            await invoke("run_sync", { name: job.row.card.name, target: job.target, stopPkg: job.plan.running_pkg }); // → commands::run_sync (backup, copy, verify)
            job.row.card.cfg.last_sync = Date.now() / 1000;
            line.textContent = `✓ ${job.row.card.title}`;
            done++;
          } catch (e) {
            line.textContent = `✗ ${job.row.card.title}: ${e}`;
            line.classList.add("warn");
            failed.push(job.row.card.title);
          }
        }
        const sum = el(`<p><b></b></p>`);
        sum.querySelector("b").textContent = `${done} of ${jobs.length} saves copied.` + (failed.length ? " Some failed, see above." : " Have fun! 🎮");
        output.append(sum);
        go.remove();
        refreshCards();
      };
    };
  }, { wide: true });
}

/** One row: game, note, direction select. Returns { card, decision, select, setResult, busy }. */
function syncAllRow(card, decision, onChange, list) {
  const row = el(`<div class="syncall-row"><span class="syncall-title"></span><span class="dim syncall-note"></span><select class="syncall-dir" aria-label="Direction"></select></div>`);
  row.querySelector(".syncall-title").textContent = card.title;
  const note = row.querySelector(".syncall-note");
  note.textContent = decision.note;
  const select = row.querySelector("select");
  const options = [["skip", "Skip"], ["thor", "PC → Thor"], ["pc", "Thor → PC"]];
  for (const [value, label] of options) select.append(new Option(label, value));
  const canChoose = decision.kind === "copy" || decision.kind === "conflict";
  select.value = decision.kind === "copy" ? decision.target : "skip";
  select.disabled = !canChoose;
  if (decision.kind === "conflict") row.classList.add("conflict");
  if (["blocked", "error", "setup"].includes(decision.kind)) row.classList.add("warn");
  if (decision.kind === "same") row.classList.add("same");
  select.onchange = onChange;
  list.append(row);
  return {
    card, decision, select,
    busy: false,
    setResult(text, cls) { note.textContent = text; row.classList.add(cls); select.value = "skip"; },
  };
}
