// ThorBro UI – stream tab, sub-tab "Mirror Thor screens": mirror the Thor's screens with scrcpy
// (src/stream.rs). Three quick-start tiles with the fixed display ids (0 = top, 4 = bottom) and
// default options; every stream is a separate scrcpy window.
// The scrcpy display detection (`scrcpy --list-displays`) is still here because the experimental
// screen picker of "Stream PC games" uses it (pcstream.js, Help page).
"use strict";

/** State of the mirror sub-tab. */
const STREAM = {
  displays: null,     // [{ id, width, height, label, options }] from stream_displays; null = not detected yet
  detecting: false,
  detectError: "",    // why the last detection failed ("" = it didn't)
  status: { running: [], failures: [] }, // last answer of stream_status (stream::StreamStatus)
  shownFailureSeq: 0, // failures up to this seq were already shown as a toast
};

/** Names of the fixed display ids the tiles use (same ids as stream::Streams::start). */
const SCREEN_NAMES = { 0: "Top screen", 4: "Bottom screen" };

/** After starting, check again at these delays (ms): scrcpy may fail a moment after it started. */
const STREAM_RECHECK_MS = [1500, 4000];

// ---------------------------------------------------------------- Detection (for the screen picker)

/** Asks scrcpy which displays it can mirror (→ commands::stream_displays → stream::list_displays). */
async function detectDisplays() {
  if (!S.connected) return toast("Thor is not connected", true);
  if (STREAM.detecting) return;
  STREAM.detecting = true;
  try {
    STREAM.displays = await invoke("stream_displays");
    STREAM.detectError = "";
  } catch (e) {
    STREAM.displays = [];
    STREAM.detectError = String(e);
  } finally {
    STREAM.detecting = false;
  }
}

/** User-facing name of a display id (from the detection, the fixed names, or a fallback). */
function displayName(id) {
  const display = (STREAM.displays || []).find((d) => d.id === id);
  if (display) return display.label;
  return SCREEN_NAMES[id] || `display ${id}`;
}

// ---------------------------------------------------------------- Start / stop

// Quality preset (src/stream.rs StreamQuality), remembered between app starts.
const qualitySelect = $("#stream-quality");
try { qualitySelect.value = localStorage.getItem("thorbro.streamQuality") || "standard"; } catch (_) { /* not remembered */ }
if (!qualitySelect.value) qualitySelect.value = "standard";
qualitySelect.onchange = () => { try { localStorage.setItem("thorbro.streamQuality", qualitySelect.value); } catch (_) { /* not remembered */ } };

// The tiles: fixed ids 0 / 4 with default options, no detection needed.
document.querySelectorAll(".stream-btn").forEach((button) => (button.onclick = async () => {
  if (!S.connected) return toast("Thor is not connected", true);
  // → commands::stream_start → stream::Streams::start
  const status = await call("stream_start", {
    which: button.dataset.which,
    quality: qualitySelect.value,
    keyboard: $("#stream-keyboard").checked, // not saved: all start unchecked at every app start
    controller: $("#stream-controller").checked,
    mouse: $("#stream-mouse").checked,
  }).catch(() => null);
  if (status) showStreams(status);
  STREAM_RECHECK_MS.forEach((ms) => setTimeout(streamStatus, ms));
}));

$("#stream-stop").onclick = async () => {
  await invoke("stream_stop"); // → commands::stream_stop → stream::Streams::stop
  streamStatus();
};

// ---------------------------------------------------------------- Status

/** Asks Rust what is running (→ commands::stream_status) and shows it. Polled while the tab is open (main.js). */
async function streamStatus() {
  showStreams(await invoke("stream_status").catch(() => STREAM.status));
}

/** status: stream::StreamStatus { running: [id], failures: [{ display, seq, message }] }. */
function showStreams(status) {
  STREAM.status = status;
  const { running, failures } = status;

  const modes = Object.fromEntries((status.modes || []).map((m) => [m.display, m.text]));
  $("#stream-status").textContent = running.length
    ? `Mirroring: ${running.map((id) => (modes[id] ? `${displayName(id)} (${modes[id]})` : displayName(id))).join(", ")}`
    : "Nothing running right now.";
  $("#stream-stop").classList.toggle("hidden", !running.length);
  $("#mirror-state-img").src = `assets/mascot/thorbro-${running.length ? "busy" : "wait"}.svg`;

  document.querySelectorAll(".stream-btn").forEach((button) => {
    const which = button.dataset.which;
    const on = which === "both" ? running.includes(0) && running.includes(4) : running.includes(which === "top" ? 0 : 4);
    button.classList.toggle("running", on);
  });

  // Failures of screens that aren't running stay visible under the status until the next start or Stop.
  const shown = failures.filter((failure) => !running.includes(failure.display));
  $("#stream-error").textContent = shown.map((failure) => `${displayName(failure.display)}: ${failure.message}`).join("\n");
  $("#stream-error").classList.toggle("hidden", !shown.length);

  // Each failure is shown once as a toast.
  for (const failure of failures) {
    if (failure.seq > STREAM.shownFailureSeq) toast(failure.message, true);
  }
  STREAM.shownFailureSeq = Math.max(STREAM.shownFailureSeq, ...failures.map((f) => f.seq));
}

// ---------------------------------------------------------------- Controller buttons

// → commands::stream_pad_get / stream_pad_set (src/padmap.rs). "output ← source": what the Thor
// sees as the output button is what you press on the controller. Applies to the next stream start.
const PAD_LABELS = { a: "A", b: "B", x: "X", y: "Y", leftshoulder: "L1", rightshoulder: "R1", lefttrigger: "L2", righttrigger: "R2",
  back: "Select", start: "Start", guide: "Home", leftstick: "L3", rightstick: "R3", dpup: "D-pad up", dpdown: "D-pad down", dpleft: "D-pad left", dpright: "D-pad right" };
const PAD = { map: { layout: "default", custom: {} }, buttons: [], controllers: [], selected: null };

async function padLoad() {
  const info = await invoke("stream_pad_get").catch(() => null);
  if (!info) return;
  PAD.map = { layout: info.map.layout || "default", custom: info.map.custom || {} };
  PAD.buttons = info.buttons;
  PAD.controllers = info.controllers;
  $("#stream-pad-layout").value = PAD.map.layout;
  $("#stream-pad-info").textContent = info.controllers.length
    ? `Detected: ${info.controllers.join(", ")}. Applies to screens you start next. The Thor sees every controller as an Xbox 360 pad (scrcpy fixes that), so "Nintendo layout" is how to get Switch-style A/B and X/Y.`
    : info.sdl
      ? "No controller found right now. Applies to screens you start next."
      : "SDL isn't installed, so buttons can't be remapped (it comes with scrcpy). Applies to screens you start next.";
  padRender();
}

// Positions of the buttons on the picture (SVG units). Each one is the OUTPUT the Thor sees.
const PAD_SHAPES = [
  ["lefttrigger", "rect", { x: 60, y: 8, width: 80, height: 22, rx: 6 }, [100, 24]],
  ["righttrigger", "rect", { x: 260, y: 8, width: 80, height: 22, rx: 6 }, [300, 24]],
  ["leftshoulder", "rect", { x: 50, y: 36, width: 100, height: 18, rx: 6 }, [100, 50]],
  ["rightshoulder", "rect", { x: 250, y: 36, width: 100, height: 18, rx: 6 }, [300, 50]],
  ["leftstick", "circle", { cx: 105, cy: 110, r: 22 }, [105, 115]],
  ["rightstick", "circle", { cx: 250, cy: 170, r: 22 }, [250, 175]],
  ["dpup", "rect", { x: 138, y: 138, width: 24, height: 22, rx: 4 }, [150, 154]],
  ["dpdown", "rect", { x: 138, y: 182, width: 24, height: 22, rx: 4 }, [150, 198]],
  ["dpleft", "rect", { x: 114, y: 160, width: 24, height: 22, rx: 4 }, [126, 176]],
  ["dpright", "rect", { x: 162, y: 160, width: 24, height: 22, rx: 4 }, [174, 176]],
  ["y", "circle", { cx: 300, cy: 85, r: 17 }, [300, 90]],
  ["a", "circle", { cx: 300, cy: 135, r: 17 }, [300, 140]],
  ["x", "circle", { cx: 275, cy: 110, r: 17 }, [275, 115]],
  ["b", "circle", { cx: 325, cy: 110, r: 17 }, [325, 115]],
  ["back", "circle", { cx: 172, cy: 105, r: 10 }, [172, 109]],
  ["guide", "circle", { cx: 200, cy: 85, r: 12 }, [200, 89]],
  ["start", "circle", { cx: 228, cy: 105, r: 10 }, [228, 109]],
];
const PAD_SHORT = { dpup: "↑", dpdown: "↓", dpleft: "←", dpright: "→", back: "Sel", start: "St", guide: "Hm" };
const SVG_NS = "http://www.w3.org/2000/svg";
const svgEl = (name, attrs) => { const el = document.createElementNS(SVG_NS, name); for (const k in attrs) el.setAttribute(k, attrs[k]); return el; };

/** The source button currently assigned to an output (itself unless changed). */
const padSource = (out) => PAD.map.custom[out] || out;

function padRender() {
  const box = $("#stream-pad-custom");
  box.classList.toggle("hidden", PAD.map.layout !== "custom");
  if (PAD.map.layout !== "custom") return;
  const svg = svgEl("svg", { viewBox: "0 0 400 230", width: "400", role: "img", "aria-label": "Controller" });
  svg.append(svgEl("rect", { x: 30, y: 58, width: 340, height: 160, rx: 70, class: "pad-body" }));
  for (const [out, kind, attrs, [tx, ty]] of PAD_SHAPES) {
    const changed = padSource(out) !== out;
    const g = svgEl("g", { class: `pad-btn${changed ? " changed" : ""}${PAD.selected === out ? " selected" : ""}`, "data-out": out });
    g.append(svgEl(kind, attrs));
    const label = svgEl("text", { x: tx, y: ty, "text-anchor": "middle" });
    label.textContent = PAD_SHORT[out] || PAD_LABELS[out] || out;
    const title = svgEl("title", {}); title.textContent = PAD_LABELS[out] || out; g.append(title);
    g.append(label);
    g.onclick = () => { PAD.selected = out; padRender(); };
    svg.append(g);
  }
  const picker = document.createElement("div");
  picker.className = "pad-picker";
  if (PAD.selected) {
    const out = PAD.selected;
    const select = document.createElement("select");
    for (const src of PAD.buttons) select.add(new Option(PAD_LABELS[src] || src, src));
    select.value = padSource(out);
    select.onchange = () => padAssign(out, select.value);
    const reset = document.createElement("button");
    reset.textContent = "Reset all";
    reset.onclick = () => { PAD.map.custom = {}; padSave(); padRender(); };
    picker.append(`Thor ${PAD_LABELS[out] || out} is triggered by `, select, ` – or press that button on the controller. `, reset);
    padListen(out, select);
  } else {
    picker.textContent = (PAD.controllers.length ? `${PAD.controllers[0]}: ` : "") + "click a button on the picture to change what it does on the Thor.";
    padStopListen();
  }
  box.replaceChildren(svg, picker);
}

function padAssign(out, src) {
  if (src === out) delete PAD.map.custom[out]; else PAD.map.custom[out] = src;
  padSave();
  padRender();
}

// "Press the button": the browser's Gamepad API (standard layout) reports which pad button was
// pressed; indexes follow the standard mapping, the same names as SDL's. Best effort, the
// dropdown always works.
const PAD_STANDARD = ["a", "b", "x", "y", "leftshoulder", "rightshoulder", "lefttrigger", "righttrigger", "back", "start", "leftstick", "rightstick", "dpup", "dpdown", "dpleft", "dpright", "guide"];
let padTimer = null;
function padStopListen() { if (padTimer) clearInterval(padTimer); padTimer = null; }
function padListen(out) {
  padStopListen();
  if (!navigator.getGamepads) return;
  padTimer = setInterval(() => {
    for (const pad of navigator.getGamepads()) {
      const index = pad ? pad.buttons.findIndex((b) => b.pressed) : -1;
      if (index >= 0 && PAD_STANDARD[index]) { padStopListen(); padAssign(out, PAD_STANDARD[index]); return; }
    }
  }, 100);
}

async function padSave() {
  await invoke("stream_pad_set", { map: PAD.map }).catch((e) => toast(String(e), true));
}

$("#stream-pad-layout").onchange = () => {
  PAD.map.layout = $("#stream-pad-layout").value;
  PAD.selected = null;
  padRender();
  padSave();
};
padLoad();
