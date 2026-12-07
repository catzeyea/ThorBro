//! Places on the Thor the Files view must not take things away from (cut, move, delete, rename)
//! or put things into (paste, move, new folder). Same rules as the Android app's `Protection.kt`
//! and `AzaharData.kt`, so both apps protect the same folders:
//!
//! - Storage roots (`/sdcard`, `/storage/emulated/0`, `/storage/<SD card>`) can't be cut.
//! - `Android/` and `ThorBro/` (the Thor app's logs, save backups and Trash) and everything in them
//!   can't be cut, and nothing can be pasted into them.
//! - A game library: the library folder itself (`ROMs`, or a library the user added), its system
//!   folders and loose files directly in it can't be cut. Games deeper down (`ROMs/switch/x.nsp`)
//!   can.
//! - Azahar's user folder in the 3DS system folder (it holds `nand` and `sdmc`): nothing in it can be
//!   cut or pasted into, apart from its `load` and `cheats` folders (mods, textures, cheats), whose
//!   contents are free. The 3DS folder can be the user folder itself, with the games next to
//!   Azahar's folders, or have one directly inside.
//!
//! Emulator folders (`Android/`, Azahar's data) are only a *warning* for moving and pasting: the user
//! may want to move game saves in or out. `Guard::confirmed()` is used once the UI has asked; without
//! it the same rules refuse like the hard ones. Every rule is such a warning (it says what can go
//! wrong); only moving a storage root itself is refused, as it can't be done.
//!
//! Copying *from* anywhere stays allowed. Uploads from the PC are not refused here (a drop into
//! `Android/data/<emulator>` for keys or firmware is a normal thing to do on the PC).
//! Names are compared ignoring case, like the Thor's shared storage does.
//!
//! Used by `commands.rs` before `files::move_paths`, `delete_paths`, `rename`, `mkdir` and Thor-side
//! copy jobs.

use crate::adb::{sh, shell_quote};
use crate::systems;

const ANDROID: &str = "Android";
const THORBRO: &str = "ThorBro";
const ROMS: &str = "ROMs";

/// Folders Azahar keeps in its user folder (`src/common/common_paths.h` in the Azahar sources,
/// `gpu_drivers` from the Android `GpuDriverHelper.kt`), apart from `OPEN_FOLDERS`.
const AZAHAR_LOCKED: &[&str] = &["config", "nand", "sdmc", "sysdata", "shaders", "log", "gpu_drivers", "dump", "states"];
/// Folders in Azahar's user folder whose contents belong to the user.
const AZAHAR_OPEN: &[&str] = &["load", "cheats"];

const WARN_ANDROID: &str = "Android/ holds the emulators' data. Changing it can break an emulator or lose its saves and settings.";
const WARN_THORBRO: &str = "ThorBro/ holds this app's logs, save backups and the Trash. Changing it can lose backups or Trash items.";
const WARN_LIBRARY: &str = "This is part of your games library (the games folder, a system folder or a file next to them). Moving or deleting it can make the frontend and the emulators lose their games.";
const WARN_AZAHAR: &str = "This is Azahar's data (nand, sdmc, config …). Changing it can lose game saves or break the emulator.";

#[cfg(test)]
const AZAHAR_CUT: &str = WARN_AZAHAR;
#[cfg(test)]
const AZAHAR_PASTE: &str = WARN_AZAHAR;
const AZAHAR_SCAN: &str = "Azahar data is not sorted";

/// Where a path is, seen from Azahar's data (see `AzaharData.Area` in the Android app).
#[derive(Debug, PartialEq, Clone, Copy)]
enum Area {
    Outside,
    /// Stays as it is: only looking and copying out.
    Locked,
    /// `load` or `cheats` itself: stays where it is, but things can be put into it.
    OpenFolder,
    /// Inside `load` or `cheats`: free to change.
    InOpenFolder,
}

/// Splits `path` into its storage root and the parts below it.
/// `None` for paths on no known storage (e.g. `/data/...`).
pub(crate) fn split_storage(path: &str) -> Option<(String, Vec<String>)> {
    let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty() && *part != ".").collect();
    let root_len = match parts.as_slice() {
        ["sdcard", ..] => 1,
        ["storage", "emulated", user, ..] if user.chars().all(|c| c.is_ascii_digit()) => 3,
        ["storage", "self", "primary", ..] => 3,
        ["storage", volume, ..] if crate::adb::is_volume_id(volume) => 2,
        _ => return None,
    };
    let root = format!("/{}", parts[..root_len].join("/"));
    Some((root, parts[root_len..].iter().map(|part| part.to_string()).collect()))
}

/// The storage root as the PC app names it: internal storage is `/sdcard` however it is spelled
/// (`/storage/emulated/0`, `/storage/self/primary`), SD cards stay `/storage/<id>`.
pub(crate) fn canonical_root(root: &str) -> String {
    let root = root.trim_end_matches('/');
    if root == "/storage/emulated/0" || root == "/storage/self/primary" { "/sdcard".into() } else { root.into() }
}

/// Lowercase path without trailing slash, for comparing library paths.
fn normalized(path: &str) -> String {
    let trimmed = path.trim_end_matches('/');
    trimmed.to_lowercase()
}

/// The rules, with the libraries the app found and a way to check folders on the Thor.
pub struct Guard<'a> {
    /// Paths of the game libraries (`ROMs` folders and the user's own library folders).
    libraries: Vec<String>,
    /// True if the folder holds both `nand` and `sdmc` (Azahar's user folder). Asks the Thor.
    is_azahar_user_folder: Box<dyn Fn(&str) -> bool + Send + 'a>,
    /// The user confirmed the warning for emulator folders: they no longer refuse.
    confirmed: bool,
}

impl<'a> Guard<'a> {
    /// A guard that checks Azahar's folders on the connected Thor.
    pub fn on_thor(libraries: Vec<String>) -> Guard<'static> {
        Guard {
            libraries,
            is_azahar_user_folder: Box::new(|dir: &str| {
                let d = shell_quote(dir.trim_end_matches('/'));
                sh(&format!("[ -d {d}/nand ] && [ -d {d}/sdmc ]")).ok
            }),
            confirmed: false,
        }
    }

    /// The same guard once the user confirmed the warnings about emulator folders.
    pub fn confirmed(mut self, confirmed: bool) -> Self {
        self.confirmed = confirmed;
        self
    }

    #[cfg(test)]
    fn with(libraries: &[&str], azahar_user_folders: &'a [&'a str]) -> Guard<'a> {
        Guard {
            libraries: libraries.iter().map(|lib| lib.to_string()).collect(),
            is_azahar_user_folder: Box::new(move |dir: &str| azahar_user_folders.iter().any(|known| normalized(known) == normalized(dir))),
            confirmed: false,
        }
    }

    /// The library folder `path` is in or is, and the parts below it.
    fn library_parts(&self, root: &str, parts: &[String]) -> Option<(String, Vec<String>)> {
        let full = format!("{root}/{}", parts.join("/"));
        let full_norm = normalized(&full);
        let mut libraries: Vec<String> = self.libraries.clone();
        libraries.push(format!("{root}/{ROMS}"));
        libraries
            .iter()
            .filter(|lib| {
                let lib = normalized(lib);
                full_norm == lib || full_norm.starts_with(&format!("{lib}/"))
            })
            .max_by_key(|lib| lib.len())
            .map(|lib| {
                let below = full[lib.trim_end_matches('/').len()..].split('/').filter(|part| !part.is_empty()).map(String::from).collect();
                (lib.trim_end_matches('/').to_string(), below)
            })
    }

    /// The `Area` of `path` in Azahar's data (only inside a 3DS system folder of a library).
    fn azahar_area(&self, root: &str, parts: &[String]) -> Area {
        let Some((library, below)) = self.library_parts(root, parts) else { return Area::Outside };
        if below.len() < 2 || systems::by_folder_name(&below[0]).is_none_or(|system| system.id != "n3ds") {
            return Area::Outside;
        }
        let system_dir = format!("{library}/{}", below[0]);
        let open_area = |depth: usize| if depth == 1 { Area::OpenFolder } else { Area::InOpenFolder };
        let is_open = |name: &str| AZAHAR_OPEN.contains(&name.to_lowercase().as_str());
        // A user folder of its own: all of it is locked, apart from its load and cheats.
        if (self.is_azahar_user_folder)(&format!("{system_dir}/{}", below[1])) {
            return match below.get(2) {
                Some(name) if is_open(name) => open_area(below.len() - 2),
                _ => Area::Locked,
            };
        }
        // The 3DS folder is the user folder: only Azahar's folders, the games stay free.
        let name = below[1].to_lowercase();
        if !AZAHAR_LOCKED.contains(&name.as_str()) && !is_open(&name) {
            return Area::Outside;
        }
        if !(self.is_azahar_user_folder)(&system_dir) {
            return Area::Outside;
        }
        if is_open(&name) { open_area(below.len() - 1) } else { Area::Locked }
    }

    /// Warning (not a refusal) for taking `path` away (move, delete, rename), saying what can go
    /// wrong. The user can confirm it. `None` where nothing is special about the place.
    pub fn cut_warning(&self, path: &str) -> Option<String> {
        let (root, parts) = split_storage(path)?;
        let top = parts.first()?;
        if top.eq_ignore_ascii_case(ANDROID) {
            return Some(WARN_ANDROID.into());
        }
        if top.eq_ignore_ascii_case(THORBRO) {
            return Some(WARN_THORBRO.into());
        }
        if let Some((_, below)) = self.library_parts(&root, &parts) {
            if below.len() <= 1 {
                return Some(WARN_LIBRARY.into());
            }
        }
        match self.azahar_area(&root, &parts) {
            Area::Locked | Area::OpenFolder => Some(WARN_AZAHAR.into()),
            _ => None,
        }
    }

    /// Warning for putting things into the folder `dir`.
    pub fn paste_warning(&self, dir: &str) -> Option<String> {
        let (root, parts) = split_storage(dir)?;
        let top = parts.first()?;
        if top.eq_ignore_ascii_case(ANDROID) {
            return Some(WARN_ANDROID.into());
        }
        if top.eq_ignore_ascii_case(THORBRO) {
            return Some(WARN_THORBRO.into());
        }
        (self.azahar_area(&root, &parts) == Area::Locked).then(|| WARN_AZAHAR.into())
    }

    /// What to confirm before an action on `sources`: `takes_away` (move, delete, rename) warns
    /// about the places they are in, `dest` (a move, copy or new folder) about the place they go to.
    /// One line per kind of place, without duplicates. Empty: nothing to ask.
    pub fn warnings(&self, sources: &[String], dest: Option<&str>, takes_away: bool) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let mut add = |text: String| {
            if !out.contains(&text) {
                out.push(text);
            }
        };
        if takes_away {
            for src in sources {
                if self.hard_cut_refusal(src).is_none() {
                    if let Some(why) = self.cut_warning(src) {
                        add(why);
                    }
                }
            }
        }
        if let Some(dest) = dest {
            if let Some(why) = self.paste_warning(dest) {
                add(why);
            }
        }
        out
    }

    /// Why `path` can't be cut, moved away, deleted or renamed. `None` if it can.
    pub fn cut_refusal(&self, path: &str) -> Option<String> {
        self.hard_cut_refusal(path).or_else(|| if self.confirmed { None } else { self.cut_warning(path) })
    }

    /// Refusals that no confirmation lifts.
    fn hard_cut_refusal(&self, path: &str) -> Option<String> {
        let (_, parts) = split_storage(path)?;
        parts.is_empty().then(|| "A storage can't be moved".into())
    }

    /// Why nothing can be put into the folder `dir` (paste, move, new folder). `None` if it can.
    pub fn paste_refusal(&self, dir: &str) -> Option<String> {
        self.hard_paste_refusal(dir).or_else(|| if self.confirmed { None } else { self.paste_warning(dir) })
    }

    /// Nothing is refused for good when putting things into a folder: any folder can be a target.
    fn hard_paste_refusal(&self, _dir: &str) -> Option<String> {
        None
    }

    /// Why a folder scan offers nothing in `dir` to move (Azahar's data, also `load` and `cheats`).
    pub fn scan_refusal(&self, dir: &str) -> Option<String> {
        let (root, parts) = split_storage(dir)?;
        (self.azahar_area(&root, &parts) != Area::Outside).then(|| AZAHAR_SCAN.into())
    }

    /// Why `src` can't be moved into `dest`: the source can't be cut or the target takes nothing.
    pub fn move_refusal(&self, src: &str, dest: &str) -> Option<String> {
        self.cut_refusal(src).or_else(|| self.paste_refusal(dest))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NO_AZAHAR: &[&str] = &[];

    #[test]
    fn storage_roots_android_and_thorbro_are_protected() {
        let guard = Guard::with(&[], NO_AZAHAR);
        assert!(guard.cut_refusal("/sdcard").is_some());
        assert!(guard.cut_refusal("/storage/1A2B-3C4D/").is_some());
        assert!(guard.cut_refusal("/storage/emulated/0").is_some());
        assert!(guard.cut_refusal("/sdcard/Android").is_some());
        assert!(guard.cut_refusal("/sdcard/android/data/x").is_some());
        assert!(guard.cut_refusal("/storage/1A2B-3C4D/ThorBro/logs/a.jsonl").is_some());
        assert_eq!(guard.cut_refusal("/sdcard/Download/game.nsp"), None);
        assert_eq!(guard.cut_refusal("/sdcard/Download"), None);
        assert!(guard.paste_refusal("/sdcard/Android/data").is_some());
        assert!(guard.paste_refusal("/sdcard/thorbro").is_some());
        assert_eq!(guard.paste_refusal("/sdcard"), None);
        assert_eq!(guard.paste_refusal("/sdcard/Download"), None);
        // Paths on no known storage are left to the other safety nets.
        assert_eq!(guard.cut_refusal("/data/local/tmp/x"), None);
    }

    #[test]
    fn library_root_system_folders_and_loose_files_are_protected() {
        let guard = Guard::with(&["/sdcard/lisu/Roms"], NO_AZAHAR);
        assert!(guard.cut_refusal("/storage/1A2B-3C4D/ROMs").is_some());
        assert!(guard.cut_refusal("/storage/1A2B-3C4D/roms/switch").is_some());
        assert!(guard.cut_refusal("/storage/1A2B-3C4D/ROMs/loose.iso").is_some());
        assert_eq!(guard.cut_refusal("/storage/1A2B-3C4D/ROMs/switch/x.nsp"), None);
        // A library the user added counts the same.
        assert!(guard.cut_refusal("/sdcard/lisu/Roms").is_some());
        assert!(guard.cut_refusal("/sdcard/lisu/Roms/psx").is_some());
        assert_eq!(guard.cut_refusal("/sdcard/lisu/Roms/psx/Game.chd"), None);
        assert_eq!(guard.cut_refusal("/sdcard/lisu"), None);
        // Things can be put into a library.
        assert_eq!(guard.paste_refusal("/sdcard/ROMs/switch"), None);
    }

    #[test]
    fn azahar_user_folder_as_the_3ds_folder_itself() {
        let user = ["/sdcard/ROMs/n3ds"];
        let guard = Guard::with(&[], &user);
        assert_eq!(guard.cut_refusal("/sdcard/ROMs/n3ds/sdmc").as_deref(), Some(AZAHAR_CUT));
        assert_eq!(guard.cut_refusal("/sdcard/ROMs/n3ds/NAND/x").as_deref(), Some(AZAHAR_CUT));
        assert_eq!(guard.paste_refusal("/sdcard/ROMs/n3ds/config").as_deref(), Some(AZAHAR_PASTE));
        // load and cheats: the folders stay, their contents are free.
        assert_eq!(guard.cut_refusal("/sdcard/ROMs/n3ds/load").as_deref(), Some(AZAHAR_CUT));
        assert_eq!(guard.cut_refusal("/sdcard/ROMs/n3ds/load/mods/x"), None);
        assert_eq!(guard.paste_refusal("/sdcard/ROMs/n3ds/load"), None);
        assert_eq!(guard.paste_refusal("/sdcard/ROMs/n3ds/cheats"), None);
        // Games next to Azahar's folders stay free.
        assert_eq!(guard.cut_refusal("/sdcard/ROMs/n3ds/Zelda/game.3ds"), None);
        assert_eq!(guard.paste_refusal("/sdcard/ROMs/n3ds/Zelda"), None);
        // A scan sorts nothing in Azahar's data, load and cheats included.
        assert_eq!(guard.scan_refusal("/sdcard/ROMs/n3ds/sdmc").as_deref(), Some(AZAHAR_SCAN));
        assert_eq!(guard.scan_refusal("/sdcard/ROMs/n3ds/load/mods").as_deref(), Some(AZAHAR_SCAN));
        assert_eq!(guard.scan_refusal("/sdcard/ROMs/n3ds/Zelda"), None);
        assert_eq!(guard.scan_refusal("/sdcard/Download"), None);
    }

    #[test]
    fn azahar_user_folder_inside_the_3ds_folder() {
        let user = ["/sdcard/ROMs/3ds/azahar"];
        let guard = Guard::with(&[], &user);
        assert_eq!(guard.cut_refusal("/sdcard/ROMs/3ds/azahar").as_deref(), Some(AZAHAR_CUT));
        assert_eq!(guard.cut_refusal("/sdcard/ROMs/3ds/azahar/anything").as_deref(), Some(AZAHAR_CUT));
        assert_eq!(guard.paste_refusal("/sdcard/ROMs/3ds/azahar").as_deref(), Some(AZAHAR_PASTE));
        assert_eq!(guard.cut_refusal("/sdcard/ROMs/3ds/azahar/cheats/c.txt"), None);
        assert_eq!(guard.paste_refusal("/sdcard/ROMs/3ds/azahar/cheats"), None);
        // A game in the 3DS folder next to the user folder stays free.
        assert_eq!(guard.cut_refusal("/sdcard/ROMs/3ds/game.3ds"), None);
    }

    #[test]
    fn a_3ds_folder_without_nand_and_sdmc_is_just_games() {
        let guard = Guard::with(&[], NO_AZAHAR);
        assert_eq!(guard.cut_refusal("/sdcard/ROMs/n3ds/sdmc/x"), None);
        assert_eq!(guard.paste_refusal("/sdcard/ROMs/n3ds/nand"), None);
    }

    #[test]
    fn emulator_folders_warn_and_can_be_confirmed() {
        let user = ["/sdcard/ROMs/n3ds"];
        let strict = Guard::with(&[], &user);
        let ok = Guard::with(&[], &user).confirmed(true);
        // Refused until confirmed.
        assert!(strict.cut_refusal("/sdcard/Android/data/x").is_some());
        assert!(strict.paste_refusal("/sdcard/Android/data").is_some());
        assert_eq!(ok.cut_refusal("/sdcard/Android/data/x"), None);
        assert_eq!(ok.paste_refusal("/sdcard/Android/data"), None);
        assert_eq!(ok.cut_refusal("/sdcard/ROMs/n3ds/sdmc/x"), None);
        assert_eq!(ok.paste_refusal("/sdcard/ROMs/n3ds/sdmc"), None);
        // Still hard after confirming.
        assert!(ok.cut_refusal("/sdcard").is_some());
        assert_eq!(ok.cut_refusal("/sdcard/ThorBro/logs"), None);
        assert_eq!(ok.paste_refusal("/sdcard/ThorBro"), None);
        assert!(strict.paste_refusal("/sdcard/ThorBro").is_some());
        assert_eq!(ok.cut_refusal("/sdcard/ROMs/psx"), None);
        assert!(strict.cut_refusal("/sdcard/ROMs/psx").is_some());
        // Warnings: out and in, none for copies out, none elsewhere.
        let w = strict.warnings(&["/sdcard/Android/data/x/save".into()], Some("/sdcard/Download"), true);
        assert_eq!(w.len(), 1);
        assert!(strict.warnings(&["/sdcard/Android/data/x/save".into()], Some("/sdcard/Download"), false).is_empty());
        let w = strict.warnings(&["/sdcard/Download/a".into()], Some("/sdcard/ROMs/n3ds/sdmc"), false);
        assert_eq!(w.len(), 1);
        assert!(strict.warnings(&["/sdcard/Download/a".into()], Some("/sdcard/Download"), true).is_empty());
        // Delete or rename (no destination) warns about the library too.
        assert_eq!(strict.warnings(&["/sdcard/ROMs/psx".into()], None, true).len(), 1);
        // A storage root can't be moved at all: refused, no warning.
        assert!(strict.warnings(&["/sdcard".into()], None, true).is_empty());
        assert!(ok.cut_refusal("/sdcard").is_some());
    }

    #[test]
    fn moving_checks_both_ends() {
        let guard = Guard::with(&[], NO_AZAHAR);
        assert!(guard.move_refusal("/sdcard/Download/a", "/sdcard/Android/data").is_some());
        assert!(guard.move_refusal("/sdcard/ROMs/psx", "/sdcard/Download").is_some());
        assert_eq!(guard.move_refusal("/sdcard/Download/a.iso", "/sdcard/ROMs/psx"), None);
    }
}
