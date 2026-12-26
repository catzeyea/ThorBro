//! Restoring a backup: lists the backups of one game and writes a chosen one back to the side
//! it was taken from.
//!
//! Backup folders are named `<YYYYmmdd-HHMMSS[.n]>-<pc|thor>[-before-import]`, plus an optional
//! `…-extdata` folder next to it (3DS). The current state is backed up first, like before a sync.
//!
//! Used by `commands.rs` (Tauri commands).

use super::config::{backups_root, slug, GameCfg};
use super::extdata::{self, extdata_folder};
use super::snapshot::{info, pc_snapshot, same, snapshot};
use super::sync::{folder_exists, is_ps2_card, read_card, running_package, thor_write_block};
use super::transfer::{backup_dir, backup_side, ensure_thor_parent, is_file_on, prune_backups_keeping, push_dir, push_file, stop_thor_pkg};
use super::{cached_regex, side_label};
use crate::{emulators, util};
use regex::Regex;
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// One backup as shown in the list.
#[derive(Serialize)]
pub struct Backup {
    /// Name of the backup folder, passed back to `restore_backup`.
    pub id: String,
    /// `"pc"` or `"thor"`.
    pub side: String,
    /// `YYYY-MM-DD HH:MM:SS`.
    pub time: String,
    pub summary: String,
    /// Has a 3DS extdata folder next to it.
    pub extdata: bool,
    /// Made by "Import save".
    pub before_import: bool,
}

/// Answer of `list_backups`: the backups (newest first) and what matters for writing to the Thor.
#[derive(Serialize)]
pub struct Backups {
    pub backups: Vec<Backup>,
    /// Emulator running on the Thor that has to be closed before restoring there.
    pub running_pkg: Option<String>,
    /// Why ThorBro won't write this save to the Thor, or `None`.
    pub blocked: Option<String>,
}

/// Splits a backup folder name into `(time, side, before_import)`; `None` for anything else
/// (including the `-extdata` folders).
fn parse_name(name: &str) -> Option<(String, &str, bool)> {
    static NAME_RE: OnceLock<Regex> = OnceLock::new();
    let re = cached_regex(&NAME_RE, r"^(\d{4})(\d{2})(\d{2})-(\d{2})(\d{2})(\d{2})(?:\.\d+)?-(pc|thor)(-before-import)?$");
    let c = re.captures(name)?;
    let time = format!("{}-{}-{} {}:{}:{}", &c[1], &c[2], &c[3], &c[4], &c[5], &c[6]);
    Some((time, c.get(7)?.as_str(), c.get(8).is_some()))
}

/// The backups in `folder`, newest first.
fn backups_in(folder: &Path) -> Vec<Backup> {
    let Ok(entries) = fs::read_dir(folder) else { return Vec::new() };
    let mut backups: Vec<Backup> = entries
        .flatten()
        .filter(|entry| entry.path().is_dir())
        .filter_map(|entry| {
            let id = entry.file_name().to_string_lossy().into_owned();
            let (time, side, before_import) = parse_name(&id)?;
            let side = side.to_string();
            let summary = info(&pc_snapshot(Some(&entry.path().to_string_lossy()))).summary;
            let extdata = folder.join(extdata::backup_name(&id)).is_dir();
            Some(Backup { id, side, time, summary, extdata, before_import })
        })
        .collect();
    backups.sort_by(|a, b| b.id.cmp(&a.id));
    backups
}

/// The backups of `game`. The running emulator is only looked up with a connected Thor.
pub fn list_backups(game: &str, cfg: &GameCfg, connected: bool) -> Backups {
    Backups {
        backups: backups_in(&backups_root().join(slug(game))),
        running_pkg: if connected && cfg.thor.is_some() { running_package(cfg) } else { None },
        blocked: thor_write_block(cfg),
    }
}

/// Writes the backup `id` of `game` back to its side.
///
/// `stop_pkg`: emulator to close on the Thor first (confirmed by the user). Returns the backup
/// of the state that was replaced, or `None` if there was nothing to back up.
pub fn restore_backup(game: &str, cfg: &GameCfg, id: &str, stop_pkg: Option<&str>) -> Result<Option<String>, String> {
    let (folder, timestamp) = backup_dir(game)?;
    restore_in(&folder, &timestamp, cfg, id, stop_pkg)
}

/// `restore_backup` with the backup folder and the timestamp of the new backup given.
fn restore_in(folder: &Path, timestamp: &str, cfg: &GameCfg, id: &str, stop_pkg: Option<&str>) -> Result<Option<String>, String> {
    // Only names of backup folders are accepted, so `id` can't point anywhere else.
    let (_, side, _) = parse_name(id).ok_or("That isn't a backup.")?;
    let chosen = folder.join(id);
    let files: Vec<PathBuf> = walkdir::WalkDir::new(&chosen)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_file())
        .map(|entry| entry.into_path())
        .collect();
    // Restoring an empty backup would delete the save.
    if files.is_empty() {
        return Err("This backup is empty or doesn't exist any more.".into());
    }
    let path = cfg.side(side).ok_or_else(|| format!("No folder is set up on the {} for this game.", side_label(side)))?.as_str();
    if side == "thor" {
        if let Some(reason) = thor_write_block(cfg) {
            return Err(reason);
        }
        if let Some(pkg) = stop_pkg {
            stop_thor_pkg(pkg);
        }
    }

    let current = snapshot(side, Some(path));
    // A single save file (melonDS, PS2 memory card) is replaced as a whole. If it is gone, the
    // profile or the name of the backed up file tells.
    let file_name = path.rsplit(['/', '\\']).next().unwrap_or_default();
    let file_profile = cfg.emulator.as_deref().and_then(|id| emulators::load().by_id(id).map(|profile| profile.is_file_save())).unwrap_or(false);
    let is_file = file_profile
        || is_file_on(side, path)
        || (current.is_none() && files.len() == 1 && files[0] == chosen.join(file_name));
    let source = if is_file {
        if files.len() != 1 {
            return Err("This backup doesn't hold a single save file.".into());
        }
        files[0].clone()
    } else {
        chosen.clone()
    };
    if is_file && is_ps2_card(cfg) {
        if let Some(reason) = read_card("pc", Some(&source.to_string_lossy())).source_refusal() {
            return Err(reason.into());
        }
    }

    // Back up what is there now.
    let chosen_extra = Some(folder.join(extdata::backup_name(id))).filter(|dir| dir.is_dir());
    let extra_target = extdata_folder(path);
    let mut previous = None;
    if current.is_some() {
        let name = format!("{timestamp}-{side}");
        let backup = folder.join(&name);
        backup_side(side, path, &backup)?;
        previous = Some(backup.to_string_lossy().into_owned());
    }
    if let Some(extra) = extra_target.as_deref().filter(|extra| folder_exists(side, extra)) {
        backup_side(side, extra, &folder.join(extdata::backup_name(&format!("{timestamp}-{side}"))))?;
    }
    let stamp = id.splitn(3, '-').take(2).collect::<Vec<_>>().join("-");
    prune_backups_keeping(folder, Some(&stamp));

    let location = previous.clone().unwrap_or_else(|| folder.to_string_lossy().into_owned());
    write_and_verify(side, path, &source, is_file, &location)?;
    // Like a sync: extdata is only touched if the backup has some.
    if let (Some(from), Some(to)) = (chosen_extra, extra_target) {
        write_and_verify(side, &to, &from, false, &location)?;
    }
    Ok(previous)
}

/// Writes the PC file or folder `source` to `path` on `side` and checks that it arrived intact.
/// `backup_location` is mentioned in the error message.
fn write_and_verify(side: &str, path: &str, source: &Path, is_file: bool, backup_location: &str) -> Result<(), String> {
    let written = match (side, is_file) {
        ("pc", true) => copy_file(source, Path::new(path)),
        ("pc", false) => util::mirror(source, Path::new(path)),
        (_, true) => {
            ensure_thor_parent(path);
            push_file(source, path)
        }
        (_, false) => {
            ensure_thor_parent(path);
            push_dir(source, path)
        }
    };
    written.map_err(|e| format!("{e}\nBackup is in {backup_location}"))?;
    if !same(&pc_snapshot(Some(&source.to_string_lossy())), &snapshot(side, Some(path))) {
        return Err(format!("The files don't match after restoring!\nBackup is in {backup_location}"));
    }
    Ok(())
}

/// Replaces the PC file `dest` with `source`: copy next to it, then rename, keeping the time.
fn copy_file(source: &Path, dest: &Path) -> Result<(), String> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let mut staging = dest.as_os_str().to_owned();
    staging.push(".thor-save-neu");
    let staging = PathBuf::from(staging);
    let result = fs::copy(source, &staging).and_then(|_| {
        let modified = fs::metadata(source)?;
        filetime::set_file_mtime(&staging, filetime::FileTime::from_last_modification_time(&modified))?;
        fs::rename(&staging, dest)
    });
    if result.is_err() {
        let _ = fs::remove_file(&staging);
    }
    result.map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    #[test]
    fn lists_backups_newest_first_without_extdata_folders() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["20250101-120000-pc", "20250102-120000.2-thor", "20250102-120000.2-thor-extdata", "20250103-120000-pc-before-import", "other"] {
            put(&dir.path().join(name).join("main"), "x");
        }
        let list = backups_in(dir.path());
        let ids: Vec<&str> = list.iter().map(|b| b.id.as_str()).collect();
        assert_eq!(ids, ["20250103-120000-pc-before-import", "20250102-120000.2-thor", "20250101-120000-pc"]);
        assert!(list[0].before_import && list[1].extdata && !list[2].extdata);
        assert_eq!((list[1].side.as_str(), list[1].time.as_str()), ("thor", "2025-01-02 12:00:00"));
    }

    #[test]
    fn restores_a_pc_folder_and_keeps_the_chosen_backup_when_pruning() {
        let dir = tempfile::tempdir().unwrap();
        let backups = dir.path().join("backups");
        let save = dir.path().join("save");
        put(&save.join("new"), "wrong");
        // The oldest of 15 backups is restored: the new backup must not push it out.
        for day in 1..=15 {
            put(&backups.join(format!("202501{day:02}-120000-pc")).join("main"), &format!("day {day}"));
        }
        let cfg = GameCfg { pc: Some(save.to_string_lossy().into_owned()), ..Default::default() };
        let previous = restore_in(&backups, "20250201-120000", &cfg, "20250101-120000-pc", None).unwrap().unwrap();
        assert_eq!(fs::read_to_string(save.join("main")).unwrap(), "day 1");
        assert!(!save.join("new").exists());
        assert_eq!(fs::read_to_string(Path::new(&previous).join("new")).unwrap(), "wrong");
        assert!(backups.join("20250101-120000-pc").is_dir());
        assert!(!backups.join("20250102-120000-pc").exists());
    }

    #[test]
    fn restores_a_single_save_file() {
        let dir = tempfile::tempdir().unwrap();
        let backups = dir.path().join("backups");
        let save = dir.path().join("Mario.sav");
        put(&backups.join("20250101-120000-pc/Mario.sav"), "old");
        let cfg = GameCfg { pc: Some(save.to_string_lossy().into_owned()), ..Default::default() };
        // The file is gone: it comes back as a file, not as a folder.
        assert_eq!(restore_in(&backups, "20250201-120000", &cfg, "20250101-120000-pc", None).unwrap(), None);
        assert_eq!(fs::read_to_string(&save).unwrap(), "old");
        fs::write(&save, "wrong").unwrap();
        let previous = restore_in(&backups, "20250202-120000", &cfg, "20250101-120000-pc", None).unwrap().unwrap();
        assert_eq!(fs::read_to_string(&save).unwrap(), "old");
        assert_eq!(fs::read_to_string(Path::new(&previous).join("Mario.sav")).unwrap(), "wrong");
    }

    #[test]
    fn refuses_other_names_and_empty_backups() {
        let dir = tempfile::tempdir().unwrap();
        let cfg = GameCfg { pc: Some(dir.path().join("save").to_string_lossy().into_owned()), ..Default::default() };
        fs::create_dir_all(dir.path().join("20250101-120000-pc")).unwrap();
        assert!(restore_in(dir.path(), "20250201-120000", &cfg, "20250101-120000-pc", None).is_err());
        assert!(restore_in(dir.path(), "20250201-120000", &cfg, "../save", None).is_err());
    }
}
