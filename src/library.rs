//! Finds game libraries (ES-DE `ROMs` folders) on the Thor and guesses which system a dropped
//! file belongs to.
//!
//! Which file extension belongs to which system is read from ES-DE's `systeminfo.txt` files on
//! the Thor. On top of that come header checks (magic bytes) and the title ID in Switch file names.
//!
//! Folders without `systeminfo.txt` (not created by ES-DE, e.g. `Wii`) are identified by their
//! name via `systems.rs`, or by a system the user picked by hand (stored in `settings.rs`).
//! Libraries the user added in the settings are treated exactly like auto-detected ones.
//!
//! Used by `commands.rs`: `places` / `refresh_libs` call `find_libraries`, `classify` calls
//! `classify` for every dropped file. Talks to the Thor through `adb.rs`.

use crate::adb::{sh, shell_quote};
use crate::emulators::ids::{self, SwitchKind};
use crate::settings::Settings;
use crate::systems as known_systems;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

/// For ambiguous extensions, systems that already contain games win, then this order.
const PREFERRED: &[&str] = &[
    "switch", "n3ds", "nds", "ps2", "psp", "psx", "gc", "wii", "wiiu", "gba", "gbc", "gb", "n64",
    "snes", "nes", "megadrive", "genesis", "dreamcast", "saturn", "ps3", "psvita",
];

/// Rank for systems that are not in `PREFERRED` (sorted after all preferred ones).
const NOT_PREFERRED: usize = 999;

/// Archive types we can look into to find out what game is inside.
const ARCHIVES: &[&str] = &[".zip", ".7z", ".rar"];

/// Extensions of Switch game/update files.
const SWITCH_EXTS: [&str; 4] = [".nsp", ".xci", ".nsz", ".xcz"];

/// 3DS install files. They are installed in the emulator (Azahar), not loaded from the ROMs
/// folder, and updates and DLC are `.cia` files too, so they never get a system.
const CIA: &str = ".cia";

/// Pictures, music, video and documents are never sorted by their extension alone (ES-DE's
/// pico8 lists .png, so every screenshot would be offered as a PICO-8 game; several tape systems
/// list .wav). A Switch title ID or a file header still decides first.
const MEDIA_EXTS: &[&str] = &[
    ".png", ".jpg", ".jpeg", ".gif", ".bmp", ".webp", ".heic",
    ".mp3", ".ogg", ".flac", ".m4a", ".opus", ".wav",
    ".mp4", ".mkv", ".webm", ".avi", ".mov",
    ".pdf", ".html", ".htm", ".doc", ".docx",
];

/// PICO-8 carts are PNG files named `<game>.p8.png`: those are still sorted by extension.
const PICO8_CART: &str = ".p8.png";

/// Program files can fit a system (DOS, PC ports) but are never a sure guess.
const PROGRAM_EXTS: &[&str] = &[".exe", ".bat", ".com", ".sh", ".desktop", ".lnk"];

/// Reason of a Switch file without title ID: game, update or DLC can't be told from it, so the
/// sort dialog asks (same text as the Android app's `Classifier.ASK_REASON`).
pub const ASK_SWITCH_REASON: &str = "Switch file without title ID: game, update or DLC?";

/// Number of bytes read from the start of a file for header detection.
pub(crate) const HEADER_SIZE: usize = 0x200;

/// Offset and size of the ISO 9660 "primary volume descriptor" (identifies CD/DVD images).
pub(crate) const ISO_PVD_OFFSET: u64 = 0x8000;
pub(crate) const ISO_PVD_SIZE: usize = 0x40;

/// PlayStation ISOs bigger than this are PS2 games (DVD), smaller ones PS1 (CD).
const PS2_MIN_ISO_SIZE: u64 = 800 * 1024 * 1024;

/// If more systems than this accept an extension and none has games yet, we don't guess.
const MAX_UNSURE_CANDIDATES: usize = 5;

/// Marker lines in the output of the shell script in `list_library`.
const MARKER_PREFIX: &str = "@@";

/// One system folder inside a library (e.g. `ROMs/snes`), as described by its `systeminfo.txt`.
///
/// `#[derive(...)]` lets the compiler generate code: `Serialize` = JSON conversion for the UI,
/// `Clone` = `.clone()` deep copy, `Default` = an "all empty / zero" constructor.
#[derive(Serialize, Clone, Default)]
pub struct System {
    /// Canonical system id (ES-DE folder name, e.g. "wii" for a folder called "Wii").
    /// Empty if the system is unknown.
    pub id: String,
    /// Where the system info comes from: "systeminfo", "name" (folder name matched a known
    /// system), "manual" (picked by the user) or "" (unknown).
    pub origin: &'static str,
    /// Display name, e.g. "Nintendo SNES (Super Nintendo)". May be empty.
    pub full: String,
    /// Supported extensions, lowercase with dot.
    pub exts: BTreeSet<String>,
    /// Number of entries (games) in the folder.
    pub count: u32,
}

/// A game library: an ES-DE `ROMs` folder on one storage, or a folder the user added.
#[derive(Serialize, Clone)]
pub struct Library {
    pub path: String,
    pub label: String,
    /// System folder name (e.g. "snes") -> info. `BTreeMap` is a sorted map like `std::map`.
    pub systems: BTreeMap<String, System>,
    /// Total number of games over all systems.
    pub total: u32,
    /// Added by the user in the settings (can be removed again in the UI).
    pub custom: bool,
}

impl Library {
    /// The folder that holds the system with canonical id `id` (e.g. "wii" -> "Wii").
    /// A folder named exactly like the id wins.
    pub fn folder_for(&self, id: &str) -> Option<&str> {
        let exact = self.systems.get_key_value(id).filter(|(_, system)| system.id == id);
        exact
            .or_else(|| self.systems.iter().find(|(_, system)| system.id == id))
            .map(|(folder, _)| folder.as_str())
    }

    /// Display name of a system, or its folder name if it has none.
    pub fn full(&self, name: &str) -> String {
        match self.systems.get(name) {
            // `Some(s) if ...` = match only when the guard condition is true as well.
            Some(system) if !system.full.is_empty() => system.full.clone(),
            _ => name.to_string(),
        }
    }
}

/// Looks for a `ROMs` folder on every storage, adds the library folders from the settings and
/// reads the systems of all of them.
///
/// `stores` are `(label, root path)` pairs from `adb::storages()`. The result is sorted by number
/// of games (largest first), so the "main" library is at index 0.
pub fn find_libraries(stores: &[(String, String)], settings: &Settings) -> Vec<Library> {
    let mut libraries: Vec<Library> = Vec::new();
    for (label, root) in stores {
        let library_path = format!("{root}/ROMs");
        if let Some(library) = auto_library(&library_path, label, list_library(&library_path, settings)) {
            libraries.push(library);
        }
    }
    for path in &settings.libraries {
        if libraries.iter().any(|library| &library.path == path) {
            continue;
        }
        // The user picked this folder on purpose, so it is listed even without system folders
        // yet. It is skipped only if it doesn't exist (anymore).
        if let Some(systems) = list_library(path, settings) {
            libraries.push(make_library(path.clone(), path.clone(), systems, true));
        }
    }
    libraries.sort_by_key(|library| std::cmp::Reverse(library.total));
    libraries
}

/// An auto-detected `ROMs` folder counts as library as soon as it has at least one sub folder,
/// even if all of them are empty and have no `systeminfo.txt` (e.g. hand-made `wii` and `ps2`).
fn auto_library(path: &str, label: &str, systems: Option<BTreeMap<String, System>>) -> Option<Library> {
    let systems = systems.filter(|systems| !systems.is_empty())?;
    Some(make_library(path.to_string(), label.to_string(), systems, false))
}

fn make_library(path: String, label: String, systems: BTreeMap<String, System>, custom: bool) -> Library {
    let total = systems.values().map(|system| system.count).sum();
    Library { path, label, systems, total, custom }
}

/// Fills in `id`, `origin`, name and extensions of every system folder.
///
/// Folders with a `systeminfo.txt` keep its data. For all others: a system picked by the user
/// wins, then the folder name is looked up in the list of known systems. If both fail, the
/// system stays unknown and the UI offers to pick one.
fn resolve_systems(library_path: &str, systems: &mut BTreeMap<String, System>, settings: &Settings) {
    for (folder, system) in systems.iter_mut() {
        if !system.full.is_empty() || !system.exts.is_empty() {
            system.id = folder.clone();
            system.origin = "systeminfo";
            continue;
        }
        let manual = settings.folder_systems.get(&format!("{library_path}/{folder}")).and_then(|id| known_systems::by_id(id));
        let (known, origin) = match manual {
            Some(known) => (Some(known), "manual"),
            None => (known_systems::by_folder_name(folder), "name"),
        };
        if let Some(known) = known {
            system.id = known.id.to_string();
            system.origin = origin;
            system.full = known.full.to_string();
            system.exts = known.exts.split_whitespace().map(String::from).collect();
        }
    }
}

/// Reads all systems of one library with a single adb call.
/// Returns `None` if the folder doesn't exist.
///
/// The shell script prints three sections, separated by marker lines:
/// - `@@DIRS`   – the system folders (`ls -1p`, folders end with `/`)
/// - `@@INFO`   – name and extensions from every `systeminfo.txt` (via `grep -A1`)
/// - `@@COUNTS` – number of entries per system folder (`uniq -c`)
fn list_library(library_path: &str, settings: &Settings) -> Option<BTreeMap<String, System>> {
    let script = format!(
        "cd {} 2>/dev/null || exit 1; echo @@DIRS; ls -1p | grep '/$'; \
         echo @@INFO; grep -A1 -e '^Full system name' -e '^Supported file ext' */systeminfo.txt; \
         echo @@COUNTS; find . -mindepth 2 -maxdepth 2 ! -name systeminfo.txt | cut -d/ -f2 | sort | uniq -c",
        shell_quote(library_path)
    );
    systems_from_output(library_path, &sh(&script).stdout, settings)
}

/// Turns the output of the `list_library` script into resolved systems.
/// `None` if the script didn't get past `cd` (folder missing).
fn systems_from_output(library_path: &str, output: &str, settings: &Settings) -> Option<BTreeMap<String, System>> {
    if !output.contains("@@DIRS") {
        return None;
    }
    let mut systems = parse_library_listing(output);
    resolve_systems(library_path, &mut systems, settings);
    Some(systems)
}

/// Which part of the `list_library` output we are currently reading.
///
/// A Rust `enum` like this one is the same as a C++ `enum class`. (Rust enums can also carry
/// data per variant, see `Option` / `Result`, but this one doesn't.)
#[derive(Clone, Copy, PartialEq)]
enum Section {
    Dirs,
    Info,
    Counts,
}

/// Parses the three-section output of the `list_library` script into systems.
fn parse_library_listing(output: &str) -> BTreeMap<String, System> {
    let mut systems: BTreeMap<String, System> = BTreeMap::new();
    // Lines before the first marker (normally there are none) are parsed like counts.
    let mut section = Section::Counts;
    // In the INFO section the key ("Full system name:" / "Supported file ext...") comes on one
    // line and its value on the next, so we remember the last key.
    let mut info_key = String::new();
    for line in output.lines() {
        if let Some(marker) = line.strip_prefix(MARKER_PREFIX) {
            section = match marker {
                "DIRS" => Section::Dirs,
                "INFO" => Section::Info,
                _ => Section::Counts,
            };
            continue;
        }
        match section {
            Section::Dirs => parse_dir_line(line, &mut systems),
            Section::Info => parse_info_line(line, &mut info_key, &mut systems),
            Section::Counts => parse_count_line(line, &mut systems),
        }
    }
    systems
}

/// `snes/` -> registers system "snes".
fn parse_dir_line(line: &str, systems: &mut BTreeMap<String, System>) {
    if let Some(name) = line.strip_suffix('/') {
        // `entry(..).or_default()` = "get the value, insert a default one if missing",
        // like `map[key]` in C++.
        systems.entry(name.to_string()).or_default();
    }
}

/// Parses one line of `grep -A1` output. Key lines look like `snes/systeminfo.txt:Full system name:`
/// and value lines like `snes/systeminfo.txt-Nintendo SNES`.
fn parse_info_line(line: &str, info_key: &mut String, systems: &mut BTreeMap<String, System>) {
    let Some((name, rest)) = line.split_once("/systeminfo.txt") else { return };
    let system = systems.entry(name.to_string()).or_default();
    if let Some(key) = rest.strip_prefix(':') {
        *info_key = key.to_string();
    } else if let Some(value) = rest.strip_prefix('-') {
        let value = value.trim();
        if info_key.starts_with("Full") {
            system.full = value.to_string();
        } else if info_key.starts_with("Supported") {
            system.exts = value.split_whitespace().map(|ext| ext.to_lowercase()).collect();
        }
    }
}

/// `   12 snes` -> system "snes" has 12 entries.
fn parse_count_line(line: &str, systems: &mut BTreeMap<String, System>) {
    let Some((count, name)) = line.trim().split_once(char::is_whitespace) else { return };
    if let (Ok(count), Some(system)) = (count.parse::<u32>(), systems.get_mut(name.trim())) {
        system.count = count;
    }
}

// --- Detection -------------------------------------------------------------------------------

/// Lowercase extension of a file name including the dot (`"Game.NSP"` -> `".nsp"`), or `""`.
pub(crate) fn ext_of(name: &str) -> String {
    Path::new(name)
        .extension()
        .map(|ext| format!(".{}", ext.to_string_lossy().to_lowercase()))
        .unwrap_or_default()
}

/// File name of a path as `String` (empty if there is none).
fn file_name(path: &Path) -> String {
    path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()
}

/// `len` bytes of `bytes` starting at `offset`, or `None` if the buffer is too short.
/// (Safe slicing: a plain `&bytes[a..b]` would panic when out of range.)
fn bytes_at(bytes: &[u8], offset: usize, len: usize) -> Option<&[u8]> {
    bytes.get(offset..offset + len)
}

/// Reads the beginning of a file and, for big enough files, the ISO 9660 volume descriptor.
/// Returns `(header, iso_descriptor, file_size)`; the descriptor is empty for small files.
fn read_headers(path: &Path) -> Option<(Vec<u8>, Vec<u8>, u64)> {
    let mut file = File::open(path).ok()?;
    let size = file.metadata().ok()?.len();

    let mut header = vec![0u8; HEADER_SIZE];
    let header_len = file.read(&mut header).ok()?;
    header.truncate(header_len);

    let mut iso_descriptor = vec![0u8; ISO_PVD_SIZE];
    let has_room_for_descriptor = size > ISO_PVD_OFFSET + ISO_PVD_SIZE as u64;
    let descriptor_len = if has_room_for_descriptor && file.seek(SeekFrom::Start(ISO_PVD_OFFSET)).is_ok() {
        file.read(&mut iso_descriptor).unwrap_or(0)
    } else {
        0
    };
    iso_descriptor.truncate(descriptor_len);
    Some((header, iso_descriptor, size))
}

/// Recognizes the system from the file header (magic bytes).
/// Returns `(canonical system id, human-readable reason)` or `None`.
fn sniff(path: &Path) -> Option<(&'static str, &'static str)> {
    let (header, iso_descriptor, size) = read_headers(path)?;
    // `.or_else(..)` only runs the second check if the first one returned `None`.
    sniff_console_header(&header).or_else(|| sniff_iso(&iso_descriptor, size))
}

/// Magic-byte checks for cartridge / disc image formats that have their own header.
fn sniff_console_header(header: &[u8]) -> Option<(&'static str, &'static str)> {
    if bytes_at(header, 0, 4) == Some(b"PFS0") || bytes_at(header, 0x100, 4) == Some(b"HEAD") {
        return Some(("switch", "Switch header"));
    }
    if bytes_at(header, 0x100, 4) == Some(b"NCSD") {
        return Some(("n3ds", "3DS header"));
    }
    // WIA / RVZ (Dolphin's compressed formats) store the disc type at offset 0x48.
    if matches!(bytes_at(header, 0, 4), Some(b"WIA\x01") | Some(b"RVZ\x01")) {
        if let Some(disc_type) = bytes_at(header, 0x48, 4) {
            match u32::from_be_bytes([disc_type[0], disc_type[1], disc_type[2], disc_type[3]]) {
                1 => return Some(("gc", "GameCube header")),
                2 => return Some(("wii", "Wii header")),
                _ => {}
            }
        }
    }
    if bytes_at(header, 0x1C, 4) == Some(&[0xC2, 0x33, 0x9F, 0x3D]) {
        return Some(("gc", "GameCube header"));
    }
    if bytes_at(header, 0x18, 4) == Some(&[0x5D, 0x1C, 0x9E, 0xA3]) || bytes_at(header, 0, 4) == Some(b"WBFS") {
        return Some(("wii", "Wii header"));
    }
    // `.pkg` install packages: type 2 (offset 0x0C) is PSP/Vita, type 1 is PS3.
    if bytes_at(header, 0, 4) == Some(b"\x7fPKG") {
        match bytes_at(header, 0x0C, 2) {
            Some([0, 2]) => return Some(("psvita", "Vita PKG header")),
            Some([0, 1]) => return Some(("ps3", "PS3 PKG header")),
            _ => {}
        }
    }
    // A `CISO` header does not decide the system: PS2 and PSP both use .cso, so the extension does.
    None
}

/// Checks the ISO 9660 volume descriptor for a PSP / PlayStation system ID.
fn sniff_iso(iso_descriptor: &[u8], size: u64) -> Option<(&'static str, &'static str)> {
    if bytes_at(iso_descriptor, 1, 5) != Some(b"CD001") {
        return None;
    }
    let system_id = String::from_utf8_lossy(bytes_at(iso_descriptor, 8, 32).unwrap_or_default()).trim().to_string();
    if system_id.starts_with("PSP GAME") {
        return Some(("psp", "PSP-ISO"));
    }
    if system_id.starts_with("PLAYSTATION") {
        return Some(if size > PS2_MIN_ISO_SIZE { ("ps2", "PS2-ISO") } else { ("psx", "PS1 image") });
    }
    None
}

/// Name of the largest file inside an archive (zip and 7z only).
/// That file is most likely the game, so its extension tells us the system.
fn archive_inner(path: &Path) -> Option<String> {
    match ext_of(&file_name(path)).as_str() {
        ".zip" => {
            let mut zip = zip::ZipArchive::new(File::open(path).ok()?).ok()?;
            let mut largest: Option<(u64, String)> = None;
            for index in 0..zip.len() {
                let entry = zip.by_index_raw(index).ok()?;
                if entry.is_dir() {
                    continue;
                }
                let is_larger = largest.as_ref().is_none_or(|(largest_size, _)| entry.size() > *largest_size);
                if is_larger {
                    largest = Some((entry.size(), entry.name().to_string()));
                }
            }
            largest.map(|(_, name)| name)
        }
        ".7z" => {
            let reader = sevenz_rust::SevenZReader::open(path, sevenz_rust::Password::empty()).ok()?;
            reader
                .archive()
                .files
                .iter()
                .filter(|file| file.has_stream())
                .max_by_key(|file| file.size())
                .map(|file| file.name().to_string())
        }
        _ => None,
    }
}

/// Largest file anywhere below `dir` (a dropped folder is judged by its biggest file).
fn largest_file(dir: &Path) -> Option<PathBuf> {
    walkdir::WalkDir::new(dir)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_file())
        .max_by_key(|entry| entry.metadata().map(|meta| meta.len()).unwrap_or(0))
        .map(|entry| entry.into_path())
}

/// The result of guessing where a dropped file belongs. Sent to the UI as JSON.
#[derive(Serialize, Clone, Default)]
pub struct Guess {
    /// Best system folder, or `None` if we can't tell.
    pub system: Option<String>,
    /// Sub folder inside the system folder (`"update"` for Switch updates/DLC), else empty.
    pub sub: String,
    /// Explanation shown to the user.
    pub reason: String,
    /// All systems that could fit, best first.
    pub candidates: Vec<String>,
    /// `true` = confident guess, `false` = "unsure", shown differently in the UI.
    pub sure: bool,
    /// The archive can stay packed (the system reads .zip/.7z itself, e.g. arcade).
    pub packed_ok: bool,
    /// Set when a Switch title ID decided: `"game"`, `"update"` or `"dlc"`.
    pub switch_kind: Option<&'static str>,
    /// A Switch file without title ID: game, update or DLC can't be told, the user picks the
    /// target (`switch` or `switch/update`) in the sort dialog.
    pub ask_switch: bool,
}

/// Sorts system names: systems with games first, then by `PREFERRED`, then alphabetically.
/// Duplicates are removed.
fn rank(lib: &Library, names: impl IntoIterator<Item = String>) -> Vec<String> {
    // Collecting into a `BTreeSet` removes duplicates.
    let unique: BTreeSet<String> = names.into_iter().collect();
    let mut ranked: Vec<String> = unique.into_iter().collect();
    ranked.sort_by_key(|name| {
        // Rank by canonical id, so a folder called "Wii" gets the preference of "wii".
        let id = lib.systems.get(name).map(|system| system.id.as_str()).filter(|id| !id.is_empty()).unwrap_or(name);
        let preference = PREFERRED.iter().position(|preferred| *preferred == id).unwrap_or(NOT_PREFERRED);
        let has_no_games = lib.systems.get(name).is_none_or(|system| system.count == 0);
        // Tuples compare element by element, like `std::tuple` in C++. `false < true`, so
        // systems *with* games come first.
        (has_no_games, preference, name.clone())
    });
    ranked
}

/// Guesses the target system for a dropped file or folder.
///
/// Also decides `packed_ok`: an archive may stay packed if the chosen system lists the archive
/// extension itself (e.g. arcade ROM sets) and it isn't a Switch update.
pub fn classify(path: &Path, lib: &Library) -> Guess {
    let mut guess = classify_inner(path, lib);
    let inner = if path.is_file() { archive_inner(path) } else { None };
    guess.packed_ok = packed_ok(&guess, lib, &file_name(path), inner.as_deref());
    guess
}

/// May the archive `name` stay packed? Only if the chosen system reads the archive extension and
/// the guess has no sub folder. Not an archive, or nothing known about its inside: yes.
/// `inner`: name of the largest file inside the archive.
fn packed_ok(guess: &Guess, lib: &Library, name: &str, inner: Option<&str>) -> bool {
    let (Some(system), Some(inner)) = (&guess.system, inner) else { return true };
    let ext = ext_of(name);
    if !ARCHIVES.contains(&ext.as_str()) || ARCHIVES.contains(&ext_of(inner).as_str()) {
        return true;
    }
    let system_reads_archive = lib.systems.get(system).is_some_and(|s| s.exts.contains(&ext));
    system_reads_archive && guess.sub.is_empty()
}

/// What the Thor told about one of its files: name, size, the first bytes, the ISO volume
/// descriptor and, for a .zip, the name of its largest file (`scan.rs` reads it all over adb).
#[derive(Default, Clone)]
pub struct RemoteFile {
    pub name: String,
    pub size: u64,
    /// The first `HEADER_SIZE` bytes (fewer for a small file).
    pub header: Vec<u8>,
    /// `ISO_PVD_SIZE` bytes at `ISO_PVD_OFFSET`, empty if the file is too small.
    pub iso_descriptor: Vec<u8>,
    /// Largest file inside a .zip (see `zip_largest`), `None` if unknown.
    pub zip_largest: Option<String>,
}

/// The same guess as `classify`, for a file on the Thor described by `file`.
/// Archives other than .zip are judged by name only.
pub fn classify_remote(file: &RemoteFile, lib: &Library) -> Guess {
    let ext = ext_of(&file.name);
    let mut probe = Probe { name: file.name.clone(), ext: ext.clone(), archive_ext: String::new(), via: String::new(), sniffed: None };
    let inner = file.zip_largest.as_deref().filter(|inner| !ARCHIVES.contains(&ext_of(inner).as_str()));
    match inner {
        Some(inner) if ARCHIVES.contains(&ext.as_str()) => {
            let inner_base = inner.rsplit('/').next().unwrap_or(inner).to_string();
            probe.via = format!(" (in archive: {inner_base})");
            probe.archive_ext = std::mem::replace(&mut probe.ext, ext_of(&inner_base));
            probe.name = inner_base;
        }
        _ if ARCHIVES.contains(&ext.as_str()) => {}
        _ => {
            let descriptor = if file.size > ISO_PVD_OFFSET + ISO_PVD_SIZE as u64 { file.iso_descriptor.as_slice() } else { &[] };
            probe.sniffed = sniff_console_header(&file.header).or_else(|| sniff_iso(descriptor, file.size));
        }
    }
    let mut guess = decide(lib, &file.name, &probe);
    guess.packed_ok = packed_ok(&guess, lib, &file.name, inner);
    guess
}

/// Name of the largest file in a .zip, from the last bytes of the file (`tail`): the end of
/// central directory record and the central directory itself must both be in `tail`.
/// `None` if they aren't (a very big directory, a zip64 archive or not a zip at all).
pub fn zip_largest(tail: &[u8]) -> Option<String> {
    const END: &[u8] = b"PK\x05\x06";
    const ENTRY: &[u8] = b"PK\x01\x02";
    let u16_at = |at: usize| bytes_at(tail, at, 2).map(|b| u16::from_le_bytes([b[0], b[1]]) as usize);
    let u32_at = |at: usize| bytes_at(tail, at, 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    // The record is 22 bytes plus a comment, so search backwards.
    let end = (0..tail.len().saturating_sub(21)).rev().find(|&at| tail[at..].starts_with(END))?;
    let dir_size = u32_at(end + 12)? as usize;
    let mut at = end.checked_sub(dir_size)?;
    let mut largest: Option<(u32, String)> = None;
    while at < end {
        if bytes_at(tail, at, 4)? != ENTRY {
            return None;
        }
        let size = u32_at(at + 24)?;
        let (name_len, extra_len, comment_len) = (u16_at(at + 28)?, u16_at(at + 30)?, u16_at(at + 32)?);
        let name = String::from_utf8_lossy(bytes_at(tail, at + 46, name_len)?).into_owned();
        if !name.ends_with('/') && largest.as_ref().is_none_or(|(largest_size, _)| size > *largest_size) {
            largest = Some((size, name));
        }
        at += 46 + name_len + extra_len + comment_len;
    }
    largest.map(|(_, name)| name)
}

/// The file we actually look at to decide the system. For a folder that is its largest file;
/// for an archive it is the largest file inside (described by name and extension only).
struct Probe {
    /// Name of the examined file (for archives: the inner file's name).
    name: String,
    /// Extension used for matching (for archives: the inner file's extension).
    ext: String,
    /// Extension of the archive if we looked inside one, else empty.
    archive_ext: String,
    /// Text appended to reasons, e.g. `" (in archive: game.iso)"`.
    via: String,
    /// What the file header says (magic bytes): `(system id, reason)`. Only for real files, not
    /// for files inside an archive.
    sniffed: Option<(&'static str, &'static str)>,
}

/// Builds the `Probe` for `path`. Returns `None` for an empty folder.
fn probe_for(path: &Path) -> Option<Probe> {
    let mut probe_path = path.to_path_buf();
    let mut via = String::new();
    if path.is_dir() {
        let largest = largest_file(path)?;
        via = format!(" (contents: {})", file_name(&largest));
        probe_path = largest;
    }

    let mut ext = ext_of(&file_name(&probe_path));
    let mut name = file_name(&probe_path);
    let mut archive_ext = String::new();
    if ARCHIVES.contains(&ext.as_str()) && probe_path.is_file() {
        if let Some(inner) = archive_inner(&probe_path) {
            let inner_ext = ext_of(&inner);
            // An archive inside an archive tells us nothing, keep looking at the outer one.
            if !ARCHIVES.contains(&inner_ext.as_str()) {
                let inner_base = inner.rsplit('/').next().unwrap_or(&inner).to_string();
                via = format!(" (in archive: {inner_base})");
                // `mem::replace` puts the new value in and hands back the old one
                // (like `std::exchange` in C++).
                archive_ext = std::mem::replace(&mut ext, inner_ext);
                name = inner_base;
            }
        }
    }
    let sniffed = if probe_path.is_file() && archive_ext.is_empty() { sniff(&probe_path) } else { None };
    Some(Probe { name, ext, archive_ext, via, sniffed })
}

/// The actual guessing, in order of confidence:
/// 1. Switch title ID in the name, 2. file header, 3. file extension.
fn classify_inner(path: &Path, lib: &Library) -> Guess {
    let Some(probe) = probe_for(path) else {
        return Guess { reason: "Empty folder".into(), ..Default::default() };
    };
    decide(lib, &file_name(path), &probe)
}

/// The rules shared by local files (`classify`) and files on the Thor (`classify_remote`).
/// `dropped_name`: name of the dropped file or folder (may carry the title ID instead of `probe`).
fn decide(lib: &Library, dropped_name: &str, probe: &Probe) -> Guess {
    // All systems that list this extension in their systeminfo.txt.
    let candidates: Vec<String> = lib
        .systems
        .iter()
        .filter(|(_, system)| !probe.ext.is_empty() && system.exts.contains(&probe.ext))
        .map(|(name, _)| name.clone())
        .collect();

    if probe.ext == CIA {
        return Guess { reason: format!("3DS install file (.cia): install it in the emulator{}", probe.via), ..Default::default() };
    }
    let no_title_id = ids::switch_id(dropped_name).is_none() && ids::switch_id(&probe.name).is_none();
    if let Some(guess) = guess_switch(lib, dropped_name, probe, &candidates) {
        return guess;
    }
    if no_title_id && SWITCH_EXTS.contains(&probe.ext.as_str()) {
        if let Some(guess) = ask_switch(lib, probe) {
            return guess;
        }
    }
    if let Some(guess) = guess_by_header(lib, probe, &candidates, no_title_id) {
        return guess;
    }
    guess_by_extension(lib, probe, candidates)
}

/// Switch detection via the title ID in the file name.
/// Base games end in `000` (or are tagged `[BASE]`), updates in `800`, everything else is DLC.
fn guess_switch(lib: &Library, dropped_name: &str, probe: &Probe, candidates: &[String]) -> Option<Guess> {
    let tagged = if ids::switch_id(dropped_name).is_some() { dropped_name } else { probe.name.as_str() };
    let title_id = ids::switch_id(tagged)?;
    let (_, kind) = ids::switch_title(tagged)?;
    let is_switch_ext = SWITCH_EXTS.contains(&probe.ext.as_str());
    let switch = lib.folder_for("switch")?.to_string();
    if !(is_switch_ext || candidates.is_empty()) {
        return None;
    }
    let tail = &title_id[title_id.len() - 4..];
    let (what, sub, kind_name) = match kind {
        SwitchKind::Base => ("game", "", "game"),
        SwitchKind::Update => ("Update", "update", "update"),
        SwitchKind::Dlc => ("DLC", "update", "dlc"),
    };
    Some(Guess {
        system: Some(switch.clone()),
        sub: sub.into(),
        reason: format!("Switch {what} (title ID …{tail})"),
        candidates: vec![switch],
        sure: true,
        switch_kind: Some(kind_name),
        // `..Default::default()` fills all remaining fields with their default values.
        ..Default::default()
    })
}

/// A Switch file without title ID: target system switch, but unsure, and the sort dialog asks
/// game, update or DLC. `None` without a switch folder.
fn ask_switch(lib: &Library, probe: &Probe) -> Option<Guess> {
    let switch = lib.folder_for("switch")?.to_string();
    Some(Guess {
        system: Some(switch.clone()),
        reason: format!("{ASK_SWITCH_REASON}{}", probe.via),
        candidates: vec![switch],
        ask_switch: true,
        ..Default::default()
    })
}

/// Detection via magic bytes (`Probe::sniffed`).
fn guess_by_header(lib: &Library, probe: &Probe, candidates: &[String], no_title_id: bool) -> Option<Guess> {
    let (system_id, why) = probe.sniffed?;
    if system_id == "switch" && no_title_id {
        if let Some(guess) = ask_switch(lib, probe) {
            return Some(guess);
        }
    }
    let system = lib.folder_for(system_id)?.to_string();
    let mut all = candidates.to_vec();
    all.push(system.clone());
    Some(Guess {
        system: Some(system),
        reason: format!("{why}{}", probe.via),
        candidates: rank(lib, all),
        sure: true,
        ..Default::default()
    })
}

/// Fallback: decide by file extension alone.
///
/// - one matching system: sure
/// - a few systems, or the best one already has games: best one, marked unsure
/// - many systems and none has games: no guess, the user must choose
fn guess_by_extension(lib: &Library, probe: &Probe, candidates: Vec<String>) -> Guess {
    let ext = &probe.ext;
    let via = &probe.via;
    if MEDIA_EXTS.contains(&ext.as_str()) && !probe.name.to_lowercase().ends_with(PICO8_CART) {
        return Guess { reason: format!("Picture, music, video or document: not sorted{via}"), ..Default::default() };
    }
    if candidates.is_empty() {
        let what = if ext.is_empty() { "this file".to_string() } else { ext.clone() };
        return Guess { reason: format!("No system knows {what}{via}"), ..Default::default() };
    }
    let ranked = rank(lib, candidates);
    let top = ranked[0].clone();
    let archive_ext = &probe.archive_ext;
    let warning = if !archive_ext.is_empty() && !lib.systems[&top].exts.contains(archive_ext) {
        format!(" – {archive_ext} may not be read there, consider extracting")
    } else {
        String::new()
    };
    if ranked.len() == 1 && PROGRAM_EXTS.contains(&ext.as_str()) {
        return Guess {
            system: Some(top),
            reason: format!("Unsure: {ext} is a program file{via}{warning}"),
            candidates: ranked,
            ..Default::default()
        };
    }
    if ranked.len() == 1 {
        return Guess {
            system: Some(top),
            reason: format!("Extension {ext}{via}{warning}"),
            candidates: ranked,
            sure: true,
            ..Default::default()
        };
    }
    if ranked.len() <= MAX_UNSURE_CANDIDATES || lib.systems[&top].count > 0 {
        // Show up to three alternatives, "…" if there are more.
        let ellipsis = if ranked.len() > 4 { " …" } else { "" };
        let others = ranked[1..ranked.len().min(4)].join(", ") + ellipsis;
        return Guess {
            system: Some(top),
            reason: format!("Unsure: {ext} also fits {others}{via}{warning}"),
            candidates: ranked,
            ..Default::default()
        };
    }
    Guess {
        reason: format!("{ext} fits {} systems – please choose{via}", ranked.len()),
        candidates: ranked,
        ..Default::default()
    }
}

/// A `/sdcard/ROMs` library with these empty system folders, for the tests of other modules.
#[cfg(test)]
pub(crate) fn test_library(folders: &[&str]) -> Library {
    tests::empty_rom_library(folders)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    /// Library as `find_libraries` builds it for a `ROMs` folder whose system folders are all
    /// empty and have no systeminfo.txt (this is what the `list_library` script prints then).
    pub(super) fn empty_rom_library(folders: &[&str]) -> Library {
        let mut output = String::from("@@DIRS\n");
        for folder in folders {
            output += &format!("{folder}/\n");
        }
        output += "@@INFO\n@@COUNTS\n";
        let systems = systems_from_output("/sdcard/ROMs", &output, &Settings::default());
        auto_library("/sdcard/ROMs", "Internal storage", systems).expect("not detected as library")
    }

    /// Creates a (sparse) file of `size` bytes with `patches` written at their offsets.
    fn sample_file(dir: &Path, name: &str, size: u64, patches: &[(u64, &[u8])]) -> PathBuf {
        let path = dir.join(name);
        let mut file = File::create(&path).unwrap();
        file.set_len(size).unwrap();
        for (offset, bytes) in patches {
            file.seek(SeekFrom::Start(*offset)).unwrap();
            file.write_all(bytes).unwrap();
        }
        path
    }

    const MIB: u64 = 1024 * 1024;
    const WII_MAGIC: (u64, &[u8]) = (0x18, &[0x5D, 0x1C, 0x9E, 0xA3]);

    /// ISO 9660 primary volume descriptor with system id "PLAYSTATION" (PS1 / PS2 discs).
    fn playstation_pvd() -> Vec<u8> {
        let mut descriptor = vec![b' '; ISO_PVD_SIZE];
        descriptor[0] = 1;
        descriptor[1..6].copy_from_slice(b"CD001");
        descriptor[6] = 1;
        descriptor[8..19].copy_from_slice(b"PLAYSTATION");
        descriptor
    }

    fn wii_iso(dir: &Path) -> PathBuf {
        sample_file(dir, "Game.iso", MIB, &[WII_MAGIC])
    }

    /// Bigger than `PS2_MIN_ISO_SIZE`, so it counts as a DVD (PS2), not a CD (PS1).
    fn ps2_iso(dir: &Path) -> PathBuf {
        sample_file(dir, "Game2.iso", 900 * MIB, &[(ISO_PVD_OFFSET, &playstation_pvd())])
    }

    #[test]
    fn empty_system_folders_without_systeminfo_are_a_library() {
        let lib = empty_rom_library(&["ps2", "wii"]);
        for id in ["ps2", "wii"] {
            let system = &lib.systems[id];
            assert_eq!((system.id.as_str(), system.origin, system.count), (id, "name", 0));
            assert!(system.exts.contains(".iso"));
        }
        // No sub folders at all, or no ROMs folder: not a library.
        let no_dirs = systems_from_output("/sdcard/ROMs", "@@DIRS\n@@INFO\n@@COUNTS\n", &Settings::default());
        assert!(auto_library("/sdcard/ROMs", "x", no_dirs).is_none());
        assert!(systems_from_output("/sdcard/ROMs", "", &Settings::default()).is_none());
    }

    #[test]
    fn iso_goes_to_the_folder_named_after_its_header() {
        let dir = tempfile::tempdir().unwrap();
        let lib = empty_rom_library(&["ps2", "wii"]);

        let wii = classify(&wii_iso(dir.path()), &lib);
        assert_eq!(wii.system.as_deref(), Some("wii"));
        assert!(wii.sure, "{}", wii.reason);

        let ps2 = classify(&ps2_iso(dir.path()), &lib);
        assert_eq!(ps2.system.as_deref(), Some("ps2"));
        assert!(ps2.sure, "{}", ps2.reason);
    }

    #[test]
    fn mixed_case_folder_names_get_the_header_hit() {
        let dir = tempfile::tempdir().unwrap();
        let lib = empty_rom_library(&["PS2", "Wii"]);
        assert_eq!(lib.folder_for("wii"), Some("Wii"));

        let wii = classify(&wii_iso(dir.path()), &lib);
        assert_eq!((wii.system.as_deref(), wii.sure), (Some("Wii"), true));
        let ps2 = classify(&ps2_iso(dir.path()), &lib);
        assert_eq!((ps2.system.as_deref(), ps2.sure), (Some("PS2"), true));
    }

    #[test]
    fn ambiguous_iso_without_header_is_an_unsure_guess() {
        let dir = tempfile::tempdir().unwrap();
        let lib = empty_rom_library(&["ps2", "wii"]);
        let guess = classify(&sample_file(dir.path(), "Unknown.iso", MIB, &[]), &lib);
        assert!(!guess.sure);
        assert!(guess.system.is_some());
        assert_eq!(guess.candidates.len(), 2, "{:?}", guess.candidates);
    }

    #[test]
    fn ambiguous_bin_with_and_without_header() {
        let dir = tempfile::tempdir().unwrap();
        let lib = empty_rom_library(&["Mega Drive", "PS1"]);

        // A .bin with an ISO 9660 "PLAYSTATION" descriptor (2048-byte sectors) is a PS1 game.
        let with_header = sample_file(dir.path(), "a.bin", MIB, &[(ISO_PVD_OFFSET, &playstation_pvd())]);
        let guess = classify(&with_header, &lib);
        assert_eq!((guess.system.as_deref(), guess.sure), (Some("PS1"), true), "{}", guess.reason);

        // Without a header both systems fit: best guess, but marked unsure.
        let guess = classify(&sample_file(dir.path(), "b.bin", MIB, &[]), &lib);
        assert!(!guess.sure);
        assert_eq!(guess.system.as_deref(), Some("PS1"));
        assert_eq!(guess.candidates, vec!["PS1".to_string(), "Mega Drive".to_string()]);
    }

    #[test]
    fn chd_has_no_header_check_and_goes_by_extension() {
        let dir = tempfile::tempdir().unwrap();
        let chd = sample_file(dir.path(), "Game.chd", MIB, &[]);

        // Only one of the folders reads .chd: sure.
        let guess = classify(&chd, &empty_rom_library(&["ps2", "wii"]));
        assert_eq!((guess.system.as_deref(), guess.sure), (Some("ps2"), true));

        // Several do: unsure, all of them offered.
        let guess = classify(&chd, &empty_rom_library(&["dreamcast", "ps2", "psx", "saturn"]));
        assert!(!guess.sure);
        assert_eq!(guess.candidates.len(), 4, "{:?}", guess.candidates);
    }

    #[test]
    fn folders_without_systeminfo_are_resolved_by_name_or_settings() {
        let listing = "@@DIRS\nWii/\nsnes/\nMy Stuff/\n@@INFO\n\
                       snes/systeminfo.txt:Full system name:\nsnes/systeminfo.txt-Nintendo SNES\n\
                       snes/systeminfo.txt:Supported file extensions:\nsnes/systeminfo.txt-.sfc .SMC\n\
                       @@COUNTS\n   3 Wii\n";
        let mut systems = parse_library_listing(listing);
        let mut settings = Settings::default();
        settings.folder_systems.insert("/lib/My Stuff".into(), "gba".into());
        resolve_systems("/lib", &mut systems, &settings);

        assert_eq!((systems["snes"].id.as_str(), systems["snes"].origin), ("snes", "systeminfo"));
        assert!(systems["snes"].exts.contains(".smc"));
        assert_eq!((systems["Wii"].id.as_str(), systems["Wii"].origin), ("wii", "name"));
        assert!(systems["Wii"].exts.contains(".wbfs"));
        assert_eq!(systems["Wii"].count, 3);
        assert_eq!((systems["My Stuff"].id.as_str(), systems["My Stuff"].origin), ("gba", "manual"));

        let lib = make_library("/lib".into(), "test".into(), systems, true);
        assert_eq!(lib.folder_for("wii"), Some("Wii"));
        assert_eq!(lib.folder_for("switch"), None);
    }

    // --- Ported from ThorBroAndroid's ClassifierTest.kt and SortLogicTest.kt --------------------

    /// Library from folders, `(folder, games)` counts and optional systeminfo extensions.
    fn library_with(folders: &[(&str, u32, Option<&str>)]) -> Library {
        let mut output = String::from("@@DIRS\n");
        for (folder, _, _) in folders {
            output += &format!("{folder}/\n");
        }
        output += "@@INFO\n";
        for (folder, _, exts) in folders {
            if let Some(exts) = exts {
                output += &format!("{folder}/systeminfo.txt:Full system name:\n{folder}/systeminfo.txt-{folder}\n");
                output += &format!("{folder}/systeminfo.txt:Supported file extensions:\n{folder}/systeminfo.txt-{exts}\n");
            }
        }
        output += "@@COUNTS\n";
        for (folder, count, _) in folders {
            if *count > 0 {
                output += &format!("   {count} {folder}\n");
            }
        }
        let systems = systems_from_output("/sdcard/ROMs", &output, &Settings::default()).unwrap();
        make_library("/sdcard/ROMs".into(), "Internal storage".into(), systems, false)
    }

    /// The Android test library: a switch folder with systeminfo, `Game Boy Advance` and `snes` by name.
    fn android_test_library() -> Library {
        library_with(&[("switch", 1, Some(".nsp .xci .nsz .xcz .nca .nro")), ("Game Boy Advance", 0, None), ("snes", 0, None)])
    }

    fn touch(dir: &Path, name: &str) -> PathBuf {
        sample_file(dir, name, 16, &[])
    }

    /// A zip with `(name, size)` entries (stored, so the sizes are what the archive lists).
    fn zip_file(dir: &Path, name: &str, entries: &[(&str, usize)]) -> PathBuf {
        let path = dir.join(name);
        let mut zip = zip::ZipWriter::new(File::create(&path).unwrap());
        let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        for (entry, size) in entries {
            zip.start_file(*entry, options).unwrap();
            zip.write_all(&vec![0u8; *size]).unwrap();
        }
        zip.finish().unwrap();
        path
    }

    #[test]
    fn switch_game_update_and_dlc_by_title_id() {
        let dir = tempfile::tempdir().unwrap();
        let lib = android_test_library();
        let game = classify(&touch(dir.path(), "Dead Cells [0100646009FBE000][v0].xci"), &lib);
        assert_eq!((game.system.as_deref(), game.sub.as_str(), game.switch_kind, game.sure), (Some("switch"), "", Some("game"), true));
        let update = classify(&touch(dir.path(), "Dead Cells [0100646009FBE800][v3014656].nsp"), &lib);
        assert_eq!((update.sub.as_str(), update.switch_kind), ("update", Some("update")));
        let dlc = classify(&touch(dir.path(), "Dead Cells [0100646009FBF001][v65536].nsp"), &lib);
        assert_eq!((dlc.sub.as_str(), dlc.switch_kind), ("update", Some("dlc")));
        let underscores = classify(&touch(dir.path(), "Zelda (Update 1.6.0)_01007EF00011E800__US__v786432_.nsp"), &lib);
        assert_eq!((underscores.sub.as_str(), underscores.switch_kind), ("update", Some("update")));
    }

    #[test]
    fn a_file_tagged_base_is_a_base_game_even_with_an_update_id() {
        let dir = tempfile::tempdir().unwrap();
        let name = "The Legend of Zelda Breath of the Wild [01007EF00011E800][BASE][v1.5.0].xci";
        let guess = classify(&touch(dir.path(), name), &android_test_library());
        assert_eq!((guess.sub.as_str(), guess.switch_kind), ("", Some("game")));
    }

    #[test]
    fn switch_file_without_title_id_is_asked() {
        let dir = tempfile::tempdir().unwrap();
        let lib = android_test_library();
        // By extension …
        let guess = classify(&touch(dir.path(), "Some Game.nsp"), &lib);
        assert_eq!((guess.system.as_deref(), guess.ask_switch, guess.sure), (Some("switch"), true, false));
        assert_eq!(guess.reason, ASK_SWITCH_REASON);
        // … and by header (PFS0) with another extension.
        let header = classify(&sample_file(dir.path(), "Some Game.bin", 0x200, &[(0, b"PFS0")]), &lib);
        assert!(header.ask_switch && !header.sure, "{}", header.reason);
        // With a title ID nothing is asked.
        assert!(!classify(&touch(dir.path(), "Game [0100646009FBE000].nsp"), &lib).ask_switch);
    }

    #[test]
    fn header_checks_for_other_systems() {
        let mut wbfs = vec![0u8; 0x200];
        wbfs[..4].copy_from_slice(b"WBFS");
        assert_eq!(sniff_console_header(&wbfs), Some(("wii", "Wii header")));
        let mut rvz_wii = vec![0u8; 0x200];
        rvz_wii[..4].copy_from_slice(b"RVZ\x01");
        rvz_wii[0x4B] = 2;
        assert_eq!(sniff_console_header(&rvz_wii).map(|(id, _)| id), Some("wii"));
        let mut psp = vec![b' '; ISO_PVD_SIZE];
        psp[1..6].copy_from_slice(b"CD001");
        psp[8..16].copy_from_slice(b"PSP GAME");
        assert_eq!(sniff_iso(&psp, 100).map(|(id, _)| id), Some("psp"));
        assert_eq!(sniff_iso(&playstation_pvd(), 600 * MIB).map(|(id, _)| id), Some("psx"));
        assert_eq!(sniff_iso(&playstation_pvd(), 900 * MIB).map(|(id, _)| id), Some("ps2"));
    }

    #[test]
    fn extension_with_one_system_is_sure_unknown_extension_has_no_guess() {
        let dir = tempfile::tempdir().unwrap();
        let lib = android_test_library();
        let gba = classify(&touch(dir.path(), "Mario.gba"), &lib);
        assert_eq!((gba.system.as_deref(), gba.sure), (Some("Game Boy Advance"), true));
        let none = classify(&touch(dir.path(), "notes.txt"), &lib);
        assert_eq!((none.system, none.reason.as_str()), (None, "No system knows .txt"));
    }

    #[test]
    fn extension_shared_by_several_systems_is_unsure_systems_with_games_first() {
        let dir = tempfile::tempdir().unwrap();
        let lib = library_with(&[("nes", 1, None), ("snes", 0, None)]);
        let guess = classify(&touch(dir.path(), "Game.zip"), &lib);
        assert_eq!((guess.system.as_deref(), guess.sure), (Some("nes"), false));
        assert_eq!(guess.candidates, vec!["nes".to_string(), "snes".to_string()]);
    }

    #[test]
    fn a_zip_is_judged_by_its_largest_file_and_only_stays_packed_if_the_system_reads_zip() {
        let dir = tempfile::tempdir().unwrap();
        let lib = android_test_library();
        let zipped = zip_file(dir.path(), "pack.zip", &[("readme.txt", 10), ("Game [0100AAAA00001000].nsp", 500)]);
        let guess = classify(&zipped, &lib);
        assert_eq!(guess.system.as_deref(), Some("switch"));
        assert!(!guess.packed_ok); // the switch folder doesn't list .zip
        let gba = classify(&zip_file(dir.path(), "gba.zip", &[("Mario.gba", 100)]), &lib);
        assert_eq!(gba.system.as_deref(), Some("Game Boy Advance"));
        assert!(gba.packed_ok); // the built-in gba entry lists .zip
    }

    #[test]
    fn cia_is_never_sorted_as_a_game() {
        let dir = tempfile::tempdir().unwrap();
        let cia = touch(dir.path(), "Game.cia");
        let zipped = zip_file(dir.path(), "Game Update.zip", &[("Game Update.cia", 100)]);
        // n3ds folder without systeminfo.txt (the built-in list used to say .cia) …
        let by_name = library_with(&[("n3ds", 1, None)]);
        assert_eq!(classify(&cia, &by_name).system, None);
        assert_eq!(classify(&zipped, &by_name).system, None);
        // … and even if an ES-DE folder lists .cia.
        let listed = library_with(&[("n3ds", 1, Some(".3ds .cci .cia .zip"))]);
        let guess = classify(&cia, &listed);
        assert_eq!(guess.system, None);
        assert!(guess.reason.starts_with("3DS install file (.cia)"), "{}", guess.reason);
    }

    #[test]
    fn mds_and_mdf_belong_to_ps1_in_folders_without_systeminfo() {
        let dir = tempfile::tempdir().unwrap();
        let lib = library_with(&[("psx", 1, None)]);
        for name in ["Game.mds", "Game.mdf"] {
            let guess = classify(&touch(dir.path(), name), &lib);
            assert_eq!((guess.system.as_deref(), guess.sure), (Some("psx"), true), "{name}");
        }
    }

    #[test]
    fn a_cso_is_decided_by_its_extension_unsure_between_ps2_and_psp() {
        let dir = tempfile::tempdir().unwrap();
        let mut ciso = vec![0u8; 0x200];
        ciso[..4].copy_from_slice(b"CISO");
        assert_eq!(sniff_console_header(&ciso), None);
        let lib = library_with(&[("ps2", 1, None), ("psp", 1, None)]);
        let guess = classify(&sample_file(dir.path(), "Game.cso", 0x200, &[(0, b"CISO")]), &lib);
        assert!(!guess.sure);
        let mut candidates = guess.candidates.clone();
        candidates.sort();
        assert_eq!(candidates, vec!["ps2".to_string(), "psp".to_string()]);
    }

    #[test]
    fn pictures_music_and_documents_are_not_sorted_by_extension() {
        let dir = tempfile::tempdir().unwrap();
        let lib = library_with(&[("pico8", 0, Some(".p8 .png")), ("zxspectrum", 0, Some(".tzx .wav"))]);
        for name in ["Screenshot.png", "song.wav", "manual.pdf"] {
            let guess = classify(&touch(dir.path(), name), &lib);
            assert_eq!(guess.system, None, "{name}: {}", guess.reason);
            assert!(guess.reason.starts_with("Picture, music, video or document"), "{name}");
        }
        // A PICO-8 cart is still a game.
        assert_eq!(classify(&touch(dir.path(), "Celeste.p8.png"), &lib).system.as_deref(), Some("pico8"));
    }

    #[test]
    fn program_files_are_never_a_sure_guess() {
        let dir = tempfile::tempdir().unwrap();
        let guess = classify(&touch(dir.path(), "SETUP.EXE"), &library_with(&[("dos", 0, None)]));
        assert_eq!((guess.system.as_deref(), guess.sure), (Some("dos"), false));
    }

    /// A zip in memory with these files (name, contents).
    fn zip_bytes(files: &[(&str, usize)]) -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (name, size) in files {
            zip.start_file(*name, zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored)).unwrap();
            zip.write_all(&vec![0u8; *size]).unwrap();
        }
        zip.finish().unwrap().into_inner()
    }

    #[test]
    fn zip_largest_reads_the_central_directory_from_the_tail() {
        let bytes = zip_bytes(&[("readme.txt", 10), ("Game.gba", 4000), ("cover.png", 300)]);
        assert_eq!(zip_largest(&bytes).as_deref(), Some("Game.gba"));
        // Only the last 1 KiB: the directory is still in it.
        assert_eq!(zip_largest(&bytes[bytes.len() - 1024..]).as_deref(), Some("Game.gba"));
        // Too short to hold the directory, or no zip at all: unknown.
        assert_eq!(zip_largest(&bytes[bytes.len() - 60..]), None);
        assert_eq!(zip_largest(b"not a zip"), None);
    }

    #[test]
    fn remote_files_get_the_same_guess_as_local_ones() {
        let lib = empty_rom_library(&["wii", "ps2", "psx", "gba", "switch", "arcade"]);
        let mut header = vec![0u8; HEADER_SIZE];
        header[0x18..0x1C].copy_from_slice(WII_MAGIC.1);
        let wii = classify_remote(&RemoteFile { name: "Game.iso".into(), size: MIB, header, ..Default::default() }, &lib);
        assert_eq!(wii.system.as_deref(), Some("wii"));
        assert!(wii.sure);

        let ps2 = RemoteFile { name: "Game2.iso".into(), size: 900 * MIB, iso_descriptor: playstation_pvd(), ..Default::default() };
        assert_eq!(classify_remote(&ps2, &lib).system.as_deref(), Some("ps2"));
        let ps1 = RemoteFile { name: "Game.bin".into(), size: 300 * MIB, iso_descriptor: playstation_pvd(), ..Default::default() };
        assert_eq!(classify_remote(&ps1, &lib).system.as_deref(), Some("psx"));

        let gba = RemoteFile { name: "Pack.zip".into(), size: 5000, zip_largest: Some("roms/Game.gba".into()), ..Default::default() };
        let guess = classify_remote(&gba, &lib);
        assert_eq!(guess.system.as_deref(), Some("gba"));
        assert!(guess.reason.contains("in archive: Game.gba"), "{}", guess.reason);

        let nsp = classify_remote(&RemoteFile { name: "Mario Odyssey.nsp".into(), size: MIB, ..Default::default() }, &lib);
        assert!(nsp.ask_switch);
        let update = classify_remote(&RemoteFile { name: "Game [0100000000010800][v1].nsp".into(), size: MIB, ..Default::default() }, &lib);
        assert_eq!((update.system.as_deref(), update.sub.as_str(), update.switch_kind), (Some("switch"), "update", Some("update")));
    }
}
