//! Everything around adb (Android Debug Bridge): finding the device, running shell commands
//! on the Thor and moving files.
//!
//! adb is called as an external program. It is searched next to the ThorBro executable, in
//! `PATH` and in the usual Android SDK folders, so it also works on Windows without setup.
//!
//! Used by `files.rs` (file manager, copy queue), `library.rs` (finding game folders),
//! `saves/` (save sync), `stream.rs` (scrcpy gets the same adb) and `commands.rs` (device status).

use std::io::Write;
use std::path::PathBuf;
use std::process::{Child, Command, Output, Stdio};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

/// File name of the adb program on this OS. `cfg!(windows)` is evaluated at compile time,
/// similar to `#ifdef _WIN32` in C++, but it stays type-checked on every platform.
const ADB_EXE: &str = if cfg!(windows) { "adb.exe" } else { "adb" };

/// Windows flag for `CreateProcess` that prevents a console window from popping up.
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Characters that never need quoting in a POSIX shell.
const SHELL_SAFE_CHARS: &str = "/._-+=:,@";

/// Path prefix of the "shared" per-app data folders on Android.
const ANDROID_DATA_DIR: &str = "/Android/data/";

/// Every place adb might be installed, in the order we prefer them.
fn adb_candidates() -> Vec<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    // `if let Ok(x) = ...` only runs the block if the call succeeded (pattern matching on `Result`).
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join(ADB_EXE));
            candidates.push(dir.join("tools").join(ADB_EXE)); // shipped with the Windows release
            candidates.push(dir.join("platform-tools").join(ADB_EXE));
        }
    }
    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            candidates.push(dir.join(ADB_EXE));
        }
    }
    if let Some(tools) = crate::toolsetup::tools_dir() {
        candidates.push(tools.join("platform-tools").join(ADB_EXE)); // downloaded by the first-run setup
    }
    for var in ["ANDROID_HOME", "ANDROID_SDK_ROOT"] {
        if let Some(sdk) = std::env::var_os(var) {
            candidates.push(PathBuf::from(sdk).join("platform-tools").join(ADB_EXE));
        }
    }
    if let Some(local) = dirs::data_local_dir() {
        candidates.push(local.join("Android").join("Sdk").join("platform-tools").join(ADB_EXE));
    }
    if let Some(home) = dirs::home_dir() {
        candidates.push(home.join("Library/Android/sdk/platform-tools").join(ADB_EXE));
        candidates.push(home.join("Android/Sdk/platform-tools").join(ADB_EXE));
    }
    candidates
}

/// First adb candidate that exists. Falls back to the bare name `adb`, so the OS can still
/// try to find it (and report a clear "not found" error if it can't).
fn find_adb() -> PathBuf {
    adb_candidates()
        .into_iter()
        .find(|path| path.is_file())
        .unwrap_or_else(|| PathBuf::from(ADB_EXE))
}

/// The adb found so far (searched on first use; `forget_adb_path` clears it after a download).
static ADB_PATH: Mutex<Option<PathBuf>> = Mutex::new(None);

/// Path to adb. Searched on first use, then kept.
pub fn adb_path() -> PathBuf {
    let mut cached = ADB_PATH.lock().unwrap_or_else(|e| e.into_inner());
    cached.get_or_insert_with(find_adb).clone()
}

/// Looks for adb again on the next use (after ThorBro downloaded one).
pub fn forget_adb_path() {
    *ADB_PATH.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// Creates a `Command` for `program` that doesn't open a console window on Windows.
///
/// `impl AsRef<OsStr>` means "any type that can be viewed as an OS string" (`&str`, `String`,
/// `PathBuf`, ...). It works like a constrained template parameter in C++20.
pub fn cmd(program: impl AsRef<std::ffi::OsStr>) -> Command {
    // `mut` is only needed on Windows; the attribute silences the warning on other systems.
    #[allow(unused_mut)]
    let mut command = Command::new(program);
    #[cfg(windows)]
    command.creation_flags(CREATE_NO_WINDOW);
    command
}

/// A `Command` that runs adb, aimed at the chosen Thor (`ANDROID_SERIAL`, see `device_status`).
fn adb_cmd() -> Command {
    let mut command = cmd(adb_path());
    apply_serial(&mut command);
    command
}

/// A `Command` that runs adb (for callers that spawn it themselves: copy queue, logcat).
pub fn command() -> Command {
    adb_cmd()
}

/// The serial of the Thor all adb calls go to, chosen by `device_status`. `None` = let adb pick
/// (only one device attached).
static SERIAL: Mutex<Option<String>> = Mutex::new(None);

fn current_serial() -> Option<String> {
    SERIAL.lock().ok().and_then(|serial| serial.clone())
}

/// Points `command` (adb, or scrcpy which runs adb) at the chosen Thor. adb and scrcpy both
/// read `ANDROID_SERIAL`, so the Thor can be on USB and wireless debugging at the same time.
pub fn apply_serial(command: &mut Command) {
    if let Some(serial) = current_serial() {
        command.env("ANDROID_SERIAL", serial);
    }
}

/// Is this adb serial a wireless connection (`192.168.1.5:5555`, `[fe80::1]:5555` or an mDNS
/// name like `adb-R5CT…-AbCd._adb-tls-connect._tcp`)?
pub fn is_wireless(serial: &str) -> bool {
    serial.contains("._adb-tls-connect.") || serial.rsplit_once(':').is_some_and(|(_, port)| !port.is_empty() && port.chars().all(|c| c.is_ascii_digit()))
}

/// When the first device was seen in the `authorizing` state (a handshake that normally takes a
/// second), and whether adb was already restarted for it.
static AUTHORIZING: Mutex<Option<(Instant, bool)>> = Mutex::new(None);

/// After this long in `authorizing`, adb is restarted once by itself.
const AUTHORIZING_RESTART_AFTER: Duration = Duration::from_secs(20);

/// Restarts the adb server (`kill-server`, then `start-server`). This fixes a device stuck in
/// `authorizing`/`offline`, and an adb server of another version (a system adb, Android Studio)
/// that the bundled adb keeps fighting with.
pub fn restart_server() -> Out {
    let _ = run(&["kill-server"]);
    if let Ok(mut models) = MODELS.lock() {
        models.clear();
    }
    run(&["start-server"])
}

/// Which device of `adb devices` ThorBro talks to.
#[derive(Debug, PartialEq)]
enum Pick {
    /// This ready device. USB wins over wireless: with the Thor on both, it's the same Thor and
    /// USB is faster.
    Use(String),
    /// Several ready devices of the same kind: we can't tell which one is the Thor.
    Many,
    /// Nothing ready; the state of the first device, if any (`unauthorized`, `offline`, …).
    NotReady(Option<String>),
}

/// `preferred` is the serial the user chose in the picker: it wins when it is ready.
fn pick_device(devices: &[(String, String)], preferred: Option<&str>) -> Pick {
    if let Some(want) = preferred {
        if devices.iter().any(|(serial, state)| serial == want && state == "device") {
            return Pick::Use(want.to_string());
        }
    }
    let ready: Vec<&String> = devices.iter().filter(|(_, state)| state == "device").map(|(serial, _)| serial).collect();
    let (wireless, usb): (Vec<&String>, Vec<&String>) = ready.into_iter().partition(|serial| is_wireless(serial));
    match (usb.as_slice(), wireless.as_slice()) {
        ([one], _) => Pick::Use(one.to_string()),
        ([], [one]) => Pick::Use(one.to_string()),
        ([], []) => Pick::NotReady(devices.first().map(|(_, state)| state.clone())),
        _ => Pick::Many,
    }
}

/// When ThorBro last tried to reconnect to the remembered wireless address.
static LAST_RECONNECT: Mutex<Option<Instant>> = Mutex::new(None);

/// How often a lost wireless Thor is looked for again.
const RECONNECT_EVERY: Duration = Duration::from_secs(15);

/// `adb connect <address>` in the background, at most every `RECONNECT_EVERY`, so the device
/// poll never waits for an unreachable address.
fn reconnect_wireless(address: &str) {
    let mut last = match LAST_RECONNECT.lock() {
        Ok(last) => last,
        Err(_) => return,
    };
    if last.is_some_and(|time| time.elapsed() < RECONNECT_EVERY) {
        return;
    }
    *last = Some(Instant::now());
    let address = address.to_string();
    std::thread::spawn(move || {
        let _ = cmd(adb_path()).args(["connect", &address]).stdin(Stdio::null()).output();
    });
}

/// Result of an adb call: success flag plus captured output as text.
pub struct Out {
    pub ok: bool,
    pub stdout: String,
    pub stderr: String,
}

// `impl Out { ... }` adds methods to the struct, like member functions in a C++ class.
// They are kept separate from the data definition above.
impl Out {
    /// The most useful error text: stderr if there is any, otherwise stdout (some adb
    /// commands print their errors to stdout).
    pub fn err_text(&self) -> String {
        let text = if self.stderr.trim().is_empty() { &self.stdout } else { &self.stderr };
        text.trim().to_string()
    }
}

/// Converts the raw result of a finished process into an `Out`.
/// If the process couldn't even be started, that becomes a failed `Out` with an explanation.
fn to_out(result: std::io::Result<Output>) -> Out {
    match result {
        Ok(output) => Out {
            ok: output.status.success(),
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        },
        Err(e) => Out { ok: false, stdout: String::new(), stderr: format!("couldn't start adb: {e}") },
    }
}

/// Runs adb with the given arguments and waits for it to finish.
///
/// `<S: AsRef<OsStr>>` is a generic parameter (a template): it accepts `&["a", "b"]` as well as
/// a slice of `String`s.
pub fn run<S: AsRef<std::ffi::OsStr>>(args: &[S]) -> Out {
    to_out(adb_cmd().args(args).stdin(Stdio::null()).output())
}

/// Runs one command in the Thor's shell (`adb shell <command>`).
pub fn sh(command: &str) -> Out {
    run(&["shell", command])
}

/// Sends a longer shell script via stdin to `adb shell sh`.
/// This avoids the length limit of a single `adb shell` command line.
pub fn sh_script(script: &str) -> Out {
    let spawned = adb_cmd()
        .args(["shell", "sh"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn();
    let mut child = match spawned {
        Ok(child) => child,
        Err(e) => return Out { ok: false, stdout: String::new(), stderr: e.to_string() },
    };
    // The stdin handle is dropped (= closed) at the end of this block, so `sh` sees EOF.
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(script.as_bytes());
    }
    to_out(child.wait_with_output())
}

/// Starts `adb exec-out <command>` and returns the running process.
/// Its stdout is a raw byte stream (e.g. a tar archive), unlike `adb shell` which may mangle bytes.
pub fn exec_out(command: &str) -> std::io::Result<Child> {
    adb_cmd()
        .args(["exec-out", command])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
}

/// Quotes `text` for the Thor's POSIX shell (`sh`).
///
/// Harmless strings are returned unchanged so commands stay readable in logs. Everything else is
/// wrapped in single quotes; a single quote inside becomes `'\''` (close, escaped quote, reopen).
pub fn shell_quote(text: &str) -> String {
    let is_safe = !text.is_empty() && text.chars().all(|c| c.is_ascii_alphanumeric() || SHELL_SAFE_CHARS.contains(c));
    if is_safe {
        return text.to_string();
    }
    format!("'{}'", text.replace('\'', "'\\''"))
}

/// Connection state of the Thor, sent to the UI as JSON.
///
/// `#[derive(...)]` asks the compiler to generate code for this type: `Serialize` (from the
/// serde library) generates the JSON conversion, `Clone` a deep-copy method `.clone()`.
/// In C++ you would write those by hand or rely on the implicit copy constructor.
#[derive(serde::Serialize, Clone)]
pub struct Device {
    pub connected: bool,
    pub message: String,
    /// Connected over wireless debugging (Wi-Fi), not USB.
    pub wireless: bool,
    /// For the first-run setup card: `ready`, `no_adb`, `no_device`, `unauthorized`, `offline`,
    /// `no_permissions`, `many` or `other`.
    pub state: &'static str,
    /// Every adb device when there are two or more (so the UI can offer a choice, issue #99);
    /// empty with one or none.
    pub devices: Vec<DeviceEntry>,
}

/// One entry of `adb devices` for the device picker.
#[derive(serde::Serialize, Clone, Debug, PartialEq)]
pub struct DeviceEntry {
    pub serial: String,
    /// adb's state: `device`, `unauthorized`, `offline` …
    pub state: String,
    /// `ro.product.model`, empty when the device isn't ready.
    pub model: String,
    pub wireless: bool,
    /// ThorBro currently talks to this one.
    pub active: bool,
}

/// Asks adb whether a Thor is connected and returns a user-facing status text.
///
/// When connected, `message` is the device model name (`ro.product.model`). With the Thor on USB
/// and Wi-Fi at the same time, USB is used; with two different devices it reports "not connected".
/// Without any device, the remembered Wi-Fi address (settings) is tried again in the background.
pub fn device_status() -> Device {
    let output = run(&["devices"]);
    if !output.ok && output.stdout.is_empty() {
        return Device { connected: false, message: adb_missing_message().into(), wireless: false, state: "no_adb", devices: vec![] };
    }
    // Output looks like: "List of devices attached\n<serial>\t<state>\n..."
    let devices: Vec<(String, String)> = output
        .stdout
        .lines()
        .skip(1)
        .filter_map(|line| line.split_once('\t'))
        .map(|(serial, state)| (serial.trim().to_string(), state.trim().to_string()))
        .collect();
    if !devices.iter().any(|(_, state)| state == "authorizing") {
        if let Ok(mut since) = AUTHORIZING.lock() {
            *since = None;
        }
    }
    let preferred = crate::settings::load().adb_serial;
    let pick = pick_device(&devices, preferred.as_deref());
    if let Ok(mut serial) = SERIAL.lock() {
        *serial = match &pick {
            Pick::Use(chosen) => Some(chosen.clone()),
            _ => None,
        };
    }
    // The picker also shows a single device that isn't ready (a phone that still has to be allowed).
    let entries = if devices.len() >= 2 || devices.iter().any(|(_, state)| state != "device") { device_entries(&devices, &pick) } else { vec![] };
    let not_connected = |message: String, state: &'static str| Device { connected: false, message, wireless: false, state, devices: entries.clone() };
    match pick {
        Pick::Use(serial) => {
            let model = sh("getprop ro.product.model").stdout.trim().to_string();
            let wireless = is_wireless(&serial);
            let name = if model.is_empty() { "Thor".to_string() } else { model };
            Device { connected: true, message: if wireless { format!("{name} (Wi-Fi)") } else { name }, wireless, state: "ready", devices: entries.clone() }
        }
        Pick::Many => not_connected("More than one Android device found – choose one (click here)".into(), "many"),
        Pick::NotReady(state) => {
            if !devices.iter().any(|(serial, _)| is_wireless(serial)) {
                if let Some(address) = crate::settings::load().wifi_address {
                    reconnect_wireless(&address);
                }
            }
            match state.as_deref() {
                None => not_connected("No Thor found – is the cable plugged in and USB debugging on?".into(), "no_device"),
                Some("unauthorized") => not_connected("Allow USB debugging on the device: tap \"Allow\" in the prompt on its screen".into(), "unauthorized"),
                Some("authorizing") => {
                    let restarted = authorizing_tick();
                    let message = if restarted {
                        "Device was stuck while authorizing, adb was restarted. Wait a moment or click to restart adb again."
                    } else {
                        "Device is authorizing… If this stays, click here and choose \"Restart adb\"."
                    };
                    not_connected(message.into(), "authorizing")
                }
                Some("offline") => not_connected("Device is offline. Unplug the cable and plug it in again.".into(), "offline"),
                Some(state) if state.contains("permission") => not_connected("No permission to use the Thor over USB (udev rules)".into(), "no_permissions"),
                Some(other) => not_connected(format!("Thor status: {other}"), "other"),
            }
        }
    }
}

/// Called on every poll while a device is `authorizing`: restarts adb once when that lasts too
/// long. Returns true when it just did.
fn authorizing_tick() -> bool {
    let due = {
        let Ok(mut since) = AUTHORIZING.lock() else { return false };
        match *since {
            None => {
                *since = Some((Instant::now(), false));
                false
            }
            Some((start, false)) if start.elapsed() >= AUTHORIZING_RESTART_AFTER => {
                *since = Some((start, true));
                true
            }
            _ => false,
        }
    };
    if due {
        restart_server();
    }
    due
}

/// Models seen per serial, so a poll every 3 s doesn't ask each device again.
static MODELS: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());

/// The picker list: every device with its model (asked once per serial) and which one is used.
fn device_entries(devices: &[(String, String)], pick: &Pick) -> Vec<DeviceEntry> {
    let active = if let Pick::Use(serial) = pick { Some(serial.as_str()) } else { None };
    devices
        .iter()
        .map(|(serial, state)| {
            let cached = MODELS.lock().ok().and_then(|m| m.iter().find(|(s, _)| s == serial).map(|(_, model)| model.clone()));
            let model = match cached {
                Some(model) => model,
                None if state == "device" => {
                    let out = cmd(adb_path()).args(["-s", serial, "shell", "getprop", "ro.product.model"]).stdin(Stdio::null()).output();
                    let model = out.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
                    if !model.is_empty() {
                        if let Ok(mut m) = MODELS.lock() {
                            m.push((serial.clone(), model.clone()));
                        }
                    }
                    model
                }
                None => listed_model(serial),
            };
            DeviceEntry { serial: serial.clone(), state: state.clone(), model, wireless: is_wireless(serial), active: active == Some(serial.as_str()) }
        })
        .collect()
}

/// The model adb lists for a device that isn't ready (`adb devices -l` prints `model:Pixel_7`
/// even while the device is still `unauthorized`), with `_` turned back into spaces.
fn listed_model(serial: &str) -> String {
    let out = run(&["devices", "-l"]);
    out.stdout
        .lines()
        .find(|line| line.split_whitespace().next() == Some(serial))
        .and_then(|line| line.split_whitespace().find_map(|word| word.strip_prefix("model:")))
        .map(|model| model.replace('_', " "))
        .unwrap_or_default()
}

/// Is the device ThorBro talks to an AYN Thor? Other Android devices (a phone, for example) have
/// one screen only, so the "both screens" button starts just that one.
pub fn is_thor() -> bool {
    let out = sh("getprop ro.product.manufacturer; getprop ro.product.model").stdout.to_lowercase();
    out.contains("ayn") || out.contains("thor")
}

/// Hint shown when adb can't be started at all. Windows users get the bundled `tools` folder hint.
fn adb_missing_message() -> &'static str {
    if cfg!(windows) {
        "adb not found – keep the tools folder next to ThorBro.exe or install the Android Platform-Tools"
    } else {
        "adb not found – please install adb / android-tools (see README)"
    }
}

/// Storage locations on the Thor as `(display name, path)`:
/// internal storage plus every SD card / USB stick under `/storage`.
///
/// An entry of `/storage` only counts as SD card if it is not `emulated`/`self` and it is
/// either listable or an active mount point (volume IDs `XXXX-XXXX` / UUIDs are the norm). Anything else (`emulated`, `self`, leftover or inaccessible mount points)
/// is skipped silently.
pub fn storages() -> Vec<(String, String)> {
    let mut found = vec![("Internal storage".to_string(), "/sdcard".to_string())];
    // Prints the names of all entries that are readable OR listed as a mount point in /proc/mounts
    // (some Android versions refuse `ls` for the shell user on a card that is mounted fine).
    // Leftover mount points are neither, so they produce no output.
    let output = sh("for d in /storage/*; do n=${d##*/}; if ls \"$d\" >/dev/null 2>&1 || grep -q \" /storage/$n \" /proc/mounts 2>/dev/null; then echo \"$n\"; fi; done").stdout;
    for name in output.lines().map(str::trim).filter(|name| is_sd_name(name)) {
        found.push((format!("SD card ({name})"), format!("/storage/{name}")));
    }
    found
}

/// True for `/storage` entries that can be a removable volume: a volume ID, or a custom name
/// (some devices use e.g. `sdcard1`) as long as it is not Android's own `emulated` / `self`.
pub(crate) fn is_sd_name(name: &str) -> bool {
    is_volume_id(name) || (!name.is_empty() && !matches!(name, "emulated" | "self" | "sdcard0") && !name.contains(['/', ' ']))
}

/// True for names Android gives to removable volumes: FAT/exFAT serials like `1A2B-3C4D`, or
/// UUIDs like `0f1e2d3c-4b5a-6978-8796-a5b4c3d2e1f0` (ext4 / NTFS sticks).
pub(crate) fn is_volume_id(name: &str) -> bool {
    static VOLUME_ID_RE: OnceLock<regex::Regex> = OnceLock::new();
    let regex = VOLUME_ID_RE.get_or_init(|| {
        regex::Regex::new(r"^(?:[0-9A-Fa-f]{4}-[0-9A-Fa-f]{4}|[0-9A-Fa-f]{8}(?:-[0-9A-Fa-f]{4}){3}-[0-9A-Fa-f]{12})$").unwrap()
    });
    regex.is_match(name)
}

/// Package name if `path` is inside an app's private data folder (`/data/data/<pkg>` or
/// `/data/user/<n>/<pkg>`). Those folders are only reachable via `run-as <pkg>`.
pub fn private_pkg(path: &str) -> Option<String> {
    static PRIVATE_DIR_RE: OnceLock<regex::Regex> = OnceLock::new();
    let regex = PRIVATE_DIR_RE.get_or_init(|| regex::Regex::new(r"^/data/(?:data|user/\d+)/([^/]+)(?:/|$)").unwrap());
    regex.captures(path).map(|captures| captures[1].to_string())
}

/// Wraps a shell command so it works for `path`: inside a private app folder it runs via
/// `run-as <pkg> sh -c '<command>'`, everywhere else it is returned unchanged.
pub fn tcmd(path: &str, command: &str) -> String {
    match private_pkg(path) {
        Some(pkg) => format!("run-as {} sh -c {}", shell_quote(&pkg), shell_quote(command)),
        None => command.to_string(),
    }
}

/// The app package a Thor path belongs to: either `.../Android/data/<pkg>/...` or a private
/// folder (see `private_pkg`). Used to find out which emulator must be closed before a sync.
pub fn thor_pkg(path: &str) -> Option<String> {
    let with_slash = format!("{path}/");
    if let Some(index) = with_slash.find(ANDROID_DATA_DIR) {
        let rest = &with_slash[index + ANDROID_DATA_DIR.len()..];
        return rest.split('/').next().filter(|name| !name.is_empty()).map(String::from);
    }
    private_pkg(path)
}

/// Last component of a Thor (POSIX) path, ignoring trailing slashes. `"/a/b/"` -> `"b"`.
///
/// The returned `&str` points into `path` (no copy). The compiler checks that it isn't used
/// after `path` is gone; this is what Rust's *borrowing* rules guarantee.
pub fn posix_basename(path: &str) -> &str {
    path.trim_end_matches('/').rsplit('/').next().unwrap_or(path)
}

/// Parent folder of a Thor (POSIX) path. `"/a/b"` -> `"/a"`, `"/a"` -> `"/"`, `"a"` -> `"."`.
pub fn posix_dirname(path: &str) -> &str {
    let trimmed = path.trim_end_matches('/');
    match trimmed.rfind('/') {
        Some(0) => "/",
        Some(index) => &trimmed[..index],
        None => ".",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn devices(list: &[(&str, &str)]) -> Vec<(String, String)> {
        list.iter().map(|(serial, state)| (serial.to_string(), state.to_string())).collect()
    }

    #[test]
    fn usb_wins_over_wifi_and_two_devices_are_refused() {
        assert_eq!(pick_device(&devices(&[("R5CT1", "device")]), None), Pick::Use("R5CT1".into()));
        assert_eq!(pick_device(&devices(&[("192.168.1.5:5555", "device"), ("R5CT1", "device")]), None), Pick::Use("R5CT1".into()));
        assert_eq!(pick_device(&devices(&[("192.168.1.5:5555", "device")]), None), Pick::Use("192.168.1.5:5555".into()));
        assert_eq!(pick_device(&devices(&[("R5CT1", "device"), ("PHONE2", "device")]), None), Pick::Many);
        assert_eq!(pick_device(&devices(&[("192.168.1.5:5555", "device"), ("192.168.1.6:5555", "device")]), None), Pick::Many);
        assert_eq!(pick_device(&devices(&[("R5CT1", "unauthorized")]), None), Pick::NotReady(Some("unauthorized".into())));
        assert_eq!(pick_device(&devices(&[("192.168.1.5:5555", "offline"), ("R5CT1", "device")]), None), Pick::Use("R5CT1".into()));
        assert_eq!(pick_device(&[], None), Pick::NotReady(None));
        // the user's choice wins when it is ready, and is ignored when it isn't
        let two = devices(&[("R5CT1", "device"), ("PHONE2", "device")]);
        assert_eq!(pick_device(&two, Some("PHONE2")), Pick::Use("PHONE2".into()));
        assert_eq!(pick_device(&two, Some("GONE")), Pick::Many);
        assert_eq!(pick_device(&devices(&[("R5CT1", "device"), ("192.168.1.5:5555", "device")]), Some("192.168.1.5:5555")), Pick::Use("192.168.1.5:5555".into()));
        assert_eq!(pick_device(&devices(&[("PHONE2", "offline"), ("R5CT1", "device")]), Some("PHONE2")), Pick::Use("R5CT1".into()));
    }

    #[test]
    fn wireless_serials() {
        assert!(is_wireless("192.168.1.5:5555"));
        assert!(is_wireless("adb-R5CT1-AbCdEf._adb-tls-connect._tcp"));
        assert!(!is_wireless("R5CT1"));
        assert!(!is_wireless("emulator-5554"));
    }

    #[test]
    fn only_volume_ids_count_as_sd_cards() {
        assert!(is_volume_id("1A2B-3C4D"));
        assert!(is_volume_id("0f1e2d3c-4b5a-6978-8796-a5b4c3d2e1f0"));
        assert!(is_sd_name("sdcard1"));
        assert!(!is_sd_name("emulated") && !is_sd_name("self") && !is_sd_name(""));
        assert!(!is_volume_id("emulated"));
        assert!(!is_volume_id("self"));
        assert!(!is_volume_id("sdcard1"));
        assert!(!is_volume_id("1A2B-3C4"));
        assert!(!is_volume_id(""));
    }
}
