//! Compare the games folder on the PC with the one on the Thor (issue #97): per console which
//! games are only on the PC, only on the Thor, or on both, and which "both" have another size.
//!
//! - Both sides are expected as `<root>/<console>/<game>` (a game is a file or a folder), like the
//!   games folder of ES-DE. Hidden names, `systeminfo.txt`, `gamelist.xml` and media folders are ignored.
//! - Games match by console folder (case-insensitive) and normalized name (region and dump tags
//!   removed, see `cleanup::normalized_name`) plus the file type. Folders only match by name.
//! - Files with the same name but another size are listed separately, never called equal.
//!   Contents are not hashed: that would mean reading every game on both sides.
//! - Nothing is copied here. The UI queues the copy jobs the user confirms.
//!
//! Used by `commands::compare_plan`.

use crate::adb::{sh_script, shell_quote};
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::Path;

/// One game on one side.
#[derive(Serialize, Debug, PartialEq, Clone)]
pub struct Game {
    pub console: String,
    pub name: String,
    pub path: String,
    /// Bytes for a file, `None` for a folder (not summed up).
    pub size: Option<u64>,
}

/// A game on both sides with different file sizes.
#[derive(Serialize, Debug, PartialEq)]
pub struct Differs {
    pub pc: Game,
    pub thor: Game,
}

#[derive(Serialize, Debug, PartialEq, Default)]
pub struct Console {
    pub console: String,
    pub only_pc: Vec<Game>,
    pub only_thor: Vec<Game>,
    pub both: usize,
    pub differ: Vec<Differs>,
}

#[derive(Serialize, Debug, PartialEq, Default)]
pub struct Report {
    pub consoles: Vec<Console>,
    /// Bytes needed on the Thor / on the PC to copy everything that is missing (files only).
    pub bytes_to_thor: u64,
    pub bytes_to_pc: u64,
    /// Folders have no known size: how many missing games are folders.
    pub folders_unsized: usize,
    /// Free bytes on the storage the Thor folder is on, when known.
    pub thor_free: Option<u64>,
}

fn skip_name(name: &str) -> bool {
    let lower = name.to_lowercase();
    name.starts_with('.') || ["systeminfo.txt", "gamelist.xml", "media", "downloaded_media", "images", "videos"].contains(&lower.as_str())
}

/// Key two games must share to be the same game.
fn key(game: &Game) -> (String, String) {
    let ext = if game.size.is_some() { game.name.rsplit_once('.').map(|(_, e)| e.to_lowercase()).unwrap_or_default() } else { String::new() };
    (game.console.to_lowercase(), format!("{}.{}", crate::cleanup::normalized_name(&game.name), ext))
}

/// The comparison itself (pure, unit tested).
pub fn diff(pc: Vec<Game>, thor: Vec<Game>) -> Report {
    let mut by_console: BTreeMap<String, Console> = BTreeMap::new();
    let mut thor_by_key: BTreeMap<(String, String), Game> = BTreeMap::new();
    for g in thor {
        thor_by_key.entry(key(&g)).or_insert(g);
    }
    let mut report = Report::default();
    let mut seen = std::collections::BTreeSet::new();
    for g in pc {
        let k = key(&g);
        let entry = by_console.entry(k.0.clone()).or_insert_with(|| Console { console: g.console.clone(), ..Default::default() });
        match thor_by_key.get(&k) {
            Some(t) => {
                seen.insert(k);
                match (g.size, t.size) {
                    (Some(a), Some(b)) if a != b => entry.differ.push(Differs { pc: g, thor: t.clone() }),
                    _ => entry.both += 1,
                }
            }
            None => {
                match g.size {
                    Some(s) => report.bytes_to_thor += s,
                    None => report.folders_unsized += 1,
                }
                entry.only_pc.push(g);
            }
        }
    }
    for (k, g) in thor_by_key {
        if seen.contains(&k) {
            continue;
        }
        let entry = by_console.entry(k.0.clone()).or_insert_with(|| Console { console: g.console.clone(), ..Default::default() });
        match g.size {
            Some(s) => report.bytes_to_pc += s,
            None => report.folders_unsized += 1,
        }
        entry.only_thor.push(g);
    }
    report.consoles = by_console.into_values().collect();
    for c in &mut report.consoles {
        c.only_pc.sort_by_key(|g| g.name.to_lowercase());
        c.only_thor.sort_by_key(|g| g.name.to_lowercase());
    }
    report
}

/// `<root>/<console>/<game>` on the PC.
fn read_pc(root: &str) -> Result<Vec<Game>, String> {
    let mut out = Vec::new();
    let consoles = std::fs::read_dir(root).map_err(|e| format!("Couldn't read {root}: {e}"))?;
    for c in consoles.filter_map(Result::ok) {
        let cname = c.file_name().to_string_lossy().to_string();
        if !c.path().is_dir() || skip_name(&cname) {
            continue;
        }
        let Ok(games) = std::fs::read_dir(c.path()) else { continue };
        for g in games.filter_map(Result::ok) {
            let name = g.file_name().to_string_lossy().to_string();
            if skip_name(&name) {
                continue;
            }
            let meta = g.metadata().ok();
            let size = if g.path().is_dir() { None } else { meta.map(|m| m.len()) };
            out.push(Game { console: cname.clone(), name, path: path_text(&g.path()), size });
        }
    }
    Ok(out)
}

fn path_text(p: &Path) -> String {
    p.to_string_lossy().to_string()
}

/// Parses the Thor listing: lines `d|<name path below root>` / `f|<size>|<path below root>`.
pub fn parse_thor(root: &str, text: &str) -> Vec<Game> {
    let root = root.trim_end_matches('/');
    text.lines()
        .filter_map(|line| {
            let mut parts = line.splitn(3, '|');
            let (kind, a, b) = (parts.next()?, parts.next()?, parts.next());
            let (size, rel) = match (kind, b) {
                ("f", Some(rel)) => (Some(a.parse::<u64>().ok()?), rel),
                ("d", _) => (None, if let Some(rel) = b { rel } else { a }),
                _ => return None,
            };
            let (console, name) = rel.split_once('/')?;
            if name.contains('/') || skip_name(console) || skip_name(name) {
                return None;
            }
            Some(Game { console: console.to_string(), name: name.to_string(), path: format!("{root}/{rel}"), size })
        })
        .collect()
}

fn read_thor(root: &str) -> Result<Vec<Game>, String> {
    let script = format!(
        "cd {} || exit 1; for p in */*; do [ -e \"$p\" ] || continue; if [ -d \"$p\" ]; then echo \"d|0|$p\"; else stat -c 'f|%s|%n' -- \"$p\"; fi; done; exit 0",
        shell_quote(root)
    );
    let out = sh_script(&script);
    if !out.ok && out.stdout.is_empty() {
        return Err(format!("Couldn't read {root} on the Thor: {}", out.err_text()));
    }
    Ok(parse_thor(root, &out.stdout))
}

/// Root of the storage a Thor path is on: `/sdcard` or `/storage/<id>`.
pub fn storage_root_of(path: &str) -> String {
    match path.strip_prefix("/storage/").and_then(|rest| rest.split('/').next()) {
        Some(id) if !id.is_empty() && id != "emulated" && id != "self" => format!("/storage/{id}"),
        _ => "/sdcard".to_string(),
    }
}

/// Free bytes of the storage `root` is on (`df -k`).
pub fn thor_free_of(root: &str) -> Option<u64> {
    thor_free(root)
}

/// Free bytes of the storage `root` is on (`df -k`).
fn thor_free(root: &str) -> Option<u64> {
    let out = crate::adb::sh(&format!("df -k {} | tail -n 1", shell_quote(root)));
    let cols: Vec<&str> = out.stdout.split_whitespace().collect();
    cols.get(3)?.parse::<u64>().ok().map(|k| k * 1024)
}

/// Compares the PC games folder with the Thor games folder.
pub fn compare(pc_root: &str, thor_root: &str) -> Result<Report, String> {
    let pc = read_pc(pc_root)?;
    let thor = read_thor(thor_root)?;
    let mut report = diff(pc, thor);
    report.thor_free = thor_free(thor_root);
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(console: &str, name: &str, size: u64) -> Game {
        Game { console: console.into(), name: name.into(), path: format!("/x/{console}/{name}"), size: Some(size) }
    }
    fn folder(console: &str, name: &str) -> Game {
        Game { console: console.into(), name: name.into(), path: format!("/x/{console}/{name}"), size: None }
    }

    #[test]
    fn splits_into_pc_only_thor_only_both_and_differing() {
        let pc = vec![file("psp", "A (USA).iso", 100), file("psp", "B.iso", 50), file("nes", "C.nes", 1), folder("wiiu", "D")];
        let thor = vec![file("PSP", "A (Europe).iso", 100), file("psp", "E.iso", 70), file("nes", "C.nes", 2), folder("wiiu", "D")];
        let r = diff(pc, thor);
        let psp = r.consoles.iter().find(|c| c.console == "psp").unwrap();
        assert_eq!(psp.both, 1, "same game despite region tag and console case");
        assert_eq!(psp.only_pc.iter().map(|g| g.name.as_str()).collect::<Vec<_>>(), vec!["B.iso"]);
        assert_eq!(psp.only_thor.iter().map(|g| g.name.as_str()).collect::<Vec<_>>(), vec!["E.iso"]);
        let nes = r.consoles.iter().find(|c| c.console == "nes").unwrap();
        assert_eq!((nes.both, nes.differ.len()), (0, 1), "another size is listed apart");
        let wiiu = r.consoles.iter().find(|c| c.console == "wiiu").unwrap();
        assert_eq!(wiiu.both, 1);
        assert_eq!((r.bytes_to_thor, r.bytes_to_pc), (50, 70));
    }

    #[test]
    fn same_name_with_another_file_type_is_another_game() {
        let r = diff(vec![file("psp", "A.iso", 1)], vec![file("psp", "A.cso", 1)]);
        assert_eq!((r.consoles[0].only_pc.len(), r.consoles[0].only_thor.len(), r.consoles[0].both), (1, 1, 0));
    }

    #[test]
    fn thor_listing_is_parsed_and_noise_is_skipped() {
        let text = "f|100|psp/A.iso\nd|0|wiiu/Game\nf|5|psp/systeminfo.txt\nf|9|.hidden/x\nf|3|psp/sub/deep.iso\nd|0|media/foo\nweird\n";
        let g = parse_thor("/sdcard/ROMs/", text);
        assert_eq!(g.iter().map(|g| g.path.as_str()).collect::<Vec<_>>(), vec!["/sdcard/ROMs/psp/A.iso", "/sdcard/ROMs/wiiu/Game"]);
        assert_eq!(g[0].size, Some(100));
        assert_eq!(g[1].size, None);
    }

    #[test]
    fn pc_folder_is_read() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("psp")).unwrap();
        std::fs::write(dir.path().join("psp/A.iso"), b"abc").unwrap();
        std::fs::write(dir.path().join("psp/systeminfo.txt"), b"x").unwrap();
        let g = read_pc(&dir.path().to_string_lossy()).unwrap();
        assert_eq!(g.len(), 1);
        assert_eq!((g[0].console.as_str(), g[0].size), ("psp", Some(3)));
    }
}
