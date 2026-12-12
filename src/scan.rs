//! Folder scan on the Thor ("Scan this folder for games"): looks at the files directly in one
//! folder, guesses where each belongs (the same rules as dropping a file, `library.rs`) and builds
//! a preview. Nothing is changed here; the UI moves the files the user leaves switched on, with one
//! undo log for the whole scan (`movelog.rs`).
//!
//! Port of ThorBroAndroid's `ScanPlanner.kt`, so both apps sort a folder the same way:
//! - Only files directly in the folder, no hidden ones. Folders are listed in Review.
//! - Unfinished downloads (by name, or still growing while scanning) are skipped.
//! - Saves, cheats, APKs, firmware, Java apps and data files are not guessed (Review); mods and
//!   patches get their own group but don't move.
//! - Sure guesses start switched on, unsure ones (several systems fit) start off.
//! - Switch files without title ID are asked: game, update or DLC, one question per game.
//! - Files already in their folder are "Already in place". In Azahar's data nothing moves.
//! - .7z and .rar are not looked into; a .zip only moves if the target system reads it packed.
//!
//! The Thor is asked twice at most: one script reads the first bytes of every file (and the ISO
//! volume descriptor, and the end of a .zip for its contents), one looks again at files that
//! changed in the last minute.

use crate::adb::{sh, sh_script, shell_quote};
use crate::files::{self, Entry};
use crate::library::{self, Library, RemoteFile, HEADER_SIZE, ISO_PVD_OFFSET, ISO_PVD_SIZE};
use crate::protection::Guard;
use regex::Regex;
use serde::Serialize;
use std::sync::LazyLock;

/// Files changed less than this long ago are looked at twice to see whether they still grow.
const RECENT_SECS: i64 = 60;
/// Pause between the two looks.
const GROW_PAUSE: &str = "1.5";
/// How much of the end of a .zip is read to find its largest file (its central directory).
const ZIP_TAIL: usize = 64 * 1024;

const UNFINISHED_ENDINGS: &[&str] = &[".crdownload", ".part", ".partial", ".download", ".tmp", ".thorbro-part", ".thorbro-copy"];
const APK_EXTS: &[&str] = &[".apk", ".apks", ".xapk", ".apkm"];
const SAVE_EXTS: &[&str] = &[".sav", ".srm", ".dsv", ".sv", ".sa1", ".mcr", ".mcd", ".ps2", ".gci", ".sgm", ".state"];
const CHEAT_EXTS: &[&str] = &[".cht", ".chtx"];
/// Mods and patches: IPSwitch exefs patches, ROM patches, PS1 patches.
const MOD_EXTS: &[&str] = &[".pchtxt", ".ips", ".bps", ".ups", ".ppf"];
const JAVA_EXTS: &[&str] = &[".jar", ".jad"];
/// Never games, not even unsure ones (ES-DE's gc/wii folders list .json).
const DATA_EXTS: &[&str] = &[".json", ".xml", ".txt", ".cfg", ".ini"];

static SAVE_WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(^|[^a-z])saves?([^a-z]|$)").unwrap());

/// Where a scanned file ends up in the preview.
#[derive(Serialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Group {
    /// Switch file without title ID: the user answers game, update or DLC.
    Ask,
    Games,
    Updates,
    Dlc,
    /// Recognized and already in the folder it belongs in.
    InPlace,
    /// Mods and patches: recognized, nothing is moved.
    Mods,
    /// Unclear: stays where it is.
    Review,
    /// Not finished downloading: ignored this time.
    Skipped,
}

/// One file of the preview. Sent to the UI as JSON.
#[derive(Serialize, Clone, Debug)]
pub struct Item {
    pub name: String,
    pub path: String,
    pub dir: bool,
    pub size: u64,
    pub group: Group,
    /// Target folder for the moving groups, `None` otherwise.
    pub target: Option<String>,
    /// Short explanation shown in the preview.
    pub reason: String,
    /// Switched on in the preview at first (sure guesses).
    pub on: bool,
    /// Question group of a Switch file without title ID (see `ask_key`).
    pub ask_key: Option<String>,
    /// Game name shown above that question.
    pub ask_name: Option<String>,
}

/// The whole preview.
#[derive(Serialize, Debug)]
pub struct ScanResult {
    pub folder: String,
    /// Path of the library the files are sorted into, `None` without one.
    pub library: Option<String>,
    /// The library's Switch folder (answers to the Switch question go there or to its `update`).
    pub switch_dir: Option<String>,
    pub items: Vec<Item>,
}

/// Names of the finished files in a scan that the scan would offer to sort: games, updates, DLC and
/// Switch files that still need an answer. Unfinished downloads, files already in place, mods and
/// unclear files don't count. Used by the opt-in "Watch for new games" (issue #122).
pub fn new_game_names(result: &ScanResult) -> Vec<String> {
    result
        .items
        .iter()
        .filter(|item| !item.dir && matches!(item.group, Group::Games | Group::Updates | Group::Dlc | Group::Ask))
        .map(|item| item.name.clone())
        .collect()
}

/// Scans `folder` on the Thor for `lib` (the main library, `None` = none found).
pub fn scan(folder: &str, lib: Option<&Library>, guard: &Guard) -> Result<ScanResult, String> {
    let folder = folder.trim_end_matches('/').to_string();
    let entries: Vec<Entry> = files::listdir(&folder)?.into_iter().filter(|entry| !entry.name.starts_with('.')).collect();
    let switch_dir = lib.and_then(|lib| lib.folder_for("switch").map(|switch| format!("{}/{switch}", lib.path)));
    let library = lib.map(|lib| lib.path.clone());
    if let Some(refusal) = guard.scan_refusal(&folder) {
        let items = entries.iter().map(|entry| item(&folder, entry, Group::Review, &refusal)).collect();
        return Ok(ScanResult { folder, library, switch_dir, items });
    }

    let now = thor_now();
    let recent: Vec<&Entry> =
        entries.iter().filter(|entry| !entry.dir && !is_unfinished(&entry.name) && is_recent(entry, now)).collect();
    let growing = still_growing(&folder, &recent);
    let first_look: Vec<Option<Item>> = entries
        .iter()
        .map(|entry| first_look(&folder, entry, lib.is_some(), growing.contains(&entry.name)))
        .collect();

    let to_read: Vec<&Entry> = entries.iter().zip(&first_look).filter(|(_, done)| done.is_none()).map(|(entry, _)| entry).collect();
    let mut remote = read_remote(&folder, &to_read).into_iter();
    let items = entries
        .iter()
        .zip(first_look)
        .map(|(entry, done)| match (done, lib) {
            (Some(done), _) => done,
            (None, Some(lib)) => guess_item(&folder, entry, &remote.next().unwrap_or_default(), lib),
            (None, None) => item(&folder, entry, Group::Review, "No game library (ROMs folder) found"),
        })
        .collect();
    Ok(ScanResult { folder, library, switch_dir, items })
}

/// An item that doesn't move.
fn item(folder: &str, entry: &Entry, group: Group, reason: &str) -> Item {
    Item {
        name: entry.name.clone(),
        path: format!("{folder}/{}", entry.name),
        dir: entry.dir,
        size: entry.size,
        group,
        target: None,
        reason: reason.into(),
        on: false,
        ask_key: None,
        ask_name: None,
    }
}

/// Everything decided without reading the file. `None`: the file has to be looked into.
fn first_look(folder: &str, entry: &Entry, has_library: bool, growing: bool) -> Option<Item> {
    let done = |group, reason: &str| Some(item(folder, entry, group, reason));
    if entry.dir {
        return done(Group::Review, "Folder: not sorted automatically");
    }
    if is_unfinished(&entry.name) {
        return done(Group::Skipped, "Download not finished");
    }
    if growing {
        return done(Group::Skipped, "Still being written");
    }
    if let Some((group, reason)) = not_guessed(&entry.name) {
        return done(group, &reason);
    }
    let ext = library::ext_of(&entry.name);
    if ext == ".7z" || ext == ".rar" {
        return done(Group::Review, &format!("{ext} archive: not looked into on the Thor"));
    }
    if !has_library {
        return done(Group::Review, "No game library (ROMs folder) found");
    }
    None
}

/// The guess for a file the Thor told us about.
fn guess_item(folder: &str, entry: &Entry, file: &RemoteFile, lib: &Library) -> Item {
    let file = RemoteFile { name: entry.name.clone(), size: entry.size, ..file.clone() };
    let guess = library::classify_remote(&file, lib);
    let Some(system) = guess.system.clone() else { return item(folder, entry, Group::Review, &guess.reason) };
    if !guess.packed_ok {
        return item(folder, entry, Group::Review, &format!("{}: extract it first (not done on the Thor)", guess.reason));
    }
    if guess.ask_switch {
        let mut asked = item(folder, entry, Group::Ask, &guess.reason);
        asked.ask_key = Some(ask_key(&entry.name));
        asked.ask_name = Some(ask_name(&entry.name));
        return asked;
    }
    let target = if guess.sub.is_empty() { format!("{}/{system}", lib.path) } else { format!("{}/{system}/{}", lib.path, guess.sub) };
    if same_folder(folder, &target) {
        return item(folder, entry, Group::InPlace, &format!("Already in {}", lib.full(&system)));
    }
    let group = match guess.switch_kind {
        Some("update") => Group::Updates,
        Some("dlc") => Group::Dlc,
        _ => Group::Games,
    };
    Item { target: Some(target), on: guess.sure, ..item(folder, entry, group, &guess.reason) }
}

/// Same folder, however internal storage is spelled.
pub fn same_folder(a: &str, b: &str) -> bool {
    let spelled = |path: &str| {
        let path = path.trim_end_matches('/');
        for alias in ["/storage/emulated/0", "/storage/self/primary"] {
            if let Some(rest) = path.strip_prefix(alias) {
                if rest.is_empty() || rest.starts_with('/') {
                    return format!("/sdcard{rest}");
                }
            }
        }
        path.to_string()
    };
    spelled(a) == spelled(b)
}

fn is_unfinished(name: &str) -> bool {
    let lower = name.to_lowercase();
    UNFINISHED_ENDINGS.iter().any(|ending| lower.ends_with(ending))
}

fn is_recent(entry: &Entry, now: i64) -> bool {
    (0..RECENT_SECS).contains(&(now - entry.mtime))
}

/// Saves, cheats, mods, APKs, firmware and files that need others next to them: kept out of the
/// library. The extension decides before words in the name.
pub fn not_guessed(name: &str) -> Option<(Group, String)> {
    let lower = name.to_lowercase();
    let ext = library::ext_of(name);
    let has = |list: &[&str]| list.contains(&ext.as_str());
    let reason = if has(APK_EXTS) {
        "App (APK): install it yourself".to_string()
    } else if has(JAVA_EXTS) {
        "Java app: not sorted".into()
    } else if has(DATA_EXTS) {
        "Not a game file".into()
    } else if has(MOD_EXTS) {
        return Some((Group::Mods, format!("Mod or patch ({ext}): not moved")));
    } else if ext == ".pnach" {
        "Cheats or patches for PCSX2".into()
    } else if ext == ".sbi" {
        "LibCrypt data (.sbi) for a PS1 image: belongs next to it, not moved yet".into()
    } else if ext == ".nfs" {
        "Wii U eShop image (.nfs): needs all its parts and its key, not moved".into()
    } else if lower.contains("firmware") {
        "Looks like firmware: not sorted".into()
    } else if has(CHEAT_EXTS) || lower.contains("cheat") {
        "Looks like cheats: not sorted yet".into()
    } else if has(SAVE_EXTS) || SAVE_WORD.is_match(&lower) {
        "Looks like a save: not sorted yet".into()
    } else {
        return None;
    };
    Some((Group::Review, reason))
}

/// The game a Switch question is about: the name before the first `[` or `(`, trimmed; without
/// brackets the name without extension.
pub fn ask_name(name: &str) -> String {
    let base = &name[..name.len() - library::ext_of(name).len()];
    let cut = [name.find('['), name.find('(')].into_iter().flatten().min();
    let part = cut.map_or(base, |cut| &name[..cut]).trim();
    if part.is_empty() { base.trim().to_string() } else { part.to_string() }
}

/// Question group of a Switch file without title ID: `ask_name`, ignoring case.
pub fn ask_key(name: &str) -> String {
    ask_name(name).to_lowercase()
}

/// The Thor's clock (file times are the Thor's too). Falls back to the PC's.
fn thor_now() -> i64 {
    sh("date +%s").stdout.trim().parse().unwrap_or_else(|_| chrono::Utc::now().timestamp())
}

/// Names of the `recent` files whose size or time changed after a short pause.
fn still_growing(folder: &str, recent: &[&Entry]) -> Vec<String> {
    if recent.is_empty() {
        return vec![];
    }
    let mut script = format!("cd {} || exit 1\nsleep {GROW_PAUSE}\n", shell_quote(folder));
    for entry in recent {
        script += &format!("stat -c '%s|%Y' -- {} 2>/dev/null || echo -\n", shell_quote(&entry.name));
    }
    let output = sh_script(&script);
    let lines: Vec<&str> = output.stdout.lines().collect();
    recent
        .iter()
        .zip(lines.iter().chain(std::iter::repeat(&"-")))
        .filter(|(entry, line)| **line != format!("{}|{}", entry.size, entry.mtime))
        .map(|(entry, _)| entry.name.clone())
        .collect()
}

/// Shell script printing, for each of `files` in `folder`: a marker line, the first bytes in hex,
/// for big enough files the ISO volume descriptor, for a .zip the end of the file.
fn read_script(folder: &str, files: &[&Entry]) -> String {
    let hex = "od -An -v -tx1";
    let mut script = format!("cd {} || exit 1\n", shell_quote(folder));
    for (index, entry) in files.iter().enumerate() {
        let name = shell_quote(&entry.name);
        script += &format!("echo @@{index}\nhead -c {HEADER_SIZE} -- {name} 2>/dev/null | {hex}\n");
        if entry.size > ISO_PVD_OFFSET + ISO_PVD_SIZE as u64 {
            let skip = ISO_PVD_OFFSET / ISO_PVD_SIZE as u64;
            script += &format!("echo @@iso\ndd if={name} bs={ISO_PVD_SIZE} skip={skip} count=1 2>/dev/null | {hex}\n");
        }
        if library::ext_of(&entry.name) == ".zip" {
            script += &format!("echo @@zip\ntail -c {ZIP_TAIL} -- {name} 2>/dev/null | {hex}\n");
        }
    }
    script
}

/// Reads `read_script`'s output back: one `RemoteFile` per file (only the bytes are filled in).
fn parse_read(output: &str, count: usize) -> Vec<RemoteFile> {
    let mut files: Vec<RemoteFile> = (0..count).map(|_| RemoteFile::default()).collect();
    let mut current: Option<usize> = None;
    let mut part = "header";
    let mut zip_tail: Vec<Vec<u8>> = vec![Vec::new(); count];
    for line in output.lines() {
        let line = line.trim();
        if let Some(marker) = line.strip_prefix("@@") {
            match marker {
                "iso" | "zip" => part = if marker == "iso" { "iso" } else { "zip" },
                index => {
                    current = index.parse().ok().filter(|index| *index < count);
                    part = "header";
                }
            }
            continue;
        }
        let Some(index) = current else { continue };
        let bytes = line.split_whitespace().filter_map(|byte| u8::from_str_radix(byte, 16).ok());
        match part {
            "iso" => files[index].iso_descriptor.extend(bytes),
            "zip" => zip_tail[index].extend(bytes),
            _ => files[index].header.extend(bytes),
        }
    }
    for (file, tail) in files.iter_mut().zip(zip_tail) {
        file.zip_largest = library::zip_largest(&tail);
    }
    files
}

/// Reads the bytes of `files` on the Thor (one adb call). A file that can't be read gets no bytes,
/// so it is judged by its name.
fn read_remote(folder: &str, files: &[&Entry]) -> Vec<RemoteFile> {
    if files.is_empty() {
        return vec![];
    }
    parse_read(&sh_script(&read_script(folder, files)).stdout, files.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, size: u64) -> Entry {
        Entry { name: name.into(), dir: false, size, mtime: 1_000 }
    }

    #[test]
    fn files_that_are_not_guessed() {
        assert_eq!(not_guessed("Eden.apk").unwrap().0, Group::Review);
        assert_eq!(not_guessed("60fps.pchtxt").unwrap().0, Group::Mods);
        assert_eq!(not_guessed("hack.IPS").unwrap(), (Group::Mods, "Mod or patch (.ips): not moved".into()));
        assert!(not_guessed("Firmware 19.0.1.zip").unwrap().1.contains("firmware"));
        assert!(not_guessed("Zelda save.zip").unwrap().1.contains("save"));
        assert!(not_guessed("Zelda saves").is_some());
        // "save" inside a word is not a save.
        assert!(not_guessed("Lifesaver.gba").is_none());
        assert!(not_guessed("config.json").is_some());
        assert!(not_guessed("Game.nsp").is_none());
    }

    #[test]
    fn watch_counts_only_what_a_scan_would_sort() {
        let make = |name: &str, group, dir| Item { name: name.into(), path: format!("/d/{name}"), dir, size: 1, group, target: None, reason: String::new(), on: false, ask_key: None, ask_name: None };
        let result = ScanResult {
            folder: "/d".into(),
            library: Some("/r".into()),
            switch_dir: None,
            items: vec![
                make("a.nsp", Group::Games, false),
                make("b.xci", Group::Ask, false),
                make("c.zip.part", Group::Skipped, false),
                make("d.gba", Group::InPlace, false),
                make("e.pchtxt", Group::Mods, false),
                make("f.txt", Group::Review, false),
                make("Folder", Group::Games, true),
            ],
        };
        assert_eq!(new_game_names(&result), ["a.nsp", "b.xci"]);
    }

    #[test]
    fn switch_questions_are_grouped_by_game_name() {
        assert_eq!(ask_name("Mario Odyssey.nsp"), "Mario Odyssey");
        assert_eq!(ask_name("Mario Odyssey [v2] (EU).nsp"), "Mario Odyssey");
        assert_eq!(ask_key("mario odyssey (DLC).nsp"), ask_key("Mario Odyssey.nsp"));
        assert_eq!(ask_name("[v2].nsp"), "[v2]");
    }

    #[test]
    fn first_look_decides_without_reading() {
        let look = |entry: &Entry, has_library, growing| first_look("/sdcard/Download", entry, has_library, growing).map(|item| item.group);
        assert_eq!(look(&Entry { dir: true, ..entry("Folder", 0) }, true, false), Some(Group::Review));
        assert_eq!(look(&entry("Game.nsp.crdownload", 1), true, false), Some(Group::Skipped));
        assert_eq!(look(&entry("Game.nsp", 1), true, true), Some(Group::Skipped));
        assert_eq!(look(&entry("Game.7z", 1), true, false), Some(Group::Review));
        assert_eq!(look(&entry("Game.nsp", 1), false, false), Some(Group::Review));
        assert_eq!(look(&entry("Game.nsp", 1), true, false), None);
    }

    #[test]
    fn guesses_go_to_their_groups() {
        let lib = library::test_library(&["switch", "gba", "psp", "ps2"]);
        let guess = |folder: &str, name: &str| guess_item(folder, &entry(name, 1_000_000), &RemoteFile::default(), &lib);

        let game = guess("/sdcard/Download", "Zelda [0100000000010000].nsp");
        assert_eq!((game.group, game.target.as_deref(), game.on), (Group::Games, Some("/sdcard/ROMs/switch"), true));
        let update = guess("/sdcard/Download", "Zelda [0100000000010800][v3].nsp");
        assert_eq!((update.group, update.target.as_deref()), (Group::Updates, Some("/sdcard/ROMs/switch/update")));
        assert_eq!(guess("/sdcard/Download", "Zelda [0100000000011001].nsp").group, Group::Dlc);

        let asked = guess("/sdcard/Download", "Mario Odyssey (EU).nsp");
        assert_eq!((asked.group, asked.ask_key.as_deref(), asked.on), (Group::Ask, Some("mario odyssey"), false));

        let in_place = guess("/storage/emulated/0/ROMs/gba", "Game.gba");
        assert_eq!(in_place.group, Group::InPlace);
        assert_eq!(guess("/sdcard/Download", "notes.xyz").group, Group::Review);
        // .iso fits psp and ps2 and nothing in the header: unsure, starts switched off.
        let unsure = guess("/sdcard/Download", "Game.iso");
        assert_eq!((unsure.group, unsure.on), (Group::Games, false));
        assert!(unsure.target.is_some());
    }

    #[test]
    fn read_script_asks_for_the_right_bytes() {
        let small = entry("a b.gba", 100);
        let big = entry("Game.iso", 1 << 30);
        let zip = entry("Pack.zip", 10_000);
        let script = read_script("/sdcard/Download", &[&small, &big, &zip]);
        assert!(script.starts_with("cd /sdcard/Download || exit 1\n"));
        assert!(script.contains("echo @@0\nhead -c 512 -- 'a b.gba'"));
        // The volume descriptor only for files that are big enough: 0x8000 / 0x40 = 512 blocks.
        assert_eq!(script.matches("@@iso").count(), 1);
        assert!(script.contains("dd if=Game.iso bs=64 skip=512 count=1"));
        assert!(script.contains("echo @@zip\ntail -c 65536 -- Pack.zip"));
    }

    #[test]
    fn read_output_is_parsed_per_file() {
        let output = "@@0\n 50 46 53 30 00\n 01\n@@iso\n 01 43 44\n@@1\n@@zip\n 00 11\n";
        let files = parse_read(output, 2);
        assert_eq!(files[0].header, vec![0x50, 0x46, 0x53, 0x30, 0, 1]);
        assert_eq!(files[0].iso_descriptor, vec![1, 0x43, 0x44]);
        assert!(files[1].header.is_empty());
        assert_eq!(files[1].zip_largest, None);
        // Missing output: empty files, judged by name.
        assert_eq!(parse_read("", 3).len(), 3);
    }

    #[test]
    fn internal_storage_spellings_are_the_same_folder() {
        assert!(same_folder("/storage/emulated/0/ROMs/gba/", "/sdcard/ROMs/gba"));
        assert!(!same_folder("/storage/emulated/01/x", "/sdcard/1/x"));
        assert!(!same_folder("/sdcard/ROMs/gba", "/sdcard/ROMs/gbc"));
    }
}
