//! "A new version is out": compares this ThorBro and the ThorBro app on the Thor with the latest
//! GitHub releases. Only a hint with a link to the release page; nothing is downloaded or
//! installed (Alek's decision, issue #34). That way an update can never get in the way of a
//! running transfer or sync: the user installs it when ThorBro is closed.
//!
//! One HTTPS request per repository (api.github.com, no login), at most once per launch from the
//! UI. Offline or rate-limited simply means "no hint". Used by `commands::check_updates`.

use crate::adb::{sh, shell_quote};
use serde::{Deserialize, Serialize};
use std::time::Duration;

/// Repository of the PC app.
const PC_REPO: &str = "catzeyea/ThorBro";
/// Repository and package of the Thor app.
const THOR_REPO: &str = "catzeyea/ThorBroAndroid";
const THOR_PACKAGE: &str = "dev.catzeyea.thorbro";

/// How long the release check may take.
const TIMEOUT: Duration = Duration::from_secs(8);

/// A newer release than the installed version.
#[derive(Serialize, Debug, PartialEq)]
pub struct Update {
    pub current: String,
    pub latest: String,
    /// The release page.
    pub url: String,
    /// The download that fits (this OS for the PC app, the APK for the Thor app), if found.
    pub asset: Option<String>,
}

/// What `check` found. `None` = up to date, not installed or not known.
#[derive(Serialize, Debug, Default)]
pub struct Updates {
    pub pc: Option<Update>,
    pub thor_app: Option<Update>,
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
}

/// `"v0.3.10"` -> `[0, 3, 10]`. Anything after a `-` or `+` is ignored; `None` if not numeric.
fn parse_version(text: &str) -> Option<Vec<u64>> {
    let core = text.trim().trim_start_matches(['v', 'V']).split(['-', '+']).next()?;
    core.split('.').map(|part| part.parse().ok()).collect()
}

/// Is `latest` newer than `current`? Unknown versions never count as newer.
pub fn is_newer(latest: &str, current: &str) -> bool {
    match (parse_version(latest), parse_version(current)) {
        (Some(mut a), Some(mut b)) => {
            let len = a.len().max(b.len());
            a.resize(len, 0);
            b.resize(len, 0);
            a > b
        }
        _ => false,
    }
}

/// The asset for this OS among `names`, as the release workflow names them.
fn pc_asset(names: &[String]) -> Option<String> {
    let wanted: &[&str] = if cfg!(windows) {
        &["_x64-setup.exe", "-windows-portable.zip"]
    } else if cfg!(target_os = "macos") {
        &[".dmg"]
    } else {
        &[".AppImage", ".deb", ".rpm"]
    };
    wanted.iter().find_map(|suffix| names.iter().find(|name| name.ends_with(suffix)).cloned())
}

/// The latest published release of `repo`.
fn latest_release(repo: &str) -> Result<Release, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(TIMEOUT)).build().into();
    let mut response = agent
        .get(&format!("https://api.github.com/repos/{repo}/releases/latest"))
        .header("Accept", "application/vnd.github+json")
        .header("User-Agent", concat!("ThorBro/", env!("CARGO_PKG_VERSION")))
        .call()
        .map_err(|e| e.to_string())?;
    let text = response.body_mut().read_to_string().map_err(|e| e.to_string())?;
    let release: Release = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    if release.draft || release.prerelease {
        return Err("no published release".into());
    }
    Ok(release)
}

/// An `Update` if `release` is newer than `current`.
fn update_from(release: &Release, current: &str, asset: Option<String>) -> Option<Update> {
    is_newer(&release.tag_name, current).then(|| Update {
        current: current.to_string(),
        latest: release.tag_name.trim_start_matches(['v', 'V']).to_string(),
        url: release.html_url.clone(),
        asset,
    })
}

/// `versionName` of the Thor app from `dumpsys package` output.
fn version_name(dumpsys: &str) -> Option<String> {
    dumpsys.lines().find_map(|line| line.trim().strip_prefix("versionName=")).map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}

/// The installed Thor app's version (adb), `None` if it isn't installed.
fn thor_app_version() -> Option<String> {
    version_name(&sh(&format!("dumpsys package {} | grep versionName=", shell_quote(THOR_PACKAGE))).stdout)
}

/// Checks both apps. `connected`: whether to ask the Thor for its app version.
pub fn check(connected: bool) -> Updates {
    let pc = latest_release(PC_REPO).ok().and_then(|release| {
        let names: Vec<String> = release.assets.iter().map(|asset| asset.name.clone()).collect();
        update_from(&release, env!("CARGO_PKG_VERSION"), pc_asset(&names))
    });
    let thor_app = connected.then(thor_app_version).flatten().and_then(|current| {
        let release = latest_release(THOR_REPO).ok()?;
        let apk = release.assets.iter().map(|asset| asset.name.clone()).find(|name| name.ends_with(".apk"));
        update_from(&release, &current, apk)
    });
    Updates { pc, thor_app }
}

/// Web address of a section of docs/GUIDE.md on GitHub (the in-app help cards link to it). The
/// anchor may only hold lowercase letters, digits and `-`, so nothing else can be opened this way.
pub fn guide_url(anchor: &str) -> Result<String, String> {
    if !anchor.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') {
        return Err(format!("Not a guide section: {anchor}"));
    }
    let base = "https://github.com/catzeyea/ThorBro/blob/main/docs/GUIDE.md";
    Ok(if anchor.is_empty() { base.to_string() } else { format!("{base}#{anchor}") })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_by_number() {
        assert!(is_newer("v0.3.10", "0.3.9"));
        assert!(is_newer("0.4", "0.3.3"));
        assert!(!is_newer("v0.3.3", "0.3.3"));
        assert!(!is_newer("0.3.3", "0.3.3.0"));
        assert!(!is_newer("v0.3.2", "0.3.3"));
        assert!(is_newer("1.0.0-beta", "0.9"));
        assert!(!is_newer("latest", "0.3.3"));
        assert!(!is_newer("0.4.0", "dev"));
    }

    #[test]
    fn picks_this_os_asset_and_reads_the_thor_version() {
        let names: Vec<String> = ["ThorBro-0.3.4-1.x86_64.rpm", "ThorBro-0.3.4-windows-portable.zip", "ThorBro_0.3.4_aarch64.dmg", "ThorBro_0.3.4_amd64.AppImage", "ThorBro_0.3.4_amd64.deb", "ThorBro_0.3.4_x64-setup.exe"]
            .iter()
            .map(|name| name.to_string())
            .collect();
        let asset = pc_asset(&names).unwrap();
        if cfg!(target_os = "linux") {
            assert_eq!(asset, "ThorBro_0.3.4_amd64.AppImage");
        }
        assert_eq!(version_name("    versionCode=3 minSdk=30\n    versionName=0.2.0\n").as_deref(), Some("0.2.0"));
        assert_eq!(version_name(""), None);
    }

    #[test]
    fn update_only_when_newer() {
        let release = Release { tag_name: "v0.3.4".into(), html_url: "https://github.com/catzeyea/ThorBro/releases/tag/v0.3.4".into(), draft: false, prerelease: false, assets: vec![] };
        let update = update_from(&release, "0.3.3", None).unwrap();
        assert_eq!((update.current.as_str(), update.latest.as_str()), ("0.3.3", "0.3.4"));
        assert!(update_from(&release, "0.3.4", None).is_none());
    }

    #[test]
    fn guide_links_only_for_plain_anchors() {
        assert_eq!(guide_url("4-sync-saves").unwrap(), "https://github.com/catzeyea/ThorBro/blob/main/docs/GUIDE.md#4-sync-saves");
        assert_eq!(guide_url("").unwrap(), "https://github.com/catzeyea/ThorBro/blob/main/docs/GUIDE.md");
        assert!(guide_url("x?evil=1").is_err());
        assert!(guide_url("../x").is_err());
    }

    /// Network: asks GitHub for real (needs internet).
    #[test]
    #[ignore]
    fn network_latest_release() {
        let release = latest_release(PC_REPO).unwrap();
        assert!(parse_version(&release.tag_name).is_some(), "{}", release.tag_name);
    }
}
