// ThorBro UI – tabs and device detection.
// pollDevice() runs every 3 s (started in main.js), updates the header (status pill and the
// ThorBro next to it, whose mood comes from status.js) and reloads the file manager, the save
// cards and the Start page status when the Thor is plugged in or out.
"use strict";

// ---------------------------------------------------------------- Tabs

document.querySelectorAll(".tab[data-tab]").forEach((button) => (button.onclick = () => showTab(button.dataset.tab)));

/** Switches to "start", "files", "saves", "stream" or "log". */
function showTab(tab) {
  if (S.tab === "log" && tab !== "log") logLeave(); // thorlog.js: logcat only runs while the tab is open
  S.tab = tab;
  document.querySelectorAll(".tab").forEach((button) => button.classList.toggle("active", button.dataset.tab === tab));
  document.querySelectorAll(".page").forEach((page) => page.classList.toggle("active", page.id === "page-" + tab));
  if (tab === "start") { renderStart(); checkPins(); statusTick(); } // pins.js: pinned folders may have changed; status.js
  if (tab === "saves") loadGames();
  if (tab === "stream") streamStatus();
  if (tab === "log") logEnter();
  maybeHelpTip(tab); // help.js: the "How it works" card once per tab, if the option is on
}

// ---------------------------------------------------------------- Device status

/** The poll that is running right now (or null). */
let devicePoll = null;

/**
 * Asks Rust whether a Thor is connected and updates the badge in the top bar.
 * On a change (or with force), the file manager and save cards are refreshed.
 * While a poll is still running, a timer tick doesn't start another one but gets the running one;
 * a forced poll (click on the pill, a drop) runs right after it.
 */
function pollDevice(force = false) {
  if (devicePoll) return force ? devicePoll.then(() => pollDevice(true)) : devicePoll;
  devicePoll = pollDeviceOnce(force).finally(() => { devicePoll = null; });
  return devicePoll;
}

async function pollDeviceOnce(force) {
  let device;
  // → commands::device → adb::device_status (runs `adb devices`)
  try { device = await invoke("device"); } catch (e) { invoke("log", { msg: "device: " + e }); return; }
  const changed = device.connected !== S.connected || force;
  S.connected = device.connected;
  S.wireless = !!device.wireless;
  S.deviceMsg = device.message;
  S.devices = device.devices || []; // two or more adb devices: the picker (pickDevice)
  const stateChanged = S.deviceState !== device.state;
  S.deviceState = device.state;
  renderDeviceStatus();
  if (stateChanged && typeof refreshSetup === "function") refreshSetup(); // setup-card.js
  if (changed) renderPool(); // pool.js: its actions need a connected Thor
  if (changed) {
    statusConnectionChanged(); // status.js: new readings for the Start page and the mood
    if (typeof loadEmulatorOverview === "function") loadEmulatorOverview(true); // emulators.js: new Thor, read again
    if (device.connected) { await loadPlaces(true); checkPins(); if (UPDATES.checkedPc) checkUpdates(); } // checkPins: pins.js; checkUpdates: update.js (the Thor app's version)
    else { S.entries = []; FM.status = "offline"; clearDirCache(); renderFiles(); updateLibHint(); }
    if (S.tab === "saves") refreshCards();
    if (typeof watchSaves === "function") (device.connected ? watchSaves() : renderWatchBadge()); // watch.js (opt-in)
    if (typeof watchGames === "function") (device.connected ? watchGames() : renderGameWatchBadge()); // gamewatch.js (opt-in)
    if (S.tab === "stream" && PCS.sub !== "mirror") pcThorApps();
  }
}
$("#device").onclick = () => (S.devices && S.devices.length ? pickDevice() : pollDevice(true));

/** The device picker (issue #99): shown instead of "check again" when two or more adb devices are attached. */
async function pickDevice() {
  await modal((box, close) => {
    box.append(el(`<div class="modal-head"><h2>Which device?</h2><p class="dim">Switch between your Android devices (Thor, phone …). ThorBro remembers your choice.</p></div>`));
    const body = el(`<div class="modal-body device-pick"></div>`);
    for (const d of S.devices) {
      const ready = d.state === "device";
      const b = el(`<button type="button" class="device-option"></button>`);
      b.textContent = `${d.model || "Unknown device"} · ${d.wireless ? "Wi-Fi" : "USB"} · ${d.serial}${d.active ? " · in use" : ""}${ready ? "" : ` · ${d.state}`}`;
      b.disabled = false;
      b.classList.toggle("active", d.active);
      b.onclick = async () => {
        if (!ready) {
          // Not usable yet: say what to do instead of a dead button, then look again.
          toast(d.state === "authorizing" ? "The device is still authorizing. Wait a few seconds, or choose \"Restart adb\" below." : d.state === "unauthorized" ? "Look at that device's screen and tap \"Allow\" on the USB debugging prompt (tick \"Always allow\"). Then click here again." : `This device is ${d.state}. Unplug the cable and plug it in again.`, true);
          pollDevice(true);
          return;
        }
        close();
        try { await invoke("device_choose", { serial: d.serial }); } catch (e) { toast(String(e), true); } // → commands::device_choose
        await pollDevice(true);
      };
      body.append(b);
    }
    box.append(body);
    const foot = el(`<div class="modal-foot"><button id="device-auto" type="button" class="flat">Choose automatically</button><button id="device-restart" type="button" class="flat" title="Stops and starts the adb server. Helps when a device hangs on authorizing or another adb is running.">Restart adb</button><span style="flex:1"></span><button id="device-pick-close">Close</button></div>`);
    $("#device-auto", foot).onclick = async () => { close(); await invoke("device_choose", { serial: null }); await pollDevice(true); };
    $("#device-restart", foot).onclick = async () => { close(); try { await invoke("adb_restart"); } catch (e) { toast(String(e), true); } await pollDevice(true); }; // → commands::adb_restart
    $("#device-pick-close", foot).onclick = () => close();
    box.append(foot);
  });
}

/**
 * Shows S.connected / S.deviceMsg in the header: the pill ("Connected: <model>" or "Not connected",
 * the reason in its tooltip) and the ThorBro next to it, in the current mood (status.js). Runs on
 * every poll, so it switches live.
 */
function renderDeviceStatus() {
  const on = S.connected;
  $("#status").classList.toggle("on", on);
  $("#device").classList.toggle("on", on);
  const several = S.devices && S.devices.length >= 2;
  const waiting = !on && S.devices && S.devices.length === 1; // one device that isn't allowed yet
  $("#device-text").textContent = on ? `Connected: ${S.deviceMsg}${several ? ` · ${S.devices.length} devices` : ""}` : (several ? "Choose a device" : (waiting ? "Allow the device" : "Not connected"));
  // The pill text may be cut off with "…" in small windows, so the tooltip has it in full.
  $("#device").title = (several || waiting) ? `${on ? `Using: ${S.deviceMsg}` : S.deviceMsg}\nClick to choose which device.` : (on ? `Connected: ${S.deviceMsg}\nClick to reconnect.` : `${S.deviceMsg}\nClick to check again.`);
  renderHeaderMood(); // status.js
}
