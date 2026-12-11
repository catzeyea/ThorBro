//! Save sync over Wi-Fi with the Thor app (issue #103, receive server API 2).
//!
//! The app lists save backups and exchanges them as zip files with this layout:
//! `backup.json` (id, name, time), `save/` (the save folder) and `extdata/` (3DS extdata, optional).
//! ThorBro keeps its own backups as folders `<stamp>-thor` and `<stamp>-thor-extdata`, so a pulled
//! zip is unpacked into exactly that form. A push never overwrites anything on the Thor, the app
//! only adds a backup.
//!
//! Used by the `wifi_saves_*` commands.

use super::config::{get_game, load_games, slug, GameCfg};
use super::extdata::{self, extdata_folder};
use super::transfer::{backup_dir, prune_backups, tempdir};
use crate::{lansend, util};
use serde::Serialize;
use std::fs;
use std::io::Write;
use std::path::Path;
use std::time::UNIX_EPOCH;

/// Differences up to this many seconds count as the same time (FAT stores 2 s steps).
const TOLERANCE: u64 = 2;

/// One game in the comparison.
#[derive(Serialize, Debug, PartialEq)]
pub struct Row {
    pub name: String,
    pub title: String,
    /// Backup id on the Thor (the id a push will use if there is none yet).
    pub id: String,
    pub thor_time: Option<u64>,
    pub pc_time: Option<u64>,
    /// `"thor"`, `"pc"`, `"same"` or `"none"` (nothing to compare).
    pub newer: String,
}

/// Which side is newer.
fn newer(pc: Option<u64>, thor: Option<u64>) -> &'static str {
    match (pc, thor) {
        (Some(p), Some(t)) if p.abs_diff(t) <= TOLERANCE => "same",
        (Some(p), Some(t)) => if t > p { "thor" } else { "pc" },
        (None, Some(_)) => "thor",
        (Some(_), None) => "pc",
        (None, None) => "none",
    }
}

/// Newest modification time (Unix seconds) of the save at `path` (a file or a folder).
fn pc_time(path: &str) -> Option<u64> {
    walkdir::WalkDir::new(path)
        .into_iter()
        .flatten()
        .filter(|e| e.file_type().is_file())
        .filter_map(|e| e.metadata().ok()?.modified().ok())
        .max()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
}

/// The id a game has on the Thor: its title ID if it has one, else the slug of its name.
fn default_id(name: &str, cfg: &GameCfg) -> String {
    cfg.title_id.clone().unwrap_or_else(|| slug(name))
}

/// Compares every game with a PC folder against the backups on the Thor.
pub fn compare(addr: &str, code: &str) -> Result<Vec<Row>, String> {
    let remote = lansend::list_backups(addr, code)?;
    let mut rows = Vec::new();
    let mut used = Vec::new();
    for (name, cfg) in load_games() {
        let title = cfg.title.clone().unwrap_or_else(|| name.clone());
        let found = remote.iter().filter(|b| !used.contains(&b.id)).filter(|b| {
            cfg.title_id.as_deref().is_some_and(|t| t.eq_ignore_ascii_case(&b.id))
                || slug(&b.name) == slug(&title)
                || slug(&b.name) == slug(&name)
        });
        // several backups of one game: the newest counts
        let found = found.max_by_key(|b| b.time);
        let thor_time = found.map(|b| b.time);
        if let Some(b) = found {
            used.push(b.id.clone());
        }
        let pc_time = cfg.pc.as_deref().and_then(pc_time);
        if thor_time.is_none() && pc_time.is_none() {
            continue;
        }
        rows.push(Row {
            newer: newer(pc_time, thor_time).into(),
            id: found.map(|b| b.id.clone()).unwrap_or_else(|| default_id(&name, &cfg)),
            name,
            title,
            thor_time,
            pc_time,
        });
    }
    Ok(rows)
}

/// Fetches backup `id` from the Thor and applies it to the PC save of `game`. The old PC save and
/// the incoming copy are kept as ThorBro backups first.
pub fn pull(game: &str, addr: &str, code: &str, id: &str) -> Result<String, String> {
    let cfg = get_game(game)?;
    let pc = cfg.pc.clone().ok_or("This game has no PC folder yet.")?;
    let temp = tempdir("wifi-pull-")?;
    let result = pull_in(game, &pc, addr, code, id, &temp);
    let _ = fs::remove_dir_all(&temp);
    result
}

fn pull_in(game: &str, pc: &str, addr: &str, code: &str, id: &str, temp: &Path) -> Result<String, String> {
    let zip = temp.join("backup.zip");
    lansend::download_backup(addr, code, id, &zip)?;
    let unpacked = temp.join("unpacked");
    unzip(&zip, &unpacked)?;
    let save = unpacked.join("save");
    if !save.is_dir() {
        return Err("The backup from the Thor has no save folder.".into());
    }

    let (folder, stamp) = backup_dir(game)?;
    // the incoming copy, in ThorBro's own backup format
    util::copy_tree(&save, &folder.join(format!("{stamp}-thor")), false)?;
    let ext_in = unpacked.join("extdata");
    if ext_in.is_dir() {
        util::copy_tree(&ext_in, &folder.join(extdata::backup_name(&format!("{stamp}-thor"))), false)?;
    }
    // what the PC has now
    let pc_path = Path::new(pc);
    let mut backup_path = folder.join(format!("{stamp}-thor"));
    if pc_path.exists() {
        let old = folder.join(format!("{stamp}-pc"));
        if pc_path.is_file() {
            fs::create_dir_all(&old).map_err(|e| e.to_string())?;
            fs::copy(pc_path, old.join(pc_path.file_name().unwrap_or_default())).map_err(|e| e.to_string())?;
        } else {
            util::copy_tree(pc_path, &old, false)?;
        }
        backup_path = old;
    }
    if pc_path.is_file() {
        let file = walkdir::WalkDir::new(&save).into_iter().flatten().find(|e| e.file_type().is_file()).ok_or("The backup from the Thor is empty.")?;
        fs::copy(file.path(), pc_path).map_err(|e| e.to_string())?;
    } else {
        util::mirror(&save, pc_path)?;
    }
    if ext_in.is_dir() {
        if let Some(target) = extdata_folder(pc).filter(|f| Path::new(f).is_dir()) {
            util::mirror(&ext_in, Path::new(&target))?;
        }
    }
    prune_backups(&folder);
    Ok(backup_path.to_string_lossy().into_owned())
}

/// Packs the PC save of `game` as a zip and sends it to the Thor under `id`.
pub fn push(game: &str, addr: &str, code: &str, id: &str) -> Result<(), String> {
    let cfg = get_game(game)?;
    let pc = cfg.pc.clone().ok_or("This game has no PC folder yet.")?;
    if !Path::new(&pc).exists() {
        return Err("There is no save on the PC.".into());
    }
    let temp = tempdir("wifi-push-")?;
    let zip = temp.join("backup.zip");
    let result = build_zip(&zip, id, cfg.title.as_deref().unwrap_or(game), &pc).and_then(|_| lansend::upload_backup(addr, code, id, &zip));
    let _ = fs::remove_dir_all(&temp);
    result
}

/// Writes the zip: `backup.json`, `save/…` and `extdata/…`.
fn build_zip(zip_path: &Path, id: &str, name: &str, pc: &str) -> Result<(), String> {
    let file = fs::File::create(zip_path).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default();
    let time = pc_time(pc).unwrap_or(0) * 1000;
    let meta = serde_json::json!({ "id": id, "name": name, "time": time });
    zip.start_file("backup.json", options).map_err(|e| e.to_string())?;
    zip.write_all(meta.to_string().as_bytes()).map_err(|e| e.to_string())?;
    add_tree(&mut zip, options, Path::new(pc), "save")?;
    if let Some(ext) = extdata_folder(pc).filter(|f| Path::new(f).is_dir()) {
        add_tree(&mut zip, options, Path::new(&ext), "extdata")?;
    }
    zip.finish().map_err(|e| e.to_string())?;
    Ok(())
}

/// Adds a file, or all files of a folder, below `prefix/` in the zip.
fn add_tree(zip: &mut zip::ZipWriter<fs::File>, options: zip::write::SimpleFileOptions, root: &Path, prefix: &str) -> Result<(), String> {
    for entry in walkdir::WalkDir::new(root).sort_by_file_name().into_iter().flatten().filter(|e| e.file_type().is_file()) {
        let rel = if root.is_file() {
            entry.file_name().to_string_lossy().into_owned()
        } else {
            entry.path().strip_prefix(root).unwrap_or(entry.path()).to_string_lossy().replace('\\', "/")
        };
        zip.start_file(format!("{prefix}/{rel}"), options).map_err(|e| e.to_string())?;
        let mut src = fs::File::open(entry.path()).map_err(|e| format!("Couldn't read {}: {e}", entry.path().display()))?;
        std::io::copy(&mut src, zip).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Unpacks `zip` into `dest`; entries with unsafe paths are skipped.
fn unzip(zip_path: &Path, dest: &Path) -> Result<(), String> {
    let file = fs::File::open(zip_path).map_err(|e| e.to_string())?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| format!("The backup from the Thor isn't a valid zip: {e}"))?;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
        let Some(rel) = entry.enclosed_name() else { continue };
        let out = dest.join(rel);
        if entry.is_dir() {
            fs::create_dir_all(&out).map_err(|e| e.to_string())?;
            continue;
        }
        if let Some(parent) = out.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut target = fs::File::create(&out).map_err(|e| e.to_string())?;
        std::io::copy(&mut entry, &mut target).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newer_side() {
        assert_eq!(newer(Some(100), Some(200)), "thor");
        assert_eq!(newer(Some(300), Some(200)), "pc");
        assert_eq!(newer(Some(200), Some(201)), "same");
        assert_eq!(newer(None, Some(1)), "thor");
        assert_eq!(newer(None, None), "none");
    }

    #[test]
    fn zip_roundtrip_keeps_layout() {
        let dir = tempfile::tempdir().unwrap();
        let save = dir.path().join("save");
        fs::create_dir_all(save.join("sub")).unwrap();
        fs::write(save.join("a.sav"), b"1").unwrap();
        fs::write(save.join("sub/b.sav"), b"22").unwrap();
        let zip = dir.path().join("b.zip");
        build_zip(&zip, "ID1", "Game", save.to_str().unwrap()).unwrap();
        let out = dir.path().join("out");
        unzip(&zip, &out).unwrap();
        assert!(out.join("backup.json").is_file());
        assert_eq!(fs::read(out.join("save/sub/b.sav")).unwrap(), b"22");
    }
}
