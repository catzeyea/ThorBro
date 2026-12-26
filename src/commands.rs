//! All Tauri commands: the functions the UI (`ui/*.js`) calls with `invoke("name", {...})`.
//!
//! Each `#[tauri::command]` function is registered in `main.rs` with `generate_handler!`.
//! Tauri converts the JSON arguments from JavaScript into Rust parameters (camelCase in JS,
//! snake_case here, e.g. `stopPkg` -> `stop_pkg`) and the return value back into JSON.
//! An `Err(String)` arrives in JavaScript as a rejected promise with that text.
//!
//! The commands are thin wrappers: the real work lives in `adb.rs`, `files.rs`, `library.rs`,
//! `saves/`, `stream.rs`, `pcstream/` and `unpack.rs`.

use crate::library::{self, Library};
use crate::{adb, art, catalog, emulators, esde_import, files, logcat, movelog, pcstream, protection, saves, scan, trash, settings, spacecheck, status, stream, systems, unpack, util};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, State};

/// Event name for progress texts during save scans / imports (`ui/js/saves-*.js` show them in a dialog).
const SAVE_STEP_EVENT: &str = "save-step";


/// Archives with more files than this are not suggested for extraction (probably not a game,
/// e.g. Switch firmware full of `.nca` files).
const MAX_FILES_TO_SUGGEST_UNPACK: usize = 4;

/// Where to start browsing if there is no game library.
const DEFAULT_START_PATH: &str = "/sdcard";

/// Global app state that Tauri hands to commands via `State<'_, AppState>`.
///
/// Created once in `main()` and registered with `.manage(state)`.
#[derive(Default)]
pub struct AppState {
    /// Game libraries found on the Thor (refreshed by `places` / `refresh_libs`).
    pub libs: Mutex<Vec<Library>>,
    /// Copy queue PC -> Thor.
    pub queue: files::SharedQueue,
    /// Running scrcpy windows.
    pub streams: stream::Streams,
    /// The running `adb logcat` of the "Thor log" dialog.
    pub log: logcat::SharedLog,
}

/// Result type of all commands. Errors are plain text for the UI.
type CmdResult<T> = Result<T, String>;

/// Runs blocking work (adb calls, file copies) on a background thread pool and waits for it
/// without blocking the UI thread.
///
/// This is an `async fn`: calling it returns a *future* (like `std::future` / a coroutine) that
/// Tauri's async runtime drives; `.await` suspends until the result is ready.
///
/// The generic bounds mean: `T` must be sendable to another thread (`Send`) and must not borrow
/// anything temporary (`'static`); `work` is a closure called exactly once (`FnOnce`).
async fn run_blocking<T: Send + 'static>(work: impl FnOnce() -> CmdResult<T> + Send + 'static) -> CmdResult<T> {
    // The outer `?` handles "the thread panicked", the inner `CmdResult` is returned as-is.
    tauri::async_runtime::spawn_blocking(work).await.map_err(|e| e.to_string())?
}

// --- Device & places ---------------------------------------------------------------------------

/// Is a Thor connected? Polled by the UI every few seconds.
#[tauri::command]
pub async fn device() -> CmdResult<adb::Device> {
    run_blocking(|| Ok(adb::device_status())).await
}

/// Remembers which adb device to use when several are attached (`None` = back to automatic).
#[tauri::command]
pub async fn device_choose(serial: Option<String>) -> CmdResult<adb::Device> {
    run_blocking(move || {
        let mut current = settings::load();
        current.adb_serial = serial.filter(|s| !s.trim().is_empty());
        settings::save(&current)?;
        Ok(adb::device_status())
    })
    .await
}

/// "Restart adb": stops and starts the adb server (fixes a device stuck in `authorizing`).
#[tauri::command]
pub async fn adb_restart() -> CmdResult<adb::Device> {
    run_blocking(|| {
        let out = adb::restart_server();
        if !out.ok && out.stdout.is_empty() {
            return Err(format!("Couldn't restart adb: {}", out.stderr.trim()));
        }
        Ok(adb::device_status())
    })
    .await
}

/// The remembered Wi-Fi address of the Thor (`None` = USB only).
#[tauri::command]
pub fn wifi_address() -> Option<String> {
    crate::wifi::remembered()
}

/// *Switch to Wi-Fi* (the Thor on USB): `adb tcpip`, then connect. Returns the address.
#[tauri::command]
pub async fn wifi_switch() -> CmdResult<String> {
    run_blocking(crate::wifi::switch_to_wifi).await
}

/// *Pair with code* (Android 11+ wireless debugging), then connect. Returns the address.
#[tauri::command]
pub async fn wifi_pair(pair_address: String, code: String, connect_address: String) -> CmdResult<String> {
    run_blocking(move || crate::wifi::pair(&pair_address, &code, &connect_address)).await
}

/// Connects to a typed address and remembers it.
#[tauri::command]
pub async fn wifi_connect(address: String) -> CmdResult<String> {
    run_blocking(move || crate::wifi::connect_to(&address)).await
}

/// Forgets the Wi-Fi address and disconnects it.
#[tauri::command]
pub async fn wifi_forget() -> CmdResult<()> {
    run_blocking(crate::wifi::forget).await
}

/// Battery, storage, SD card, CPU, RAM and temperature for the Start page (one adb call).
/// Polled by the UI only while the Start page is open and a Thor is connected.
#[tauri::command]
pub async fn thor_status() -> CmdResult<status::ThorStatus> {
    run_blocking(status::read).await
}

/// One entry of the location drop-down in the file manager.
#[derive(Serialize)]
pub struct Place {
    label: String,
    path: String,
    games: bool,
}

/// Answer of `places`.
#[derive(Serialize)]
pub struct Places {
    places: Vec<Place>,
    libs: Vec<Library>,
    /// Folder to open first.
    start: String,
}

/// Lists storages and game libraries for the location drop-down.
///
/// `restore`: start in the last opened folder instead of the main game library.
/// `State<'_, AppState>`: Tauri injects the shared state; `'_` lets the compiler pick the lifetime.
#[tauri::command]
pub async fn places(state: State<'_, AppState>, restore: bool) -> CmdResult<Places> {
    let (stores, libs) = run_blocking(|| {
        let stores = adb::storages();
        let libs = library::find_libraries(&stores, &settings::load());
        Ok((stores, libs))
    })
    .await?;
    *state.libs.lock().unwrap() = libs.clone();

    let library_places = libs.iter().map(|lib| Place { label: format!("Games – {}", lib.label), path: lib.path.clone(), games: true });
    let storage_places = stores.into_iter().map(|(label, path)| Place { label, path, games: false });
    let places: Vec<Place> = library_places.chain(storage_places).collect();

    let default_start = libs.first().map(|lib| lib.path.clone()).unwrap_or_else(|| DEFAULT_START_PATH.into());
    let start = if restore { files::load_last().unwrap_or(default_start) } else { default_start };
    Ok(Places { places, libs, start })
}

/// Re-reads the game libraries (after a copy, game counts change).
#[tauri::command]
pub async fn refresh_libs(state: State<'_, AppState>) -> CmdResult<Vec<Library>> {
    let libs = run_blocking(|| Ok(library::find_libraries(&adb::storages(), &settings::load()))).await?;
    *state.libs.lock().unwrap() = libs.clone();
    Ok(libs)
}

// --- Library settings --------------------------------------------------------------------------

/// Adds a Thor folder as game library ("Set games folder"). The UI reloads the places afterwards.
#[tauri::command]
pub fn add_library(path: String) -> CmdResult<()> {
    let path = settings::clean_path(&path)?;
    let mut config = settings::load();
    if !config.libraries.contains(&path) {
        config.libraries.push(path);
    }
    settings::save(&config)
}

/// Removes a game library that the user added (the folder itself stays untouched).
#[tauri::command]
pub fn remove_library(path: String) -> CmdResult<()> {
    let path = settings::clean_path(&path)?;
    let mut config = settings::load();
    config.libraries.retain(|library| *library != path);
    settings::save(&config)
}

/// "Import ES-DE info", step 1: what would be written into the games folder `path` (writes nothing).
#[tauri::command]
pub async fn esde_preview(path: String) -> CmdResult<Vec<esde_import::PlanItem>> {
    run_blocking(move || esde_import::preview(&path)).await
}

/// "Import ES-DE info", step 2: writes the confirmed systeminfo.txt files / renames folders.
/// The UI reloads the places afterwards, so renamed folders and new systems show up.
#[tauri::command]
pub async fn esde_import(request: esde_import::ImportRequest) -> CmdResult<Vec<esde_import::ImportResult>> {
    run_blocking(move || esde_import::apply(&request)).await
}

/// "Create game folders" (no ES-DE on the Thor): `<library>/<system>` with a systeminfo.txt each.
/// Refused where nothing may be put (Android/, ThorBro/). The UI reloads the places afterwards.
#[tauri::command]
pub async fn create_game_folders(state: State<'_, AppState>, library: String, systems: Vec<String>) -> CmdResult<Vec<esde_import::ImportResult>> {
    let guard = guard(&state);
    run_blocking(move || {
        if let Some(why) = guard.paste_refusal(&library) {
            return Err(why);
        }
        esde_import::create_library(&library, &systems)
    })
    .await
}

/// Systems ticked at first in "Create game folders".
#[tauri::command]
pub fn common_systems() -> Vec<&'static str> {
    esde_import::COMMON_SYSTEMS.to_vec()
}

/// All systems the user can pick for a folder ThorBro doesn't recognize.
#[tauri::command]
pub fn known_systems() -> Vec<systems::KnownSystem> {
    systems::KNOWN.to_vec()
}

/// Sets the system of a folder by hand (`system` = None: back to automatic detection).
#[tauri::command]
pub fn set_folder_system(path: String, system: Option<String>) -> CmdResult<()> {
    let path = settings::clean_path(&path)?;
    let mut config = settings::load();
    match system {
        Some(id) if systems::by_id(&id).is_some() => {
            config.folder_systems.insert(path, id);
        }
        Some(id) => return Err(format!("Unknown system: {id}")),
        None => {
            config.folder_systems.remove(&path);
        }
    }
    settings::save(&config)
}

// --- Pinned folders ----------------------------------------------------------------------------

/// The pinned Thor folders, in pin order (stored in settings.json, no adb needed).
#[tauri::command]
pub fn pins() -> Vec<settings::Pin> {
    settings::load().pins
}

/// Pins the Thor folder `path` on the storage `storage` (root path, e.g. `/sdcard`).
/// Returns the new list. Fails with a short message when the cap (`settings::MAX_PINS`) is reached.
#[tauri::command]
pub fn add_pin(storage: String, path: String) -> CmdResult<Vec<settings::Pin>> {
    let pin = settings::Pin::new(&storage, &path)?;
    let mut config = settings::load();
    settings::add_pin(&mut config, pin)?;
    settings::save(&config)?;
    Ok(config.pins)
}

/// Unpins a folder (the folder itself stays untouched). Returns the new list.
#[tauri::command]
pub fn remove_pin(storage: String, path: String) -> CmdResult<Vec<settings::Pin>> {
    let pin = settings::Pin::new(&storage, &path)?;
    let mut config = settings::load();
    settings::remove_pin(&mut config, &pin);
    settings::save(&config)?;
    Ok(config.pins)
}

/// Which of the pinned folders `paths` still exist on the Thor (one `true`/`false` per path).
#[tauri::command]
pub async fn pins_found(paths: Vec<String>) -> CmdResult<Vec<bool>> {
    run_blocking(move || files::dirs_exist(&paths)).await
}

// --- Default scan folder (issue #123) ----------------------------------------------------------

/// What the UI needs about the scan folders: the chosen folder per storage and the start option.
#[derive(Serialize)]
pub struct ScanDefaults {
    folders: std::collections::BTreeMap<String, String>,
    start_in_scan: bool,
}

/// The chosen default scan folders (settings.json, no adb needed).
#[tauri::command]
pub fn scan_defaults() -> ScanDefaults {
    let config = settings::load();
    ScanDefaults { folders: config.default_scan, start_in_scan: config.files_start_in_scan }
}

/// Makes `path` the default scan folder of `storage`; returns all defaults.
#[tauri::command]
pub fn set_default_scan(storage: String, path: String) -> CmdResult<ScanDefaults> {
    let mut config = settings::load();
    settings::set_default_scan(&mut config, &storage, &path)?;
    settings::save(&config)?;
    Ok(ScanDefaults { folders: config.default_scan, start_in_scan: config.files_start_in_scan })
}

/// "Open Files in the default scan folder at start" on or off.
#[tauri::command]
pub fn set_start_in_scan(on: bool) -> CmdResult<()> {
    let mut config = settings::load();
    config.files_start_in_scan = on;
    settings::save(&config)
}

/// The folder a scan of `storage` should use right now: the chosen default if it still exists on
/// the Thor, else the storage's `Download` folder (also when the default was trashed or renamed).
#[tauri::command]
pub async fn resolve_scan_folder(storage: String) -> CmdResult<String> {
    run_blocking(move || {
        let config = settings::load();
        let chosen = settings::default_scan_for(&config, &storage);
        let fallback = format!("{}/Download", storage.trim_end_matches('/'));
        if chosen == fallback {
            return Ok(chosen);
        }
        Ok(match files::dirs_exist(std::slice::from_ref(&chosen)) {
            Ok(found) if found.first() == Some(&true) => chosen,
            Ok(_) => fallback,
            Err(_) => chosen, // Thor can't be asked: let the scan report the problem
        })
    })
    .await
}

// --- File manager ------------------------------------------------------------------------------

/// Lists a Thor folder.
///
/// `move` in `move || ...` makes the closure take ownership of `path`, which is required
/// because it runs on another thread.
#[tauri::command]
pub async fn list_dir(path: String) -> CmdResult<Vec<files::Entry>> {
    run_blocking(move || files::listdir(&path)).await
}

/// Finds files and folders below `root` whose name contains `query` (Files search, "Sub folders").
#[tauri::command]
pub async fn search_files(root: String, query: String) -> CmdResult<files::Found> {
    run_blocking(move || files::search(&root, &query)).await
}

/// Remembers the folder the file manager shows, for the next start. Separate from `list_dir`,
/// because the UI also lists folders in the background (cache refresh) and only it knows which
/// folder is the current one.
#[tauri::command]
pub fn remember_dir(path: String) {
    files::save_last(&path);
}

/// Properties dialog: quick facts about `paths` (`props.rs`), read-only.
#[tauri::command]
pub async fn properties(paths: Vec<String>) -> CmdResult<crate::props::Properties> {
    run_blocking(move || crate::props::properties(&paths)).await
}

/// Properties dialog: the summed size and item counts of `paths` (can take a while for big folders).
#[tauri::command]
pub async fn folder_totals(paths: Vec<String>) -> CmdResult<crate::props::Totals> {
    run_blocking(move || Ok(crate::props::folder_totals(&paths))).await
}

/// Moves entries into `dest` (one storage, plain `mv`). One result per entry.
#[tauri::command]
pub async fn move_paths(state: State<'_, AppState>, sources: Vec<String>, dest: String, log: Option<String>, confirmed: Option<bool>) -> CmdResult<Vec<files::ItemResult>> {
    let guard = guard(&state).confirmed(confirmed.unwrap_or(false));
    run_blocking(move || {
        // A move to another storage copies first: refuse early when it can't fit (spacecheck.rs).
        let no_room = spacecheck::check_moves(&sources, &dest);
        Ok(guarded_batch(
            &sources,
            |src| guard.move_refusal(src, &dest).or_else(|| no_room.clone().filter(|_| spacecheck::crosses_storage(src, &dest))),
            |allowed| files::move_paths(allowed, &dest, log.as_deref()),
        ))
    })
    .await
}

/// Starts the undo log of a move or copy batch on the Thor (`movelog.rs`). Returns its path, which
/// the UI hands to `move_paths` and the copy jobs, and later to `undo_batch`.
#[tauri::command]
pub async fn begin_batch(op: String, folder: String, target: String) -> CmdResult<String> {
    run_blocking(move || movelog::begin(&op, &folder, &target)).await
}

/// The last moves and copies, newest first (the batch logs on the Thor, shared with the Thor app).
#[tauri::command]
pub async fn move_history(limit: Option<usize>) -> CmdResult<Vec<movelog::HistoryItem>> {
    run_blocking(move || movelog::history(limit.unwrap_or(movelog::HISTORY_MAX))).await
}

/// Undoes the batch of the undo log `log`.
#[tauri::command]
pub async fn undo_batch(state: State<'_, AppState>, log: String) -> CmdResult<movelog::UndoResult> {
    // The batch was confirmed by the user when it was made, so undoing it may touch emulator folders too.
    let guard = guard(&state).confirmed(true);
    run_blocking(move || movelog::undo(&log, &guard)).await
}

/// Scans the folder `folder` on the Thor for games (`scan.rs`): a preview, nothing is moved.
/// Files are sorted into the main library (the one with the most games).
#[tauri::command]
pub async fn scan_folder(state: State<'_, AppState>, folder: String) -> CmdResult<scan::ScanResult> {
    let guard = guard(&state);
    let lib = state.libs.lock().unwrap().first().cloned();
    run_blocking(move || scan::scan(&folder, lib.as_ref(), &guard)).await
}

/// Names of the new, finished game files in `folder` (the scan's games, updates, DLC and Switch
/// questions). Read-only, for the opt-in "Watch for new games"; nothing moves.
#[tauri::command]
pub async fn watch_new_games(state: State<'_, AppState>, folder: String) -> CmdResult<Vec<String>> {
    let guard = guard(&state);
    let lib = state.libs.lock().unwrap().first().cloned();
    run_blocking(move || Ok(scan::new_game_names(&scan::scan(&folder, lib.as_ref(), &guard)?))).await
}

/// One file of a scan to move: from `path` into the folder `target`.
#[derive(serde::Deserialize)]
pub struct ScanMove {
    path: String,
    target: String,
}

/// What `scan_move` did: the undo log of the whole scan and one result per file, in order.
#[derive(Serialize)]
pub struct ScanMoved {
    log: Option<String>,
    results: Vec<files::ItemResult>,
}

/// Moves the files of a scan into their folders (created if missing), all in one undo log, so
/// Ctrl+Z puts the whole scan back.
#[tauri::command]
pub async fn scan_move(state: State<'_, AppState>, folder: String, moves: Vec<ScanMove>) -> CmdResult<ScanMoved> {
    let guard = guard(&state);
    run_blocking(move || {
        let log = movelog::begin("move", &folder, &folder);
        if let Err(why) = &log {
            eprintln!("{why}");
        }
        let log = log.ok();
        // Targets in the order they first appear; each one is a single `move_paths` batch.
        let mut targets: Vec<&str> = Vec::new();
        for item in &moves {
            if !targets.contains(&item.target.as_str()) {
                targets.push(&item.target);
            }
        }
        let mut done: Vec<files::ItemResult> = Vec::new();
        for target in targets {
            let sources: Vec<String> = moves.iter().filter(|item| item.target == target).map(|item| item.path.clone()).collect();
            let made = guard.paste_refusal(target).map_or_else(|| files::mkdir(target), Err);
            if let Err(why) = made {
                done.extend(sources.into_iter().map(|path| files::ItemResult { path, error: Some(why.clone()), target: None }));
                continue;
            }
            let no_room = spacecheck::check_moves(&sources, target);
            done.extend(guarded_batch(&sources, |src| guard.move_refusal(src, target).or_else(|| no_room.clone().filter(|_| spacecheck::crosses_storage(src, target))), |allowed| files::move_paths(allowed, target, log.as_deref())));
        }
        // Back in the order of `moves`.
        let results = moves
            .iter()
            .filter_map(|item| done.iter().position(|result| result.path == item.path).map(|at| done.swap_remove(at)))
            .collect();
        Ok(ScanMoved { log, results })
    })
    .await
}

// --- Thor log (logcat.rs) ----------------------------------------------------------------------

/// Starts (or restarts) `adb logcat` with a lowest `level` (V, D, I, W, E, F) and optionally only
/// the app `package`.
#[tauri::command]
pub async fn log_start(state: State<'_, AppState>, level: String, package: Option<String>) -> CmdResult<()> {
    let log = state.log.clone();
    run_blocking(move || logcat::start(&log, &level, package.as_deref())).await
}

#[tauri::command]
pub fn log_stop(state: State<'_, AppState>) {
    logcat::stop(&state.log);
}

/// Log lines after line number `since`.
#[tauri::command]
pub fn log_read(state: State<'_, AppState>, since: u64) -> logcat::Chunk {
    logcat::read(&state.log, since)
}

/// First-run setup: is adb / scrcpy there, does Windows report a USB driver problem?
#[tauri::command]
pub async fn setup_check() -> CmdResult<crate::toolsetup::Check> {
    run_blocking(|| Ok(crate::toolsetup::check())).await
}

/// Downloads `adb` (Android platform-tools) or `scrcpy` into ThorBro's own tools folder.
#[tauri::command]
pub async fn setup_download(tool: String) -> CmdResult<crate::toolsetup::ToolInfo> {
    run_blocking(move || crate::toolsetup::download(&tool)).await
}

/// ES-DE media sync: the PC folder (if found) and the Thor's `downloaded_media` folders.
#[tauri::command]
pub async fn media_defaults() -> CmdResult<crate::media::Defaults> {
    run_blocking(|| Ok(crate::media::defaults())).await
}

/// The size estimate of the media sync per media type. Nothing is copied.
#[tauri::command]
pub async fn media_plan(state: State<'_, AppState>, pc_root: String, thor_root: String) -> CmdResult<crate::media::Plan> {
    let libs: Vec<String> = state.libs.lock().unwrap().iter().map(|lib| lib.path.clone()).collect();
    run_blocking(move || crate::media::plan(&pc_root, &thor_root, &libs)).await
}

/// Copies the chosen media types to the Thor through the copy queue (progress and Cancel as usual).
#[tauri::command]
pub async fn media_start(app: AppHandle, state: State<'_, AppState>, pc_root: String, thor_root: String, types: Vec<String>) -> CmdResult<usize> {
    let libs: Vec<String> = state.libs.lock().unwrap().iter().map(|lib| lib.path.clone()).collect();
    let jobs = run_blocking(move || crate::media::jobs(&pc_root, &thor_root, &libs, &types)).await?;
    let count = jobs.len();
    files::enqueue(app, state.queue.clone(), jobs);
    Ok(count)
}

/// Back up / restore the Thor setup (`saves/setup.rs`): folders that could go into a backup.
#[tauri::command]
pub async fn setup_candidates() -> CmdResult<Vec<saves::setup::Candidate>> {
    run_blocking(saves::setup::candidates).await
}

/// Existing setup backups on the PC, newest first.
#[tauri::command]
pub fn setup_backups() -> Vec<saves::setup::BackupFile> {
    saves::setup::list_backups()
}

/// Creates one dated zip with the ticked folders (ids from `setup_candidates`).
#[tauri::command]
pub async fn setup_backup(ids: Vec<String>) -> CmdResult<saves::setup::BackupFile> {
    run_blocking(move || saves::setup::backup(&ids)).await
}

/// What restoring `archive` would change (nothing is written).
#[tauri::command]
pub async fn setup_preview(archive: String) -> CmdResult<Vec<saves::setup::ItemPreview>> {
    run_blocking(move || saves::setup::preview(Path::new(&archive))).await
}

/// Restores the ticked folders of `archive`, after a safety backup. Returns the safety backup's path.
#[tauri::command]
pub async fn setup_restore(archive: String, ids: Vec<String>) -> CmdResult<String> {
    run_blocking(move || saves::setup::restore(Path::new(&archive), &ids)).await
}

/// Start page: does each installed emulator have its keys / firmware / BIOS (`bioscheck.rs`)?
/// Looks only, never copies or downloads anything.
#[tauri::command]
pub async fn bios_check() -> CmdResult<Vec<crate::bioscheck::ConsoleCheck>> {
    run_blocking(crate::bioscheck::check).await
}

/// Library cleanup: sizes per console, duplicates, broken archives and junk in a games folder
/// (`cleanup.rs`). Only reports; the UI moves what the user ticks to the Trash.
#[tauri::command]
pub async fn cleanup_scan(root: String) -> CmdResult<crate::cleanup::Report> {
    run_blocking(move || crate::cleanup::scan(&root)).await
}

/// "Copy debug info": the text block for bug reports (`debuginfo.rs`). `errors` are the UI's recent
/// error messages; personal paths and the device serial are stripped.
#[tauri::command]
pub async fn debug_info(state: State<'_, AppState>, errors: Vec<String>) -> CmdResult<String> {
    let libraries: Vec<String> = state.libs.lock().unwrap().iter().map(|lib| lib.path.clone()).collect();
    run_blocking(move || {
        let device = adb::device_status();
        Ok(crate::debuginfo::collect(device.connected, &device.message, device.wireless, &libraries, &errors))
    })
    .await
}

/// Every known emulator with installed / missing, version and the save location ThorBro found
/// (`emuoverview.rs`), for the Start card.
#[tauri::command]
pub async fn emulator_overview() -> CmdResult<Vec<crate::emuoverview::Row>> {
    run_blocking(crate::emuoverview::overview).await
}

/// "Save log to PC": writes the buffered lines to `path`. Returns the number of lines.
#[tauri::command]
pub fn log_save(state: State<'_, AppState>, path: String) -> CmdResult<usize> {
    logcat::save(&state.log, &path)
}

/// The Thor app's own log files, newest first.
#[tauri::command]
pub async fn app_logs() -> CmdResult<Vec<(String, u64)>> {
    run_blocking(|| Ok(logcat::app_logs())).await
}

/// One of the Thor app's log files as text.
#[tauri::command]
pub async fn app_log(name: String) -> CmdResult<String> {
    run_blocking(move || logcat::app_log(&name)).await
}

/// The protection rules (`protection.rs`) with the libraries found so far.
fn guard(state: &State<'_, AppState>) -> protection::Guard<'static> {
    let libraries = state.libs.lock().unwrap().iter().map(|lib| lib.path.clone()).collect();
    protection::Guard::on_thor(libraries)
}

/// Warnings the user should confirm before an action: what can go wrong when `sources` are taken
/// away (`takes_away`: move, delete, rename) or things are put into `dest`. Empty: nothing to ask.
#[tauri::command]
pub async fn protection_warnings(state: State<'_, AppState>, sources: Vec<String>, dest: Option<String>, takes_away: bool) -> CmdResult<Vec<String>> {
    let guard = guard(&state);
    run_blocking(move || Ok(guard.warnings(&sources, dest.as_deref(), takes_away))).await
}

/// Runs `run` for the paths `refusal` allows and returns one result per path, in order; refused
/// paths get their reason as error and are not touched.
fn guarded_batch(
    paths: &[String],
    refusal: impl Fn(&str) -> Option<String>,
    run: impl FnOnce(&[String]) -> Vec<files::ItemResult>,
) -> Vec<files::ItemResult> {
    let refusals: Vec<Option<String>> = paths.iter().map(|path| refusal(path)).collect();
    let allowed: Vec<String> = paths.iter().zip(&refusals).filter(|(_, refused)| refused.is_none()).map(|(path, _)| path.clone()).collect();
    let mut done = run(&allowed).into_iter();
    paths
        .iter()
        .zip(refusals)
        .map(|(path, refused)| match refused {
            Some(why) => files::ItemResult { path: path.clone(), error: Some(format!("{}: {why}", adb::posix_basename(path))), target: None },
            None => done.next().unwrap_or(files::ItemResult { path: path.clone(), error: Some("no answer".into()), target: None }),
        })
        .collect()
}

/// Deletes entries. One result per entry.
#[tauri::command]
pub async fn delete_paths(state: State<'_, AppState>, paths: Vec<String>, confirmed: Option<bool>) -> CmdResult<Vec<files::ItemResult>> {
    let guard = guard(&state).confirmed(confirmed.unwrap_or(false));
    run_blocking(move || Ok(guarded_batch(&paths, |path| guard.cut_refusal(path), files::delete_paths))).await
}

/// Moves entries into the Trash of their storage (`trash.rs`). One result per entry.
#[tauri::command]
pub async fn trash_paths(state: State<'_, AppState>, paths: Vec<String>, confirmed: Option<bool>) -> CmdResult<Vec<files::ItemResult>> {
    let guard = guard(&state).confirmed(confirmed.unwrap_or(false));
    run_blocking(move || Ok(trash::move_in(&paths, &guard))).await
}

/// Everything in the Trash of every storage, newest first.
#[tauri::command]
pub async fn trash_list() -> CmdResult<Vec<trash::TrashItem>> {
    run_blocking(move || {
        let roots: Vec<String> = adb::storages().into_iter().map(|(_, root)| root).collect();
        Ok(trash::list(&roots))
    })
    .await
}

/// Puts a Trash item back (or into `to`). `Err` carries `needs_location` when the saved place
/// can't be used and the UI should offer another folder.
#[tauri::command]
pub async fn trash_restore(state: State<'_, AppState>, path: String, to: Option<String>) -> Result<String, trash::RestoreError> {
    let guard = guard(&state);
    tauri::async_runtime::spawn_blocking(move || trash::restore(&path, to.as_deref(), &guard))
        .await
        .unwrap_or_else(|e| Err(trash::RestoreError { reason: e.to_string(), needs_location: false }))
}

/// Deletes Trash items for good. One result per item.
#[tauri::command]
pub async fn trash_delete(paths: Vec<String>) -> CmdResult<Vec<files::ItemResult>> {
    run_blocking(move || Ok(trash::delete(&paths))).await
}

#[tauri::command]
pub async fn make_dir(state: State<'_, AppState>, path: String, confirmed: Option<bool>) -> CmdResult<()> {
    let guard = guard(&state).confirmed(confirmed.unwrap_or(false));
    run_blocking(move || {
        if let Some(why) = guard.paste_refusal(adb::posix_dirname(path.trim_end_matches('/'))) {
            return Err(why);
        }
        files::mkdir(&path)
    })
    .await
}

#[tauri::command]
pub async fn rename(state: State<'_, AppState>, from: String, to: String, confirmed: Option<bool>) -> CmdResult<()> {
    let guard = guard(&state).confirmed(confirmed.unwrap_or(false));
    run_blocking(move || {
        if let Some(why) = guard.cut_refusal(&from) {
            return Err(why);
        }
        files::rename(&from, &to)
    })
    .await
}

#[tauri::command]
pub async fn delete(state: State<'_, AppState>, path: String, confirmed: Option<bool>) -> CmdResult<()> {
    let guard = guard(&state).confirmed(confirmed.unwrap_or(false));
    run_blocking(move || {
        if let Some(why) = guard.cut_refusal(&path) {
            return Err(why);
        }
        files::delete(&path)
    })
    .await
}

/// Sizes in bytes of Thor files/folders (`null` = unknown), in the order of `paths`.
#[tauri::command]
pub async fn remote_sizes(paths: Vec<String>) -> CmdResult<Vec<Option<u64>>> {
    run_blocking(move || Ok(files::remote_sizes(&paths))).await
}

/// Which of `paths` still exist on the Thor (one `true`/`false` per path).
#[tauri::command]
pub async fn paths_exist(paths: Vec<String>) -> CmdResult<Vec<bool>> {
    run_blocking(move || files::paths_exist(&paths)).await
}

/// Total size in bytes of local files/folders (the drop card shows it while files are dragged
/// in from the PC). Unreadable paths count as 0.
#[tauri::command]
pub async fn local_sizes(paths: Vec<String>) -> CmdResult<u64> {
    run_blocking(move || Ok(paths.iter().map(|path| files::size_of(Path::new(path))).sum())).await
}

// --- Drop & sorting ----------------------------------------------------------------------------

/// One possible destination folder in the "Where should it go?" dialog.
#[derive(Serialize)]
pub struct Target {
    label: String,
    path: String,
}

/// A dropped file with the guessed system and all possible targets.
#[derive(Serialize)]
pub struct Incoming {
    path: String,
    name: String,
    dir: bool,
    size: String,
    guess: library::Guess,
    targets: Vec<Target>,
    /// Index into `targets` that is preselected.
    selected: usize,
    /// Is an archive (zip, 7z, rar …).
    archive: bool,
    /// Suggestion: extract before copying.
    unpack: bool,
}

/// All destination folders for a dropped file, best first, without duplicates:
/// guessed system (★), other candidate systems, current folder, Switch updates, all systems A–Z.
fn targets_for(lib: &Library, guess: &library::Guess, cwd: &str) -> Vec<Target> {
    let mut targets: Vec<Target> = Vec::new();
    // A closure that captures `targets` mutably. While it exists, `targets` can only be changed
    // through it (Rust's borrowing rules prevent two simultaneous writers).
    let mut add = |label: String, path: String| {
        if !targets.iter().any(|target| target.path == path) {
            targets.push(Target { label, path });
        }
    };
    if let Some(system) = &guess.system {
        let (extra, path) = if guess.sub.is_empty() {
            (String::new(), format!("{}/{system}", lib.path))
        } else {
            (format!(" / {}", guess.sub), format!("{}/{system}/{}", lib.path, guess.sub))
        };
        add(format!("★ {}{extra}  ({system}{extra})", lib.full(system)), path);
    }
    for candidate in &guess.candidates {
        add(format!("{}  ({candidate})", lib.full(candidate)), format!("{}/{candidate}", lib.path));
    }
    add(format!("Current folder  ({cwd})"), cwd.to_string());
    if let Some(switch) = lib.folder_for("switch") {
        add(format!("Nintendo Switch / update  ({switch}/update, Updates & DLC)"), format!("{}/{switch}/update", lib.path));
    }
    let mut all_systems: Vec<&String> = lib.systems.keys().collect();
    all_systems.sort_by_key(|name| lib.full(name).to_lowercase());
    for system in all_systems {
        add(format!("{}  ({system})", lib.full(system)), format!("{}/{system}", lib.path));
    }
    targets
}

/// Examines one dropped path: guess, targets, preselection and extraction suggestion.
fn incoming_item(path: &str, lib: &Library, cwd: &str) -> Incoming {
    let path_buf = PathBuf::from(path);
    let guess = library::classify(&path_buf, lib);
    let targets = targets_for(lib, &guess, cwd);
    let archive = unpack::is_archive(&path_buf);
    // Only suggest extracting if there's a single game inside that the emulator can't read
    // packed. Many files (e.g. Switch firmware full of .nca) = not a game.
    let few_files = unpack::file_count(&path_buf).is_none_or(|count| count <= MAX_FILES_TO_SUGGEST_UNPACK);
    let unpack = archive && guess.system.is_some() && !guess.packed_ok && few_files;
    // Recognized game: the ★ target (index 0). Otherwise: the current folder.
    let selected = if guess.system.is_some() {
        0
    } else {
        targets.iter().position(|target| target.path == cwd).unwrap_or(0)
    };
    Incoming {
        name: path_buf.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or(path.to_string()),
        dir: path_buf.is_dir(),
        size: util::human(files::size_of(&path_buf)),
        path: path.to_string(),
        guess,
        targets,
        selected,
        archive,
        unpack,
    }
}

/// Examines dropped files. An empty list means "no game among them", so the UI copies
/// straight into the current folder. `force` returns the list anyway (library switch in the dialog).
/// Without any library the list is empty too; the UI checks that case itself and asks first.
///
/// `lib` is an index into the libraries; out of range falls back to the first one.
#[tauri::command]
pub async fn classify(state: State<'_, AppState>, paths: Vec<String>, cwd: String, lib: usize, force: bool) -> CmdResult<Vec<Incoming>> {
    let libs = state.libs.lock().unwrap().clone();
    run_blocking(move || {
        let Some(lib) = libs.get(lib).or(libs.first()) else { return Ok(vec![]) };
        let items: Vec<Incoming> = paths.iter().map(|path| incoming_item(path, lib, &cwd)).collect();
        let nothing_game_like = items.iter().all(|item| item.guess.system.is_none() && !item.archive);
        if !force && nothing_game_like {
            return Ok(vec![]);
        }
        Ok(items)
    })
    .await
}

/// Adds copy jobs to the queue. Progress arrives as `transfer` events.
#[tauri::command]
///
/// Copies and moves *on* the Thor are checked against the protection rules first (`protection.rs`):
/// refused jobs are left out and their reasons returned, for the UI to show.
pub async fn enqueue(app: AppHandle, state: State<'_, AppState>, jobs: Vec<files::Job>, confirmed: Option<bool>) -> CmdResult<Vec<String>> {
    let guard = guard(&state).confirmed(confirmed.unwrap_or(false));
    let queue = state.queue.clone();
    run_blocking(move || {
        let mut refused = Vec::new();
        let jobs: Vec<files::Job> = jobs
            .into_iter()
            .filter(|job| {
                if !job.thor_copy {
                    return true;
                }
                let why = if job.move_after { guard.move_refusal(&job.src, &job.dest) } else { guard.paste_refusal(&job.dest) };
                match why {
                    Some(why) => {
                        refused.push(format!("{}: {why}", adb::posix_basename(&job.src)));
                        false
                    }
                    None => true,
                }
            })
            .collect();
        // Free space and the FAT32 file size limit of the target storage (spacecheck.rs). Saving to
        // the PC needs nothing here, and a move inside one storage is only a rename.
        let needs_room = |job: &files::Job| !job.pull && !(job.thor_copy && job.move_after && spacecheck::storage_root(&job.src) == spacecheck::storage_root(&job.dest));
        let checked: Vec<(String, spacecheck::Source)> = jobs
            .iter()
            .filter(|job| needs_room(job))
            .map(|job| (job.dest.clone(), spacecheck::Source { path: &job.src, on_thor: job.thor_copy || job.remote, known_bytes: if job.merge { job.bytes } else { 0 } }))
            .collect();
        let mut answers = spacecheck::check_jobs(&checked).into_iter();
        let jobs: Vec<files::Job> = jobs
            .into_iter()
            .filter(|job| {
                if !needs_room(job) {
                    return true;
                }
                match answers.next().flatten() {
                    Some(why) => {
                        if !why.is_empty() {
                            refused.push(why);
                        }
                        false
                    }
                    None => true,
                }
            })
            .collect();
        files::enqueue(app, queue, jobs);
        Ok(refused)
    })
    .await
}

/// Cancels the running copy job; `clear_queue` also drops all waiting jobs.
/// Returns `false` if nothing was running.
#[tauri::command]
pub fn cancel_transfer(state: State<'_, AppState>, clear_queue: bool) -> bool {
    files::cancel(&state.queue, clear_queue)
}

// --- Saves -------------------------------------------------------------------------------------

/// All configured games. Entries from before Update 9 get their emulator tagged first
/// (`saves::migrate_games`, keeps a backup of the old games.json).
#[tauri::command]
pub fn games() -> saves::Games {
    if let Err(e) = saves::migrate_games(&emulators::load()) {
        eprintln!("games.json migration: {e}");
    }
    saves::load_games()
}

/// Save state of both sides for one game card.
#[tauri::command]
pub async fn game_status(name: String, connected: bool) -> CmdResult<saves::Status> {
    run_blocking(move || Ok(saves::status(&saves::get_game(&name)?, connected))).await
}

/// What a sync towards `target` (`"pc"` / `"thor"`) would do.
#[tauri::command]
pub async fn plan_sync(name: String, target: String) -> CmdResult<saves::Plan> {
    run_blocking(move || Ok(saves::plan_sync(&saves::get_game(&name)?, &target))).await
}

/// Both PS2 memory cards of entry `name` (PC and, if connected, Thor) with the games on them.
#[derive(Serialize)]
pub struct Ps2Cards {
    pc: Option<saves::Ps2Card>,
    thor: Option<saves::Ps2Card>,
}

/// Reads the PS2 memory cards of a card entry (the Thor card is fetched first).
#[tauri::command]
pub async fn ps2_cards(name: String, connected: bool) -> CmdResult<Ps2Cards> {
    run_blocking(move || {
        let cfg = saves::get_game(&name)?;
        if !saves::is_ps2_card(&cfg) {
            return Err("This save isn't a PS2 memory card".into());
        }
        let pc = cfg.pc.as_deref().map(|path| saves::read_card("pc", Some(path)));
        let thor = cfg.thor.as_deref().filter(|_| connected).map(|path| saves::read_card("thor", Some(path)));
        Ok(Ps2Cards { pc, thor })
    })
    .await
}

/// Performs the sync. Returns the backup folder, if a backup was made.
#[tauri::command]
pub async fn run_sync(name: String, target: String, stop_pkg: Option<String>) -> CmdResult<Option<String>> {
    run_blocking(move || {
        let backup = saves::run_sync(&name, &saves::get_game(&name)?, &target, stop_pkg.as_deref())?;
        if let Err(e) = saves::mark_synced(&name) {
            eprintln!("couldn't note the sync time: {e}");
        }
        Ok(backup)
    })
    .await
}

/// Answer of `scan_game`: candidates on both sides plus the AI suggestion.
#[derive(Serialize)]
pub struct Found {
    pc: Vec<saves::Cand>,
    thor: Vec<saves::Cand>,
    ai: saves::AiPick,
}

/// Searches PC and Thor for save folders of a new game and asks the AI to pick.
/// Progress texts are sent as `save-step` events.
#[tauri::command]
pub async fn scan_game(app: AppHandle, name: String) -> CmdResult<Found> {
    run_blocking(move || {
        let step = |text: &str| {
            let _ = app.emit(SAVE_STEP_EVENT, text.to_string());
        };
        step("Searching the PC …");
        let pc = saves::scan_pc(&name);
        step("Searching the Thor …");
        let thor = saves::scan_thor(&name);
        step(if util::which("claude").is_some() { "The AI is picking the matching folders …" } else { "Almost done …" });
        let ai = saves::ai_pick(&name, &pc, &thor);
        Ok(Found { pc, thor, ai })
    })
    .await
}

/// Quick look into a folder (`side` = `"pc"` / `"thor"`) for the review dialog.
#[tauri::command]
pub async fn peek(side: String, path: String) -> CmdResult<saves::SnapInfo> {
    run_blocking(move || Ok(saves::info(&saves::snapshot(&side, Some(&path))))).await
}

/// Adds or updates a game in games.json (the "search all folders" flow). Other fields of an
/// existing entry are kept; a changed Thor folder is tagged with its emulator again.
#[tauri::command]
pub fn save_game(name: String, pc: Option<String>, thor: Option<String>) -> CmdResult<()> {
    let mut games = saves::load_games();
    let mut cfg = games.remove(&name).unwrap_or_default();
    if cfg.thor != thor {
        cfg.emulator = None;
        cfg.title_id = None;
    }
    cfg.pc = pc;
    cfg.thor = thor;
    games.insert(name, cfg);
    saves::tag_games(&mut games, &emulators::load());
    saves::save_games(&games)
}

/// Removes a game from games.json (the saves themselves stay untouched).
#[tauri::command]
pub fn remove_game(name: String) -> CmdResult<()> {
    let mut games = saves::load_games();
    games.remove(&name);
    saves::save_games(&games)
}

// --- Emulators, game catalog, covers (Update 9) ------------------------------------------------

/// One emulator profile for the UI (chips, "+ Add emulator", write guard on the cards).
#[derive(Serialize)]
pub struct ProfileSummary {
    id: String,
    name: String,
    package: String,
    console: String,
    write: bool,
    write_note: Option<String>,
    source: &'static str,
    /// Saves are single files with this extension (`.sav`), `None` = save folders.
    file_ext: Option<String>,
}

/// Answer of `emulator_profiles`.
#[derive(Serialize)]
pub struct ProfilesAnswer {
    profiles: Vec<ProfileSummary>,
    errors: Vec<emulators::ProfileError>,
    /// Where the user's own profiles go.
    user_dir: String,
}

/// All usable emulator profiles (built-in + the user's) and the reasons for skipped ones. No adb.
#[tauri::command]
pub fn emulator_profiles() -> ProfilesAnswer {
    let profiles = emulators::load();
    ProfilesAnswer {
        profiles: profiles
            .list
            .iter()
            .map(|loaded| ProfileSummary {
                id: loaded.profile.id.clone(),
                name: loaded.profile.name.clone(),
                package: loaded.profile.package.clone(),
                console: loaded.profile.console.clone(),
                write: loaded.profile.saves.write,
                write_note: loaded.profile.write_block(),
                source: loaded.source,
                file_ext: loaded.profile.saves.file_ext.clone(),
            })
            .collect(),
        errors: profiles.errors,
        user_dir: emulators::user_dir().map(|dir| dir.to_string_lossy().into_owned()).unwrap_or_default(),
    }
}

/// Opens the folder for the user's own profiles (created if missing).
#[tauri::command]
pub fn open_profiles_dir() -> CmdResult<()> {
    let dir = emulators::user_dir().ok_or("No config folder on this system")?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    util::open_in_os(&dir)
}

/// The game catalog for Start and "Add a game save": consoles, games with covers, installed
/// emulators and their saves (several adb calls, about a second).
#[tauri::command]
pub async fn game_catalog(state: State<'_, AppState>) -> CmdResult<catalog::Catalog> {
    let libs = state.libs.lock().unwrap().clone();
    run_blocking(move || {
        let libs = if libs.is_empty() { library::find_libraries(&adb::storages(), &settings::load()) } else { libs };
        Ok(catalog::build(&libs))
    })
    .await
}

/// Copies covers from the Thor into the PC cache. One `true` per item that is cached now.
#[tauri::command]
pub async fn fetch_art(items: Vec<art::FetchItem>) -> CmdResult<Vec<bool>> {
    run_blocking(move || Ok(art::fetch(&items))).await
}

/// Thumbnails for the Files grid: copies the pictures into the cover cache, one key (or `None`) each.
#[tauri::command]
pub async fn thumbnails(pictures: Vec<art::Picture>) -> CmdResult<Vec<Option<String>>> {
    run_blocking(move || Ok(art::thumbnails(&pictures))).await
}

/// The save folder of a game in one emulator, checked again right now (step 2 of the dialog).
#[tauri::command]
pub async fn find_save(emulator: String, title_id: String) -> CmdResult<Option<catalog::SaveEntry>> {
    run_blocking(move || {
        let profiles = emulators::load();
        let profile = profiles.by_id(&emulator).ok_or_else(|| format!("Unknown emulator: {emulator}"))?;
        Ok(catalog::find_save(profile, &title_id))
    })
    .await
}

/// "Wrong folder? Browse": folders with files below the emulator's data folder, save folders first.
#[tauri::command]
pub async fn browse_emulator(emulator: String) -> CmdResult<Vec<saves::Cand>> {
    run_blocking(move || {
        let profiles = emulators::load();
        let profile = profiles.by_id(&emulator).ok_or_else(|| format!("Unknown emulator: {emulator}"))?;
        let resolved = emulators::thor::resolve(profile);
        if let Some(error) = &resolved.error {
            return Err(error.clone());
        }
        let save_root = resolved.save_root();
        Ok(emulators::thor::browse_dirs(&resolved)
            .into_iter()
            .map(|(path, files, mtime)| saves::Cand {
                note: if save_root.as_ref().is_some_and(|root| path.starts_with(&format!("{root}/"))) { "[save folder]".into() } else { String::new() },
                matched: false,
                when: util::when(mtime),
                path,
                mtime,
                files,
            })
            .collect())
    })
    .await
}

/// Adds the save of `title` in `emulator` (Thor folder `thor`) as a new entry. Returns its key.
/// One entry per game and emulator; the same save twice is refused.
#[tauri::command]
pub fn add_save(title: String, emulator: String, title_id: String, thor: String) -> CmdResult<String> {
    let profiles = emulators::load();
    let profile = profiles.by_id(&emulator).ok_or_else(|| format!("Unknown emulator: {emulator}"))?;
    let title = title.trim();
    if title.is_empty() || title.chars().count() > 200 {
        return Err("The game needs a name".into());
    }
    if !catalog::title_id_fits(profile, &title_id) {
        return Err(format!("{title_id} isn't a {} title ID", profile.console));
    }
    let title_id = profile.saves.title_id.normalize(&title_id).ok_or_else(|| format!("{title_id} isn't a {} title ID", profile.console))?;
    let thor = emulators::normalize_thor_path(&thor);
    if !emulators::is_allowed_thor_path(&thor) {
        return Err(format!("ThorBro doesn't use {thor} as a save folder"));
    }
    let mut games = saves::load_games();
    let same_save = games.iter().find(|(_, cfg)| {
        cfg.thor.as_deref().map(emulators::normalize_thor_path).as_deref() == Some(thor.as_str())
            || (cfg.emulator.as_deref() == Some(emulator.as_str()) && cfg.title_id.as_deref() == Some(title_id.as_str()))
    });
    if let Some((name, cfg)) = same_save {
        return Err(format!("This save is already in your list as “{}”.", cfg.title.as_deref().unwrap_or(name)));
    }
    let base_key = format!("{title} ({})", profile.name);
    let mut key = base_key.clone();
    let mut counter = 1;
    while games.contains_key(&key) {
        counter += 1;
        key = format!("{base_key} {counter}");
    }
    games.insert(
        key.clone(),
        saves::GameCfg { pc: None, thor: Some(thor), emulator: Some(emulator), title: Some(title.to_string()), title_id: Some(title_id), last_sync: None },
    );
    saves::save_games(&games)?;
    Ok(key)
}

/// Sets (or clears with `None`) the PC or Thor folder of an existing entry.
#[tauri::command]
pub fn set_save_folder(name: String, side: String, path: Option<String>) -> CmdResult<()> {
    let mut games = saves::load_games();
    let cfg = games.get_mut(&name).ok_or_else(|| format!("Game “{name}” doesn't exist"))?;
    match side.as_str() {
        "pc" => cfg.pc = path.filter(|path| !path.trim().is_empty()),
        "thor" => {
            let path = path.map(|path| emulators::normalize_thor_path(&path));
            if let Some(path) = &path {
                if !path.starts_with('/') {
                    return Err(format!("{path} isn't a Thor path"));
                }
            }
            cfg.thor = path;
        }
        _ => return Err(format!("Unknown side: {side}")),
    }
    saves::save_games(&games)
}

/// PC folders that may hold the save of entry `name`. Folders named like the game's title ID
/// (Switch: `01007EF00011E000`, 3DS, Wii U and Wii: `000ee000`) come first, marked `[title ID]`.
#[tauri::command]
pub async fn scan_pc_for(name: String) -> CmdResult<Vec<saves::Cand>> {
    run_blocking(move || {
        let cfg = saves::get_game(&name)?;
        let title = cfg.title.clone().unwrap_or_else(|| name.clone());
        let found = saves::scan_pc(&title);
        let Some(title_id) = cfg.title_id.as_deref().map(str::to_lowercase) else { return Ok(found) };
        let low = title_id[title_id.len().saturating_sub(8)..].to_string();
        let wanted: Vec<&str> = if ["00040000", "00050000", "00010000"].iter().any(|high| title_id.starts_with(high)) { vec![title_id.as_str(), low.as_str()] } else { vec![title_id.as_str()] };
        let (mut hits, rest): (Vec<saves::Cand>, Vec<saves::Cand>) = found
            .into_iter()
            .partition(|cand| cand.path.to_lowercase().split(['/', '\\']).any(|part| wanted.contains(&part)));
        for hit in &mut hits {
            hit.note = "[title ID]".into();
        }
        hits.extend(rest);
        Ok(hits)
    })
    .await
}

/// Opens the backup folder of a game. `false` if there are no backups yet.
#[tauri::command]
pub fn open_backups(name: String) -> CmdResult<bool> {
    let dir = saves::backups_root().join(saves::slug(&name));
    if !dir.is_dir() {
        return Ok(false);
    }
    util::open_in_os(&dir).map(|_| true)
}

/// The backups of a game, for "Restore backup …".
#[tauri::command]
pub async fn list_backups(name: String, connected: bool) -> CmdResult<saves::Backups> {
    run_blocking(move || Ok(saves::list_backups(&name, &saves::get_game(&name)?, connected))).await
}

/// Writes the backup `id` back to its side. Returns the backup of the replaced state, if any.
#[tauri::command]
pub async fn restore_backup(name: String, id: String, stop_pkg: Option<String>) -> CmdResult<Option<String>> {
    run_blocking(move || saves::restore_backup(&name, &saves::get_game(&name)?, &id, stop_pkg.as_deref())).await
}

/// Searches the Thor for save packages to import.
#[tauri::command]
pub async fn scan_thor_sources(name: String) -> CmdResult<Vec<saves::Cand>> {
    run_blocking(move || Ok(saves::scan_thor_sources(&name))).await
}

/// Step 1 of importing: fetch, extract, clean, suggest the save folder.
#[tauri::command]
pub async fn prepare_import(name: String, source: String, from_thor: bool) -> CmdResult<saves::Prepared> {
    run_blocking(move || saves::prepare_import(&name, &source, from_thor)).await
}

/// Rates a folder of the package that the user picked.
#[tauri::command]
pub async fn check_root(name: String, content: String, root: String) -> CmdResult<saves::RootCheck> {
    run_blocking(move || saves::check_root(&name, &content, &root)).await
}

/// Step 2 of importing: write the save to the chosen sides. Progress as `save-step` events.
#[tauri::command]
pub async fn do_import(app: AppHandle, name: String, root: String, targets: Vec<String>, merge: bool) -> CmdResult<()> {
    run_blocking(move || {
        let step = |text: &str| {
            let _ = app.emit(SAVE_STEP_EVENT, text.to_string());
        };
        saves::import_save(&name, Path::new(&root), &targets, merge, &step)
    })
    .await
}

/// Deletes an import work folder. Only folders we created (`<state dir>/import-*`) are touched,
/// so a manipulated path from the UI can't delete anything else.
#[tauri::command]
pub fn cleanup_import(work: String) {
    let path = PathBuf::from(&work);
    let is_our_import_dir = path.starts_with(saves::state_dir())
        && path.file_name().is_some_and(|name| name.to_string_lossy().starts_with("import-"));
    if is_our_import_dir {
        let _ = std::fs::remove_dir_all(path);
    }
}

#[tauri::command]
pub fn is_dir(path: String) -> bool {
    Path::new(&path).is_dir()
}

/// Writes a message from the UI to stderr (JavaScript errors end up here).
#[tauri::command]
pub fn log(msg: String) {
    eprintln!("[ui] {msg}");
}

// --- Stream ------------------------------------------------------------------------------------

/// One display in the Stream tab: what scrcpy reported, a label and the last used options.
#[derive(Serialize)]
pub struct StreamDisplay {
    #[serde(flatten)]
    display: stream::Display,
    label: String,
    options: stream::StreamOptions,
}

/// Asks scrcpy which displays it can mirror (`scrcpy --list-displays`, takes about a second).
#[tauri::command]
pub async fn stream_displays(state: State<'_, AppState>) -> CmdResult<Vec<StreamDisplay>> {
    let displays = run_blocking(stream::list_displays).await?;
    let ids: Vec<u32> = displays.iter().map(|display| display.id).collect();
    state.streams.set_detected(ids.clone());
    let saved = settings::load().stream;
    Ok(displays
        .into_iter()
        .map(|display| StreamDisplay {
            label: stream::display_label(display.id, &ids),
            options: saved.get(&display.id).copied().unwrap_or_default(),
            display,
        })
        .collect())
}

/// One entry of `stream_start_displays`: a display id and the options to start it with.
#[derive(serde::Deserialize)]
pub struct StreamRequest {
    id: u32,
    options: stream::StreamOptions,
}

/// Starts one scrcpy window per requested display and remembers the options per display in
/// `settings.json`. A display that fails to start shows up in `failures` of the result, the
/// others keep running.
#[tauri::command]
pub fn stream_start_displays(state: State<'_, AppState>, displays: Vec<StreamRequest>) -> CmdResult<stream::StreamStatus> {
    let mut requests = Vec::with_capacity(displays.len());
    for request in displays {
        requests.push((request.id, request.options.validate()?));
    }
    let mut config = settings::load();
    for (id, options) in &requests {
        config.stream.insert(*id, *options);
    }
    // Not being able to remember the options is no reason to refuse mirroring.
    if let Err(e) = settings::save(&config) {
        eprintln!("couldn't save the stream options: {e}");
    }
    state.streams.start_many(&requests)
}

/// Quick start with the fixed display ids (`which` = `"both"`, `"top"`, `"bottom"`) and default
/// the chosen quality preset. If a screen fails, it is listed in `failures` of the result.
#[tauri::command]
pub fn stream_start(state: State<'_, AppState>, which: String, quality: Option<stream::StreamQuality>, keyboard: bool, controller: bool, mouse: bool) -> CmdResult<stream::StreamStatus> {
    // The error text is part of the status (failures), so it isn't returned twice.
    let _ = state.streams.start(&which, quality.unwrap_or_default(), keyboard, controller, mouse);
    Ok(state.streams.status())
}

/// The saved controller remapping and the names of the connected controllers (Stream tab).
#[tauri::command]
pub async fn stream_pad_get() -> CmdResult<serde_json::Value> {
    let (backend, controllers) = run_blocking(|| Ok(crate::padmap::controllers())).await?;
    Ok(serde_json::json!({ "map": settings::load().pad_map, "controllers": controllers, "sdl": backend, "buttons": crate::padmap::BUTTONS }))
}

/// Saves the controller remapping; it applies to streams started afterwards.
#[tauri::command]
pub fn stream_pad_set(map: crate::padmap::PadMap) -> CmdResult<()> {
    map.validate()?;
    let mut saved = settings::load();
    saved.pad_map = map;
    settings::save(&saved)?;
    Ok(())
}

/// Closes the window of one display.
#[tauri::command]
pub fn stream_stop_display(state: State<'_, AppState>, display: u32) -> stream::StreamStatus {
    state.streams.stop_display(display);
    state.streams.status()
}

/// Closes all mirroring windows.
#[tauri::command]
pub fn stream_stop(state: State<'_, AppState>) {
    state.streams.stop();
}

/// Which displays are mirrored right now and which streams failed.
#[tauri::command]
pub fn stream_status(state: State<'_, AppState>) -> stream::StreamStatus {
    state.streams.status()
}

// --- Stream PC games (Sunshine on the PC, Moonlight on the Thor) -------------------------------

/// Sunshine status (service, `/serverinfo`) and the PC's LAN / Tailscale addresses. Read-only.
#[tauri::command]
pub async fn pc_stream_detect() -> CmdResult<pcstream::PcStatus> {
    run_blocking(|| Ok(pcstream::detect())).await
}

/// Newer versions of this app and of the Thor app (`connected`: also ask the Thor), from the
/// release or the nightly channel. A hint; `install_update` does the nightly install.
#[tauri::command]
pub async fn check_updates(connected: bool, channel: Option<crate::update::Channel>) -> CmdResult<crate::update::Updates> {
    run_blocking(move || Ok(crate::update::check(connected, channel.unwrap_or_default()))).await
}

/// Downloads a nightly file of ThorBro (PC installer) or of the Thor app (APK, installed with
/// adb) and installs it. The UI only calls this when nothing is being copied or synced.
#[tauri::command]
pub async fn install_update(url: String, thor: bool) -> CmdResult<String> {
    run_blocking(move || crate::update::install(&url, thor)).await
}

/// Opens a release page of ThorBro or the Thor app in the browser (nothing else).
#[tauri::command]
pub fn open_release(url: String) -> CmdResult<()> {
    let ours = ["https://github.com/catzeyea/ThorBro/releases/", "https://github.com/catzeyea/ThorBroAndroid/releases/"];
    if !ours.iter().any(|prefix| url.starts_with(prefix)) {
        return Err(format!("Not a ThorBro release page: {url}"));
    }
    pcstream::open_url(&url)
}

/// Opens a section of the user guide (docs/GUIDE.md on GitHub) in the browser. `anchor` is the
/// heading anchor, e.g. "4-sync-saves"; only plain anchors are accepted (`update::guide_url`).
#[tauri::command]
pub fn open_guide(anchor: String) -> CmdResult<()> {
    pcstream::open_url(&crate::update::guide_url(&anchor)?)
}

/// Opens one of the official pages from `pcstream::LINKS` (by id) in the browser.
#[tauri::command]
pub fn pc_stream_open_link(id: String) -> CmdResult<()> {
    let url = pcstream::link_url(&id).ok_or_else(|| format!("Unknown link: {id}"))?;
    pcstream::open_url(url)
}

/// Opens Sunshine's own web UI (https://localhost:<admin port>) in the browser.
#[tauri::command]
pub fn pc_stream_open_web_ui() -> CmdResult<()> {
    let port = pcstream::sunshine::admin_port(pcstream::sunshine::configured_port());
    pcstream::open_url(&format!("https://localhost:{port}"))
}

/// Is the Thor connected, and are Moonlight and Tailscale installed on it? Read-only (adb).
#[tauri::command]
pub async fn pc_stream_thor_apps() -> CmdResult<pcstream::thor::ThorApps> {
    run_blocking(|| Ok(pcstream::thor::thor_apps())).await
}

/// Admin API port of the local Sunshine (from sunshine.conf).
fn sunshine_admin_port() -> u16 {
    pcstream::sunshine::admin_port(pcstream::sunshine::configured_port())
}

/// Is a Sunshine login stored, and does it work? Never returns the password.
#[tauri::command]
pub async fn pc_stream_login_status() -> CmdResult<pcstream::admin::LoginStatus> {
    run_blocking(|| Ok(pcstream::admin::login_status(sunshine_admin_port()))).await
}

/// Tests an existing Sunshine login and stores it in the OS keychain if it works.
#[tauri::command]
pub async fn pc_stream_save_login(username: String, password: String) -> CmdResult<pcstream::admin::LoginStatus> {
    run_blocking(move || pcstream::admin::save_login(sunshine_admin_port(), &pcstream::admin::Login { username, password })).await
}

/// Removes the stored Sunshine login from the keychain.
#[tauri::command]
pub async fn pc_stream_forget_login() -> CmdResult<()> {
    run_blocking(pcstream::admin::forget_login).await
}

/// Creates a new Sunshine web UI login with `sunshine --creds` (replaces an existing one) and
/// stores it in the keychain. Only called after the user confirmed it in the UI.
#[tauri::command]
pub async fn pc_stream_create_login(username: String, password: String) -> CmdResult<String> {
    run_blocking(move || pcstream::admin::create_login(&pcstream::admin::Login { username, password })).await
}

/// Restarts the Sunshine user service (Linux only). Ends a running stream.
#[tauri::command]
pub async fn pc_stream_restart_sunshine() -> CmdResult<()> {
    run_blocking(pcstream::admin::restart_service).await
}

/// Moonlight clients waiting for a PIN (`GET /api/pin`); `supported: false` on old Sunshine.
#[tauri::command]
pub async fn pc_stream_pairings() -> CmdResult<pcstream::admin::Pairings> {
    run_blocking(|| pcstream::admin::pending_pairings(sunshine_admin_port())).await
}

/// Sends the PIN Moonlight shows on the Thor (`POST /api/pin`). Waits until Moonlight finished
/// the handshake; returns whether pairing worked. `pairing_id` is None for old Sunshine versions.
#[tauri::command]
pub async fn pc_stream_submit_pin(pairing_id: Option<String>, pin: String, name: String) -> CmdResult<bool> {
    run_blocking(move || pcstream::admin::submit_pin(sunshine_admin_port(), pairing_id.as_deref(), &pin, &name)).await
}

/// Sunshine's app names (`GET /api/apps`).
#[tauri::command]
pub async fn pc_stream_apps() -> CmdResult<Vec<String>> {
    run_blocking(|| pcstream::admin::app_names(sunshine_admin_port())).await
}

/// Scans the PC's game library (Steam) and marks games Sunshine already has.
#[tauri::command]
pub async fn pc_stream_scan_library() -> CmdResult<Vec<pcstream::games::LibraryGame>> {
    run_blocking(|| {
        let apps = pcstream::admin::app_names(sunshine_admin_port()).unwrap_or_default();
        Ok(pcstream::games::scan(&apps))
    })
    .await
}

/// Adds the picked Steam games (app ids) as Sunshine apps. Returns how many were added.
#[tauri::command]
pub async fn pc_stream_add_games(games: Vec<pcstream::games::LibraryGame>) -> CmdResult<usize> {
    run_blocking(move || {
        let port = sunshine_admin_port();
        let existing = pcstream::admin::app_names(port)?;
        let mut added = 0;
        for game in games.iter().filter(|g| g.source == "Steam") {
            if existing.iter().any(|app| app.trim().eq_ignore_ascii_case(game.name.trim())) {
                continue;
            }
            let command = pcstream::games::steam_launch_command(&game.id)?;
            pcstream::admin::add_app(port, &game.name, &command)?;
            added += 1;
        }
        Ok(added)
    })
    .await
}

/// "Play on Thor": starts the Sunshine app `app_name` in Moonlight on the Thor (adb, Moonlight's
/// `ShortcutTrampoline`). `display`: experimental, a display id from the screen detection.
#[tauri::command]
pub async fn pc_stream_play(app_name: String, display: Option<u32>) -> CmdResult<pcstream::thor::PlayResult> {
    run_blocking(move || pcstream::thor::play(&app_name, display)).await
}

/// The stream profile JSON for the ThorBro app on the Thor (`docs/STREAM-PROFILE.md`). No credentials.
#[tauri::command]
pub async fn pc_stream_profile() -> CmdResult<pcstream::ProfileAnswer> {
    run_blocking(pcstream::stream_profile).await
}

/// "Send to Thor app": builds the stream profile and hands it to the ThorBro app on the Thor with
/// `am start ... --es profile_b64 <base64>` (adb). Only says that Android got it; whether the app
/// accepted it is shown in the app.
#[tauri::command]
pub async fn pc_stream_send_profile() -> CmdResult<pcstream::thor::SendProfileResult> {
    run_blocking(pcstream::thor::send_profile).await
}

/// Looks for ThorBro Thors on the local network (mDNS, a few seconds).
#[tauri::command]
pub async fn lansend_discover() -> CmdResult<Vec<crate::lansend::Found>> {
    run_blocking(|| crate::lansend::discover(std::time::Duration::from_secs(4))).await
}

/// Checks the address and the pairing code of a Thor's receive server.
#[tauri::command]
pub async fn lansend_check(addr: String, code: String) -> CmdResult<crate::lansend::Checked> {
    run_blocking(move || crate::lansend::check(&addr, &code)).await
}

/// Sends files and folders to the Thor over Wi-Fi; progress goes out as `lansend-progress` events.
#[tauri::command]
pub async fn lansend_send(app: AppHandle, addr: String, code: String, paths: Vec<String>, dir: String) -> CmdResult<crate::lansend::Sent> {
    run_blocking(move || {
        let items = crate::lansend::plan(&paths, &dir);
        if items.is_empty() {
            return Err("There is nothing to send.".to_string());
        }
        crate::lansend::send(&addr, &code, &items, |p| {
            let _ = app.emit("lansend-progress", p);
        })
    })
    .await
}

/// Compares the PC saves with the save backups on the Thor app (which side is newer).
#[tauri::command]
pub async fn wifi_saves_compare(addr: String, code: String) -> CmdResult<Vec<saves::wifi::Row>> {
    run_blocking(move || saves::wifi::compare(&addr, &code)).await
}

/// Takes the Thor app's backup into the PC save (the old PC save is backed up first). Returns the backup folder.
#[tauri::command]
pub async fn wifi_saves_pull(name: String, addr: String, code: String, id: String) -> CmdResult<String> {
    run_blocking(move || saves::wifi::pull(&name, &addr, &code, &id)).await
}

/// Sends the PC save to the Thor app as a new backup (nothing is overwritten on the Thor).
#[tauri::command]
pub async fn wifi_saves_push(name: String, addr: String, code: String, id: String) -> CmdResult<()> {
    run_blocking(move || saves::wifi::push(&name, &addr, &code, &id)).await
}

/// Stops a running Wi-Fi send after the current chunk.
#[tauri::command]
pub fn lansend_cancel() {
    crate::lansend::cancel();
}

/// Pictures and recordings in the Thor's screenshot and screen recording folders, newest first.
#[tauri::command]
pub async fn shots_list() -> CmdResult<Vec<crate::shots::Shot>> {
    run_blocking(|| Ok(crate::shots::list())).await
}

/// Physical screen ids for "Take screenshot" (empty when the Thor doesn't tell).
#[tauri::command]
pub async fn shots_displays() -> CmdResult<Vec<String>> {
    run_blocking(|| Ok(crate::shots::displays())).await
}

/// Takes a screenshot on the Thor (`display` = physical id, `None` = default screen); returns its path.
#[tauri::command]
pub async fn shots_take(display: Option<String>) -> CmdResult<String> {
    run_blocking(move || crate::shots::take(display.as_deref())).await
}

/// Compares a games folder on the PC with one on the Thor, per console (nothing is copied).
#[tauri::command]
pub async fn compare_plan(pc_root: String, thor_root: String) -> CmdResult<crate::compare::Report> {
    run_blocking(move || crate::compare::compare(&pc_root, &thor_root)).await
}
