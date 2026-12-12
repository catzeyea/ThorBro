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

use crate::adb::{self, sh, sh_script, shell_quote};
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
    /// When the batch started (ms since 1970), where it began and where it went (from the batch line).
    pub time: Option<i64>,
    pub folder: Option<String>,
    pub target: Option<String>,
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
            Some("batch") => {
                log.op = log.op.take().or(field("op"));
                log.time = log.time.or(value.get("time").and_then(Value::as_i64));
                log.folder = log.folder.take().or(field("folder").map(|path| pc_path(&path)));
                log.target = log.target.take().or(field("target").map(|path| pc_path(&path)));
            }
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

/// One row of the History panel (issue #121): a batch log on the Thor, newest first.
#[derive(Serialize, Debug, PartialEq)]
pub struct HistoryItem {
    /// Path of the log on the Thor: what `undo_batch` takes.
    pub log: String,
    /// "move" or "copy" (old logs without it count as "move").
    pub op: String,
    /// Start time in ms since 1970, 0 = unknown.
    pub time: i64,
    /// How many things were moved or copied.
    pub count: usize,
    pub folder: String,
    pub target: String,
    pub undone: bool,
    /// Can still be undone (moves go back, copies go to the Trash).
    pub undoable: bool,
}

/// How many logs the History panel reads at most, and how much of each.
pub const HISTORY_MAX: usize = 10;
const HISTORY_READ_BYTES: u32 = 200_000;

/// Reads the newest batch logs on the Thor. One adb call: the output of the script holds every log
/// after a marker line `@@<file name>`.
pub fn history(limit: usize) -> Result<Vec<HistoryItem>, String> {
    let limit = limit.clamp(1, HISTORY_MAX);
    // Newest by name (names hold the time). A few more than `limit` are read, because `.2` names sort oddly.
    let script = format!(
        "cd {dir} 2>/dev/null || exit 0; for f in $(ls -1 {PREFIX}*{SUFFIX} 2>/dev/null | sort -r | head -n {n}); do echo \"@@$f\"; head -c {HISTORY_READ_BYTES} \"$f\"; echo; done",
        dir = shell_quote(LOG_DIR),
        n = limit + 3,
    );
    let out = sh_script(&script);
    if !out.ok && out.stdout.is_empty() {
        return Err(format!("Couldn't read the move history: {}", out.err_text()));
    }
    let mut items = parse_history(&out.stdout);
    items.truncate(limit);
    Ok(items)
}

/// Splits the script output of `history` into batches, newest first (by their start time).
pub fn parse_history(output: &str) -> Vec<HistoryItem> {
    let mut items: Vec<HistoryItem> = Vec::new();
    let mut sections: Vec<(String, String)> = Vec::new();
    for line in output.lines() {
        if let Some(name) = line.strip_prefix("@@") {
            sections.push((name.trim().to_string(), String::new()));
        } else if let Some((_, text)) = sections.last_mut() {
            text.push_str(line);
            text.push('\n');
        }
    }
    for (name, text) in sections {
        if !is_log_path(&format!("{LOG_DIR}/{name}")) {
            continue;
        }
        let log = parse(&text);
        let count = log.entries.iter().filter(|entry| matches!(entry.kind.as_str(), "move" | "copy")).count();
        if count == 0 && log.op.is_none() {
            continue; // empty or unreadable
        }
        items.push(HistoryItem {
            log: format!("{LOG_DIR}/{name}"),
            op: log.op.clone().unwrap_or_else(|| "move".into()),
            time: log.time.unwrap_or(0),
            count,
            folder: log.folder.clone().unwrap_or_default(),
            target: log.target.clone().unwrap_or_default(),
            undone: log.undone,
            undoable: log.is_undoable() || log.is_copy_undoable(),
        });
    }
    items.sort_by(|a, b| b.time.cmp(&a.time).then_with(|| b.log.cmp(&a.log)));
    items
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
    fn history_lists_batches_newest_first_with_their_state() {
        let out = "@@moves-2026-12-06_01-00-00.jsonl\n{\"type\":\"batch\",\"op\":\"move\",\"time\":1000,\"folder\":\"/storage/emulated/0/Download\",\"target\":\"/storage/emulated/0/ROMs/switch\"}\n{\"type\":\"move\",\"from\":\"/storage/emulated/0/Download/a.nsp\",\"to\":\"/storage/emulated/0/ROMs/switch/a.nsp\"}\n{\"type\":\"move\",\"from\":\"/storage/emulated/0/Download/b.nsp\",\"to\":\"/storage/emulated/0/ROMs/switch/b.nsp\"}\n{\"type\":\"undo\",\"time\":1500}\n\n@@moves-2026-12-07_09-00-00.jsonl\n{\"type\":\"batch\",\"op\":\"copy\",\"time\":2000,\"folder\":\"/storage/emulated/0/A\",\"target\":\"/storage/1A2B-3C4D/A\"}\n{\"type\":\"copy\",\"from\":\"/storage/emulated/0/A/x\",\"to\":\"/storage/1A2B-3C4D/A/x\"}\n\n@@evil.jsonl\n{\"type\":\"batch\"}\n@@moves-empty.jsonl\n\n";
        let items = parse_history(out);
        assert_eq!(items.len(), 2, "{items:?}");
        assert_eq!(items[0].log, "/sdcard/ThorBro/logs/moves-2026-12-07_09-00-00.jsonl");
        assert_eq!((items[0].op.as_str(), items[0].count, items[0].undoable, items[0].undone), ("copy", 1, true, false));
        assert_eq!(items[0].target, "/storage/1A2B-3C4D/A");
        assert_eq!((items[1].op.as_str(), items[1].count, items[1].undoable, items[1].undone), ("move", 2, false, true));
        assert_eq!(items[1].folder, "/sdcard/Download");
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
