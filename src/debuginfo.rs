//! "Copy debug info" (Help): a short text block for bug reports.
//!
//! It holds the app version, OS, adb/scrcpy versions, the Thor model and Android version, the
//! games folders ThorBro found and the last errors the UI showed. Personal data is stripped:
//! the home folder becomes `~`, the user name and the device serial are replaced
//! (`sanitize`). Nothing is sent anywhere; the UI only puts the text on the clipboard.
//! Used by `commands::debug_info`.

use crate::adb;
use std::time::Duration;

/// How many of the UI's recent errors go into the report.
const MAX_ERRORS: usize = 15;
/// How long `adb version` / `scrcpy --version` may take.
const TOOL_TIMEOUT: Duration = Duration::from_secs(5);

/// Replaces personal parts of `text`: the home folder (`~`), the user name and any of `secrets`
/// (device serials, Wi-Fi addresses) with a placeholder.
pub fn sanitize(text: &str, home: Option<&str>, user: Option<&str>, secrets: &[String]) -> String {
    let mut out = text.to_string();
    for secret in secrets.iter().filter(|s| s.len() >= 4) {
        out = out.replace(secret.as_str(), "<device>");
    }
    if let Some(home) = home.filter(|h| h.len() > 1) {
        out = out.replace(home, "~");
        // Windows paths may come with the other slash direction.
        out = out.replace(&home.replace('\\', "/"), "~");
    }
    if let Some(user) = user.filter(|u| u.len() >= 3) {
        out = out.replace(user, "<user>");
    }
    out
}

/// First line of `program args` output, or why it isn't available.
fn tool_version(program: Option<std::path::PathBuf>, args: &[&str]) -> String {
    let Some(program) = program else { return "not found".into() };
    let mut command = adb::cmd(program);
    command.args(args);
    match crate::util::run_with_timeout(command, "", TOOL_TIMEOUT) {
        Some(text) => text.lines().find(|l| !l.trim().is_empty()).unwrap_or("(no output)").trim().to_string(),
        None => "did not answer".into(),
    }
}

/// OS name and version, as far as it can be read cheaply.
fn os_line() -> String {
    let mut line = format!("{} {}", std::env::consts::OS, std::env::consts::ARCH);
    if cfg!(target_os = "linux") {
        if let Ok(release) = std::fs::read_to_string("/etc/os-release") {
            if let Some(name) = release.lines().find_map(|l| l.strip_prefix("PRETTY_NAME=")) {
                line = format!("{} ({})", name.trim_matches('"'), line);
            }
        }
    }
    line
}

/// One `getprop` value, empty when unavailable.
fn prop(name: &str) -> String {
    let out = adb::sh(&format!("getprop {name}"));
    if out.ok { out.stdout.trim().to_string() } else { String::new() }
}

/// Builds the report. `libraries` are the games folders found on the Thor, `errors` the UI's recent
/// error messages (oldest first). Runs adb, so call it off the UI thread.
pub fn collect(connected: bool, device_name: &str, wireless: bool, libraries: &[String], errors: &[String]) -> String {
    let mut lines = vec![
        format!("ThorBro {}", env!("CARGO_PKG_VERSION")),
        format!("OS: {}", os_line()),
        format!("adb: {}", tool_version(Some(adb::adb_path()), &["version"])),
        format!("scrcpy: {}", tool_version(crate::stream::scrcpy_path(), &["--version"])),
    ];
    let mut secrets: Vec<String> = Vec::new();
    if connected {
        lines.push(format!("Device: {device_name} ({})", if wireless { "Wi-Fi" } else { "USB" }));
        let android = prop("ro.build.version.release");
        let sdk = prop("ro.build.version.sdk");
        let build = prop("ro.build.display.id");
        lines.push(format!("Android: {android} (SDK {sdk}), build {build}"));
        for name in ["ro.serialno", "ro.boot.serialno"] {
            secrets.push(prop(name));
        }
        if let Some(addr) = crate::wifi::remembered() {
            secrets.push(addr);
        }
    } else {
        lines.push(format!("Device: not connected ({device_name})"));
    }
    if libraries.is_empty() {
        lines.push("Games folders: none found".into());
    } else {
        lines.push("Games folders:".into());
        lines.extend(libraries.iter().map(|path| format!("  {path}")));
    }
    if connected {
        match crate::emuoverview::overview() {
            Ok(rows) => lines.extend(crate::emuoverview::debug_lines(&rows)),
            Err(why) => lines.push(format!("Emulators: {why}")),
        }
    }
    if errors.is_empty() {
        lines.push("Recent errors: none".into());
    } else {
        lines.push("Recent errors:".into());
        let skip = errors.len().saturating_sub(MAX_ERRORS);
        lines.extend(errors.iter().skip(skip).map(|e| format!("  {}", e.replace('\n', " "))));
    }
    let home = dirs::home_dir().map(|h| h.to_string_lossy().into_owned());
    let user = std::env::var("USER").or_else(|_| std::env::var("USERNAME")).ok();
    sanitize(&lines.join("\n"), home.as_deref(), user.as_deref(), &secrets)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn home_user_and_serial_are_removed() {
        let text = "saved to /home/alek/ThorBro/x.log by alek, device R5CT1234ABC";
        let out = sanitize(text, Some("/home/alek"), Some("alek"), &["R5CT1234ABC".into()]);
        assert_eq!(out, "saved to ~/ThorBro/x.log by <user>, device <device>");
    }

    #[test]
    fn windows_home_in_both_slash_directions() {
        let out = sanitize("C:\\Users\\bob\\a and C:/Users/bob/b", Some("C:\\Users\\bob"), None, &[]);
        assert_eq!(out, "~\\a and ~/b");
    }

    #[test]
    fn short_secrets_and_names_are_left_alone() {
        assert_eq!(sanitize("ab to a", Some("/"), Some("ab"), &["a".into()]), "ab to a");
    }
}
