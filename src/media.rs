//! ES-DE media sync (issue #78): copies ES-DE's `downloaded_media` (covers, marquees, videos …)
//! from the PC to the Thor, but only for games that are on the Thor, and only what is missing or
//! has another size.
//!
//! - PC side: `<pc>/<system>/<type>/[sub folders/]<game>.<ext>` (default `~/ES-DE/downloaded_media`).
//! - Thor side: `<storage>/ES-DE/downloaded_media/...`, same layout.
//! - A medium belongs to a game when its file name without extension equals the game's file name
//!   without extension in the games folder of that system.
//! - `plan` only counts (the size estimate the user sees first). `start` stages links to the files
//!   to copy per folder and puts one `merge` job per folder into the copy queue (`files::push_merge`),
//!   so progress and *Cancel* work like every other copy.
//!
//! Used by `commands::media_defaults`, `media_plan` and `media_start`.

use crate::adb::{sh_script, shell_quote};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// Media types ES-DE knows, `(folder name, label)`.
pub const TYPES: &[(&str, &str)] = &[
    ("covers", "Box covers"),
    ("3dboxes", "3D boxes"),
    ("backcovers", "Back covers"),
    ("marquees", "Marquees / logos"),
    ("miximages", "Mix images"),
    ("screenshots", "Screenshots"),
    ("titlescreens", "Title screens"),
    ("fanart", "Fan art"),
    ("physicalmedia", "Physical media"),
    ("videos", "Videos"),
    ("manuals", "Manuals"),
];

/// One file to copy.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub system: String,
    pub kind: String,
    /// Path below `<system>/<kind>/` with `/`, e.g. `Game.png` or `sub/Game.png`.
    pub rel: String,
    pub pc: PathBuf,
    pub size: u64,
}

/// What the user sees per media type.
#[derive(Serialize, Debug, PartialEq)]
pub struct TypePlan {
    pub id: String,
    pub label: String,
    /// Files that would be copied (missing or another size on the Thor).
    pub files: usize,
    pub bytes: u64,
    /// Files of games on the Thor that are already there with the same size.
    pub up_to_date: usize,
}

#[derive(Serialize, Debug, PartialEq, Default)]
pub struct Plan {
    pub types: Vec<TypePlan>,
    /// Games on the Thor that were looked at.
    pub games: usize,
    /// Systems that have both games on the Thor and media on the PC.
    pub systems: usize,
}

#[derive(Serialize, Debug)]
pub struct Defaults {
    /// The PC folder if one was found.
    pub pc_root: Option<String>,
    /// `<storage>/ES-DE/downloaded_media` folders on the Thor (the first is the default).
    pub thor_roots: Vec<String>,
}

/// `~/ES-DE/downloaded_media` if it exists.
pub fn default_pc_root() -> Option<PathBuf> {
    let home = dirs::home_dir()?;
    let path = home.join("ES-DE").join("downloaded_media");
    path.is_dir().then_some(path)
}

/// Candidates for the Thor's media folder: every storage that has an `ES-DE` folder (or the internal one).
pub fn thor_roots() -> Vec<String> {
    let mut found = Vec::new();
    for (_, root) in crate::adb::storages() {
        let media = format!("{root}/ES-DE/downloaded_media");
        let esde = format!("{root}/ES-DE");
        let out = crate::adb::sh(&format!("[ -d {} ] && echo y", shell_quote(&esde)));
        if out.stdout.contains('y') {
            found.push(media);
        }
    }
    if found.is_empty() {
        found.push("/sdcard/ES-DE/downloaded_media".into());
    }
    found
}

pub fn defaults() -> Defaults {
    Defaults { pc_root: default_pc_root().map(|p| p.to_string_lossy().into_owned()), thor_roots: thor_roots() }
}

/// File name without its last extension (`Game (USA).sfc` -> `Game (USA)`), dot files untouched.
fn stem(name: &str) -> String {
    match name.rsplit_once('.') {
        Some((stem, _)) if !stem.is_empty() => stem.to_string(),
        _ => name.to_string(),
    }
}

/// Games per system on the Thor: `system -> names without extension` for every library.
fn thor_games(libraries: &[String]) -> BTreeMap<String, BTreeSet<String>> {
    let mut games: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for lib in libraries {
        let out = sh_script(&format!(
            "cd {} 2>/dev/null || exit 0; find . -mindepth 2 -maxdepth 2 \\( -type f -o -type d \\) 2>/dev/null; exit 0",
            shell_quote(lib)
        ));
        for line in out.stdout.lines() {
            let Some(rel) = line.strip_prefix("./") else { continue };
            let Some((system, name)) = rel.split_once('/') else { continue };
            if name == "systeminfo.txt" || name.starts_with('.') || name == "media" {
                continue;
            }
            let set = games.entry(system.to_lowercase()).or_default();
            set.insert(stem(name));
            set.insert(name.to_string());
        }
    }
    games
}

/// Media on the PC for the games in `games`. Only the types in `types` (empty = all).
fn pc_items(pc_root: &Path, games: &BTreeMap<String, BTreeSet<String>>, types: &[String]) -> Vec<Item> {
    let mut items = Vec::new();
    for (kind, _) in TYPES {
        if !types.is_empty() && !types.iter().any(|t| t == kind) {
            continue;
        }
        let Ok(systems) = std::fs::read_dir(pc_root) else { return items };
        for system in systems.flatten().filter(|e| e.path().is_dir()) {
            let system_name = system.file_name().to_string_lossy().into_owned();
            let Some(wanted) = games.get(&system_name.to_lowercase()) else { continue };
            let base = system.path().join(kind);
            for entry in walkdir::WalkDir::new(&base).min_depth(1).into_iter().filter_map(Result::ok).filter(|e| e.file_type().is_file()) {
                let name = entry.file_name().to_string_lossy().into_owned();
                if !wanted.contains(&stem(&name)) {
                    continue;
                }
                let Ok(rel) = entry.path().strip_prefix(&base) else { continue };
                let Ok(meta) = entry.metadata() else { continue };
                items.push(Item {
                    system: system_name.clone(),
                    kind: kind.to_string(),
                    rel: rel.to_string_lossy().replace('\\', "/"),
                    pc: entry.path().to_path_buf(),
                    size: meta.len(),
                });
            }
        }
    }
    items
}

/// `system/kind/rel -> size` of the media already on the Thor.
fn thor_media(thor_root: &str) -> BTreeMap<String, u64> {
    let out = sh_script(&format!("cd {} 2>/dev/null || exit 0; find . -type f -exec stat -c '%s|%n' {{}} + 2>/dev/null; exit 0", shell_quote(thor_root)));
    out.stdout
        .lines()
        .filter_map(|l| {
            let (size, path) = l.split_once('|')?;
            Some((path.strip_prefix("./")?.to_string(), size.trim().parse().ok()?))
        })
        .collect()
}

/// Splits `items` into the ones to copy and the number already up to date, per Thor listing.
fn diff(items: Vec<Item>, thor: &BTreeMap<String, u64>) -> (Vec<Item>, BTreeMap<String, usize>) {
    let mut todo = Vec::new();
    let mut same: BTreeMap<String, usize> = BTreeMap::new();
    for item in items {
        let key = format!("{}/{}/{}", item.system, item.kind, item.rel);
        // The Thor folder may use another case for the system (ES-DE writes lower case).
        let found = thor.get(&key).or_else(|| thor.get(&format!("{}/{}/{}", item.system.to_lowercase(), item.kind, item.rel)));
        match found {
            Some(size) if *size == item.size => *same.entry(item.kind.clone()).or_default() += 1,
            _ => todo.push(item),
        }
    }
    (todo, same)
}

fn plan_from(todo: &[Item], same: &BTreeMap<String, usize>, games: usize) -> Plan {
    let mut types = Vec::new();
    for (id, label) in TYPES {
        let files: Vec<&Item> = todo.iter().filter(|i| i.kind == *id).collect();
        let up = same.get(*id).copied().unwrap_or(0);
        if files.is_empty() && up == 0 {
            continue;
        }
        types.push(TypePlan { id: id.to_string(), label: label.to_string(), files: files.len(), bytes: files.iter().map(|i| i.size).sum(), up_to_date: up });
    }
    let systems: BTreeSet<&str> = todo.iter().map(|i| i.system.as_str()).collect();
    Plan { types, games, systems: systems.len() }
}

/// The size estimate: what would be copied, per media type. Nothing is changed.
pub fn plan(pc_root: &str, thor_root: &str, libraries: &[String]) -> Result<Plan, String> {
    let pc = Path::new(pc_root);
    if !pc.is_dir() {
        return Err(format!("{pc_root} isn't a folder on this PC."));
    }
    let games = thor_games(libraries);
    if games.is_empty() {
        return Err("No games found on the Thor. Set a games folder first.".into());
    }
    let items = pc_items(pc, &games, &[]);
    let thor = thor_media(thor_root);
    let (todo, same) = diff(items, &thor);
    Ok(plan_from(&todo, &same, games.values().map(BTreeSet::len).sum::<usize>() / 2))
}

/// Links (or copies on Windows) `items` into `stage` keeping their relative path.
fn stage(items: &[&Item], stage: &Path) -> Result<(), String> {
    for item in items {
        let target = stage.join(&item.rel);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        #[cfg(unix)]
        std::os::unix::fs::symlink(&item.pc, &target).map_err(|e| e.to_string())?;
        #[cfg(not(unix))]
        std::fs::copy(&item.pc, &target).map(|_| ()).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Staging folders of earlier runs that were cancelled before their job ran (older than a day).
fn remove_stale_stages() {
    let Ok(entries) = std::fs::read_dir(crate::saves::state_dir()) else { return };
    for entry in entries.flatten() {
        let old = entry.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|age| age.as_secs() > 86_400);
        if old && entry.file_name().to_string_lossy().starts_with("media-stage-") {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

/// Builds the copy jobs for the chosen media types: one per `<system>/<type>` folder.
pub fn jobs(pc_root: &str, thor_root: &str, libraries: &[String], types: &[String]) -> Result<Vec<crate::files::Job>, String> {
    if types.is_empty() {
        return Err("Pick at least one media type.".into());
    }
    remove_stale_stages();
    let games = thor_games(libraries);
    let items = pc_items(Path::new(pc_root), &games, types);
    let thor = thor_media(thor_root);
    let (todo, _) = diff(items, &thor);
    if todo.is_empty() {
        return Err("Everything for these types is already on the Thor.".into());
    }
    let mut groups: BTreeMap<(String, String), Vec<&Item>> = BTreeMap::new();
    for item in &todo {
        groups.entry((item.system.clone(), item.kind.clone())).or_default().push(item);
    }
    let mut jobs = Vec::new();
    for ((system, kind), items) in groups {
        let dir = crate::saves::setup_stage_dir("media-stage-")?;
        stage(&items, &dir)?;
        jobs.push(crate::files::Job {
            src: dir.to_string_lossy().into_owned(),
            dest: format!("{}/{}/{}", thor_root.trim_end_matches('/'), system.to_lowercase(), kind),
            merge: true,
            bytes: items.iter().map(|i| i.size).sum(),
            label: Some(format!("{system} {kind} ({} files)", items.len())),
            ..Default::default()
        });
    }
    Ok(jobs)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(system: &str, kind: &str, rel: &str, size: u64) -> Item {
        Item { system: system.into(), kind: kind.into(), rel: rel.into(), pc: PathBuf::from(format!("/pc/{system}/{kind}/{rel}")), size }
    }

    #[test]
    fn stems_drop_only_the_last_extension() {
        assert_eq!(stem("Game (USA).sfc"), "Game (USA)");
        assert_eq!(stem("a.b.c"), "a.b");
        assert_eq!(stem(".hidden"), ".hidden");
    }

    #[test]
    fn diff_splits_missing_changed_and_same() {
        let thor: BTreeMap<String, u64> = [("snes/covers/A.png".to_string(), 10), ("snes/covers/B.png".to_string(), 20)].into_iter().collect();
        let items = vec![item("snes", "covers", "A.png", 10), item("snes", "covers", "B.png", 99), item("snes", "covers", "C.png", 5)];
        let (todo, same) = diff(items, &thor);
        assert_eq!(todo.iter().map(|i| i.rel.as_str()).collect::<Vec<_>>(), vec!["B.png", "C.png"]);
        assert_eq!(same.get("covers"), Some(&1));
    }

    #[test]
    fn plan_counts_per_type_and_skips_empty_types() {
        let todo = vec![item("snes", "covers", "B.png", 100), item("nes", "videos", "X.mp4", 1000), item("snes", "videos", "Y.mp4", 500)];
        let same: BTreeMap<String, usize> = [("covers".to_string(), 3)].into_iter().collect();
        let plan = plan_from(&todo, &same, 7);
        assert_eq!(plan.games, 7);
        assert_eq!(plan.systems, 2);
        let videos = plan.types.iter().find(|t| t.id == "videos").unwrap();
        assert_eq!((videos.files, videos.bytes), (2, 1500));
        let covers = plan.types.iter().find(|t| t.id == "covers").unwrap();
        assert_eq!((covers.files, covers.up_to_date), (1, 3));
        assert!(plan.types.iter().all(|t| t.id != "manuals"));
    }

    #[test]
    fn only_media_of_games_on_the_thor_is_found() {
        let dir = tempfile::tempdir().unwrap();
        for f in ["snes/covers/Mario.png", "snes/covers/Other.png", "snes/covers/sub/Zelda.png", "gba/covers/Mario.png", "snes/videos/Mario.mp4"] {
            let p = dir.path().join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, "x").unwrap();
        }
        let mut games: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        games.entry("snes".into()).or_default().extend(["Mario".to_string(), "Zelda".to_string()]);
        let all = pc_items(dir.path(), &games, &[]);
        let mut rels: Vec<String> = all.iter().map(|i| format!("{}/{}/{}", i.system, i.kind, i.rel)).collect();
        rels.sort();
        assert_eq!(rels, vec!["snes/covers/Mario.png", "snes/covers/sub/Zelda.png", "snes/videos/Mario.mp4"]);
        let only_covers = pc_items(dir.path(), &games, &["covers".to_string()]);
        assert_eq!(only_covers.len(), 2);
    }

    #[test]
    fn staging_keeps_the_relative_path() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("a.png");
        std::fs::write(&src, "x").unwrap();
        let it = Item { system: "snes".into(), kind: "covers".into(), rel: "sub/a.png".into(), pc: src, size: 1 };
        let stage_dir = dir.path().join("stage");
        stage(&[&it], &stage_dir).unwrap();
        assert!(stage_dir.join("sub/a.png").exists());
    }
}
