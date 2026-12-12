//! Early check before files are copied to a Thor storage (issue #124): is there enough free
//! space, and does the target's file system allow the file size? A FAT32 SD card refuses files of
//! 4 GiB or more, and a full storage fails halfway through a long copy. Both are found out first,
//! so the user gets one clear message instead of a late error and a partial copy.
//!
//! - `check_jobs` (used by `commands::enqueue`) checks PC -> Thor, Thor -> Thor and merge jobs.
//! - `check_moves` (used by `commands::move_paths` and `scan_move`) checks moves that cross storages
//!   (a move inside one storage is a rename and needs no space).
//! - The decision itself is `evaluate`, a pure function over sizes and a `StorageInfo`, so it is
//!   unit-tested with fake `df` / `/proc/mounts` output (`parse_df`, `parse_mount_fs`).
//! - If free space or the file system can't be read, the check says nothing: it never blocks on a
//!   guess (ThorBro warns, it doesn't lock things).

use crate::adb::{self, sh, shell_quote};
use crate::util::human;
use std::collections::BTreeMap;
use std::path::Path;

/// First file size FAT32 can't hold: 4 GiB. The limit is 4 GiB - 1 byte.
pub const FAT32_MAX_FILE: u64 = 4 * 1024 * 1024 * 1024 - 1;

/// What is known about the target storage. `None` = could not be read.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StorageInfo {
    pub free: Option<u64>,
    /// File system type from `/proc/mounts`, e.g. `vfat`, `exfat`, `ext4`.
    pub fs: Option<String>,
}

impl StorageInfo {
    pub fn is_fat32(&self) -> bool {
        matches!(self.fs.as_deref(), Some("vfat" | "fat32" | "fat" | "msdos" | "sdfat"))
    }
}

/// One thing to copy: its name, total bytes and the biggest single file inside it.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub name: String,
    pub total: u64,
    pub biggest: u64,
    pub biggest_name: String,
}

/// Result of `evaluate`.
#[derive(Debug, PartialEq)]
pub struct Verdict {
    pub needed: u64,
    pub free: Option<u64>,
    /// Names (with size) of files that FAT32 can't hold.
    pub too_big: Vec<String>,
}

/// Compares what is to be copied with the target. Pure, no adb.
pub fn evaluate(items: &[Item], info: &StorageInfo) -> Verdict {
    let needed = items.iter().map(|item| item.total).sum();
    let too_big = if info.is_fat32() {
        items
            .iter()
            .filter(|item| item.biggest > FAT32_MAX_FILE)
            .map(|item| format!("{} ({})", if item.biggest_name.is_empty() { &item.name } else { &item.biggest_name }, human(item.biggest)))
            .collect()
    } else {
        Vec::new()
    };
    Verdict { needed, free: info.free, too_big }
}

impl Verdict {
    /// The message for the user, or `None` when everything fits (or can't be judged).
    pub fn problem(&self, target: &str) -> Option<String> {
        if !self.too_big.is_empty() {
            return Some(format!(
                "{} can't go to {target}: it is formatted as FAT32, which holds no file of 4 GB or more. Options: format the SD card as exFAT, split the file, or use the internal storage.",
                self.too_big.join(", ")
            ));
        }
        match self.free {
            Some(free) if self.needed > free => Some(format!(
                "Not enough space on {target}: {} needed, {} free. Free up {} or pick another storage.",
                human(self.needed),
                human(free),
                human(self.needed - free)
            )),
            _ => None,
        }
    }
}

/// Free bytes from `df -k <path>` output (last line, column "Available").
pub fn parse_df(output: &str) -> Option<u64> {
    let line = output.lines().rfind(|line| !line.trim().is_empty())?;
    let columns: Vec<&str> = line.split_whitespace().collect();
    columns.get(3)?.parse::<u64>().ok().map(|kib| kib * 1024)
}

/// The real file system of the storage `id` (`1A2B-3C4D`) from `/proc/mounts` lines. The `/storage/<id>`
/// mount is a `fuse`/`sdcardfs` layer over the real one in `/mnt/media_rw/<id>`, so those are skipped.
pub fn parse_mount_fs(mounts: &str, id: &str) -> Option<String> {
    mounts
        .lines()
        .filter(|line| line.contains(id))
        .filter_map(|line| line.split_whitespace().nth(2))
        .find(|fs| !matches!(*fs, "fuse" | "sdcardfs" | "esdfs" | "tmpfs"))
        .map(str::to_string)
}

/// The root of the storage a Thor path is on: `/sdcard` (also `/storage/emulated/0`) or `/storage/<id>`.
pub fn storage_root(path: &str) -> String {
    let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
    match parts.as_slice() {
        ["storage", id, ..] if *id != "emulated" && *id != "self" => format!("/storage/{id}"),
        _ => "/sdcard".to_string(),
    }
}

/// Is `src` on another storage than `dest` (so a move has to copy)?
pub fn crosses_storage(src: &str, dest: &str) -> bool {
    storage_root(src) != storage_root(dest)
}

/// Reads free space and file system of the storage `root` from the Thor (two quick adb calls).
pub fn storage_info(root: &str) -> StorageInfo {
    let free = parse_df(&sh(&format!("df -k {}", shell_quote(root))).stdout);
    let fs = root.strip_prefix("/storage/").and_then(|id| parse_mount_fs(&sh("cat /proc/mounts").stdout, id));
    StorageInfo { free, fs }
}

/// Size info of a local (PC) file or folder.
pub fn measure_local(path: &Path) -> Item {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let (mut total, mut biggest, mut biggest_name) = (0u64, 0u64, String::new());
    if path.is_file() {
        total = path.metadata().map(|meta| meta.len()).unwrap_or(0);
        biggest = total;
    } else {
        for entry in walkdir::WalkDir::new(path).into_iter().filter_map(Result::ok).filter(|entry| entry.file_type().is_file()) {
            let size = entry.metadata().map(|meta| meta.len()).unwrap_or(0);
            total += size;
            if size > biggest {
                biggest = size;
                biggest_name = entry.file_name().to_string_lossy().into_owned();
            }
        }
    }
    Item { name, total, biggest, biggest_name }
}

/// Size info of a file or folder on the Thor (`du`, and `find` for files of 4 GiB or more).
pub fn measure_thor(path: &str) -> Item {
    let name = adb::posix_basename(path).to_string();
    let total = sh(&format!("du -sk {} 2>/dev/null | cut -f1", shell_quote(path))).stdout.trim().parse::<u64>().unwrap_or(0) * 1024;
    let big = sh(&format!("find {} -type f -size +4194303k 2>/dev/null | head -n 1", shell_quote(path))).stdout;
    let big = big.trim();
    let (biggest, biggest_name) = if big.is_empty() { (0, String::new()) } else { (FAT32_MAX_FILE + 1, adb::posix_basename(big).to_string()) };
    Item { name, total, biggest, biggest_name }
}

/// Checks a group of items going to one storage. Returns the problem text, if any.
fn check_group(root: &str, items: &[Item]) -> Option<String> {
    if items.is_empty() {
        return None;
    }
    let info = storage_info(root);
    evaluate(items, &info).problem(&target_label(root))
}

/// Where a job's data comes from, for `check_jobs`.
pub struct Source<'a> {
    pub path: &'a str,
    pub on_thor: bool,
    /// Known size of the data (merge jobs), 0 = measure it.
    pub known_bytes: u64,
}

/// Checks the destination of several jobs: `(dest folder on the Thor, source)`. One answer per job:
/// `None` = fine, `Some(text)` = refuse it. A file FAT32 can't hold refuses just that job. When the
/// rest doesn't fit on a storage, all remaining jobs to it are refused; the text is on the first of
/// them and the others carry an empty text (so the user sees one message).
pub fn check_jobs(jobs: &[(String, Source)]) -> Vec<Option<String>> {
    let mut answers: Vec<Option<String>> = vec![None; jobs.len()];
    let mut by_root: BTreeMap<String, Vec<(usize, Item)>> = BTreeMap::new();
    for (index, (dest, source)) in jobs.iter().enumerate() {
        let mut item = if source.on_thor { measure_thor(source.path) } else { measure_local(Path::new(source.path)) };
        if source.known_bytes > 0 {
            item.total = source.known_bytes;
        }
        by_root.entry(storage_root(dest)).or_default().push((index, item));
    }
    for (root, entries) in by_root {
        let info = storage_info(&root);
        let label = target_label(&root);
        let mut fitting: Vec<&(usize, Item)> = Vec::new();
        for entry in &entries {
            match evaluate(std::slice::from_ref(&entry.1), &info) {
                v if !v.too_big.is_empty() => answers[entry.0] = v.problem(&label),
                _ => fitting.push(entry),
            }
        }
        let items: Vec<Item> = fitting.iter().map(|entry| entry.1.clone()).collect();
        if let Some(why) = evaluate(&items, &info).problem(&label) {
            for (n, entry) in fitting.iter().enumerate() {
                answers[entry.0] = Some(if n == 0 { why.clone() } else { String::new() });
            }
        }
    }
    answers
}

fn target_label(root: &str) -> String {
    if root == "/sdcard" { "the internal storage".to_string() } else { format!("the SD card ({})", root.trim_start_matches("/storage/")) }
}

/// Checks a move of Thor paths into `dest`. Only sources on another storage than `dest` need space.
/// Returns the problem text, if any.
pub fn check_moves(sources: &[String], dest: &str) -> Option<String> {
    let root = storage_root(dest);
    let items: Vec<Item> = sources.iter().filter(|src| crosses_storage(src, dest)).map(|src| measure_thor(src)).collect();
    check_group(&root, &items)
}

#[cfg(test)]
mod tests {
    use super::*;

    const GIB: u64 = 1024 * 1024 * 1024;

    fn item(name: &str, total: u64, biggest: u64) -> Item {
        Item { name: name.into(), total, biggest, biggest_name: String::new() }
    }
    fn info(free: Option<u64>, fs: &str) -> StorageInfo {
        StorageInfo { free, fs: Some(fs.into()) }
    }

    /// Output of `df -k` from a real Android shell (header + one row).
    const DF: &str = "Filesystem       1K-blocks     Used Available Use% Mounted on\n/dev/fuse        125000000 40000000  84000000  33% /storage/1A2B-3C4D\n";
    const MOUNTS: &str = "/dev/block/vold/public:179,1 /mnt/media_rw/1A2B-3C4D vfat rw,dirsync 0 0\n/dev/fuse /storage/1A2B-3C4D fuse rw 0 0\n/dev/fuse /storage/emulated fuse rw 0 0\n";

    #[test]
    fn parses_df_and_mounts() {
        assert_eq!(parse_df(DF), Some(84_000_000 * 1024));
        assert_eq!(parse_df("df: /storage/x: No such file or directory"), None);
        assert_eq!(parse_mount_fs(MOUNTS, "1A2B-3C4D").as_deref(), Some("vfat"));
        assert_eq!(parse_mount_fs(MOUNTS, "FFFF-0000"), None);
    }

    #[test]
    fn storage_roots() {
        assert_eq!(storage_root("/sdcard/Download/a"), "/sdcard");
        assert_eq!(storage_root("/storage/emulated/0/Roms"), "/sdcard");
        assert_eq!(storage_root("/storage/1A2B-3C4D/Roms/ps2"), "/storage/1A2B-3C4D");
    }

    #[test]
    fn fat32_refuses_a_file_of_4_gb_but_exfat_takes_it() {
        let items = [item("game.iso", 5 * GIB, 5 * GIB), item("small.zip", GIB, GIB)];
        let verdict = evaluate(&items, &info(Some(100 * GIB), "vfat"));
        assert_eq!(verdict.too_big.len(), 1);
        let text = verdict.problem("the SD card").unwrap();
        assert!(text.contains("game.iso") && text.contains("FAT32") && text.contains("exFAT"), "{text}");
        assert!(evaluate(&items, &info(Some(100 * GIB), "exfat")).problem("the SD card").is_none());
    }

    #[test]
    fn a_file_just_under_4_gb_is_fine_on_fat32() {
        let items = [item("ok.bin", FAT32_MAX_FILE, FAT32_MAX_FILE)];
        assert!(evaluate(&items, &info(Some(10 * GIB), "vfat")).problem("x").is_none());
        let items = [item("big.bin", FAT32_MAX_FILE + 1, FAT32_MAX_FILE + 1)];
        assert!(evaluate(&items, &info(Some(10 * GIB), "vfat")).problem("x").is_some());
    }

    #[test]
    fn a_folder_names_its_big_file() {
        let folder = Item { name: "Game".into(), total: 6 * GIB, biggest: 5 * GIB, biggest_name: "disc.bin".into() };
        let text = evaluate(&[folder], &info(None, "vfat")).problem("t").unwrap();
        assert!(text.contains("disc.bin"), "{text}");
    }

    #[test]
    fn not_enough_space_says_needed_and_free() {
        let verdict = evaluate(&[item("a", 3 * GIB, GIB), item("b", 2 * GIB, GIB)], &info(Some(4 * GIB), "exfat"));
        assert_eq!(verdict.needed, 5 * GIB);
        let text = verdict.problem("the internal storage").unwrap();
        assert!(text.contains("5.0 GB needed") && text.contains("4.0 GB free"), "{text}");
    }

    #[test]
    fn unknown_free_space_or_fs_blocks_nothing() {
        let verdict = evaluate(&[item("a", 50 * GIB, 5 * GIB)], &StorageInfo::default());
        assert!(verdict.problem("x").is_none());
    }
}
