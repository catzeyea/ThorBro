//! Screenshots and screen recordings on the Thor (issue #98): finds them in the usual folders,
//! and takes a new screenshot with `screencap`. Copying to the PC and deleting (to the Trash)
//! use the normal copy queue and Trash from the UI.
//!
//! Folders differ between Android versions and launchers, so a few usual ones are looked at.
//! Used by `commands::shots_list`, `shots_displays` and `shots_take`.

use crate::{adb, files};
use serde::Serialize;

/// Folders that usually hold screenshots and screen recordings.
const FOLDERS: &[&str] = &[
    "/sdcard/Pictures/Screenshots",
    "/sdcard/DCIM/Screenshots",
    "/sdcard/Movies/Screen recordings",
    "/sdcard/Movies",
    "/sdcard/DCIM/Screenrecords",
    "/sdcard/Pictures/Screenrecords",
];

/// Where ThorBro's own screenshots go.
const TAKE_DIR: &str = "/sdcard/Pictures/Screenshots";

/// One picture or recording.
#[derive(Serialize, Debug, PartialEq, Clone)]
pub struct Shot {
    pub path: String,
    pub name: String,
    pub size: u64,
    pub mtime: i64,
    pub video: bool,
}

/// `Some(true)` for videos, `Some(false)` for pictures, `None` for anything else.
fn kind(name: &str) -> Option<bool> {
    let lower = name.to_lowercase();
    if [".png", ".jpg", ".jpeg", ".webp"].iter().any(|e| lower.ends_with(e)) {
        Some(false)
    } else if [".mp4", ".mkv", ".webm", ".3gp"].iter().any(|e| lower.ends_with(e)) {
        Some(true)
    } else {
        None
    }
}

/// All pictures and recordings in the usual folders, newest first.
pub fn list() -> Vec<Shot> {
    let mut shots: Vec<Shot> = Vec::new();
    for folder in FOLDERS {
        let Ok(entries) = files::listdir(folder) else { continue };
        for e in entries.into_iter().filter(|e| !e.dir) {
            if let Some(video) = kind(&e.name) {
                let path = format!("{folder}/{}", e.name);
                if !shots.iter().any(|s| s.path == path) {
                    shots.push(Shot { path, name: e.name, size: e.size, mtime: e.mtime, video });
                }
            }
        }
    }
    shots.sort_by(|a, b| b.mtime.cmp(&a.mtime).then_with(|| a.name.cmp(&b.name)));
    shots
}

/// Physical display ids from `dumpsys SurfaceFlinger --display-id`, lines like
/// `Display 4630946213533206658 (HWC display 0): port=0 ...`.
pub fn parse_display_ids(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|line| line.trim().strip_prefix("Display "))
        .filter_map(|rest| rest.split_whitespace().next())
        .filter(|id| !id.is_empty() && id.chars().all(|c| c.is_ascii_digit()))
        .map(String::from)
        .collect()
}

/// The ids `screencap -d` accepts (one per screen). Empty when the Thor doesn't tell.
pub fn displays() -> Vec<String> {
    parse_display_ids(&adb::sh("dumpsys SurfaceFlinger --display-id 2>/dev/null").stdout)
}

/// Takes a screenshot of `display` (a physical id from `displays`; `None` = the default screen)
/// and returns its path on the Thor.
pub fn take(display: Option<&str>) -> Result<String, String> {
    if let Some(d) = display {
        if d.is_empty() || !d.chars().all(|c| c.is_ascii_digit()) {
            return Err("That isn't a screen id.".into());
        }
    }
    let stamp = chrono::Local::now().format("%Y-%m-%d_%H-%M-%S");
    let name = match display {
        Some(d) => format!("ThorBro_{stamp}_{}.png", &d[d.len().saturating_sub(4)..]),
        None => format!("ThorBro_{stamp}.png"),
    };
    let path = format!("{TAKE_DIR}/{name}");
    let flag = display.map(|d| format!("-d {d} ")).unwrap_or_default();
    let out = adb::sh(&format!("mkdir -p {dir} && screencap -p {flag}{path}", dir = adb::shell_quote(TAKE_DIR), path = adb::shell_quote(&path)));
    if !out.ok {
        return Err(format!("Couldn't take the screenshot: {}", out.err_text()));
    }
    // Let the gallery of the Thor know about the new file (best effort)
    let _ = adb::sh(&format!("am broadcast -a android.intent.action.MEDIA_SCANNER_SCAN_FILE -d file://{} >/dev/null 2>&1", adb::shell_quote(&path)));
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_by_extension() {
        assert_eq!(kind("a.PNG"), Some(false));
        assert_eq!(kind("rec.mp4"), Some(true));
        assert_eq!(kind("notes.txt"), None);
    }

    #[test]
    fn display_ids_are_read_from_surfaceflinger() {
        let text = "Display 4630946213533206658 (HWC display 0): port=0 pnpId=GGL displayName=\"x\"\nDisplay 4630946213533206659 (HWC display 1): port=1\nsomething else\n";
        assert_eq!(parse_display_ids(text), vec!["4630946213533206658", "4630946213533206659"]);
        assert!(parse_display_ids("nothing").is_empty());
    }

    #[test]
    fn take_refuses_a_bad_display_id() {
        assert!(take(Some("1; rm -rf /")).is_err());
    }
}
