//! Properties of Thor files and folders (issue #119): type, size, modified time, owner and
//! permissions, the storage they are on and its free space; for folders the summed size with the
//! item counts. Two calls, so the dialog opens at once: `properties` is quick (one `stat` per
//! item, one `df`), `folder_totals` walks the folders and can take a while on big ones.
//! Read-only.

use crate::adb::{self, sh, sh_script, shell_quote};
use serde::Serialize;

/// What `stat` says about one path.
#[derive(Serialize, Debug, PartialEq, Clone)]
pub struct Props {
    pub path: String,
    pub name: String,
    pub dir: bool,
    /// Bytes for a file; for a folder the size of the folder entry itself (see `folder_totals`).
    pub size: u64,
    /// Seconds since 1970, 0 = unknown.
    pub mtime: i64,
    pub owner: String,
    /// e.g. `-rw-rw----`.
    pub mode: String,
    pub error: Option<String>,
}

/// Where the items are: the storage root and its free bytes (None = unknown).
#[derive(Serialize, Debug, PartialEq)]
pub struct StorageNote {
    pub root: String,
    pub free: Option<u64>,
}

#[derive(Serialize, Debug)]
pub struct Properties {
    pub items: Vec<Props>,
    pub storage: Option<StorageNote>,
}

/// Summed size and counts of folders.
#[derive(Serialize, Debug, PartialEq, Default)]
pub struct Totals {
    pub bytes: u64,
    pub files: u64,
    pub folders: u64,
}

/// Parses one line of `stat -c '%F|%s|%Y|%U|%A|%n'`.
pub fn parse_stat(path: &str, line: &str) -> Props {
    let name = adb::posix_basename(path).to_string();
    let parts: Vec<&str> = line.trim().splitn(6, '|').collect();
    if parts.len() < 5 {
        return Props { path: path.into(), name, dir: false, size: 0, mtime: 0, owner: String::new(), mode: String::new(), error: Some("not readable".into()) };
    }
    Props {
        path: path.into(),
        name,
        dir: parts[0].contains("directory"),
        size: parts[1].parse().unwrap_or(0),
        mtime: parts[2].parse().unwrap_or(0),
        owner: parts[3].to_string(),
        mode: parts[4].to_string(),
        error: None,
    }
}

/// Counts from `find <dir> -type f | wc -l` style output: lines `d` and `f|<size>`.
pub fn parse_totals(output: &str) -> Totals {
    let mut totals = Totals::default();
    for line in output.lines() {
        if line.trim() == "d" {
            totals.folders += 1;
        } else if let Some(size) = line.trim().strip_prefix("f|") {
            totals.files += 1;
            totals.bytes += size.parse::<u64>().unwrap_or(0);
        }
    }
    totals
}

/// Quick facts about `paths`.
pub fn properties(paths: &[String]) -> Result<Properties, String> {
    if paths.is_empty() {
        return Err("Nothing selected".into());
    }
    let mut script = String::new();
    for path in paths {
        script += &format!("stat -c '%F|%s|%Y|%U|%A|%n' -- {} 2>/dev/null || echo -\n", shell_quote(path));
    }
    let out = sh_script(&script);
    let lines: Vec<&str> = out.stdout.lines().collect();
    let items = paths.iter().enumerate().map(|(i, path)| parse_stat(path, lines.get(i).copied().unwrap_or("-"))).collect();
    let root = crate::compare::storage_root_of(&paths[0]);
    let free = crate::compare::thor_free_of(&root);
    Ok(Properties { items, storage: Some(StorageNote { root, free }) })
}

/// Total size and counts for the folders among `paths` (files count with their own size).
pub fn folder_totals(paths: &[String]) -> Totals {
    let mut total = Totals::default();
    for path in paths {
        let out = sh(&format!(
            "if [ -d {p} ]; then find {p} -type d 2>/dev/null | sed 's/.*/d/'; find {p} -type f -exec stat -c 'f|%s' -- {{}} + 2>/dev/null; else stat -c 'f|%s' -- {p} 2>/dev/null; fi",
            p = shell_quote(path)
        ));
        let part = parse_totals(&out.stdout);
        // The folder itself is not counted as an item inside itself.
        total.bytes += part.bytes;
        total.files += part.files;
        total.folders += part.folders.saturating_sub(if out.stdout.lines().any(|l| l.trim() == "d") { 1 } else { 0 });
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_stat_line() {
        let file = parse_stat("/sdcard/Download/a.nsp", "regular file|1048576|1733000000|u0_a123|-rw-rw----|/sdcard/Download/a.nsp\n");
        assert_eq!((file.dir, file.size, file.mtime), (false, 1_048_576, 1_733_000_000));
        assert_eq!((file.owner.as_str(), file.mode.as_str(), file.name.as_str()), ("u0_a123", "-rw-rw----", "a.nsp"));
        let dir = parse_stat("/sdcard/ROMs", "directory|4096|1733000001|u0_a123|drwxrws---|/sdcard/ROMs");
        assert!(dir.dir);
        let missing = parse_stat("/sdcard/gone", "-");
        assert!(missing.error.is_some());
    }

    #[test]
    fn sums_files_and_counts_folders() {
        let totals = parse_totals("d\nf|100\nd\nf|2000\nf|3\n");
        assert_eq!(totals, Totals { bytes: 2103, files: 3, folders: 2 });
    }
}
