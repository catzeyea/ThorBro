// UI tests for the file manager, the transfer strip and the stream tab, evaluated inside the page (real index.html + scripts, fake Tauri
// bridge from stub.js). Returns a JSON string: [{ name, ok, info }].
(async () => {
  const H = window.HARNESS;
  const results = [];
  const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
  const until = async (cond, ms = 3000) => { const t0 = performance.now(); while (!cond()) { if (performance.now() - t0 > ms) return false; await sleep(10); } return true; };
  const check = (name, ok, info = "") => results.push({ name, ok: !!ok, info: String(info) });
  const rowEls = () => [...document.querySelectorAll("#filelist .row")];
  const rowByName = (n) => rowEls().find((r) => r._entry && r._entry.name === n);
  const names = () => S.shown.map((e) => e.name);
  const key = (k, opts = {}) => (document.activeElement || document.body).dispatchEvent(new KeyboardEvent("keydown", { key: k, bubbles: true, cancelable: true, ...opts }));
  const mouse = (target, type, opts = {}) => {
    const box = target.getBoundingClientRect();
    target.dispatchEvent(new MouseEvent(type, { bubbles: true, cancelable: true, button: 0, clientX: box.left + 60, clientY: box.top + 10, ...opts }));
  };
  const click = (name, opts = {}) => { const r = rowByName(name); mouse(r, "mousedown", opts); mouse(r, "mouseup", opts); mouse(r, "click", opts); };
  const callsOf = (cmd) => H.calls.filter((c) => c.cmd === cmd);
  const editor = () => document.querySelector("input.rename");
  const typeInto = (input, value, finalKey = "Enter") => { input.value = value; input.dispatchEvent(new KeyboardEvent("keydown", { key: finalKey, bubbles: true })); };

  try {
    // ---- launch page (Update 6): every launch lands on Start, the last tab is not remembered
    const activePages = () => [...document.querySelectorAll(".page.active")].map((p) => p.id);
    const activeTabs = () => [...document.querySelectorAll(".tab.active")].map((b) => b.dataset.tab);
    check("launch: Start is the open page and the active tab",
      S.tab === "start" && activePages().join() === "page-start" && activeTabs().join() === "start", `${S.tab} ${activePages()} ${activeTabs()}`);
    let storedKeys = [];
    try { storedKeys = Object.keys(localStorage); } catch (_) { /* no storage: nothing remembered either */ }
    check("launch: the open tab is not stored anywhere", !storedKeys.some((k) => /tab|page/i.test(k)), storedKeys.join());

    // ---- header (Update 6): one shared header, connected state at launch (stub: Thor connected)
    const header = $(".topbar");
    const statusMascot = () => $("#device-mascot").getAttribute("src");
    await until(() => S.connected);
    check("header: exactly one header, outside the pages", document.querySelectorAll("header").length === 1 && !header.closest(".page"));
    check("header: wordmark 'ThorBro' and three ThorBros (sage, orange, coral SVGs)",
      $(".brand-word").textContent === "ThorBro" &&
      [...document.querySelectorAll(".brand-bros .bro")].map((i) => i.getAttribute("src")).join() ===
        "assets/mascot/thorbro-bro-sage.svg,assets/mascot/thorbro-bro-orange.svg,assets/mascot/thorbro-bro-coral.svg",
      [...document.querySelectorAll(".brand-bros .bro")].map((i) => i.getAttribute("src")).join());
    check("header: no old square logo in the header", !header.querySelector(".brand-logo, img[src*='logo-256']"));
    check("header: wordmark is semi-transparent and bold", getComputedStyle($(".brand-word")).opacity === "0.72" && Number(getComputedStyle($(".brand-word")).fontWeight) >= 700,
      `${getComputedStyle($(".brand-word")).opacity} ${getComputedStyle($(".brand-word")).fontWeight}`);
    check("header: ThorBros are in front of the wordmark",
      getComputedStyle($(".brand-bros")).zIndex === "1" && getComputedStyle($(".brand-bros")).position === "relative");
    check("header connected: pill 'Connected: <model>', solid outline, green dot",
      $("#device-text").textContent === "Connected: Thor (fake)" && $("#device").classList.contains("on") &&
      getComputedStyle($("#device")).borderTopStyle === "solid" && getComputedStyle($("#device .dot")).backgroundColor !== "rgba(0, 0, 0, 0)",
      `${$("#device-text").textContent} ${getComputedStyle($("#device")).borderTopStyle}`);
    check("header connected: ThorBro awake in the 'fit' mood (thorbro-base), not tilted",
      statusMascot() === "assets/mascot/thorbro-base.svg" && getComputedStyle($("#device-mascot")).transform === "none",
      `${statusMascot()} ${getComputedStyle($("#device-mascot")).transform}`);
    {
      const seen = [];
      for (const tab of ["start", "files", "saves", "stream"]) {
        showTab(tab);
        const box = header.getBoundingClientRect();
        if (box.height > 0 && $(".brand-bros").getBoundingClientRect().height > 0 && $("#device-mascot").getBoundingClientRect().height > 0) seen.push(tab);
      }
      // Stream's sub-pages (PC games, Mirror, Help) live inside #page-stream, below the shared header.
      check("header: shown on Start, Files, Saves and Stream", seen.join() === "start,files,saves,stream", seen.join());
    }
    {
      // Wordmark, nav and status must sit in one row and fit in the test window (headless Firefox's
      // own default size). run.mjs checks the header at other window sizes afterwards.
      const rects = [$(".brand"), $(".tabs"), $(".status")].map((n) => n.getBoundingClientRect());
      const oneRow = rects.every((r) => r.top < rects[1].bottom && r.bottom > rects[1].top);
      const hb = header.getBoundingClientRect();
      check("header: one row, no overflow, about 150 px or less in the test window",
        oneRow && hb.height <= 160 && header.scrollWidth <= header.clientWidth && document.documentElement.scrollWidth <= innerWidth,
        `${innerWidth}x${innerHeight} oneRow=${oneRow} h=${Math.round(hb.height)} sw=${header.scrollWidth}/${header.clientWidth}`);
      check("header: pill text not cut off in the test window", $("#device-text").scrollWidth <= $("#device-text").clientWidth,
        `${$("#device-text").scrollWidth}/${$("#device-text").clientWidth}`);
    }
    showTab("files");

    // ---- initial load
    check("initial listing shown", await until(() => S.cwd === "/sdcard" && FM.status === "ready" && S.shown.length === 6), JSON.stringify(names()));
    check("folders first, natural name order", names().join(",") === "big,Download,Music,a.txt,B.iso,c.zip", names().join(","));
    check("remember_dir called for shown folder", callsOf("remember_dir").some((c) => c.args.path === "/sdcard"));
    check("transfer strip hidden while nothing runs", $("#progress").classList.contains("hidden"));

    // ---- virtualization
    go("/sdcard/big");
    check("big folder listed", await until(() => S.cwd === "/sdcard/big" && S.shown.length === 5000), S.shown.length);
    await sleep(50);
    const domRows = rowEls().length;
    check("virtualized: only visible rows in DOM", domRows > 0 && domRows < 80, `${domRows} rows in DOM for 5000 entries`);
    const list = $("#filelist");
    list.scrollTop = LAYOUT.rowHeight() * 2500;
    list.dispatchEvent(new Event("scroll"));
    await sleep(60);
    check("scrolling renders the rows at that position", rowEls().some((r) => r._entry.name.startsWith("file25")), rowEls().slice(0, 2).map((r) => r._entry.name).join(","));
    check("still few rows after scrolling", rowEls().length < 80, rowEls().length);

    // keyed diff: an identical refresh must not touch the DOM
    const before = new Map(rowEls().map((r) => [r._entry.name, r]));
    let mutations = 0;
    const mo = new MutationObserver((m) => { mutations += m.length; });
    mo.observe($("#list-sizer"), { childList: true, subtree: true, characterData: true, attributes: true });
    const n0 = callsOf("list_dir").length;
    refreshCurrent();
    await until(() => callsOf("list_dir").length > n0);
    await sleep(120);
    mo.disconnect();
    check("identical refresh keeps row elements (keyed)", rowEls().every((r) => before.get(r._entry.name) === r));
    check("identical refresh causes no DOM mutations in rows", mutations === 0, `${mutations} mutations`);

    // ---- cache + back/forward
    goBack();
    check("back to /sdcard is instant from cache (synchronous)", S.cwd === "/sdcard" && S.shown.length === 6 && FM.status === "ready", `${S.cwd} ${S.shown.length}`);
    goForward();
    check("forward to /sdcard/big instant from cache", S.cwd === "/sdcard/big" && S.shown.length === 5000);
    list.scrollTop = LAYOUT.rowHeight() * 1000; list.dispatchEvent(new Event("scroll")); await sleep(40);
    selectOnly("file1005.bin");
    go("/sdcard");
    goBack();
    await sleep(60);
    check("back restores scroll position and selection", Math.abs(list.scrollTop - LAYOUT.rowHeight() * 1000) < 2 && FM.picked.has("file1005.bin") && !!rowByName("file1005.bin"), `${list.scrollTop} ${[...FM.picked]}`);
    goUp();
    check("up selects the folder we came from", await until(() => S.cwd === "/sdcard" && FM.picked.has("big")), [...FM.picked]);

    // ---- race: older slow listing must not overwrite newer navigation
    H.latency.list_dir = (a) => (a.path === "/sdcard/Download" ? 400 : 20);
    clearDirCache();
    go("/sdcard/Download");
    await sleep(LISTING_DEBOUNCE_MS + 20); // its request is in flight now
    go("/sdcard/Music");
    await sleep(600);
    check("latest navigation wins over a slower older listing", S.cwd === "/sdcard/Music" && S.entries.length === 0 && FM.status === "ready", `${S.cwd} entries=${S.entries.map((e) => e.name)}`);
    check("slow listing still filled the cache", DIR_CACHE.has("/sdcard/Download"));
    H.latency.list_dir = undefined;

    // ---- debounce: rapid navigation lists only the final folder
    const n1 = callsOf("list_dir").length;
    go("/sdcard"); go("/sdcard/Download"); go("/sdcard"); go("/sdcard/Music"); go("/sdcard");
    await sleep(200);
    const rapid = callsOf("list_dir").slice(n1).map((c) => c.args.path);
    check("rapid navigation is debounced to one listing", rapid.length === 1 && rapid[0] === "/sdcard", rapid.join(","));

    // ---- selection
    await until(() => FM.status === "ready" && S.cwd === "/sdcard");
    list.focus();
    click("a.txt");
    check("click selects one", [...FM.picked].join() === "a.txt" && S.sel === names().indexOf("a.txt"));
    click("c.zip", { ctrlKey: true });
    check("ctrl+click adds", FM.picked.size === 2 && FM.picked.has("c.zip"));
    click("Download", { shiftKey: true });
    check("shift+click selects range from anchor", [...FM.picked].sort().join() === ["B.iso", "Download", "Music", "a.txt", "c.zip"].sort().join(), [...FM.picked]);
    key("a", { ctrlKey: true });
    check("ctrl+A selects all", FM.picked.size === 6);
    key("Escape");
    check("Escape clears selection", FM.picked.size === 0);
    click("big");
    key("ArrowDown"); key("ArrowDown", { shiftKey: true });
    check("arrow + shift+arrow", [...FM.picked].sort().join() === "Download,Music", [...FM.picked]);
    key("End");
    check("End goes to last", [...FM.picked].join() === "c.zip");
    key("m");
    check("type-ahead jumps to Music", [...FM.picked].join() === "Music");
    const menuHas = (label) => rowMenuItems().some((item) => item !== "-" && item.label === label);
    check("Rename is offered for one selection", menuHas("Rename"));
    click("a.txt", { ctrlKey: true });
    check("Rename is not offered for two, Move to Trash is", !menuHas("Rename") && menuHas("Move to Trash"));

    // ---- rubber band on the empty area below the rows
    key("Escape");
    const lbox = list.getBoundingClientRect();
    const yBelow = lbox.top + 6 * LAYOUT.rowHeight() + 20; // in the bottom padding
    list.dispatchEvent(new MouseEvent("mousedown", { bubbles: true, button: 0, clientX: lbox.left + 200, clientY: yBelow }));
    document.dispatchEvent(new MouseEvent("mousemove", { bubbles: true, button: 0, clientX: lbox.left + 220, clientY: lbox.top + LAYOUT.rowHeight() + 5 }));
    document.dispatchEvent(new MouseEvent("mouseup", { bubbles: true, button: 0, clientX: lbox.left + 220, clientY: lbox.top + LAYOUT.rowHeight() + 5 }));
    check("rubber band selects covered rows", [...FM.picked].sort().join() === ["Download", "Music", "a.txt", "B.iso", "c.zip"].sort().join(), [...FM.picked]);

    // ---- sorting
    $('#list-head button[data-sort="size"]').click();
    check("sort by size: biggest first, folders first in A-Z", names().join() === "big,Download,Music,B.iso,c.zip,a.txt", names().join());
    $('#list-head button[data-sort="mtime"]').click();
    check("sort by date: newest first", names().slice(3).join() === "c.zip,B.iso,a.txt", names().join());
    $('#list-head button[data-sort="name"]').click();
    check("sort by name again", names().join() === "big,Download,Music,a.txt,B.iso,c.zip", names().join());

    // ---- rename in place, optimistic
    click("a.txt");
    H.latency.rename = 300;
    key("F2");
    const input = editor();
    check("F2 opens inline editor", !!input && input.value === "a.txt");
    check("editor preselects the stem", input && input.selectionStart === 0 && input.selectionEnd === 1, input && `${input.selectionStart}-${input.selectionEnd}`);
    typeInto(input, "renamed.txt");
    check("rename shows immediately (before adb answers)", names().includes("renamed.txt") && !names().includes("a.txt") && FM.picked.has("renamed.txt"));
    await sleep(450);
    check("rename confirmed by adb", H.fs.has("/sdcard/renamed.txt") && names().includes("renamed.txt"));

    H.fail.rename = "mv: Permission denied";
    click("renamed.txt"); key("F2");
    typeInto(editor(), "x.txt");
    check("failing rename shows new name first", names().includes("x.txt"));
    await sleep(450);
    check("failing rename rolls back", names().includes("renamed.txt") && !names().includes("x.txt"), names().join());
    check("error toast shown", [...document.querySelectorAll(".toast.err")].some((t) => t.textContent.includes("Permission denied")));
    H.fail.rename = undefined; H.latency.rename = undefined;

    // case-only rename passes through to Rust (the temp-name logic lives in files::rename)
    click("renamed.txt"); key("F2");
    typeInto(editor(), "Renamed.txt");
    await sleep(100);
    const lastRename = callsOf("rename").pop();
    check("case-only rename is allowed and sent to Rust", lastRename && lastRename.args.to === "/sdcard/Renamed.txt", JSON.stringify(lastRename && lastRename.args));
    const nr = callsOf("rename").length;
    click("Renamed.txt"); key("F2");
    typeInto(editor(), "b.ISO");
    await sleep(50);
    check("name clash (case-insensitive) refused without adb call", callsOf("rename").length === nr);
    const again = editor();
    check("editor reopens to fix the name", !!again);
    if (again) again.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    await sleep(20);

    // ---- new folder
    list.focus();
    key("N", { ctrlKey: true, shiftKey: true });
    const nf = editor();
    check("ctrl+shift+N shows a new folder row with editor", !!nf && nf.value === "New folder" && names().includes("New folder"));
    typeInto(nf, "Games");
    check("new folder appears under its name at once", names().includes("Games") && !names().includes("New folder"));
    await until(() => H.fs.has("/sdcard/Games"));
    check("make_dir called once with the final name", callsOf("make_dir").length === 1 && callsOf("make_dir")[0].args.path === "/sdcard/Games");
    key("N", { ctrlKey: true, shiftKey: true });
    editor().dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    await sleep(30);
    check("Escape on new folder removes the row, no adb call", !names().includes("New folder") && callsOf("make_dir").length === 1);

    // ---- cut + paste inside one storage = move_paths, optimistic
    await sleep(150);
    click("c.zip");
    key("x", { ctrlKey: true });
    check("cut item shown dimmed", rowByName("c.zip").classList.contains("cut"));
    H.latency.move_paths = 300;
    go("/sdcard/Games");
    await until(() => S.cwd === "/sdcard/Games" && FM.status === "ready");
    key("v", { ctrlKey: true });
    check("pasted item appears immediately", names().includes("c.zip"));
    await sleep(400);
    const mv = callsOf("move_paths").pop();
    check("cut+paste same storage uses move_paths (mv)", mv && mv.args.dest === "/sdcard/Games" && mv.args.sources[0] === "/sdcard/c.zip");
    check("no copy job for a same-storage move", callsOf("enqueue").length === 0);
    check("moved on fake Thor", H.fs.has("/sdcard/Games/c.zip") && !H.fs.has("/sdcard/c.zip"));
    goBack();
    check("source folder cache already updated (no c.zip)", !names().includes("c.zip"), names().join());
    H.latency.move_paths = undefined;

    // ---- Ctrl+Z undoes the last move (movelog.rs: the batch is logged on the Thor)
    check("the move was written to an undo log", Object.values(H.batches).some((b) => b.op === "move" && b.steps.some((st) => st.from === "/sdcard/c.zip")) && mv.args.log,
      JSON.stringify(mv.args));
    await until(() => FM.status === "ready" && S.cwd === "/sdcard");
    key("z", { ctrlKey: true });
    await until(() => H.fs.has("/sdcard/c.zip"));
    await until(() => names().includes("c.zip"));
    check("Ctrl+Z moves it back", H.fs.has("/sdcard/c.zip") && !H.fs.has("/sdcard/Games/c.zip") && names().includes("c.zip"), names().join());
    key("z", { ctrlKey: true });
    await sleep(60);
    check("a second Ctrl+Z has nothing to undo", H.fs.has("/sdcard/c.zip") && callsOf("undo_batch").length === 1);
    // Move it into Games again for the tests below.
    click("c.zip");
    key("x", { ctrlKey: true });
    go("/sdcard/Games");
    await until(() => S.cwd === "/sdcard/Games" && FM.status === "ready");
    key("v", { ctrlKey: true });
    await until(() => H.fs.has("/sdcard/Games/c.zip"));
    goBack();

    // ---- moving onto a taken name keeps both (files::keep_both): "C.ZIP" next to "c.zip" becomes "C (2).ZIP"
    await until(() => FM.status === "ready" && S.cwd === "/sdcard");
    H.fs.set("/sdcard/C.ZIP", { dir: false, size: 5, mtime: Math.floor(Date.now() / 1000) });
    await refreshListing("/sdcard");
    await until(() => names().includes("C.ZIP"));
    click("C.ZIP");
    key("x", { ctrlKey: true });
    go("/sdcard/Games");
    await until(() => S.cwd === "/sdcard/Games" && FM.status === "ready");
    key("v", { ctrlKey: true });
    await until(() => names().includes("C (2).ZIP"));
    check("move onto a taken name (ignoring case) keeps both with a counter",
      names().includes("c.zip") && names().includes("C (2).ZIP") && H.fs.has("/sdcard/Games/C (2).ZIP") && H.fs.has("/sdcard/Games/c.zip") && !H.fs.has("/sdcard/C.ZIP"),
      names().join());
    check("the clashing entry is not shown twice under its old name", names().filter((n) => n.toLowerCase() === "c.zip").length === 1, names().join());
    goBack();

    // ---- cut + paste across storages = queued copy with move_after
    await until(() => FM.status === "ready" && S.cwd === "/sdcard");
    click("B.iso");
    key("x", { ctrlKey: true });
    selectPlace("/storage/1A2B-3C4D");
    await until(() => S.cwd === "/storage/1A2B-3C4D" && FM.status === "ready");
    key("v", { ctrlKey: true });
    await until(() => callsOf("enqueue").length > 0); // paste first checks the amount (pool.js: guardedTransfer)
    const enq = callsOf("enqueue").pop();
    const j = enq && enq.args.jobs[0];
    check("cross-storage cut queues a copy job with move_after", j && j.thor_copy === true && j.move_after === true && j.src === "/sdcard/B.iso" && j.dest === "/storage/1A2B-3C4D", JSON.stringify(j));
    const enqCount = callsOf("enqueue").length;
    click("sdfile"); key("c", { ctrlKey: true }); key("v", { ctrlKey: true });
    await until(() => callsOf("enqueue").length > enqCount);
    const j2 = callsOf("enqueue").pop().args.jobs[0];
    check("copy+paste queues thor_copy without move_after", j2.thor_copy === true && j2.move_after === false && j2.dest === "/storage/1A2B-3C4D", JSON.stringify(j2));
    const n2 = callsOf("list_dir").length;
    H.emit("transfer", { busy: false, text: "Done", detail: "", fraction: 1, dests: ["/storage/1A2B-3C4D"], error: null, cancellable: false, cancelled: false });
    await sleep(150);
    check("finished transfer refreshes the open folder", callsOf("list_dir").length > n2 && S.shown.length > 0);

    // ---- Del moves to the Trash at once (no question); one fails → only that one comes back
    selectPlace("/sdcard");
    await until(() => S.cwd === "/sdcard" && FM.status === "ready");
    click("Music"); click("Renamed.txt", { ctrlKey: true });
    H.fail.deleteOne = "/sdcard/Music";
    H.latency.trash_paths = 300;
    key("Delete");
    await sleep(20);
    check("Del doesn't ask (the Trash can restore)", !S.modalOpen);
    check("trashed rows vanish at once", !names().includes("Music") && !names().includes("Renamed.txt"));
    await sleep(400);
    check("failed move to the Trash is rolled back, the other stays gone", names().includes("Music") && !names().includes("Renamed.txt"), names().join());
    check("Del uses trash_paths, not delete_paths", callsOf("trash_paths").length === 1 && callsOf("delete_paths").length === 0);
    check("the item is in the Trash folder of its storage", H.fs.has("/sdcard/ThorBro/trash/files/Renamed.txt"));
    H.fail.deleteOne = undefined; H.latency.trash_paths = undefined;

    // ---- the Trash dialog: list, restore, delete for good
    check("sidebar has a Trash button", !$("#side-trash").classList.contains("hidden"));
    $("#side-trash").click();
    await until(() => S.modalOpen && document.querySelector(".trash-row"));
    const trashRows = () => [...document.querySelectorAll(".trash-row")];
    check("Trash lists the item with its origin", trashRows().length === 1 && $(".trash-row .nm").textContent === "Renamed.txt" && $(".trash-row .why").textContent === "from /sdcard",
      trashRows().map((r) => r.textContent).join("|"));
    check("Restore and Delete for good need a selection", $("#trash-restore").disabled && $("#trash-delete").disabled && !$("#trash-empty").disabled);
    $(".trash-row input").click();
    $("#trash-restore").click();
    await until(() => !document.querySelector(".trash-row"));
    check("Restore puts it back where it came from", H.fs.has("/sdcard/Renamed.txt") && !H.fs.has("/sdcard/ThorBro/trash/files/Renamed.txt"));
    check("Trash shows empty after restoring the only item", !!document.querySelector(".trash-empty"));
    $("#trash-close").click();
    await until(() => !S.modalOpen);
    await until(() => names().includes("Renamed.txt"));
    check("the restored entry shows in the open folder", names().includes("Renamed.txt"), names().join());
    click("Renamed.txt");
    key("Delete");
    await until(() => !names().includes("Renamed.txt"));
    $("#side-trash").click();
    await until(() => S.modalOpen && document.querySelector(".trash-row"));
    $("#trash-empty").click();
    await until(() => S.modalOpen && $("#modal-box h2").textContent === "Empty the Trash?");
    check("Empty Trash asks first", !!$("#modal-box h2") && H.fs.has("/sdcard/ThorBro/trash/files/Renamed.txt"));
    [...document.querySelectorAll("#modal-box button")].find((b) => b.textContent === "Empty Trash" && b.classList.contains("solid")).click();
    await until(() => !H.fs.has("/sdcard/ThorBro/trash/files/Renamed.txt"));
    await until(() => S.modalOpen && document.querySelector(".trash-empty"));
    check("Empty Trash deletes for good and the Trash is empty", !H.fs.has("/sdcard/ThorBro/trash/files/Renamed.txt") && !!document.querySelector(".trash-empty"));
    $("#trash-close").click();
    await until(() => !S.modalOpen);

    // ---- search box (search.js): filters the open folder, Escape clears, Sub folders + Enter searches below
    await until(() => FM.status === "ready" && S.cwd === "/sdcard");
    key("f", { ctrlKey: true });
    check("Ctrl+F focuses the search box", document.activeElement === $("#file-search"));
    $("#file-search").value = "DOWN";
    $("#file-search").dispatchEvent(new Event("input"));
    check("typing filters the folder, ignoring case", names().join() === "Download", names().join());
    $("#file-search").value = "nothing-like-this";
    $("#file-search").dispatchEvent(new Event("input"));
    check("no match says so", !names().length && $("#list-msg").textContent.includes("matches"), $("#list-msg").textContent);
    $("#file-search").dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    check("Escape clears the filter", $("#file-search").value === "" && names().includes("Download"), names().join());
    $("#search-deep").checked = true;
    $("#file-search").value = "inner";
    $("#file-search").dispatchEvent(new Event("input"));
    $("#file-search").dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
    await until(() => S.modalOpen && document.querySelector(".search-hit"));
    check("Sub folders: Enter lists hits below the folder", [...document.querySelectorAll(".search-hit .nm")].map((n) => n.textContent).join() === "inner.txt" && callsOf("search_files").pop()?.args.root === "/sdcard");
    document.querySelector(".search-hit").click();
    await until(() => S.cwd === "/sdcard/Download" && FM.status === "ready" && FM.picked.has("inner.txt"));
    check("picking a hit opens its folder with it selected, and the filter is cleared", S.cwd === "/sdcard/Download" && FM.picked.has("inner.txt") && $("#file-search").value === "");
    $("#search-deep").checked = false;
    goBack();
    await until(() => FM.status === "ready" && S.cwd === "/sdcard");

    // ---- create game folders (esde.js): no ES-DE on the Thor → ROMs/<system> with systeminfo.txt
    H.knownSystems = [{ id: "snes", full: "Super Nintendo" }, { id: "gba", full: "Nintendo Game Boy Advance" }, { id: "psx", full: "Sony PlayStation" }];
    check("the no-games-folder hint offers to create game folders", !$("#no-lib").classList.contains("hidden") && !!$("#btn-create-folders"));
    $("#btn-create-folders").click();
    await until(() => S.modalOpen && document.querySelector(".create-sys"));
    const sysChecks = () => [...document.querySelectorAll(".create-sys input")];
    check("common systems start ticked, others not", sysChecks().map((c) => c.checked).join() === "true,true,false", sysChecks().map((c) => c.checked).join());
    check("the preview names the folders and the target", $(".create-preview").textContent === "Creates 2 folders in /sdcard/ROMs: snes, gba", $(".create-preview").textContent);
    sysChecks()[2].click();
    check("ticking one more updates the preview", $(".create-preview").textContent.includes("snes, gba, psx"));
    $("#create-ok").click();
    await until(() => !S.modalOpen && H.fs.has("/sdcard/ROMs/psx/systeminfo.txt"));
    check("Create makes the folders with their systeminfo.txt", ["snes", "gba", "psx"].every((id) => H.fs.has(`/sdcard/ROMs/${id}/systeminfo.txt`)));
    await until(() => (H.addedLibraries || []).includes("/sdcard/ROMs"));
    check("the new ROMs folder becomes the games folder", (H.addedLibraries || []).includes("/sdcard/ROMs"));
    await until(() => S.cwd === "/sdcard/ROMs");
    check("Files opens the new games folder", S.cwd === "/sdcard/ROMs", S.cwd);
    for (const p of [...H.fs.keys()]) if (p.startsWith("/sdcard/ROMs")) H.fs.delete(p);
    H.knownSystems = null;
    document.querySelectorAll(".toast").forEach((t) => t.remove()); // they would cover rows the drag tests below aim at
    go("/sdcard");
    refreshListing("/sdcard");
    await until(() => FM.status === "ready" && S.cwd === "/sdcard" && !names().includes("ROMs"));

    // ---- Wi-Fi (wifi.js): switch while on USB, pair with code, forget
    $("#btn-wifi").click();
    await until(() => S.modalOpen && !!$("#wifi-switch"));
    check("Wi-Fi: dialog says USB only and offers Switch (Thor on USB)", $(".wifi-now").textContent.includes("only uses USB") && !$("#wifi-switch").disabled && $("#wifi-forget").classList.contains("hidden"));
    $("#wifi-pair-addr").value = "192.168.1.5:37123"; $("#wifi-code").value = "12"; $("#wifi-connect-addr").value = "192.168.1.5:41234";
    $("#wifi-pair").click();
    await until(() => $(".wifi-status").textContent.includes("6 digits"));
    check("Wi-Fi: a wrong code is shown in the dialog, which stays open", S.modalOpen && $(".wifi-status").textContent.includes("6 digits"));
    $("#wifi-code").value = "123456";
    $("#wifi-pair").click();
    await until(() => !S.modalOpen);
    check("Wi-Fi: pairing sends both addresses and the code", H.wifiPaired.pairAddress === "192.168.1.5:37123" && H.wifiPaired.connectAddress === "192.168.1.5:41234" && H.wifiAddress === "192.168.1.5:41234");
    $("#btn-wifi").click();
    await until(() => S.modalOpen && !!$("#wifi-forget"));
    check("Wi-Fi: the remembered address is shown with Forget", $(".wifi-now").textContent.includes("192.168.1.5:41234") && !$("#wifi-forget").classList.contains("hidden"));
    $("#wifi-forget").click();
    await until(() => !S.modalOpen);
    check("Wi-Fi: Forget clears the address", !H.wifiAddress);
    document.querySelectorAll(".toast").forEach((t) => t.remove());

    // ---- Library cleanup (cleanup.js): preview, tick, Move to Trash
    {
      const savedLibs = S.libs;
      S.libs = [{ path: "/sdcard/ROMs", label: "ROMs", systems: {}, total: 0, custom: false }];
      H.cleanup = {
        root: "/sdcard/ROMs", files: 5, bytes: 3000, hash_skipped: 0,
        systems: [{ folder: "psp", files: 3, bytes: 2500 }, { folder: "nes", files: 2, bytes: 500 }],
        duplicates: [{ kind: "identical", files: [{ path: "/sdcard/ROMs/psp/A.iso", size: 1000 }, { path: "/sdcard/ROMs/psp/A (2).iso", size: 1000 }] }],
        broken: [{ path: "/sdcard/ROMs/nes/b.zip", size: 10, reason: "zip is cut off" }],
        junk: [{ path: "/sdcard/ROMs/nes/readme.txt", size: 5 }],
      };
      H.calls.length = 0;
      openCleanup();
      await until(() => S.modalOpen && document.querySelectorAll(".cleanup-row").length === 4);
      check("cleanup: scans the games folder and lists sizes, duplicates, broken archives and junk",
        H.cleanupRoot === "/sdcard/ROMs" && document.querySelectorAll(".cleanup-size-row").length === 2 && document.querySelectorAll(".cleanup-group").length === 1);
      check("cleanup: nothing is ticked and 'Move to Trash' is disabled", $("#cleanup-trash").disabled && !document.querySelector("input.cleanup-pick:checked"));
      document.querySelector(".cleanup-group .flat").click(); // tick all but the first
      document.querySelectorAll("input.cleanup-pick")[3].click(); // the junk file
      check("cleanup: 'Tick all but the first' keeps one file of a group", [...document.querySelectorAll("input.cleanup-pick")].filter((i) => i.checked).map((i) => i.dataset.path).join() === "/sdcard/ROMs/psp/A (2).iso,/sdcard/ROMs/nes/readme.txt");
      $("#cleanup-trash").click();
      await until(() => callsOf("trash_paths").length === 1);
      check("cleanup: only the ticked files go to the Trash (not deleted)", callsOf("trash_paths")[0].args.paths.join() === "/sdcard/ROMs/psp/A (2).iso,/sdcard/ROMs/nes/readme.txt");
      await until(() => callsOf("cleanup_scan").length === 2);
      $("#cleanup-close").click();
      await until(() => !S.modalOpen);
      S.libs = savedLibs;
      H.cleanup = null;
      document.querySelectorAll(".toast").forEach((t) => t.remove());
    }

    // ---- Compare PC and Thor (compare.js): per console lists, copy the missing ones either way
    {
      const savedLibs = S.libs;
      S.libs = [{ path: "/sdcard/ROMs", label: "ROMs", systems: {}, total: 0, custom: false }];
      const g = (console, name, size, root) => ({ console, name, path: `${root}/${console}/${name}`, size });
      H.compare = {
        consoles: [{ console: "psp", only_pc: [g("psp", "B.iso", 50, "/pc")], only_thor: [g("psp", "E.iso", 70, "/sdcard/ROMs")], both: 3, differ: [{ pc: g("psp", "C.iso", 1, "/pc"), thor: g("psp", "C.iso", 2, "/sdcard/ROMs") }] }],
        bytes_to_thor: 50, bytes_to_pc: 70, folders_unsized: 0, thor_free: 1000000,
      };
      openCompare();
      await until(() => S.modalOpen && $("#cmp-run"));
      $("#cmp-pc").value = "/pc";
      $("#cmp-run").click();
      await until(() => document.querySelectorAll(".cmp-console").length === 1);
      check("compare: sends both folders and shows the counts per console",
        H.compared.pcRoot === "/pc" && H.compared.thorRoot === "/sdcard/ROMs" && /1 only on the PC · 1 only on the Thor · 3 on both · 1 differ/.test($(".cmp-console summary").textContent));
      check("compare: the copy buttons name how many games and how many bytes", /Copy 1 game to the Thor/.test($("#cmp-to-thor").textContent) && /Copy 1 game to the PC/.test($("#cmp-to-pc").textContent));
      H.calls.length = 0;
      $("#cmp-to-thor").click();
      await until(() => callsOf("enqueue").length === 1);
      const j = callsOf("enqueue")[0].args.jobs;
      check("compare: only the PC-only game is queued, into the matching console folder on the Thor", j.length === 1 && j[0].src === "/pc/psp/B.iso" && j[0].dest === "/sdcard/ROMs/psp" && !j[0].pull);
      await until(() => !S.modalOpen);
      S.libs = savedLibs; H.compare = null;
      document.querySelectorAll(".toast").forEach((t) => t.remove());
    }

    // ---- Screenshots and recordings (shots.js): gallery, take, copy to PC, trash only after a clean copy
    {
      H.shots = [
        { path: "/sdcard/Pictures/Screenshots/a.png", name: "a.png", size: 1000, mtime: 200, video: false },
        { path: "/sdcard/Movies/rec.mp4", name: "rec.mp4", size: 5000, mtime: 100, video: true },
      ];
      H.shotDisplays = ["111", "222"];
      openShots();
      await until(() => S.modalOpen && document.querySelectorAll(".shot").length === 2);
      check("screenshots: lists pictures and recordings, one 'Take screenshot' button per screen", document.querySelectorAll(".shots-take").length === 2 && /video/.test(document.querySelectorAll(".shot-img")[1].textContent));
      document.querySelectorAll(".shots-take")[1].click();
      await until(() => H.shotTaken === "222");
      check("screenshots: 'Take screenshot' of screen 2 sends that screen id", H.shotTaken === "222");
      check("screenshots: Copy to PC is disabled until something is ticked", $("#shots-copy").disabled);
      document.querySelector(".shot input").click();
      check("screenshots: ticking enables Copy to PC", !$("#shots-copy").disabled);
      $("#shots-trash").click();
      const dlgOpen = T.dialog.open;
      T.dialog.open = async () => "/pc/shots";
      H.calls.length = 0;
      $("#shots-copy").click();
      await until(() => callsOf("enqueue").length === 1);
      T.dialog.open = dlgOpen;
      check("screenshots: the ticked picture is copied to the chosen PC folder", callsOf("enqueue")[0].args.jobs.length === 1 && callsOf("enqueue")[0].args.jobs[0].src === "/sdcard/Pictures/Screenshots/a.png" && callsOf("enqueue")[0].args.jobs[0].pull);
      check("screenshots: nothing is trashed before the copy finished", callsOf("trash_paths").length === 0);
      H.emit("transfer", { busy: false, text: "Done", detail: "", fraction: 1, dests: [], error: null, cancellable: false, cancelled: false, index: 1, count: 1 });
      await until(() => callsOf("trash_paths").length === 1);
      check("screenshots: after a clean copy they go to the Trash (not deleted)", callsOf("trash_paths")[0].args.paths.join() === "/sdcard/Pictures/Screenshots/a.png");
      document.querySelectorAll(".toast").forEach((t) => t.remove());
    }

    // ---- Device picker (device.js, issue #99): two adb devices, choice is sent and shown
    {
      const saved = { ...H.device };
      H.device.devices = [
        { serial: "R5CT1", state: "device", model: "AYN Thor", wireless: false, active: true },
        { serial: "PHONE2", state: "device", model: "Pixel 7", wireless: true, active: false },
      ];
      await pollDevice(true);
      check("device picker: the pill says how many devices there are", /2 devices/.test($("#device-text").textContent));
      $("#device").click();
      await until(() => S.modalOpen && document.querySelectorAll(".device-option").length === 2);
      check("device picker: lists model, connection and serial and marks the one in use",
        /AYN Thor · USB · R5CT1 · in use/.test(document.querySelectorAll(".device-option")[0].textContent) && /Pixel 7 · Wi-Fi · PHONE2/.test(document.querySelectorAll(".device-option")[1].textContent));
      document.querySelectorAll(".device-option")[1].click();
      await until(() => H.chosenSerial === "PHONE2" && !S.modalOpen);
      check("device picker: the choice is sent to Rust", H.chosenSerial === "PHONE2");
      H.device = saved;
      await pollDevice(true);
      check("device picker: back to one device the pill is plain again", !/devices/.test($("#device-text").textContent));
    }

    // ---- Send over Wi-Fi (lansend.js): find the Thor, check the code, send, "kept both"
    {
      H.lanFound = [{ name: "ThorBro-Thor", addr: "192.168.1.20:41234", api: 2 }];
      LAN.addr = ""; LAN.code = ""; LAN.paths = [];
      openLanSend();
      await until(() => S.modalOpen && $("#lan-find"));
      check("Wi-Fi send: Send is disabled without address, code and files", $("#lan-send").disabled);
      $("#lan-find").click();
      await until(() => $("#lan-addr").value === "192.168.1.20:41234");
      check("Wi-Fi send: a single Thor found on the network fills in the address", true);
      const dlgOpen = T.dialog.open;
      T.dialog.open = async () => ["/pc/a.nsp"];
      $("#lan-add-files").click();
      await until(() => document.querySelectorAll(".lan-file").length === 1);
      T.dialog.open = dlgOpen;
      $("#lan-code").value = "000000"; $("#lan-code").dispatchEvent(new Event("input"));
      $("#lan-send").click();
      await until(() => /Wrong code/.test(document.body.textContent));
      check("Wi-Fi send: a wrong code is explained and nothing is sent", !H.lanSent);
      $("#lan-code").value = "123456"; $("#lan-code").dispatchEvent(new Event("input"));
      $("#lan-dir").value = "switch/update";
      $("#lan-send").click();
      await until(() => H.lanSent && /Sent 1 file/.test(document.body.textContent));
      check("Wi-Fi send: sends the picked paths with address, code and folder", H.lanSent.addr === "192.168.1.20:41234" && H.lanSent.code === "123456" && H.lanSent.paths.join() === "/pc/a.nsp" && H.lanSent.dir === "switch/update");
      check("Wi-Fi send: says when the Thor kept both files", /a\.nsp → a \(2\)\.nsp/.test(document.body.textContent));
      $("#lan-close").click();
      await until(() => !S.modalOpen);
      document.querySelectorAll(".toast").forEach((t) => t.remove());
    }

    // ---- Backup setup (setup-backup.js): ticked folders only, preview before restore, restore only ticked
    {
      H.setupCands = [
        { id: "esde-gamelists@sdcard", label: "ES-DE gamelists and favorites (Internal storage)", path: "/sdcard/ES-DE/gamelists", default_on: true, size: 2048, checked: false },
        { id: "emu-eden", label: "Eden settings", path: "/sdcard/Android/data/x/files/config", default_on: false, size: 100, checked: true },
      ];
      H.setupBackups = [{ path: "/x/b.zip", name: "ThorBro-setup-test.zip", size: 10, modified: 1 }];
      H.setupPreview = [
        { id: "esde-gamelists@sdcard", label: "ES-DE gamelists", path: "/sdcard/ES-DE/gamelists", files: 5, new: 1, changed: 2, same: 2, changed_examples: ["snes/gamelist.xml"], missing_root: false },
        { id: "emu-eden", label: "Eden settings", path: "/x", files: 1, new: 0, changed: 0, same: 1, changed_examples: [], missing_root: true },
      ];
      openSetupBackup();
      await until(() => document.querySelectorAll(".setupbk-pick").length === 2 && document.querySelectorAll(".setupbk-file").length === 1);
      check("backup setup: ES-DE is ticked by default, emulator settings are not",
        [...document.querySelectorAll(".setupbk-pick")].map((i) => i.checked).join() === "true,false");
      document.querySelector(".setupbk-actions button").click();
      await until(() => !!H.setupMade);
      check("backup setup: only the ticked folders are backed up", H.setupMade.join() === "esde-gamelists@sdcard");
      document.querySelector(".setupbk-file button").click();
      await until(() => document.querySelectorAll(".setupbk-rpick").length === 2);
      check("backup setup: the preview shows new / overwritten / same per folder and skips a missing storage",
        document.querySelector(".setupbk-preview").textContent.includes("1 new · 2 overwritten · 2 same") && document.querySelectorAll(".setupbk-rpick")[1].disabled && !document.querySelectorAll(".setupbk-rpick")[1].checked);
      check("backup setup: nothing is restored before the button is pressed", !H.setupRestored);
      document.querySelector(".setupbk-preview .danger").click();
      await until(() => !!H.setupRestored);
      check("backup setup: restore sends the archive and only the ticked folders", H.setupRestored.archive === "/x/b.zip" && H.setupRestored.ids.join() === "esde-gamelists@sdcard");
      $("#setupbk-close").click();
      await until(() => !S.modalOpen);
      document.querySelectorAll(".toast").forEach((t) => t.remove());
    }

    // ---- Copy ES-DE media (media.js): size estimate first, big types opt-in, only ticked types are sent
    {
      H.mediaPlan = { games: 12, systems: 2, types: [
        { id: "covers", label: "Box covers", files: 10, bytes: 2000000, up_to_date: 4 },
        { id: "videos", label: "Videos", files: 5, bytes: 90000000, up_to_date: 0 },
        { id: "marquees", label: "Marquees / logos", files: 0, bytes: 0, up_to_date: 6 },
      ] };
      H.mediaStart = null;
      openMediaSync();
      await until(() => document.querySelectorAll(".media-pick").length === 3);
      const picks = () => [...document.querySelectorAll(".media-pick")];
      check("media: the PC folder is filled in and compared, nothing is copied yet", $("#media-pc").value.endsWith("downloaded_media") && H.mediaPlanArgs.thorRoot === "/sdcard/ES-DE/downloaded_media" && !H.mediaStart);
      check("media: covers are ticked, videos (big) are opt-in, a type with nothing to copy is disabled",
        picks().map((i) => `${i.dataset.id}:${i.checked}:${i.disabled}`).join() === "covers:true:false,videos:false:false,marquees:false:true", picks().map((i) => `${i.dataset.id}:${i.checked}:${i.disabled}`).join());
      check("media: the footer shows the size of what is ticked", $(".media-sel").textContent.includes("1.9"), $(".media-sel").textContent);
      picks()[1].click();
      check("media: ticking videos adds their size", $(".media-sel").textContent.includes("MB") && !$(".media-sel").textContent.includes("1.9 MB"), $(".media-sel").textContent);
      $("#media-go").click();
      await until(() => !!H.mediaStart);
      check("media: only the ticked types are sent", H.mediaStart.types.join() === "covers,videos" && H.mediaStart.pcRoot.endsWith("downloaded_media"), JSON.stringify(H.mediaStart));
      await until(() => !S.modalOpen);
      document.querySelectorAll(".toast").forEach((t) => t.remove());
    }

    // ---- Languages (i18n.js): English is untouched, German translates in place, user data is skipped
    {
      const before = $("#page-start").textContent;
      check("i18n: the default language is English (no translation applied)", I18N.lang === "en" && translateText("Cancel") === "Abbrechen" && t("Cancel") === "Cancel");
      I18N.lang = "de";
      const probe = el(`<div><button>Cancel</button> <span class="n">12 games</span> <span data-no-i18n>Cancel</span> <input placeholder="Filter lines"> <button title="Refresh (F5)">x</button></div>`);
      document.body.append(probe);
      translateTree(probe);
      const spans = probe.querySelectorAll("span");
      check("i18n: German translates texts, numbers (patterns) and placeholders, and skips user data",
        probe.querySelector("button").textContent === "Abbrechen" && spans[0].textContent === "12 Spiele" && spans[1].textContent === "Cancel" &&
        probe.querySelector("input").placeholder === "Zeilen filtern" && probe.querySelectorAll("button")[1].title === "Aktualisieren (F5)", probe.innerHTML);
      check("i18n: messages with names and numbers are translated, names stay",
        t("3 items moved to the Trash") === "3 Elemente in den Papierkorb verschoben" && t("a.sfc moved to the Trash") === "a.sfc in den Papierkorb verschoben" &&
        t("Couldn't rename Zelda: Permission denied") === "Zelda konnte nicht umbenannt werden: Permission denied" && t("Moved 2 files (Ctrl+Z puts them back)") === "2 Dateien verschoben (Strg+Z holt sie zurück)",
        t("3 items moved to the Trash") + " | " + t("Moved 2 files (Ctrl+Z puts them back)"));
      check("i18n: t() gives German in German mode and the English text when there is none", t("Cancel") === "Abbrechen" && t("Some unknown text") === "Some unknown text");
      probe.remove();
      I18N.lang = "en";
      check("i18n: the page itself was not changed by the check", $("#page-start").textContent === before);
    }

    // ---- First-run setup card (setup-card.js): hidden when all is well, helps when adb or the Thor is missing
    {
      const card = $("#setup-card");
      const savedDevice = { connected: S.connected, state: S.deviceState };
      await refreshSetup();
      check("setup: nothing to show while a Thor is connected and the tools are there", card.classList.contains("hidden"));
      H.setupCheck = { os: "linux", adb: { found: false, version: "", path: "adb", downloaded: false }, scrcpy: { found: true, version: "scrcpy 3.1", path: "/x", downloaded: false }, usb_problems: [], tools_dir: "/x" };
      S.connected = false; S.deviceState = "no_adb";
      await refreshSetup();
      check("setup: missing adb offers the download and explains where it goes", !card.classList.contains("hidden") && card.textContent.includes("Download adb") && card.textContent.includes("platform-tools"), card.textContent);
      card.querySelector(".setup-row button").click();
      await until(() => H.setupDownloaded === "adb");
      check("setup: the download is only started by the button", H.setupDownloaded === "adb");
      await until(() => !SETUP.busy); // the flow also looks for the Thor again (poll + check), which resets S.connected
      await sleep(400);
      H.setupCheck.adb.found = true;
      S.connected = false; S.deviceState = "unauthorized";
      await refreshSetup();
      check("setup: 'unauthorized' highlights the confirm step instead of a raw adb error",
        card.textContent.includes("waiting for your OK") && card.querySelectorAll(".setup-steps li.now").length === 1 && card.querySelector(".setup-steps li.now").textContent.includes("Always allow"), card.textContent);
      S.deviceState = "no_device";
      H.setupCheck.os = "windows"; H.setupCheck.usb_problems = ["Android Device"];
      await refreshSetup();
      check("setup: Windows names a USB device with a driver problem and points to the Google USB Driver", card.textContent.includes("Android Device") && card.textContent.includes("Google USB Driver"), card.textContent);
      H.setupCheck = null; H.setupDownloaded = null;
      S.connected = savedDevice.connected; S.deviceState = savedDevice.state;
      await refreshSetup();
      check("setup: the card goes away again when everything is fine", card.classList.contains("hidden"));
    }

    // ---- Copy debug info (debuginfo.js): the report is copied, or shown in a dialog if the clipboard is blocked
    rememberError("fake failure for the report");
    $("#btn-debug").click();
    await until(() => !!H.debugArgs && (S.modalOpen || [...document.querySelectorAll(".toast")].some((t) => t.textContent.includes("Debug info copied"))));
    check("Debug info: recent errors go to Rust and the text is copied or shown", H.debugArgs.errors.some((e) => e.includes("fake failure")));
    if (S.modalOpen) { key("Escape"); await until(() => !S.modalOpen); }
    document.querySelectorAll(".toast").forEach((t) => t.remove());

    // ---- update hint (update.js): only a line with links, nothing is installed
    H.updates = {
      pc: { current: "0.3.3", latest: "0.3.4", url: "https://github.com/catzeyea/ThorBro/releases/tag/v0.3.4", asset: "ThorBro_0.3.4_amd64.AppImage" },
      thor_app: { current: "0.2.0", latest: "0.2.1", url: "https://github.com/catzeyea/ThorBroAndroid/releases/tag/v0.2.1", asset: "thorbro-android-0.2.1.apk" },
    };
    Object.assign(UPDATES, { checkedPc: false, checkedThor: false });
    await checkUpdates();
    const hintRows = [...document.querySelectorAll("#update-hint .update-row")];
    check("update hint: ThorBro and the Thor app, each with what you have and a release link",
      !$("#update-hint").classList.contains("hidden") && hintRows.length === 2 &&
      hintRows[0].textContent.includes("ThorBro 0.3.4 is out") && hintRows[0].textContent.includes("you have 0.3.3") && hintRows[0].textContent.includes("after closing ThorBro") &&
      hintRows[1].textContent.includes("The Thor app 0.2.1 is out"), $("#update-hint").textContent);
    hintRows[0].querySelector("button").click();
    await until(() => !!H.openedRelease);
    check("update hint: the button opens the release page", H.openedRelease === H.updates.pc.url);
    const updateCalls = callsOf("check_updates").length;
    await checkUpdates();
    check("update hint: checked only once per launch", callsOf("check_updates").length === updateCalls);
    $("#btn-check-updates").click();
    await until(() => $("#update-status").textContent.startsWith("New:"));
    check("settings: Check for updates asks again and reports what is new", callsOf("check_updates").length === updateCalls + 1 && $("#update-status").textContent.includes("ThorBro 0.3.4"), $("#update-status").textContent);
    H.updates = null;
    Object.assign(UPDATES, { pc: null, thorApp: null });
    renderUpdateHint();

    // ---- Thor log (thorlog.js): live logcat lines, level and app filters, save to PC, the app's own logs
    H.log.lines = ["12-06 01:00:00.000  100  100 I Tag: hello", "12-06 01:00:01.000  100  100 E Tag: broken thing"];
    check("the log has its own tab, no sidebar button", !!document.querySelector('.tab[data-tab="log"]') && !$("#side-log"));
    document.querySelector('.tab[data-tab="log"]').click();
    await until(() => S.tab === "log" && document.querySelectorAll(".log-view span").length === 2);
    check("the log shows logcat's lines, errors marked", document.querySelectorAll(".log-view span").length === 2 && !!document.querySelector(".log-view .log-E"),
      $(".log-view")?.textContent);
    check("logcat starts at Info and up for all apps", H.log.started[0]?.level === "I" && !H.log.started[0]?.package, JSON.stringify(H.log.started));
    H.log.lines.push("12-06 01:00:02.000  100  100 W Tag: later");
    await until(() => document.querySelectorAll(".log-view span").length === 3);
    check("new lines arrive while it runs", document.querySelectorAll(".log-view span").length === 3);
    $("#log-filter").value = "broken";
    $("#log-filter").dispatchEvent(new Event("input"));
    check("the text filter keeps matching lines only", document.querySelectorAll(".log-view span").length === 1);
    $("#log-level").value = "E";
    $("#log-level").dispatchEvent(new Event("change"));
    await until(() => H.log.started.length === 2);
    check("changing the level restarts logcat with it", H.log.started[1]?.level === "E");
    H.log.notRunning = ["dev.catzeyea.thorbro"];
    $("#log-app").value = "dev.catzeyea.thorbro";
    $("#log-app").dispatchEvent(new Event("change"));
    await until(() => $(".log-status").textContent.includes("isn't running"));
    check("an app that doesn't run says so", $(".log-status").textContent.includes("isn't running"), $(".log-status").textContent);
    H.savePath = "/home/me/thor-log.txt";
    $("#log-save").click();
    await until(() => H.log.saved);
    check("Save log to PC writes to the chosen file", H.log.saved === "/home/me/thor-log.txt");
    $("#log-filter").value = "";
    $("#log-view").value = "app";
    $("#log-view").dispatchEvent(new Event("change"));
    await until(() => $(".log-view").textContent.includes("moves-2026"));
    check("the ThorBro app's own logs can be read", $(".log-view").textContent.includes("moves-2026") && $("#log-level").classList.contains("hidden"));
    $("#log-view").value = "system";
    $("#log-view").dispatchEvent(new Event("change"));
    await until(() => H.log.running);
    showTab("files");
    await until(() => !H.log.running);
    check("leaving the Log tab stops logcat", !H.log.running && S.tab === "files");
    document.querySelectorAll(".toast").forEach((t) => t.remove());

    // ---- grid view (files.js: setView): tiles side by side, thumbnails for pictures, arrows move by tile and line
    H.fs.set("/sdcard/Shot.png", { dir: false, size: 4242, mtime: 1700000000 });
    refreshListing("/sdcard");
    await until(() => FM.status === "ready" && names().includes("Shot.png"));
    check("view toggle starts as list", FM.view === "list" && $("#view-toggle").textContent === "Grid");
    $("#view-toggle").click();
    await until(() => rowByName("Shot.png") && !$("img.thumb", rowByName("Shot.png")).hidden);
    const tiles = rowEls().map((r) => r.getBoundingClientRect());
    check("grid: several tiles on one line", FM.view === "grid" && $("#filelist").classList.contains("grid") && tiles.filter((b) => Math.abs(b.top - tiles[0].top) < 1).length > 1,
      tiles.slice(0, 4).map((b) => `${Math.round(b.left)},${Math.round(b.top)}`).join(" "));
    check("grid: a picture shows its thumbnail", !$("img.thumb", rowByName("Shot.png")).hidden && callsOf("thumbnails").some((c) => c.args.pictures.some((p) => p.path === "/sdcard/Shot.png")));
    check("grid: other files get no thumbnail request", !callsOf("thumbnails").some((c) => c.args.pictures.some((p) => !/\.png$/.test(p.path))));
    $("#filelist").focus();
    selectOnly(S.shown[0].name);
    key("ArrowRight");
    check("grid: Right moves to the next tile", FM.focus === S.shown[1].name, FM.focus);
    const cols = layout().cols;
    key("ArrowDown");
    check("grid: Down moves a whole line", FM.focus === S.shown[Math.min(S.shown.length - 1, 1 + cols)].name, `${FM.focus} cols=${cols}`);
    $("#view-toggle").click();
    check("back to the list: one row per line", FM.view === "list" && !$("#filelist").classList.contains("grid") && $("#view-toggle").textContent === "Grid");
    H.fs.delete("/sdcard/Shot.png");
    refreshListing("/sdcard");
    await until(() => FM.status === "ready" && !names().includes("Shot.png"));
    clearSelection();

    // ---- folder scan (scan.rs): info once, preview, Switch question, one Move, Ctrl+Z undoes the whole scan
    for (const n of ["Game.gba", "Mario.nsp", "Other.iso"]) H.fs.set(`/sdcard/Download/${n}`, { dir: false, size: 1000, mtime: 1700000000 });
    const scanItem = (name, group, extra = {}) => ({ name, path: `/sdcard/Download/${name}`, dir: false, size: 1000, group, target: null, reason: "why", on: false, ask_key: null, ask_name: null, ...extra });
    H.scanResult = (folder) => ({
      folder, library: "/sdcard/ROMs", switch_dir: "/sdcard/ROMs/switch",
      items: [
        scanItem("Game.gba", "games", { target: "/sdcard/ROMs/gba", on: true, reason: "Extension .gba" }),
        scanItem("inner.txt", "review", { reason: "Not a game file" }),
        scanItem("Mario.nsp", "ask", { ask_key: "mario", ask_name: "Mario" }),
        scanItem("Other.iso", "games", { target: "/sdcard/ROMs/psp", reason: "Unsure: .iso also fits ps2" }),
      ],
    });
    try { localStorage.removeItem("scanInfoSeen"); localStorage.removeItem("scanFolder"); } catch (_) { /* fine */ }
    check("sidebar has a Scan Download button", !$("#side-scan").classList.contains("hidden") && $("#side-scan").textContent.trim() === "Scan Download", $("#side-scan").textContent);
    $("#side-scan").click();
    await until(() => S.modalOpen && $("#modal-box h2")?.textContent === "Scan a folder for games");
    check("the first scan explains what it does", $("#modal-box h2")?.textContent === "Scan a folder for games" && callsOf("scan_folder").length === 0);
    [...document.querySelectorAll("#modal-box button")].find((b) => b.textContent === "Scan").click();
    await until(() => S.modalOpen && document.querySelector(".scan-row"));
    const scanRow = (n) => [...document.querySelectorAll(".scan-row")].find((r) => $(".nm", r).textContent === n);
    check("scan preview lists every file", ["Game.gba", "inner.txt", "Mario.nsp", "Other.iso"].every((n) => scanRow(n)), [...document.querySelectorAll(".scan-row .nm")].map((r) => r.textContent).join());
    check("sure guesses start on, unsure ones off, unclear ones can't move",
      $("input", scanRow("Game.gba")).checked && !$("input", scanRow("Other.iso")).checked && $("input", scanRow("inner.txt")).disabled);
    check("Move counts the switched-on files", $("#scan-move").textContent === "Move 1 file", $("#scan-move").textContent);
    const ask = $(".scan-ask select");
    ask.value = "game"; ask.dispatchEvent(new Event("change"));
    check("answering the Switch question switches its files on", $("input", scanRow("Mario.nsp")).checked && $("#scan-move").textContent === "Move 2 files", $("#scan-move").textContent);
    $("#scan-move").click();
    await until(() => H.fs.has("/sdcard/ROMs/switch/Mario.nsp"));
    check("Move puts the files into their folders", H.fs.has("/sdcard/ROMs/gba/Game.gba") && H.fs.has("/sdcard/ROMs/switch/Mario.nsp") && H.fs.has("/sdcard/Download/Other.iso"));
    check("the whole scan is one undo log", callsOf("scan_move").length === 1 && callsOf("scan_move")[0].args.moves.length === 2);
    await until(() => !S.modalOpen);
    key("z", { ctrlKey: true });
    await until(() => H.fs.has("/sdcard/Download/Mario.nsp") && H.fs.has("/sdcard/Download/Game.gba"));
    check("Ctrl+Z puts the whole scan back", H.fs.has("/sdcard/Download/Mario.nsp") && H.fs.has("/sdcard/Download/Game.gba") && !H.fs.has("/sdcard/ROMs/gba/Game.gba"));
    $("#side-scan").click();
    await until(() => S.modalOpen && document.querySelector(".scan-row"));
    check("the info is shown only once", !!document.querySelector(".scan-row"));
    $("#scan-cancel").click();
    await until(() => !S.modalOpen);
    for (const p of [...H.fs.keys()]) if (p.startsWith("/sdcard/ROMs") || ["Game.gba", "Mario.nsp", "Other.iso"].some((n) => p === `/sdcard/Download/${n}`)) H.fs.delete(p);
    H.scanResult = null;
    refreshListing("/sdcard");
    await until(() => FM.status === "ready" && !names().includes("ROMs"));

    // ---- default scan folder per storage (scan.js, issue #123)
    {
      showTab("files");
      go("/sdcard"); await until(() => FM.status === "ready");
      H.fs.set("/sdcard/Games", { dir: true, size: 0, mtime: 1 });
      refreshListing("/sdcard"); await until(() => names().includes("Games"));
      rowByName("Games").dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true, button: 2, clientX: 100, clientY: 100 }));
      const ctxItems = () => [...document.querySelectorAll(".ctx .ctx-item")];
      check("scan default: a folder's menu offers 'Set as default scan folder'", ctxItems().some((b) => b.textContent.startsWith("Set as default scan folder")));
      ctxItems().find((b) => b.textContent.startsWith("Set as default scan folder")).click();
      await until(() => SCAN.folders["/sdcard"] === "/sdcard/Games");
      check("scan default: stored per storage and the sidebar button follows", callsOf("set_default_scan").pop().args.storage === "/sdcard" && $("#side-scan .side-name").textContent === "Scan Games", $("#side-scan .side-name").textContent);
      H.fs.delete("/sdcard/Games");
      H.calls.length = 0;
      const folder = await invoke("resolve_scan_folder", { storage: "/sdcard" });
      check("scan default: a vanished default falls back to Download", folder === "/sdcard/Download", folder);
      delete H.scanDefaults["/sdcard"]; SCAN.folders = {}; renderScanButton();
      refreshListing("/sdcard"); await until(() => !names().includes("Games"));
    }

    // ---- context menu
    rowByName("Download").dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true, button: 2, clientX: 100, clientY: 100 }));
    const items = [...document.querySelectorAll(".ctx .ctx-item span")].map((s) => s.textContent);
    check("row context menu has the actions", ["Add to file pool", "Cut", "Copy", "Paste", "Rename", "Move to Trash"].every((x) => items.includes(x)), items.join("|"));
    key("Escape");
    check("Escape closes the menu", !document.querySelector(".ctx"));
    list.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true, button: 2, clientX: 100, clientY: lbox.top + 7 * LAYOUT.rowHeight() + 10 }));
    const items2 = [...document.querySelectorAll(".ctx .ctx-item span")].map((s) => s.textContent);
    check("background menu", items2.includes("New folder") && items2.includes("Add files …") && items2.includes("Scan this folder for games …"), items2.join("|"));
    [...document.querySelectorAll(".ctx .ctx-item")].find((b) => b.textContent.startsWith("Add folder")).click();
    check("menu item runs and menu closes", !document.querySelector(".ctx"));

    // ---- drag rows onto a folder (move)
    await sleep(100);
    click("Music");
    const src = rowByName("Music"), dst = rowByName("Download");
    const sb = src.getBoundingClientRect(), db = dst.getBoundingClientRect();
    src.dispatchEvent(new MouseEvent("mousedown", { bubbles: true, button: 0, clientX: sb.left + 60, clientY: sb.top + 10 }));
    document.dispatchEvent(new MouseEvent("mousemove", { bubbles: true, button: 0, clientX: sb.left + 60, clientY: sb.top + 30 }));
    document.dispatchEvent(new MouseEvent("mousemove", { bubbles: true, button: 0, clientX: db.left + 60, clientY: db.top + 10 }));
    check("drag highlights the folder under the mouse", dst.classList.contains("drop") && !$("#drag-ghost").classList.contains("hidden"), $("#drag-ghost").textContent);
    document.dispatchEvent(new MouseEvent("mouseup", { bubbles: true, button: 0, clientX: db.left + 60, clientY: db.top + 10 }));
    // A folder moved by dragging is confirmed first (a stray drag must not move a big folder away).
    await until(() => S.modalOpen);
    check("dragging a folder asks first and moves nothing yet", S.modalOpen && $("#modal-box h2").textContent.startsWith("Move “Music”") && names().includes("Music"), $("#modal-box h2")?.textContent);
    [...document.querySelectorAll("#modal-box button")].find((b) => b.textContent === "Move").click();
    await until(() => !names().includes("Music"));
    check("drop moves at once after Move", !names().includes("Music"));
    await sleep(100);
    const mv2 = callsOf("move_paths").pop();
    check("drop uses move_paths into the folder", mv2.args.dest === "/sdcard/Download" && mv2.args.sources[0] === "/sdcard/Music", JSON.stringify(mv2.args));

    // ---- dragging rows out of the window does nothing (drag-out was removed in DESIGN-UPDATE-5)
    await sleep(100);
    click("Download");
    const d2 = rowByName("Download").getBoundingClientRect();
    const namesBeforeOut = names().join();
    rowByName("Download").dispatchEvent(new MouseEvent("mousedown", { bubbles: true, button: 0, clientX: d2.left + 60, clientY: d2.top + 10 }));
    document.dispatchEvent(new MouseEvent("mousemove", { bubbles: true, button: 0, clientX: d2.left + 60, clientY: d2.top + 30 }));
    document.dispatchEvent(new MouseEvent("mousemove", { bubbles: true, button: 0, clientX: -5, clientY: 100 }));
    await sleep(60);
    check("leaving the window while dragging rows starts nothing (still an in-window drag)", !!DRAG.items && !callsOf("drag_fetch").length && !callsOf("drag_start").length);
    document.dispatchEvent(new MouseEvent("mouseup", { bubbles: true, button: 0, clientX: -5, clientY: 100 }));
    await sleep(60);
    check("…and releasing outside does nothing", !DRAG.items && names().join() === namesBeforeOut && $("#drag-ghost").classList.contains("hidden"));

    // ---- keyboard navigation
    list.focus();
    click("Download");
    key("Enter");
    check("Enter opens folder", S.cwd === "/sdcard/Download");
    key("Backspace");
    check("Backspace goes up", S.cwd === "/sdcard");
    key("ArrowLeft", { altKey: true });
    check("Alt+Left goes back", S.cwd === "/sdcard/Download");
    key("ArrowRight", { altKey: true });
    check("Alt+Right goes forward", S.cwd === "/sdcard");
    // ---- shortcuts: F5, and none of them fire while typing in a text field
    list.focus();
    const listsBefore = callsOf("list_dir").length;
    key("F5");
    check("F5 refreshes the open folder", await until(() => callsOf("list_dir").length > listsBefore));
    const fileA = S.shown.find((e) => !e.dir).name;
    click(fileA);
    key("F2");
    const typing = editor();
    const pickedWhileTyping = [...FM.picked].join();
    const clipWhileTyping = FM.clip;
    const pinCallsWhileTyping = callsOf("add_pin").length + callsOf("remove_pin").length;
    for (const [k, opts] of [["Delete", {}], ["a", { ctrlKey: true }], ["Backspace", {}], ["x", { ctrlKey: true }], ["d", { ctrlKey: true }]]) {
      typing.dispatchEvent(new KeyboardEvent("keydown", { key: k, bubbles: true, cancelable: true, ...opts }));
    }
    await sleep(30);
    check("shortcuts don't fire while typing in an input (incl. Ctrl+D pin)", !!typing && !S.modalOpen && [...FM.picked].join() === pickedWhileTyping && S.cwd === "/sdcard" && FM.clip === clipWhileTyping &&
      callsOf("add_pin").length + callsOf("remove_pin").length === pinCallsWhileTyping && !PINS.list.length,
      `${S.modalOpen} ${[...FM.picked]} ${S.cwd} ${JSON.stringify(FM.clip && FM.clip.mode)}`);
    typing.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    await sleep(20);

    // ---- toolbar (DESIGN-UPDATE-5): Back, Forward, Refresh, path bar with pin, New folder, "?"
    check("toolbar: Back, Forward, Refresh (drawn icons), path bar with the pin inside, New folder and ?",
      ["back", "forward", "reload", "crumbs", "pin", "btn-mkdir", "btn-keys"].every((id) => document.getElementById(id)) &&
      ["#back svg", "#forward svg", "#reload svg"].every((q) => $(q)) && $(".pathbar").contains($("#pin")) && $(".pathbar").contains($("#crumbs")) &&
      $("#btn-mkdir").textContent === "New folder");
    check("toolbar: Up, Send files/folders, Copy to PC, Delete, Pool and More are gone",
      ["up", "btn-send-files", "btn-send-dirs", "btn-pull", "btn-delete", "btn-pool", "btn-more", "more-pop", "btn-rename", "btn-esde"].every((id) => !document.getElementById(id)) && !document.querySelector(".actions"));
    const keysPanel = $("#keys-panel");
    check("shortcuts panel hidden at first", keysPanel.classList.contains("hidden"));
    $("#keys").dispatchEvent(new MouseEvent("mouseenter"));
    check("shortcuts panel opens on hover", !keysPanel.classList.contains("hidden") && $("#btn-keys").getAttribute("aria-expanded") === "true");
    $("#keys").dispatchEvent(new MouseEvent("mouseleave"));
    check("shortcuts panel closes when the mouse leaves", keysPanel.classList.contains("hidden"));
    // Headless Firefox doesn't fire focus events for .focus() in an unfocused window, so send them.
    $("#btn-keys").dispatchEvent(new FocusEvent("focusin", { bubbles: true }));
    check("shortcuts panel opens on keyboard focus", !keysPanel.classList.contains("hidden"));
    $("#btn-keys").dispatchEvent(new FocusEvent("focusout", { bubbles: true, relatedTarget: list }));
    check("shortcuts panel closes when focus leaves", keysPanel.classList.contains("hidden"));
    click(fileA);
    $("#btn-keys").click();
    $("#keys").dispatchEvent(new MouseEvent("mouseleave"));
    check("click keeps the panel open", !keysPanel.classList.contains("hidden"));
    $("#btn-keys").dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true }));
    check("Escape closes the panel and leaves the selection alone", keysPanel.classList.contains("hidden") && FM.picked.has(fileA));
    const listedKeys = [...keysPanel.querySelectorAll("dt")].map((d) => d.textContent);
    check("panel lists only shortcuts the file list handles (each one is tested in this file)",
      listedKeys.join("|") === ["Add files from the PC", "Open", "Up one folder", "Back / forward", "Refresh", "Filter this folder", "Select all", "Copy", "Cut", "Paste here", "Undo last move or copy", "Rename", "Move to Trash", "New folder", "Pin / unpin folder", "Menu for the selection"].join("|"),
      listedKeys.join("|"));

    // ---- transfer strip: real "transfer" events (files::Progress)
    const strip = $("#progress");
    const progress = (p) => H.emit("transfer", { busy: true, text: "", detail: "", fraction: 0, dests: [], error: null, cancellable: false, cancelled: false, index: 0, count: 0, ...p });
    check("a finished batch hides the strip by itself", await until(() => strip.classList.contains("hidden"), 7000));
    progress({ text: "Copying Celeste.nsp", detail: "1.0 GB of 1.6 GB · 40 MB/s · 1 more waiting", fraction: 0.62, cancellable: true, index: 2, count: 3 });
    check("strip shows name, file X of Y, percent, bar and Cancel",
      !strip.classList.contains("hidden") && $("#p-text").textContent === "Copying Celeste.nsp" && $("#p-meta").textContent === "file 2 of 3 · 62%" &&
      $("#p-bar").style.width === "62%" && !$("#p-cancel").classList.contains("hidden") && $("#p-mascot").src.endsWith("thorbro-busy.svg"),
      `${$("#p-meta").textContent} ${$("#p-bar").style.width}`);
    progress({ text: "Extracting x.zip", fraction: 0, cancellable: true, index: 3, count: 3 });
    check("unknown fraction -> animated bar, no percent", $("#p-bar").parentElement.classList.contains("indet") && $("#p-meta").textContent === "file 3 of 3");
    H.emit("transfer", { busy: false, text: "Done: 3 copied to /sdcard", detail: "", fraction: 1, dests: [], error: null, cancellable: false, cancelled: false, index: 0, count: 0 });
    await sleep(20);
    check("finished batch: done state, no Cancel", strip.classList.contains("done") && $("#p-cancel").classList.contains("hidden") && $("#p-mascot").src.endsWith("thorbro-done.svg"));
    hideTransfer();

    // ---- stream tab, "Mirror Thor screens": three quick-start tiles, Stop, failures
    const tile = (which) => document.querySelector(`.stream-btn[data-which="${which}"]`);
    showTab("stream");
    await sleep(50);
    check("mirror: three tiles, nothing running, Stop hidden, waiting mascot",
      document.querySelectorAll(".stream-btn").length === 3 && $("#stream-stop").classList.contains("hidden") &&
      $("#stream-status").textContent.includes("Nothing running") && $("#mirror-state-img").src.endsWith("thorbro-wait.svg"));
    check("mirror: detection cards, Stream both and per-screen options are gone, nothing detected",
      !$("#stream-detect") && !$("#stream-both") && !document.querySelector(".stream-card, [data-opt]") && !callsOf("stream_displays").length);
    tile("top").click();
    await until(() => tile("top").classList.contains("running"));
    check("mirror: Top only starts the top screen, Stop visible, busy mascot",
      callsOf("stream_start").pop()?.args.which === "top" && !$("#stream-stop").classList.contains("hidden") &&
      $("#stream-status").textContent.includes("Top screen") && $("#mirror-state-img").src.endsWith("thorbro-busy.svg"), $("#stream-status").textContent);
    H.stream.failStart[4] = "Display 4 not found";
    // Counts only this failure's toasts (older error toasts may expire meanwhile).
    const displayToasts = () => [...document.querySelectorAll(".toast.err")].filter((t) => t.textContent.includes("Display 4 not found")).length;
    const toastsBefore = displayToasts();
    tile("bottom").click();
    await until(() => !$("#stream-error").classList.contains("hidden"));
    check("mirror: a failed start is shown under the status and as a toast, the other keeps running",
      $("#stream-error").textContent === "Bottom screen: Display 4 not found" && tile("top").classList.contains("running") &&
      displayToasts() === toastsBefore + 1, $("#stream-error").textContent);
    await streamStatus();
    check("mirror: the same failure is not toasted twice", displayToasts() === toastsBefore + 1);
    delete H.stream.failStart[4];
    tile("both").click();
    await until(() => tile("both").classList.contains("running"));
    check("mirror: Both screens starts both, the failure goes away", callsOf("stream_start").pop()?.args.which === "both" && $("#stream-error").classList.contains("hidden"));
    $("#stream-stop").click();
    await until(() => $("#stream-stop").classList.contains("hidden"));
    check("mirror: Stop stops everything", callsOf("stream_stop").length === 1 && !tile("both").classList.contains("running") && $("#stream-status").textContent.includes("Nothing running"));

    // ---- stream tab, sub-tab "Stream PC games" and the Help page
    const pcText = (id) => document.querySelector(`#${id} .pc-body`).textContent;
    check("pc: mirror sub-tab is the default", $("#stream-sub-mirror").classList.contains("active") && !$("#stream-sub-pc").classList.contains("active"));
    showStreamSub("pc");
    check("pc: sub-tab switch shows the page and hides mirroring", $("#stream-sub-pc").classList.contains("active") && !$("#stream-sub-mirror").classList.contains("active"));
    check("pc: detection, Thor apps and login are checked on opening",
      await until(() => callsOf("pc_stream_detect").length && callsOf("pc_stream_thor_apps").length && callsOf("pc_stream_login_status").length && PCS.login));
    await until(() => pcText("pc-sunshine").includes("Sunshine is running"));
    const chips = () => [...document.querySelectorAll("#pc-chips .chip")].map((c) => `${c.className}:${c.textContent}`);
    check("pc: status chips show the real state",
      await until(() => chips().join("|") === "chip ok:Sunshine is running|chip :Tailscale not connected|chip bad:Moonlight not installed on the Thor"), chips().join("|"));
    document.querySelector('#pc-chips [data-help="help-thor"]').click();
    check("pc: a chip opens its Help section, the sub-tabs hide",
      $("#stream-sub-help").classList.contains("active") && $("#help-thor").open && $("#stream-nav").classList.contains("hidden"));
    $("#help-back").click();
    check("pc: Back to Stream returns to Stream PC games", $("#stream-sub-pc").classList.contains("active") && !$("#stream-nav").classList.contains("hidden"));
    check("pc: pairing box closed until Pair Moonlight is clicked", $("#pc-pair").classList.contains("hidden"));
    $("#pc-pair-toggle").click();
    check("pc: Pair Moonlight opens the pairing box", !$("#pc-pair").classList.contains("hidden") && $("#pc-pair-toggle").getAttribute("aria-expanded") === "true");
    check("pc: Sunshine status with host ID", pcText("pc-sunshine").includes("0123ABCD-4567-89EF-0123-456789ABCDEF") && pcText("pc-sunshine").includes("idle"), pcText("pc-sunshine"));
    check("pc: LAN address recommended, docker marked virtual, Tailscale missing is only a note",
      pcText("pc-addresses").includes("192.168.1.20") && pcText("pc-addresses").includes("use this") && pcText("pc-addresses").includes("docker0, virtual") &&
      pcText("pc-addresses").includes("LAN addresses only"), pcText("pc-addresses"));
    check("pc: Moonlight missing shows official links", pcText("pc-thor").includes("not installed") && !!document.querySelector('#pc-thor [data-link="moonlight_play"]'), pcText("pc-thor"));
    document.querySelector('#pc-thor [data-link="moonlight_play"]').click();
    await until(() => callsOf("pc_stream_open_link").length);
    check("pc: link buttons send only an id", callsOf("pc_stream_open_link").pop()?.args.id === "moonlight_play");
    check("pc: pairing and games wait for a login", pcText("pc-pair").includes("Save a working Sunshine login") && pcText("pc-games").includes("save a working Sunshine login"));
    check("pc: password field is a password input", $("#pc-pass").type === "password");

    $("#pc-user").value = "admin"; $("#pc-pass").value = "wrong";
    $("#pc-save-login").click();
    await until(() => callsOf("pc_stream_save_login").length === 1);
    await sleep(80);
    check("pc: wrong login is not accepted", PCS.login.state === "not_stored" && [...document.querySelectorAll(".toast.err")].some((t) => t.textContent.includes("rejected")));
    $("#pc-pass").value = "secret";
    $("#pc-save-login").click();
    check("pc: good login saved, games and pairings load",
      await until(() => PCS.login.state === "ok" && callsOf("pc_stream_apps").length && callsOf("pc_stream_pairings").length && PCS.apps), JSON.stringify(PCS.login));
    check("pc: login card shows user and Sunshine version", pcText("pc-login").includes("logged in as admin") && pcText("pc-login").includes("2026.914.233613"), pcText("pc-login"));
    check("pc: Play disabled while Moonlight is missing", [...document.querySelectorAll("#pc-games [data-play]")].every((b) => b.disabled) && pcText("pc-games").includes("Install Moonlight"));

    H.pc.thor.moonlight = { package: "com.limelight", version: "12.2" };
    await pcThorApps();
    const playButtons = () => [...document.querySelectorAll("#pc-games [data-play]")];
    check("pc: games listed with Play buttons once Moonlight is there", playButtons().length === 2 && playButtons().every((b) => !b.disabled) && pcText("pc-games").includes("Tom's \"Game\""));
    playButtons()[1].click();
    await until(() => callsOf("pc_stream_play").length);
    check("pc: Play sends the exact app name and no display by default",
      callsOf("pc_stream_play").pop()?.args.appName === "Tom's \"Game\"" && callsOf("pc_stream_play").pop()?.args.display === null, JSON.stringify(callsOf("pc_stream_play").pop()));
    // The display picker reuses the mirror tab's scrcpy detection (left empty by the tests above).
    H.stream.displays = [
      { id: 0, width: 1920, height: 1080, label: "Top screen", options: { max_size: 0, bitrate_mbps: 16, always_on_top: false } },
      { id: 4, width: 1240, height: 1080, label: "Bottom screen", options: { max_size: 0, bitrate_mbps: 16, always_on_top: false } },
    ];
    $("#pc-display-detect").click();
    check("pc: display picker filled from the screen detection",
      await until(() => document.querySelectorAll("#pc-display option").length === 3), document.querySelectorAll("#pc-display option").length);
    $("#pc-display").value = "4"; $("#pc-display").dispatchEvent(new Event("change"));
    playButtons()[0].click();
    await until(() => callsOf("pc_stream_play").length === 2);
    check("pc: experimental display id from the screen detection is passed", callsOf("pc_stream_play").pop()?.args.display === 4);
    check("pc: Moonlight dialogs explained in Help", pcText("pc-games-help").includes("PC not paired") && pcText("pc-games-help").includes("Provided App is not valid"));
    H.pc.status.sunshine.server.busy = true;
    await pcDetect();
    check("pc: PC streaming -> note and busy mascot", $("#pc-state-text").textContent.includes("PC is streaming") && $("#pc-state-img").src.endsWith("thorbro-busy.svg"));
    H.pc.status.sunshine.server.busy = false;
    await pcDetect();
    check("pc: nothing streaming -> waiting mascot", $("#pc-state-text").textContent === "Nothing is streaming right now." && $("#pc-state-img").src.endsWith("thorbro-wait.svg"));

    check("pc: no device waiting yet -> Pair disabled",
      pcText("pc-pair").includes("no device waiting") && $("#pc-pair-go").disabled, pcText("pc-pair"));
    check("pc: address advice moved to Help (Addresses of this PC)",
      pcText("pc-addresses").includes("192.168.1.20") && pcText("pc-addresses").includes("mDNS") && !pcText("pc-pair").includes("mDNS"), pcText("pc-addresses"));
    H.pc.pairings = { supported: true, pairings: [{ id: "0123456789abcdef0123456789abcdef", name: "Thor", address: "192.168.1.30" }] };
    pcPoll();
    check("pc: a waiting Moonlight appears via polling", await until(() => !$("#pc-pair-go").disabled && pcText("pc-pair").includes("192.168.1.30")));
    $("#pc-pin").value = "12a4";
    $("#pc-pair-go").click();
    await sleep(30);
    check("pc: invalid PIN rejected in the UI", !callsOf("pc_stream_submit_pin").length);
    $("#pc-pin").value = "0042";
    $("#pc-pair-go").click();
    await until(() => callsOf("pc_stream_submit_pin").length);
    const pinCall = callsOf("pc_stream_submit_pin").pop().args;
    check("pc: PIN sent with pairing id and name", pinCall.pairingId === "0123456789abcdef0123456789abcdef" && pinCall.pin === "0042" && pinCall.name === "Thor", JSON.stringify(pinCall));
    H.pc.pairings = { supported: false, pairings: [] };
    await pcLoadPairings();
    check("pc: old Sunshine -> clear message, PIN sent without pairing id",
      pcText("pc-pair").includes("older than v2026.906.222525") && !$("#pc-pair-go").disabled, pcText("pc-pair"));
    $("#pc-pin").value = "1234";
    $("#pc-pair-go").click();
    await until(() => callsOf("pc_stream_submit_pin").length === 2);
    check("pc: legacy PIN call has pairingId null", callsOf("pc_stream_submit_pin").pop().args.pairingId === null);

    $("#pc-profile-show").click();
    await until(() => !!document.querySelector(".pc-profile-json"));
    check("pc: stream profile shown read-only", document.querySelector(".pc-profile-json").readOnly && document.querySelector(".pc-profile-json").value.includes("thorbro.stream-profile"));
    document.querySelector("#modal .modal-foot button").click();
    await sleep(20);

    // "Send to Thor app": success can only say "sent", never "accepted"; the app reports "rejected" itself.
    const profileStatus = () => $("#pc-profile-status");
    check("pc: send status hidden before sending", profileStatus().classList.contains("hidden"));
    $("#pc-profile-send").click();
    check("pc: Send to Thor app disables the button while sending", $("#pc-profile-send").disabled);
    await until(() => callsOf("pc_stream_send_profile").length === 1 && !$("#pc-profile-send").disabled);
    check("pc: Send to Thor app sends no arguments (profile is built in Rust)",
      Object.keys(callsOf("pc_stream_send_profile").pop().args || {}).length === 0);
    check("pc: send success says sent, not accepted, and points to rejected on the Status tab",
      !profileStatus().classList.contains("hidden") && !profileStatus().classList.contains("warn") &&
      profileStatus().textContent.includes("sent to the ThorBro app (2 games)") && profileStatus().textContent.includes("Status tab") &&
      profileStatus().textContent.includes('"rejected"') && profileStatus().textContent.includes("can't see whether the app accepted it") &&
      !/was accepted|profile accepted/i.test(profileStatus().textContent),
      profileStatus().textContent);
    H.pc.sendProfile = { ...H.pc.sendProfile, games: 0, note: "Without the game list: no Sunshine login is stored" };
    $("#pc-profile-send").click();
    await until(() => callsOf("pc_stream_send_profile").length === 2 && !$("#pc-profile-send").disabled);
    check("pc: send without game list shows the note as warning",
      profileStatus().classList.contains("warn") && profileStatus().textContent.includes("0 games") && profileStatus().textContent.includes("Without the game list"),
      profileStatus().textContent);
    const sendErrorToasts = document.querySelectorAll(".toast.err").length;
    H.fail.pc_stream_send_profile = "The ThorBro app is not installed on the Thor. Install the ThorBro APK on the Thor first (for example with \"adb install <path to the APK>\"), then send the profile again.";
    $("#pc-profile-send").click();
    await until(() => callsOf("pc_stream_send_profile").length === 3 && !$("#pc-profile-send").disabled);
    check("pc: app not installed -> clear message with APK hint, error toast, button usable again",
      profileStatus().classList.contains("warn") && profileStatus().textContent.startsWith("Not sent:") &&
      profileStatus().textContent.includes("not installed") && profileStatus().textContent.includes("APK") &&
      !profileStatus().textContent.includes("sent to the ThorBro app") &&
      document.querySelectorAll(".toast.err").length > sendErrorToasts && !$("#pc-profile-send").disabled,
      profileStatus().textContent);
    H.fail.pc_stream_send_profile = "The stream profile is too large to send over adb (30000 characters encoded, the limit is 24576). It has 1000 games; remove apps you don't stream from Sunshine's app list and send it again.";
    $("#pc-profile-send").click();
    await until(() => callsOf("pc_stream_send_profile").length === 4 && !$("#pc-profile-send").disabled);
    check("pc: profile over the size limit -> readable message", profileStatus().textContent.includes("too large") && profileStatus().textContent.includes("24576"), profileStatus().textContent);
    delete H.fail.pc_stream_send_profile;

    H.pc.status.sunshine.server = null;
    H.pc.status.sunshine.error = "Sunshine is not answering on port 47989";
    H.pc.status.sunshine.service = { state: "not_installed", detail: "not-found" };
    H.pc.status.sunshine.executable = null;
    await pcDetect();
    check("pc: Sunshine missing -> install links, Play blocked",
      pcText("pc-sunshine").includes("Sunshine not found") && !!document.querySelector('#pc-sunshine [data-link="sunshine_getting_started"]') && playButtons().every((b) => b.disabled));
    showStreamSub("mirror");
    check("pc: back to mirroring shows the three tiles", $("#stream-sub-mirror").classList.contains("active") && document.querySelectorAll(".stream-btn").length === 3);
    showTab("files");

    // ---- pinned folders (DESIGN-UPDATE-3): pin/unpin, order, missing folders, cap
    for (const p of ["/sdcard/pinA", "/sdcard/pinB", "/sdcard/pinC"]) H.fs.set(p, { dir: true, size: 0, mtime: 1700000000 });
    const sidePins = () => [...document.querySelectorAll("#side-pins .side-pin")];
    const sidePin = (name) => sidePins().find((r) => r.querySelector(".pin-name").textContent === name);
    const sidePinNames = () => sidePins().map((r) => r.querySelector(".pin-name").textContent).join(",");
    const pinChips = () => [...document.querySelectorAll("#start-pin-chips .pin-chip")];
    const pinBtn = $("#pin");
    const openAt = async (path) => { go(path); return until(() => S.cwd === path && FM.status === "ready"); };
    const ctrlD = async (count) => { list.focus(); key("d", { ctrlKey: true }); return until(() => PINS.list.length === count); };
    const errToasts = () => [...document.querySelectorAll(".toast.err")].map((t) => t.textContent);
    showTab("files");
    check("pins: loaded once at start; none yet -> only the hint in the sidebar, no Start row",
      callsOf("pins").length === 1 && sidePins().length === 0 && !!$(".side-pins .side-hint") && $("#start-pins").classList.contains("hidden"), sidePinNames());
    await openAt("/sdcard/pinA");
    check("pins: pin button shows 'not pinned' (outline icon)",
      pinBtn.getAttribute("aria-label") === "Pin this folder" && pinBtn.getAttribute("aria-pressed") === "false" &&
      pinBtn.querySelector("svg").getAttribute("fill") === "none" && !pinBtn.disabled);
    pinBtn.click();
    await until(() => PINS.list.length === 1);
    check("pins: pin button pins the open folder as storage + path",
      JSON.stringify(callsOf("add_pin").pop()?.args) === JSON.stringify({ storage: "/sdcard", path: "/sdcard/pinA" }), JSON.stringify(callsOf("add_pin").pop()?.args));
    check("pins: pinned state = orange filled icon, label 'Unpin this folder'",
      pinBtn.getAttribute("aria-label") === "Unpin this folder" && pinBtn.getAttribute("aria-pressed") === "true" &&
      pinBtn.classList.contains("on") && pinBtn.querySelector("svg").getAttribute("fill") === "currentColor");
    check("pins: sidebar row (full path as tooltip) and Start chip appear",
      sidePinNames() === "pinA" && sidePin("pinA").querySelector(".side-item").title === "/sdcard/pinA" &&
      !$("#start-pins").classList.contains("hidden") && pinChips().length === 1 && !sidePin("pinA").classList.contains("missing"), sidePinNames());

    await openAt("/sdcard/pinC");
    await ctrlD(2);
    await openAt("/sdcard/pinB");
    await ctrlD(3);
    selectPlace("/storage/1A2B-3C4D");
    await until(() => S.cwd === "/storage/1A2B-3C4D" && FM.status === "ready");
    await ctrlD(4);
    check("pins: Ctrl+D pins the open folder; pin order is kept (not sorted)",
      sidePinNames() === "pinA,pinC,pinB,SD card (1A2B-3C4D)" && pinChips().map((c) => c.textContent).join(",") === "pinA,pinC,pinB,SD card (1A2B-3C4D)", sidePinNames());
    check("pins: stored per storage", H.pins.map((p) => p.storage).join() === "/sdcard,/sdcard,/sdcard,/storage/1A2B-3C4D", JSON.stringify(H.pins));
    await ctrlD(3);
    check("pins: Ctrl+D in a pinned folder unpins it", !pinOf("/storage/1A2B-3C4D") && pinBtn.getAttribute("aria-pressed") === "false" && sidePinNames() === "pinA,pinC,pinB", sidePinNames());

    sidePin("pinC").querySelector(".pin-x").click();
    await until(() => PINS.list.length === 2);
    check("pins: the sidebar 'x' unpins, the others keep their order", sidePinNames() === "pinA,pinB" && H.pins.map((p) => p.path).join() === "/sdcard/pinA,/sdcard/pinB", sidePinNames());
    check("pins: 'x' has an accessible name", sidePin("pinB").querySelector(".pin-x").getAttribute("aria-label") === "Unpin pinB");
    const pinRow = sidePin("pinB");
    const pinBox = pinRow.getBoundingClientRect();
    pinRow.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true, button: 2, clientX: pinBox.left + 20, clientY: pinBox.top + 10 }));
    const unpinItem = [...document.querySelectorAll(".ctx .ctx-item")].find((b) => b.textContent.startsWith("Unpin"));
    check("pins: right-click on a pin offers 'Unpin'", !!unpinItem);
    unpinItem && unpinItem.click();
    await until(() => PINS.list.length === 1);
    check("pins: right-click 'Unpin' unpins", sidePinNames() === "pinA" && !document.querySelector(".ctx"), sidePinNames());

    await openAt("/sdcard");
    sidePin("pinA").querySelector(".side-item").click();
    check("pins: clicking a sidebar pin opens the folder", await until(() => S.cwd === "/sdcard/pinA" && S.root === "/sdcard"), S.cwd);
    await openAt("/sdcard");
    showTab("start");
    pinChips()[0].click();
    check("pins: a Start chip opens Files at that folder", S.tab === "files" && $("#page-files").classList.contains("active") && await until(() => S.cwd === "/sdcard/pinA"), `${S.tab} ${S.cwd}`);

    await openAt("/sdcard/pinB");
    await ctrlD(2);
    PINS.list = []; renderPins();
    await loadPins();
    check("pins: reloaded from settings in the same order", sidePinNames() === "pinA,pinB", sidePinNames());

    // A pinned folder that is gone: dimmed with "not found", can't be opened, can be unpinned.
    H.fs.delete("/sdcard/pinB");
    await openAt("/sdcard");
    checkPins();
    // (A background re-list of pinB may start a newer check; wait for whichever lands.)
    await until(() => sidePin("pinB")?.classList.contains("missing"));
    const gone = sidePin("pinB");
    check("pins: missing folder is dimmed with 'not found' (sidebar and Start)",
      gone.classList.contains("missing") && gone.querySelector(".pin-note")?.textContent === "not found" &&
      !sidePin("pinA").classList.contains("missing") && pinChips()[1].classList.contains("missing") && !pinChips()[0].classList.contains("missing"),
      `${sidePinNames()} found=${JSON.stringify([...PINS.found])}`);
    const errsBefore = errToasts().length;
    gone.querySelector(".side-item").click();
    await sleep(30);
    check("pins: clicking a missing pin explains it and stays put", S.cwd === "/sdcard" && errToasts().length > errsBefore && errToasts().pop().includes("not found"), errToasts().pop());
    gone.querySelector(".pin-x").click();
    check("pins: a missing pin can be unpinned", await until(() => sidePinNames() === "pinA"), sidePinNames());
    // A pinned folder that fails to list is checked again and marked.
    await openAt("/sdcard/pinC");
    await ctrlD(2);
    H.fs.delete("/sdcard/pinC");
    go("/sdcard"); await sleep(10);
    clearDirCache();
    refreshListing("/sdcard/pinC");
    check("pins: a failed listing of a pinned folder marks it missing", await until(() => sidePin("pinC")?.classList.contains("missing")));
    await unpin(pinOf("/sdcard/pinC"));
    // Thor not connected: every pin dimmed, pin button off; nothing crashes.
    S.connected = false; renderLibraryViews();
    check("pins: Thor not connected -> pins dimmed with 'not found', pin button disabled",
      sidePins().every((r) => r.classList.contains("missing") && r.querySelector(".pin-note")) && pinChips().every((c) => c.classList.contains("missing")) && pinBtn.disabled);
    S.connected = true; renderLibraryViews();

    // Cap: 12 pins, the 13th gets a short message and is not pinned.
    H.pins = Array.from({ length: 12 }, (_, i) => ({ storage: "/sdcard", path: `/sdcard/cap${i}` }));
    await loadPins();
    await openAt("/sdcard/pinA");
    const addsBefore = callsOf("add_pin").length;
    list.focus(); key("d", { ctrlKey: true });
    await until(() => callsOf("add_pin").length > addsBefore);
    await sleep(60);
    check("pins: capped at 12 with a short message", PINS.list.length === 12 && H.pins.length === 12 && !pinOf("/sdcard/pinA") &&
      pinBtn.getAttribute("aria-pressed") === "false" && errToasts().some((t) => t.includes("up to 12")), errToasts().pop());
    H.pins = [];
    await loadPins();
    check("pins: no pins -> Start row hidden again", $("#start-pins").classList.contains("hidden") && sidePins().length === 0);

    // ======================================================================================
    // File pool, toolbar, history, context menus, drop card, large-transfer confirmation, Cancel, user-select
    // ======================================================================================
    showTab("files");
    const addFs = (path, dir, size = 0) => H.fs.set(path, { dir, size, mtime: 1700000000 });
    const mkDir = (path, files) => { addFs(path, true); for (const [name, size] of files) addFs(`${path}/${name}`, false, size); };
    const modalButton = (label) => [...document.querySelectorAll("#modal-box button")].find((b) => b.textContent === label);
    const modalTitle = () => $("#modal-box h2").textContent;
    const toastTexts = () => [...document.querySelectorAll(".toast")].map((t) => t.textContent);
    const openDir = async (path) => { go(path); await until(() => S.cwd === path && FM.status === "ready"); await refreshListing(path); return true; }; // fresh: the fixtures were just added to the fake Thor
    const mutating = () => callsOf("move_paths").length + callsOf("enqueue").length + callsOf("delete_paths").length + callsOf("rename").length;
    const rows = (...names) => names.map((n) => ({ path: joinPath(S.cwd, n), entry: { ...S.shown.find((e) => e.name === n) } }));
    // Presses on a row, moves to (x, y) and releases there: a drag & drop by mouse.
    const dragRow = async (name, x, y) => {
      const r = rowByName(name), b = r.getBoundingClientRect();
      r.dispatchEvent(new MouseEvent("mousedown", { bubbles: true, button: 0, clientX: b.left + 60, clientY: b.top + 10 }));
      document.dispatchEvent(new MouseEvent("mousemove", { bubbles: true, button: 0, clientX: b.left + 60, clientY: b.top + 30 }));
      document.dispatchEvent(new MouseEvent("mousemove", { bubbles: true, button: 0, clientX: x, clientY: y }));
      const ghost = $("#drag-ghost").textContent;
      document.dispatchEvent(new MouseEvent("mouseup", { bubbles: true, button: 0, clientX: x, clientY: y }));
      return ghost;
    };
    const centerOf = (el) => { const b = el.getBoundingClientRect(); return [b.left + b.width / 2, b.top + b.height / 2]; };

    mkDir("/sdcard/poolsrc", [["p1.bin", 100], ["p2.bin", 200]]);
    mkDir("/sdcard/poolsrc/pdir", [["q.bin", 50]]);
    mkDir("/sdcard/pooldst", []);
    mkDir("/sdcard/otherdir", [["o.bin", 7]]);
    await openDir("/sdcard/poolsrc");

    // ---- File pool in the sidebar (DESIGN-UPDATE-5): collecting never changes the Thor
    const poolCard = $("#pool");
    const shown = (node) => !node.classList.contains("hidden") && node.getClientRects().length > 0;
    const poolButtons = () => [...$("#pool-foot").querySelectorAll("button")].map((b) => b.textContent).join("|");
    check("pool: always in the sidebar, empty state (dashed border, 'wait' mascot, intro, 'Drop here', no buttons)",
      $("#side").contains(poolCard) && shown(poolCard) && poolCard.classList.contains("is-empty") && getComputedStyle(poolCard).borderTopStyle === "dashed" &&
      $("#pool-mascot").src.endsWith("assets/mascot/thorbro-wait.png") && shown($("#pool-intro")) &&
      $("#pool-intro").textContent === "Collect files and folders from the Thor here, then copy them all to your PC in one go. Drag them in from the list. The Thor stays untouched." &&
      shown($("#pool-drop")) && $("#pool-drop").textContent === "Drop here" && !shown($("#pool-foot")), `${getComputedStyle(poolCard).borderTopStyle} ${$("#pool-mascot").src}`);
    check("pool: no toolbar button, no 340 px panel, no Move here / Copy here", !$("#btn-pool") && !$("#pool-move") && !$("#pool-copy") && !$("aside.pool"));
    check("hint: nothing selected, pool empty -> how to add files (Ctrl+O, right-click)", $("#files-hint").textContent === HINTS.add && HINTS.add.includes("Ctrl+O"), $("#files-hint").textContent);
    const mutBefore = mutating();
    selectOnly("p1.bin");
    check("hint: rows selected -> how to use the file pool", $("#files-hint").textContent === HINTS.pool, $("#files-hint").textContent);
    toggleSelect("pdir");
    addSelectionToPool();
    check("pool: 'Add to file pool' collects the selection and changes nothing on the Thor",
      POOL.items.length === 2 && mutating() === mutBefore && names().includes("p1.bin") && names().includes("pdir"));
    check("pool: filled state (solid border, 'ask' mascot, count + total size, hint, exactly 'Copy to PC…' and 'Clear pool')",
      await until(() => $("#pool-count").textContent === "2 items · 150 B") && poolCard.classList.contains("is-filled") && getComputedStyle(poolCard).borderTopStyle === "solid" &&
      $("#pool-mascot").src.endsWith("assets/mascot/thorbro-ask.png") && !shown($("#pool-intro")) && !shown($("#pool-drop")) && shown($("#pool-foot")) &&
      poolButtons() === "Copy to PC…|Clear pool" && $("#pool-foot").textContent.includes("You pick the folder on your PC next. Nothing on the Thor changes."),
      `${$("#pool-count").textContent} / ${poolButtons()}`);
    check("pool: rows show names (folders with /) and sizes", [...document.querySelectorAll("#pool-items .pool-item")].map((r) => r.children[0].textContent + "=" + r.children[1].textContent).sort().join() === "p1.bin=100 B,pdir/=50 B",
      [...document.querySelectorAll("#pool-items .pool-item")].map((r) => r.textContent).join("|"));
    clearSelection();
    await sleep(30);
    check("list: pooled rows are dimmed with an orange 'in pool' tag, others aren't",
      rowByName("p1.bin").classList.contains("inpool") && rowByName("p1.bin").querySelector(".pool-tag")?.textContent === "in pool" &&
      rowByName("pdir").classList.contains("inpool") && !rowByName("p2.bin").classList.contains("inpool") && !rowByName("p2.bin").querySelector(".pool-tag"));
    check("hint: pool has items -> how to use the file pool", $("#files-hint").textContent === HINTS.pool);
    addToPool(rows("p1.bin"));
    check("pool: the same item twice is ignored", POOL.items.length === 2);
    $("#pool-clear").click();
    await sleep(20);
    check("pool: Clear pool empties it (back to the empty state, tags gone) and touches nothing",
      POOL.items.length === 0 && poolCard.classList.contains("is-empty") && !rowByName("p1.bin").classList.contains("inpool") && mutating() === mutBefore);

    // Drag rows onto the pool card: collects, never moves.
    selectOnly("p2.bin");
    const [px, py] = centerOf($("#pool-drop"));
    const ghostText = await dragRow("p2.bin", px, py);
    check("pool: dropping rows on the pool card only adds (ghost says the Thor stays untouched)",
      POOL.items.map((i) => i.name).join() === "p2.bin" && ghostText.includes("file pool") && ghostText.includes("untouched") && mutating() === mutBefore && names().includes("p2.bin"),
      `${ghostText} / ${POOL.items.map((i) => i.name)}`);
    selectOnly("p1.bin");
    const [qx, qy] = centerOf(poolCard);
    await dragRow("p1.bin", qx, qy);
    check("pool: dropping on the filled card adds too", POOL.items.map((i) => i.name).join() === "p2.bin,p1.bin" && mutating() === mutBefore);
    // Nested paths: an item inside a pooled folder is redundant, a folder swallows pooled children.
    addToPool(rows("pdir"));
    addToPool([{ path: "/sdcard/poolsrc/pdir/q.bin", entry: { name: "q.bin", dir: false, size: 50, mtime: 0 } }]);
    check("pool: items inside a pooled folder are ignored", POOL.items.filter((i) => i.path.includes("q.bin")).length === 0 && POOL.items.length === 3);
    removeFromPool("/sdcard/poolsrc/pdir");
    addToPool([{ path: "/sdcard/poolsrc/pdir/q.bin", entry: { name: "q.bin", dir: false, size: 50, mtime: 0 } }]);
    addToPool(rows("pdir"));
    check("pool: adding a folder replaces its pooled children", POOL.items.map((i) => i.name).sort().join() === "p1.bin,p2.bin,pdir", POOL.items.map((i) => i.name).join());
    document.querySelector("#pool-items .pool-item .x").click();
    check("pool: × removes just that row", POOL.items.length === 2 && mutating() === mutBefore);

    // ---- Copy to PC… (the only way from the Thor to the PC)
    clearPool();
    addToPool(rows("p1.bin", "pdir"));
    await until(() => POOL.items.every((i) => i.sizeState === "known"));
    let pickedOpts = null, picks = 0;
    T.dialog.open = async (o) => { pickedOpts = o; picks++; return null; };
    const enqBefore = callsOf("enqueue").length;
    $("#pool-save").click();
    await until(() => !POOL.busy && picks === 1);
    check("copy to PC: leaving the folder picker without a folder does nothing", callsOf("enqueue").length === enqBefore);
    T.dialog.open = async (o) => { pickedOpts = o; picks++; return "/home/user/saved"; };
    $("#pool-save").click();
    await until(() => callsOf("enqueue").length > enqBefore);
    const saveJobs = callsOf("enqueue").pop().args.jobs;
    check("copy to PC: folder picker (one folder), then pull jobs into it through the queue",
      pickedOpts.directory && !pickedOpts.multiple && saveJobs.length === 2 && saveJobs.every((j) => j.pull && j.dest === "/home/user/saved") && saveJobs[0].src === "/sdcard/poolsrc/p1.bin", JSON.stringify(saveJobs));
    check("copy to PC: the Thor is untouched and the pool stays", POOL.items.length === 2 && names().includes("p1.bin") && !callsOf("move_paths").some((c) => c.t > 0 && c.args.sources.includes("/sdcard/poolsrc/p1.bin")));
    // Large amounts ask first (size, then count); Cancel opens no folder picker.
    clearPool();
    mkDir("/sdcard/hugedir", [["h.bin", 10]]);
    H.bigSize["/sdcard/hugedir"] = 5 * 1024 ** 3;
    await openDir("/sdcard");
    addToPool(rows("hugedir"));
    await until(() => POOL.items.every((i) => i.sizeState === "known"));
    check("pool: shows the big total", $("#pool-count").textContent === "1 item · 5.0 GB", $("#pool-count").textContent);
    const picksBefore = picks, enqBig = callsOf("enqueue").length;
    $("#pool-save").click();
    check("copy to PC: a large pool asks first with count and size", await until(() => S.modalOpen) && modalTitle() === "Copy “hugedir” (5.0 GB) to your PC?", modalTitle());
    check("copy to PC: while asking, the buttons are locked", $("#pool-save").disabled && $("#pool-clear").disabled);
    modalButton("Cancel").click();
    await until(() => !POOL.busy);
    check("copy to PC: Cancel in the question opens no picker and copies nothing", picks === picksBefore && callsOf("enqueue").length === enqBig && POOL.items.length === 1);
    $("#pool-save").click();
    await until(() => S.modalOpen);
    modalButton("Choose folder…").click();
    await until(() => callsOf("enqueue").length > enqBig);
    check("copy to PC: confirming goes on to the picker and queues it", picks === picksBefore + 1 && callsOf("enqueue").pop().args.jobs[0].src === "/sdcard/hugedir");
    clearPool();
    delete H.bigSize["/sdcard/hugedir"];
    // Many small items: the count alone asks.
    mkDir("/sdcard/many", Array.from({ length: CONFIRM_ITEMS + 5 }, (_, i) => [`m${i}.txt`, 1]));
    addFs("/sdcard/many/tgt", true);
    await openDir("/sdcard/many");
    addToPool(S.shown.filter((e) => !e.dir).map((e) => ({ path: joinPath(S.cwd, e.name), entry: e })));
    $("#pool-save").click();
    check("copy to PC: many items ask first", await until(() => S.modalOpen) && modalTitle().includes(`${CONFIRM_ITEMS + 5} items`), modalTitle());
    modalButton("Cancel").click();
    await until(() => !POOL.busy);
    clearPool();
    T.dialog.open = async () => null;

    // ---- Context menus (DESIGN-UPDATE-5)
    await openDir("/sdcard/poolsrc");
    addFs("/sdcard/poolsrc/arch.zip", false, 30);
    await openDir("/sdcard/poolsrc");
    const menuSeq = () => [...document.querySelectorAll(".ctx > *")].map((c) => c.classList.contains("ctx-sep") ? "-" : c.children[0].textContent).join("|");
    const rightClickRow = (name) => { const b = rowByName(name).getBoundingClientRect(); rowByName(name).dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true, button: 2, clientX: b.left + 100, clientY: b.top + 10 })); };
    const rightClickEmpty = () => { const b = $("#filelist").getBoundingClientRect(); $("#filelist").dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true, button: 2, clientX: b.left + 100, clientY: b.top + (S.shown.length + 0.5) * LAYOUT.rowHeight() })); };
    FM.clip = null;
    selectOnly("p1.bin"); rightClickRow("p1.bin");
    check("row menu, one file: Add to file pool | Cut, Copy, Paste | Rename, Move to Trash", menuSeq() === "Add to file pool|-|Cut|Copy|Paste|-|Rename|Properties|Move to Trash", menuSeq());
    const ctxButton = (label) => [...document.querySelectorAll(".ctx .ctx-item")].find((b) => b.children[0].textContent === label);
    check("row menu: shortcuts shown, Paste disabled with an empty clipboard, Move to Trash in danger color",
      ctxButton("Cut").children[1].textContent === "Ctrl+X" && ctxButton("Copy").children[1].textContent === "Ctrl+C" && ctxButton("Paste").children[1].textContent === "Ctrl+V" &&
      ctxButton("Rename").children[1].textContent === "F2" && ctxButton("Move to Trash").children[1].textContent === "Del" && ctxButton("Paste").disabled && ctxButton("Move to Trash").classList.contains("danger"));
    ctxButton("Add to file pool").click();
    check("row menu: 'Add to file pool' adds the selection", POOL.items.map((i) => i.name).join() === "p1.bin" && !document.querySelector(".ctx"));
    clearPool();
    selectOnly("p1.bin"); toggleSelect("p2.bin"); rightClickRow("p2.bin");
    check("row menu, two items: no Rename", menuSeq() === "Add to file pool|-|Cut|Copy|Paste|-|Properties|Move to Trash", menuSeq());
    closeMenu();
    selectOnly("pdir"); rightClickRow("pdir");
    check("row menu, one folder: 'Use as games folder …' (from More) before Rename", menuSeq() === "Add to file pool|-|Cut|Copy|Paste|-|Scan for games …|Set as default scan folder|Use as games folder …|-|Rename|Properties|Move to Trash", menuSeq());
    closeMenu();
    selectOnly("arch.zip"); rightClickRow("arch.zip");
    check("row menu, one archive: 'Extract here' (from More)", menuSeq() === "Add to file pool|-|Cut|Copy|Paste|-|Extract here|-|Rename|Properties|Move to Trash", menuSeq());
    closeMenu();
    rightClickEmpty();
    check("empty space menu, empty clipboard: Add files …, Add folder …, New folder", menuSeq() === "Add files …|Add folder …|New folder|-|Scan this folder for games …", menuSeq());
    check("empty space menu: Ctrl+O shown for Add files", ctxButton("Add files …").children[1].textContent === "Ctrl+O");
    closeMenu();
    selectOnly("p2.bin"); key("c", { ctrlKey: true });
    rightClickEmpty();
    check("empty space menu with something copied: Paste appears", menuSeq() === "Add files …|Add folder …|Paste|New folder|-|Scan this folder for games …", menuSeq());
    closeMenu();
    FM.clip = null;
    S.libs.push({ path: "/sdcard/poolsrc", label: "Test", systems: {}, total: 0, custom: true });
    rightClickEmpty();
    check("empty space menu inside a games folder: 'Import ES-DE info …' (from More)", menuSeq() === "Add files …|Add folder …|New folder|-|Scan this folder for games …|-|Import ES-DE info …", menuSeq());
    closeMenu();
    S.libs.pop();
    // Add files … / Add folder … / Ctrl+O open the PC pickers; the files go into the open folder.
    const openCalls = [];
    T.dialog.open = async (o) => { openCalls.push(o); return openCalls.length === 1 ? ["/home/user/game.iso"] : null; };
    rightClickEmpty();
    ctxButton("Add files …").click();
    check("'Add files …' opens a multi-file picker", await until(() => openCalls.length === 1) && openCalls[0].multiple && !openCalls[0].directory);
    check("…and the picked files go into the open folder (no games folder: asks first)", await until(() => S.modalOpen) && modalTitle() === "No games folder set up");
    const enqAdd = callsOf("enqueue").length;
    modalButton("Copy here").click();
    await until(() => callsOf("enqueue").length > enqAdd);
    const addJob = callsOf("enqueue").pop().args.jobs[0];
    check("…copy job from the PC into the open folder", addJob.src === "/home/user/game.iso" && addJob.dest === "/sdcard/poolsrc" && !addJob.thor_copy && !addJob.pull, JSON.stringify(addJob));
    rightClickEmpty();
    ctxButton("Add folder …").click();
    check("'Add folder …' opens a folder picker", await until(() => openCalls.length === 2) && openCalls[1].directory);
    list.focus();
    key("o", { ctrlKey: true });
    check("Ctrl+O opens the file picker", await until(() => openCalls.length === 3) && !openCalls[2].directory && openCalls[2].multiple);
    T.dialog.open = async () => null;
    selectOnly("p1.bin");
    key("F10", { shiftKey: true });
    check("Shift+F10 opens the menu for the selection", menuSeq().startsWith("Add to file pool"), menuSeq());
    key("Escape");

    // ---- History and path bar (there is no Up button: the segments replace it)
    go("/sdcard/poolsrc/pdir");
    await until(() => S.cwd === "/sdcard/poolsrc/pdir" && FM.status === "ready");
    check("history: Forward is disabled and dimmed with nothing ahead", $("#forward").disabled && +getComputedStyle($("#forward")).opacity < 1 && !$("#back").disabled);
    check("path bar: the open folder is the highlighted last segment", $("#crumbs button.here")?.textContent === "pdir");
    [...$("#crumbs").querySelectorAll("button")].find((b) => b.dataset.path === "/sdcard/poolsrc").click();
    check("path bar: a segment opens that folder", await until(() => S.cwd === "/sdcard/poolsrc"));
    $("#back").click();
    check("history: Back returns", await until(() => S.cwd === "/sdcard/poolsrc/pdir") && !$("#forward").disabled);
    $("#forward").click();
    check("history: Forward goes ahead again", await until(() => S.cwd === "/sdcard/poolsrc") && $("#forward").disabled);

    // ---- Drag from the PC into the window: drop card on the list
    const dd = (payload) => H.dragDrop({ payload });
    await openDir("/sdcard/poolsrc/pdir");
    dd({ type: "enter", paths: ["/home/user/a.iso", "/home/user/b"], position: { x: 10, y: 10 } });
    check("drop card: list dimmed, card with the 'base' mascot, title, target folder and count",
      !$("#drop-card").classList.contains("hidden") && $("#list-wrap").classList.contains("dropping") && $("#drop-card img").src.endsWith("assets/mascot/thorbro-base.png") &&
      $(".drop-card-title").textContent === "Drop to add to the Thor" && $("#drop-card-dest").textContent === "poolsrc / pdir" && $("#drop-card-what").textContent.startsWith(" · 2 items"),
      $(".drop-card-info").textContent);
    check("drop card: total size once known", await until(() => $("#drop-card-what").textContent === " · 2 items · 4.0 KB"), $("#drop-card-what").textContent);
    dd({ type: "over", position: { x: 20, y: 20 } });
    check("drop card stays while dragging over", !$("#drop-card").classList.contains("hidden") && $("#drop-card-what").textContent.includes("2 items"));
    dd({ type: "leave" });
    check("drop card hides on leave, list no longer dimmed", $("#drop-card").classList.contains("hidden") && !$("#list-wrap").classList.contains("dropping"));
    dd({ type: "enter", paths: ["/home/user/c.bin"], position: { x: 10, y: 10 } });
    const enqDrop = callsOf("enqueue").length;
    dd({ type: "drop", paths: ["/home/user/c.bin"], position: { x: 10, y: 10 } });
    check("drop: card hides, files go into the open folder", $("#drop-card").classList.contains("hidden") && await until(() => S.modalOpen) && !!modalButton("Copy here"));
    modalButton("Copy here").click();
    await until(() => callsOf("enqueue").length > enqDrop);
    check("…copy job into the open folder", callsOf("enqueue").pop().args.jobs[0].dest === "/sdcard/poolsrc/pdir");
    await openDir("/sdcard");
    dd({ type: "enter", paths: ["/home/user/c.bin"], position: { x: 10, y: 10 } });
    check("drop card at a storage root names the storage", $("#drop-card-dest").textContent === "Internal storage", $("#drop-card-dest").textContent);
    dd({ type: "leave" });
    showTab("start");
    dd({ type: "enter", paths: ["/home/user/c.bin"], position: { x: 10, y: 10 } });
    check("other tabs keep the full-window overlay, no card", !$("#drop-overlay").classList.contains("hidden") && $("#drop-card").classList.contains("hidden"));
    dd({ type: "leave" });
    showTab("files");

    // ---- Direct drop onto a folder: small = at once, large = asks first
    await openDir("/sdcard/many");
    await sleep(60);
    const dropFiles = S.shown.filter((e) => !e.dir).map((e) => e.name);
    FM.picked = new Set(dropFiles); afterSelection(); // only the files: "tgt" itself can't be a drop target while dragged
    const tgtRect = rowByName("tgt").getBoundingClientRect();
    const [tx, ty] = [tgtRect.left + 60, tgtRect.top + 10];
    const mutDrop = mutating();
    // Press on one of the selected files, drag the whole selection onto "tgt".
    const firstFile = rowByName(dropFiles[0]), fb = firstFile.getBoundingClientRect();
    firstFile.dispatchEvent(new MouseEvent("mousedown", { bubbles: true, button: 0, clientX: fb.left + 60, clientY: fb.top + 10 }));
    document.dispatchEvent(new MouseEvent("mousemove", { bubbles: true, button: 0, clientX: fb.left + 60, clientY: fb.top + 30 }));
    document.dispatchEvent(new MouseEvent("mousemove", { bubbles: true, button: 0, clientX: tx, clientY: ty }));
    document.dispatchEvent(new MouseEvent("mouseup", { bubbles: true, button: 0, clientX: tx, clientY: ty }));
    check("direct drop of many items asks first and moves nothing yet", await until(() => S.modalOpen) && modalTitle().includes("items") && mutating() === mutDrop, `${modalTitle()} | cwd ${S.cwd} | mut ${mutating()} vs ${mutDrop} | ${JSON.stringify(callsOf("move_paths").pop())}`);
    modalButton("Cancel").click();
    await sleep(80);
    check("…Cancel: nothing moved, items still listed", mutating() === mutDrop && dropFiles.every((n) => names().includes(n)));
    // A cross-storage move of a big folder asks, and says it can be cancelled / originals stay until verified.
    mkDir("/sdcard/bigmove", [["b.bin", 1]]);
    H.bigSize["/sdcard/bigmove"] = 3 * 1024 ** 3;
    await openDir("/sdcard");
    const started = guardedTransfer("/storage/1A2B-3C4D", rows("bigmove"), true);
    check("big cross-storage move asks and explains Cancel + verification", await until(() => S.modalOpen) && modalTitle().includes("3.0 GB") &&
      $("#modal-box").textContent.includes("only removed after the copies are verified"), $("#modal-box").textContent);
    modalButton("Move").click();
    await started;
    const bigJob = callsOf("enqueue").pop().args.jobs[0];
    check("…confirming queues a verified copy-then-delete job", bigJob.thor_copy && bigJob.move_after && bigJob.dest === "/storage/1A2B-3C4D", JSON.stringify(bigJob));
    delete H.bigSize["/sdcard/bigmove"];
    // Unknown size on a slow transfer counts as large; on an instant move it doesn't.
    H.fail.remote_sizes = "adb hiccup";
    const mutUnknown = mutating();
    const unknownAsk = guardedTransfer("/storage/1A2B-3C4D", rows("Download"), false);
    check("unknown folder size on a copy across storages asks", await until(() => S.modalOpen) && modalTitle().includes("+"), modalTitle());
    modalButton("Cancel").click();
    check("…and Cancel does nothing", (await unknownAsk) === false && mutating() === mutUnknown);
    delete H.fail.remote_sizes;
    // A plain small drop is still immediate (covered by 'drop moves at once' above) and never measured.
    const sizeCallsBefore = callsOf("remote_sizes").length;
    await guardedTransfer("/sdcard/otherdir", rows("Download"), true);
    check("small same-storage move: no confirmation and no size lookup", !S.modalOpen && callsOf("remote_sizes").length === sizeCallsBefore && callsOf("move_paths").pop().args.dest === "/sdcard/otherdir");

    // ---- Cancel in the progress strip
    progress({ text: "Moving big.iso (3.0 GB)", fraction: 0.4, cancellable: true, index: 1, count: 2 });
    check("strip: Cancel visible while a move/copy is cancellable", !$("#p-cancel").classList.contains("hidden"));
    progress({ text: "Removing the original of big.iso", fraction: 0, cancellable: false });
    check("strip: Cancel is hidden while the original is being removed (can't be interrupted)", $("#p-cancel").classList.contains("hidden"));
    progress({ text: "Moving big.iso (3.0 GB)", fraction: 0.4, cancellable: true });
    const cancelsBefore = callsOf("cancel_transfer").length;
    $("#p-cancel").click();
    check("strip: Cancel asks and promises nothing is lost", await until(() => S.modalOpen) && $("#modal-box").textContent.includes("Nothing is lost") && !!modalButton("Keep copying") && !!modalButton("Cancel everything"), $("#modal-box").textContent);
    modalButton("Keep copying").click();
    await sleep(40);
    check("strip: 'Keep copying' cancels nothing", callsOf("cancel_transfer").length === cancelsBefore);
    $("#p-cancel").click();
    await until(() => S.modalOpen);
    modalButton("Cancel this one, copy the rest").click();
    await until(() => callsOf("cancel_transfer").length === cancelsBefore + 1);
    check("strip: 'this one' keeps the queue", callsOf("cancel_transfer").pop().args.clearQueue === false);
    $("#p-cancel").click();
    await until(() => S.modalOpen);
    modalButton("Cancel everything").click();
    await until(() => callsOf("cancel_transfer").length === cancelsBefore + 2);
    check("strip: 'everything' clears the queue", callsOf("cancel_transfer").pop().args.clearQueue === true);
    H.emit("transfer", { busy: false, text: "Stopped: 0 copied to /sdcard/x, 1 cancelled", detail: "", fraction: 1, dests: [], error: null, cancellable: false, cancelled: true, index: 0, count: 0 });
    await sleep(30);
    check("strip: the final message of a cancelled batch says it was stopped", $("#p-text").textContent.startsWith("Stopped") && $("#p-cancel").classList.contains("hidden"));
    hideTransfer();

    // ---- No text selection on rows, tiles, toolbars, panels; text fields keep it
    const sel = (node) => getComputedStyle(node).userSelect;
    const probe = document.createElement("input"); probe.type = "text"; document.body.append(probe);
    const anyTile = el(`<button class="tile">x</button>`); document.body.append(anyTile);
    check("user-select: none on rows, tiles, toolbars, the pool and the strip",
      [rowEls()[0], anyTile, $(".toolbar"), $("#files-hint"), $("#pool"), $("#progress"), $("#list-head"), $("#pin"), $(".drop-card")].every((n) => sel(n) === "none"),
      [rowEls()[0], anyTile, $(".toolbar"), $("#files-hint"), $("#pool"), $("#progress"), $("#list-head"), $("#pin"), $(".drop-card")].map((n) => sel(n) + ":" + (n.className || n.id)).join());
    check("user-select: text fields can still be selected", sel(probe) === "text", sel(probe));
    probe.remove(); anyTile.remove();
    const cssText = await (await fetch("css/base.css")).text();
    check("CSS also has the -webkit- prefixed form (WebKitGTK)", /-webkit-user-select:\s*none/.test(cssText));
    // Pressing a row and dragging must not start a text selection.
    await openDir("/sdcard");
    const pressRow = rowEls()[0];
    const pb = pressRow.getBoundingClientRect();
    pressRow.dispatchEvent(new MouseEvent("mousedown", { bubbles: true, button: 0, clientX: pb.left + 60, clientY: pb.top + 10 }));
    const duringPress = new Event("selectstart", { bubbles: true, cancelable: true });
    pressRow.children[1].dispatchEvent(duringPress);
    check("selectstart is blocked while a row is pressed / dragged", duringPress.defaultPrevented);
    const inField = document.createElement("input"); inField.type = "text"; document.body.append(inField);
    const fieldSelect = new Event("selectstart", { bubbles: true, cancelable: true });
    inField.dispatchEvent(fieldSelect);
    check("…but not inside a text field", !fieldSelect.defaultPrevented);
    inField.remove();
    document.dispatchEvent(new MouseEvent("mouseup", { bubbles: true, button: 0 }));
    const afterPress = new Event("selectstart", { bubbles: true, cancelable: true });
    pressRow.children[1].dispatchEvent(afterPress);
    check("…and allowed again after the press", !afterPress.defaultPrevented);

    // ---- connect / disconnect (Update 6): the header and the Files view switch live with the 3 s poll
    {
      showTab("files");
      await openDir("/sdcard");
      const offlineCard = $("#list-offline");
      const visible = (n) => !!n && getComputedStyle(n).display !== "none" && n.getBoundingClientRect().height > 0;
      const reason = "No Thor found – is the cable plugged in and USB debugging on?";
      H.device = { connected: false, message: reason };
      // No manual pollDevice(): the regular poll from main.js must pick it up.
      const switchedOff = await until(() => $("#device-text").textContent === "Not connected", POLL_INTERVAL_MS + 1500);
      check("disconnect: pill switches to 'Not connected' on the regular poll", switchedOff && !S.connected, $("#device-text").textContent);
      check("disconnect: pill has a dashed outline, a hollow dot and muted text",
        getComputedStyle($("#device")).borderTopStyle === "dashed" && !$("#device").classList.contains("on") &&
        getComputedStyle($("#device .dot")).backgroundColor === "rgba(0, 0, 0, 0)" &&
        getComputedStyle($("#device")).color !== getComputedStyle(document.body).color,
        `${getComputedStyle($("#device")).borderTopStyle} ${getComputedStyle($("#device .dot")).backgroundColor}`);
      check("disconnect: the reason from adb is kept in the pill's tooltip", $("#device").title.includes(reason), $("#device").title);
      check("disconnect: ThorBro asleep (thorbro-wait-off), tilted",
        statusMascot() === "assets/mascot/thorbro-wait-off.svg" && getComputedStyle($("#device-mascot")).transform !== "none",
        `${statusMascot()} ${getComputedStyle($("#device-mascot")).transform}`);
      check("disconnect: not the old 'wait' mascot in the header", !header.querySelector("img[src$='thorbro-wait.svg'], img[src$='thorbro-wait.png']"));
      check("files offline: 'No Thor connected' card instead of the list",
        visible(offlineCard) && !visible($("#list-head")) && !visible($("#filelist")) && $("#list-wrap").classList.contains("offline"));
      check("files offline: card text",
        offlineCard.querySelector(".list-offline-title").textContent === "No Thor connected" &&
        offlineCard.querySelector(".list-offline-text").textContent ===
          "Plug the Thor in with USB and make sure USB debugging is on. ThorBro wakes up as soon as it sees it.",
        offlineCard.textContent.trim());
      check("files offline: toolbar, sidebar and pool stay", visible($(".toolbar")) && visible($("#side")) && visible($("#pool")));
      for (const tab of ["start", "saves", "stream"]) showTab(tab);
      check("disconnect: header stays asleep on every tab", statusMascot() === "assets/mascot/thorbro-wait-off.svg" && $("#device-text").textContent === "Not connected");
      showTab("files");

      H.device = { connected: true, message: "AYN Thor" };
      const switchedOn = await until(() => $("#device-text").textContent === "Connected: AYN Thor", POLL_INTERVAL_MS + 1500);
      check("reconnect: pill switches back on the regular poll", switchedOn && S.connected, $("#device-text").textContent);
      check("reconnect: ThorBro awake again (fit → thorbro-base)", statusMascot() === "assets/mascot/thorbro-base.svg" && getComputedStyle($("#device-mascot")).transform === "none", statusMascot());
      check("reconnect: the list replaces the card and is filled again",
        await until(() => FM.status === "ready" && S.shown.length > 0) && !visible(offlineCard) && visible($("#filelist")) && visible($("#list-head")) && !$("#list-wrap").classList.contains("offline"),
        `${FM.status} ${S.shown.length}`);
      H.device = { connected: true, message: "Thor (fake)" };
    }

    // ---- Start page status and ThorBro's mood (Update 7)
    {
      const fake = (o = {}) => ({ battery: null, internal: null, sd: null, cpuPct: null, ram: null, tempC: null, ...o });
      const bat = (percent, charging = false) => ({ percent, charging });
      const space = (usedPct, total = 500e9) => ({ total, free: total * (100 - usedPct) / 100, usedPct });
      const m = (v, connected = true) => moodFor(connected, v).key;
      // Priority table: asleep → busy → tired → stuffed → fit.
      check("mood: no Thor → asleep, whatever the values", m(fake({ cpuPct: 99, battery: bat(5) }), false) === "asleep");
      check("mood: CPU ≥ 80 % → working hard, before tired and stuffed",
        m(fake({ cpuPct: 80, battery: bat(5), internal: space(95) })) === "busy" && m(fake({ cpuPct: 79 })) === "fit");
      check("mood: CPU temperature ≥ 70 °C → working hard, 55 °C is fine", m(fake({ tempC: 70 })) === "busy" && m(fake({ tempC: 69.9 })) === "fit" && m(fake({ tempC: 55 })) === "fit");
      check("mood: battery ≤ 20 % and not charging → tired, before stuffed",
        m(fake({ battery: bat(20), internal: space(95) })) === "tired" && m(fake({ battery: bat(21) })) === "fit");
      check("mood: low battery while charging (status 2) → not tired", m(fake({ battery: bat(10, true) })) === "fit");
      check("mood: internal storage ≥ 90 % full → stuffed", m(fake({ internal: space(90) })) === "stuffed" && m(fake({ internal: space(89) })) === "fit");
      check("mood: unreadable values don't count (no CPU, no temperature, no battery → fit)", m(fake()) === "fit" && moodFor(true, fake()).line === "All good here.");
      check("mood: the sentence says why",
        moodFor(true, fake({ battery: bat(14) })).line === "Battery is at 14 %. Plug me in soon." &&
        moodFor(true, fake({ cpuPct: 91 })).line.includes("91 %") && moodFor(true, fake({ tempC: 72.4 })).line.includes("72 °C") &&
        moodFor(true, fake({ internal: space(93) })).line.includes("93 % full"),
        moodFor(true, fake({ battery: bat(14) })).line);
      check("mood: headlines and mascots from the spec",
        ["asleep", "busy", "tired", "stuffed", "fit"].map((k) => `${MOODS[k].head}|${MOODS[k].img.split("/").pop()}`).join() ===
        "Zzz…|thorbro-wait-off.svg,Working hard!|thorbro-busy.svg,I'm tired…|thorbro-tired.svg,I'm stuffed!|thorbro-stuffed.svg,I feel great!|thorbro-base.svg");
      check("charging = status 2 only (not 'plugged in', not full)",
        isCharging({ percent: 50, status: 2 }) && !isCharging({ percent: 50, status: 3 }) && !isCharging({ percent: 100, status: 5 }) && !isCharging(null));
      // Columns (StartNoSD: the RAM column takes the SD card's place).
      const all = fake({ battery: bat(80), internal: space(40), sd: space(80, 128e9), cpuPct: 23, ram: { total: 16e9, used: 5e9, pct: 31 }, tempC: 35 });
      check("columns with SD card: battery, internal, SD, CPU, temperature", statusColumnKeys(all).join() === "battery,internal,sd,cpu,temp", statusColumnKeys(all).join());
      check("columns without SD card: battery, internal, CPU, RAM, temperature", statusColumnKeys({ ...all, sd: null }).join() === "battery,internal,cpu,ram,temp");
      check("columns: unreadable values have no column (no placeholders)",
        statusColumnKeys({ ...all, sd: null, ram: null, cpuPct: null, battery: null }).join() === "internal,temp" && statusColumnKeys(fake()).join() === "");

      // Rendered from fake readings (stub: H.thorStatus).
      const labels = () => [...document.querySelectorAll("#gauges .gauge-label")].map((n) => n.textContent).join();
      const col = (key) => $(`#gauges .gauge[data-key="${key}"]`);
      const colText = (key) => col(key) ? `${col(key).querySelector(".gauge-value").textContent}|${col(key).querySelector(".gauge-sub").textContent}` : "";
      const fresh = async () => { showTab("start"); statusConnectionChanged(); await until(() => !STATUS.busy && STATUS.data); };
      const saved = JSON.parse(JSON.stringify(H.thorStatus));
      H.thorStatus.sd = null;
      await fresh();
      check("no SD card, first reading: no CPU column yet (needs two readings, no 0 %)",
        labels() === "battery,internal storage,ram,temperature" && STATUS.cpuPct === null, labels());
      check("no SD card: CPU column appears with the second reading",
        await until(() => labels() === "battery,internal storage,cpu,ram,temperature", CPU_SECOND_SAMPLE_MS + 1500) && colText("cpu") === "23 %|nothing heavy running", `${labels()} ${colText("cpu")}`);
      check("no SD card: RAM column with % and 'X of Y GB used'", colText("ram") === "33 %|5.2 of 16 GB used", colText("ram"));
      H.thorStatus = JSON.parse(JSON.stringify(saved));
      await fresh();
      await until(() => STATUS.cpuPct !== null, CPU_SECOND_SAMPLE_MS + 1500);
      check("with SD card: battery, internal storage, SD card, CPU, temperature", labels() === "battery,internal storage,SD card,cpu,temperature", labels());
      check("with SD card: RAM shows under CPU, storage as GB free",
        colText("cpu") === "23 %|RAM 33 %" && colText("internal") === "295 GB free|each block is about 10 GB" && colText("sd") === "25 GB free|each block is about 2.6 GB",
        `${colText("cpu")} ${colText("internal")} ${colText("sd")}`);
      check("storage blocks: 50, the free share filled", col("internal").querySelectorAll(".blk").length === 50 && col("internal").querySelectorAll(".blk.free").length === 30,
        col("internal").querySelectorAll(".blk.free").length);
      check("temperature: hottest CPU zone, rounded", colText("temp") === "35 °C|cool and calm", colText("temp"));
      check("battery: no bolt while not charging (status 3)", colText("battery") === "80 %|" && !col("battery").querySelector(".g-bolt"), colText("battery"));
      H.thorStatus.battery = { percent: 64, status: 2 };
      const before = col("battery");
      await new Promise((r) => { statusTick(); setTimeout(r, 0); }); await until(() => !STATUS.busy);
      check("battery: bolt and '· charging' with status 2", colText("battery") === "64 % · charging|" && !!col("battery").querySelector(".g-bolt"), colText("battery"));
      check("gauges update in place (same column element)", col("battery") === before);
      check("fit mood on Start: headline, sentence, mascot", $("#mood-head").textContent === "I feel great!" &&
        $("#mood-line").textContent === "Charging up, plenty of room. Nothing heavy running." && $("#mood-img").getAttribute("src") === "assets/mascot/thorbro-base.svg",
        $("#mood-line").textContent);
      // Same mood in the header, on every page.
      H.thorStatus.battery = { percent: 12, status: 3 };
      statusTick(); await until(() => $("#mood-head").textContent === "I'm tired…");
      check("tired: Start page and header show the same mood", $("#mood-img").getAttribute("src") === "assets/mascot/thorbro-tired.svg" &&
        statusMascot() === "assets/mascot/thorbro-tired.svg" && getComputedStyle($("#device-mascot")).transform === "none", statusMascot());
      showTab("files");
      check("tired: header keeps the mood on other pages", statusMascot() === "assets/mascot/thorbro-tired.svg");
      // No readings outside Start.
      const n0 = callsOf("thor_status").length;
      await sleep(STATUS_POLL_MS + 600);
      statusTick();
      check("no status readings while another page is open", callsOf("thor_status").length === n0, callsOf("thor_status").length - n0);
      showTab("start");
      check("opening Start reads right away", callsOf("thor_status").length === n0 + 1);
      await until(() => !STATUS.busy);
      // Skip a tick while the previous reading still runs.
      H.latency.thor_status = 400;
      const n1 = callsOf("thor_status").length;
      statusTick(); statusTick(); statusTick();
      await sleep(30);
      check("status poll: a tick is skipped while the last reading runs", callsOf("thor_status").length === n1 + 1, callsOf("thor_status").length - n1);
      await until(() => !STATUS.busy, 2000);
      H.latency.thor_status = undefined;
      // pollDevice: the same guard.
      H.latency.device = 400;
      const d0 = callsOf("device").length;
      const p1 = pollDevice(); const p2 = pollDevice(); const p3 = pollDevice(true);
      await sleep(30);
      check("device poll: no second poll while one runs", callsOf("device").length === d0 + 1 && p1 === p2, callsOf("device").length - d0);
      await p3;
      check("device poll: a forced poll runs right after the running one", callsOf("device").length === d0 + 2, callsOf("device").length - d0);
      H.latency.device = undefined;
      // Unreadable status: nothing shown, nothing counts.
      H.fail.thor_status = "adb: device offline";
      statusTick(); await until(() => !STATUS.busy && !STATUS.data);
      check("status can't be read: no columns, fit mood without claims", $("#gauges").classList.contains("hidden") && labels() === "" && $("#mood-line").textContent === "All good here.", labels());
      delete H.fail.thor_status;
      check("status error is logged once", await until(() => (H.logs || []).some((l) => l.startsWith("thor_status:"))));
      H.logs = (H.logs || []).filter((l) => !l.startsWith("thor_status:")); // logged on purpose
      // Without a Thor: asleep, no columns, no readings.
      H.device = { connected: false, message: "No Thor found" };
      await pollDevice();
      const n2 = callsOf("thor_status").length;
      statusTick();
      check("no Thor: asleep on Start, no columns, no readings",
        $("#mood-head").textContent === "Zzz…" && $("#mood-img").getAttribute("src") === "assets/mascot/thorbro-wait-off.svg" &&
        $("#gauges").classList.contains("hidden") && callsOf("thor_status").length === n2);
      H.device = { connected: true, message: "Thor (fake)" };
      H.thorStatus = JSON.parse(JSON.stringify(saved));
      await pollDevice();
      // The drop line is information only.
      const info = $(".drop-info");
      check("drop info line: text, and not a button (no link, no click handler, not focusable)",
        info.querySelector(".drop-info-title").textContent === "Drop files anywhere in ThorBro" &&
        !info.querySelector("button, a, [tabindex]") && info.tagName !== "BUTTON" && !info.onclick && info.tabIndex < 0,
        info.textContent.trim());
      check("Start page: old 'Drop games here' block is gone", !document.querySelector("#page-start .hero, #start-choose"));
      showTab("files");
    }

    // ---- Update 9: games by console on Start, emulator chips, square covers, save cards, "+ Add a game save"
    {
      const now = Date.now() / 1000;
      const EDEN = "/sdcard/Android/data/dev.igawa6.edenduo/files/nand/user/save/0000000000000000/5D1B4CDA089A581DAA9E48BC2B43C120";
      const PEANUTS = "/sdcard/Android/data/dev.nxnative.android.peanuts/files/saves";
      const art = (key, cached) => ({ path: `/storage/X/Android/media/com.iisulauncher/iiSULauncher/assets/media/roms/consoles/switch/${key}/icon.jpg`, key: `${key.padEnd(32, "0")}.jpg`, cached });
      const game = (title, title_id, saves, artRef = null, rom = true) => ({
        title, title_id, saves, art: artRef, rom: rom ? `/storage/X/ROMs/switch/${title}.nsp` : null, lib: rom ? "/storage/X/ROMs" : null,
      });
      const save = (title_id, path, files) => ({ title_id, path, files, newest: now - 60, when: "x" });
      const many = Array.from({ length: 12 }, (_, i) => game(`Filler ${String(i).padStart(2, "0")}`, `01000000000${String(i).padStart(2, "0")}000`, []));
      H.profiles = {
        profiles: [
          { id: "eden", name: "Eden", package: "dev.eden.eden_emulator", console: "switch", write: true, write_note: null, source: "builtin" },
          { id: "eden-duo", name: "Eden Duo", package: "dev.igawa6.edenduo", console: "switch", write: true, write_note: null, source: "builtin" },
          { id: "peanuts", name: "Peanuts", package: "dev.nxnative.android.peanuts", console: "switch", write: false, write_note: "ThorBro can read, pull and back up Peanuts saves, but can't write them back yet.", source: "builtin" },
          { id: "azahar", name: "Azahar", package: "org.azahar_emu.azahar", console: "n3ds", write: true, write_note: null, source: "builtin" },
        ],
        errors: [{ file: "broken.json", error: "format must be 1" }],
        user_dir: "/home/me/.config/thorBro/profiles",
      };
      const emulator = (id, name, console_, saves, games = null, write = true) => ({
        id, name, package: id, console: console_, installed: true, write, write_note: write ? null : "ThorBro can read, pull and back up Peanuts saves, but can't write them back yet.", source: "builtin", games, saves, error: null,
      });
      H.catalog = {
        consoles: [
          {
            id: "switch", folder: "switch", full: "Nintendo Switch", emulators: ["eden", "eden-duo", "peanuts"],
            games: [
              game("Super Mario Odyssey", "0100000000010000", ["eden-duo", "peanuts"], art("smo", true)),
              game("The Legend of Zelda Breath of the Wild", "01007EF00011E000", ["eden-duo", "peanuts"], art("botw", false)),
              game("Pokemon Brick", "0100AAAAAAAAA000", [], art("brick", false)),
              ...many,
            ],
          },
          { id: "ps2", folder: "ps2", full: "Sony PlayStation 2", emulators: [], games: [{ title: "Devil May Cry 3", title_id: null, saves: [], art: null, rom: "/storage/X/ROMs/ps2/dmc3.iso", lib: "/storage/X/ROMs" }] },
        ],
        emulators: [
          emulator("eden", "Eden", "switch", []),
          emulator("eden-duo", "Eden Duo", "switch", [save("0100000000010000", `${EDEN}/0100000000010000`, 2), save("01007EF00011E000", `${EDEN}/01007EF00011E000`, 27)]),
          emulator("peanuts", "Peanuts", "switch", [save("0100000000010000", `${PEANUTS}/0100000000010000`, 2), save("01007EF00011E000", `${PEANUTS}/01007EF00011E000`, 27)], 2, false),
        ],
        search: [
          { console: "switch", console_name: "Nintendo Switch", title: "Super Mario Odyssey", title_id: "0100000000010000" },
          { console: "switch", console_name: "Nintendo Switch", title: "The Legend of Zelda Breath of the Wild", title_id: "01007EF00011E000" },
          { console: "switch", console_name: "Nintendo Switch", title: "The Legend of Zelda Tears of the Kingdom", title_id: "0100F2C0115B6000" },
        ],
        profile_errors: [],
      };
      H.artMissing = [art("brick", false).key];
      const consoles = () => [...document.querySelectorAll("#start-consoles .console")];
      const tilesOf = (block) => [...block.querySelectorAll(".cover-tile")];
      const tileNamed = (title) => [...document.querySelectorAll(".cover-tile")].find((t) => t.querySelector(".cover-title").textContent === title);
      showTab("start");
      H.calls.length = 0;
      renderLibraryViews(); // as after loadPlaces / refreshLibs
      await until(() => consoles().length === 2);
      const [sw, ps2] = consoles();
      check("start: one block per console with heading and game count (from the catalog)",
        sw.querySelector("h3").textContent === "Switch" && sw.querySelector(".console-count").textContent === "15 games" &&
        ps2.querySelector("h3").textContent === "PlayStation 2" && ps2.querySelector(".console-count").textContent === "1 game" && callsOf("game_catalog").length === 1,
        consoles().map((c) => c.querySelector("h3").textContent + " " + c.querySelector(".console-count").textContent).join());
      const chips = [...sw.querySelectorAll(".emu-chip")].map((c) => c.textContent);
      check("start: emulator chips with counts (games only for emulators that bring their own), then '+ Add emulator'",
        chips.join("|") === "Eden0 saves|Eden Duo2 saves|Peanuts2 games · 2 saves|+ Add emulator", chips.join("|"));
      check("start: a console without emulator profiles says so and still offers '+ Add emulator'",
        !!ps2.querySelector(".emu-none") && ps2.querySelector(".emu-chip.add").textContent === "+ Add emulator");
      {
        // keys / firmware / BIOS hint (renderBiosRow in start.js), drawn into a detached row so the blocks above stay as they are
        const row = el(`<div class="emu-row bios-row hidden"><span class="label">files needed</span></div>`);
        BIOS.byConsole = new Map([["switch", [
          { emulator: "Eden", label: "prod.keys", state: "missing", required: true, detail: "not found", hint: "Copy prod.keys here.", checked: false },
          { emulator: "Eden", label: "Firmware", state: "ok", required: true, detail: "212 entries", hint: "", checked: false },
        ]], ["psvita", [{ emulator: "Vita3K", label: "Firmware", state: "ok", required: true, detail: "40 entries", hint: "", checked: true }]]]);
        renderBiosRow(row, "switch");
        check("start: a missing key shows a warning chip with the hint, and does not block anything",
          !row.classList.contains("hidden") && row.querySelectorAll(".emu-chip.broken").length === 1 && row.textContent.includes("Eden: prod.keys missing") && row.querySelector(".emu-chip").title.includes("Copy prod.keys here."), row.textContent);
        const ready = el(`<div class="emu-row bios-row hidden"><span class="label">files needed</span></div>`);
        renderBiosRow(ready, "psvita");
        check("start: all files present shows one 'ready' chip", ready.querySelectorAll(".emu-chip").length === 1 && !ready.querySelector(".broken"));
        const none = el(`<div class="emu-row bios-row hidden"></div>`);
        renderBiosRow(none, "ps2");
        check("start: a console without checks keeps the row hidden", none.classList.contains("hidden"));
        BIOS.byConsole = null;
      }
      check("start: '+ Add a console or a folder' is the last block", $("#start-consoles").lastElementChild.textContent === "+ Add a console or a folder");
      const grid = sw.querySelector(".covers");
      check("start: cover grid has 6 columns at full width and shows 12 covers + 'Show all 15'",
        getComputedStyle(grid).gridTemplateColumns.split(" ").length === 6 && tilesOf(sw).length === 12 && sw.querySelector(".show-all").textContent === "Show all 15",
        `${getComputedStyle(grid).gridTemplateColumns} ${tilesOf(sw).length}`);
      const coverBox = tileNamed("Super Mario Odyssey").querySelector(".cover").getBoundingClientRect();
      check("start: covers are square", Math.abs(coverBox.width - coverBox.height) < 1.5, `${coverBox.width}x${coverBox.height}`);
      await until(() => tileNamed("The Legend of Zelda Breath of the Wild").querySelector(".cover").classList.contains("has-img"));
      const fetched = callsOf("fetch_art").flatMap((c) => c.args.items.map((i) => i.key));
      check("start: only uncached covers are fetched, cached ones show right away",
        fetched.includes(art("botw").key) && fetched.includes(art("brick").key) && !fetched.includes(art("smo").key) &&
        tileNamed("Super Mario Odyssey").querySelector(".cover").classList.contains("has-img") && H.coverUrls.includes(`thorart:${art("smo").key}`), fetched.join());
      const brick = tileNamed("Pokemon Brick").querySelector(".cover");
      check("start: no art (or fetch failed) -> initials on a color",
        !brick.querySelector("img") && brick.querySelector(".cover-initials").textContent === "PB" && !!brick.style.getPropertyValue("--cover-color") &&
        ps2.querySelector(".cover-initials").textContent === "DM", brick.innerHTML);
      check("start: under each cover the emulators that have a save ('no save yet' / nothing without emulators)",
        tileNamed("Super Mario Odyssey").querySelector(".cover-sub").textContent === "Eden Duo · Peanuts" &&
        tileNamed("Pokemon Brick").querySelector(".cover-sub").textContent === "no save yet" &&
        tileNamed("Devil May Cry 3").querySelector(".cover-sub").textContent === "");
      sw.querySelector(".show-all").click();
      check("start: 'Show all' shows every cover", tilesOf(consoles()[0]).length === 15 && consoles()[0].querySelector(".show-all").textContent === "Show fewer");
      consoles()[0].querySelector(".emu-chip.add").click();
      await until(() => !$("#modal").classList.contains("hidden") && $("#modal-box").textContent.includes("Emulators for Switch"));
      const emuDialog = $("#modal-box").textContent;
      check("start: '+ Add emulator' lists the profiles for the console, install state, the profile folder and skipped profiles",
        emuDialog.includes("Eden Duo") && emuDialog.includes("Peanuts") && !emuDialog.includes("Azahar") && emuDialog.includes("installed") &&
        emuDialog.includes("/home/me/.config/thorBro/profiles") && emuDialog.includes("broken.json: format must be 1"), emuDialog);
      key("Escape");
      tileNamed("Devil May Cry 3").click();
      check("start: clicking a game opens its folder in Files", S.tab === "files");
      showTab("start");
      H.fail.game_catalog = "adb died";
      await loadCatalog();
      check("start: a failed catalog keeps the last one", consoles().length === 2);
      delete H.fail.game_catalog;

      // Save cards: emulator chip, state dot, last synced, Peanuts can't be written.
      H.games = {
        "Breath Of The Wild": { pc: "/home/me/eden/01007EF00011E000", thor: `${EDEN}/01007EF00011E000`, emulator: "eden-duo", title_id: "01007EF00011E000", last_sync: now - 120 },
        "The Legend of Zelda Breath of the Wild (Peanuts)": { pc: null, thor: `${PEANUTS}/01007EF00011E000`, emulator: "peanuts", title: "The Legend of Zelda Breath of the Wild", title_id: "01007EF00011E000" },
      };
      const side = (files, newest) => ({ exists: files > 0, files, newest, newest_text: "t", summary: `${files} files`, names: [] });
      H.status = {
        "Breath Of The Wild": { pc: side(27, 100), thor: side(27, 200), same: false },
        "The Legend of Zelda Breath of the Wild (Peanuts)": { pc: side(0, 0), thor: side(27, 300), same: false },
      };
      showTab("saves");
      const cardEls = () => [...document.querySelectorAll("#game-list .card")];
      await until(() => cardEls().length === 2 && cardEls().every((c) => !c.querySelector(".save-state").textContent.startsWith("Checking")));
      const [edenCard, peanutsCard] = cardEls();
      const btns = (card) => [...card.querySelectorAll(".btns button")];
      check("saves: cards show the game title and an emulator chip",
        edenCard.querySelector("h2").textContent === "Breath Of The Wild" && edenCard.querySelector(".card-emu").textContent === "Eden Duo" &&
        peanutsCard.querySelector("h2").textContent === "The Legend of Zelda Breath of the Wild" && peanutsCard.querySelector(".card-emu").textContent === "Peanuts");
      check("saves: 'Thor save is newer' (orange dot), last synced, 'Continue on PC' highlighted",
        edenCard.querySelector(".save-state").textContent === "Thor save is newer" && edenCard.querySelector(".save-state").classList.contains("accent") &&
        edenCard.querySelector(".detail").textContent.startsWith("last synced today") && btns(edenCard)[0].classList.contains("primary") &&
        btns(edenCard).map((b) => b.textContent).join("|") === "Continue on PC|Continue on Thor", edenCard.textContent);
      check("saves: Peanuts: 'Only on Thor', never synced, 'Continue on Thor' disabled with the reason on the card",
        peanutsCard.querySelector(".save-state").textContent === "Only on Thor" && peanutsCard.querySelector(".save-state").classList.contains("only") &&
        peanutsCard.querySelector(".detail").textContent === "never synced" && btns(peanutsCard)[1].disabled && !btns(peanutsCard)[0].disabled &&
        peanutsCard.querySelector(".card-note").textContent.includes("can't write them back yet"), peanutsCard.textContent);
      // "Continue on PC" without a PC folder asks for it first (title ID matches come first from Rust).
      H.pcCands = [{ path: "/home/me/eden/nand/user/save/0000000000000000/57F9/01007EF00011E000", mtime: now, when: "today", files: 27, note: "[title ID]", match: false }];
      H.plan["The Legend of Zelda Breath of the Wild (Peanuts)"] = { src_name: "Thor", dst_name: "PC", empty: false, same: true, dst_newer: false, running_pkg: null, blocked: null, src: side(27, 300), dst: side(27, 300) };
      btns(peanutsCard)[0].click();
      await until(() => !!document.querySelector("#modal-box .pick-item"));
      check("saves: 'Continue on PC' without a PC folder opens the picker with the PC candidates",
        $("#modal-box h2").textContent.includes("on the PC") && $("#modal-box .pick-item .s").textContent.includes("[title ID]") && callsOf("scan_pc_for").length === 1);
      document.querySelector("#modal-box .pick-item").click();
      await until(() => callsOf("plan_sync").length === 1);
      check("saves: the picked PC folder is stored, then the sync is planned",
        JSON.stringify(callsOf("set_save_folder")[0].args) === JSON.stringify({ name: "The Legend of Zelda Breath of the Wild (Peanuts)", side: "pc", path: H.pcCands[0].path }) &&
        callsOf("plan_sync")[0].args.target === "pc", JSON.stringify(callsOf("set_save_folder")));
      await until(() => $("#modal").classList.contains("hidden"));

      // Restore backup: list, confirmation with the running emulator, then the command.
      H.calls.length = 0;
      H.backups = { "Breath Of The Wild": { running_pkg: "dev.igawa6.edenduo", blocked: null, backups: [
        { id: "20261220-140300-thor", side: "thor", time: "2026-12-20 14:03:00", summary: "27 files", extdata: false, before_import: false },
        { id: "20261219-090000-pc", side: "pc", time: "2026-12-19 09:00:00", summary: "27 files", extdata: false, before_import: false },
      ] } };
      const restoreCard = cards["Breath Of The Wild"];
      const restoreItem = restoreCard.menuItems().find(([label]) => label === "Restore backup …");
      restoreItem[1]();
      await until(() => document.querySelectorAll("#modal-box .pick-item").length === 2);
      check("restore: the menu lists the backups with time and side",
        $("#modal-box .pick-item .t").textContent === "2026-12-20 14:03:00 · Thor", $("#modal-box").textContent);
      $("#modal-box .pick-item").click();
      await until(() => $("#modal-box").textContent.includes("is running on the Thor"));
      check("restore: nothing is written before the confirmation", callsOf("restore_backup").length === 0);
      [...document.querySelectorAll("#modal-box .modal-foot button")].find((b) => b.textContent === "Restore").click();
      await until(() => callsOf("restore_backup").length === 1);
      check("restore: the chosen backup is restored and the running emulator closed",
        JSON.stringify(callsOf("restore_backup")[0].args) === JSON.stringify({ name: "Breath Of The Wild", id: "20261220-140300-thor", stopPkg: "dev.igawa6.edenduo" }),
        JSON.stringify(callsOf("restore_backup")));
      await until(() => !S.modalOpen);
      document.querySelectorAll(".toast").forEach((t) => t.remove());

      // Sync all (saves-all.js): one list, the newer side preselected, skip per game, one confirmation.
      H.calls.length = 0;
      openSyncAll();
      await until(() => document.querySelectorAll(".syncall-row").length === 2);
      const dirs = () => [...document.querySelectorAll(".syncall-dir")];
      check("sync all: every save is listed with the newer side preselected (Thor → PC for both)",
        dirs().map((d) => d.value).join() === "pc,pc" && callsOf("game_status").length >= 2, dirs().map((d) => d.value).join() + " " + callsOf("game_status").length);
      dirs()[1].value = "skip"; dirs()[1].dispatchEvent(new Event("change"));
      check("sync all: the button counts what is ticked", $("#syncall-go").textContent === "Copy 1 save", $("#syncall-go").textContent);
      $("#syncall-go").click();
      await until(() => !!document.querySelector(".syncall-confirm"));
      check("sync all: the plan is asked first, nothing is copied before the confirmation", callsOf("plan_sync").length === 1 && callsOf("run_sync").length === 0);
      $("#syncall-go").click();
      await until(() => callsOf("run_sync").length === 1 && document.querySelector(".syncall-out b"));
      check("sync all: only the chosen save is copied, in the chosen direction",
        callsOf("run_sync")[0].args.name === "Breath Of The Wild" && callsOf("run_sync")[0].args.target === "pc", JSON.stringify(callsOf("run_sync")));
      $("#syncall-close").click();
      await until(() => !S.modalOpen);
      document.querySelectorAll(".toast").forEach((t) => t.remove());

      // Save watch (saves-watch.js): opt-in, read-only, badge on the Saves tab
      H.calls.length = 0;
      check("save watch: off by default, nothing is checked", !watchOn() && (await watchSaves(), callsOf("game_status").length === 0));
      $("#saves-watch").checked = true; $("#saves-watch").dispatchEvent(new Event("change"));
      await until(() => !WATCH.running && WATCH.result);
      check("save watch: checks every save but copies nothing", callsOf("game_status").length >= 2 && callsOf("run_sync").length === 0 && callsOf("plan_sync").length === 0);
      const badgeBefore = document.querySelector('.tab[data-tab="saves"] .tab-badge');
      check("save watch: the Saves tab shows a count with an explaining tooltip", !!badgeBefore && Number(badgeBefore.textContent) >= 1 && /newer on the/.test(document.querySelector('.tab[data-tab="saves"]').title), badgeBefore && badgeBefore.textContent);
      $("#saves-watch").checked = false; $("#saves-watch").dispatchEvent(new Event("change"));
      check("save watch: switching it off removes the badge", !document.querySelector('.tab[data-tab="saves"] .tab-badge') && !watchOn());

      // Sync all: a Thor-only game without a PC folder can't be copied yet (run_sync needs both folders).
      const thorOnly = cards["The Legend of Zelda Breath of the Wild (Peanuts)"];
      const savedPc = thorOnly.cfg.pc, savedStatus = H.status["Breath Of The Wild"];
      thorOnly.cfg.pc = null;
      H.status["Breath Of The Wild"] = { pc: side(27, 100), thor: side(27, 100), same: true };
      openSyncAll();
      await until(() => document.querySelectorAll(".syncall-row").length === 2 && !document.querySelector(".syncall [aria-live]").textContent.startsWith("Checking"));
      const setupRow = [...document.querySelectorAll(".syncall-row")].find((r) => r.querySelector(".syncall-title").textContent === thorOnly.title);
      check("sync all: no PC folder yet: hint, 'Skip' locked, not reported as in sync",
        setupRow.querySelector(".syncall-note").textContent.includes("to choose the PC folder") &&
        setupRow.querySelector("select").value === "skip" && setupRow.querySelector("select").disabled &&
        $("#syncall-go").disabled && !document.querySelector(".syncall [aria-live]").textContent.includes("Everything is in sync"), document.querySelector(".syncall").textContent);
      $("#syncall-close").click();
      await until(() => !S.modalOpen);
      $("#saves-watch").checked = true; $("#saves-watch").dispatchEvent(new Event("change"));
      await until(() => !WATCH.running && WATCH.result);
      check("save watch: a game without a PC folder still counts as newer on the Thor", WATCH.result.thor === 1 && WATCH.result.pc === 0, JSON.stringify(WATCH.result));
      $("#saves-watch").checked = false; $("#saves-watch").dispatchEvent(new Event("change"));
      thorOnly.cfg.pc = savedPc;
      H.status["Breath Of The Wild"] = savedStatus;

      // PS2 memory cards: the confirmation lists per game what the copy changes, losses first.
      const cs = (folder, title) => ({ folder, title, serial: null, modified: 1 });
      const cardText = cardDiffText({ dst_name: "Thor", card: { diff: {
        newer_on_card: [{ card: cs("BA", "Devil May Cry 3"), backup: cs("BA", null) }], only_on_card: [cs("BB", "Okami")],
        newer_in_backup: [], only_in_backup: [cs("BC", "Ico")], unchanged: [cs("BD", null), cs("BE", null)] } } });
      check("saves: PS2 card diff names lost games first, then added ones, and warns about closing NetherSX2",
        cardText.indexOf("Devil May Cry 3") < cardText.indexOf("Okami") && cardText.indexOf("Okami") < cardText.indexOf("Ico") &&
        cardText.includes("will be lost") && cardText.includes("2 unchanged") && cardText.includes("Close NetherSX2"), cardText);

      // "+ Add a game save": step 1 (search, emulators with a save first, others greyed), step 2 (one folder), add.
      const box = () => $("#modal-box");
      const typeSearch = (text) => { const input = box().querySelector("input.search"); input.value = text; input.dispatchEvent(new Event("input")); };
      $("#btn-add-game").click();
      await until(() => !!box().querySelector("input.search") && callsOf("game_catalog").length >= 3);
      check("add save: step 1 of 2 with a search field, reads the Thor again", box().querySelector("h2").textContent === "Add a game save" && box().querySelector(".step").textContent === "Step 1 of 2");
      typeSearch("zelda");
      check("add save: several matches -> pick the game first",
        [...box().querySelectorAll(".pick-row .t")].map((t) => t.textContent).join("|") === "The Legend of Zelda Breath of the Wild|The Legend of Zelda Tears of the Kingdom");
      typeSearch("nothing like this");
      check("add save: no match says so", box().querySelector(".results").textContent.includes("No game on your Thor matches"));
      typeSearch("mario odyssey");
      await until(() => box().querySelectorAll(".emu-row-pick").length === 3);
      const rows = [...box().querySelectorAll(".emu-row-pick")];
      const rowText = rows.map((r) => `${r.querySelector("b").textContent}:${r.querySelector(".state").textContent}:${r.disabled}`).join("|");
      check("add save: one match -> the game, then emulators with a save first, the other one greyed",
        box().querySelector(".picked-game .t").textContent === "Super Mario Odyssey" &&
        rowText === "Eden Duo:Save found:false|Peanuts:Save found:false|Eden:No save for this game:true" &&
        rows[1].querySelector(".s").textContent.startsWith("2 files · changed today"), rowText);
      rows[1].click();
      await until(() => box().querySelector("h2").textContent === "Is this your save?");
      check("add save: step 2 shows exactly one folder (path, file count, last change) and the Peanuts note",
        box().querySelector(".step").textContent === "Step 2 of 2" && box().querySelector(".save-game .emu-chip").textContent === "Peanuts" &&
        box().querySelector(".path").textContent === "Android/data/dev.nxnative.android.peanuts/files/saves/0100000000010000" &&
        box().querySelector(".info").textContent.startsWith("2 files · changed") && box().querySelector(".why").textContent.startsWith("ThorBro found it by the game's title ID") &&
        box().querySelector(".hint-warn").textContent.includes("can't write"), box().textContent);
      [...box().querySelectorAll(".modal-foot button")].find((b) => b.textContent === "Add this save").click();
      await until(() => callsOf("add_save").length === 1 && document.querySelectorAll("#game-list .card").length === 3);
      check("add save: 'Add this save' stores game, emulator, title ID and folder, the new card appears",
        JSON.stringify(callsOf("add_save")[0].args) === JSON.stringify({ title: "Super Mario Odyssey", emulator: "peanuts", titleId: "0100000000010000", thor: `${PEANUTS}/0100000000010000` }) &&
        [...document.querySelectorAll("#game-list .card h2")].some((h) => h.textContent === "Super Mario Odyssey"), JSON.stringify(callsOf("add_save")));
      // The same save again is marked, "Wrong folder? Browse" opens the old picker in the emulator's folders.
      $("#btn-add-game").click();
      await until(() => !!box().querySelector("input.search"));
      typeSearch("odyssey");
      await until(() => box().querySelectorAll(".emu-row-pick").length === 3);
      const peanutsRow = [...box().querySelectorAll(".emu-row-pick")].find((r) => r.querySelector("b").textContent === "Peanuts");
      check("add save: a save that is already managed is greyed out", peanutsRow.disabled && peanutsRow.querySelector(".state").textContent === "Already in your saves");
      H.browse = [{ path: `${EDEN}/0100000000010000`, mtime: now, when: "today", files: 2, note: "[save folder]", match: false }, { path: "/sdcard/Android/data/dev.igawa6.edenduo/files/other", mtime: now, when: "today", files: 1, note: "", match: false }];
      [...box().querySelectorAll(".emu-row-pick")].find((r) => r.querySelector("b").textContent === "Eden Duo").click();
      await until(() => box().querySelector("h2").textContent === "Is this your save?");
      [...box().querySelectorAll(".modal-foot button")].find((b) => b.textContent === "Wrong folder? Browse").click();
      await until(() => box().querySelectorAll(".pick-item").length === 2);
      check("add save: Browse = the folder picker with the emulator's folders", JSON.stringify(callsOf("browse_emulator").pop().args) === JSON.stringify({ emulator: "eden-duo" }) &&
        box().querySelector(".pick-item .s").textContent.includes("[save folder]"));
      box().querySelectorAll(".pick-item")[1].click();
      await until(() => box().querySelector("h2") && box().querySelector("h2").textContent === "Is this your save?");
      check("add save: a picked folder comes back to step 2, marked as picked by hand",
        box().querySelector(".path").textContent === "Android/data/dev.igawa6.edenduo/files/other" && box().querySelector(".why").textContent.startsWith("You picked this folder yourself") && !box().querySelector(".hint-warn"));
      [...box().querySelectorAll(".modal-foot button")].find((b) => b.textContent === "Back").click();
      await until(() => box().querySelector("h2").textContent === "Add a game save");
      [...box().querySelectorAll(".modal-foot button")].find((b) => b.textContent === "The game isn't on the Thor").click();
      await until(() => box().querySelector("h2") && box().querySelector("h2").textContent === "Add game");
      check("add save: 'The game isn't on the Thor' opens the search-all-folders flow with the query", box().querySelector("input").value === "odyssey");
      key("Escape");
      showTab("start");
    }

    // ---- Properties dialog (properties.js, issue #119)
    {
      showTab("files");
      go("/sdcard"); await until(() => FM.status === "ready");
      H.fs.set("/sdcard/PropDir", { dir: true, size: 0, mtime: 1 });
      H.fs.set("/sdcard/PropDir/a.bin", { dir: false, size: 3000, mtime: 1 });
      H.fs.set("/sdcard/PropDir/sub", { dir: true, size: 0, mtime: 1 });
      H.fs.set("/sdcard/PropDir/sub/b.bin", { dir: false, size: 500, mtime: 1 });
      refreshListing("/sdcard"); await until(() => names().includes("PropDir"));
      selectOnly("PropDir");
      key("Enter", { altKey: true });
      await until(() => $("#modal-box .props-grid"));
      check("properties: Alt+Enter opens the dialog with the name at once", $("#modal-box h2").textContent === "Properties: PropDir" && $("#modal-box").textContent.includes("/sdcard/PropDir"));
      await until(() => $("#modal-box").textContent.includes("2 files"));
      check("properties: a folder shows its summed size and counts", $("#modal-box").textContent.includes("3.4 KB") && $("#modal-box").textContent.includes("2 files, 1 folder"), $("#modal-box").textContent);
      check("properties: owner, permissions, storage and free space fill in", $("#modal-box").textContent.includes("u0_a1") && $("#modal-box").textContent.includes("Internal storage") && $("#modal-box").textContent.includes("50.0 GB"));
      key("Escape");
      for (const p of [...H.fs.keys()]) if (p.startsWith("/sdcard/PropDir")) H.fs.delete(p);
      refreshListing("/sdcard"); await until(() => !names().includes("PropDir"));
    }

    // ---- Emulator overview (emulators.js, issue #120)
    {
      showTab("start");
      await loadEmulatorOverview(true);
      check("emulators: the card shows when a Thor is connected, with the count", !$("#start-emus").classList.contains("hidden") && $("#start-emus-count").textContent === "1 of 2 installed", $("#start-emus-count").textContent);
      $("#start-emus-toggle").click();
      const lines = [...document.querySelectorAll("#start-emus-list .emu-line")];
      check("emulators: installed shows version and save location", lines[0].textContent.includes("0.0.3") && lines[0].textContent.includes("/Android/data/dev.eden") && !lines[0].disabled);
      check("emulators: a missing one is greyed out with a hint, not an error", lines[1].classList.contains("is-missing") && lines[1].disabled && lines[1].textContent.includes("Not installed"));
      lines[0].click();
      check("emulators: a click on an installed one opens Saves", S.tab === "saves");
      showTab("start");
    }

    // ---- Move history (history.js, issue #121)
    {
      H.batches = { "/sdcard/ThorBro/logs/moves-old.jsonl": { op: "move", steps: [{ from: "/sdcard/Download/h1.nsp", to: "/sdcard/ROMs/h1.nsp" }], undone: false } };
      H.fs.set("/sdcard/ROMs/h1.nsp", { dir: false, size: 5, mtime: 1 });
      $("#side-history").click();
      await until(() => $("#modal-box .history-row"));
      check("history: lists the batch with its count and an Undo button", $("#modal-box .history-row .nm").textContent === "Moved 1 file or folder" && !$("#modal-box .history-row button").disabled);
      $("#modal-box .history-row button").click();
      await until(() => $("#modal-box h2")?.textContent === "Undo this?");
      [...document.querySelectorAll("#modal-box button")].find((b) => b.textContent === "Undo").click();
      await until(() => H.fs.has("/sdcard/Download/h1.nsp"));
      check("history: Undo puts the file back after asking", H.fs.has("/sdcard/Download/h1.nsp") && !H.fs.has("/sdcard/ROMs/h1.nsp"));
      await until(() => $("#modal-box .history-row button")?.disabled);
      check("history: the entry shows undone", $("#modal-box .history-row .trash-meta").textContent.includes("undone"));
      key("Escape");
      H.fs.delete("/sdcard/Download/h1.nsp"); H.batches = {};
    }

    // ---- Watch for new games (gamewatch.js, issue #122)
    {
      localStorage.removeItem("gamesWatch");
      H.watchNames = ["A.nsp", "B.gba"];
      await watchGames();
      check("game watch: off by default, no call, no badge", callsOf("watch_new_games").length === 0 && !document.querySelector('.tab[data-tab="files"] .tab-badge'));
      $("#games-watch").checked = true; $("#games-watch").dispatchEvent(new Event("change"));
      await until(() => document.querySelector('.tab[data-tab="files"] .tab-badge'));
      check("game watch: on -> badge with the count and one toast with 'Sort now'", document.querySelector('.tab[data-tab="files"] .tab-badge').textContent === "2" && document.querySelectorAll("#toasts .toast button").length >= 1);
      const toastsBefore = document.querySelectorAll("#toasts .toast").length;
      await watchGames();
      check("game watch: the same files are not announced twice", document.querySelectorAll("#toasts .toast").length === toastsBefore);
      H.watchNames = ["A.nsp", "B.gba", "C.iso"];
      await watchGames();
      check("game watch: a new file is announced again and the badge follows", document.querySelector('.tab[data-tab="files"] .tab-badge').textContent === "3");
      $("#games-watch").checked = false; $("#games-watch").dispatchEvent(new Event("change"));
      check("game watch: off removes the badge", !document.querySelector('.tab[data-tab="files"] .tab-badge'));
      H.watchNames = null;
      document.querySelectorAll("#toasts .toast").forEach((t) => t.remove());
    }

    // ---- Picture-first options (picturefirst.js, issue #116)
    {
      showTab("files");
      FM.view === "grid" || setView("grid");
      go("/sdcard"); await until(() => FM.status === "ready");
      const w0 = layout().w;
      PIC.set({ size: "l", titles: "hover" });
      check("pictures: a bigger picture size makes bigger tiles", layout().h === 200 && layout().w >= w0);
      const tileRow = document.querySelector("#filelist .row");
      check("pictures: titles on hover are hidden until hover, focus or selection", getComputedStyle(tileRow.querySelector(".nm")).visibility === "hidden");
      tileRow.classList.add("sel");
      check("pictures: a selected tile shows its title", getComputedStyle(tileRow.querySelector(".nm")).visibility === "visible");
      tileRow.classList.remove("sel");
      PIC.set({ titles: "always" });
      check("pictures: always shows the titles", getComputedStyle(tileRow.querySelector(".nm")).visibility === "visible");
      check("pictures: the cover size follows", getComputedStyle(document.documentElement).getPropertyValue("--pic-cover").trim() === "120px");
      PIC.set({ size: "m", titles: "always" });
      setView("list");
    }

    // ---- How it works cards (help.js, issue #125)
    {
      localStorage.removeItem("thorbro.helptips"); localStorage.removeItem("thorbro.helptips.seen");
      showTab("saves");
      $("#help-open").click();
      await until(() => $("#modal") && !$("#modal").classList.contains("hidden") && $("#modal-box .help-card"));
      check("help: the ? button opens the card of the open tab", $("#modal-box h2").textContent.includes("Saves") && $("#modal-box").querySelectorAll(".help-sec").length === 3);
      check("help: ? is not a tab and Saves is still the open tab", S.tab === "saves");
      $("#help-tips").checked = true; $("#help-tips").dispatchEvent(new Event("change"));
      check("help: the tip option is stored", HELP_TIPS.enabled());
      key("Escape");
      showTab("log");
      await until(() => !$("#modal").classList.contains("hidden"));
      check("help: with tips on, a tab's card opens once on the first visit", $("#modal-box h2").textContent.includes("Log"));
      key("Escape");
      showTab("start"); showTab("log"); await sleep(400);
      check("help: ... and not again on the second visit", $("#modal").classList.contains("hidden"));
      HELP_TIPS.setEnabled(false);
      showTab("start");
    }

    // ---- Settings tab (settings.js, issue #126)
    {
      const visible = (node) => node.getClientRects().length > 0;
      showTab("settings");
      check("settings: the page opens on Appearance with language and theme", visible($("#page-settings")) && visible($("#lang-select")) && visible($("#theme-select")));
      check("settings: other sections are hidden until chosen", !visible($("#btn-debug")));
      showSettingsSection("backup");
      check("settings: Backup shows setup backup and debug info", visible($("#btn-debug")) && visible($("#btn-setup-backup")) && !visible($("#lang-select")));
      showSettingsSection("saves");
      check("settings: Saves holds the Save-Watch switch", visible($("#saves-watch")));
      showTab("start");
    }

    // ---- layout options (layout.js, issue #117)
    {
      showTab("start");
      LAYOUT.set({ density: "roomy", tile: "l", hiddenTabs: ["log"], hiddenCards: ["drop"] });
      check("layout: roomy density sets the row height", LAYOUT.rowHeight() === 44 && getComputedStyle($(".list-wrap")).getPropertyValue("--row-h").trim() !== "");
      check("layout: a hidden tab is not shown, the others are", getComputedStyle($('.tab[data-tab="log"]')).display === "none" && getComputedStyle($('.tab[data-tab="saves"]')).display !== "none");
      check("layout: a hidden Start card is not shown", getComputedStyle($(".drop-info")).display === "none");
      LAYOUT.set({ hiddenTabs: ["files", "nonsense"] });
      check("layout: Start and Files can't be hidden, unknown ids are dropped", LAYOUT.value.hiddenTabs.length === 0);
      LAYOUT.set({ density: "normal", tile: "m", hiddenTabs: [], hiddenCards: [] });
      check("layout: reset shows everything again", getComputedStyle($(".drop-info")).display !== "none" && LAYOUT.rowHeight() === 36);
    }

    check("no JS errors logged", !(H.logs || []).length, (H.logs || []).join(" | "));
  } catch (e) {
    check("test crashed", false, (e && e.stack) || e);
  }
  return JSON.stringify(results);
})()
