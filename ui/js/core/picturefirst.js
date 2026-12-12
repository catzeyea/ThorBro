// ThorBro UI – picture-first options (issue #116, like ThorBroAndroid): how big the pictures are and
// when titles show. Two settings, remembered on this PC (localStorage "thorbro.pictures"):
//   - size: "s" | "m" | "l"  → covers on Start and Saves and screenshot gallery; also sets the Files grid tile size of layout.js
//   - titles: "auto" (default: on Start and Saves, text of pictures comes on hover or focus) | "always" |
//             "hover" (title on hover, focus or selection) | "never"
// css/pictures.css does the work from html[data-pic-titles] and the --pic-* variables, so it also
// reaches things built later. A title that is hidden stays in the tooltip. Snappy: no animation.
"use strict";

const PIC_SIZES = {
  s: { name: "Small", tile: 120, cover: 56, shot: 110 },
  m: { name: "Medium", tile: 150, cover: 76, shot: 150 },
  l: { name: "Large", tile: 200, cover: 120, shot: 210 },
};
const PIC_TITLES = { auto: "Picture first", always: "Always", hover: "On hover or focus", never: "Never" };

const PIC = {
  value: { size: "m", titles: "auto" },
  load() {
    try {
      const saved = JSON.parse(localStorage.getItem("thorbro.pictures") || "{}");
      this.value = { size: PIC_SIZES[saved.size] ? saved.size : "m", titles: PIC_TITLES[saved.titles] ? saved.titles : "auto" };
    } catch (_) { /* defaults */ }
  },
  set(patch) {
    this.value = { ...this.value, ...patch };
    if (patch.size && typeof LAYOUT !== "undefined") LAYOUT.set({ tile: patch.size }); // layout.js: the Files grid tile size is the same s/m/l
    try { localStorage.setItem("thorbro.pictures", JSON.stringify(this.value)); } catch (_) { /* not remembered */ }
    applyPictures();
  },
};

function applyPictures() {
  const root = document.documentElement;
  const size = PIC_SIZES[PIC.value.size];
  root.dataset.picTitles = PIC.value.titles;
  root.dataset.picSize = PIC.value.size;
  root.style.setProperty("--pic-cover", size.cover + "px");
  root.style.setProperty("--pic-shot", size.shot + "px");
  // The Files grid measures its tiles in JS (files.js layout()), so it has to be drawn again.
  if (typeof renderFiles === "function" && typeof ROWS !== "undefined" && document.querySelector("#filelist")) {
    for (const row of ROWS.values()) row._y = row._content = null;
    renderFiles();
  }
}

PIC.load();
applyPictures();

/** The "Pictures …" dialog: size and when titles show. Changes apply at once. */
function openPicturesDialog() {
  return modal((box, close) => {
    box.append(el(`<div class="modal-head"><h2>Pictures</h2></div>`));
    const body = el(`<div class="modal-body layout-form"></div>`);
    const select = (label, options, current, onchange) => {
      const wrap = el(`<label class="pic-row"><span></span><select></select></label>`);
      wrap.firstElementChild.textContent = label;
      const field = wrap.querySelector("select");
      field.replaceChildren(...Object.entries(options).map(([id, option]) => new Option(typeof option === "string" ? option : option.name, id)));
      field.value = current;
      field.onchange = () => onchange(field.value);
      return wrap;
    };
    body.append(
      select("Picture size", PIC_SIZES, PIC.value.size, (size) => PIC.set({ size })),
      select("Show titles", PIC_TITLES, PIC.value.titles, (titles) => PIC.set({ titles })),
      el(`<p class="dim">Applies to the Files grid, the covers on Start and Saves and the screenshot gallery. A hidden title stays in the tooltip.</p>`),
    );
    box.append(body);
    const foot = el(`<div class="modal-foot"><button>Reset</button><button class="primary">Done</button></div>`);
    foot.children[0].onclick = () => { PIC.set({ size: "m", titles: "auto" }); close(null); };
    foot.children[1].onclick = () => close(null);
    box.append(foot);
  });
}
