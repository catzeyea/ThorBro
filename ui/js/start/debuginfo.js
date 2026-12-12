// ThorBro UI – "Copy debug info" (debuginfo.rs in Rust): puts version, system, adb/scrcpy, Thor
// model, games folders and the last errors on the clipboard for bug reports. Personal paths and
// the device serial are removed in Rust. Nothing is sent anywhere.
"use strict";

/** Asks Rust for the report and copies it. If the clipboard is blocked, shows it in a dialog. */
async function copyDebugInfo() {
  const btn = $("#btn-debug");
  btn.disabled = true;
  let text;
  try {
    text = await invoke("debug_info", { errors: RECENT_ERRORS }); // → commands::debug_info
  } catch (e) {
    toast(String(e), true);
    btn.disabled = false;
    return;
  }
  btn.disabled = false;
  try {
    await navigator.clipboard.writeText(text);
    toast("Debug info copied. Paste it into your bug report.");
  } catch {
    await modal((box, close) => {
      box.append(el(`<div class="modal-head"><h2>Debug info</h2><p class="dim">Copy this text into your bug report.</p></div>`));
      const area = el(`<textarea readonly rows="14" style="width:100%"></textarea>`);
      area.value = text;
      box.append(el(`<div class="modal-body"></div>`));
      $(".modal-body", box).append(area);
      const foot = el(`<div class="modal-foot"><span style="flex:1"></span><button class="primary">Close</button></div>`);
      foot.querySelector("button").onclick = () => close();
      box.append(foot);
      area.select();
    });
  }
}

$("#btn-debug").onclick = copyDebugInfo;

// Picture size and titles (picturefirst.js).
$("#btn-pictures").onclick = openPicturesDialog;
// Layout options (density, tabs, Start cards): layout.js.
$("#btn-layout").onclick = openLayoutDialog;
