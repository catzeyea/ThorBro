//! "A new version is out": compares this ThorBro and the ThorBro app on the Thor with GitHub.
//!
//! Two channels (the user picks one in Settings > About):
//! - `Release` (default): the latest published release. Only a hint with a link to the release
//!   page (Alek's decision, issue #34).
//! - `Nightly`: the rolling pre-release `nightly` that the CI rebuilds on every push to main.
//!   No release has to be cut: the release body says `commit: <sha>`, the build knows its own
//!   commit (`THORBRO_COMMIT`, set by CI; the Thor app carries it in `versionName` after a `+`).
//!   Here the button can download the file and install it (`install`), but only when the UI says
//!   nothing is being copied, so an update never gets in the way of a transfer or sync.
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

/// Name of the rolling pre-release of the nightly channel (a git tag in both repositories).
const NIGHTLY_TAG: &str = "nightly";
/// The commit this build was made from; set by CI (`THORBRO_COMMIT`), absent in local builds.
const BUILD_COMMIT: Option<&str> = option_env!("THORBRO_COMMIT");

/// Which releases to look at.
#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Channel {
    #[default]
    Release,
    Nightly,
}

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
    /// Direct download address of `asset` (only set on the nightly channel, for `install`).
    pub asset_url: Option<String>,
    /// "release" or "nightly".
    pub channel: &'static str,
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
    body: Option<String>,
    #[serde(default)]
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    #[serde(default)]
    browser_download_url: String,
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
    fetch_release(&format!("https://api.github.com/repos/{repo}/releases/latest"))
}

/// The rolling nightly pre-release of `repo` (drafts don't count, pre-releases do).
fn nightly_release(repo: &str) -> Result<Release, String> {
    fetch_release(&format!("https://api.github.com/repos/{repo}/releases/tags/{NIGHTLY_TAG}"))
}

fn fetch_release(url: &str) -> Result<Release, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(TIMEOUT)).build().into();
    let mut response = agent
        .get(url)
        .header("Accept", "application/vnd.github+json")
        .header("User-Agent", concat!("ThorBro/", env!("CARGO_PKG_VERSION")))
        .call()
        .map_err(|e| e.to_string())?;
    let text = response.body_mut().read_to_string().map_err(|e| e.to_string())?;
    let release: Release = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    // `releases/latest` never returns drafts or pre-releases, and the nightly one is a pre-release.
    if release.draft {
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
        asset_url: None,
        channel: "release",
    })
}

/// The commit a nightly release was built from: the `commit: <sha>` line of its body.
fn nightly_commit(release: &Release) -> Option<String> {
    let body = release.body.as_deref()?;
    let sha = body.lines().find_map(|line| line.trim().strip_prefix("commit:"))?.trim();
    (sha.len() >= 7 && sha.chars().all(|c| c.is_ascii_hexdigit())).then(|| sha.to_ascii_lowercase())
}

fn short(sha: &str) -> String {
    sha.chars().take(7).collect()
}

/// Is `latest` a different commit than `current`? Only the first 7 characters count. Unknown
/// builds (local, no `THORBRO_COMMIT`) never get a nightly hint.
pub fn is_other_commit(latest: &str, current: &str) -> bool {
    let (a, b) = (short(latest), short(current));
    a.len() == 7 && b.len() == 7 && a != b
}

/// An `Update` if the nightly `release` was built from another commit than `current`.
fn nightly_update(release: &Release, current: Option<&str>, asset: Option<&Asset>) -> Option<Update> {
    let latest = nightly_commit(release)?;
    let current = current?;
    is_other_commit(&latest, current).then(|| Update {
        current: short(current),
        latest: short(&latest),
        url: release.html_url.clone(),
        asset: asset.map(|a| a.name.clone()),
        asset_url: asset.map(|a| a.browser_download_url.clone()).filter(|url| !url.is_empty()),
        channel: "nightly",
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

/// The commit after the `+` of a version text (`0.2.0+1a2b3c4` -> `1a2b3c4`).
fn commit_of_version(version: &str) -> Option<&str> {
    version.split_once('+').map(|(_, commit)| commit.trim()).filter(|c| !c.is_empty())
}

/// Checks both apps. `connected`: whether to ask the Thor for its app version.
pub fn check(connected: bool, channel: Channel) -> Updates {
    let thor_version = connected.then(thor_app_version).flatten();
    if channel == Channel::Nightly {
        let pc = nightly_release(PC_REPO).ok().and_then(|release| {
            let names: Vec<String> = release.assets.iter().map(|asset| asset.name.clone()).collect();
            let asset = pc_asset(&names).and_then(|name| release.assets.iter().find(|a| a.name == name));
            nightly_update(&release, BUILD_COMMIT, asset)
        });
        let thor_app = thor_version.and_then(|version| {
            let release = nightly_release(THOR_REPO).ok()?;
            let asset = release.assets.iter().find(|a| a.name.ends_with(".apk"));
            nightly_update(&release, commit_of_version(&version), asset)
        });
        return Updates { pc, thor_app };
    }
    let pc = latest_release(PC_REPO).ok().and_then(|release| {
        let names: Vec<String> = release.assets.iter().map(|asset| asset.name.clone()).collect();
        update_from(&release, env!("CARGO_PKG_VERSION"), pc_asset(&names))
    });
    let thor_app = thor_version.and_then(|current| {
        let release = latest_release(THOR_REPO).ok()?;
        let apk = release.assets.iter().map(|asset| asset.name.clone()).find(|name| name.ends_with(".apk"));
        update_from(&release, &current, apk)
    });
    Updates { pc, thor_app }
}

/// Only files from our own nightly releases may be downloaded and installed.
fn allowed_download(url: &str) -> Option<&str> {
    let ours = [format!("https://github.com/{PC_REPO}/releases/download/{NIGHTLY_TAG}/"), format!("https://github.com/{THOR_REPO}/releases/download/{NIGHTLY_TAG}/")];
    let name = ours.iter().find_map(|prefix| url.strip_prefix(prefix.as_str()))?;
    let ok = !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || "._-+".contains(c)) && !name.starts_with('.');
    ok.then_some(name)
}

/// Downloads a nightly file and installs it. `thor`: the APK goes to the Thor with
/// `adb install -r` (keeps its data); otherwise the PC installer is started (Windows, macOS,
/// deb/rpm) or, for an AppImage, made executable and shown in its folder. Returns what happened.
pub fn install(url: &str, thor: bool) -> Result<String, String> {
    let name = allowed_download(url).ok_or("This isn't a download from a ThorBro nightly release.")?;
    if thor != name.ends_with(".apk") {
        return Err("That file doesn't fit what is being updated.".into());
    }
    let dir = std::env::temp_dir().join("thorbro-update");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let file = dir.join(name);
    crate::toolsetup::download_file(url, &file)?;
    if thor {
        let out = crate::adb::run(&[std::ffi::OsStr::new("install"), std::ffi::OsStr::new("-r"), file.as_os_str()]);
        return if out.ok && out.stdout.contains("Success") {
            Ok("The Thor app is updated.".into())
        } else {
            Err(format!("Installing on the Thor failed: {}{}", out.stdout.trim(), out.stderr.trim()))
        };
    }
    #[cfg(unix)]
    if name.ends_with(".AppImage") {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755));
        open_path(&dir)?;
        return Ok(format!("Downloaded {name}. Close ThorBro and start the new file from the folder that opened."));
    }
    open_path(&file)?;
    Ok(format!("Downloaded {name} and started it. Close ThorBro to finish the update."))
}

/// Opens a file or folder with the system's default program.
fn open_path(path: &std::path::Path) -> Result<(), String> {
    let program = if cfg!(windows) {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    crate::adb::cmd(program).arg(path).spawn().map(|_| ()).map_err(|e| format!("couldn't open {}: {e}", path.display()))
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
        let release = Release { tag_name: "v0.3.4".into(), html_url: "https://github.com/catzeyea/ThorBro/releases/tag/v0.3.4".into(), draft: false, body: None, assets: vec![] };
        let update = update_from(&release, "0.3.3", None).unwrap();
        assert_eq!((update.current.as_str(), update.latest.as_str()), ("0.3.3", "0.3.4"));
        assert!(update_from(&release, "0.3.4", None).is_none());
    }

    fn nightly(body: &str) -> Release {
        Release { tag_name: "nightly".into(), html_url: "https://github.com/catzeyea/ThorBro/releases/tag/nightly".into(), draft: false, body: Some(body.into()), assets: vec![] }
    }

    #[test]
    fn nightly_is_a_different_commit() {
        let release = nightly("Built from main.\ncommit: 0123456789ABCDEF0123456789abcdef01234567\n");
        assert_eq!(nightly_commit(&release).as_deref(), Some("0123456789abcdef0123456789abcdef01234567"));
        let update = nightly_update(&release, Some("aaaaaaa1111"), None).unwrap();
        assert_eq!((update.current.as_str(), update.latest.as_str(), update.channel), ("aaaaaaa", "0123456", "nightly"));
        assert!(nightly_update(&release, Some("0123456ffff"), None).is_none(), "same commit");
        assert!(nightly_update(&release, None, None).is_none(), "local build");
        assert!(nightly_commit(&nightly("no commit here")).is_none());
        assert!(nightly_commit(&nightly("commit: not-a-sha")).is_none());
        assert_eq!(commit_of_version("0.2.0+1a2b3c4"), Some("1a2b3c4"));
        assert_eq!(commit_of_version("0.2.0"), None);
    }

    #[test]
    fn only_our_nightly_files_are_downloaded() {
        assert_eq!(allowed_download("https://github.com/catzeyea/ThorBro/releases/download/nightly/ThorBro_0.3.3_amd64.deb"), Some("ThorBro_0.3.3_amd64.deb"));
        assert!(allowed_download("https://github.com/catzeyea/ThorBroAndroid/releases/download/nightly/thorbro.apk").is_some());
        assert!(allowed_download("https://github.com/catzeyea/ThorBro/releases/download/v0.3.3/x.exe").is_none());
        assert!(allowed_download("https://github.com/evil/ThorBro/releases/download/nightly/x.exe").is_none());
        assert!(allowed_download("https://github.com/catzeyea/ThorBro/releases/download/nightly/../x.exe").is_none());
        assert!(allowed_download("https://github.com/catzeyea/ThorBro/releases/download/nightly/a b.exe").is_none());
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
