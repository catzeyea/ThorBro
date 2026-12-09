//! Scanning the PC's game library (Steam) so the user can pick games that become Sunshine apps.
//! Sunshine apps are what the Thor lists (stream profile, "Play on Thor"), so "make a shortcut"
//! means: add a Sunshine app that starts the game (`POST /api/apps`, see `admin::add_app`).
//! Read-only on the Steam side: only `libraryfolders.vdf` and `appmanifest_*.acf` are read.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// A game found on this PC.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct LibraryGame {
    /// Where it was found (`Steam`).
    pub source: String,
    /// Steam app id.
    pub id: String,
    pub name: String,
    /// True if Sunshine already has an app with this name.
    #[serde(default)]
    pub in_sunshine: bool,
}

/// Steam entries that are not games.
fn is_tool(name: &str) -> bool {
    let lower = name.to_lowercase();
    lower.starts_with("steamworks common")
        || lower.starts_with("proton")
        || lower.starts_with("steam linux runtime")
        || lower.starts_with("steamvr")
}

/// The value of `"key"   "value"` in one line of a VDF/ACF file, if the line has that key.
fn vdf_value(line: &str, key: &str) -> Option<String> {
    let mut parts = line.trim().split('"').filter(|part| !part.trim().is_empty());
    let (k, v) = (parts.next()?, parts.next()?);
    k.eq_ignore_ascii_case(key).then(|| v.replace("\\\\", "\\"))
}

/// Reads `appid` and `name` from the text of an `appmanifest_*.acf`.
pub fn parse_manifest(text: &str) -> Option<(String, String)> {
    let id = text.lines().find_map(|line| vdf_value(line, "appid"))?;
    let name = text.lines().find_map(|line| vdf_value(line, "name"))?;
    (!id.is_empty() && id.chars().all(|c| c.is_ascii_digit()) && !name.trim().is_empty() && !is_tool(&name)).then_some((id, name.trim().to_string()))
}

/// The `path` entries of `libraryfolders.vdf`.
pub fn parse_library_folders(text: &str) -> Vec<PathBuf> {
    text.lines().filter_map(|line| vdf_value(line, "path")).map(PathBuf::from).collect()
}

/// Folders that may be a Steam installation.
fn steam_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if cfg!(windows) {
        for var in ["ProgramFiles(x86)", "ProgramFiles"] {
            if let Some(base) = std::env::var_os(var) {
                roots.push(PathBuf::from(base).join("Steam"));
            }
        }
    } else if let Some(home) = dirs::home_dir() {
        roots.push(home.join(".local/share/Steam"));
        roots.push(home.join(".steam/steam"));
        roots.push(home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"));
        roots.push(home.join("Library/Application Support/Steam"));
    }
    roots
}

/// All installed Steam games on this PC, sorted by name, without duplicates.
pub fn scan_steam() -> Vec<LibraryGame> {
    let mut libraries: Vec<PathBuf> = Vec::new();
    for root in steam_roots().into_iter().filter(|root| root.join("steamapps").is_dir()) {
        libraries.push(root.clone());
        if let Ok(text) = std::fs::read_to_string(root.join("steamapps").join("libraryfolders.vdf")) {
            libraries.extend(parse_library_folders(&text));
        }
    }
    let mut games: Vec<LibraryGame> = Vec::new();
    let mut seen: Vec<PathBuf> = Vec::new();
    for library in libraries {
        let steamapps = library.join("steamapps");
        let canonical = std::fs::canonicalize(&steamapps).unwrap_or_else(|_| steamapps.clone());
        if seen.contains(&canonical) {
            continue;
        }
        seen.push(canonical);
        games.extend(scan_steamapps(&steamapps));
    }
    games.sort_by_key(|game| game.name.to_lowercase());
    games.dedup_by(|a, b| a.id == b.id);
    games
}

fn scan_steamapps(steamapps: &Path) -> Vec<LibraryGame> {
    let Ok(entries) = std::fs::read_dir(steamapps) else { return Vec::new() };
    entries
        .flatten()
        .filter(|entry| {
            let name = entry.file_name().to_string_lossy().to_string();
            name.starts_with("appmanifest_") && name.ends_with(".acf")
        })
        .filter_map(|entry| std::fs::read_to_string(entry.path()).ok())
        .filter_map(|text| parse_manifest(&text))
        .map(|(id, name)| LibraryGame { source: "Steam".into(), id, name, in_sunshine: false })
        .collect()
}

/// Scans the library and marks games Sunshine already has (`sunshine_apps` = its app names).
pub fn scan(sunshine_apps: &[String]) -> Vec<LibraryGame> {
    let mut games = scan_steam();
    for game in &mut games {
        game.in_sunshine = sunshine_apps.iter().any(|app| app.trim().eq_ignore_ascii_case(&game.name));
    }
    games
}

/// The command that starts a Steam game on this PC, for the Sunshine app's `detached` list.
pub fn steam_launch_command(id: &str) -> Result<String, String> {
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_digit()) {
        return Err("Invalid Steam app id".into());
    }
    Ok(if cfg!(windows) { format!("cmd /C start steam://rungameid/{id}") } else { format!("steam steam://rungameid/{id}") })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_is_parsed() {
        let text = "\"AppState\"\n{\n\t\"appid\"\t\t\"620\"\n\t\"name\"\t\t\"Portal 2\"\n}\n";
        assert_eq!(parse_manifest(text), Some(("620".into(), "Portal 2".into())));
        assert_eq!(parse_manifest("\"appid\" \"228980\"\n\"name\" \"Steamworks Common Redistributables\""), None);
        assert_eq!(parse_manifest("garbage"), None);
    }

    #[test]
    fn library_folders_are_parsed() {
        let text = "\"libraryfolders\"\n{\n\t\"0\"\n\t{\n\t\t\"path\"\t\t\"D:\\\\Games\\\\Steam\"\n\t}\n}";
        assert_eq!(parse_library_folders(text), vec![PathBuf::from("D:\\Games\\Steam")]);
    }

    #[test]
    fn launch_command_rejects_bad_ids() {
        assert!(steam_launch_command("620").unwrap().ends_with("steam://rungameid/620"));
        assert!(steam_launch_command("620; rm -rf /").is_err());
        assert!(steam_launch_command("").is_err());
    }
}
