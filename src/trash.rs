//! The Trash on the Thor, shared with the Android app (`Trash.kt`): one per storage,
//! `<storage>/ThorBro/trash/files/` holds the items and `info/<name>.json` what is known about them
//! (`{"name","origin","deletedAt","size","isDir"}`, the same json the Android app writes).
//!
//! - Move to Trash: `info/<name>.json.tmp` is written, renamed to `.json`, then the item is renamed
//!   into `files/` with one `mv` (same storage, never a copy). A taken name gets a counter.
//! - Restore: the item is moved back first (a taken name gets a counter, nothing is overwritten),
//!   then its json is deleted. If the saved place can't be used, the UI asks for another folder.
//! - Listing cleans up leftover `*.json.tmp` and json files whose item is gone. An item without a
//!   json is never removed automatically ("origin unknown").
//! - Empty / delete for good: the only real delete. Only items directly in `files/` are deleted.
//! - Nothing happens if one of the Trash folders is a symbolic link.
//!
//! Internal storage is written as `/storage/emulated/0/...` in `origin`, like the Android app does,
//! so an item trashed on the PC can be restored on the Thor and the other way round.
//! Used by `commands.rs` (`trash_paths`, `trash_list`, `trash_restore`, `trash_delete`).

use crate::adb::{self, sh, shell_quote};
use crate::files::{self, join_remote, keep_both, ItemResult};
use crate::protection::{canonical_root, split_storage, Guard};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// The Trash folder below a storage root.
pub const DIR: &str = "ThorBro/trash";
const FILES: &str = "files";
const INFO: &str = "info";
const JSON: &str = ".json";
const TMP: &str = ".json.tmp";

/// What the Trash knows about one item (the Android app's `TrashInfo`).
#[derive(Serialize, Deserialize, Debug, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct TrashInfo {
    /// The original name (the item in `files/` may carry a counter).
    pub name: String,
    /// The original absolute path.
    pub origin: String,
    /// Milliseconds since 1970.
    #[serde(default)]
    pub deleted_at: i64,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub is_dir: bool,
}

/// One item in the Trash, as the UI shows it.
#[derive(Serialize, Debug, PartialEq, Clone)]
pub struct TrashItem {
    /// Storage root, e.g. `/sdcard`.
    pub root: String,
    /// Path of the item in `files/`.
    pub path: String,
    /// Name to show: the original name, or the name in `files/` if the origin is unknown.
    pub name: String,
    /// Where it came from, in the PC app's spelling (`/sdcard/...`). `None` = unknown.
    pub origin: Option<String>,
    /// Milliseconds since 1970 (0 if unknown).
    pub deleted_at: i64,
    pub size: u64,
    pub dir: bool,
}

/// `<root>/ThorBro/trash`.
fn trash_dir(root: &str) -> String {
    join_remote(root, DIR)
}

/// `origin` in the Android app's spelling: internal storage as `/storage/emulated/0`.
pub(crate) fn android_path(path: &str) -> String {
    match path.strip_prefix("/sdcard") {
        Some(rest) if rest.is_empty() || rest.starts_with('/') => format!("/storage/emulated/0{rest}"),
        _ => path.to_string(),
    }
}

/// `path` in the PC app's spelling (`/sdcard/...` for internal storage).
pub(crate) fn pc_path(path: &str) -> String {
    match split_storage(path) {
        Some((root, parts)) if parts.is_empty() => canonical_root(&root),
        Some((root, parts)) => format!("{}/{}", canonical_root(&root), parts.join("/")),
        None => path.to_string(),
    }
}

/// The storage root of `path` in the PC app's spelling, or `None`.
fn root_of(path: &str) -> Option<String> {
    split_storage(path).map(|(root, _)| canonical_root(&root))
}

/// Shell snippet that makes sure the Trash folders of `root` exist and none of them is a link.
/// Prints `ok` when they can be used.
fn ensure_dirs_script(root: &str, create: bool) -> String {
    let make = if create { "mkdir \"$d\" 2>/dev/null || exit 0" } else { "exit 0" };
    format!(
        "cd {} 2>/dev/null || exit 0; for d in ThorBro ThorBro/trash ThorBro/trash/files ThorBro/trash/info; do \
         [ -L \"$d\" ] && exit 0; [ -d \"$d\" ] || {{ {make}; }}; [ -d \"$d\" ] || exit 0; done; \
         [ -e ThorBro/trash/.nomedia ] || : > ThorBro/trash/.nomedia 2>/dev/null; echo ok",
        shell_quote(root)
    )
}

fn dirs_usable(root: &str, create: bool) -> bool {
    sh(&ensure_dirs_script(root, create)).stdout.lines().any(|line| line.trim() == "ok")
}

/// Names in `files/` and `info/` of a Trash (lowercase, the storage ignores case).
fn taken_names(root: &str) -> BTreeSet<String> {
    let trash = trash_dir(root);
    let out = sh(&format!("ls -1a {} {} 2>/dev/null", shell_quote(&join_remote(&trash, FILES)), shell_quote(&join_remote(&trash, INFO))));
    out.stdout.lines().map(|line| line.trim().to_lowercase()).filter(|name| !name.is_empty() && !name.ends_with(':')).collect()
}

fn now_millis() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

/// The shell snippet for moving one item into the Trash (see the module comment). Prints
/// `<index>|ok` or `<index>|err|<message>`.
fn move_in_step(index: usize, item: &str, trash: &str, name: &str, info: &TrashInfo) -> String {
    let json = serde_json::to_string(info).unwrap_or_default();
    let tmp = shell_quote(&format!("{trash}/{INFO}/{name}{TMP}"));
    let json_file = shell_quote(&format!("{trash}/{INFO}/{name}{JSON}"));
    let target = shell_quote(&format!("{trash}/{FILES}/{name}"));
    format!(
        "if [ -e {target} ] || [ -e {json_file} ]; then echo '{index}|err|name taken in the Trash'; \
         elif ! printf '%s' {json} > {tmp} || ! mv -- {tmp} {json_file}; then rm -f {tmp}; echo '{index}|err|can'\\''t write to the Trash'; \
         elif o=$(mv -- {src} {target} 2>&1); then echo '{index}|ok'; \
         else rm -f {json_file}; echo \"{index}|err|$o\" | head -n 1; fi\n",
        json = shell_quote(&json),
        src = shell_quote(item),
    )
}

/// Moves `paths` into the Trash of their storage. One result per path; refused ones (protected,
/// not on a known storage, Trash folder unusable) are not touched.
pub fn move_in(paths: &[String], guard: &Guard) -> Vec<ItemResult> {
    let mut errors: Vec<Option<String>> = paths.iter().map(|path| guard.cut_refusal(path)).collect();
    let roots: Vec<Option<String>> = paths.iter().map(|path| root_of(path)).collect();
    for (error, root) in errors.iter_mut().zip(&roots) {
        if error.is_none() && root.is_none() {
            *error = Some("Not on a known storage".into());
        }
    }
    let dirs = files::source_dirs(paths);
    let sizes = files::remote_sizes(paths);
    let mut usable: BTreeMap<String, bool> = BTreeMap::new();
    let mut taken: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut script = String::new();
    let mut targets: Vec<Option<String>> = vec![None; paths.len()];
    let time = now_millis();
    for (index, path) in paths.iter().enumerate() {
        let (Some(root), None) = (&roots[index], &errors[index]) else { continue };
        if !*usable.entry(root.clone()).or_insert_with(|| dirs_usable(root, true)) {
            errors[index] = Some("The Trash folder can't be used".into());
            continue;
        }
        let names = taken.entry(root.clone()).or_insert_with(|| taken_names(root));
        let original = adb::posix_basename(path.trim_end_matches('/')).to_string();
        let name = keep_both(&original, dirs[index], |candidate| {
            let lower = candidate.to_lowercase();
            names.contains(&lower) || names.contains(&format!("{lower}{JSON}")) || names.contains(&format!("{lower}{TMP}"))
        });
        names.insert(name.to_lowercase());
        names.insert(format!("{}{JSON}", name.to_lowercase()));
        let info = TrashInfo {
            name: original,
            origin: android_path(path.trim_end_matches('/')),
            deleted_at: time,
            size: sizes[index].unwrap_or(0),
            is_dir: dirs[index],
        };
        let trash = trash_dir(root);
        script += &move_in_step(index, path.trim_end_matches('/'), &trash, &name, &info);
        targets[index] = Some(format!("{trash}/{FILES}/{name}"));
    }
    let answers = if script.is_empty() { vec![None; paths.len()] } else { files::parse_batch_output(&adb::sh_script(&script).stdout, paths.len()) };
    paths
        .iter()
        .enumerate()
        .map(|(index, path)| {
            let name = adb::posix_basename(path.trim_end_matches('/'));
            let error = match (&errors[index], &answers[index]) {
                (Some(why), _) => Some(format!("{name}: {why}")),
                (None, Some(Ok(()))) => None,
                (None, Some(Err(why))) => Some(format!("{name}: {}", if why.is_empty() { "failed" } else { why })),
                (None, None) => Some(format!("{name}: no answer from the Thor")),
            };
            let target = if error.is_none() { targets[index].clone() } else { None };
            ItemResult { path: path.clone(), error, target }
        })
        .collect()
}

// --- Listing ---------------------------------------------------------------------------------------

/// Shell script that lists one Trash: `@@F <type>|<size>|<mtime>|<name>` per item in `files/`,
/// `@@J <file name>` followed by the json for every `info/*.json`, `@@T <name>` per leftover tmp.
fn list_script(root: &str) -> String {
    let trash = shell_quote(&trash_dir(root));
    format!(
        "cd {trash}/files 2>/dev/null || exit 0; cd ..; echo @@OK; \
         cd files; for f in * .[!.]* ..?*; do [ -e \"$f\" ] || [ -L \"$f\" ] || continue; echo \"@@F $(stat -c '%F|%s|%Y' -- \"$f\")|$f\"; done; cd ../info; \
         for f in * .[!.]* ..?*; do case \"$f\" in *.json.tmp) echo \"@@T $f\";; *.json) [ -f \"$f\" ] && {{ echo \"@@J $f\"; cat -- \"$f\"; echo; }};; esac; done"
    )
}

/// What one Trash listing holds.
#[derive(Debug, Default, PartialEq)]
struct Listing {
    ok: bool,
    /// Name in `files/` -> (is folder, size, mtime in seconds).
    files: BTreeMap<String, (bool, u64, i64)>,
    /// Json file name -> parsed info (`None` if unreadable).
    infos: BTreeMap<String, Option<TrashInfo>>,
    tmps: Vec<String>,
}

fn parse_listing(output: &str) -> Listing {
    let mut listing = Listing::default();
    let mut current_json: Option<(String, String)> = None;
    let flush = |current: &mut Option<(String, String)>, infos: &mut BTreeMap<String, Option<TrashInfo>>| {
        if let Some((name, text)) = current.take() {
            infos.insert(name, serde_json::from_str(text.trim()).ok());
        }
    };
    for line in output.lines() {
        if line == "@@OK" {
            listing.ok = true;
        } else if let Some(rest) = line.strip_prefix("@@F ") {
            flush(&mut current_json, &mut listing.infos);
            let mut fields = rest.splitn(4, '|');
            let (Some(kind), Some(size), Some(mtime), Some(name)) = (fields.next(), fields.next(), fields.next(), fields.next()) else { continue };
            listing.files.insert(name.to_string(), (kind == "directory", size.parse().unwrap_or(0), mtime.parse().unwrap_or(0)));
        } else if let Some(name) = line.strip_prefix("@@J ") {
            flush(&mut current_json, &mut listing.infos);
            current_json = Some((name.to_string(), String::new()));
        } else if let Some(name) = line.strip_prefix("@@T ") {
            flush(&mut current_json, &mut listing.infos);
            listing.tmps.push(name.to_string());
        } else if let Some((_, text)) = current_json.as_mut() {
            text.push_str(line);
            text.push('\n');
        }
    }
    flush(&mut current_json, &mut listing.infos);
    listing
}

/// Items of one listing, plus the leftovers to remove (tmp files, json without its item).
fn items_of(root: &str, listing: &Listing) -> (Vec<TrashItem>, Vec<String>) {
    let trash = trash_dir(root);
    let mut leftovers: Vec<String> = listing.tmps.iter().map(|name| format!("{trash}/{INFO}/{name}")).collect();
    for json in listing.infos.keys() {
        let item = json.strip_suffix(JSON).unwrap_or(json);
        if !listing.files.contains_key(item) {
            leftovers.push(format!("{trash}/{INFO}/{json}"));
        }
    }
    let items = listing
        .files
        .iter()
        .map(|(name, (dir, size, mtime))| {
            let info = listing.infos.get(&format!("{name}{JSON}")).cloned().flatten();
            TrashItem {
                root: root.to_string(),
                path: format!("{trash}/{FILES}/{name}"),
                name: info.as_ref().map_or_else(|| name.clone(), |info| info.name.clone()),
                origin: info.as_ref().map(|info| pc_path(&info.origin)),
                deleted_at: info.as_ref().map_or(mtime * 1000, |info| info.deleted_at),
                size: info.as_ref().map_or(*size, |info| info.size),
                dir: info.as_ref().map_or(*dir, |info| info.is_dir),
            }
        })
        .collect();
    (items, leftovers)
}

/// Everything in the Trash of the storages `roots`, newest first. Cleans up leftovers on the way.
/// A storage whose Trash can't be listed is skipped untouched.
pub fn list(roots: &[String]) -> Vec<TrashItem> {
    let mut all = Vec::new();
    for root in roots {
        if !dirs_usable(root, false) {
            continue;
        }
        let listing = parse_listing(&sh(&list_script(root)).stdout);
        if !listing.ok {
            continue;
        }
        let (items, leftovers) = items_of(root, &listing);
        if !leftovers.is_empty() {
            let script: String = leftovers.iter().map(|path| format!("rm -f -- {}\n", shell_quote(path))).collect();
            let _ = adb::sh_script(&script);
        }
        all.extend(items);
    }
    all.sort_by_key(|item| std::cmp::Reverse(item.deleted_at));
    all
}

// --- Restore -----------------------------------------------------------------------------------

/// Why an item can't be restored where it should go, as `Err`. `needs_location`: the UI should ask
/// for another folder (the saved place can't be used); otherwise it's a plain failure.
#[derive(Serialize, Debug, PartialEq)]
pub struct RestoreError {
    pub reason: String,
    pub needs_location: bool,
}

fn needs_location(reason: impl Into<String>) -> RestoreError {
    RestoreError { reason: reason.into(), needs_location: true }
}

fn failed(reason: impl Into<String>) -> RestoreError {
    RestoreError { reason: reason.into(), needs_location: false }
}

/// Checks `item_path` is directly in `files/` of a Trash and returns its storage root and name.
fn trash_item_parts(item_path: &str) -> Option<(String, String)> {
    let root = root_of(item_path)?;
    let prefix = format!("{}/{FILES}/", trash_dir(&root));
    let (_, parts) = split_storage(item_path)?;
    let canonical = format!("{root}/{}", parts.join("/"));
    let name = canonical.strip_prefix(&prefix)?;
    (!name.is_empty() && !name.contains('/') && name != "." && name != "..").then(|| (root, name.to_string()))
}

/// The folder a saved `origin` goes back to, or why not (see `Trash.restoreRefusal` on Android).
fn origin_folder(origin: &str, item_root: &str, guard: &Guard) -> Result<(String, String), RestoreError> {
    if !origin.starts_with('/') || origin.split('/').any(|part| part == "." || part == "..") {
        return Err(needs_location("The saved place is not valid"));
    }
    let origin = pc_path(origin);
    match root_of(&origin) {
        Some(root) if root == item_root => {}
        _ => return Err(needs_location("It came from another storage")),
    }
    if origin.trim_end_matches('/') == item_root {
        return Err(needs_location("The saved place is not valid"));
    }
    let folder = adb::posix_dirname(&origin).to_string();
    if let Some(why) = guard.paste_refusal(&folder) {
        return Err(needs_location(why));
    }
    Ok((folder, adb::posix_basename(&origin).to_string()))
}

/// Puts the item at `item_path` back where it came from, or into `to_folder` if given.
/// Returns the new path.
pub fn restore(item_path: &str, to_folder: Option<&str>, guard: &Guard) -> Result<String, RestoreError> {
    let (root, name) = trash_item_parts(item_path).ok_or_else(|| failed("Not in the Trash"))?;
    if !dirs_usable(&root, false) {
        return Err(failed("The Trash folder can't be used"));
    }
    let trash = trash_dir(&root);
    let json_path = format!("{trash}/{INFO}/{name}{JSON}");
    let info: Option<TrashInfo> = {
        let out = sh(&format!("cat -- {} 2>/dev/null", shell_quote(&json_path)));
        serde_json::from_str(out.stdout.trim()).ok()
    };
    let (folder, wanted) = match (to_folder, &info) {
        (Some(folder), _) => {
            let folder = pc_path(folder.trim_end_matches('/'));
            if root_of(&folder).as_deref() != Some(root.as_str()) {
                return Err(failed("Pick a folder on the same storage"));
            }
            if folder == trash || folder.starts_with(&format!("{trash}/")) {
                return Err(failed("Not into the Trash"));
            }
            if let Some(why) = guard.paste_refusal(&folder) {
                return Err(failed(why));
            }
            (folder, info.as_ref().map_or_else(|| name.clone(), |info| info.name.clone()))
        }
        (None, None) => return Err(needs_location("Its origin is unknown")),
        (None, Some(info)) => origin_folder(&info.origin, &root, guard)?,
    };
    // Every step of the folder must be a real folder (or missing: it is created again).
    let check = sh(&format!(
        "f={}; [ -e \"$f\" ] && [ ! -d \"$f\" ] && {{ echo file; exit 0; }}; [ -L \"$f\" ] && {{ echo link; exit 0; }}; mkdir -p -- \"$f\" && echo ok",
        shell_quote(&folder)
    ));
    match check.stdout.trim() {
        "ok" => {}
        "file" => return Err(needs_location(format!("{} is a file now", adb::posix_basename(&folder)))),
        "link" => return Err(needs_location(format!("{} is a link now", adb::posix_basename(&folder)))),
        _ => return Err(needs_location(format!("Can't create {}", adb::posix_basename(&folder)))),
    }
    let is_dir = info.as_ref().map_or_else(|| sh(&format!("test -d {}", shell_quote(item_path))).ok, |info| info.is_dir);
    let free = keep_both(&wanted, is_dir, |candidate| files::remote_exists(&join_remote(&folder, candidate)));
    let target = join_remote(&folder, &free);
    let moved = sh(&format!("mv -- {} {}", shell_quote(item_path), shell_quote(&target)));
    if !moved.ok {
        return Err(failed(moved.err_text()));
    }
    let _ = sh(&format!("rm -f -- {}", shell_quote(&json_path)));
    Ok(target)
}

// --- Delete for good ---------------------------------------------------------------------------

/// Deletes exactly these Trash items for good (the only real delete). Only paths directly in
/// `files/` of a usable Trash are deleted, with their json.
pub fn delete(item_paths: &[String]) -> Vec<ItemResult> {
    let mut usable: BTreeMap<String, bool> = BTreeMap::new();
    let mut script = String::new();
    let mut errors: Vec<Option<String>> = vec![None; item_paths.len()];
    for (index, path) in item_paths.iter().enumerate() {
        let Some((root, name)) = trash_item_parts(path) else {
            errors[index] = Some("not in the Trash".into());
            continue;
        };
        if !*usable.entry(root.clone()).or_insert_with(|| dirs_usable(&root, false)) {
            errors[index] = Some("the Trash folder can't be used".into());
            continue;
        }
        let trash = trash_dir(&root);
        let item = shell_quote(&format!("{trash}/{FILES}/{name}"));
        let json = shell_quote(&format!("{trash}/{INFO}/{name}{JSON}"));
        script += &format!(
            "if o=$(rm -rf -- {item} 2>&1); then rm -f -- {json}; echo '{index}|ok'; else echo \"{index}|err|$o\" | head -n 1; fi\n"
        );
    }
    let answers = if script.is_empty() { vec![None; item_paths.len()] } else { files::parse_batch_output(&adb::sh_script(&script).stdout, item_paths.len()) };
    item_paths
        .iter()
        .enumerate()
        .map(|(index, path)| {
            let name = adb::posix_basename(path);
            let error = match (&errors[index], &answers[index]) {
                (Some(why), _) => Some(format!("{name}: {why}")),
                (None, Some(Ok(()))) => None,
                (None, Some(Err(why))) => Some(format!("{name}: {why}")),
                (None, None) => Some(format!("{name}: no answer from the Thor")),
            };
            ItemResult { path: path.clone(), error, target: None }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn origins_use_the_android_spelling_and_read_back_in_the_pc_spelling() {
        assert_eq!(android_path("/sdcard/Download/a.zip"), "/storage/emulated/0/Download/a.zip");
        assert_eq!(android_path("/storage/1A2B-3C4D/x"), "/storage/1A2B-3C4D/x");
        assert_eq!(android_path("/sdcardx/y"), "/sdcardx/y");
        assert_eq!(pc_path("/storage/emulated/0/Download/a.zip"), "/sdcard/Download/a.zip");
        assert_eq!(pc_path("/storage/1A2B-3C4D/x"), "/storage/1A2B-3C4D/x");
    }

    #[test]
    fn the_json_is_the_one_the_android_app_writes() {
        let info = TrashInfo { name: "a.txt".into(), origin: "/storage/emulated/0/a.txt".into(), deleted_at: 1700000000000, size: 3, is_dir: false };
        let json = serde_json::to_string(&info).unwrap();
        assert_eq!(json, r#"{"name":"a.txt","origin":"/storage/emulated/0/a.txt","deletedAt":1700000000000,"size":3,"isDir":false}"#);
        // The Android app's json, with an unknown key and without the optional ones.
        let read: TrashInfo = serde_json::from_str(r#"{"name":"b","origin":"/storage/emulated/0/b","extra":1}"#).unwrap();
        assert_eq!((read.name.as_str(), read.size, read.is_dir), ("b", 0, false));
    }

    #[test]
    fn listing_is_parsed_and_leftovers_found() {
        let output = "@@OK\n@@F regular file|10|1700000000|a (2).txt\n@@F directory|4096|1700000001|Saves\n@@F regular file|5|1700000002|lost.bin\n\
                      @@J a (2).txt.json\n{\"name\":\"a.txt\",\"origin\":\"/storage/emulated/0/Download/a.txt\",\"deletedAt\":5,\"size\":10,\"isDir\":false}\n\n\
                      @@J Saves.json\n{\"name\":\"Saves\",\"origin\":\"/storage/1A2B-3C4D/Saves\",\"deletedAt\":9,\"size\":99,\"isDir\":true}\n\n\
                      @@J gone.json\n{\"name\":\"gone\",\"origin\":\"/x\"}\n\n@@T half.json.tmp\n";
        let listing = parse_listing(output);
        assert!(listing.ok);
        let (items, leftovers) = items_of("/sdcard", &listing);
        assert_eq!(items.len(), 3);
        let a = items.iter().find(|item| item.name == "a.txt").unwrap();
        assert_eq!(a.path, "/sdcard/ThorBro/trash/files/a (2).txt");
        assert_eq!(a.origin.as_deref(), Some("/sdcard/Download/a.txt"));
        let lost = items.iter().find(|item| item.name == "lost.bin").unwrap();
        assert_eq!((lost.origin.clone(), lost.deleted_at), (None, 1700000002000));
        assert!(items.iter().find(|item| item.name == "Saves").unwrap().dir);
        assert_eq!(leftovers, vec!["/sdcard/ThorBro/trash/info/half.json.tmp".to_string(), "/sdcard/ThorBro/trash/info/gone.json".to_string()]);
        assert!(!parse_listing("").ok);
    }

    #[test]
    fn only_items_directly_in_files_count() {
        assert_eq!(trash_item_parts("/sdcard/ThorBro/trash/files/a.txt"), Some(("/sdcard".into(), "a.txt".into())));
        assert_eq!(trash_item_parts("/storage/emulated/0/ThorBro/trash/files/a.txt"), Some(("/sdcard".into(), "a.txt".into())));
        assert_eq!(trash_item_parts("/sdcard/ThorBro/trash/files/sub/a.txt"), None);
        assert_eq!(trash_item_parts("/sdcard/ThorBro/trash/files/"), None);
        assert_eq!(trash_item_parts("/sdcard/ThorBro/trash/files/.."), None);
        assert_eq!(trash_item_parts("/sdcard/Download/a.txt"), None);
    }

    #[test]
    fn origin_checks_like_the_android_app() {
        let guard = Guard::on_thor(vec![]);
        assert_eq!(origin_folder("/storage/emulated/0/Download/a.txt", "/sdcard", &guard), Ok(("/sdcard/Download".into(), "a.txt".into())));
        assert!(origin_folder("/storage/1A2B-3C4D/a.txt", "/sdcard", &guard).unwrap_err().needs_location);
        assert!(origin_folder("/sdcard/../etc/x", "/sdcard", &guard).unwrap_err().needs_location);
        assert!(origin_folder("relative/x", "/sdcard", &guard).unwrap_err().needs_location);
        assert!(origin_folder("/sdcard/Android/data/x", "/sdcard", &guard).unwrap_err().needs_location);
        assert!(origin_folder("/sdcard", "/sdcard", &guard).unwrap_err().needs_location);
    }

    #[test]
    fn move_in_step_never_overwrites() {
        let info = TrashInfo { name: "it's.txt".into(), origin: "/storage/emulated/0/it's.txt".into(), deleted_at: 1, size: 1, is_dir: false };
        let step = move_in_step(3, "/sdcard/it's.txt", "/sdcard/ThorBro/trash", "it's.txt", &info);
        assert!(step.starts_with("if [ -e '/sdcard/ThorBro/trash/files/it'\\''s.txt' ]"), "{step}");
        assert!(step.contains("echo '3|ok'"));
    }
}
