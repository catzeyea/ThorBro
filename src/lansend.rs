//! Send files to the Thor over Wi-Fi without adb (issue #75). Talks to the receive server of the
//! ThorBro Android app (ThorBroAndroid `docs/RECEIVE-PROTOCOL.md`, API 1 and 2).
//!
//! - Discovery: mDNS service `_thorbro._tcp` (TXT `api`), or an `address:port` typed by hand.
//! - Pairing: the 6 digit code the Thor shows; every request except `GET /ping` sends it in
//!   `X-ThorBro-Code`. The server is plain HTTP and local network only.
//! - Upload: `PUT /upload?name=&dir=` with a raw body and `Content-Length`. The Thor never
//!   overwrites (a taken name becomes `name (2).ext`) and writes `*.thorbro-part` until complete.
//!
//! The HTTP side is a tiny hand written HTTP/1.1 client over `TcpStream`, because the upload
//! needs a fixed `Content-Length`, progress and a clean cancel. Used by the `lansend_*` commands.

use serde::Serialize;
use std::fs::File;
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// Set by `cancel()`; read between chunks of an upload.
static CANCEL: AtomicBool = AtomicBool::new(false);

const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const IO_TIMEOUT: Duration = Duration::from_secs(30);
const CHUNK: usize = 256 * 1024;

/// Stops the running send after the current chunk.
pub fn cancel() {
    CANCEL.store(true, Ordering::SeqCst);
}

/// A ThorBro Thor found on the network.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Found {
    pub name: String,
    /// `ip:port`
    pub addr: String,
    pub api: u32,
}

/// Looks for `_thorbro._tcp` services for `wait` and returns what answered.
pub fn discover(wait: Duration) -> Result<Vec<Found>, String> {
    use mdns_sd::{ServiceDaemon, ServiceEvent};
    let daemon = ServiceDaemon::new().map_err(|e| format!("Couldn't start the network search: {e}"))?;
    let rx = daemon.browse("_thorbro._tcp.local.").map_err(|e| format!("Couldn't search the network: {e}"))?;
    let mut found: Vec<Found> = Vec::new();
    let end = Instant::now() + wait;
    while let Some(left) = end.checked_duration_since(Instant::now()) {
        match rx.recv_timeout(left) {
            Ok(ServiceEvent::ServiceResolved(info)) => {
                // IPv4 first: the server also answers on IPv6, but typed-in addresses are IPv4
                let mut addrs: Vec<_> = info.get_addresses().iter().copied().collect();
                addrs.sort_by_key(|a| a.is_ipv6());
                let Some(ip) = addrs.first() else { continue };
                let addr = match ip {
                    std::net::IpAddr::V4(v4) => format!("{v4}:{}", info.get_port()),
                    std::net::IpAddr::V6(v6) => format!("[{v6}]:{}", info.get_port()),
                };
                let api = info.get_property_val_str("api").and_then(|v| v.parse().ok()).unwrap_or(1);
                let name = info.get_fullname().split("._thorbro").next().unwrap_or("ThorBro").to_string();
                if !found.iter().any(|f| f.addr == addr) {
                    found.push(Found { name, addr, api });
                }
            }
            Ok(_) => {}
            Err(_) => break,
        }
    }
    let _ = daemon.shutdown();
    Ok(found)
}

/// What `check` learned about the Thor.
#[derive(Serialize, Debug, PartialEq)]
pub struct Checked {
    pub api: u32,
    pub version: String,
    pub free_bytes: Option<u64>,
    /// The server can also list and take save backups (API 2, not used by the UI yet).
    pub backups: bool,
}

/// Normalizes what the user typed: trims, drops `http://` and a trailing `/`.
pub fn clean_addr(input: &str) -> Result<String, String> {
    let a = input.trim().trim_start_matches("http://").trim_end_matches('/').to_string();
    if a.is_empty() || !a.contains(':') || a.contains('/') || a.contains(' ') {
        return Err("Type the address like 192.168.1.20:41234, as shown on the Thor.".into());
    }
    Ok(a)
}

/// Checks that `addr` is a ThorBro Thor and that the code is right.
pub fn check(addr: &str, code: &str) -> Result<Checked, String> {
    let addr = clean_addr(addr)?;
    let ping = request("GET", &addr, "/ping", None, None, None)?;
    if ping.status != 200 {
        return Err(format!("That isn't a ThorBro Thor (answer {}).", ping.status));
    }
    let ping: serde_json::Value = serde_json::from_slice(&ping.body).map_err(|_| "That isn't a ThorBro Thor.".to_string())?;
    if ping["app"] != "ThorBro" {
        return Err("That isn't a ThorBro Thor.".into());
    }
    let info = request("GET", &addr, "/info", Some(code), None, None)?;
    explain_status(info.status)?;
    let info: serde_json::Value = serde_json::from_slice(&info.body).unwrap_or_default();
    Ok(Checked {
        api: ping["api"].as_u64().unwrap_or(1) as u32,
        version: ping["version"].as_str().unwrap_or("").to_string(),
        free_bytes: info["freeBytes"].as_u64(),
        backups: ping["features"].as_array().is_some_and(|f| f.iter().any(|x| x == "backups")),
    })
}

/// Turns an error status of the Thor into a sentence for the user.
fn explain_status(status: u16) -> Result<(), String> {
    match status {
        200..=299 => Ok(()),
        401 => Err("Wrong code. Look at the 6 digit code on the Thor.".into()),
        403 => Err("The Thor only accepts devices on the same Wi-Fi network.".into()),
        429 => Err("Too many wrong codes. Press Stop and Start receiving on the Thor for a new code.".into()),
        507 => Err("The Thor doesn't have enough free space.".into()),
        s => Err(format!("The Thor answered {s}.")),
    }
}

/// One file to send: where it is on the PC, its name and the folder below the Thor's destination.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub path: PathBuf,
    pub name: String,
    pub dir: String,
    pub bytes: u64,
}

/// Turns the picked files and folders into single files. A folder keeps its name and structure
/// below `dir`. Empty names and unreadable entries are skipped.
pub fn plan(paths: &[String], dir: &str) -> Vec<Item> {
    let dir = dir.trim().trim_matches('/').to_string();
    let join = |a: &str, b: &str| if a.is_empty() { b.to_string() } else if b.is_empty() { a.to_string() } else { format!("{a}/{b}") };
    let mut out = Vec::new();
    for p in paths {
        let path = Path::new(p);
        if path.is_dir() {
            let root_name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            for e in walkdir::WalkDir::new(path).sort_by_file_name().into_iter().filter_map(Result::ok) {
                if !e.file_type().is_file() {
                    continue;
                }
                let rel = e.path().strip_prefix(path).unwrap_or(e.path());
                let parent = rel.parent().map(|r| r.to_string_lossy().replace('\\', "/")).unwrap_or_default();
                out.push(Item {
                    path: e.path().to_path_buf(),
                    name: e.file_name().to_string_lossy().to_string(),
                    dir: join(&dir, &join(&root_name, &parent)),
                    bytes: e.metadata().map(|m| m.len()).unwrap_or(0),
                });
            }
        } else if let Ok(meta) = path.metadata() {
            if let Some(name) = path.file_name() {
                out.push(Item { path: path.to_path_buf(), name: name.to_string_lossy().to_string(), dir: dir.clone(), bytes: meta.len() });
            }
        }
    }
    out
}

/// Progress of a send, passed to the callback after every chunk.
#[derive(Serialize, Clone, Debug, Default)]
pub struct Progress {
    /// 1-based number of the file being sent and how many there are.
    pub index: usize,
    pub count: usize,
    pub name: String,
    pub done_bytes: u64,
    pub total_bytes: u64,
}

/// What `send` did.
#[derive(Serialize, Debug, Default, PartialEq)]
pub struct Sent {
    pub files: usize,
    pub bytes: u64,
    /// Files the Thor stored under another name because the name was taken: `(sent, stored)`.
    pub renamed: Vec<(String, String)>,
    pub cancelled: bool,
}

/// Sends all items; stops at the first error (what was sent before stays on the Thor).
pub fn send(addr: &str, code: &str, items: &[Item], mut on_progress: impl FnMut(&Progress)) -> Result<Sent, String> {
    let addr = clean_addr(addr)?;
    CANCEL.store(false, Ordering::SeqCst);
    let total_bytes: u64 = items.iter().map(|i| i.bytes).sum();
    let mut sent = Sent::default();
    let mut done_before = 0u64;
    for (i, item) in items.iter().enumerate() {
        let mut query = format!("name={}", url_encode(&item.name));
        if !item.dir.is_empty() {
            query.push_str(&format!("&dir={}", url_encode(&item.dir)));
        }
        let mut file = File::open(&item.path).map_err(|e| format!("Couldn't read {}: {e}", item.name))?;
        let mut progress = Progress { index: i + 1, count: items.len(), name: item.name.clone(), done_bytes: done_before, total_bytes };
        on_progress(&progress);
        let res = request(
            "PUT",
            &addr,
            &format!("/upload?{query}"),
            Some(code),
            Some((&mut file, item.bytes)),
            Some(&mut |n| {
                progress.done_bytes = done_before + n;
                on_progress(&progress);
            }),
        );
        let res = match res {
            Err(e) if e == CANCELLED => {
                sent.cancelled = true;
                return Ok(sent);
            }
            other => other?,
        };
        explain_status(res.status)?;
        let body: serde_json::Value = serde_json::from_slice(&res.body).unwrap_or_default();
        if let Some(saved) = body["saved"].as_str() {
            if saved != item.name {
                sent.renamed.push((item.name.clone(), saved.to_string()));
            }
        }
        sent.files += 1;
        sent.bytes += item.bytes;
        done_before += item.bytes;
    }
    Ok(sent)
}

/// A save backup on the Thor (API 2, `GET /backups`).
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct RemoteBackup {
    pub id: String,
    pub name: String,
    /// Unix seconds of the backup.
    pub time: u64,
}

/// Reads the answer of `GET /backups`: a list, or an object with a `backups` list. `time` may be
/// in seconds or milliseconds.
fn parse_backups(body: &[u8]) -> Vec<RemoteBackup> {
    let value: serde_json::Value = serde_json::from_slice(body).unwrap_or_default();
    let list = value.as_array().or_else(|| value["backups"].as_array()).cloned().unwrap_or_default();
    let text = |v: &serde_json::Value| v.as_str().map(String::from).or_else(|| v.as_u64().map(|n| n.to_string()));
    list.iter()
        .filter_map(|b| {
            let id = text(&b["id"])?;
            let name = text(&b["name"]).or_else(|| text(&b["title"])).unwrap_or_else(|| id.clone());
            let time = b["time"].as_u64().unwrap_or(0);
            Some(RemoteBackup { id, name, time: if time > 100_000_000_000 { time / 1000 } else { time } })
        })
        .collect()
}

/// Lists the save backups on the Thor.
pub fn list_backups(addr: &str, code: &str) -> Result<Vec<RemoteBackup>, String> {
    let addr = clean_addr(addr)?;
    let res = request("GET", &addr, "/backups", Some(code), None, None)?;
    explain_status(res.status)?;
    Ok(parse_backups(&res.body))
}

/// Downloads the backup `id` as a zip into `dest`.
pub fn download_backup(addr: &str, code: &str, id: &str, dest: &Path) -> Result<(), String> {
    let addr = clean_addr(addr)?;
    let res = request("GET", &addr, &format!("/backups/zip?id={}", url_encode(id)), Some(code), None, None)?;
    explain_status(res.status)?;
    std::fs::write(dest, &res.body).map_err(|e| format!("Couldn't write the download: {e}"))
}

/// Sends the zip at `zip` to the Thor as backup `id`. The Thor only adds a backup.
pub fn upload_backup(addr: &str, code: &str, id: &str, zip: &Path) -> Result<(), String> {
    let addr = clean_addr(addr)?;
    CANCEL.store(false, Ordering::SeqCst);
    let mut file = File::open(zip).map_err(|e| format!("Couldn't read the backup: {e}"))?;
    let len = file.metadata().map_err(|e| e.to_string())?.len();
    let res = request("PUT", &addr, &format!("/backups/zip?id={}", url_encode(id)), Some(code), Some((&mut file, len)), None)?;
    explain_status(res.status)
}

const CANCELLED: &str = "cancelled";

/// A reader and its exact length, for `request`.
type Body<'a> = (&'a mut dyn Read, u64);
type ProgressFn<'a> = &'a mut dyn FnMut(u64);

struct Response {
    status: u16,
    body: Vec<u8>,
}

/// One HTTP/1.1 request with `Connection: close`. `body` is a reader and its exact length.
fn request(
    method: &str,
    addr: &str,
    path: &str,
    code: Option<&str>,
    body: Option<Body>,
    mut progress: Option<ProgressFn>,
) -> Result<Response, String> {
    let sock = addr
        .to_socket_addrs()
        .map_err(|_| "That address doesn't look right.".to_string())?
        .next()
        .ok_or("That address doesn't look right.")?;
    let mut stream = TcpStream::connect_timeout(&sock, CONNECT_TIMEOUT)
        .map_err(|_| "Couldn't reach the Thor. Is “Start receiving” on, and are both on the same Wi-Fi?".to_string())?;
    let _ = stream.set_read_timeout(Some(IO_TIMEOUT));
    let _ = stream.set_write_timeout(Some(IO_TIMEOUT));
    let _ = stream.set_nodelay(true);
    let mut head = format!("{method} {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\nAccept: application/json\r\n");
    if let Some(code) = code {
        head.push_str(&format!("X-ThorBro-Code: {}\r\n", code.trim()));
    }
    if let Some((_, len)) = &body {
        head.push_str(&format!("Content-Length: {len}\r\nContent-Type: application/octet-stream\r\n"));
    }
    head.push_str("\r\n");
    stream.write_all(head.as_bytes()).map_err(io_err)?;
    if let Some((reader, len)) = body {
        let mut buf = vec![0u8; CHUNK];
        let mut left = len;
        let mut sent = 0u64;
        while left > 0 {
            if CANCEL.load(Ordering::SeqCst) {
                // closing the socket mid-body: the Thor deletes its .thorbro-part file
                return Err(CANCELLED.into());
            }
            let want = (left as usize).min(buf.len());
            let n = reader.read(&mut buf[..want]).map_err(|e| format!("Couldn't read the file: {e}"))?;
            if n == 0 {
                return Err("The file got shorter while sending.".into());
            }
            stream.write_all(&buf[..n]).map_err(io_err)?;
            left -= n as u64;
            sent += n as u64;
            if let Some(p) = progress.as_mut() {
                p(sent);
            }
        }
    }
    let mut raw = Vec::new();
    stream.read_to_end(&mut raw).map_err(io_err)?;
    parse_response(&raw)
}

fn io_err(e: std::io::Error) -> String {
    format!("The connection to the Thor broke: {e}")
}

fn parse_response(raw: &[u8]) -> Result<Response, String> {
    let split = raw.windows(4).position(|w| w == b"\r\n\r\n").ok_or("The Thor sent no answer.")?;
    let head = String::from_utf8_lossy(&raw[..split]);
    let status = head
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|s| s.parse().ok())
        .ok_or("The Thor sent an answer ThorBro doesn't understand.")?;
    Ok(Response { status, body: raw[split + 4..].to_vec() })
}

/// Percent-encodes everything except unreserved characters (so `/` in `dir` becomes `%2F`,
/// which the server decodes).
fn url_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::BufRead;
    use std::net::TcpListener;

    type Uploads = Vec<(String, Vec<u8>)>;

    /// A fake Thor: answers `ping`/`info`/`upload` like the Android server and records uploads.
    fn fake_thor(code: &'static str) -> (String, std::thread::JoinHandle<Uploads>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap().to_string();
        let h = std::thread::spawn(move || {
            let mut uploads = Vec::new();
            listener.set_nonblocking(false).unwrap();
            for _ in 0..5 {
                let Ok((mut s, _)) = listener.accept() else { break };
                let mut r = std::io::BufReader::new(s.try_clone().unwrap());
                let mut line = String::new();
                r.read_line(&mut line).unwrap();
                let target = line.split_whitespace().nth(1).unwrap_or("").to_string();
                let (mut len, mut got) = (0usize, String::new());
                loop {
                    let mut h = String::new();
                    r.read_line(&mut h).unwrap();
                    if h.trim().is_empty() {
                        break;
                    }
                    let lower = h.to_lowercase();
                    if let Some(v) = lower.strip_prefix("content-length:") {
                        len = v.trim().parse().unwrap();
                    }
                    if let Some(v) = lower.strip_prefix("x-thorbro-code:") {
                        got = v.trim().to_string();
                    }
                }
                let mut body = vec![0u8; len];
                r.read_exact(&mut body).unwrap();
                let (status, json) = if target == "/ping" {
                    (200, r#"{"app":"ThorBro","api":2,"version":"0.2.0","features":["upload","backups"]}"#.to_string())
                } else if got != code {
                    (401, r#"{"error":"bad code"}"#.to_string())
                } else if target == "/info" {
                    (200, r#"{"api":2,"freeBytes":5000}"#.to_string())
                } else if target.starts_with("/upload?") {
                    uploads.push((target.clone(), body));
                    (201, r#"{"saved":"a (2).bin","bytes":3}"#.to_string())
                } else {
                    (404, "{}".to_string())
                };
                let reason = if status == 200 { "OK" } else { "X" };
                write!(s, "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{json}", json.len()).unwrap();
            }
            uploads
        });
        (addr, h)
    }

    #[test]
    fn clean_addr_accepts_typed_forms() {
        assert_eq!(clean_addr(" http://192.168.1.2:4000/ ").unwrap(), "192.168.1.2:4000");
        assert!(clean_addr("192.168.1.2").is_err());
        assert!(clean_addr("").is_err());
    }

    #[test]
    fn backups_list_accepts_both_shapes_and_time_units() {
        let a = parse_backups(br#"{"backups":[{"id":"abc","name":"Zelda","time":1700000000000}]}"#);
        assert_eq!(a, vec![RemoteBackup { id: "abc".into(), name: "Zelda".into(), time: 1_700_000_000 }]);
        let b = parse_backups(br#"[{"id":7,"time":5}]"#);
        assert_eq!((b[0].id.as_str(), b[0].name.as_str(), b[0].time), ("7", "7", 5));
    }

    #[test]
    fn url_encoding_keeps_unreserved_and_escapes_the_rest() {
        assert_eq!(url_encode("a b/é.zip"), "a%20b%2F%C3%A9.zip");
    }

    #[test]
    fn check_and_send_against_a_fake_thor() {
        let (addr, h) = fake_thor("123456");
        let c = check(&addr, "123456").unwrap();
        assert_eq!((c.api, c.free_bytes, c.backups), (2, Some(5000), true));
        assert!(check(&addr, "000000").unwrap_err().contains("Wrong code"));

        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("a.bin");
        std::fs::write(&f, [1u8, 2, 3]).unwrap();
        let items = plan(&[f.to_string_lossy().to_string()], "switch/update");
        assert_eq!(items.len(), 1);
        let mut last = Progress::default();
        let sent = send(&addr, "123456", &items, |p| last = p.clone()).unwrap();
        assert_eq!(sent.files, 1);
        assert_eq!(sent.renamed, vec![("a.bin".to_string(), "a (2).bin".to_string())]);
        assert_eq!((last.done_bytes, last.total_bytes), (3, 3));
        let uploads = h.join().unwrap();
        assert_eq!(uploads.len(), 1);
        assert_eq!(uploads[0].0, "/upload?name=a.bin&dir=switch%2Fupdate");
        assert_eq!(uploads[0].1, vec![1, 2, 3]);
    }

    #[test]
    fn plan_keeps_folder_structure() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("Game");
        std::fs::create_dir_all(root.join("sub")).unwrap();
        std::fs::write(root.join("a.nsp"), b"x").unwrap();
        std::fs::write(root.join("sub/b.nsp"), b"yy").unwrap();
        let items = plan(&[root.to_string_lossy().to_string()], "switch");
        let got: Vec<_> = items.iter().map(|i| (i.dir.as_str(), i.name.as_str())).collect();
        assert_eq!(got, vec![("switch/Game", "a.nsp"), ("switch/Game/sub", "b.nsp")]);
    }

    #[test]
    fn unreachable_address_gives_a_clear_message() {
        let e = check("127.0.0.1:1", "123456").unwrap_err();
        assert!(e.contains("Couldn't reach the Thor"), "{e}");
    }
}
