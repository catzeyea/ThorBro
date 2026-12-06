// ThorBro UI – "Thor log" (logcat.rs in Rust): the Thor's system log, live, with pause, a filter by
// app and lowest level, a text filter and "Save log to PC…" for bug reports. A second view shows
// the Thor app's own logs (ThorBro/logs). Polls the Rust buffer while the dialog is open.
"use strict";

/** Polling pause while the log runs, and lines kept in the view. */
const LOG_POLL_MS = 500;
const LOG_VIEW_LINES = 5000;

const LOG_LEVELS = [["V", "Verbose"], ["D", "Debug"], ["I", "Info"], ["W", "Warning"], ["E", "Error"], ["F", "Fatal"]];

/** The level letter of a threadtime line ("12-06 01:02:03.456  123  456 W Tag: text"). */
function logLevelOf(line) {
  const match = /^\S+\s+\S+\s+\d+\s+\d+\s+([VDIWEF])\s/.exec(line);
  return match ? match[1] : "";
}

/** Opens the Thor log dialog. */
async function openThorLog() {
  if (!S.connected) return toast("Thor is not connected", true);
  const apps = (CAT.data ? CAT.data.emulators : []).filter((emulator) => emulator.installed); // catalog.js
  const state = { since: 0, lines: [], paused: false, timer: 0, running: false, view: "system" };
  await modal((box, close) => {
    box.append(el(`<div class="modal-head"><h2>Thor log</h2>
      <p class="dim">The Thor's system log (adb logcat). Start an app first to follow only its lines.</p></div>`));
    const bar = el(`<div class="log-bar">
        <select id="log-view" aria-label="Which log"><option value="system">System log</option><option value="app">ThorBro app logs</option></select>
        <select id="log-app" aria-label="App"><option value="">All apps</option></select>
        <select id="log-level" aria-label="Lowest level"></select>
        <input type="search" id="log-filter" placeholder="Filter lines" aria-label="Filter lines">
        <button id="log-start" class="primary">Start</button>
        <button id="log-pause">Pause</button>
        <select id="log-file" class="hidden" aria-label="Log file"></select></div>`);
    box.append(bar);
    for (const emulator of apps) $("#log-app", bar).append(new Option(emulator.name, emulator.package));
    $("#log-app", bar).append(new Option("ThorBro (Thor app)", "dev.catzeyea.thorbro"));
    for (const [letter, name] of LOG_LEVELS) $("#log-level", bar).append(new Option(`${name} and up`, letter));
    $("#log-level", bar).value = "I";
    const view = el(`<div class="modal-body"><pre class="log-view" tabindex="0"></pre><p class="dim log-status"></p></div>`);
    box.append(view);
    const foot = el(`<div class="modal-foot"><button id="log-save">Save log to PC …</button><span style="flex:1"></span><button id="log-close">Close</button></div>`);
    box.append(foot);
    const pre = $(".log-view", view);
    const status = (text) => { $(".log-status", view).textContent = text; };

    const render = () => {
      const filter = $("#log-filter", bar).value.trim().toLowerCase();
      const shown = filter ? state.lines.filter((line) => line.toLowerCase().includes(filter)) : state.lines;
      const atBottom = pre.scrollTop + pre.clientHeight >= pre.scrollHeight - 30;
      pre.replaceChildren(...shown.map((line) => {
        const span = document.createElement("span");
        span.className = `log-${logLevelOf(line) || "x"}`;
        span.textContent = line + "\n";
        return span;
      }));
      if (atBottom || !state.paused) pre.scrollTop = pre.scrollHeight;
    };
    const poll = async () => {
      clearTimeout(state.timer);
      if (state.view !== "system") return;
      try {
        const chunk = await invoke("log_read", { since: state.since }); // → commands::log_read
        state.since = chunk.next;
        if (chunk.lines.length && !state.paused) {
          state.lines.push(...chunk.lines);
          if (state.lines.length > LOG_VIEW_LINES) state.lines.splice(0, state.lines.length - LOG_VIEW_LINES);
          render();
        }
        state.running = chunk.running;
        status(chunk.running ? (state.paused ? "Paused: new lines are not shown." : `Live · ${state.lines.length} lines`) : `Stopped · ${state.lines.length} lines`);
      } catch (e) {
        status(`Couldn't read the log: ${e}`);
      }
      $("#log-start", bar).textContent = state.running ? "Restart" : "Start";
      if (state.running) state.timer = setTimeout(poll, LOG_POLL_MS);
    };
    const start = async () => {
      state.since = 0; state.lines = []; state.paused = false;
      $("#log-pause", bar).textContent = "Pause";
      render();
      status("Starting …");
      try {
        await invoke("log_start", { level: $("#log-level", bar).value, package: $("#log-app", bar).value || null }); // → commands::log_start
      } catch (e) {
        status(String(e));
        return;
      }
      poll();
    };
    const showAppLogs = async () => {
      clearTimeout(state.timer);
      const select = $("#log-file", bar);
      let files = [];
      try { files = await invoke("app_logs"); } catch (e) { status(String(e)); } // → commands::app_logs
      select.replaceChildren(...files.map(([name, size]) => new Option(`${name} (${human(size)})`, name)));
      if (!files.length) { state.lines = []; render(); status("The Thor app has written no logs yet (ThorBro/logs)."); return; }
      select.onchange = async () => {
        try {
          const text = await invoke("app_log", { name: select.value }); // → commands::app_log
          state.lines = text.split("\n");
          render();
          pre.scrollTop = 0;
          status(`ThorBro/logs/${select.value}`);
        } catch (e) { status(String(e)); }
      };
      select.onchange();
    };

    $("#log-view", bar).onchange = () => {
      state.view = $("#log-view", bar).value;
      const system = state.view === "system";
      for (const id of ["#log-app", "#log-level", "#log-start", "#log-pause"]) $(id, bar).classList.toggle("hidden", !system);
      $("#log-file", bar).classList.toggle("hidden", system);
      $("#log-save", foot).classList.toggle("hidden", !system);
      if (system) { state.lines = []; render(); start(); } else { invoke("log_stop"); showAppLogs(); }
    };
    $("#log-start", bar).onclick = start;
    $("#log-app", bar).onchange = start;
    $("#log-level", bar).onchange = start;
    $("#log-filter", bar).oninput = render;
    $("#log-pause", bar).onclick = () => {
      state.paused = !state.paused;
      $("#log-pause", bar).textContent = state.paused ? "Resume" : "Pause";
      if (!state.paused) poll();
    };
    $("#log-save", foot).onclick = async () => {
      const stamp = new Date().toISOString().slice(0, 19).replace(/[T:]/g, "-");
      const path = await T.dialog.save({ title: "Save the Thor log", defaultPath: `thor-log-${stamp}.txt` });
      if (!path) return;
      try {
        const count = await invoke("log_save", { path }); // → commands::log_save
        toast(`${count} lines saved to ${path}`);
      } catch (e) {
        toast(String(e), true);
      }
    };
    $("#log-close", foot).onclick = () => close(null);
    start();
  }, { wide: true });
  clearTimeout(state.timer);
  invoke("log_stop").catch(() => {}); // → commands::log_stop
}

$("#side-log").onclick = openThorLog;
