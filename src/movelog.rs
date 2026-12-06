//! The undo log for moves and copies on the Thor, in the Android app's format (`MoveLog.kt`), so a
//! batch from either app can be read and undone: one JSON-lines file per batch in
//! `/sdcard/ThorBro/logs/moves-<time>.jsonl`.
//!
//! Lines: `{"type":"batch","op":"move"|"copy","time":..,"folder":..,"target":..}`, then one line per
//! step, written on the Thor right after the step happened (so an interrupted batch is fully
//! recorded): `{"type":"move"|"copy"|"mkdir"|"rmdir","from":..,"to":..,"size":..,"copied":..}`, and
//! `{"type":"undo","time":..}` once the batch was undone.
//! - move: `from` went to `to` (a whole folder at once, or across storages as copy + delete).
//! - copy: `to` is a new copy of `from`. Undoing a copy batch moves the copies to the Trash.
//! - mkdir / rmdir: written by the Android app only (it moves folders file by file).
//!
//! Paths are written in the Android app's spelling (`/storage/emulated/0/...`).
//! Used by `files.rs` (steps of `move_paths` and Thor-side copy jobs) and `commands.rs`
//! (`begin_batch`, `undo_batch`).

use crate::adb::{self, sh, shell_quote};
use crate::files;
use crate::protection::Guard;
use crate::trash::{self, android_path, pc_path};
use serde::Serialize;
use serde_json::{json, Value};

/// Folder of the logs on internal storage.
pub const LOG_DIR: &str = "/sdcard/ThorBro/logs";
const PREFIX: &str = "moves-";
const SUFFIX: &str = ".jsonl";

/// Starts a new batch log on the Thor and returns its path. `op`: "move" or "copy".
pub fn begin(op: &str, folder: &str, target: &str) -> Result<String, String> {
    let now = chrono::Local::now();
    let stamp = now.format("%Y-%m-%d_%H-%M-%S").to_string();
    let line = json!({ "type": "batch", "op": op, "time": now.timestamp_millis(), "folder": android_path(folder), "target": android_path(target) });
    // A free name: moves-<stamp>.jsonl, then moves-<stamp>.2.jsonl …
    let script = format!(
        "mkdir -p {dir} || exit 1; f={dir}/{PREFIX}{stamp}{SUFFIX}; n=2; while [ -e \"$f\" ]; do f={dir}/{PREFIX}{stamp}.$n{SUFFIX}; n=$((n+1)); done; \
         printf '%s\\n' {line} > \"$f\" && echo \"$f\"",
        dir = shell_quote(LOG_DIR),
        line = shell_quote(&line.to_string()),
    );
    let out = sh(&script);
    let path = out.stdout.lines().last().unwrap_or("").trim().to_string();
    if !out.ok || path.is_empty() { Err(format!("Couldn't start the undo log: {}", out.err_text())) } else { Ok(path) }
}

/// The step line for `from` → `to` (`kind`: "move" or "copy").
pub fn step_line(kind: &str, from: &str, to: &str, copied: bool) -> String {
    json!({ "type": kind, "from": android_path(from), "to": android_path(to), "size": 0, "copied": copied }).to_string()
}

/// Shell snippet that appends `line` to the log `log` (nothing if there is no log).
pub fn append_script(log: Option<&str>, line: &str) -> String {
    match log {
        Some(log) if is_log_path(log) => format!("printf '%s\\n' {} >> {}", shell_quote(line), shell_quote(log)),
        _ => String::new(),
    }
}

/// Appends `line` to `log` right away (one adb call).
pub fn append(log: Option<&str>, line: &str) {
    let script = append_script(log, line);
    if !script.is_empty() {
        let _ = sh(&script);
    }
}

/// Only real log files of this folder are written or undone (the UI hands the path back).
fn is_log_path(path: &str) -> bool {
    let Some(name) = path.strip_prefix(&format!("{LOG_DIR}/")) else { return false };
    name.starts_with(PREFIX) && name.ends_with(SUFFIX) && !name.contains('/') && !name.contains("..")
}

/// One step of a batch.
#[derive(Debug, PartialEq, Clone)]
pub struct Entry {
    pub kind: String,
    pub from: String,
    pub to: String,
}

/// What a log says.
#[derive(Debug, PartialEq, Default)]
pub struct Log {
    pub op: Option<String>,
    pub entries: Vec<Entry>,
    pub undone: bool,
}

impl Log {
    /// A move batch that moved something and was not undone yet.
    pub fn is_undoable(&self) -> bool {
        !self.undone && self.entries.iter().any(|entry| entry.kind == "move")
    }

    /// A copy batch that created something and was not undone: its copies can go to the Trash.
    pub fn is_copy_undoable(&self) -> bool {
        !self.undone && self.op.as_deref() == Some("copy") && self.entries.iter().any(|entry| entry.kind == "copy" || entry.kind == "mkdir")
    }

    /// What an undo of a copy batch puts into the Trash: the paths the batch created, top level only.
    pub fn created(&self) -> Vec<String> {
        let made: Vec<&Entry> = self.entries.iter().filter(|entry| entry.kind == "copy" || entry.kind == "mkdir").collect();
        let folders: Vec<&str> = made.iter().filter(|entry| entry.kind == "mkdir").map(|entry| entry.to.as_str()).collect();
        let mut out: Vec<String> = Vec::new();
        for entry in made {
            let inside_other = folders.iter().any(|folder| *folder != entry.to && entry.to.starts_with(&format!("{folder}/")));
            if !inside_other && !out.contains(&entry.to) {
                out.push(entry.to.clone());
            }
        }
        out
    }
}

/// Parses a log (lines that aren't json are skipped, like the Android app does).
pub fn parse(text: &str) -> Log {
    let mut log = Log::default();
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        let Ok(value) = serde_json::from_str::<Value>(line) else { continue };
        let field = |key: &str| value.get(key).and_then(Value::as_str).map(String::from);
        match field("type").as_deref() {
            Some("batch") => log.op = log.op.take().or(field("op")),
            Some("undo") => log.undone = true,
            Some(kind @ ("move" | "copy" | "mkdir" | "rmdir")) => {
                if let (Some(from), Some(to)) = (field("from"), field("to")) {
                    log.entries.push(Entry { kind: kind.to_string(), from: pc_path(&from), to: pc_path(&to) });
                }
            }
            _ => {}
        }
    }
    log
}

/// Result of an undo, for the UI.
#[derive(Serialize, Debug, PartialEq)]
pub struct UndoResult {
    pub restored: u32,
    pub problems: Vec<String>,
    /// Folders that changed (to refresh their listings).
    pub dirs: Vec<String>,
}

/// Undoes the batch `log_path`: moves go back, newest first, never overwriting; folders the batch
/// created are removed only if they are empty; removed source folders are created again. A copy
/// batch moves its copies to the Trash instead. Marks the log as undone.
pub fn undo(log_path: &str, guard: &Guard) -> Result<UndoResult, String> {
    if !is_log_path(log_path) {
        return Err("Not an undo log".into());
    }
    let out = sh(&format!("cat -- {}", shell_quote(log_path)));
    if !out.ok {
        return Err(format!("Couldn't read the undo log: {}", out.err_text()));
    }
    let log = parse(&out.stdout);
    if log.undone {
        return Err("This was undone already".into());
    }
    let mut result = UndoResult { restored: 0, problems: vec![], dirs: vec![] };
    let note_dir = |dirs: &mut Vec<String>, path: &str| {
        let dir = adb::posix_dirname(path).to_string();
        if !dirs.contains(&dir) {
            dirs.push(dir);
        }
    };
    if log.is_copy_undoable() {
        let created: Vec<String> = log.created().into_iter().filter(|path| files::remote_exists(path)).collect();
        for item in trash::move_in(&created, guard) {
            note_dir(&mut result.dirs, &item.path);
            match item.error {
                None => result.restored += 1,
                Some(error) => result.problems.push(error),
            }
        }
    } else if log.is_undoable() {
        for entry in log.entries.iter().rev() {
            match entry.kind.as_str() {
                "move" => {
                    let name = adb::posix_basename(&entry.to).to_string();
                    let script = format!(
                        "if [ ! -e {to} ]; then echo gone; elif [ -e {from} ]; then echo taken; else mkdir -p {parent} && mv -- {to} {from} && echo ok; fi",
                        to = shell_quote(&entry.to),
                        from = shell_quote(&entry.from),
                        parent = shell_quote(adb::posix_dirname(&entry.from)),
                    );
                    let answer = sh(&script);
                    match answer.stdout.trim() {
                        "ok" => {
                            result.restored += 1;
                            note_dir(&mut result.dirs, &entry.to);
                            note_dir(&mut result.dirs, &entry.from);
                        }
                        "gone" => result.problems.push(format!("{name}: no longer there")),
                        "taken" => result.problems.push(format!("{name}: something with that name is back in its old place")),
                        _ => result.problems.push(format!("{name}: {}", answer.err_text())),
                    }
                }
                "rmdir" => {
                    let _ = sh(&format!("mkdir -p {}", shell_quote(&entry.from)));
                }
                "mkdir" if !sh(&format!("rmdir -- {} 2>/dev/null", shell_quote(&entry.to))).ok => {
                    result.problems.push(format!("{}: folder kept (not empty)", adb::posix_basename(&entry.to)));
                }
                _ => {}
            }
        }
    } else {
        return Err("Nothing to undo in this batch".into());
    }
    append(Some(log_path), &json!({ "type": "undo", "time": chrono::Local::now().timestamp_millis() }).to_string());
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_android_format() {
        let text = r#"{"type":"batch","op":"move","time":1,"folder":"/storage/emulated/0/Download"}
{"type":"move","from":"/storage/emulated/0/Download/a.nsp","to":"/storage/emulated/0/ROMs/switch/a.nsp","size":5,"copied":false}
not json
{"type":"mkdir","from":"/storage/emulated/0/Download/D","to":"/storage/1A2B-3C4D/D","size":0,"copied":false}
"#;
        let log = parse(text);
        assert_eq!(log.op.as_deref(), Some("move"));
        assert_eq!(log.entries.len(), 2);
        assert_eq!(log.entries[0], Entry { kind: "move".into(), from: "/sdcard/Download/a.nsp".into(), to: "/sdcard/ROMs/switch/a.nsp".into() });
        assert!(log.is_undoable() && !log.is_copy_undoable());
        let undone = parse(&format!("{text}{{\"type\":\"undo\",\"time\":2}}\n"));
        assert!(undone.undone && !undone.is_undoable());
        // Old logs have no "op" and only moved.
        let old = parse(r#"{"type":"batch","time":1}
{"type":"move","from":"/a/x","to":"/b/x"}"#);
        assert_eq!(old.op, None);
        assert!(old.is_undoable());
    }

    #[test]
    fn a_copy_batch_undoes_its_top_level_copies() {
        let log = parse(r#"{"type":"batch","op":"copy"}
{"type":"mkdir","from":"/sdcard/A","to":"/sdcard/B/A"}
{"type":"copy","from":"/sdcard/A/x","to":"/sdcard/B/A/x"}
{"type":"copy","from":"/sdcard/y","to":"/sdcard/B/y"}"#);
        assert!(log.is_copy_undoable() && !log.is_undoable());
        assert_eq!(log.created(), vec!["/sdcard/B/A".to_string(), "/sdcard/B/y".to_string()]);
    }

    #[test]
    fn lines_are_written_in_the_android_spelling() {
        let line = step_line("move", "/sdcard/a it's", "/storage/1A2B-3C4D/b", false);
        assert_eq!(line, r#"{"copied":false,"from":"/storage/emulated/0/a it's","size":0,"to":"/storage/1A2B-3C4D/b","type":"move"}"#);
        let script = append_script(Some("/sdcard/ThorBro/logs/moves-2026-12-06_01-00-00.jsonl"), &line);
        assert!(script.starts_with("printf '%s\\n' '{"), "{script}");
        assert!(script.contains(r"a it'\''s"), "{script}");
        assert_eq!(append_script(Some("/sdcard/evil.jsonl"), &line), "");
        assert_eq!(append_script(None, &line), "");
    }

    #[test]
    fn only_log_files_in_the_log_folder_count() {
        assert!(is_log_path("/sdcard/ThorBro/logs/moves-2026-12-06_01-00-00.jsonl"));
        assert!(is_log_path("/sdcard/ThorBro/logs/moves-2026-12-06_01-00-00.2.jsonl"));
        assert!(!is_log_path("/sdcard/ThorBro/logs/../x/moves-a.jsonl"));
        assert!(!is_log_path("/sdcard/ThorBro/logs/trash.log"));
        assert!(!is_log_path("/sdcard/Download/moves-a.jsonl"));
    }
}
