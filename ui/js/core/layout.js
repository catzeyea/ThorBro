// ThorBro UI – layout options (issue #117, same options as ThorBroAndroid): density, tile size,
// hidden tabs and hidden Start cards. Like the theme (themes.js) the choice lives in localStorage
// ("thorbro.layout"), is applied before the first paint and takes effect at once. No animation.
//
// - density: "compact" | "normal" | "roomy" → row height and text size (html[data-density], css/layout.css)
// - tile: "s" | "m" | "l" → size of the tiles in the Files grid
// - hiddenTabs: tab ids that are not shown (Start and Files can't be hidden, they are the core)
// - hiddenCards: ids of Start cards that are not shown (see START_CARDS)
// - The same JSON goes into the setup backup so the settings can be carried over.
"use strict";

const DENSITIES = { compact: { name: "Compact", row: 30 }, normal: { name: "Normal", row: 36 }, roomy: { name: "Roomy", row: 44 } };
const TILE_SIZES = { s: { name: "Small", w: 120, h: 120 }, m: { name: "Medium", w: 150, h: 150 }, l: { name: "Large", w: 200, h: 200 } };
/** Tabs that can be hidden. Start and Files stay (the app needs them to work). */
const HIDEABLE_TABS = [["saves", "Saves"], ["stream", "Stream"], ["log", "Log"]];
/** Start cards that can be hidden: id → [label, CSS selector]. */
const START_CARDS = {
  status: ["Thor status", "#thor-status"],
  drop: ["Drop files hint", ".drop-info"],
  pins: ["Pinned folders", "#start-pins"],
  games: ["Games by console", ".games"],
};

const LAYOUT = {
  value: { density: "normal", tile: "m", hiddenTabs: [], hiddenCards: [] },
  load() {
    try {
      this.value = this.clean(JSON.parse(localStorage.getItem("thorbro.layout") || "{}"));
    } catch (_) { /* broken or missing: defaults */ }
    return this.value;
  },
  /** Checks a stored/imported layout; unknown values are dropped. */
  clean(saved) {
    const list = (items, allowed) => (Array.isArray(items) ? items.filter((id) => allowed.includes(id)) : []);
    return {
      density: DENSITIES[saved.density] ? saved.density : "normal",
      tile: TILE_SIZES[saved.tile] ? saved.tile : "m",
      hiddenTabs: list(saved.hiddenTabs, HIDEABLE_TABS.map(([id]) => id)),
      hiddenCards: list(saved.hiddenCards, Object.keys(START_CARDS)),
    };
  },
  set(patch) {
    this.value = this.clean({ ...this.value, ...patch });
    try { localStorage.setItem("thorbro.layout", JSON.stringify(this.value)); } catch (_) { /* not remembered */ }
    applyLayout();
  },
  rowHeight() { return DENSITIES[this.value.density].row; },
  tile() { return TILE_SIZES[this.value.tile]; },
};

/** Applies the layout to the page. Safe to call before the body exists (only the root is touched then). */
function applyLayout() {
  const root = document.documentElement;
  root.dataset.density = LAYOUT.value.density;
  root.style.setProperty("--row-h-density", LAYOUT.rowHeight() + "px");
  if (!document.body) return;
  for (const [id] of HIDEABLE_TABS) {
    const tab = document.querySelector(`.tab[data-tab="${id}"]`);
    if (tab) tab.classList.toggle("layout-hidden", LAYOUT.value.hiddenTabs.includes(id));
  }
  for (const [id, [, selector]] of Object.entries(START_CARDS)) {
    const card = document.querySelector(selector);
    if (card) card.classList.toggle("layout-hidden", LAYOUT.value.hiddenCards.includes(id));
  }
  // The open tab was hidden: go back to Start.
  if (typeof S !== "undefined" && LAYOUT.value.hiddenTabs.includes(S.tab) && typeof showTab === "function") showTab("start");
  // The file list uses another row height or tile size: redraw it.
  if (typeof renderFiles === "function" && typeof ROWS !== "undefined" && document.querySelector("#filelist")) {
    for (const row of ROWS.values()) row._y = row._content = null;
    renderFiles();
  }
}

LAYOUT.load();
applyLayout();
document.addEventListener("DOMContentLoaded", applyLayout);

/** The "Layout …" dialog: density, tile size, tabs and Start cards. Each change applies at once. */
function openLayoutDialog() {
  return modal((box, close) => {
    box.append(el(`<div class="modal-head"><h2>Layout</h2></div>`));
    const body = el(`<div class="modal-body layout-form"></div>`);
    const select = (label, options, current, onchange) => {
      const wrap = el(`<label class="layout-row"><span></span><select></select></label>`);
      wrap.firstElementChild.textContent = label;
      const field = wrap.querySelector("select");
      field.replaceChildren(...Object.entries(options).map(([id, option]) => new Option(option.name, id)));
      field.value = current;
      field.onchange = () => onchange(field.value);
      return wrap;
    };
    const checks = (label, items, key) => {
      const group = el(`<fieldset class="layout-group"><legend></legend></fieldset>`);
      group.querySelector("legend").textContent = label;
      for (const [id, name] of items) {
        const row = el(`<label class="layout-check"><input type="checkbox"><span></span></label>`);
        row.querySelector("span").textContent = name;
        const input = row.querySelector("input");
        input.checked = !LAYOUT.value[key].includes(id);
        input.onchange = () => {
          const rest = LAYOUT.value[key].filter((x) => x !== id);
          LAYOUT.set({ [key]: input.checked ? rest : [...rest, id] });
        };
        group.append(row);
      }
      return group;
    };
    body.append(
      select("Density", DENSITIES, LAYOUT.value.density, (density) => LAYOUT.set({ density })),
      select("Tile size (Files grid)", TILE_SIZES, LAYOUT.value.tile, (tile) => LAYOUT.set({ tile })),
      checks("Show these tabs", HIDEABLE_TABS, "hiddenTabs"),
      checks("Show these cards on Start", Object.entries(START_CARDS).map(([id, [name]]) => [id, name]), "hiddenCards"),
      el(`<p class="dim">Start and Files are always shown. Changes apply at once.</p>`),
    );
    box.append(body);
    const foot = el(`<div class="modal-foot"><button>Reset</button><button class="primary">Done</button></div>`);
    foot.children[0].onclick = () => { LAYOUT.set({ density: "normal", tile: "m", hiddenTabs: [], hiddenCards: [] }); close(null); };
    foot.children[1].onclick = () => close(null);
    box.append(foot);
  });
}
