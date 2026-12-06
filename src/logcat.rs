//! The Thor's system log (`adb logcat`) for the "Thor log" dialog: one running logcat process at a
//! time, its lines kept in a ring buffer the UI polls (`read`). Filters: one app (by its process
//! IDs, `--pid`) and a lowest level (`*:W` …). "Save log to PC" writes the buffer to a file.
//!
//! The Thor app's own logs (`ThorBro/logs` on internal storage) are listed and read separately.

use crate::adb::{self, sh, shell_quote};
use serde::Serialize;
use std::collections::VecDeque;
use std::io::{BufRead, BufReader};
use std::process::{Child, Stdio};
use std::sync::{Arc, Mutex};

/// Lines kept for the dialog (older ones drop out).
const MAX_LINES: usize = 5000;
/// Lines of history logcat prints when it starts (`-T`).
const HISTORY_LINES: u32 = 500;
/// Levels in logcat's order, lowest first.
const LEVELS: &[&str] = &["V", "D", "I", "W", "E", "F"];
/// The Thor app's log folder (shared with `movelog.rs`).
const APP_LOG_DIR: &str = crate::movelog::LOG_DIR;

/// The running logcat and what it has printed so far.
#[derive(Default)]
pub struct Log {
    child: Option<Child>,
    buffer: Arc<Mutex<Buffer>>,
}

#[derive(Default)]
struct Buffer {
    lines: VecDeque<String>,
    /// Number of the first line in `lines` (counts up forever, so the UI can ask "after N").
    first: u64,
    /// The process ended (Thor unplugged, filtered app gone).
    ended: bool,
}

impl Drop for Log {
    /// Closing ThorBro ends its logcat too.
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl Buffer {
    fn push(&mut self, line: String) {
        self.lines.push_back(line);
        if self.lines.len() > MAX_LINES {
            self.lines.pop_front();
            self.first += 1;
        }
    }
}

pub type SharedLog = Arc<Mutex<Log>>;

/// New lines for the UI: those after `since`, the number to ask with next time, and whether
/// logcat still runs.
#[derive(Serialize, Debug, PartialEq)]
pub struct Chunk {
    pub lines: Vec<String>,
    pub next: u64,
    pub running: bool,
    /// Lines were dropped between `since` and the first line here (the UI was too slow).
    pub skipped: bool,
}

/// The logcat arguments for a lowest `level` (one of `LEVELS`) and the process IDs of one app.
fn logcat_args(level: &str, pids: &[u32]) -> Result<Vec<String>, String> {
    if !LEVELS.contains(&level) {
        return Err(format!("Unknown log level {level}"));
    }
    let mut args = vec!["logcat".to_string(), "-v".into(), "threadtime".into(), "-T".into(), HISTORY_LINES.to_string()];
    for pid in pids {
        args.push(format!("--pid={pid}"));
    }
    // Quoted: `adb shell` hands the line to the Thor's shell, which would expand a bare `*`.
    args.push(format!("'*:{level}'"));
    Ok(args)
}

/// Process IDs of the app `package` on the Thor (`pidof`), empty if it doesn't run.
fn pids_of(package: &str) -> Vec<u32> {
    sh(&format!("pidof {}", shell_quote(package))).stdout.split_whitespace().filter_map(|pid| pid.parse().ok()).collect()
}

/// Is `package` a plausible Android package name (checked before it goes into a shell command)?
fn is_package(package: &str) -> bool {
    let parts: Vec<&str> = package.split('.').collect();
    parts.len() >= 2 && parts.iter().all(|part| !part.is_empty() && part.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
}

/// (Re)starts logcat with a lowest `level` and, if `package` is set, only that app's lines.
/// The buffer starts empty. Fails if the app doesn't run (it has no process to follow).
pub fn start(log: &SharedLog, level: &str, package: Option<&str>) -> Result<(), String> {
    stop(log);
    let pids = match package.filter(|package| !package.is_empty()) {
        Some(package) if !is_package(package) => return Err(format!("“{package}” is not an app name")),
        Some(package) => {
            let pids = pids_of(package);
            if pids.is_empty() {
                return Err(format!("{package} isn't running on the Thor: start it, then press Start again"));
            }
            pids
        }
        None => vec![],
    };
    let mut command = adb::cmd(adb::adb_path());
    command.arg("shell").args(logcat_args(level, &pids)?).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    let mut child = command.spawn().map_err(|e| format!("Couldn't start adb logcat: {e}"))?;
    let stdout = child.stdout.take().ok_or("adb logcat has no output")?;
    let buffer = Arc::new(Mutex::new(Buffer::default()));
    let reader_buffer = buffer.clone();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines() {
            let Ok(line) = line else { break };
            reader_buffer.lock().unwrap().push(line);
        }
        reader_buffer.lock().unwrap().ended = true;
    });
    let mut log = log.lock().unwrap();
    log.child = Some(child);
    log.buffer = buffer;
    Ok(())
}

/// Stops logcat. The lines stay for "Save log to PC".
pub fn stop(log: &SharedLog) {
    let mut log = log.lock().unwrap();
    if let Some(mut child) = log.child.take() {
        let _ = child.kill();
        let _ = child.wait();
    }
}

/// The lines after line number `since` (0 = from the start).
pub fn read(log: &SharedLog, since: u64) -> Chunk {
    let log = log.lock().unwrap();
    let buffer = log.buffer.lock().unwrap();
    chunk(&buffer, since, log.child.is_some() && !buffer.ended)
}

fn chunk(buffer: &Buffer, since: u64, running: bool) -> Chunk {
    let skip = since.saturating_sub(buffer.first) as usize;
    let lines: Vec<String> = buffer.lines.iter().skip(skip).cloned().collect();
    Chunk { lines, next: buffer.first + buffer.lines.len() as u64, running, skipped: since < buffer.first && since > 0 }
}

/// Writes all buffered lines to `path` on the PC.
pub fn save(log: &SharedLog, path: &str) -> Result<usize, String> {
    let log = log.lock().unwrap();
    let buffer = log.buffer.lock().unwrap();
    let mut text: String = buffer.lines.iter().map(|line| format!("{line}\n")).collect();
    if text.is_empty() {
        text = "(no lines)\n".into();
    }
    std::fs::write(path, text).map_err(|e| format!("Couldn't write {path}: {e}"))?;
    Ok(buffer.lines.len())
}

/// The Thor app's own log files (`ThorBro/logs`), newest first, as `(name, size)`.
pub fn app_logs() -> Vec<(String, u64)> {
    let mut files: Vec<(String, u64, i64)> = crate::files::listdir(APP_LOG_DIR)
        .unwrap_or_default()
        .into_iter()
        .filter(|entry| !entry.dir)
        .map(|entry| (entry.name, entry.size, entry.mtime))
        .collect();
    files.sort_by_key(|file| std::cmp::Reverse(file.2));
    files.into_iter().map(|(name, size, _)| (name, size)).collect()
}

/// The text of one of the Thor app's log files (at most the last 2 MB).
pub fn app_log(name: &str) -> Result<String, String> {
    if name.is_empty() || name.contains('/') || name == ".." {
        return Err("Not a log file".into());
    }
    let out = sh(&format!("tail -c 2000000 {}", shell_quote(&format!("{APP_LOG_DIR}/{name}"))));
    if !out.ok {
        return Err(out.err_text());
    }
    Ok(out.stdout)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logcat_arguments() {
        assert_eq!(logcat_args("W", &[]).unwrap().join(" "), "logcat -v threadtime -T 500 '*:W'");
        assert_eq!(logcat_args("V", &[12, 34]).unwrap().join(" "), "logcat -v threadtime -T 500 --pid=12 --pid=34 '*:V'");
        assert!(logcat_args("X; rm -rf /", &[]).is_err());
    }

    #[test]
    fn package_names_are_checked() {
        assert!(is_package("org.dolphinemu.dolphinemu") && is_package("dev.eden.eden_emulator"));
        assert!(!is_package("dolphin") && !is_package("a.b;reboot") && !is_package("a..b") && !is_package("a.b c"));
    }

    #[test]
    fn ring_buffer_and_chunks() {
        let mut buffer = Buffer::default();
        for i in 0..MAX_LINES + 3 {
            buffer.push(format!("line {i}"));
        }
        assert_eq!(buffer.first, 3);
        let all = chunk(&buffer, 0, true);
        assert_eq!((all.lines.len(), all.next, all.skipped), (MAX_LINES, MAX_LINES as u64 + 3, false));
        let tail = chunk(&buffer, all.next - 2, true);
        assert_eq!(tail.lines, [format!("line {}", MAX_LINES + 1), format!("line {}", MAX_LINES + 2)]);
        let late = chunk(&buffer, 1, false);
        assert!(late.skipped && !late.running && late.lines.len() == MAX_LINES);
        assert!(chunk(&buffer, all.next, true).lines.is_empty());
    }
}
