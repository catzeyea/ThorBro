// ThorBro UI – "Thor log" (logcat.rs in Rust): the Thor's system log, live, with pause, a filter by
// app and lowest level, a text filter and "Save log to PC…" for bug reports. A second view shows
// the Thor app's own logs (ThorBro/logs). Its own tab ("Log"); logcat runs and the Rust buffer is
// polled only while that tab is open (showTab in device.js calls logEnter / logLeave).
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

/** State of the log tab: the shown lines, polling, which view. */
const LOG = { since: 0, lines: [], paused: false, timer: 0, running: false, view: "system", appsFilled: false };

const logPre = () => $("#page-log .log-view");
const logStatus = (text) => { $("#page-log .log-status").textContent = text; };

/** Redraws the lines (with the text filter), keeping the view at the bottom while it runs. */
function logRender() {
  const pre = logPre();
  const filter = $("#log-filter").value.trim().toLowerCase();
  const shown = filter ? LOG.lines.filter((line) => line.toLowerCase().includes(filter)) : LOG.lines;
  const atBottom = pre.scrollTop + pre.clientHeight >= pre.scrollHeight - 30;
  pre.replaceChildren(...shown.map((line) => {
    const span = document.createElement("span");
    span.className = `log-${logLevelOf(line) || "x"}`;
    span.textContent = line + "\n";
    return span;
  }));
  if (atBottom || !LOG.paused) pre.scrollTop = pre.scrollHeight;
}

/** Fetches new lines from the Rust buffer while logcat runs and the tab is open. */
async function logPoll() {
  clearTimeout(LOG.timer);
  if (LOG.view !== "system" || S.tab !== "log") return;
  try {
    const chunk = await invoke("log_read", { since: LOG.since }); // → commands::log_read
    LOG.since = chunk.next;
    if (chunk.lines.length && !LOG.paused) {
      LOG.lines.push(...chunk.lines);
      if (LOG.lines.length > LOG_VIEW_LINES) LOG.lines.splice(0, LOG.lines.length - LOG_VIEW_LINES);
      logRender();
    }
    LOG.running = chunk.running;
    logStatus(chunk.running ? (LOG.paused ? "Paused: new lines are not shown." : `Live · ${LOG.lines.length} lines`) : `Stopped · ${LOG.lines.length} lines`);
  } catch (e) {
    logStatus(`Couldn't read the log: ${e}`);
  }
  $("#log-start").textContent = LOG.running ? "Restart" : "Start";
  if (LOG.running && S.tab === "log") LOG.timer = setTimeout(logPoll, LOG_POLL_MS);
}

/** (Re)starts logcat with the chosen app and level. */
async function logStart() {
  if (!S.connected) { LOG.running = false; return logStatus("Thor is not connected."); }
  LOG.since = 0; LOG.lines = []; LOG.paused = false;
  $("#log-pause").textContent = "Pause";
  logRender();
  logStatus("Starting …");
  try {
    await invoke("log_start", { level: $("#log-level").value, package: $("#log-app").value || null }); // → commands::log_start
  } catch (e) {
    logStatus(String(e));
    return;
  }
  logPoll();
}

/** The second view: the Thor app's own log files (ThorBro/logs). */
async function logShowAppFiles() {
  clearTimeout(LOG.timer);
  const select = $("#log-file");
  let files = [];
  try { files = await invoke("app_logs"); } catch (e) { logStatus(String(e)); } // → commands::app_logs
  select.replaceChildren(...files.map(([name, size]) => new Option(`${name} (${human(size)})`, name)));
  if (!files.length) { LOG.lines = []; logRender(); logStatus("The Thor app has written no logs yet (ThorBro/logs)."); return; }
  select.onchange = async () => {
    try {
      const text = await invoke("app_log", { name: select.value }); // → commands::app_log
      LOG.lines = text.split("\n");
      logRender();
      logPre().scrollTop = 0;
      logStatus(`ThorBro/logs/${select.value}`);
    } catch (e) { logStatus(String(e)); }
  };
  select.onchange();
}

/** The app list: installed emulators (from the catalog) plus the Thor app. Filled once. */
function logFillApps() {
  if (LOG.appsFilled || !CAT.data) return;
  const select = $("#log-app");
  for (const emulator of CAT.data.emulators.filter((emulator) => emulator.installed)) select.append(new Option(emulator.name, emulator.package)); // catalog.js
  select.append(new Option("ThorBro (Thor app)", "dev.catzeyea.thorbro"));
  LOG.appsFilled = true;
}

/** Called by showTab when the Log tab opens: starts the system log (or reloads the app logs). */
function logEnter() {
  logFillApps();
  if (LOG.view === "system") logStart();
  else logShowAppFiles();
}

/** Called by showTab when the Log tab is left: logcat stops, nothing runs in the background. */
function logLeave() {
  clearTimeout(LOG.timer);
  LOG.running = false;
  invoke("log_stop").catch(() => {}); // → commands::log_stop
}

for (const [letter, name] of LOG_LEVELS) $("#log-level").append(new Option(`${name} and up`, letter));
$("#log-level").value = "I";
$("#log-view").onchange = () => {
  LOG.view = $("#log-view").value;
  const system = LOG.view === "system";
  for (const id of ["#log-app", "#log-level", "#log-start", "#log-pause", "#log-save"]) $(id).classList.toggle("hidden", !system);
  $("#log-file").classList.toggle("hidden", system);
  if (system) { LOG.lines = []; logRender(); logStart(); } else { logLeave(); logShowAppFiles(); }
};
$("#log-start").onclick = logStart;
$("#log-app").onchange = logStart;
$("#log-level").onchange = logStart;
$("#log-filter").oninput = logRender;
$("#log-pause").onclick = () => {
  LOG.paused = !LOG.paused;
  $("#log-pause").textContent = LOG.paused ? "Resume" : "Pause";
  if (!LOG.paused) logPoll();
};
$("#log-save").onclick = async () => {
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
