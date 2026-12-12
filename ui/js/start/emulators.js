// ThorBro UI – emulator overview card on Start (issue #120, commands::emulator_overview → emuoverview.rs):
// every emulator ThorBro knows with installed / missing, its version and the save location ThorBro
// found. Missing ones are greyed out with a one-line hint (not an error). A click on an installed
// emulator opens the Saves tab. Read once per connection and when Start opens with no data yet.
"use strict";

const EMU = { rows: null, loading: false };

/** Reads the overview from the Thor (one at a time) and draws it. */
async function loadEmulatorOverview(force = false) {
  const card = $("#start-emus");
  if (!card) return;
  if (!S.connected) { EMU.rows = null; return renderEmulatorOverview(); }
  if (EMU.loading || (EMU.rows && !force)) return;
  EMU.loading = true;
  try {
    EMU.rows = await invoke("emulator_overview"); // → commands::emulator_overview
  } catch (_) {
    EMU.rows = null;
  } finally {
    EMU.loading = false;
    renderEmulatorOverview();
  }
}

/** Draws the card; hidden without a Thor or data. */
function renderEmulatorOverview() {
  const card = $("#start-emus");
  const rows = S.connected ? EMU.rows : null;
  card.classList.toggle("hidden", !rows || !rows.length);
  if (!rows) return;
  const installed = rows.filter((row) => row.installed).length;
  $("#start-emus-count").textContent = `${installed} of ${rows.length} installed`;
  const list = $("#start-emus-list");
  list.replaceChildren(...rows.map((row) => {
    const line = el(`<button type="button" class="emu-line"><span class="emu-name"></span><span class="emu-state"></span><span class="emu-ver"></span><span class="emu-save dim"></span></button>`);
    line.querySelector(".emu-name").textContent = row.name;
    line.querySelector(".emu-state").textContent = row.installed ? "installed" : "missing";
    line.querySelector(".emu-ver").textContent = row.installed ? (row.version || "version unknown") : "";
    line.querySelector(".emu-save").textContent = row.installed ? (row.save_location || "no saves found yet") : `Not installed. Only needed for ${row.console}.`;
    line.classList.toggle("is-missing", !row.installed);
    line.title = row.installed ? `${row.package}\nOpen the Saves tab` : row.package;
    line.disabled = !row.installed;
    line.onclick = () => showTab("saves");
    return line;
  }));
}

$("#start-emus-toggle").onclick = () => {
  const list = $("#start-emus-list");
  list.classList.toggle("hidden");
  $("#start-emus-toggle").setAttribute("aria-expanded", String(!list.classList.contains("hidden")));
};
