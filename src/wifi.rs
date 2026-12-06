//! Using the Thor without a cable (adb over Wi-Fi), issue #35. Two ways in:
//! - *Switch to Wi-Fi* while the Thor is on USB: `adb tcpip 5555`, then `adb connect <ip>:5555`.
//!   Works on every Android version, until the Thor restarts.
//! - *Pair with code* (Android 11+ "Wireless debugging"): `adb pair <ip:port> <code>`, then
//!   `adb connect <ip:port>` with the address shown on that screen.
//!
//! The address is remembered in settings.json; `adb::device_status` reconnects to it when no
//! Thor is attached, and uses USB when the Thor is on both. Used by `commands.rs`.

use crate::adb;
use crate::settings;
use std::time::Duration;

/// The port `adb tcpip` opens.
const TCPIP_PORT: u16 = 5555;

/// `host:port` with a sane host (IPv4, a name, or `[IPv6]`) and port, or an error text.
pub fn check_address(text: &str) -> Result<String, String> {
    let text = text.trim();
    let bad = || format!("“{text}” isn't an address like 192.168.1.5:5555");
    let (host, port) = text.rsplit_once(':').ok_or_else(bad)?;
    let port_ok = port.parse::<u16>().is_ok_and(|port| port > 0);
    let host_ok = !host.is_empty()
        && host.len() <= 253
        && (host.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
            || (host.starts_with('[') && host.ends_with(']') && host[1..host.len() - 1].chars().all(|c| c.is_ascii_hexdigit() || c == ':')));
    if port_ok && host_ok && !host.starts_with('-') {
        Ok(text.to_string())
    } else {
        Err(bad())
    }
}

/// The Thor's Wi-Fi IPv4 address from `ip -f inet addr show wlan0` (`inet 192.168.1.5/24 …`).
fn parse_wlan_ip(output: &str) -> Option<String> {
    output.lines().find_map(|line| {
        let rest = line.trim().strip_prefix("inet ")?;
        let ip = rest.split(['/', ' ']).next()?;
        (ip.split('.').count() == 4 && ip.split('.').all(|part| part.parse::<u8>().is_ok()) && !ip.starts_with("127.")).then(|| ip.to_string())
    })
}

/// Did `adb connect` work? (adb exits with 0 also when it failed.)
fn connected_ok(output: &adb::Out) -> bool {
    let text = output.stdout.to_lowercase();
    output.ok && (text.contains("connected to") && !text.contains("failed") && !text.contains("unable"))
}

fn remember(address: Option<&str>) -> Result<(), String> {
    let mut current = settings::load();
    current.wifi_address = address.map(String::from);
    settings::save(&current)
}

/// Connects to `address` and remembers it.
fn connect(address: &str) -> Result<String, String> {
    let output = adb::run(&["connect", address]);
    if !connected_ok(&output) {
        return Err(format!("Couldn't connect to {address}: {}", output.err_text()));
    }
    remember(Some(address))?;
    Ok(address.to_string())
}

/// *Switch to Wi-Fi*: the Thor must be connected (USB). Returns the address.
pub fn switch_to_wifi() -> Result<String, String> {
    let ip = parse_wlan_ip(&adb::sh("ip -f inet addr show wlan0").stdout).ok_or("The Thor has no Wi-Fi address. Is Wi-Fi on and connected?")?;
    let output = adb::run(&["tcpip", &TCPIP_PORT.to_string()]);
    if !output.ok {
        return Err(format!("adb tcpip failed: {}", output.err_text()));
    }
    // adbd restarts on the Thor; give it a moment before connecting.
    std::thread::sleep(Duration::from_secs(2));
    let address = format!("{ip}:{TCPIP_PORT}");
    connect(&address).or_else(|_| {
        std::thread::sleep(Duration::from_secs(2));
        connect(&address)
    })
}

/// *Pair with code* (Android 11+): pairs with `pair_address` and `code`, then connects to
/// `connect_address` (the address on the Wireless debugging screen, not the pairing one).
pub fn pair(pair_address: &str, code: &str, connect_address: &str) -> Result<String, String> {
    let pair_address = check_address(pair_address)?;
    let connect_address = check_address(connect_address)?;
    let code = code.trim();
    if code.len() != 6 || !code.chars().all(|c| c.is_ascii_digit()) {
        return Err("The pairing code has 6 digits.".into());
    }
    let output = adb::run(&["pair", &pair_address, code]);
    if !output.ok || !output.stdout.to_lowercase().contains("successfully paired") {
        return Err(format!("Pairing failed: {}", output.err_text()));
    }
    connect(&connect_address)
}

/// Connects to a typed address (wireless debugging already paired, or tcpip still on).
pub fn connect_to(address: &str) -> Result<String, String> {
    connect(&check_address(address)?)
}

/// Forgets the address and drops the wireless connection; USB keeps working.
pub fn forget() -> Result<(), String> {
    if let Some(address) = settings::load().wifi_address {
        adb::run(&["disconnect", &address]);
    }
    remember(None)
}

/// The remembered address, if any.
pub fn remembered() -> Option<String> {
    settings::load().wifi_address
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses() {
        assert_eq!(check_address(" 192.168.1.5:5555 ").as_deref(), Ok("192.168.1.5:5555"));
        assert!(check_address("thor.local:37000").is_ok());
        assert!(check_address("[fe80::1]:5555").is_ok());
        for bad in ["192.168.1.5", "192.168.1.5:0", "192.168.1.5:99999", ":5555", "-x:5555", "a b:5555", "1.2.3.4:55;rm"] {
            assert!(check_address(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn wlan_ip_from_ip_addr() {
        let out = "47: wlan0: <BROADCAST,MULTICAST,UP,LOWER_UP> mtu 1500\n    inet 192.168.178.42/24 brd 192.168.178.255 scope global wlan0\n";
        assert_eq!(parse_wlan_ip(out).as_deref(), Some("192.168.178.42"));
        assert_eq!(parse_wlan_ip("Device \"wlan0\" does not exist."), None);
        assert_eq!(parse_wlan_ip("    inet 127.0.0.1/8 scope host lo"), None);
    }

    #[test]
    fn connect_output() {
        let out = |stdout: &str| adb::Out { ok: true, stdout: stdout.into(), stderr: String::new() };
        assert!(connected_ok(&out("connected to 192.168.1.5:5555")));
        assert!(connected_ok(&out("already connected to 192.168.1.5:5555")));
        assert!(!connected_ok(&out("failed to connect to '192.168.1.5:5555': Connection refused")));
        assert!(!connected_ok(&out("cannot connect to 192.168.1.5:5555: No route to host (113)")));
    }
}
