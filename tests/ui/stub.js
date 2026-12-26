// Fake Tauri bridge for testing the ThorBro UI in a plain browser (see tests/ui/README.md).
// In-memory Thor file system, artificial latency, failure injection, call log.
(function () {
  const now = 1700000000;
  const fs = new Map(); // path -> { dir, size, mtime }
  const add = (path, dir, size = 0, mtime = now) => fs.set(path, { dir, size, mtime });
  add("/sdcard", true);
  add("/sdcard/Download", true);
  add("/sdcard/Music", true);
  add("/sdcard/a.txt", false, 10, now - 100);
  add("/sdcard/B.iso", false, 5000, now - 50);
  add("/sdcard/c.zip", false, 300, now - 10);
  add("/sdcard/Download/inner.txt", false, 1);
  add("/sdcard/big", true);
  for (let i = 0; i < 5000; i++) add(`/sdcard/big/file${i}.bin`, false, i, now + i);
  add("/storage/1A2B-3C4D", true);
  add("/storage/1A2B-3C4D/sdfile", false, 7);

  const children = (dir) => [...fs.entries()]
    .filter(([p]) => p !== dir && p.startsWith(dir + "/") && !p.slice(dir.length + 1).includes("/"))
    .map(([p, e]) => ({ name: p.slice(dir.length + 1), dir: e.dir, size: e.size, mtime: e.mtime }));

  const H = (window.HARNESS = { log: { lines: [], started: [], running: false, notRunning: [] }, calls: [], latency: {}, fail: {}, defaultLatency: 30, fs, pins: [], scanDefaults: {}, maxPins: 12, bigSize: {}, trash: [], batches: {} });
  // Answer of the "device" command (adb::Device). Tests flip it to fake plugging the Thor in or out.
  H.device = { connected: true, message: "Thor (fake)" };
  // Answer of "thor_status" (status::ThorStatus). Fake values with an SD card; tests replace it.
  // cpu.busy / cpu.total grow on every call (H.cpuStep per call), so the load is H.cpuStep.busy %.
  H.thorStatus = {
    battery: { percent: 80, status: 3 },
    internal: { total: 499e9, free: 295e9 },
    sd: { total: 128e9, free: 25e9 },
    cpu: { busy: 300000, total: 10700000 },
    ram: { total: 16e9, available: 10.8e9 },
    cpu_temp_c: 34.8,
  };
  H.cpuStep = { busy: 23, total: 100 };
  // Saves tab and game catalog (Update 9): empty by default, the Update 9 tests fill them.
  H.games = {};
  H.profiles = { profiles: [], errors: [], user_dir: "/home/me/.config/thorBro/profiles" };
  H.catalog = { consoles: [], emulators: [], search: [], profile_errors: [] };
  H.artMissing = [];
  H.coverUrls = [];
  H.status = {};
  H.defaultStatus = { pc: { exists: false, files: 0, newest: 0, newest_text: "—", summary: "", names: [] }, thor: { exists: false, files: 0, newest: 0, newest_text: "—", summary: "", names: [] }, same: false };
  H.plan = {};
  H.browse = [];
  H.pcCands = [];
  // Fake scrcpy: detected displays, running display ids, failures; failStart[id] = error text.
  const opts = () => ({ max_size: 0, bitrate_mbps: 16, always_on_top: false });
  H.stream = {
    displays: [
      { id: 0, width: 1920, height: 1080, label: "Top screen", options: opts() },
      { id: 4, width: 1240, height: 1080, label: "Bottom screen", options: opts() },
    ],
    running: [], failures: [], seq: 0, failStart: {},
  };
  const streamStatus = () => ({ running: [...H.stream.running].sort((a, b) => a - b), modes: [...H.stream.running].map((id) => ({ display: id, text: "H.264 · 16 Mbit/s" })), failures: H.stream.failures.slice() });
  const streamStartOne = (id) => {
    H.stream.failures = H.stream.failures.filter((f) => f.display !== id);
    if (H.stream.failStart[id]) H.stream.failures.push({ display: id, seq: ++H.stream.seq, message: H.stream.failStart[id] });
    else if (!H.stream.running.includes(id)) H.stream.running.push(id);
  };
  // Fake Sunshine / Moonlight side for the "Stream PC games" sub-tab.
  H.pc = {
    status: {
      os: "linux",
      sunshine: {
        executable: "/usr/bin/sunshine", service: { state: "running", detail: "active" }, port: 47989, admin_port: 47990,
        server: { hostname: "my-pc", gamestream_version: "7.1.431.-1", uniqueid: "0123ABCD-4567-89EF-0123-456789ABCDEF", https_port: 47984, current_game: 0, busy: false },
        error: null,
      },
      addresses: {
        lan: [{ address: "192.168.1.20", interface: "eth0", kind: "lan", virtual_adapter: false }, { address: "172.17.0.1", interface: "docker0", kind: "lan", virtual_adapter: true }],
        recommended_lan: "192.168.1.20",
        tailscale: { cli_found: false, backend_state: "", running: false, ipv4: null, dns_name: null, note: "Tailscale CLI not found, showing LAN addresses only." },
        error: null,
      },
    },
    thor: { connected: true, device: "AYN Thor", moonlight: null, tailscale: null, error: null },
    login: { state: "not_stored", username: null, sunshine_version: null, message: "Sunshine has a login." },
    goodLogin: { username: "admin", password: "secret" },
    pairings: { supported: true, pairings: [] },
    pinResult: true,
    apps: ["Desktop", "Tom's \"Game\""],
    // Answer of pc_stream_send_profile (thor::SendProfileResult); failures via H.fail.pc_stream_send_profile.
    sendProfile: { message: "Starting: Intent { cmp=dev.catzeyea.thorbro/.android.MainActivity (has extras) }", games: 2, encoded_chars: 424, note: null },
  };
  const delay = (cmd, args) => {
    const l = H.latency[cmd];
    return typeof l === "function" ? l(args) : (l ?? H.defaultLatency);
  };
  const handlers = {
    device: () => ({ ...H.device }),
    cleanup_scan: ({ root }) => { H.cleanupRoot = root; return JSON.parse(JSON.stringify(H.cleanup || { root, files: 0, bytes: 0, systems: [], duplicates: [], broken: [], junk: [], hash_skipped: 0 })); },
    setup_check: () => JSON.parse(JSON.stringify(H.setupCheck || { os: "linux", adb: { found: true, version: "Android Debug Bridge version 1.0.41", path: "/usr/bin/adb", downloaded: false }, scrcpy: { found: true, version: "scrcpy 3.1", path: "/usr/bin/scrcpy", downloaded: false }, usb_problems: [], tools_dir: "/x/tools" })),
    setup_download: ({ tool }) => { H.setupDownloaded = tool; if (H.setupCheck) { H.setupCheck[tool === "adb" ? "adb" : "scrcpy"].found = true; } return { found: true, version: "x", path: "/x", downloaded: true }; },
    shots_list: () => JSON.parse(JSON.stringify(H.shots || [])),
    shots_displays: () => H.shotDisplays || [],
    shots_take: ({ display }) => { H.shotTaken = display; return "/sdcard/Pictures/Screenshots/ThorBro_x.png"; },
    adb_restart: () => { H.adbRestarted = true; return { ...H.device }; },
    device_choose: ({ serial }) => { H.chosenSerial = serial; const d = H.device; d.devices = (d.devices || []).map((x) => ({ ...x, active: x.serial === serial })); d.connected = !!serial || d.connected; d.state = "ready"; d.message = "Thor"; return { ...d }; },
    compare_plan: ({ pcRoot, thorRoot }) => { H.compared = { pcRoot, thorRoot }; return JSON.parse(JSON.stringify(H.compare || { consoles: [], bytes_to_thor: 0, bytes_to_pc: 0, folders_unsized: 0, thor_free: null })); },
    lansend_discover: () => JSON.parse(JSON.stringify(H.lanFound || [])),
    lansend_check: ({ addr, code }) => { H.lanCheck = { addr, code }; if (code !== "123456") throw "Wrong code. Look at the 6 digit code on the Thor."; return { api: 2, version: "0.2.0", free_bytes: 5000, backups: true }; },
    lansend_send: ({ addr, code, paths, dir }) => { H.lanSent = { addr, code, paths, dir }; H.emit("lansend-progress", { index: 1, count: paths.length, name: "a.nsp", done_bytes: 5, total_bytes: 10 }); return { files: paths.length, bytes: 10, renamed: [["a.nsp", "a (2).nsp"]], cancelled: false }; },
    lansend_cancel: () => { H.lanCancelled = true; },
    setup_candidates: () => JSON.parse(JSON.stringify(H.setupCands || [])),
    setup_backups: () => JSON.parse(JSON.stringify(H.setupBackups || [])),
    setup_backup: ({ ids }) => { H.setupMade = ids; return { path: "/x/b.zip", name: "ThorBro-setup-test.zip", size: 10, modified: 0 }; },
    setup_preview: ({ archive }) => JSON.parse(JSON.stringify(H.setupPreview || [])),
    setup_restore: (args) => { H.setupRestored = args; return "/x/before.zip"; },
    media_defaults: () => ({ pc_root: H.mediaPc === undefined ? "/home/me/ES-DE/downloaded_media" : H.mediaPc, thor_roots: ["/sdcard/ES-DE/downloaded_media"] }),
    media_plan: (args) => { H.mediaPlanArgs = args; return JSON.parse(JSON.stringify(H.mediaPlan)); },
    media_start: (args) => { H.mediaStart = args; return 3; },
    bios_check: () => JSON.parse(JSON.stringify(H.bios || [])),
    debug_info: (args) => { H.debugArgs = args; return "ThorBro 0.0.0\nDevice: fake"; },
    wifi_address: () => H.wifiAddress || null,
    wifi_switch: () => { H.wifiAddress = "192.168.1.5:5555"; return H.wifiAddress; },
    wifi_pair: (args) => { H.wifiPaired = args; if (!/^\d{6}$/.test(args.code)) throw "The pairing code has 6 digits."; H.wifiAddress = args.connectAddress; return H.wifiAddress; },
    wifi_connect: ({ address }) => { H.wifiAddress = address; return address; },
    wifi_forget: () => { H.wifiAddress = null; return null; },
    check_updates: ({ connected }) => ({ pc: (H.updates || {}).pc || null, thor_app: connected ? (H.updates || {}).thor_app || null : null }),
    open_release: ({ url }) => { H.openedRelease = url; return null; },
    thor_status: () => {
      const st = JSON.parse(JSON.stringify(H.thorStatus));
      if (H.thorStatus.cpu) { H.thorStatus.cpu.busy += H.cpuStep.busy; H.thorStatus.cpu.total += H.cpuStep.total; }
      return st;
    },
    places: () => ({
      places: [{ label: "Internal storage", path: "/sdcard", games: false }, { label: "SD card (1A2B-3C4D)", path: "/storage/1A2B-3C4D", games: false }],
      libs: [], start: "/sdcard",
    }),
    refresh_libs: () => [],
    list_dir: ({ path }) => { if (!fs.get(path)?.dir) throw "No such folder"; return children(path); },
    remember_dir: () => null,
    rename: ({ from, to }) => {
      const e = fs.get(from); if (!e) throw "gone";
      for (const [p, v] of [...fs]) if (p === from || p.startsWith(from + "/")) { fs.delete(p); fs.set(to + p.slice(from.length), v); }
    },
    make_dir: ({ path }) => add(path, true),
    // Like files::move_paths: a taken name (ignoring case) gets a counter, "a.txt" -> "a (2).txt".
    move_paths: ({ sources, dest, log }) => sources.map((src) => {
      const name = src.split("/").pop();
      const takenName = (n) => [...fs.keys()].some((p) => p.toLowerCase() === (dest + "/" + n).toLowerCase());
      let free = name;
      if (takenName(name)) {
        const dot = fs.get(src)?.dir ? -1 : name.lastIndexOf(".");
        const [stem, ext] = dot > 0 ? [name.slice(0, dot), name.slice(dot)] : [name, ""];
        for (let n = 2; takenName(free = `${stem} (${n})${ext}`); n++);
      }
      const to = dest + "/" + free;
      for (const [p, v] of [...fs]) if (p === src || p.startsWith(src + "/")) { fs.delete(p); fs.set(to + p.slice(src.length), v); }
      if (log && H.batches[log]) H.batches[log].steps.push({ from: src, to });
      return { path: src, error: null, target: to };
    }),
    // Undo log (movelog.rs): H.batches[log] = { op, steps: [{ from, to }], undone }.
    begin_batch: ({ op }) => { const log = `/sdcard/ThorBro/logs/moves-${Object.keys(H.batches).length + 1}.jsonl`; H.batches[log] = { op, steps: [], undone: false }; return log; },
    move_history: () => Object.entries(H.batches).map(([log, b], i) => ({ log, op: b.op, time: 1000 + i, count: b.steps.length, folder: b.steps[0] ? b.steps[0].from.replace(/\/[^/]*$/, "") : "", target: b.steps[0] ? b.steps[0].to.replace(/\/[^/]*$/, "") : "", undone: b.undone, undoable: !b.undone && b.steps.length > 0 })).sort((a, b) => b.time - a.time),
    undo_batch: ({ log }) => {
      const batch = H.batches[log];
      if (!batch || batch.undone) throw "This was undone already";
      let restored = 0; const dirs = [];
      for (const { from, to } of batch.steps.slice().reverse()) {
        if (!fs.has(to) || fs.has(from)) continue;
        for (const [p, v] of [...fs]) if (p === to || p.startsWith(to + "/")) { fs.delete(p); fs.set(from + p.slice(to.length), v); }
        restored++; dirs.push(from.slice(0, from.lastIndexOf("/")), to.slice(0, to.lastIndexOf("/")));
      }
      batch.undone = true;
      return { restored, problems: [], dirs: [...new Set(dirs)] };
    },
    // Grid thumbnails (art::thumbnails): a key for every picture, null for anything else.
    thumbnails: ({ pictures }) => pictures.map((p) => (/\.(png|jpe?g|webp)$/i.test(p.path) ? `${String(p.size).padStart(32, "0")}.png` : null)),
    // Thor log (logcat.rs): H.log.lines is what logcat printed; log_start fails for H.log.notRunning apps.
    log_start: ({ level, package: pkg }) => {
      if (pkg && (H.log.notRunning || []).includes(pkg)) throw `${pkg} isn't running on the Thor: start it, then press Start again`;
      H.log.started.push({ level, package: pkg }); H.log.running = true; return null;
    },
    log_stop: () => { H.log.running = false; return null; },
    log_read: ({ since }) => ({ lines: H.log.lines.slice(since), next: H.log.lines.length, running: H.log.running, skipped: false }),
    log_save: ({ path }) => { H.log.saved = path; return H.log.lines.length; },
    app_logs: () => [["moves-2026-12-06_01-00-00.jsonl", 120]],
    app_log: ({ name }) => `{"type":"batch","op":"move"} (${name})`,
    // Files search (files::search): names below root containing the query, ignoring case.
    search_files: ({ root, query }) => {
      const q = query.toLowerCase();
      const hits = [...fs.entries()].filter(([p]) => p.startsWith(root + "/") && p.split("/").pop().toLowerCase().includes(q))
        .map(([path, e]) => ({ path, dir: e.dir })).sort((a, b) => a.path.localeCompare(b.path));
      return { hits: hits.slice(0, 500), more: hits.length > 500 };
    },
    // Properties dialog (props.rs)
    properties: ({ paths }) => ({
      items: paths.map((path) => { const e = fs.get(path); return { path, name: path.split("/").pop(), dir: !!(e && e.dir), size: e ? e.size || 0 : 0, mtime: 1733000000, owner: "u0_a1", mode: e && e.dir ? "drwxrws---" : "-rw-rw----", error: null }; }),
      storage: { root: "/sdcard", free: 50 * 1024 * 1024 * 1024 },
    }),
    folder_totals: ({ paths }) => { let bytes = 0, files = 0, folders = 0; for (const [p, e] of fs) if (paths.some((q) => p.startsWith(q + "/"))) { if (e.dir) folders++; else { files++; bytes += e.size || 0; } } return { bytes, files, folders }; },
    // Emulator overview (emuoverview.rs)
    emulator_overview: () => [
      { id: "eden", name: "Eden", console: "switch", package: "dev.eden.eden_emulator", installed: true, version: "0.0.3", save_location: "/sdcard/Android/data/dev.eden.eden_emulator/files", saves: 2 },
      { id: "dolphin", name: "Dolphin", console: "gc", package: "org.dolphinemu.dolphinemu", installed: false, version: null, save_location: null, saves: 0 },
    ],
    // "Watch for new games" (scan::new_game_names): the names a scan of the folder would sort.
    watch_new_games: ({ folder }) => (H.watchNames ? H.watchNames.slice() : []),
    // Default scan folder per storage (settings.rs default_scan, issue #123).
    scan_defaults: () => ({ folders: { ...H.scanDefaults }, start_in_scan: !!H.scanStart }),
    set_default_scan: ({ storage, path }) => { H.scanDefaults[storage] = path.replace(/\/+$/, ""); return { folders: { ...H.scanDefaults }, start_in_scan: !!H.scanStart }; },
    set_start_in_scan: ({ on }) => { H.scanStart = on; },
    resolve_scan_folder: ({ storage }) => { const chosen = H.scanDefaults[storage]; return chosen && fs.has(chosen) ? chosen : `${storage}/Download`; },
    // Folder scan (scan.rs): H.scanResult(folder) gives the preview; scan_move moves like move_paths, one undo log.
    scan_folder: ({ folder }) => (H.scanResult ? JSON.parse(JSON.stringify(H.scanResult(folder))) : { folder, library: null, switch_dir: null, items: [] }),
    scan_move: ({ moves }) => {
      const log = handlers.begin_batch({ op: "move" });
      const results = [];
      for (const { path, target } of moves) {
        for (let dir = target; dir && !fs.has(dir); dir = dir.slice(0, dir.lastIndexOf("/"))) add(dir, true);
        results.push(...handlers.move_paths({ sources: [path], dest: target, log }));
      }
      return { log, results };
    },
    // Trash (trash.rs): items move under <storage>/ThorBro/trash/files, H.trash keeps their info.
    trash_paths: ({ paths }) => paths.map((p) => {
      const name = p.split("/").pop();
      if (H.fail.deleteOne === p) return { path: p, error: `${name}: Permission denied` };
      const root = p.startsWith("/storage/1A2B-3C4D") ? "/storage/1A2B-3C4D" : "/sdcard";
      let free = name;
      for (let n = 2; fs.has(`${root}/ThorBro/trash/files/${free}`); n++) free = `${name} (${n})`;
      const to = `${root}/ThorBro/trash/files/${free}`;
      const isDir = !!fs.get(p)?.dir;
      for (const [k, v] of [...fs]) if (k === p || k.startsWith(p + "/")) { fs.delete(k); fs.set(to + k.slice(p.length), v); }
      H.trash.push({ root, path: to, name, origin: p, deleted_at: Date.now(), size: 1, dir: isDir });
      return { path: p, error: null, target: to };
    }),
    trash_list: () => H.trash.filter((item) => fs.has(item.path)).map((item) => ({ ...item })).reverse(),
    trash_restore: ({ path, to }) => {
      const item = H.trash.find((i) => i.path === path);
      if (!item) throw { reason: "Not in the Trash", needs_location: false };
      if (!to && H.fail.restoreNeedsLocation === path) throw { reason: "It came from another storage", needs_location: true };
      const target = to ? `${to}/${item.name}` : item.origin;
      for (const [k, v] of [...fs]) if (k === path || k.startsWith(path + "/")) { fs.delete(k); fs.set(target + k.slice(path.length), v); }
      H.trash = H.trash.filter((i) => i !== item);
      return target;
    },
    trash_delete: ({ paths }) => paths.map((p) => {
      for (const k of [...fs.keys()]) if (k === p || k.startsWith(p + "/")) fs.delete(k);
      H.trash = H.trash.filter((i) => i.path !== p);
      return { path: p, error: null };
    }),
    delete_paths: ({ paths }) => paths.map((p) => {
      if (H.fail.deleteOne === p) return { path: p, error: `${p.split("/").pop()}: Permission denied` };
      for (const k of [...fs.keys()]) if (k === p || k.startsWith(p + "/")) fs.delete(k);
      return { path: p, error: null };
    }),
    enqueue: () => null,
    protection_warnings: () => [],
    // Sizes for the Pool and the large-transfer check (files::remote_sizes). H.bigSize[path] fakes a huge folder.
    remote_sizes: ({ paths }) => paths.map((p) => {
      if (p in H.bigSize) return H.bigSize[p];
      const e = fs.get(p); if (!e) return null;
      if (!e.dir) return e.size;
      let total = 0;
      for (const [k, v] of fs) if (k.startsWith(p + "/") && !v.dir) total += v.size;
      return total;
    }),
    paths_exist: ({ paths }) => paths.map((p) => fs.has(p)),
    // Drop card: total size of the dragged-in PC files (commands::local_sizes). Fake: 2 KiB per path.
    local_sizes: ({ paths }) => paths.length * 2048,
    log: ({ msg }) => { H.logs = (H.logs || []).concat(msg); },
    known_systems: () => (H.knownSystems || []),
    common_systems: () => ["snes", "gba"],
    // Create game folders (esde_import::create_library): folders appear in the fake file system.
    create_game_folders: ({ library, systems }) => systems.map((id) => {
      for (let dir = `${library}/${id}`; dir && !fs.has(dir); dir = dir.slice(0, dir.lastIndexOf("/"))) add(dir, true);
      add(`${library}/${id}/systeminfo.txt`, false, 100);
      return { folder: id, ok: true, text: "created" };
    }),
    add_library: ({ path }) => { H.addedLibraries = [...(H.addedLibraries || []), path]; return null; },
    // Pinned folders, like commands::pins / add_pin / remove_pin / pins_found (settings.rs: order kept, cap 12).
    pins: () => H.pins.map((p) => ({ ...p })),
    add_pin: ({ storage, path }) => {
      if (!(path === storage || path.startsWith(storage + "/"))) throw `${path} is not on ${storage}`;
      if (!H.pins.some((p) => p.storage === storage && p.path === path)) {
        if (H.pins.length >= H.maxPins) throw `You can pin up to ${H.maxPins} folders. Unpin one first.`;
        H.pins.push({ storage, path });
      }
      return H.pins.map((p) => ({ ...p }));
    },
    remove_pin: ({ storage, path }) => { H.pins = H.pins.filter((p) => !(p.storage === storage && p.path === path)); return H.pins.map((p) => ({ ...p })); },
    pins_found: ({ paths }) => paths.map((p) => !!fs.get(p)?.dir),
    classify: () => [],
    cancel_transfer: () => false,
    // Saves and the game catalog (Update 9). Tests fill H.games / H.catalog / H.status.
    games: () => JSON.parse(JSON.stringify(H.games)),
    emulator_profiles: () => JSON.parse(JSON.stringify(H.profiles)),
    game_catalog: () => { if (H.fail.game_catalog) throw H.fail.game_catalog; return JSON.parse(JSON.stringify(H.catalog)); },
    fetch_art: ({ items }) => items.map((item) => !H.artMissing.includes(item.key)),
    game_status: ({ name }) => JSON.parse(JSON.stringify(H.status[name] || H.defaultStatus)),
    plan_sync: ({ name, target }) => ({ ...JSON.parse(JSON.stringify(H.plan[name] || {})), target }),
    run_sync: () => null,
    // Restore backup (saves/restore.rs): tests fill H.backups[name].
    list_backups: ({ name }) => JSON.parse(JSON.stringify((H.backups || {})[name] || { backups: [], running_pkg: null, blocked: null })),
    restore_backup: () => null,
    peek: ({ path }) => ({ exists: true, files: 3, newest: now, newest_text: "x", summary: "3 files", names: [path] }),
    browse_emulator: () => JSON.parse(JSON.stringify(H.browse)),
    scan_pc_for: () => JSON.parse(JSON.stringify(H.pcCands)),
    set_save_folder: ({ name, side, path }) => { H.games[name][side] = path; },
    add_save: ({ title, emulator, titleId, thor }) => {
      const key = `${title} (${emulator})`;
      if (H.games[key]) throw "This save is already in your list.";
      H.games[key] = { pc: null, thor, emulator, title, title_id: titleId };
      return key;
    },
    open_profiles_dir: () => null,
    stream_displays: () => JSON.parse(JSON.stringify(H.stream.displays)),
    stream_start_displays: ({ displays }) => { displays.forEach((d) => streamStartOne(d.id)); return streamStatus(); },
    stream_start: ({ which, keyboard, controller, mouse }) => {
      H.stream.lastInput = { keyboard, controller, mouse };
      (which === "top" ? [0] : which === "bottom" ? [4] : [0, 4]).forEach(streamStartOne); return streamStatus(); },
    stream_stop_display: ({ display }) => {
      H.stream.running = H.stream.running.filter((id) => id !== display);
      H.stream.failures = H.stream.failures.filter((f) => f.display !== display);
      return streamStatus();
    },
    stream_pad_get: () => ({ map: H.pad || { layout: "default", custom: {} }, controllers: ["Test pad"], sdl: "SDL3", buttons: ["a", "b", "x", "y", "leftshoulder", "rightshoulder", "lefttrigger", "righttrigger", "back", "start", "guide", "leftstick", "rightstick", "dpup", "dpdown", "dpleft", "dpright"] }),
    stream_pad_set: ({ map }) => { H.pad = map; },
    stream_stop: () => { H.stream.running = []; H.stream.failures = []; },
    stream_status: () => streamStatus(),
    pc_stream_detect: () => JSON.parse(JSON.stringify(H.pc.status)),
    pc_stream_thor_apps: () => JSON.parse(JSON.stringify(H.pc.thor)),
    pc_stream_login_status: () => ({ ...H.pc.login }),
    pc_stream_save_login: ({ username, password }) => {
      if (username !== H.pc.goodLogin.username || password !== H.pc.goodLogin.password) throw "Sunshine rejected the login (wrong username or password).";
      H.pc.login = { state: "ok", username, sunshine_version: "2026.914.233613", message: null };
      return { ...H.pc.login };
    },
    pc_stream_forget_login: () => { H.pc.login = { state: "not_stored", username: null, sunshine_version: null, message: null }; },
    pc_stream_create_login: () => "Login created and saved in the keychain.",
    pc_stream_restart_sunshine: () => null,
    pc_stream_pairings: () => JSON.parse(JSON.stringify(H.pc.pairings)),
    pc_stream_submit_pin: () => H.pc.pinResult,
    pc_stream_apps: () => H.pc.apps.slice(),
    pc_stream_play: () => ({ message: "Starting: Intent { cmp=com.limelight/.ShortcutTrampoline }", pc_busy: false }),
    pc_stream_profile: () => ({ json: '{\n  "format": "thorbro.stream-profile"\n}', note: null }),
    pc_stream_send_profile: () => ({ ...H.pc.sendProfile }),
    pc_stream_open_link: () => null,
    pc_stream_open_web_ui: () => null,
  };
  async function invoke(cmd, args = {}) {
    H.calls.push({ cmd, args: JSON.parse(JSON.stringify(args)), t: performance.now() });
    await new Promise((r) => setTimeout(r, delay(cmd, args)));
    if (H.fail[cmd]) throw H.fail[cmd];
    if (!handlers[cmd]) throw `unknown command ${cmd}`;
    return handlers[cmd](args);
  }
  const listeners = {};
  window.__TAURI__ = {
    // Covers (thorart:// in the app): a tiny valid GIF, the key is recorded in H.coverUrls.
    core: {
      invoke,
      convertFileSrc: (key, protocol) => {
        H.coverUrls.push(`${protocol}:${key}`);
        return "data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7#" + key;
      },
    },
    event: { listen: (name, cb) => { (listeners[name] ||= []).push(cb); return Promise.resolve(() => {}); } },
    // The drag & drop handler is kept, so tests can send "enter" / "over" / "leave" / "drop" (H.dragDrop).
    webview: { getCurrentWebview: () => ({ onDragDropEvent: (cb) => { H.dragDrop = cb; return Promise.resolve(() => {}); } }) },
    dialog: { open: async () => null, save: async () => H.savePath || null },
  };
  H.emit = (name, payload) => (listeners[name] || []).forEach((cb) => cb({ payload }));
})();
