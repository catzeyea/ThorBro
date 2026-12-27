//! The actual "continue on PC / continue on Thor" sync.
//!
//! 1. `status`    – compares both sides for the game card in the UI.
//! 2. `plan_sync` – what would happen (which side is newer, is the emulator running?), so
//!    the UI can ask the user before anything is overwritten.
//! 3. `run_sync`  – back up the target, copy, then verify with a fresh snapshot.
//!
//! Used by `commands.rs` (Tauri commands) and `cli.rs`. Builds on `snapshot.rs` and `transfer.rs`.

use super::config::{state_dir, GameCfg};
use super::extdata::{self, extdata_folder};
use super::ps2card;
use super::side_label;
use super::snapshot::{info, newest, pc_snapshot, same, thor_snapshot, try_thor_snapshot, Snap, SnapInfo};
use super::transfer::{backup_dir, backup_side, ensure_thor_parent, is_file_on, is_running, prune_backups, pull_dir, pull_file, push_dir, push_file, stop_thor_pkg};
use crate::{adb, emulators, util};
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

/// State of both sides, for the game card.
#[derive(Serialize)]
pub struct Status {
    pub pc: SnapInfo,
    pub thor: SnapInfo,
    pub same: bool,
}

/// Compares PC and Thor. Without a connected Thor, the Thor side is reported as missing.
/// An error if the Thor is connected but its save couldn't be read.
pub fn status(cfg: &GameCfg, connected: bool) -> Result<Status, String> {
    // `as_deref()` turns `Option<String>` into `Option<&str>` (borrows the text instead of copying it).
    let pc = game_snapshot("pc", cfg.pc.as_deref())?;
    let thor = if connected { game_snapshot("thor", cfg.thor.as_deref())? } else { None };
    Ok(Status { same: same(&pc, &thor), pc: info(&pc), thor: info(&thor) })
}

/// What a sync towards `target` would do. Shown to the user before `run_sync`.
#[derive(Serialize)]
pub struct Plan {
    pub target: String,
    pub src_name: String,
    pub dst_name: String,
    pub src: SnapInfo,
    pub dst: SnapInfo,
    /// The source has no save at all.
    pub empty: bool,
    /// Both sides are already identical.
    pub same: bool,
    /// The target's save is newer than the source's (overwriting it is probably a mistake).
    pub dst_newer: bool,
    /// Emulator running on the Thor that has to be closed first (only when syncing to the Thor).
    pub running_pkg: Option<String>,
    /// Why ThorBro won't write this save to the Thor (profile with `write: false`), only when
    /// syncing to the Thor. `None` = fine.
    pub blocked: Option<String>,
    /// PS2 memory cards: what is on both cards and what the sync changes per game.
    pub card: Option<CardPlan>,
}

/// The two PS2 memory cards of a sync and the difference per game (`target` is replaced by `source`).
#[derive(Serialize)]
pub struct CardPlan {
    pub source: ps2card::Card,
    pub target: ps2card::Card,
    pub diff: ps2card::Diff,
    /// Why the source card can't be copied (empty or unreadable), or `None`.
    pub refused: Option<String>,
}

/// Is this save a PS2 memory card (`.ps2` file)?
pub fn is_ps2_card(cfg: &GameCfg) -> bool {
    [&cfg.pc, &cfg.thor].into_iter().flatten().any(|path| path.to_lowercase().ends_with(".ps2"))
}

/// Reads the card at `path` on `side`; Thor cards are fetched into a temporary file first.
pub fn read_card(side: &str, path: Option<&str>) -> ps2card::Card {
    let Some(path) = path else { return ps2card::read(Path::new("")) };
    if side == "pc" {
        return ps2card::read(Path::new(path));
    }
    let temp = state_dir().join(format!("card-{}.ps2", std::process::id()));
    let card = match pull_file(path, &temp) {
        Ok(()) => ps2card::read(&temp),
        Err(_) => ps2card::read(Path::new("")),
    };
    let _ = fs::remove_file(&temp);
    card
}

/// The card plan of a sync towards `target`, or `None` if `cfg` is not a PS2 memory card.
pub fn card_plan(cfg: &GameCfg, target: &str) -> Option<CardPlan> {
    if !is_ps2_card(cfg) {
        return None;
    }
    let source_side = if target == "pc" { "thor" } else { "pc" };
    let source = read_card(source_side, cfg.side(source_side).map(String::as_str));
    let target_card = read_card(target, cfg.side(target).map(String::as_str));
    let diff = ps2card::diff(&target_card.saves, &source.saves);
    Some(CardPlan { refused: source.source_refusal().map(String::from), source, target: target_card, diff })
}

/// Package of the emulator that owns the Thor folder of `cfg`: from its profile (this also
/// works for folders outside `Android/data`, like Azahar's on the SD card), else from the path.
pub fn thor_package(cfg: &GameCfg) -> Option<String> {
    let from_profile = cfg.emulator.as_deref().and_then(|id| emulators::load().by_id(id).map(|profile| profile.package.clone()));
    from_profile.or_else(|| adb::thor_pkg(cfg.thor.as_deref()?))
}

/// The emulator of `cfg` if it is running on the Thor right now.
pub fn running_package(cfg: &GameCfg) -> Option<String> {
    thor_package(cfg).filter(|pkg| is_running(pkg))
}

/// Why ThorBro may not write the Thor save of `cfg` (the profile turns writing off), or `None`.
pub fn thor_write_block(cfg: &GameCfg) -> Option<String> {
    let id = cfg.emulator.as_deref()?;
    emulators::load().by_id(id)?.write_block()
}

/// Snapshots of both sides as `(source, destination)` for a sync towards `target`.
fn snaps_for(cfg: &GameCfg, target: &str) -> Result<(Option<Snap>, Option<Snap>), String> {
    let pc = game_snapshot("pc", cfg.pc.as_deref())?;
    let thor = game_snapshot("thor", cfg.thor.as_deref())?;
    Ok(if target == "pc" { (thor, pc) } else { (pc, thor) })
}

/// Snapshot of one side's save folder, plus the files of its 3DS extdata folder (keys prefixed
/// with `extdata::SNAP_PREFIX`), so status, plan and the check after copying cover both.
/// `None` if the save folder doesn't exist; a missing extdata folder adds nothing.
fn game_snapshot(side: &str, path: Option<&str>) -> Result<Option<Snap>, String> {
    let snap_of = |p: Option<&str>| if side == "pc" { Ok(pc_snapshot(p)) } else { try_thor_snapshot(p) };
    let Some(mut snap) = snap_of(path)? else { return Ok(None) };
    if let Some(folder) = path.and_then(extdata_folder) {
        for (rel, fingerprint) in snap_of(Some(&folder))?.unwrap_or_default() {
            snap.insert(format!("{}{rel}", extdata::SNAP_PREFIX), fingerprint);
        }
    }
    Ok(Some(snap))
}

/// The target's snapshot as far as the check after copying may compare it with the source: if
/// the source has no extdata folder, the target's extdata was left alone and is dropped here.
fn comparable_after_copy(mut after: Option<Snap>, source_has_extdata: bool) -> Option<Snap> {
    if !source_has_extdata {
        if let Some(files) = &mut after {
            files.retain(|rel, _| !rel.starts_with(extdata::SNAP_PREFIX));
        }
    }
    after
}

/// True if the snapshot is missing or contains no files.
fn is_missing_or_empty(snap: &Option<Snap>) -> bool {
    snap.as_ref().is_none_or(|files| files.is_empty())
}

/// Plans a sync towards `target` (`"pc"` or `"thor"`).
pub fn plan_sync(cfg: &GameCfg, target: &str) -> Result<Plan, String> {
    let (src, dst) = snaps_for(cfg, target)?;
    let source_side = if target == "pc" { "thor" } else { "pc" };
    Ok(Plan {
        target: target.into(),
        src_name: side_label(source_side).into(),
        dst_name: side_label(target).into(),
        empty: is_missing_or_empty(&src),
        same: same(&src, &dst),
        dst_newer: !is_missing_or_empty(&dst) && newest(&dst) > newest(&src),
        running_pkg: if target == "thor" { running_package(cfg) } else { None },
        blocked: if target == "thor" { thor_write_block(cfg) } else { None },
        card: if is_missing_or_empty(&src) { None } else { card_plan(cfg, target) },
        src: info(&src),
        dst: info(&dst),
    })
}

/// Syncs towards `target`: back up the target, copy, verify.
///
/// `stop_pkg`: emulator to close on the Thor first (from `Plan::running_pkg`, confirmed by the
/// user). Returns the backup folder, or `None` if the target had nothing to back up.
pub fn run_sync(game: &str, cfg: &GameCfg, target: &str, stop_pkg: Option<&str>) -> Result<Option<String>, String> {
    let (pc_path, thor_path) = match (&cfg.pc, &cfg.thor) {
        (Some(pc), Some(thor)) => (pc.clone(), thor.clone()),
        _ => return Err("This game is only set up on one side.".into()),
    };
    if target == "thor" {
        if let Some(reason) = thor_write_block(cfg) {
            return Err(reason);
        }
    }
    if let Some(pkg) = stop_pkg {
        stop_thor_pkg(pkg);
    }
    let (src, dst) = snaps_for(cfg, target)?;
    if is_missing_or_empty(&src) {
        return Err("There's no save on the source side.".into());
    }
    // An empty or unreadable PS2 card is never copied over a card that may hold saves.
    if is_ps2_card(cfg) {
        let source_side = if target == "pc" { "thor" } else { "pc" };
        if let Some(reason) = read_card(source_side, cfg.side(source_side).map(String::as_str)).source_refusal() {
            return Err(reason.into());
        }
    }

    let source_side = if target == "pc" { "thor" } else { "pc" };
    let source_path = if target == "pc" { &thor_path } else { &pc_path };
    let target_path = if target == "pc" { &pc_path } else { &thor_path };
    // Both extdata folders are looked up before anything is copied, so a read error stops here.
    let src_extdata = existing_extdata(source_side, source_path)?;
    let dst_extdata = existing_extdata(target, target_path)?;

    let (backup_folder, timestamp) = backup_dir(game)?;
    let backup_path = if dst.is_some() {
        let side = if target == "pc" { "pc" } else { "thor" };
        let backup = backup_folder.join(format!("{timestamp}-{side}"));
        backup_side(side, target_path, &backup)?;
        if let Some(folder) = &dst_extdata {
            let name = extdata::backup_name(&format!("{timestamp}-{side}"));
            backup_side(side, folder, &backup_folder.join(name))?;
        }
        prune_backups(&backup_folder);
        Some(backup.to_string_lossy().into_owned())
    } else {
        None
    };

    // A single save file (melonDS, PS2 memory card) replaces the target file as a whole.
    if is_file_on(source_side, source_path) {
        if target == "pc" {
            copy_file_thor_to_pc(&thor_path, &pc_path, &timestamp)?;
        } else {
            ensure_thor_parent(&thor_path);
            push_file(Path::new(&pc_path), &thor_path)?;
        }
    } else if target == "pc" {
        copy_thor_to_pc(&thor_path, &pc_path, &timestamp)?;
    } else {
        copy_pc_to_thor(&pc_path, &thor_path)?;
    }
    // 3DS extdata travels with the save, but only if the source has some: a target's extdata is
    // never removed just because the other side has none (the game may simply not use any).
    if let (Some(src_folder), Some(dst_folder)) = (&src_extdata, extdata_folder(target_path)) {
        if target == "pc" {
            copy_thor_to_pc(src_folder, &dst_folder, &format!("{timestamp}-extdata"))?;
        } else {
            copy_pc_to_thor(src_folder, &dst_folder)?;
        }
    }
    let backup_location = backup_path.clone().unwrap_or_else(|| backup_folder.to_string_lossy().into_owned());
    let after = game_snapshot(target, Some(target_path)).map_err(|e| format!("{e}\nBackup is in {backup_location}"))?;
    if !same(&src, &comparable_after_copy(after, src_extdata.is_some())) {
        return Err(format!("The files don't match after copying!\nBackup is in {backup_location}"));
    }
    Ok(backup_path)
}

/// The extdata folder belonging to `path`, if it exists on `side`.
fn existing_extdata(side: &str, path: &str) -> Result<Option<String>, String> {
    let Some(folder) = extdata_folder(path) else { return Ok(None) };
    let exists = if side == "pc" { Path::new(&folder).is_dir() } else { try_thor_snapshot(Some(&folder))?.is_some() };
    Ok(exists.then_some(folder))
}

/// Does the folder exist on `side`?
pub(super) fn folder_exists(side: &str, path: &str) -> bool {
    if side == "pc" {
        Path::new(path).is_dir()
    } else {
        thor_snapshot(Some(path)).is_some()
    }
}

/// Downloads a Thor folder into a temporary folder, then mirrors it onto the PC folder.
fn copy_thor_to_pc(thor_path: &str, pc_path: &str, timestamp: &str) -> Result<(), String> {
    let temp: PathBuf = state_dir().join(format!("neu-{timestamp}"));
    let result = pull_dir(thor_path, &temp).and_then(|_| util::mirror(&temp, Path::new(pc_path)));
    let _ = fs::remove_dir_all(&temp);
    result
}

/// Downloads a Thor save file next to the data folder, then copies it over the PC file.
fn copy_file_thor_to_pc(thor_path: &str, pc_path: &str, timestamp: &str) -> Result<(), String> {
    let temp: PathBuf = state_dir().join(format!("neu-{timestamp}.file"));
    let result = pull_file(thor_path, &temp).and_then(|_| {
        if let Some(parent) = Path::new(pc_path).parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        fs::copy(&temp, pc_path).map(|_| ()).map_err(|e| e.to_string())
    });
    let _ = fs::remove_file(&temp);
    result
}

/// Uploads a PC folder to the Thor.
fn copy_pc_to_thor(pc_path: &str, thor_path: &str) -> Result<(), String> {
    ensure_thor_parent(thor_path);
    push_dir(Path::new(pc_path), thor_path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snap_with(keys: &[&str]) -> Option<Snap> {
        Some(keys.iter().map(|key| (key.to_string(), ("hash".to_string(), 0.0, 1))).collect())
    }

    #[test]
    fn target_only_extdata_is_ignored_if_the_source_has_none() {
        let src = snap_with(&["main"]);
        let after = comparable_after_copy(snap_with(&["[extdata]/photo.bin", "main"]), false);
        assert!(same(&src, &after));
        // A missing target stays missing.
        assert!(comparable_after_copy(None, false).is_none());
    }

    #[test]
    fn extdata_is_still_checked_if_the_source_has_some() {
        let src = snap_with(&["[extdata]/photo.bin", "main"]);
        assert!(same(&src, &comparable_after_copy(src.clone(), true)));
        let extra = snap_with(&["[extdata]/old.bin", "[extdata]/photo.bin", "main"]);
        assert!(!same(&src, &comparable_after_copy(extra, true)));
    }

    #[test]
    fn pc_snapshot_includes_the_3ds_extdata() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("sdmc/Nintendo 3DS/0/0");
        let save = root.join("title/00040000/000ee000/data/00000001");
        let ext = root.join("extdata/00000000/00000ee0");
        fs::create_dir_all(&save).unwrap();
        fs::write(save.join("main"), "save").unwrap();
        let save_str = save.to_string_lossy().into_owned();
        let without = game_snapshot("pc", Some(&save_str)).unwrap().unwrap();
        assert_eq!(without.keys().collect::<Vec<_>>(), ["main"]);

        fs::create_dir_all(&ext).unwrap();
        fs::write(ext.join("photo.bin"), "x").unwrap();
        let with = game_snapshot("pc", Some(&save_str)).unwrap().unwrap();
        assert_eq!(with.keys().collect::<Vec<_>>(), ["[extdata]/photo.bin", "main"]);
        // A missing save folder stays missing, even if extdata exists.
        assert!(game_snapshot("pc", Some(&root.join("title/00040000/000ee000/data/x").to_string_lossy())).unwrap().is_none());
    }
}
