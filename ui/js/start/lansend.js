// ThorBro UI – send over Wi-Fi without adb (lansend.rs in Rust): talks to the "Start receiving"
// server of the ThorBro app on the Thor. The Thor shows a 6 digit code and an address; ThorBro finds
// the Thor on the network (or you type the address), checks the code, and sends files and folders.
// The Thor never overwrites: a taken name becomes "name (2).ext" and the dialog says so.
"use strict";

const LAN = { addr: "", code: "", checked: null, paths: [], sending: false };

/** Opens the "Send over Wi-Fi" dialog. Works without adb and without a USB cable. */
async function openLanSend() {
  LAN.checked = null;
  await modal((box, close) => {
    box.append(el(`<div class="modal-head"><h2>Send to the Thor over Wi-Fi</h2>
      <p class="dim">No cable and no USB debugging. Both devices must be on the same Wi-Fi. Do this:</p>
      <ol class="dim wifi-steps"><li>On the Thor: open the ThorBro app, go to the ThorBro tab and press “Start receiving”. It shows a 6-digit code.</li><li>Here: press “Find my Thor” and pick it (or type the address the Thor shows).</li><li>Type the 6-digit code, add the files and press “Send”.</li></ol></div>`));
    const body = el(`<div class="modal-body lansend"></div>`);
    box.append(body);
    const foot = el(`<div class="modal-foot"><button id="lan-send" class="primary" disabled>Send</button><button id="lan-cancel" class="hidden">Cancel</button><span class="dim lan-sel"></span><span style="flex:1"></span><button id="lan-close">Close</button></div>`);
    box.append(foot);
    $("#lan-close", foot).onclick = () => close();

    const addr = el(`<input id="lan-addr" placeholder="Address, e.g. 192.168.1.20:41234" aria-label="Address of the Thor" autocomplete="off">`);
    const code = el(`<input id="lan-code" inputmode="numeric" maxlength="6" placeholder="6 digit code" aria-label="Code shown on the Thor" autocomplete="off">`);
    const find = el(`<button type="button" id="lan-find">Find my Thor</button>`);
    const found = el(`<div class="lan-found"></div>`);
    const dir = el(`<input id="lan-dir" placeholder="Folder on the Thor below Download (optional), e.g. switch/update" aria-label="Folder on the Thor">`);
    const status = el(`<p class="dim" aria-live="polite"></p>`);
    const list = el(`<div class="lan-files"></div>`);
    const addFiles = el(`<button type="button" id="lan-add-files">Add files …</button>`);
    const addFolder = el(`<button type="button" id="lan-add-folder">Add folder …</button>`);
    const bar = el(`<progress class="hidden" id="lan-bar" max="1" value="0"></progress>`);
    addr.value = LAN.addr;
    code.value = LAN.code;
    const row1 = el(`<div class="media-row"></div>`);
    row1.append(addr, find);
    const row2 = el(`<div class="media-row"></div>`);
    row2.append(addFiles, addFolder);
    body.append(el(`<div><b>Step 1 and 2: the Thor and its code</b></div>`), row1, found, code, status,
      el(`<div><b>Step 3: what to send</b></div>`), row2, list, dir, bar);

    const updateFoot = () => {
      $("#lan-send", foot).disabled = LAN.sending || !LAN.paths.length || !addr.value.trim() || code.value.trim().length !== 6;
      $(".lan-sel", foot).textContent = LAN.paths.length ? `${LAN.paths.length} item${LAN.paths.length === 1 ? "" : "s"}` : "";
    };
    const redrawList = () => {
      list.replaceChildren(...LAN.paths.map((p, i) => {
        const r = el(`<div class="lan-file"><span class="lan-path"></span><button type="button" class="flat" aria-label="Remove">×</button></div>`);
        r.querySelector(".lan-path").textContent = p.split(/[\\/]/).pop() || p;
        r.querySelector("button").onclick = () => { LAN.paths.splice(i, 1); redrawList(); };
        return r;
      }));
      updateFoot();
    };
    addr.oninput = code.oninput = () => { LAN.addr = addr.value; LAN.code = code.value; LAN.checked = null; updateFoot(); };

    find.onclick = async () => {
      status.textContent = "Looking for a Thor on the network … (a few seconds)";
      found.replaceChildren();
      let list2 = [];
      try { list2 = await invoke("lansend_discover"); } catch (e) { status.textContent = String(e); return; } // → commands::lansend_discover
      if (!list2.length) { status.textContent = "No Thor found. Is “Start receiving” on? You can also type the address shown on the Thor."; return; }
      status.textContent = list2.length === 1 ? "Found one Thor." : "Found several, pick one.";
      for (const f of list2) {
        const b = el(`<button type="button" class="lan-pick"></button>`);
        b.textContent = `${f.name} · ${f.addr}`;
        b.onclick = () => { addr.value = f.addr; LAN.addr = f.addr; code.focus(); updateFoot(); };
        found.append(b);
      }
      if (list2.length === 1) { addr.value = list2[0].addr; LAN.addr = list2[0].addr; code.focus(); updateFoot(); }
    };
    addFiles.onclick = async () => {
      const picked = await T.dialog.open({ multiple: true, title: "Files to send to the Thor" });
      if (picked) { LAN.paths.push(...[].concat(picked).filter((p) => !LAN.paths.includes(p))); redrawList(); }
    };
    addFolder.onclick = async () => {
      const picked = await T.dialog.open({ directory: true, title: "Folder to send to the Thor" });
      if (picked && !LAN.paths.includes(picked)) { LAN.paths.push(picked); redrawList(); }
    };

    $("#lan-cancel", foot).onclick = () => { invoke("lansend_cancel"); status.textContent = "Stopping after this piece …"; };
    $("#lan-send", foot).onclick = async () => {
      LAN.sending = true;
      updateFoot();
      status.textContent = "Checking the code …";
      try {
        LAN.checked = await invoke("lansend_check", { addr: addr.value, code: code.value }); // → commands::lansend_check
      } catch (e) { status.textContent = String(e); LAN.sending = false; updateFoot(); return; }
      bar.classList.remove("hidden");
      $("#lan-cancel", foot).classList.remove("hidden");
      const unlisten = await T.event.listen("lansend-progress", (e) => {
        const p = e.payload;
        bar.value = p.total_bytes ? p.done_bytes / p.total_bytes : 0;
        status.textContent = `File ${p.index} of ${p.count}: ${p.name} (${human(p.done_bytes)} of ${human(p.total_bytes)})`;
      });
      try {
        const res = await invoke("lansend_send", { addr: addr.value, code: code.value, paths: LAN.paths, dir: dir.value.trim() }); // → commands::lansend_send
        if (res.cancelled) status.textContent = `Stopped. ${res.files} file${res.files === 1 ? "" : "s"} arrived before that.`;
        else {
          status.textContent = `Sent ${res.files} file${res.files === 1 ? "" : "s"} (${human(res.bytes)}) to the Download folder on the Thor.`;
          if (res.renamed.length) status.textContent += ` Kept both: ${res.renamed.map(([a, b]) => `${a} → ${b}`).join(", ")}.`;
          LAN.paths = [];
          redrawList();
        }
      } catch (e) { status.textContent = String(e); }
      unlisten();
      bar.classList.add("hidden");
      $("#lan-cancel", foot).classList.add("hidden");
      LAN.sending = false;
      updateFoot();
    };
    redrawList();
  }, { wide: true });
}
