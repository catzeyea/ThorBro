// ThorBro UI – picture preview in Files. Enter, Space or a double click on a picture opens it large
// (copied from the Thor into the PC cache first, the same cache the thumbnails use); the arrow
// keys and the buttons step through the pictures of the open folder. Nothing is changed on the Thor.
"use strict";

/** Pictures of the open folder, in the order of the list. */
function folderPictures() {
  return S.shown.filter((entry) => isPicture(entry)); // files.js
}

/** Opens the preview for a picture entry of the open folder. */
async function openPreview(entry) {
  const pictures = folderPictures();
  let index = Math.max(0, pictures.findIndex((p) => p.name === entry.name));
  if (!pictures.length) return;
  await modal((box, close) => {
    const head = el(`<div class="modal-head preview-head"><h2 class="preview-name"></h2><span class="dim preview-info"></span></div>`);
    const stage = el(`<div class="modal-body preview-stage"><img class="preview-img" alt="" hidden><p class="dim preview-msg" aria-live="polite"></p></div>`);
    const foot = el(`<div class="modal-foot"><button class="preview-prev" title="Previous picture (←)">←</button><button class="preview-next" title="Next picture (→)">→</button><span class="dim preview-pos"></span><span style="flex:1"></span><button class="preview-pool" title="Add this picture to the file pool">Add to pool</button><button class="preview-close primary">Close</button></div>`);
    box.append(head, stage, foot);
    const img = stage.querySelector(".preview-img");
    const msg = stage.querySelector(".preview-msg");
    let token = 0;

    const show = async () => {
      const pic = pictures[index];
      const path = joinPath(S.cwd, pic.name);
      const mine = ++token;
      head.querySelector(".preview-name").textContent = pic.name;
      head.querySelector(".preview-info").textContent = `${human(pic.size)} · ${formatTime(pic.mtime)}`;
      foot.querySelector(".preview-pos").textContent = `${index + 1} / ${pictures.length}`;
      img.hidden = true;
      msg.textContent = "Loading …";
      let key = THUMBS.get(thumbId(path, pic));
      if (!key || key === "pending") {
        try { [key] = await invoke("thumbnails", { pictures: [{ path, mtime: pic.mtime, size: pic.size }] }); } catch (_) { key = null; } // → commands::thumbnails
        if (key) THUMBS.set(thumbId(path, pic), key);
      }
      if (mine !== token) return; // stepped on meanwhile
      if (!key) { msg.textContent = "This picture can't be shown (too big or unreadable)."; return; }
      img.onerror = () => { img.hidden = true; msg.textContent = "This picture can't be shown (too big or unreadable)."; };
      img.onload = () => { msg.textContent = ""; img.hidden = false; };
      img.src = coverUrl(key); // catalog.js
    };
    const step = (delta) => { index = (index + delta + pictures.length) % pictures.length; show(); };
    foot.querySelector(".preview-prev").onclick = () => step(-1);
    foot.querySelector(".preview-next").onclick = () => step(1);
    foot.querySelector(".preview-close").onclick = () => close();
    foot.querySelector(".preview-pool").onclick = () => {
      const pic = pictures[index];
      reportPoolAdd(addToPool([{ path: joinPath(S.cwd, pic.name), entry: pic }]), 1); // pool.js
    };
    const onKey = (e) => {
      if (e.key === "ArrowLeft") { e.preventDefault(); e.stopPropagation(); step(-1); }
      else if (e.key === "ArrowRight") { e.preventDefault(); e.stopPropagation(); step(1); }
    };
    document.addEventListener("keydown", onKey, true);
    box.classList.add("preview");
    const watcher = setInterval(() => { if (!S.modalOpen) { clearInterval(watcher); document.removeEventListener("keydown", onKey, true); } }, 200);
    show();
  }, { wide: true });
  FM.focus = pictures[index].name;
  if (typeof afterSelection === "function") afterSelection();
}
