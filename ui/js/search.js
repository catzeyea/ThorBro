// ThorBro UI – Files search: the box in the toolbar filters the open folder while typing (files.js:
// deriveShown). With "Sub folders" on, Enter also searches below the open folder on the Thor
// (files::search) and lists the hits; picking one opens its folder with it selected.
"use strict";

const SEARCH_INPUT = $("#file-search");

/** Ctrl+F: into the search box, text selected. */
function focusSearch() {
  SEARCH_INPUT.focus();
  SEARCH_INPUT.select();
}

SEARCH_INPUT.addEventListener("input", () => {
  FM.query = SEARCH_INPUT.value.trim();
  renderFiles();
});

SEARCH_INPUT.addEventListener("keydown", (e) => {
  if (e.key === "Escape") {
    clearFilter();
    renderFiles();
    $("#filelist").focus({ preventScroll: true });
  } else if (e.key === "Enter") {
    if ($("#search-deep").checked) searchSubFolders(SEARCH_INPUT.value.trim());
    else $("#filelist").focus({ preventScroll: true });
  } else if (e.key === "ArrowDown") {
    $("#filelist").focus({ preventScroll: true });
  } else {
    return;
  }
  e.preventDefault();
  e.stopPropagation();
});

/** Searches the open folder and everything below it; shows the hits in a dialog. */
async function searchSubFolders(query) {
  if (!query) return;
  if (!S.connected) return toast("Thor is not connected", true);
  const root = S.cwd;
  let found;
  try {
    found = await invoke("search_files", { root, query }); // → commands::search_files → files::search
  } catch (e) {
    return toast(`Search failed: ${e}`, true);
  }
  const picked = await modal((box, close) => {
    const head = el(`<div class="modal-head"><h2></h2><p class="dim"></p></div>`);
    $("h2", head).textContent = `“${query}” in ${basename(root) || root}`;
    $("p", head).textContent = !found.hits.length
      ? "Nothing found (Android/ and the Trash are not searched)."
      : `${found.hits.length}${found.more ? "+" : ""} found. Click one to open its folder${found.more ? "; only the first ones are shown, try a longer name" : ""}.`;
    box.append(head);
    const list = el(`<div class="modal-body"><div class="search-hits"></div></div>`);
    for (const hit of found.hits) {
      const button = el(`<button type="button" class="search-hit"><span></span><div style="min-width:0"><div class="nm"></div><div class="why"></div></div></button>`);
      $("span", button).textContent = hit.dir ? "📁" : "📄";
      $(".nm", button).textContent = basename(hit.path);
      $(".why", button).textContent = dirname(hit.path).slice(root.length).replace(/^\//, "") || "(this folder)";
      button.title = hit.path;
      button.onclick = () => close(hit);
      $(".search-hits", list).append(button);
    }
    box.append(list);
    const foot = el(`<div class="modal-foot"><button id="search-close">Close</button></div>`);
    $("#search-close", foot).onclick = () => close(null);
    box.append(foot);
    setTimeout(() => (list.querySelector(".search-hit") || $("#search-close", foot)).focus(), 0);
  }, { wide: true });
  if (picked) go(dirname(picked.path), { focus: basename(picked.path) });
}
