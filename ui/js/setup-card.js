// ThorBro UI – first-run setup card on Start (toolsetup.rs in Rust): says what is missing before
// the first connection and fixes what it can. Shows only while something needs attention:
//   - adb missing → "Download adb" (Google's platform-tools into ThorBro's own folder, nothing system-wide)
//   - no Thor yet → the USB debugging steps with the current one highlighted, Windows driver hint
//   - scrcpy missing → "Download scrcpy" (only needed for mirroring the screens)
// The raw adb error is replaced by a clear state (adb.rs: Device.state).
"use strict";

const SETUP = { check: null, busy: "", dismissed: false };

/** The four steps on the Thor. `at` is the step to do next for each state. */
const USB_STEPS = [
  "Open Settings → About device and tap Build number 7 times.",
  "Open Settings → System → Developer options and turn on USB debugging.",
  "Connect the Thor to this PC with a USB cable that can carry data.",
  "On the Thor tick “Always allow from this computer” and tap OK.",
];

/** Asks Rust what is installed and redraws the card. */
async function refreshSetup() {
  try { SETUP.check = await invoke("setup_check"); } catch { SETUP.check = null; } // → commands::setup_check → toolsetup::check
  renderSetupCard();
}

/** Which of USB_STEPS is next, for the device state of the last poll. */
function setupStepFor(state) {
  if (state === "unauthorized" || state === "offline") return 3;
  return 1;
}

function renderSetupCard() {
  const card = $("#setup-card");
  const check = SETUP.check;
  if (!check || SETUP.dismissed) { card.classList.add("hidden"); return; }
  const state = S.deviceState || (S.connected ? "ready" : "no_device");
  const adbMissing = !check.adb.found;
  const needDevice = !S.connected && !adbMissing;
  const scrcpyMissing = !check.scrcpy.found;
  if (!adbMissing && !needDevice && !scrcpyMissing) { card.classList.add("hidden"); return; }

  const parts = [];
  const head = el(`<div class="setup-head"><h2></h2><button type="button" class="flat" id="setup-dismiss">Hide</button></div>`);
  head.querySelector("h2").textContent = adbMissing || needDevice ? "Let's connect your Thor" : "Optional: screen mirroring";
  parts.push(head);

  const row = (ok, text, detail, buttonLabel, onClick) => {
    const r = el(`<div class="setup-row"><span class="setup-mark"></span><span class="setup-text"></span><span class="dim setup-detail"></span></div>`);
    r.querySelector(".setup-mark").textContent = ok ? "✓" : "•";
    r.classList.add(ok ? "ok" : "todo");
    r.querySelector(".setup-text").textContent = text;
    r.querySelector(".setup-detail").textContent = detail || "";
    if (buttonLabel) {
      const b = el(`<button type="button" class="primary"></button>`);
      b.textContent = SETUP.busy ? "Downloading … this can take a minute" : buttonLabel;
      b.disabled = !!SETUP.busy;
      b.onclick = onClick;
      r.append(b);
    }
    return r;
  };

  if (adbMissing || needDevice) {
    parts.push(row(check.adb.found, "adb (talks to the Thor)", check.adb.found ? check.adb.version : "not found",
      check.adb.found ? "" : "Download adb", () => setupDownload("adb")));
  }
  if (adbMissing) {
    parts.push(el(`<p class="dim">ThorBro downloads Google's official Android platform-tools into its own folder. Nothing is installed system-wide. Or install it yourself (see the README) and press Check again.</p>`));
  }
  if (needDevice) {
    const step = setupStepFor(state);
    const list = el(`<ol class="setup-steps"></ol>`);
    USB_STEPS.forEach((text, i) => {
      const li = el(`<li></li>`);
      li.textContent = text;
      if (i === step) li.classList.add("now");
      list.append(li);
    });
    parts.push(el(`<p class="setup-state"></p>`));
    parts[parts.length - 1].textContent = state === "unauthorized" ? "The Thor is waiting for your OK on its screen."
      : state === "offline" ? "The Thor is listed but offline. Unplug the cable and plug it in again."
      : state === "no_permissions" ? "Linux isn't allowed to use the Thor over USB. Install the udev rules (Arch: android-udev, Debian/Ubuntu: android-sdk-platform-tools-common) and plug it in again."
      : state === "many" ? "More than one Android device is attached. Click the pill at the top right to choose the Thor."
      : "No Thor found yet. Do these steps once:";
    if (state !== "many" && state !== "no_permissions") parts.push(list);
    if (check.os === "windows") {
      const p = el(`<p class="dim"></p>`);
      p.textContent = check.usb_problems.length
        ? `Windows lists a USB device with a driver problem: ${check.usb_problems.join(", ")}. Install the Google USB Driver (developer.android.com/studio/run/win-usb) and plug the Thor in again.`
        : "If Windows doesn't see the Thor at all, install the Google USB Driver (developer.android.com/studio/run/win-usb) and plug the Thor in again.";
      parts.push(p);
    }
    const again = el(`<button type="button" id="setup-again">Check again</button>`);
    again.onclick = async () => { await pollDevice(true); await refreshSetup(); };
    parts.push(again);
  }
  if (scrcpyMissing) {
    parts.push(row(false, "scrcpy (shows the Thor's screens on this PC, optional)", "not found", "Download scrcpy", () => setupDownload("scrcpy")));
  }
  card.replaceChildren(...parts);
  $("#setup-dismiss", card).onclick = () => { SETUP.dismissed = true; renderSetupCard(); };
  card.classList.remove("hidden");
}

/** Downloads a tool, then checks again (and looks for the Thor, now that adb may be there). */
async function setupDownload(tool) {
  if (SETUP.busy) return;
  SETUP.busy = tool;
  renderSetupCard();
  try {
    await invoke("setup_download", { tool }); // → commands::setup_download → toolsetup::download
    toast(tool === "adb" ? "adb is ready." : "scrcpy is ready.");
  } catch (e) { toast(String(e), true); }
  SETUP.busy = "";
  await pollDevice(true);
  await refreshSetup();
}

refreshSetup();
