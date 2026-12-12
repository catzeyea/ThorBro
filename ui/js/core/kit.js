// ThorBro UI – small shared building blocks, so the pages don't each rebuild them:
// `chip` (the rounded label, e.g. an emulator name) and `popupMenu` (the ⋮ menu of a card).
// Needs core.js (`el`, `esc`). Loaded right after dialogs.js; pages use these by name.
"use strict";

/** Collapsed sections (consoles on Start, emulator groups on Saves), remembered per PC. */
const COLLAPSED = {
  ids: new Set(),
  has(id) { return this.ids.has(id); },
  toggle(id) {
    if (!this.ids.delete(id)) this.ids.add(id);
    try { localStorage.setItem("thorbro.collapsed", JSON.stringify([...this.ids])); } catch (_) { /* not remembered */ }
    return this.ids.has(id);
  },
};
try { COLLAPSED.ids = new Set(JSON.parse(localStorage.getItem("thorbro.collapsed") || "[]")); } catch (_) { /* all open */ }

/**
 * A chip element. `kind` adds a class ("broken" for a warning chip), `title` is the hover text.
 * `text` is set as text, never as HTML, so game and emulator names are safe.
 */
function chip(text, { title = "", kind = "" } = {}) {
  const node = el(`<span class="emu-chip${kind ? " " + kind : ""}"></span>`);
  node.textContent = text;
  if (title) node.title = title;
  return node;
}

/**
 * Opens (or closes, if already open) a menu in `anchor` (an element with position: relative,
 * e.g. `.menu`). `items` are [label, action] pairs; a click on one closes the menu and runs the
 * action; any click elsewhere closes it.
 */
function popupMenu(anchor, items) {
  const old = anchor.querySelector(".menu-pop");
  if (old) return old.remove();
  const popup = el(`<div class="menu-pop"></div>`);
  for (const [label, action] of items) {
    const button = el(`<button>${esc(label)}</button>`);
    button.onclick = () => { popup.remove(); action(); };
    popup.append(button);
  }
  anchor.append(popup);
  // Registered after the current click is done, so it doesn't close the menu it just opened.
  setTimeout(() => document.addEventListener("click", () => popup.remove(), { once: true }), 0);
}
