# ThorBro – Architecture

This page explains how ThorBro is put together and how the UI and the Rust backend work
together. It is written for people who know C++ but are new to Rust and Tauri.
(A German version of this page is in [ARCHITEKTUR.md](ARCHITEKTUR.md).)

## Overview

ThorBro is a [Tauri 2](https://tauri.app) app:

- The **frontend** is plain HTML/CSS/JavaScript in `ui/`. It runs in a webview, an embedded
  browser window. There is no bundler and no framework.
- The **backend** is a Rust program in `src/`. It does the actual work: calling `adb`, copying
  files, extracting archives, comparing saves.
- The two talk over Tauri's **IPC**. JavaScript calls Rust functions with `invoke(...)`. Rust
  sends progress back as **events**.

The backend reaches the Thor only through the external program `adb` (Android Debug Bridge).
For screen mirroring it starts `scrcpy`.

```
┌──────────── Webview (ui/) ────────────┐        ┌──────────── Rust (src/) ─────────────┐        ┌── Thor ──┐
│ index.html + js/*.js                  │ invoke │ commands.rs  (#[tauri::command])     │  adb   │ Android  │
│   invoke("list_dir", {path})  ────────┼───────▶│   └▶ files.rs / library.rs / saves/ ─┼───────▶│  shell   │
│   T.event.listen("transfer") ◀────────┼────────│ app.emit("transfer", Progress)       │        │          │
└───────────────────────────────────────┘ events └──────────────────────────────────────┘        └──────────┘
```

## Files

### Backend (`src/`)

| File | Purpose |
|---|---|
| `main.rs` | Entry point. With arguments it runs the command line, otherwise the window. Registers the state and all commands. |
| `commands.rs` | All `#[tauri::command]` functions, i.e. everything the UI is allowed to call. Thin wrappers around the modules below. Also holds `AppState`. |
| `cli.rs` | Command line: `thorbro stream / displays / list / status / pc / thor`. |
| `adb.rs` | Finding and calling adb, shell quoting (`shell_quote`), `run-as` for private app folders, device status, storage locations. |
| `files.rs` | File manager (list, rename, delete, sizes), copy queue with progress and Cancel: PC → Thor, inside the Thor (verified moves), Thor → PC ("Copy to PC…" from the file pool). |
| `library.rs` | Finding ES-DE `ROMs` folders and assigning dropped files to a system (Switch title ID, header bytes, file extension). |
| `protection.rs` | Folders the Files view must not cut/move/delete/rename or paste into (storage roots, `Android/`, `ThorBro/`, library and system folders, Azahar's data); same rules as the Android app's `Protection.kt`. Checked in `commands.rs` before moves, deletes, renames, new folders and Thor-side copy jobs. |
| `logcat.rs` | "Thor log": one `adb shell logcat` at a time (threadtime, last 500 lines, lowest level, `--pid` of one app), its lines in a 5000-line ring buffer the UI polls; save to a PC file; the Thor app's own logs in `ThorBro/logs`. UI: `ui/js/log/thorlog.js`. |
| `trash.rs` | The Trash, shared with the Android app's `Trash.kt`: `<storage>/ThorBro/trash/files` + `info/<name>.json`. Move in (json first, then one `mv`), list (cleans leftovers), restore (back to the origin, or a chosen folder), delete for good. UI: `ui/js/files/trash.js`. |
| `scan.rs` | Folder scan (port of the Android app's `ScanPlanner.kt`): lists one Thor folder, reads the first bytes, the ISO volume descriptor and the end of a .zip of every file in one adb script, guesses with `library::classify_remote` (the drop rules) and builds a preview in groups (games, updates, DLC, Switch question, mods, already in place, unclear, still downloading). Moves nothing; `commands::scan_move` moves with one undo log. |
| `movelog.rs` | Undo log of moves and copies on the Thor, in the Android app's `MoveLog.kt` format (`/sdcard/ThorBro/logs/moves-<time>.jsonl`, one line per step, written on the Thor right after the step). `undo` moves back newest first, never overwriting; a copy batch moves its copies to the Trash. |
| `systems.rs` | Built-in list of known systems (aliases, extensions) for folders without ES-DE `systeminfo.txt`. |
| `emulators/` | Emulator profiles (Update 9): `mod.rs` loads and validates the declarative JSON profiles (built-in from `profiles/*.json`, the user's from `<config dir>/thorBro/profiles`, same id replaces), placeholders, path rules, matching a save folder to a profile; `ids.rs` parses title IDs (Switch file names, 3DS headers), yuzu `profiles.dat`, ini values, display titles; `thor.rs` resolves a profile on the Thor (installed apps, `{base}`, `{user}`, existing save folders, games an emulator brings, browse folders). Format: `profiles/README.md`. |
| `catalog.rs` | The game catalog for Start and "Add a game save": library games with title IDs, games from emulators, installed emulators and their saves, covers (three parts in parallel threads). |
| `art.rs` | Covers from iiSU's icons on the Thor: index, PC cache (`<cache dir>/thorBro/art`), the `thorart://` protocol registered in `main.rs`. Also the thumbnails of the Files grid view (`thumbnails`: JPEG/PNG/WebP up to 16 MB, same cache). |
| `esde_import.rs` | "Import ES-DE info": preview and write ES-DE `systeminfo.txt` files (one place for the format), optional case-only renames to ES-DE folder names. Also "Create game folders" (`create_library`): `<storage>/ROMs/<system>` with a `systeminfo.txt` each, for a Thor without ES-DE (UI in `js/files/esde.js`). |
| `settings.rs` | `<config dir>/thorBro/settings.json` (`%APPDATA%`, `~/Library/Application Support`, `~/.config`): custom game library folders, systems picked per folder, pinned Thor folders (storage + path, in pin order, at most 12) and the last used stream options per display. |
| `unpack.rs` | Extracting archives (zip/7z/tar in Rust, otherwise external 7z/bsdtar/unrar), making file names FAT-safe. |
| `status.rs` | Thor status for the Start page in ONE `adb shell` call: battery (`dumpsys battery`), internal storage and SD card (`df -k`), CPU counters (`/proc/stat`), RAM (`/proc/meminfo`), hottest CPU thermal zone. Unreadable values stay `None`. |
| `stream.rs` | Detecting the displays (`scrcpy --list-displays`), starting and stopping one scrcpy window per display, recording why a stream failed. |
| `pcstream/` | "Stream PC games to your Thor" (sub-tab of Stream): `sunshine.rs` (service state, `GET /serverinfo`), `network.rs` (LAN addresses, `tailscale` CLI), `admin.rs` (Sunshine admin API over HTTPS from Rust, login in the OS keychain, pairing, app list), `thor.rs` (Moonlight/Tailscale app check, "Play on Thor" and "Send to Thor app" via `am start`), `profile.rs` (stream profile JSON, see `STREAM-PROFILE.md`). Background: `PC-STREAMING-RESEARCH.md`. |
| `util.rs` | Small helpers: formatting sizes/times, MD5, copying and mirroring folders (replacement for rsync), `which`, running a process with a timeout. |
| `saves/mod.rs` | Overview of the save module, shared helpers, re-exports. |
| `saves/config.rs` | Reading and writing `games.json` (entries carry emulator, title, title ID, last sync since Update 9; old entries are tagged once, the old file is kept as `games.json.before-update9`), data and backup folders. |
| `saves/snapshot.rs` | "Fingerprint" of a save folder (MD5 per file) and comparing two fingerprints. |
| `saves/scan.rs` | Searching the PC and the Thor for possible save folders of a game. |
| `saves/ai.rs` | Letting the `claude` CLI pick the matching folders from the search results (optional). |
| `saves/transfer.rs` | Copying folders between PC and Thor (on shared storage a rename-swap: old aside, new in, old removed last), backups, closing running emulators. |
| `saves/sync.rs` | Status, plan and the actual sync "Continue on PC/Thor". The emulator package comes from the profile; profiles with `write: false` (Peanuts) block writing to the Thor. |
| `saves/import.rs` | The flow for importing a downloaded save. |
| `saves/import_package.rs` | Fetching an import package, extracting it and stripping readmes/ROMs/images. |
| `saves/import_root.rs` | Finding the sub-folder in the package that matches the game's save folder (rearranging files if needed). |

### Frontend (`ui/`)

| File | Purpose |
|---|---|
| `index.html` | Skeleton of the three tabs (Files, Saves, Stream); loads the scripts in a fixed order. |
| `css/*.css` | Look and feel, split by area (`tokens.css` colors and shapes, `base.css`, `header.css`, `start.css`, `files.css`, `saves.css`, `stream.css` …); `index.html` links them in this order. |
| `js/core/core.js` | Tauri access (`T`, `invoke`), helpers (`$`, `esc`, `el`, `human`), global state `S`, `toast`, `call`. |
| `js/core/kit.js` | Small shared pieces: `chip` (emulator labels) and `popupMenu` (the ⋮ menu of a card). |
| `js/core/dialogs.js` | Modal dialogs: `modal`, `dialog`, `ask`, `busyModal`, `folderPicker`. |
| `js/start/device.js` | Tabs, device detection (`pollDevice`) and the connection state in the header (`renderDeviceStatus`: status pill, ThorBro in the current mood). `pollDevice` never runs twice at the same time. |
| `js/files/files.js` | File manager tab, part 1: locations, listing cache, virtualized list, selection, history, keyboard. |
| `js/files/actions.js` | File manager tab, part 2: cut/copy/paste, rename in place, move, delete, context menus, dragging rows (into folders or into the file pool). |
| `js/files/transfer.js` | Sending to the Thor: drag & drop with the drop card, Ctrl+O / "Add files …", sort dialog, copy queue, transfer strip (shows the "transfer" events, incl. "file X of Y"). |
| `js/files/pool.js` | The file pool in the sidebar (collect Thor files, "Copy to PC…"), the large-transfer confirmation used by drops and paste. |
| `js/files/trash.js` | The Trash dialog (sidebar "Trash"): list of all storages' Trash, Restore, Delete for good, Empty Trash. |
| `js/files/scan.js` | Folder scan (sidebar "Scan Download", context menu "Scan … for games"): info before the first scan, preview with checkboxes and the Switch question, Move as one undo batch. |
| `js/files/search.js` | Files search box: filters the open folder while typing (`deriveShown` in files.js), Ctrl+F; with "Sub folders" Enter runs `files::search` (`find` on the Thor, at most 500 hits) and opens the picked hit's folder. |
| `js/start/catalog.js` | The game catalog (`game_catalog`), emulator profiles, covers (`fetch_art`, `thorart://`), placeholders. |
| `js/saves/saves.js` | Save cards (one per game and emulator, emulator chip), card menu, sync flow, asking for the PC folder. |
| `js/saves/add.js` | "+ Add a game save": search → emulators with a save → one folder → add; "Wrong folder? Browse". |
| `js/saves/setup.js` | Searching all folders for a save (PC + Thor, AI suggestion): fallback for emulators without a profile and PC-only saves. |
| `js/saves/import.js` | Importing a save. |
| `js/stream/stream.js` | Stream tab, sub-tab "Mirror Thor screens": three tiles (both / top / bottom, fixed ids 0 and 4), Stop, failures; the scrcpy display detection for the screen picker. |
| `js/stream/pcstream.js` | Stream tab, sub-tab "Stream PC games" (status chips, "Play on Thor", "Send to Thor app", pairing) and the Help page (Sunshine and login, addresses, Thor apps, screen picker, checklist, stream profile). |
| `js/files/pins.js` | Pinned Thor folders: pin button in the path bar (Ctrl+D), "pinned" card in the sidebar, "pinned" row on the Start tab, "not found" state (`pins`, `add_pin`, `remove_pin`, `pins_found`). |
| `js/start/status.js` | Thor status on the Start tab (drawn gauges) and ThorBro's mood (priority table and thresholds in one constants block), shown on the Start tab and in the header. Reads `thor_status` only while Start is open and a Thor is connected; a tick is skipped while the last reading runs. |
| `js/start/start.js` | Start tab games by console (emulator chips, square covers, "+ Add emulator", "+ Add a console or a folder"), the file manager's location sidebar, its keyboard shortcuts panel. |
| `js/main.js` | Startup: opens Start (every launch, the last tab is not remembered), first device poll and timers (device, stream, Start page status). |

The JS files are classic `<script>` files without `type="module"`. They share one global scope,
as if they had been pasted into one file one after another. That means: code that runs
**immediately on load** (e.g. `$("#up").onclick = …`) may only use names from the same or an
earlier file. Code **inside functions** runs later and may use anything.

## How frontend and backend talk

### 1. JavaScript calls Rust: `invoke`

```js
// ui/js/files/files.js
const entries = await invoke("list_dir", { path });
```

`call` is a small wrapper from `core.js`. It calls `T.core.invoke(cmd, args)` and shows errors
as a toast. `invoke` returns a **Promise**, so the result arrives asynchronously.

### 2. The Rust side: `#[tauri::command]`

```rust
// src/commands.rs
#[tauri::command]
pub async fn list_dir(path: String) -> CmdResult<Vec<files::Entry>> {
    run_blocking(move || files::listdir(&path)).await
}
```

- The attribute `#[tauri::command]` is a **macro**. At compile time it generates the code that
  converts the JSON arguments from JavaScript into Rust types. The key in the JS object (`path`)
  must match the parameter name. JS uses camelCase (`stopPkg`), Rust uses snake_case
  (`stop_pkg`); Tauri translates automatically.
- The return value is converted to JSON with **serde**. That's why every struct that goes to the
  UI carries `#[derive(Serialize)]`. It's roughly as if the compiler wrote a `to_json()` method
  for you.
- `CmdResult<T>` is `Result<T, String>`. `Ok(value)` arrives in JS as a resolved Promise,
  `Err(text)` as an exception with that text.
- `async fn` plus `run_blocking(...)`: adb calls block. So that the window doesn't freeze, the
  work runs in a thread pool (`spawn_blocking`) and the command waits for it with `.await`.
  Comparable to `std::async` followed by waiting on the future, except that no thread is blocked
  while waiting.
- Parameters like `state: State<'_, AppState>` or `app: AppHandle` don't come from JavaScript.
  Tauri fills them in itself (dependency injection).

### 3. Registering: `generate_handler!`

```rust
// src/main.rs
tauri::Builder::default()
    .manage(AppState::default())
    .invoke_handler(tauri::generate_handler![commands::device, commands::list_dir, /* … */])
```

Only functions listed here can be called by the UI. `generate_handler!` is a macro too. It builds
a "name → function" table from the list. The name in JS is the bare function name
(`"list_dir"`), without the module path.

`.manage(AppState::default())` creates the global state, e.g. the detected game libraries or the
copy queue. Commands receive it as `State<'_, AppState>`. Because several commands can run at
the same time, mutable state sits behind a `Mutex`.

### 4. Rust reports back to JavaScript: events

For things that take a while, Rust sends events along the way:

```rust
// src/files.rs
let _ = app.emit("transfer", progress);   // Progress is #[derive(Serialize)]
```

```js
// ui/js/files/transfer.js
T.event.listen("transfer", async ({ payload: progress }) => { /* update the bar */ });
```

| Event | Sent by | Received in | Payload |
|---|---|---|---|
| `transfer` | `files.rs` | `transfer.js` | Progress while copying/extracting/fetching (`Progress`) |
| `save-step` | `commands.rs` (`scan_game`, `do_import`) | `saves-setup.js`, `saves-import.js` | Status text for the spinner |

On top of that there is one event that Tauri provides itself: `onDragDropEvent` reports files
being dragged from the system onto the window (`transfer.js`).

## Example 1: Detecting the device

1. **Startup.** `ui/js/main.js` calls `pollDevice(true)`, then `pollDevice(false)` every
   3 seconds.
2. **Request.** `pollDevice` in `ui/js/start/device.js` calls `invoke("device")`.
3. **Command.** `commands::device` in `src/commands.rs` runs `adb::device_status()` in the thread
   pool via `run_blocking`.
4. **adb.** `adb::device_status` in `src/adb.rs` runs `adb devices`. The adb program was looked
   up on the first call of `adb_path()` and cached. The output is evaluated:
   - adb can't be started → "adb not found …"
   - no device line → "No Thor found …"
   - more than one device → "More than one Android device found …"
   - status `unauthorized` → "Confirm the USB debugging prompt …"
   - status `device` → connected. The model name comes from `adb shell getprop ro.product.model`.
5. **Response.** The result `Device { connected, message }` becomes the JSON
   `{ "connected": true, "message": "AYN Thor" }`.
6. **Display.** `pollDevice` calls `renderDeviceStatus()` on every answer: the pill in the header
   shows "Connected: <model>" or "Not connected" (the reason from step 4 is in its tooltip), and
   the ThorBro next to it is awake (`thorbro-done.svg`) or asleep (`thorbro-wait-off.svg`). If
   `connected` changed, this follows:
   - connected: `loadPlaces(true)` → `invoke("places")` → `commands::places` → `adb::storages()`
     (internal storage and SD cards) and `library::find_libraries()` (one shell script per
     storage reads all `ROMs/*/systeminfo.txt`). The libraries end up in `AppState.libs` and in
     `S.libs`. Then the file manager opens the folder used last.
   - disconnected: the file list is replaced by the "No Thor connected" card.
   - In the Saves tab the game cards are re-checked as well.

## Example 2: Sorting a game in by drop

1. **Drop.** The user drags e.g. `Zelda [0100F2C0115B6000].nsp` onto the window. Tauri calls the
   `onDragDropEvent` handler in `ui/js/files/transfer.js` with `type: "drop"` and the local paths.
2. **Route.** If the import dialog is open, the path goes there (`S.importTarget`).
   Otherwise `incoming(paths)` is called.
3. **Classify.** `incoming` calls `invoke("classify", { paths, cwd, lib: 0, force: false })`.
4. **Command.** `commands::classify` takes the library from `AppState.libs` and builds an
   `Incoming` for each path with `incoming_item`:
   - `library::classify` → `classify_inner` tries, in order (same rules as the Android app's
     `Classifier.kt`):
     0. A 3DS `.cia` never gets a system (it is installed in Azahar, not loaded from ROMs).
     1. `guess_switch`: title ID in the name (`[…]`, `(…)` or `_…_`, application range only, see
        `emulators/ids.rs`). If it ends in `000` or the file is tagged `[BASE]`, it's a game.
        `800` means an update, anything else DLC (both → `switch/update`). A Switch file without
        title ID is not taken for a game: `ask_switch` is set and the user picks the target.
     2. `guess_by_header`: magic bytes at the start of the file (Switch, 3DS, GameCube, Wii,
        PS1/PS2/PSP ISO). A `CISO` header does not decide (PS2 and PSP both use .cso).
     3. `guess_by_extension`: which systems know the extension according to `systeminfo.txt`,
        sorted by `rank` (systems that have games first, then the `PREFERRED` list). Pictures,
        music, video and documents are never sorted by extension alone; program files are never sure.

     For folders the biggest file is examined; for zip/7z the biggest file inside the archive.
   - `targets_for` builds the list of target folders: ★ guessed system, other candidates, current
     folder, Switch updates, all systems A–Z.
   - For archives, `incoming_item` decides whether "Extract first" is suggested.
   - If nothing game-like is among the paths, the command returns an empty list. The UI then
     copies straight into the current folder.
5. **Dialog.** `sortDialog` in `transfer.js` shows one row per file (`buildSortRow`) with the
   target preselected. With several libraries you can switch at the top. That triggers
   `classify` again, this time with `force: true`.
6. **Copy.** Clicking "Copy" builds a job `{ src, dest, unpack, flatten, remote }` per row and
   calls `invoke("enqueue", { jobs })`.
7. **Queue.** `commands::enqueue` → `files::enqueue` appends the jobs to the `SharedQueue`
   (`Arc<Mutex<Queue>>`, comparable to `std::shared_ptr` plus a mutex). If no worker thread is
   running yet, one is started.
8. **Worker.** `files::worker` takes job after job (`next_job`):
   - Normal: `push_one` → `adb push`. The target name is made FAT-safe with `unpack::safe_name`.
     Meanwhile `wait_with_polling` asks the Thor every 0.7 s via `du` how much has arrived and
     sends `transfer` events.
   - With extraction: `unpack_job` extracts into a cache folder (`unpack::extract`) and pushes the
     contents.
9. **Done.** Afterwards the worker triggers the Android media scanner and sends a final
   `transfer` event with `busy: false`. `transfer.js` shows a toast, fetches the new game counts
   with `refresh_libs` and reloads the current folder if it was affected.

## Example 3: Syncing a save

Starting point: the game is registered in `~/.config/thor-save/games.json` with a PC folder and a
Thor folder. You last played on the Thor.

1. **Show status.** When the Saves tab opens, `loadGames()` (`ui/js/saves/saves.js`) calls
   `invoke("games")` and builds a `GameCard` per game. `card.refresh()` calls
   `invoke("game_status", { name, connected })`.
2. **Fingerprints.** `commands::game_status` → `saves::status` (`saves/sync.rs`):
   - `pc_snapshot` (`saves/snapshot.rs`) walks the PC folder and computes MD5, modification time
     and size per file.
   - `thor_snapshot` does the same on the Thor with **one** shell call (`md5sum` + `stat`). For
     private app folders (`/data/data/<package>`) the command is wrapped in `run-as <package>`
     via `adb::tcmd`.
   - `same()` compares the MD5 values. `newest()` returns the most recent modification time.
3. **Card.** `showSyncStatus` shows "● Thor is newer" and highlights the "💻 Continue on PC"
   button.
4. **Plan.** Clicking it → `startSync(card, "pc")` → `invoke("plan_sync", { name, target: "pc" })`
   → `saves::plan_sync`. Nothing is copied yet, it only evaluates: Is the source empty? Are both
   sides equal? Is the target newer (`dst_newer`)? If the target is the Thor, also: Is the
   emulator running right now (`thor_running_pkg` via `pidof`)?
5. **Confirm.** `syncConfirmText` turns that into the dialog text. If the target is newer, there
   is a red warning and "Cancel" is preselected.
6. **Sync.** After "Let's go", `runSync` calls `invoke("run_sync", { name, target, stopPkg })`
   → `saves::run_sync`:
   1. stop the emulator if needed (`stop_thor_pkg` → `am force-stop`)
   2. fresh snapshots of both sides
   3. **backup** of the target to `~/.local/share/thor-save/backups/<game>/<timestamp>-pc`
      (`transfer::backup_side`). Old backups are then deleted so that 15 remain
      (`prune_backups`).
   4. **copy** (`copy_thor_to_pc`): `transfer::pull_dir` fetches the Thor folder into a temporary
      folder (normally with `adb pull`, for private folders as a tar stream over
      `adb exec-out` + `run-as`). Then `util::mirror` makes the PC folder exactly the same, like
      `rsync --delete`.
   5. **verify:** a new snapshot of the target. If it doesn't match the source, there is an error
      with the path to the backup.

   In the other direction (`copy_pc_to_thor`), `transfer::push_dir` first pushes the folder into
   a staging folder next to the target (`<folder>.thor-save-neu`). Only at the very end does it
   swap it with the old folder. That way an interruption never leaves a half-copied save behind.
7. **End.** The UI shows "Done! Have fun on the PC 🎮" and calls `card.refresh()`. The card now
   shows "✓ Both in sync".

The same exists on the command line: `thorbro pc <game>` in `src/cli.rs` (`cli_sync`) uses
exactly the same functions `plan_sync` and `run_sync`.
