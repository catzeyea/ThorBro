//! Emulator overview (issue #120): every emulator ThorBro has a profile for, with whether it is
//! installed on the Thor, its version and the save location ThorBro found. Shown as a card on
//! Start and added to "Copy debug info". A missing emulator is normal (not an error).
//!
//! Versions come from one `dumpsys package` call per installed emulator.

use crate::adb::{sh_script, shell_quote};
use crate::emulators::{self, thor};
use serde::Serialize;
use std::collections::BTreeMap;

/// One row of the table.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Row {
    pub id: String,
    pub name: String,
    pub console: String,
    pub package: String,
    pub installed: bool,
    /// `versionName` of the installed package, `None` if it couldn't be read.
    pub version: Option<String>,
    /// Where ThorBro found the saves (the emulator's data folder), `None` if not found.
    pub save_location: Option<String>,
    /// Save folders that have content.
    pub saves: usize,
}

/// Builds the script that prints `@@<package>` and the version line for each package.
fn version_script(packages: &[&str]) -> String {
    packages
        .iter()
        .map(|package| format!("echo @@{package}; dumpsys package {} 2>/dev/null | grep -m1 versionName", shell_quote(package)))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Package -> versionName from the output of `version_script`.
pub fn parse_versions(output: &str) -> BTreeMap<String, String> {
    let mut versions = BTreeMap::new();
    let mut current: Option<String> = None;
    for line in output.lines() {
        if let Some(package) = line.strip_prefix("@@") {
            current = Some(package.trim().to_string());
        } else if let (Some(package), Some(version)) = (&current, line.trim().strip_prefix("versionName=")) {
            if !version.is_empty() {
                versions.insert(package.clone(), version.to_string());
            }
        }
    }
    versions
}

/// Reads the overview from the Thor (adb). Fails only if the installed packages can't be listed.
pub fn overview() -> Result<Vec<Row>, String> {
    let installed = thor::installed_packages().ok_or("Couldn't list the apps on the Thor")?;
    let profiles = emulators::load();
    let packages: Vec<&str> = profiles.iter().filter(|p| installed.contains(&p.package)).map(|p| p.package.as_str()).collect();
    let versions = if packages.is_empty() { BTreeMap::new() } else { parse_versions(&sh_script(&version_script(&packages)).stdout) };
    Ok(profiles
        .iter()
        .map(|profile| {
            let is_installed = installed.contains(&profile.package);
            let (save_location, saves) = if is_installed {
                let resolved = thor::resolve(profile);
                let saves = resolved.list_saves();
                (resolved.bases.first().cloned().or_else(|| saves.first().map(|(_, path)| path.clone())), saves.len())
            } else {
                (None, 0)
            };
            Row {
                id: profile.id.clone(),
                name: profile.name.clone(),
                console: profile.console.clone(),
                package: profile.package.clone(),
                installed: is_installed,
                version: versions.get(&profile.package).cloned(),
                save_location,
                saves,
            }
        })
        .collect())
}

/// Lines for "Copy debug info".
pub fn debug_lines(rows: &[Row]) -> Vec<String> {
    let mut lines = vec!["Emulators:".to_string()];
    for row in rows {
        lines.push(if row.installed {
            format!("  {}: {} ({}), saves: {}", row.name, row.version.as_deref().unwrap_or("version unknown"), row.package, row.save_location.as_deref().unwrap_or("not found"))
        } else {
            format!("  {}: not installed", row.name)
        });
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_versions_per_package() {
        let out = "@@dev.eden.eden_emulator\n    versionName=0.0.3\n@@org.dolphinemu.dolphinemu\n@@com.x.y\n  versionName=1.2.3-beta\n";
        let versions = parse_versions(out);
        assert_eq!(versions.get("dev.eden.eden_emulator").map(String::as_str), Some("0.0.3"));
        assert_eq!(versions.get("com.x.y").map(String::as_str), Some("1.2.3-beta"));
        assert!(!versions.contains_key("org.dolphinemu.dolphinemu"), "no version line, no entry");
    }

    #[test]
    fn debug_lines_name_missing_ones_plainly() {
        let row = |installed| Row { id: "eden".into(), name: "Eden".into(), console: "switch".into(), package: "dev.eden".into(), installed, version: installed.then(|| "0.0.3".to_string()), save_location: None, saves: 0 };
        let lines = debug_lines(&[row(true), row(false)]);
        assert_eq!(lines[1], "  Eden: 0.0.3 (dev.eden), saves: not found");
        assert_eq!(lines[2], "  Eden: not installed");
    }
}
