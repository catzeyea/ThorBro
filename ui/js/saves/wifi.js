// ThorBro UI – save sync over Wi-Fi with the Thor app (saves/wifi.rs in Rust, receive server API 2).
// Compares every game's PC save with the backups in the app, shows which side is newer and pulls
// or pushes after a confirmation. Nothing live is overwritten on the Thor: a push only adds a backup.
// Address and code are shared with the "Send over Wi-Fi" dialog (LAN in lansend.js).
"use strict";

/** Opens the "Sync saves over Wi-Fi" dialog. */
async function openWifiSaves() {
  await modal((box, close) => {
    box.append(el(`<div class="modal-head"><h2>Sync saves over Wi-Fi</h2>
      <p class="dim">On the Thor: ThorBro app → “Start receiving”. Then find the Thor, type its code and press “Compare”. Pushing only adds a backup in the app; pulling backs up your PC save first.</p></div>`));
    const body = el(`<div class="modal-body lansend"></div>`);
    const foot = el(`<div class="modal-foot"><button id="ws-compare" class="primary">Compare</button><span style="flex:1"></span><button id="ws-close">Close</button></div>`);
    box.append(body, foot);
    $("#ws-close", foot).onclick = () => close();

    const addr = el(`<input placeholder="Address, e.g. 192.168.1.20:41234" aria-label="Address of the Thor" autocomplete="off">`);
    const code = el(`<input inputmode="numeric" maxlength="6" placeholder="6 digit code" aria-label="Code shown on the Thor" autocomplete="off">`);
    const find = el(`<button type="button">Find my Thor</button>`);
    const status = el(`<p class="dim" aria-live="polite"></p>`);
    const rows = el(`<div class="lan-files"></div>`);
    addr.value = LAN.addr;
    code.value = LAN.code;
    addr.oninput = code.oninput = () => { LAN.addr = addr.value; LAN.code = code.value; };
    const row1 = el(`<div class="media-row"></div>`);
    row1.append(addr, find);
    body.append(row1, code, status, rows);

    find.onclick = async () => {
      status.textContent = "Looking for a Thor on the network … (a few seconds)";
      try {
        const found = await invoke("lansend_discover"); // → commands::lansend_discover
        if (!found.length) { status.textContent = "No Thor found. Type the address shown on the Thor."; return; }
        addr.value = LAN.addr = found[0].addr;
        status.textContent = `Found ${found[0].name}.`;
        code.focus();
      } catch (e) { status.textContent = String(e); }
    };

    const when = (secs) => (secs ? new Date(secs * 1000).toLocaleString() : "—");
    const connection = () => ({ addr: addr.value, code: code.value });

    const act = async (row, side) => {
      const toPc = side === "pull";
      const choice = await dialog({
        title: toPc ? `Take the Thor save for “${row.title}”?` : `Send the PC save of “${row.title}” to the Thor?`,
        body: toPc
          ? `Thor: ${when(row.thor_time)}\nPC: ${when(row.pc_time)}\n\nThe PC save gets replaced by the Thor's backup. Your current PC save is backed up first.`
          : `PC: ${when(row.pc_time)}\nThor: ${when(row.thor_time)}\n\nThe app only adds this as a new backup. Nothing on the Thor is overwritten.`,
        buttons: [["Cancel", null, ""], [toPc ? "Take Thor save" : "Send to the Thor", "go", "primary"]],
        defaultValue: null,
      });
      if (choice !== "go") return;
      status.textContent = toPc ? "Fetching from the Thor …" : "Sending to the Thor …";
      try {
        // → commands::wifi_saves_pull / wifi_saves_push
        await invoke(toPc ? "wifi_saves_pull" : "wifi_saves_push", { name: row.name, id: row.id, ...connection() });
        status.textContent = toPc ? `“${row.title}” is now the Thor's save.` : `“${row.title}” was added as a backup on the Thor.`;
        refreshCards();
        compare();
      } catch (e) { status.textContent = String(e); }
    };

    const draw = (list) => {
      rows.replaceChildren(...list.map((r) => {
        const label = { thor: "Thor is newer", pc: "PC is newer", same: "Same time", none: "" }[r.newer];
        const div = el(`<div class="lan-file"><span class="lan-path"></span><button type="button" class="flat ws-pull">← Thor</button><button type="button" class="flat ws-push">PC →</button></div>`);
        div.querySelector(".lan-path").textContent = `${r.title} · PC ${when(r.pc_time)} · Thor ${when(r.thor_time)} · ${label}`;
        const pull = div.querySelector(".ws-pull"), push = div.querySelector(".ws-push");
        pull.disabled = !r.thor_time;
        push.disabled = !r.pc_time;
        pull.title = "Take the Thor's save to the PC (the PC save is backed up first)";
        push.title = "Send the PC save to the Thor as a new backup";
        pull.onclick = () => act(r, "pull");
        push.onclick = () => act(r, "push");
        return div;
      }));
    };

    const compare = async () => {
      status.textContent = "Comparing …";
      try {
        const list = await invoke("wifi_saves_compare", connection()); // → commands::wifi_saves_compare
        status.textContent = list.length ? "" : "No saves to compare yet.";
        draw(list);
      } catch (e) { status.textContent = String(e); rows.replaceChildren(); }
    };
    $("#ws-compare", foot).onclick = compare;
  }, { wide: true });
}
