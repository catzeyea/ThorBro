//! Library cleanup (issue #77): looks through a games folder on the Thor and reports
//!
//! - the size per console folder,
//! - duplicates: files with the same content (same size and MD5 on the Thor) and files of one
//!   console with the same game name and the same file type (e.g. `Game (USA).iso`, `Game (EU).iso`),
//! - archives that look broken: empty, wrong header, a zip without its end record (unfinished
//!   download), a CHD without its header,
//! - junk next to the games (`.nfo`, `.txt`, `.url` … directly inside a console folder).
//!
//! It only reports. Nothing is deleted here; the UI moves what the user ticks into the Trash
//! (`trash.rs`). Everything runs on the Thor in a few adb calls (`find`/`stat`, `md5sum`, `od`).
//! The archive check looks at the header and the end of the file; it can't prove that every byte
//! inside is fine. Used by `commands::cleanup_scan`.

use crate::adb::{sh_script, shell_quote};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

/// Files bigger than this are not hashed (it would take too long on the Thor).
const MAX_HASH_FILE: u64 = 1 << 30;
/// Hashing stops after this many bytes in total; the rest is reported as skipped.
const MAX_HASH_TOTAL: u64 = 8 << 30;
/// Junk is only looked for directly inside console folders. Inside game folders such files
/// belong to the game (DOS, ScummVM, PS3 …).
const JUNK_EXTS: &[&str] = &["nfo", "txt", "url", "htm", "html", "diz", "md", "rtf", "lnk", "db", "ini", "log"];
const JUNK_NAMES: &[&str] = &["thumbs.db", ".ds_store", "desktop.ini"];
/// Never reported as junk.
const KEEP_NAMES: &[&str] = &["systeminfo.txt", "gamelist.xml"];

#[derive(Serialize, Debug, PartialEq, Clone)]
pub struct FileRef {
    pub path: String,
    pub size: u64,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct SystemSize {
    pub folder: String,
    pub files: usize,
    pub bytes: u64,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct DupGroup {
    /// `identical` (same size and MD5) or `same-name` (same game name and file type, different content).
    pub kind: &'static str,
    pub files: Vec<FileRef>,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct Broken {
    pub path: String,
    pub size: u64,
    pub reason: String,
}

#[derive(Serialize, Debug, Default, PartialEq)]
pub struct Report {
    pub root: String,
    pub files: usize,
    pub bytes: u64,
    pub systems: Vec<SystemSize>,
    pub duplicates: Vec<DupGroup>,
    pub broken: Vec<Broken>,
    pub junk: Vec<FileRef>,
    /// Groups of equal-size files that were not hashed (too big or over the budget).
    pub hash_skipped: usize,
}

/// One file of the listing: path relative to the root without `./`.
#[derive(Debug, Clone, PartialEq)]
struct Entry {
    rel: String,
    size: u64,
}

impl Entry {
    fn folder(&self) -> &str {
        self.rel.split('/').next().unwrap_or("")
    }
    /// A file directly inside a console folder (`snes/game.sfc`).
    fn is_direct(&self) -> bool {
        self.rel.matches('/').count() == 1
    }
    fn name(&self) -> &str {
        self.rel.rsplit('/').next().unwrap_or(&self.rel)
    }
    fn ext(&self) -> String {
        ext_of(self.name())
    }
}

fn ext_of(name: &str) -> String {
    match name.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() => ext.to_lowercase(),
        _ => String::new(),
    }
}

/// Parses the `size|./folder/file` lines of the listing.
fn parse_listing(text: &str) -> Vec<Entry> {
    text.lines()
        .filter_map(|line| {
            let (size, path) = line.split_once('|')?;
            let rel = path.strip_prefix("./")?.to_string();
            // Files at the top of the root have no console folder.
            rel.contains('/').then_some(Entry { rel, size: size.trim().parse().ok()? })
        })
        .collect()
}

/// Is this file junk next to the games?
fn is_junk(entry: &Entry) -> bool {
    if !entry.is_direct() {
        return false;
    }
    let name = entry.name().to_lowercase();
    if KEEP_NAMES.contains(&name.as_str()) {
        return false;
    }
    JUNK_NAMES.contains(&name.as_str()) || JUNK_EXTS.contains(&entry.ext().as_str())
}

/// Game name without region/dump tags, for finding the same game twice: `Game (USA) [!].iso` and
/// `Game (Europe).iso` both become `game`. Tags that tell files of one game apart stay in
/// (disc, side, part, track, DLC, update, versions, Switch title IDs).
pub(crate) fn normalized_name(name: &str) -> String {
    let stem = match name.rsplit_once('.') {
        Some((stem, _)) if !stem.is_empty() => stem,
        _ => name,
    };
    let mut out = String::new();
    let mut tag = String::new();
    let mut close = None;
    for c in stem.chars() {
        match close {
            None if c == '(' => { close = Some(')'); tag.clear(); }
            None if c == '[' => { close = Some(']'); tag.clear(); }
            None => out.push(c),
            Some(end) if c == end => {
                if keeps_tag(&tag) {
                    out.push(' ');
                    out.push_str(&tag);
                    out.push(' ');
                }
                close = None;
            }
            Some(_) => tag.push(c),
        }
    }
    if close.is_some() {
        // Unclosed bracket: keep the rest as it is.
        out.push_str(&tag);
    }
    out.chars().filter(|c| c.is_alphanumeric()).flat_map(|c| c.to_lowercase()).collect()
}

fn keeps_tag(tag: &str) -> bool {
    let lower = tag.to_lowercase();
    ["disc", "disk", "cd", "side", "part", "track", "dlc", "update", "patch", "rev", "beta", "demo"].iter().any(|w| lower.contains(w))
        || (lower.starts_with('v') && lower.chars().skip(1).any(|c| c.is_ascii_digit()))
        || (tag.len() == 16 && tag.chars().all(|c| c.is_ascii_hexdigit()))
}

/// Groups of files of one console with the same normalized name and the same file type.
fn same_name_groups(entries: &[Entry]) -> Vec<Vec<&Entry>> {
    let mut map: BTreeMap<(String, String, String), Vec<&Entry>> = BTreeMap::new();
    for entry in entries.iter().filter(|e| e.is_direct() && !is_junk(e) && e.size > 0) {
        let key = (entry.folder().to_string(), normalized_name(entry.name()), entry.ext());
        if key.1.is_empty() {
            continue;
        }
        map.entry(key).or_default().push(entry);
    }
    map.into_values().filter(|group| group.len() > 1).collect()
}

/// Groups of equal size inside one console folder (hash candidates).
fn size_groups(entries: &[Entry]) -> Vec<Vec<&Entry>> {
    let mut map: BTreeMap<(String, u64), Vec<&Entry>> = BTreeMap::new();
    for entry in entries.iter().filter(|e| e.is_direct() && !is_junk(e) && e.size >= 1024) {
        map.entry((entry.folder().to_string(), entry.size)).or_default().push(entry);
    }
    map.into_values().filter(|group| group.len() > 1).collect()
}

/// Picks the size groups that fit the hash budget. Returns the files to hash and how many groups were left out.
fn hash_plan<'a>(groups: &[Vec<&'a Entry>]) -> (Vec<&'a Entry>, usize) {
    let mut sorted: Vec<&Vec<&Entry>> = groups.iter().collect();
    sorted.sort_by_key(|g| g[0].size);
    let (mut files, mut total, mut skipped) = (Vec::new(), 0u64, 0usize);
    for group in sorted {
        let cost = group.iter().map(|e| e.size).sum::<u64>();
        if group[0].size > MAX_HASH_FILE || total + cost > MAX_HASH_TOTAL {
            skipped += 1;
            continue;
        }
        total += cost;
        files.extend(group.iter().copied());
    }
    (files, skipped)
}

/// Parses `md5sum` output (`<hash>  <path>`; the path is what we asked for).
fn parse_hashes(text: &str) -> BTreeMap<String, String> {
    text.lines()
        .filter_map(|line| {
            let (hash, path) = line.split_once(' ')?;
            (hash.len() == 32 && hash.chars().all(|c| c.is_ascii_hexdigit())).then(|| (path.trim_start().to_string(), hash.to_lowercase()))
        })
        .collect()
}

/// Judges one archive from what the probe script printed. `None` = looks fine.
fn judge_archive(ext: &str, size: u64, magic: &str, eocd: u32) -> Option<String> {
    if size == 0 {
        return Some("empty file".into());
    }
    match ext {
        "zip" => {
            if !(magic.starts_with("504b0304") || magic.starts_with("504b0506")) {
                Some("not a zip file (wrong header)".into())
            } else if eocd == 0 {
                Some("zip is cut off (no end record), probably an unfinished download".into())
            } else {
                None
            }
        }
        "7z" => {
            if !magic.starts_with("377abcaf271c") {
                Some("not a 7z file (wrong header)".into())
            } else if size < 32 {
                Some("7z file is too small".into())
            } else {
                None
            }
        }
        "chd" => {
            if !magic.starts_with("4d436f6d70724844") {
                Some("not a CHD file (wrong header)".into())
            } else if size < 124 {
                Some("CHD file is too small".into())
            } else {
                None
            }
        }
        _ => None,
    }
}

const ARCHIVE_EXTS: &[&str] = &["zip", "7z", "chd"];

/// Shell script that probes archives: one `A|<size>|<magic hex>|<end-record count>|<path>` line each.
fn archive_script(root: &str, archives: &[&Entry]) -> String {
    let mut script = format!("cd {} || exit 1\n", shell_quote(root));
    for entry in archives {
        let file = shell_quote(&format!("./{}", entry.rel));
        script += &format!(
            "f={file}; m=$(head -c 8 \"$f\" 2>/dev/null | od -An -tx1 | tr -d ' \\n'); e=0; case \"$f\" in *.[zZ][iI][pP]) e=$(tail -c 65557 \"$f\" 2>/dev/null | od -An -tx1 | tr -d ' \\n' | grep -c 504b0506);; esac; echo \"A|{}|$m|$e|$f\"\n",
            entry.size
        );
    }
    script
}

fn parse_archive_lines(text: &str, by_path: &BTreeMap<String, &Entry>) -> Vec<(String, u64, String)> {
    let mut found = Vec::new();
    for line in text.lines() {
        let Some(rest) = line.strip_prefix("A|") else { continue };
        let mut parts = rest.splitn(4, '|');
        let (Some(size), Some(magic), Some(eocd), Some(path)) = (parts.next(), parts.next(), parts.next(), parts.next()) else { continue };
        let rel = path.strip_prefix("./").unwrap_or(path);
        let Some(entry) = by_path.get(rel) else { continue };
        let size: u64 = size.parse().unwrap_or(entry.size);
        if let Some(reason) = judge_archive(&entry.ext(), size, magic, eocd.trim().parse().unwrap_or(0)) {
            found.push((rel.to_string(), size, reason));
        }
    }
    found
}

fn absolute(root: &str, rel: &str) -> String {
    format!("{}/{}", root.trim_end_matches('/'), rel)
}

/// Builds everything but the probes' results; shared by `scan` and the tests.
fn report_from(root: &str, entries: &[Entry], hashes: &BTreeMap<String, String>, skipped: usize, broken: Vec<(String, u64, String)>) -> Report {
    let mut systems: BTreeMap<&str, (usize, u64)> = BTreeMap::new();
    for entry in entries {
        let slot = systems.entry(entry.folder()).or_default();
        slot.0 += 1;
        slot.1 += entry.size;
    }
    let mut systems: Vec<SystemSize> = systems.into_iter().map(|(folder, (files, bytes))| SystemSize { folder: folder.to_string(), files, bytes }).collect();
    systems.sort_by(|a, b| b.bytes.cmp(&a.bytes).then(a.folder.cmp(&b.folder)));

    // Identical: same console folder + size + hash.
    let mut identical: BTreeMap<(String, String), Vec<&Entry>> = BTreeMap::new();
    for entry in entries {
        if let Some(hash) = hashes.get(&format!("./{}", entry.rel)) {
            identical.entry((entry.folder().to_string(), hash.clone())).or_default().push(entry);
        }
    }
    let mut duplicates = Vec::new();
    let mut in_identical: BTreeSet<&str> = BTreeSet::new();
    for group in identical.into_values().filter(|g| g.len() > 1) {
        in_identical.extend(group.iter().map(|e| e.rel.as_str()));
        duplicates.push(DupGroup { kind: "identical", files: group.iter().map(|e| FileRef { path: absolute(root, &e.rel), size: e.size }).collect() });
    }
    for group in same_name_groups(entries) {
        // Already reported as identical? Then there is nothing new in it.
        let names: BTreeSet<&str> = group.iter().map(|e| e.rel.as_str()).collect();
        if names.iter().all(|n| in_identical.contains(n)) {
            let same_group = duplicates.iter().any(|d| d.kind == "identical" && names.iter().all(|n| d.files.iter().any(|f| f.path == absolute(root, n))));
            if same_group {
                continue;
            }
        }
        duplicates.push(DupGroup { kind: "same-name", files: group.iter().map(|e| FileRef { path: absolute(root, &e.rel), size: e.size }).collect() });
    }

    let junk = entries.iter().filter(|e| is_junk(e)).map(|e| FileRef { path: absolute(root, &e.rel), size: e.size }).collect();
    let broken = broken.into_iter().map(|(rel, size, reason)| Broken { path: absolute(root, &rel), size, reason }).collect();
    Report {
        root: root.to_string(),
        files: entries.len(),
        bytes: entries.iter().map(|e| e.size).sum(),
        systems,
        duplicates,
        broken,
        junk,
        hash_skipped: skipped,
    }
}

/// Scans the games folder `root` on the Thor.
pub fn scan(root: &str) -> Result<Report, String> {
    let list = sh_script(&format!(
        "cd {} 2>/dev/null || exit 1; find . -mindepth 2 -type f -exec stat -c '%s|%n' {{}} + 2>/dev/null; exit 0",
        shell_quote(root)
    ));
    if !list.ok && list.stdout.trim().is_empty() {
        return Err(format!("Can't read {root}: {}", list.err_text()));
    }
    let entries = parse_listing(&list.stdout);

    // Duplicates by content.
    let groups = size_groups(&entries);
    let (to_hash, skipped) = hash_plan(&groups);
    let mut hashes = BTreeMap::new();
    if !to_hash.is_empty() {
        let mut script = format!("cd {} || exit 1\n", shell_quote(root));
        for entry in &to_hash {
            script += &format!("md5sum -- {} 2>/dev/null\n", shell_quote(&format!("./{}", entry.rel)));
        }
        hashes = parse_hashes(&sh_script(&script).stdout);
    }

    // Broken archives.
    let archives: Vec<&Entry> = entries.iter().filter(|e| ARCHIVE_EXTS.contains(&e.ext().as_str())).collect();
    let mut broken = Vec::new();
    if !archives.is_empty() {
        let by_path: BTreeMap<String, &Entry> = archives.iter().map(|e| (e.rel.clone(), *e)).collect();
        broken = parse_archive_lines(&sh_script(&archive_script(root, &archives)).stdout, &by_path);
    }
    Ok(report_from(root, &entries, &hashes, skipped, broken))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(rel: &str, size: u64) -> Entry {
        Entry { rel: rel.into(), size }
    }

    #[test]
    fn listing_is_parsed_and_top_level_files_are_ignored() {
        let list = parse_listing("100|./snes/a.sfc\n5|./readme.txt\n7|./gba/x|y.gba\nbad\n");
        assert_eq!(list, vec![e("snes/a.sfc", 100), e("gba/x|y.gba", 7)]);
    }

    #[test]
    fn junk_only_directly_in_console_folders() {
        assert!(is_junk(&e("snes/readme.txt", 10)));
        assert!(is_junk(&e("snes/Game.NFO", 10)));
        assert!(is_junk(&e("snes/Thumbs.db", 10)));
        assert!(!is_junk(&e("snes/systeminfo.txt", 10)));
        assert!(!is_junk(&e("dos/Doom/readme.txt", 10)), "inside a game folder it belongs to the game");
        assert!(!is_junk(&e("snes/game.sfc", 10)));
    }

    #[test]
    fn names_ignore_region_tags_but_keep_discs_and_title_ids() {
        assert_eq!(normalized_name("Game (USA) [!].iso"), normalized_name("Game (Europe).iso"));
        assert_ne!(normalized_name("Game (Disc 1).chd"), normalized_name("Game (Disc 2).chd"));
        assert_ne!(
            normalized_name("Zelda [01007EF00011E000][BASE].xci"),
            normalized_name("Zelda [01007EF00011E800][v65536].nsp")
        );
        assert_eq!(normalized_name("Super Mario World.sfc"), "supermarioworld");
    }

    #[test]
    fn cue_and_bin_of_one_game_are_not_duplicates() {
        let entries = vec![e("psx/Game.cue", 300), e("psx/Game.bin", 5_000_000)];
        assert!(same_name_groups(&entries).is_empty());
    }

    #[test]
    fn same_name_same_type_is_found() {
        let entries = vec![e("psp/Game (USA).iso", 100), e("psp/Game (Europe).iso", 120), e("psp/Other.iso", 50)];
        let groups = same_name_groups(&entries);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].len(), 2);
    }

    #[test]
    fn hash_plan_skips_huge_files_and_respects_the_budget() {
        let big = [e("ps2/a.iso", MAX_HASH_FILE + 1), e("ps2/b.iso", MAX_HASH_FILE + 1)];
        let small = [e("ps2/c.iso", 2048), e("ps2/d.iso", 2048)];
        let groups = vec![big.iter().collect::<Vec<_>>(), small.iter().collect::<Vec<_>>()];
        let (files, skipped) = hash_plan(&groups);
        assert_eq!(files.len(), 2);
        assert_eq!(skipped, 1);
    }

    #[test]
    fn identical_files_are_reported_once_even_if_names_match() {
        let entries = vec![e("gba/Game.gba", 4096), e("gba/Game (2).gba", 4096), e("gba/Other.gba", 4096)];
        let mut hashes = BTreeMap::new();
        hashes.insert("./gba/Game.gba".to_string(), "a".repeat(32));
        hashes.insert("./gba/Game (2).gba".to_string(), "a".repeat(32));
        hashes.insert("./gba/Other.gba".to_string(), "b".repeat(32));
        let report = report_from("/sdcard/ROMs", &entries, &hashes, 0, vec![]);
        assert_eq!(report.duplicates.len(), 1);
        assert_eq!(report.duplicates[0].kind, "identical");
        assert_eq!(report.duplicates[0].files[0].path, "/sdcard/ROMs/gba/Game.gba");
    }

    #[test]
    fn systems_are_sorted_by_size() {
        let entries = vec![e("nes/a.nes", 10), e("ps2/a.iso", 5000), e("ps2/b.iso", 5000)];
        let report = report_from("/r", &entries, &BTreeMap::new(), 0, vec![]);
        assert_eq!(report.systems[0].folder, "ps2");
        assert_eq!(report.systems[0].bytes, 10000);
        assert_eq!(report.bytes, 10010);
    }

    #[test]
    fn archives_are_judged() {
        assert!(judge_archive("zip", 0, "", 0).unwrap().contains("empty"));
        assert!(judge_archive("zip", 100, "504b0304aa", 1).is_none());
        assert!(judge_archive("zip", 100, "504b0304aa", 0).unwrap().contains("cut off"));
        assert!(judge_archive("zip", 100, "ffffffff", 1).unwrap().contains("wrong header"));
        assert!(judge_archive("7z", 100, "377abcaf271c0004", 0).is_none());
        assert!(judge_archive("7z", 100, "00", 0).is_some());
        assert!(judge_archive("chd", 4096, "4d436f6d70724844", 0).is_none());
        assert!(judge_archive("chd", 4096, "0000", 0).is_some());
    }

    #[test]
    fn archive_lines_are_matched_to_entries() {
        let entry = e("nes/a.zip", 100);
        let by_path: BTreeMap<String, &Entry> = [(entry.rel.clone(), &entry)].into_iter().collect();
        let found = parse_archive_lines("A|100|504b0304|0|./nes/a.zip\nA|100|504b0304|1|./nes/other.zip\n", &by_path);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].0, "nes/a.zip");
    }

    #[test]
    fn md5sum_output_is_parsed() {
        let hashes = parse_hashes(&format!("{}  ./a/b c.iso\nnot a line\n", "A".repeat(32)));
        assert_eq!(hashes.get("./a/b c.iso"), Some(&"a".repeat(32)));
    }
}
