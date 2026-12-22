//! First-run setup (issue #72): finds out what is missing before the first connection (adb,
//! scrcpy, a USB driver on Windows) and can download adb and scrcpy into ThorBro's own data folder.
//!
//! - Nothing is installed system-wide and nothing needs administrator rights: the tools go to
//!   `<data folder>/thorBro/tools/` and are found from there (`adb::adb_candidates`,
//!   `stream::scrcpy`), after the ones next to ThorBro and in `PATH`, so your own install wins.
//! - Downloads happen only when the user presses the button, from the official sources:
//!   Google's Android SDK Platform-Tools (`dl.google.com`) and scrcpy's GitHub releases.
//!   Both come over HTTPS; ThorBro doesn't verify an extra checksum.
//! - Windows: a USB device with a driver problem is reported with its name, and the fix
//!   (Google USB Driver) is explained in the UI.
//!
//! Used by `commands::setup_check` and `commands::setup_download`.

use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Biggest download accepted (scrcpy and platform-tools are well below this).
const MAX_DOWNLOAD: u64 = 400 * 1024 * 1024;
const TIMEOUT: Duration = Duration::from_secs(300);

/// Where ThorBro keeps downloaded tools.
pub fn tools_dir() -> Option<PathBuf> {
    Some(dirs::data_dir()?.join("thorBro").join("tools"))
}

/// What is known about one tool.
#[derive(Serialize, Debug, Default, PartialEq)]
pub struct ToolInfo {
    pub found: bool,
    /// First line of `<tool> version`, when it ran.
    pub version: String,
    /// Where it was found.
    pub path: String,
    /// It lives in ThorBro's tools folder (so ThorBro can update it).
    pub downloaded: bool,
}

#[derive(Serialize, Debug)]
pub struct Check {
    pub os: &'static str,
    pub adb: ToolInfo,
    pub scrcpy: ToolInfo,
    /// Windows: names of USB devices that have a driver problem (empty elsewhere).
    pub usb_problems: Vec<String>,
    pub tools_dir: String,
}

fn info(path: Option<PathBuf>, version_arg: &str) -> ToolInfo {
    let Some(path) = path else { return ToolInfo::default() };
    if !path.is_absolute() && crate::util::which(&path.to_string_lossy()).is_none() {
        return ToolInfo::default();
    }
    let mut command = crate::adb::cmd(&path);
    command.arg(version_arg);
    let version = crate::util::run_with_timeout(command, "", Duration::from_secs(5))
        .and_then(|text| text.lines().find(|l| !l.trim().is_empty()).map(|l| l.trim().to_string()));
    let downloaded = tools_dir().is_some_and(|dir| path.starts_with(dir));
    ToolInfo { found: version.is_some(), version: version.unwrap_or_default(), path: path.to_string_lossy().into_owned(), downloaded }
}

/// Windows: USB devices with a driver problem, by name. Other systems: none.
pub fn usb_problems() -> Vec<String> {
    if !cfg!(windows) {
        return Vec::new();
    }
    let mut command = crate::adb::cmd("powershell");
    command.args([
        "-NoProfile",
        "-Command",
        "Get-PnpDevice -PresentOnly -Status Error | Where-Object { $_.InstanceId -like 'USB\\VID_*' } | ForEach-Object { $_.FriendlyName }",
    ]);
    crate::util::run_with_timeout(command, "", Duration::from_secs(8)).map(|text| parse_names(&text)).unwrap_or_default()
}

fn parse_names(text: &str) -> Vec<String> {
    let mut names: Vec<String> = text.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect();
    names.dedup();
    names
}

/// What is there and what is missing.
pub fn check() -> Check {
    let adb_path = crate::adb::adb_path();
    Check {
        os: std::env::consts::OS,
        adb: info(Some(adb_path), "version"),
        scrcpy: info(crate::stream::scrcpy_path(), "--version"),
        usb_problems: usb_problems(),
        tools_dir: tools_dir().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default(),
    }
}

/// The platform-tools download for this OS.
fn platform_tools_url(os: &str) -> Option<&'static str> {
    match os {
        "linux" => Some("https://dl.google.com/android/repository/platform-tools-latest-linux.zip"),
        "windows" => Some("https://dl.google.com/android/repository/platform-tools-latest-windows.zip"),
        "macos" => Some("https://dl.google.com/android/repository/platform-tools-latest-darwin.zip"),
        _ => None,
    }
}

/// The scrcpy release file for this OS and CPU, from the names of a release's assets.
fn pick_scrcpy_asset<'a>(names: &'a [String], os: &str, arch: &str) -> Option<&'a String> {
    let (needle, ext): (String, &str) = match (os, arch) {
        ("windows", _) => ("win64".into(), ".zip"),
        ("linux", "aarch64") => ("linux-aarch64".into(), ".tar.gz"),
        ("linux", _) => ("linux-x86_64".into(), ".tar.gz"),
        ("macos", "aarch64") => ("macos-aarch64".into(), ".tar.gz"),
        ("macos", _) => ("macos-x86_64".into(), ".tar.gz"),
        _ => return None,
    };
    names.iter().find(|n| n.starts_with("scrcpy-") && n.contains(&needle) && n.ends_with(ext))
}

#[derive(Deserialize)]
struct Release {
    assets: Vec<Asset>,
}
#[derive(Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder().timeout_global(Some(TIMEOUT)).build().into()
}

/// Downloads `url` to `dest`.
pub(crate) fn download_file(url: &str, dest: &Path) -> Result<(), String> {
    let mut response = agent()
        .get(url)
        .header("User-Agent", concat!("ThorBro/", env!("CARGO_PKG_VERSION")))
        .call()
        .map_err(|e| format!("Download failed: {e}"))?;
    let mut reader = response.body_mut().with_config().limit(MAX_DOWNLOAD).reader();
    let mut file = fs::File::create(dest).map_err(|e| e.to_string())?;
    std::io::copy(&mut reader, &mut file).map_err(|e| format!("Download failed: {e}"))?;
    Ok(())
}

/// Makes extracted programs runnable (unix). Files with an extension are data.
#[cfg(unix)]
fn make_executable(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    if path.extension().is_none() {
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o755));
    }
}
#[cfg(not(unix))]
fn make_executable(_path: &Path) {}

/// Strips the first path component (`platform-tools/adb` -> `adb`). `None` for unsafe or empty paths.
fn strip_top(name: &str, strip: bool) -> Option<PathBuf> {
    let mut parts: Vec<&str> = name.split('/').filter(|p| !p.is_empty()).collect();
    if strip && !parts.is_empty() {
        parts.remove(0);
    }
    if parts.is_empty() || parts.iter().any(|p| *p == ".." || p.contains('\\') || p.contains(':')) {
        return None;
    }
    Some(parts.iter().collect())
}

/// Extracts a zip into `dest`, dropping the top folder when `strip` is set.
fn extract_zip(archive: &Path, dest: &Path, strip: bool) -> Result<(), String> {
    let file = fs::File::open(archive).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| format!("The download is not a valid zip: {e}"))?;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).map_err(|e| e.to_string())?;
        let Some(rel) = strip_top(entry.name(), strip) else { continue };
        let target = dest.join(rel);
        if entry.is_dir() {
            fs::create_dir_all(&target).map_err(|e| e.to_string())?;
            continue;
        }
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut out = fs::File::create(&target).map_err(|e| e.to_string())?;
        std::io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
        make_executable(&target);
    }
    Ok(())
}

/// Extracts a `.tar.gz` into `dest`, dropping the top folder when `strip` is set.
fn extract_tar_gz(archive: &Path, dest: &Path, strip: bool) -> Result<(), String> {
    let file = fs::File::open(archive).map_err(|e| e.to_string())?;
    let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(file));
    for entry in tar.entries().map_err(|e| format!("The download is not a valid archive: {e}"))? {
        let mut entry = entry.map_err(|e| e.to_string())?;
        if !(entry.header().entry_type().is_file() || entry.header().entry_type().is_dir()) {
            continue;
        }
        let name = entry.path().map_err(|e| e.to_string())?.to_string_lossy().into_owned();
        let Some(rel) = strip_top(&name, strip) else { continue };
        let target = dest.join(rel);
        if entry.header().entry_type().is_dir() {
            fs::create_dir_all(&target).map_err(|e| e.to_string())?;
            continue;
        }
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut out = fs::File::create(&target).map_err(|e| e.to_string())?;
        let mut buf = Vec::new();
        entry.read_to_end(&mut buf).map_err(|e| e.to_string())?;
        std::io::Write::write_all(&mut out, &buf).map_err(|e| e.to_string())?;
        make_executable(&target);
    }
    Ok(())
}

/// Downloads and unpacks `tool` (`"adb"` or `"scrcpy"`) into the tools folder. Returns what was installed.
pub fn download(tool: &str) -> Result<ToolInfo, String> {
    let dir = tools_dir().ok_or("ThorBro has no data folder on this system.")?;
    let os = std::env::consts::OS;
    let temp = tempfile::tempdir().map_err(|e| e.to_string())?;
    match tool {
        "adb" => {
            let url = platform_tools_url(os).ok_or("No download for this system. Install adb with your package manager.")?;
            let file = temp.path().join("platform-tools.zip");
            download_file(url, &file)?;
            let target = dir.join("platform-tools");
            let _ = fs::remove_dir_all(&target);
            extract_zip(&file, &target, true)?;
            crate::adb::forget_adb_path();
            Ok(info(Some(crate::adb::adb_path()), "version"))
        }
        "scrcpy" => {
            let mut response = agent()
                .get("https://api.github.com/repos/Genymobile/scrcpy/releases/latest")
                .header("Accept", "application/vnd.github+json")
                .header("User-Agent", concat!("ThorBro/", env!("CARGO_PKG_VERSION")))
                .call()
                .map_err(|e| format!("Couldn't look up scrcpy: {e}"))?;
            let release: Release = serde_json::from_str(&response.body_mut().read_to_string().map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
            let names: Vec<String> = release.assets.iter().map(|a| a.name.clone()).collect();
            let name = pick_scrcpy_asset(&names, os, std::env::consts::ARCH).ok_or("No scrcpy download for this system. Install scrcpy with your package manager.")?;
            let asset = release.assets.iter().find(|a| &a.name == name).ok_or("asset vanished")?;
            let file = temp.path().join(name);
            download_file(&asset.browser_download_url, &file)?;
            let target = dir.join("scrcpy");
            let _ = fs::remove_dir_all(&target);
            if name.ends_with(".zip") { extract_zip(&file, &target, true)? } else { extract_tar_gz(&file, &target, true)? }
            Ok(info(crate::stream::scrcpy_path(), "--version"))
        }
        other => Err(format!("Unknown tool: {other}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn urls_per_os() {
        assert!(platform_tools_url("linux").unwrap().ends_with("platform-tools-latest-linux.zip"));
        assert!(platform_tools_url("windows").unwrap().contains("windows"));
        assert!(platform_tools_url("macos").unwrap().contains("darwin"));
        assert_eq!(platform_tools_url("freebsd"), None);
    }

    #[test]
    fn scrcpy_asset_is_picked_by_os_and_cpu() {
        let names: Vec<String> = [
            "scrcpy-linux-x86_64-v3.1.tar.gz", "scrcpy-linux-aarch64-v3.1.tar.gz", "scrcpy-macos-aarch64-v3.1.tar.gz",
            "scrcpy-macos-x86_64-v3.1.tar.gz", "scrcpy-win64-v3.1.zip", "scrcpy-win32-v3.1.zip", "scrcpy-server-v3.1", "SHA256SUMS.txt",
        ].iter().map(|s| s.to_string()).collect();
        assert_eq!(pick_scrcpy_asset(&names, "linux", "x86_64").unwrap(), "scrcpy-linux-x86_64-v3.1.tar.gz");
        assert_eq!(pick_scrcpy_asset(&names, "linux", "aarch64").unwrap(), "scrcpy-linux-aarch64-v3.1.tar.gz");
        assert_eq!(pick_scrcpy_asset(&names, "macos", "aarch64").unwrap(), "scrcpy-macos-aarch64-v3.1.tar.gz");
        assert_eq!(pick_scrcpy_asset(&names, "windows", "x86_64").unwrap(), "scrcpy-win64-v3.1.zip");
        assert!(pick_scrcpy_asset(&names, "freebsd", "x86_64").is_none());
    }

    #[test]
    fn top_folder_is_stripped_and_unsafe_paths_refused() {
        assert_eq!(strip_top("platform-tools/adb", true), Some(PathBuf::from("adb")));
        assert_eq!(strip_top("platform-tools/lib/x.so", true), Some(PathBuf::from("lib/x.so")));
        assert_eq!(strip_top("platform-tools/", true), None);
        assert_eq!(strip_top("../evil", false), None);
        assert_eq!(strip_top("a/../../evil", true), None);
        assert_eq!(strip_top("C:evil", false), None);
    }

    #[test]
    fn zip_extraction_strips_the_top_folder() {
        let dir = tempfile::tempdir().unwrap();
        let zip_path = dir.path().join("a.zip");
        let mut zip = zip::ZipWriter::new(fs::File::create(&zip_path).unwrap());
        let o = zip::write::SimpleFileOptions::default();
        zip.start_file("platform-tools/adb", o).unwrap();
        zip.write_all(b"binary").unwrap();
        zip.start_file("platform-tools/lib64/x.so", o).unwrap();
        zip.write_all(b"lib").unwrap();
        zip.finish().unwrap();
        let out = dir.path().join("out");
        extract_zip(&zip_path, &out, true).unwrap();
        assert_eq!(fs::read(out.join("adb")).unwrap(), b"binary");
        assert!(out.join("lib64/x.so").exists());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(fs::metadata(out.join("adb")).unwrap().permissions().mode() & 0o111, 0o111, "adb must be runnable");
        }
    }

    #[test]
    fn tar_gz_extraction_strips_the_top_folder() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.tar.gz");
        {
            let gz = flate2::write::GzEncoder::new(fs::File::create(&path).unwrap(), flate2::Compression::fast());
            let mut builder = tar::Builder::new(gz);
            let data = b"scrcpy-binary";
            let mut header = tar::Header::new_gnu();
            header.set_size(data.len() as u64);
            header.set_mode(0o644);
            header.set_cksum();
            builder.append_data(&mut header, "scrcpy-linux-x86_64-v3/scrcpy", &data[..]).unwrap();
            builder.into_inner().unwrap().finish().unwrap();
        }
        let out = dir.path().join("out");
        extract_tar_gz(&path, &out, true).unwrap();
        assert_eq!(fs::read(out.join("scrcpy")).unwrap(), b"scrcpy-binary");
    }

    #[test]
    fn driver_problem_names_are_parsed() {
        assert_eq!(parse_names("\r\nAndroid\r\nAndroid\r\n  \r\nUSB Device\r\n"), vec!["Android", "USB Device"]);
        assert!(parse_names("").is_empty());
    }
}
