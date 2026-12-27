//! Snapshots: a "fingerprint" of a save folder (MD5, modification time and size per file).
//!
//! Two snapshots are compared to decide whether PC and Thor are in sync, which side is newer,
//! and whether a copy really arrived intact. On the PC files are hashed in Rust, on the Thor
//! with `md5sum` / `stat` in one shell call.
//!
//! Used by `sync.rs`, `import.rs` and `commands.rs` (`peek` shows what's inside a folder).

use super::cached_regex;
use crate::adb::{sh, shell_quote, tcmd};
use crate::util::{self, human, when};
use regex::Regex;
use serde::Serialize;
use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::OnceLock;

/// How many file names `info` lists for the UI.
const PREVIEW_NAMES: usize = 12;

/// Separator line between the two parts of the Thor snapshot script output.
const THOR_SNAPSHOT_SEPARATOR: &str = "===\n";

/// Printed by the Thor snapshot script if the folder doesn't exist.
const THOR_MISSING_MARKER: &str = "NOPE";

/// Last line of the Thor snapshot script; missing if the output was cut off.
const THOR_END_MARKER: &str = "END-OF-SNAPSHOT";

/// Key of the only entry in the snapshot of a single save *file* (melonDS `.sav`, a PS2 memory
/// card). The same on PC and Thor, so both compare even if the files are named differently.
pub const FILE_KEY: &str = "(save file)";

/// Printed first by the Thor snapshot script when the path is a file.
const THOR_FILE_MARKER: &str = "FILE\n";

/// One file in a snapshot: `(md5 hex, modification time in Unix seconds, size in bytes)`.
pub type FileFingerprint = (String, f64, u64);

/// Relative path -> fingerprint, sorted by path.
/// Functions return `Option<Snap>`, where `None` means "the folder doesn't exist".
pub type Snap = BTreeMap<String, FileFingerprint>;

/// Snapshot of a folder on the PC. `None` if `path` is `None` or not a folder.
pub fn pc_snapshot(path: Option<&str>) -> Option<Snap> {
    // `path?` on an `Option`: if it is `None`, return `None` from this function right away.
    let root = Path::new(path?);
    if root.is_file() {
        let hash = util::md5_file(root).ok()?;
        let size = root.metadata().map(|meta| meta.len()).unwrap_or(0);
        return Some(Snap::from([(FILE_KEY.to_string(), (hash, util::mtime_of(root), size))]));
    }
    if !root.is_dir() {
        return None;
    }
    let mut snap = Snap::new();
    for entry in walkdir::WalkDir::new(root).into_iter().filter_map(Result::ok) {
        if !entry.file_type().is_file() {
            continue;
        }
        let Ok(hash) = util::md5_file(entry.path()) else { continue };
        let size = entry.metadata().map(|meta| meta.len()).unwrap_or(0);
        snap.insert(util::rel(root, entry.path()), (hash, util::mtime_of(entry.path()), size));
    }
    Some(snap)
}

/// Snapshot of a folder on the Thor. `None` if `path` is `None` or the folder doesn't exist.
///
/// Note: if adb itself fails, the output is empty and the result is an *empty* snapshot,
/// not `None`. Use `try_thor_snapshot` wherever that difference matters.
pub fn thor_snapshot(path: Option<&str>) -> Option<Snap> {
    let output = run_thor_snapshot_script(path?);
    if output.trim() == THOR_MISSING_MARKER {
        return None;
    }
    Some(parse_thor_output(&output))
}

/// Like `thor_snapshot`, but an error if the Thor couldn't be read completely.
pub fn try_thor_snapshot(path: Option<&str>) -> Result<Option<Snap>, String> {
    let Some(path) = path else { return Ok(None) };
    check_thor_output(&run_thor_snapshot_script(path))
}

/// The script prints `md5sum` lines, a separator, `stat` lines (`mtime size name`) and an end
/// marker. Private app folders are handled transparently via `run-as` (see `adb::tcmd`).
fn run_thor_snapshot_script(path: &str) -> String {
    let quoted = shell_quote(path);
    let end = THOR_END_MARKER;
    let script = format!(
        "if [ -f {quoted} ]; then echo FILE; md5sum {quoted}; echo ===; stat -c '%Y %s %n' {quoted}; echo {end}; exit 0; fi; \
         cd {quoted} 2>/dev/null || {{ echo NOPE; exit 0; }}; find . -type f -exec md5sum {{}} + 2>/dev/null; \
         echo ===; find . -type f -exec stat -c '%Y %s %n' {{}} + 2>/dev/null; echo {end}"
    );
    sh(&tcmd(path, &script)).stdout
}

/// Parses the script output, rejecting output that is cut off (no end marker) or where not
/// every file has both an `md5sum` and a `stat` line.
fn check_thor_output(output: &str) -> Result<Option<Snap>, String> {
    if output.trim() == THOR_MISSING_MARKER {
        return Ok(None);
    }
    let incomplete = || "Couldn't read the save on the Thor completely. Check the connection and try again.".to_string();
    let body = output.trim_end().strip_suffix(THOR_END_MARKER).ok_or_else(incomplete)?;
    let (is_file, lines) = match body.strip_prefix(THOR_FILE_MARKER) {
        Some(rest) => (true, rest),
        None => (false, body),
    };
    let (md5_lines, stat_lines) = lines.split_once(THOR_SNAPSHOT_SEPARATOR).ok_or_else(incomplete)?;
    let metadata = parse_thor_stat_lines(stat_lines);
    let hashed = parse_thor_md5_lines(md5_lines, &metadata);
    let complete = hashed.len() == metadata.len() && hashed.keys().all(|name| metadata.contains_key(name));
    if !complete || (is_file && hashed.len() != 1) {
        return Err(incomplete());
    }
    Ok(Some(parse_thor_output(body)))
}

/// Parses the output of the Thor snapshot script (folder or, after `FILE`, a single file).
fn parse_thor_output(output: &str) -> Snap {
    let (is_file, output) = match output.strip_prefix(THOR_FILE_MARKER) {
        Some(rest) => (true, rest),
        None => (false, output),
    };
    let (md5_lines, stat_lines) = output.split_once(THOR_SNAPSHOT_SEPARATOR).unwrap_or((output, ""));
    let metadata = parse_thor_stat_lines(stat_lines);
    let snap = parse_thor_md5_lines(md5_lines, &metadata);
    if is_file {
        return snap.into_values().next().map(|fingerprint| Snap::from([(FILE_KEY.to_string(), fingerprint)])).unwrap_or_default();
    }
    snap
}

/// `find` prints paths as `./a/b`; we store them as `a/b`.
fn strip_dot_slash(path: &str) -> String {
    path.strip_prefix("./").unwrap_or(path).to_string()
}

/// Parses `"<mtime> <size> <path>"` lines into `path -> (mtime, size)`.
fn parse_thor_stat_lines(stat_lines: &str) -> HashMap<String, (f64, u64)> {
    let mut metadata = HashMap::new();
    for line in stat_lines.lines() {
        let mut fields = line.splitn(3, ' ');
        if let (Some(mtime), Some(size), Some(name)) = (fields.next(), fields.next(), fields.next()) {
            if let (Ok(mtime), Ok(size)) = (mtime.parse::<f64>(), size.parse::<u64>()) {
                metadata.insert(strip_dot_slash(name), (mtime, size));
            }
        }
    }
    metadata
}

/// Parses `md5sum` lines (`"<32 hex>  <path>"`) and joins them with the stat data.
fn parse_thor_md5_lines(md5_lines: &str, metadata: &HashMap<String, (f64, u64)>) -> Snap {
    static MD5_LINE_RE: OnceLock<Regex> = OnceLock::new();
    let md5_line = cached_regex(&MD5_LINE_RE, r"^([0-9a-f]{32})\s+(.*)$");
    let mut snap = Snap::new();
    for line in md5_lines.lines() {
        if let Some(captures) = md5_line.captures(line) {
            let relative = strip_dot_slash(&captures[2]);
            // `.copied()` turns `Option<&(f64, u64)>` into `Option<(f64, u64)>` (copies the tuple).
            let (mtime, size) = metadata.get(&relative).copied().unwrap_or((0.0, 0));
            snap.insert(relative, (captures[1].to_string(), mtime, size));
        }
    }
    snap
}

/// Snapshot of `path` on `side` (`"pc"` or anything else = Thor).
pub fn snapshot(side: &str, path: Option<&str>) -> Option<Snap> {
    if side == "pc" { pc_snapshot(path) } else { thor_snapshot(path) }
}

/// Human-readable one-liner, e.g. `"3 files, 1.2 MB, last changed 2024-05-01 18:30"`.
///
/// `&Option<Snap>` is a borrowed reference: the function only reads the snapshot and the caller
/// keeps ownership (like passing `const std::optional<Snap>&` in C++).
pub fn summary(snap: &Option<Snap>) -> String {
    match snap {
        None => "doesn't exist (yet)".into(),
        Some(files) if files.is_empty() => "empty".into(),
        Some(files) => {
            let total_size: u64 = files.values().map(|(_, _, size)| size).sum();
            format!(
                "{} files, {}, last changed {}",
                files.len(),
                human(total_size),
                when(newest(&Some(files.clone())))
            )
        }
    }
}

/// Newest modification time in the snapshot (`0.0` if missing or empty).
pub fn newest(snap: &Option<Snap>) -> f64 {
    snap.as_ref()
        .map(|files| files.values().map(|(_, mtime, _)| *mtime).fold(0.0, f64::max))
        .unwrap_or(0.0)
}

/// True if both snapshots exist and contain the same files with the same MD5 hashes.
/// Modification times are ignored (they may differ after copying).
pub fn same(a: &Option<Snap>, b: &Option<Snap>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => {
            a.len() == b.len()
                && a.iter().all(|(path, (hash, _, _))| b.get(path).is_some_and(|(other_hash, _, _)| other_hash == hash))
        }
        _ => false,
    }
}

/// Snapshot summary for the UI (JSON).
#[derive(Serialize)]
pub struct SnapInfo {
    pub exists: bool,
    pub files: usize,
    pub newest: f64,
    pub newest_text: String,
    pub summary: String,
    /// The first few file names, as a preview.
    pub names: Vec<String>,
}

/// Builds the UI summary of a snapshot.
pub fn info(snap: &Option<Snap>) -> SnapInfo {
    let preview_names = snap
        .as_ref()
        .map(|files| files.keys().take(PREVIEW_NAMES).cloned().collect())
        .unwrap_or_default();
    SnapInfo {
        exists: snap.is_some(),
        files: snap.as_ref().map_or(0, |files| files.len()),
        newest: newest(snap),
        newest_text: when(newest(snap)),
        summary: summary(snap),
        names: preview_names,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thor_file_output_uses_the_fixed_key() {
        let out = "FILE\n0123456789abcdef0123456789abcdef  /storage/X/ROMs/nds/Mario Kart DS.sav\n===\n1700000000 524288 /storage/X/ROMs/nds/Mario Kart DS.sav\n";
        let snap = parse_thor_output(out);
        assert_eq!(snap.len(), 1);
        assert_eq!(snap[FILE_KEY], ("0123456789abcdef0123456789abcdef".to_string(), 1_700_000_000.0, 524_288));
        let folder = "0123456789abcdef0123456789abcdef  ./a/b.bin\n===\n5 7 ./a/b.bin\n";
        assert_eq!(parse_thor_output(folder).keys().collect::<Vec<_>>(), ["a/b.bin"]);
    }

    #[test]
    fn complete_thor_output_is_accepted() {
        let folder = "0123456789abcdef0123456789abcdef  ./a/b.bin\n===\n5 7 ./a/b.bin\nEND-OF-SNAPSHOT\n";
        assert_eq!(check_thor_output(folder).unwrap().unwrap().keys().collect::<Vec<_>>(), ["a/b.bin"]);
        let file = "FILE\n0123456789abcdef0123456789abcdef  /x/a.sav\n===\n5 7 /x/a.sav\nEND-OF-SNAPSHOT\n";
        assert_eq!(check_thor_output(file).unwrap().unwrap().keys().collect::<Vec<_>>(), [FILE_KEY]);
        assert!(check_thor_output("===\nEND-OF-SNAPSHOT\n").unwrap().unwrap().is_empty());
        assert!(check_thor_output("NOPE\n").unwrap().is_none());
    }

    #[test]
    fn cut_off_thor_output_is_an_error() {
        let hash = "0123456789abcdef0123456789abcdef";
        assert!(check_thor_output("").is_err());
        assert!(check_thor_output(&format!("{hash}  ./a\n")).is_err());
        assert!(check_thor_output(&format!("{hash}  ./a\n===\n5 7 ./a\n")).is_err());
        assert!(check_thor_output("FILE\n").is_err());
    }

    #[test]
    fn incomplete_thor_output_is_an_error() {
        let hash = "0123456789abcdef0123456789abcdef";
        // `md5sum` failed for one file.
        assert!(check_thor_output(&format!("{hash}  ./a\n===\n5 7 ./a\n5 7 ./b\nEND-OF-SNAPSHOT\n")).is_err());
        // `stat` line missing.
        assert!(check_thor_output(&format!("{hash}  ./a\n===\nEND-OF-SNAPSHOT\n")).is_err());
        // A single save file that couldn't be read at all.
        assert!(check_thor_output("FILE\n===\nEND-OF-SNAPSHOT\n").is_err());
    }

    #[test]
    fn pc_file_and_folder_snapshots() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("Mcd001.ps2");
        std::fs::write(&file, b"card").unwrap();
        let snap = pc_snapshot(Some(&file.to_string_lossy())).unwrap();
        assert_eq!(snap.keys().collect::<Vec<_>>(), [FILE_KEY]);
        assert_eq!(snap[FILE_KEY].2, 4);
        assert_eq!(pc_snapshot(Some(&dir.path().to_string_lossy())).unwrap().keys().collect::<Vec<_>>(), ["Mcd001.ps2"]);
        assert!(pc_snapshot(Some(&dir.path().join("missing.ps2").to_string_lossy())).is_none());
    }
}
