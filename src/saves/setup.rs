//! Back up and restore the Thor's setup (issue #76): ES-DE gamelists, favorites, custom
//! collections and settings, plus the settings folders of installed emulators the user ticks.
//!
//! - Backup: every ticked folder is pulled from the Thor and everything goes into ONE dated zip on
//!   the PC (`<data folder>/setup-backups/ThorBro-setup-<date>.zip`) with a `manifest.json`.
//! - Restore: shows a preview first (per folder: new files, changed files, files that look the same),
//!   then makes a backup of the current state of exactly those folders, then merges the archive
//!   into the Thor (files from the archive overwrite, files only on the Thor stay).
//! - Only shared storage is touched (`/sdcard/...`, `/storage/<volume>/...`, `Android/data`). Saves
//!   are not part of this, they have their own sync. Covers and videos are not part of it either.
//!
//! Which folders exist is checked on the Thor; the locations are the usual ones of ES-DE and the
//! emulators, not all confirmed on a Thor (see `Candidate::checked`).
//! Used by `commands::setup_candidates`, `setup_backup`, `setup_backups`, `setup_preview`, `setup_restore`.

use super::config::state_dir;
use super::transfer::{pull_dir, tempdir};
use crate::adb::{self, sh, sh_script, shell_quote};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

const MANIFEST: &str = "manifest.json";
/// Where merged files are staged on the Thor before they are copied into place (the shell may write
/// to `Android/data`, adb push itself may not).
const REMOTE_STAGE: &str = "/data/local/tmp/thorbro-restore";

/// A folder that could go into the backup.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Candidate {
    /// Stable id, e.g. `esde-gamelists@sdcard` (also the folder name inside the zip).
    pub id: String,
    pub label: String,
    /// Absolute path on the Thor.
    pub path: String,
    /// Ticked by default (ES-DE, yes; emulator settings, no).
    pub default_on: bool,
    /// Bytes on the Thor, when known.
    pub size: u64,
    /// The location is confirmed on a real Thor.
    pub checked: bool,
}

/// What the backup remembers about one folder.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct ManifestItem {
    pub id: String,
    pub label: String,
    pub path: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Manifest {
    pub format: u32,
    pub created: String,
    pub thorbro: String,
    pub items: Vec<ManifestItem>,
}

/// A backup file for the list.
#[derive(Serialize, Debug, PartialEq)]
pub struct BackupFile {
    pub path: String,
    pub name: String,
    pub size: u64,
    pub modified: i64,
}

/// ES-DE folders below one storage root, with their labels.
const ESDE_ITEMS: &[(&str, &str, &str)] = &[
    ("gamelists", "ES-DE gamelists and favorites", "ES-DE/gamelists"),
    ("collections", "ES-DE custom collections", "ES-DE/collections"),
    ("settings", "ES-DE settings", "ES-DE/settings"),
    ("custom_systems", "ES-DE custom systems", "ES-DE/custom_systems"),
];

/// Emulator settings folders, relative to `Android/data/<package>`. `(package, name, subfolder)`.
const EMULATOR_ITEMS: &[(&str, &str, &str)] = &[
    ("dev.eden.eden_emulator", "Eden", "files/config"),
    ("dev.igawa6.edenduo", "Eden Duo", "files/config"),
    ("org.citron.citron_emu", "Citron", "files/config"),
    ("org.sudachi.sudachi_emu", "Sudachi", "files/config"),
    ("org.yuzu.yuzu_emu", "yuzu", "files/config"),
    ("org.azahar_emu.azahar", "Azahar", "files/config"),
    ("org.dolphinemu.dolphinemu", "Dolphin", "files/Config"),
    ("xyz.aethersx2.android", "AetherSX2 / NetherSX2", "files/inis"),
    ("info.cemu.cemu", "Cemu", "files/settings"),
];

fn slug_path(path: &str) -> String {
    path.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect::<String>().trim_matches('-').to_string()
}

/// The script that lists which candidate folders exist and their size in KiB (`du -sk`).
fn candidates_script(items: &[(String, String)]) -> String {
    let mut script = String::new();
    for (i, (_, path)) in items.iter().enumerate() {
        let q = shell_quote(path);
        script += &format!("[ -d {q} ] && echo \"c{i}=$(du -sk {q} 2>/dev/null | cut -f1)\"\n");
    }
    script
}

/// Which candidate folders exist on the Thor.
pub fn candidates() -> Result<Vec<Candidate>, String> {
    let mut all: Vec<(Candidate, bool)> = Vec::new();
    for (storage_label, root) in adb::storages() {
        for (key, label, rel) in ESDE_ITEMS {
            let id = format!("esde-{key}@{}", slug_path(&root));
            all.push((
                Candidate { id, label: format!("{label} ({storage_label})"), path: format!("{root}/{rel}"), default_on: true, size: 0, checked: false },
                false,
            ));
        }
    }
    for (package, name, rel) in EMULATOR_ITEMS {
        all.push((
            Candidate {
                id: format!("emu-{}", slug_path(package)),
                label: format!("{name} settings"),
                path: format!("/sdcard/Android/data/{package}/{rel}"),
                default_on: false,
                size: 0,
                checked: *package == "dev.eden.eden_emulator" || *package == "org.azahar_emu.azahar",
            },
            false,
        ));
    }
    let probe: Vec<(String, String)> = all.iter().map(|(c, _)| (c.id.clone(), c.path.clone())).collect();
    let out = sh_script(&candidates_script(&probe));
    if !out.ok && out.stdout.trim().is_empty() && out.stderr.contains("error") {
        return Err(out.err_text());
    }
    let sizes: BTreeMap<usize, u64> = out
        .stdout
        .lines()
        .filter_map(|l| {
            let (key, value) = l.strip_prefix('c')?.split_once('=')?;
            Some((key.parse().ok()?, value.trim().parse::<u64>().unwrap_or(0) * 1024))
        })
        .collect();
    Ok(all
        .into_iter()
        .enumerate()
        .filter_map(|(i, (mut c, _))| {
            c.size = *sizes.get(&i)?;
            Some(c)
        })
        .collect())
}

/// Where the backups are kept.
pub fn backups_dir() -> PathBuf {
    state_dir().join("setup-backups")
}

/// Existing backups, newest first.
pub fn list_backups() -> Vec<BackupFile> {
    let mut found: Vec<BackupFile> = fs::read_dir(backups_dir())
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "zip"))
        .filter_map(|e| {
            let meta = e.metadata().ok()?;
            let modified = meta.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs() as i64;
            Some(BackupFile { path: e.path().to_string_lossy().into_owned(), name: e.file_name().to_string_lossy().into_owned(), size: meta.len(), modified })
        })
        .collect();
    found.sort_by(|a, b| b.modified.cmp(&a.modified).then(b.name.cmp(&a.name)));
    found
}

/// Writes `root` (with `manifest`) as a zip at `out`.
fn write_zip(root: &Path, manifest: &Manifest, out: &Path) -> Result<(), String> {
    let file = fs::File::create(out).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    zip.start_file(MANIFEST, options).map_err(|e| e.to_string())?;
    zip.write_all(serde_json::to_string_pretty(manifest).map_err(|e| e.to_string())?.as_bytes()).map_err(|e| e.to_string())?;
    for entry in walkdir::WalkDir::new(root).min_depth(1).sort_by_file_name() {
        let entry = entry.map_err(|e| e.to_string())?;
        let rel = entry.path().strip_prefix(root).map_err(|e| e.to_string())?.to_string_lossy().replace('\\', "/");
        if entry.file_type().is_dir() {
            zip.add_directory(format!("{rel}/"), options).map_err(|e| e.to_string())?;
        } else if entry.file_type().is_file() {
            zip.start_file(rel, options).map_err(|e| e.to_string())?;
            let mut f = fs::File::open(entry.path()).map_err(|e| e.to_string())?;
            std::io::copy(&mut f, &mut zip).map_err(|e| e.to_string())?;
        }
    }
    zip.finish().map_err(|e| e.to_string())?;
    Ok(())
}

/// Backs up `items` (id, label, Thor path) into a new zip in `dir`. Returns the zip.
pub fn backup_to(items: &[ManifestItem], dir: &Path, prefix: &str) -> Result<PathBuf, String> {
    if items.is_empty() {
        return Err("Nothing ticked to back up.".into());
    }
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let temp = tempdir("setup-")?;
    let result: Result<PathBuf, String> = (|| {
        for item in items {
            // `pull_dir` needs a destination that doesn't exist yet.
            pull_dir(&item.path, &temp.join(&item.id)).map_err(|e| format!("{}: {e}", item.label))?;
        }
        let stamp = chrono::Local::now().format("%Y-%m-%d_%H%M%S").to_string();
        let manifest = Manifest { format: 1, created: stamp.clone(), thorbro: env!("CARGO_PKG_VERSION").into(), items: items.to_vec() };
        let out = dir.join(format!("{prefix}-{stamp}.zip"));
        write_zip(&temp, &manifest, &out)?;
        Ok(out)
    })();
    let _ = fs::remove_dir_all(&temp);
    result
}

/// Backup of the folders with these ids (from `candidates`).
pub fn backup(ids: &[String]) -> Result<BackupFile, String> {
    let wanted: Vec<ManifestItem> = candidates()?
        .into_iter()
        .filter(|c| ids.contains(&c.id))
        .map(|c| ManifestItem { id: c.id, label: c.label, path: c.path })
        .collect();
    let zip = backup_to(&wanted, &backups_dir(), "ThorBro-setup")?;
    let meta = fs::metadata(&zip).map_err(|e| e.to_string())?;
    Ok(BackupFile { path: zip.to_string_lossy().into_owned(), name: zip.file_name().unwrap().to_string_lossy().into_owned(), size: meta.len(), modified: 0 })
}

/// Reads `manifest.json` and the file list `(item id, path inside the item, size)` of a backup.
/// One file of a backup: item id, path inside the item, size.
type BackupFileEntry = (String, String, u64);

pub fn read_backup(archive: &Path) -> Result<(Manifest, Vec<BackupFileEntry>), String> {
    let file = fs::File::open(archive).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| format!("Not a ThorBro backup: {e}"))?;
    let manifest: Manifest = {
        let mut entry = zip.by_name(MANIFEST).map_err(|_| "Not a ThorBro setup backup (no manifest.json).".to_string())?;
        let mut text = String::new();
        entry.read_to_string(&mut text).map_err(|e| e.to_string())?;
        serde_json::from_str(&text).map_err(|e| format!("Broken manifest: {e}"))?
    };
    let mut files = Vec::new();
    for i in 0..zip.len() {
        let entry = zip.by_index(i).map_err(|e| e.to_string())?;
        if entry.is_dir() || entry.name() == MANIFEST {
            continue;
        }
        // Path traversal guard: no absolute paths, no `..`.
        let name = entry.name().to_string();
        if name.starts_with('/') || name.split('/').any(|p| p == "..") {
            return Err(format!("The backup contains an unsafe path: {name}"));
        }
        let Some((id, rest)) = name.split_once('/') else { continue };
        files.push((id.to_string(), rest.to_string(), entry.size()));
    }
    Ok((manifest, files))
}

/// Per folder: what a restore would do.
#[derive(Serialize, Debug, PartialEq)]
pub struct ItemPreview {
    pub id: String,
    pub label: String,
    pub path: String,
    pub files: usize,
    /// Not on the Thor yet.
    pub new: usize,
    /// On the Thor with another size: will be overwritten.
    pub changed: usize,
    /// On the Thor with the same size: look the same.
    pub same: usize,
    /// Up to 8 overwritten files, for the preview.
    pub changed_examples: Vec<String>,
    /// The storage this folder lived on isn't there (SD card removed?). Skipped.
    pub missing_root: bool,
}

/// The pure part of the preview: compares archive files with the Thor's `size|relative path` listing.
fn compare(item: &ManifestItem, archive_files: &[(String, u64)], thor: &BTreeMap<String, u64>, missing_root: bool) -> ItemPreview {
    let (mut new, mut changed, mut same) = (0, 0, 0);
    let mut examples = Vec::new();
    for (rel, size) in archive_files {
        match thor.get(rel) {
            None => new += 1,
            Some(have) if have != size => {
                changed += 1;
                if examples.len() < 8 {
                    examples.push(rel.clone());
                }
            }
            Some(_) => same += 1,
        }
    }
    ItemPreview { id: item.id.clone(), label: item.label.clone(), path: item.path.clone(), files: archive_files.len(), new, changed, same, changed_examples: examples, missing_root }
}

/// Storage root of an absolute Thor path (`/sdcard` or `/storage/<volume>`).
fn root_of(path: &str) -> String {
    let parts: Vec<&str> = path.trim_start_matches('/').split('/').collect();
    if parts.first() == Some(&"storage") && parts.len() > 1 {
        format!("/storage/{}", parts[1])
    } else {
        format!("/{}", parts.first().copied().unwrap_or(""))
    }
}

/// The preview of restoring `archive` (nothing is changed).
pub fn preview(archive: &Path) -> Result<Vec<ItemPreview>, String> {
    let (manifest, files) = read_backup(archive)?;
    let mut previews = Vec::new();
    for item in &manifest.items {
        if !item.path.starts_with("/sdcard/") && !item.path.starts_with("/storage/") {
            return Err(format!("The backup points outside the shared storage: {}", item.path));
        }
        let root = root_of(&item.path);
        let missing_root = !sh(&format!("[ -d {} ] && echo y", shell_quote(&root))).stdout.contains('y');
        let thor: BTreeMap<String, u64> = if missing_root {
            BTreeMap::new()
        } else {
            let out = sh_script(&format!("cd {} 2>/dev/null || exit 0; find . -type f -exec stat -c '%s|%n' {{}} + 2>/dev/null; exit 0", shell_quote(&item.path)));
            out.stdout
                .lines()
                .filter_map(|l| {
                    let (size, path) = l.split_once('|')?;
                    Some((path.strip_prefix("./")?.to_string(), size.trim().parse().ok()?))
                })
                .collect()
        };
        // Inside the zip the folder is stored under its pulled name: `<id>/<basename>/<rest>`.
        let base = adb::posix_basename(&item.path).to_string();
        let archive_files: Vec<(String, u64)> = files
            .iter()
            .filter(|(id, _, _)| id == &item.id)
            .filter_map(|(_, rest, size)| Some((rest.strip_prefix(&format!("{base}/"))?.to_string(), *size)))
            .collect();
        previews.push(compare(item, &archive_files, &thor, missing_root));
    }
    Ok(previews)
}

/// Restores the folders with `ids` from `archive`. A backup of their current state on the Thor is
/// made first; if that fails, nothing is restored. Returns the safety backup's path.
pub fn restore(archive: &Path, ids: &[String]) -> Result<String, String> {
    let (manifest, _) = read_backup(archive)?;
    let items: Vec<ManifestItem> = manifest.items.into_iter().filter(|i| ids.contains(&i.id)).collect();
    if items.is_empty() {
        return Err("Nothing ticked to restore.".into());
    }
    for item in &items {
        if !item.path.starts_with("/sdcard/") && !item.path.starts_with("/storage/") {
            return Err(format!("The backup points outside the shared storage: {}", item.path));
        }
        if !sh(&format!("[ -d {} ] && echo y", shell_quote(&root_of(&item.path)))).stdout.contains('y') {
            return Err(format!("{} lives on a storage that isn't there ({}). Insert it or untick this folder.", item.label, root_of(&item.path)));
        }
    }
    // Safety backup of what is on the Thor now (only folders that exist there).
    let existing: Vec<ManifestItem> = items
        .iter()
        .filter(|i| sh(&format!("[ -d {} ] && echo y", shell_quote(&i.path))).stdout.contains('y'))
        .cloned()
        .collect();
    let safety = if existing.is_empty() { String::new() } else { backup_to(&existing, &backups_dir(), "ThorBro-before-restore")?.to_string_lossy().into_owned() };

    let temp = tempdir("restore-")?;
    let result: Result<(), String> = (|| {
        let file = fs::File::open(archive).map_err(|e| e.to_string())?;
        let mut zip = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
        for i in 0..zip.len() {
            let mut entry = zip.by_index(i).map_err(|e| e.to_string())?;
            let name = entry.name().to_string();
            let Some((id, _)) = name.split_once('/') else { continue };
            if !ids.iter().any(|wanted| wanted == id) || name.split('/').any(|p| p == "..") || name.starts_with('/') {
                continue;
            }
            let dest = temp.join(&name);
            if entry.is_dir() {
                fs::create_dir_all(&dest).map_err(|e| e.to_string())?;
            } else {
                if let Some(parent) = dest.parent() {
                    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                }
                let mut out = fs::File::create(&dest).map_err(|e| e.to_string())?;
                std::io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
            }
        }
        for item in &items {
            let local = temp.join(&item.id).join(adb::posix_basename(&item.path));
            if local.is_dir() {
                merge_into(&local, &item.path)?;
            }
        }
        Ok(())
    })();
    let _ = fs::remove_dir_all(&temp);
    result?;
    Ok(safety)
}

/// Copies the contents of `local` into the Thor folder `remote`, overwriting files with the same
/// name and keeping everything else. Staged in `/data/local/tmp` because adb may not write to `Android/data`.
fn merge_into(local: &Path, remote: &str) -> Result<(), String> {
    let stage = shell_quote(REMOTE_STAGE);
    sh(&format!("rm -rf {stage}; mkdir -p {stage}"));
    let pushed = adb::run(&["push", &format!("{}/.", local.to_string_lossy()), REMOTE_STAGE]);
    if !pushed.ok {
        sh(&format!("rm -rf {stage}"));
        return Err(format!("adb push failed:\n{}", pushed.err_text()));
    }
    let r = shell_quote(remote);
    let copied = sh(&format!("mkdir -p {r} && cp -r {stage}/. {r}/ && echo OK; rm -rf {stage}"));
    if !copied.stdout.contains("OK") {
        return Err(format!("Copying into {remote} failed:\n{}", copied.err_text()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: &str, path: &str) -> ManifestItem {
        ManifestItem { id: id.into(), label: id.into(), path: path.into() }
    }

    #[test]
    fn compare_counts_new_changed_and_same() {
        let thor: BTreeMap<String, u64> = [("a.xml".to_string(), 10), ("b.xml".to_string(), 20)].into_iter().collect();
        let files = vec![("a.xml".to_string(), 10), ("b.xml".to_string(), 99), ("c.xml".to_string(), 5)];
        let p = compare(&item("x", "/sdcard/ES-DE/gamelists"), &files, &thor, false);
        assert_eq!((p.files, p.new, p.changed, p.same), (3, 1, 1, 1));
        assert_eq!(p.changed_examples, vec!["b.xml"]);
    }

    #[test]
    fn roots_are_found() {
        assert_eq!(root_of("/sdcard/ES-DE/gamelists"), "/sdcard");
        assert_eq!(root_of("/storage/1A2B-3C4D/ES-DE/x"), "/storage/1A2B-3C4D");
    }

    #[test]
    fn zip_roundtrip_with_manifest() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("tree");
        fs::create_dir_all(root.join("esde-1/gamelists/snes")).unwrap();
        fs::write(root.join("esde-1/gamelists/snes/gamelist.xml"), "<x/>").unwrap();
        let manifest = Manifest { format: 1, created: "t".into(), thorbro: "0".into(), items: vec![item("esde-1", "/sdcard/ES-DE/gamelists")] };
        let out = dir.path().join("b.zip");
        write_zip(&root, &manifest, &out).unwrap();
        let (m, files) = read_backup(&out).unwrap();
        assert_eq!(m, manifest);
        assert_eq!(files, vec![("esde-1".to_string(), "gamelists/snes/gamelist.xml".to_string(), 4)]);
    }

    #[test]
    fn a_zip_without_manifest_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("x.zip");
        let mut zip = zip::ZipWriter::new(fs::File::create(&out).unwrap());
        zip.start_file("a.txt", zip::write::SimpleFileOptions::default()).unwrap();
        zip.finish().unwrap();
        assert!(read_backup(&out).unwrap_err().contains("manifest"));
    }

    #[test]
    fn unsafe_paths_in_a_backup_are_refused() {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("evil.zip");
        let manifest = Manifest { format: 1, created: "t".into(), thorbro: "0".into(), items: vec![] };
        let mut zip = zip::ZipWriter::new(fs::File::create(&out).unwrap());
        let o = zip::write::SimpleFileOptions::default();
        zip.start_file(MANIFEST, o).unwrap();
        zip.write_all(serde_json::to_string(&manifest).unwrap().as_bytes()).unwrap();
        zip.start_file("id/../../evil", o).unwrap();
        zip.finish().unwrap();
        assert!(read_backup(&out).unwrap_err().contains("unsafe"));
    }

    #[test]
    fn candidate_script_probes_every_path() {
        let s = candidates_script(&[("a".into(), "/sdcard/ES-DE/gamelists".into()), ("b".into(), "/sdcard/x y".into())]);
        assert!(s.contains("c0=") && s.contains("c1=") && s.contains("'/sdcard/x y'"));
    }

    #[test]
    fn ids_are_unique() {
        let mut seen = std::collections::BTreeSet::new();
        for (key, _, _) in ESDE_ITEMS {
            assert!(seen.insert(format!("esde-{key}@sdcard")));
        }
        for (package, _, _) in EMULATOR_ITEMS {
            assert!(seen.insert(format!("emu-{}", slug_path(package))));
        }
    }
}
