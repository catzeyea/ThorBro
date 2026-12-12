// ThorBro UI – move history (issue #121): the last moves and copies, kept as batch logs on the Thor
// (movelog.rs, same format as the Thor app, so each app can undo the other's batches). The sidebar
// button "History" lists up to 10 of them, newest first, with an Undo per entry. Undo asks first,
// never overwrites (a file whose old place is taken stays where it is and is reported) and works
// after a restart too. Ctrl+Z still undoes the last batch of this session.
"use strict";

function historyTime(millis) {
  if (!millis) return "unknown time";
  return new Date(millis).toLocaleString(undefined, { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" });
}

/** One-line description: "Moved 3 files", "Copied 1 file". */
function historyTitle(item) {
  const what = item.count === 1 ? "1 file or folder" : `${item.count} files or folders`;
  return `${item.op === "copy" ? "Copied" : "Moved"} ${what}`;
}

async function openHistory() {
  if (!S.connected) return toast("Thor is not connected", true);
  let items;
  try {
    items = await invoke("move_history", { limit: 10 }); // → commands::move_history → movelog::history
  } catch (e) {
    return toast(`Couldn't read the history: ${e}`, true);
  }
  modal((box, close) => {
    box.append(el(`<div class="modal-head"><h2>Move history</h2><p class="dim">Moves and copies on the Thor, shared with the ThorBro app. Undo puts moved files back (nothing is overwritten) and sends copies to the Trash.</p></div>`));
    const body = el(`<div class="modal-body trash-list"></div>`);
    box.append(body);
    const foot = el(`<div class="modal-foot"><span style="flex:1"></span><button id="history-close" class="primary">Close</button></div>`);
    foot.querySelector("#history-close").onclick = () => close(null);
    box.append(foot);
    const render = () => {
      body.replaceChildren();
      if (!items.length) body.append(el(`<p class="dim trash-empty">No moves or copies yet.</p>`));
      for (const item of items) {
        const row = el(`<div class="trash-row history-row"><div style="min-width:0"><div class="nm"></div><div class="why"></div></div><span class="dim trash-meta"></span><button class="flat">Undo</button></div>`);
        row.querySelector(".nm").textContent = historyTitle(item);
        row.querySelector(".why").textContent = item.folder || item.target ? `${item.folder || "?"} → ${item.target || "?"}` : "";
        row.querySelector(".why").title = row.querySelector(".why").textContent;
        row.querySelector(".trash-meta").textContent = item.undone ? `${historyTime(item.time)} · undone` : historyTime(item.time);
        const button = row.querySelector("button");
        button.disabled = !item.undoable;
        button.onclick = async () => {
          const newerUndoable = items.some((other) => other !== item && other.undoable && other.time > item.time);
          const answer = await dialog({
            title: "Undo this?",
            body: `${historyTitle(item)} on ${historyTime(item.time)}. ${item.op === "copy" ? "The copies go to the Trash." : "Files go back where they came from; anything whose old place is taken stays where it is."}${newerUndoable ? " Newer moves exist; undoing an older one first can leave those with gaps." : ""}`,
            buttons: [["Cancel", null, ""], ["Undo", "undo", "primary"]],
          });
          if (answer !== "undo") return;
          try {
            const result = await invoke("undo_batch", { log: item.log }); // → commands::undo_batch
            toastErrors(result.problems);
            toast(result.restored ? `Undone: ${historyTitle(item)}` : "Nothing could be undone", !result.restored);
            item.undone = true; item.undoable = false;
            if (FM.undo && FM.undo.log === item.log) FM.undo = null; // Ctrl+Z would try the same batch again
            for (const dir of new Set([...result.dirs, S.cwd])) refreshListing(dir);
            afterChange(result.dirs);
            prunePool();
          } catch (e) {
            toast(`Couldn't undo: ${e}`, true);
          }
          openHistory(); // reload the list
        };
        body.append(row);
      }
    };
    render();
  }, { wide: true });
}

$("#side-history").onclick = openHistory;
