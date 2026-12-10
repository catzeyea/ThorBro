//! "Is this console ready?": checks that each installed emulator has the files it cannot run
//! without (Switch keys and firmware, PS2 BIOS, Vita firmware, Wii U keys) and, where useful, the
//! optional ones (DS BIOS).
//!
//! Only looks: file present, big enough to be plausible. ThorBro never downloads, creates or
//! copies keys, firmware or BIOS files (issue #74); a missing item only gets a hint where the
//! file goes. One adb call does all probes (`script`), `evaluate` judges the answers and is
//! unit-tested without a device.
//!
//! The locations are the ones the emulators use, but only some are confirmed on the Thor; `checked`
//! says which, and the UI words the hint accordingly. Used by `commands::bios_check`.

use serde::Serialize;

/// How one requirement is probed on the Thor.
#[derive(Clone, Copy)]
enum Probe {
    /// A file at `{appdata}/<path>`; its size is compared with `min`.
    File(&'static str, u64),
    /// A folder at `{appdata}/<path>`; its entries are counted and compared with `min`.
    Dir(&'static str, u64),
    /// The first file with this name (any case) within a few levels of `/sdcard`; its size is compared with `min`.
    Find(&'static str, u64),
}

/// One thing an emulator needs.
struct Req {
    label: &'static str,
    probe: Probe,
    /// The emulator can't run games without it (otherwise: nice to have).
    required: bool,
    /// Where to put it, in words.
    hint: &'static str,
}

/// One emulator and what it needs.
struct Rule {
    console: &'static str,
    emulator: &'static str,
    package: &'static str,
    /// Locations confirmed on a real Thor?
    checked: bool,
    reqs: &'static [Req],
}

const SWITCH_KEYS: Req = Req {
    label: "prod.keys",
    probe: Probe::File("files/keys/prod.keys", 1024),
    required: true,
    hint: "Copy prod.keys into the emulator's keys folder (Android/data/<emulator>/files/keys), or use the emulator's own \"Install keys\".",
};
const SWITCH_FIRMWARE: Req = Req {
    label: "Firmware",
    probe: Probe::Dir("files/nand/system/Contents/registered", 100),
    required: true,
    hint: "Install the firmware with the emulator's own \"Install firmware\" (from the firmware zip). Games need it; many fail without it.",
};

/// Everything ThorBro knows to check. Same order as shown.
const RULES: &[Rule] = &[
    Rule { console: "switch", emulator: "Eden", package: "dev.eden.eden_emulator", checked: false, reqs: &[SWITCH_KEYS, SWITCH_FIRMWARE] },
    Rule { console: "switch", emulator: "Eden Duo", package: "dev.igawa6.edenduo", checked: false, reqs: &[SWITCH_KEYS, SWITCH_FIRMWARE] },
    Rule { console: "switch", emulator: "Citron", package: "org.citron.citron_emu", checked: false, reqs: &[SWITCH_KEYS, SWITCH_FIRMWARE] },
    Rule { console: "switch", emulator: "Sudachi", package: "org.sudachi.sudachi_emu", checked: false, reqs: &[SWITCH_KEYS, SWITCH_FIRMWARE] },
    Rule { console: "switch", emulator: "yuzu", package: "org.yuzu.yuzu_emu", checked: false, reqs: &[SWITCH_KEYS, SWITCH_FIRMWARE] },
    Rule {
        console: "ps2",
        emulator: "AetherSX2 / NetherSX2",
        package: "xyz.aethersx2.android",
        checked: false,
        reqs: &[Req {
            label: "PS2 BIOS",
            probe: Probe::Dir("files/bios", 1),
            required: true,
            hint: "Put a BIOS dump of your own console (.bin) into Android/data/xyz.aethersx2.android/files/bios, then pick it in the emulator's BIOS settings.",
        }],
    },
    Rule {
        console: "nds",
        emulator: "melonDS",
        package: "me.magnum.melonds",
        checked: false,
        reqs: &[
            Req { label: "bios7.bin", probe: Probe::Find("bios7.bin", 16384), required: false, hint: "Optional: without it melonDS uses a built-in replacement, some games run worse. Put your dump in the BIOS folder you chose in melonDS." },
            Req { label: "bios9.bin", probe: Probe::Find("bios9.bin", 4096), required: false, hint: "Optional, see bios7.bin." },
            Req { label: "firmware.bin", probe: Probe::Find("firmware.bin", 131072), required: false, hint: "Optional: needed for booting the DS menu and some online features." },
        ],
    },
    Rule {
        console: "psvita",
        emulator: "Vita3K",
        package: "org.vita3k.emulator",
        checked: false,
        reqs: &[Req {
            label: "Firmware",
            probe: Probe::Dir("files/vita/vs0/sys/external", 10),
            required: true,
            hint: "Install the PS Vita firmware (PUP) with Vita3K's \"Install firmware\", and the font package as well.",
        }],
    },
    Rule {
        console: "wiiu",
        emulator: "Cemu",
        package: "info.cemu.cemu",
        checked: false,
        reqs: &[Req {
            label: "keys.txt",
            probe: Probe::File("files/keys.txt", 64),
            required: false,
            hint: "Only needed for encrypted games (WUD/WUX). Put your keys.txt into Android/data/info.cemu.cemu/files.",
        }],
    },
];

/// Result of one requirement.
#[derive(Serialize, Debug, PartialEq, Clone, Copy)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Ok,
    Missing,
    /// There, but too small / too few entries to be right.
    Suspicious,
}

/// One checked item for the UI.
#[derive(Serialize, Debug, PartialEq)]
pub struct Item {
    pub emulator: String,
    pub label: String,
    pub state: State,
    pub required: bool,
    /// What was found, e.g. "812 bytes" or "212 entries".
    pub detail: String,
    pub hint: String,
    /// The location is confirmed on a real Thor.
    pub checked: bool,
}

/// All items of one console.
#[derive(Serialize, Debug, PartialEq)]
pub struct ConsoleCheck {
    pub console: String,
    pub items: Vec<Item>,
}

/// The shell script that probes everything. Prints `i<N>=<number or empty>` per requirement and
/// `p<R>=<0|1>` per rule (is the package installed?). `appdata` of a rule is
/// `/sdcard/Android/data/<package>`.
fn script() -> String {
    let mut lines = Vec::new();
    let mut index = 0;
    for (r, rule) in RULES.iter().enumerate() {
        lines.push(format!("echo p{r}=$(pm list packages {0} 2>/dev/null | grep -c ':{0}$')", rule.package));
        for req in rule.reqs {
            let app = format!("/sdcard/Android/data/{}", rule.package);
            let line = match req.probe {
                Probe::File(path, _) => format!("echo i{index}=$(stat -c %s '{app}/{path}' 2>/dev/null)"),
                Probe::Dir(path, _) => format!("echo i{index}=$(ls '{app}/{path}' 2>/dev/null | wc -l)"),
                Probe::Find(name, _) => format!(
                    "f=$(find /sdcard -maxdepth 5 -iname '{name}' 2>/dev/null | head -n 1); echo i{index}=$( [ -n \"$f\" ] && stat -c %s \"$f\" )"
                ),
            };
            lines.push(line);
            index += 1;
        }
    }
    lines.join("\n")
}

/// Judges the script's output. Consoles keep the order of `RULES`; emulators that aren't installed
/// don't appear.
fn evaluate(output: &str) -> Vec<ConsoleCheck> {
    let value = |key: &str| -> Option<u64> {
        output.lines().find_map(|line| line.strip_prefix(key)?.strip_prefix('=')?.trim().parse().ok())
    };
    let mut checks: Vec<ConsoleCheck> = Vec::new();
    let mut index = 0;
    for (r, rule) in RULES.iter().enumerate() {
        let installed = value(&format!("p{r}")).unwrap_or(0) > 0;
        let mut items = Vec::new();
        for req in rule.reqs {
            let found = value(&format!("i{index}"));
            index += 1;
            if !installed {
                continue;
            }
            let (state, detail) = match (req.probe, found) {
                (Probe::File(_, _) | Probe::Find(_, _), None) => (State::Missing, "not found".to_string()),
                (Probe::File(_, min) | Probe::Find(_, min), Some(size)) if size < min => (State::Suspicious, format!("only {size} bytes, looks incomplete")),
                (Probe::File(_, _) | Probe::Find(_, _), Some(size)) => (State::Ok, format!("{size} bytes")),
                (Probe::Dir(_, _), None | Some(0)) => (State::Missing, "empty or not found".to_string()),
                (Probe::Dir(_, min), Some(n)) if n < min => (State::Suspicious, format!("only {n} entries, looks incomplete")),
                (Probe::Dir(_, _), Some(n)) => (State::Ok, format!("{n} entries")),
            };
            items.push(Item {
                emulator: rule.emulator.to_string(),
                label: req.label.to_string(),
                state,
                required: req.required,
                detail,
                hint: req.hint.to_string(),
                checked: rule.checked,
            });
        }
        if items.is_empty() {
            continue;
        }
        match checks.iter_mut().find(|c| c.console == rule.console) {
            Some(existing) => existing.items.extend(items),
            None => checks.push(ConsoleCheck { console: rule.console.to_string(), items }),
        }
    }
    checks
}

/// Runs the probes on the Thor (one adb call).
pub fn check() -> Result<Vec<ConsoleCheck>, String> {
    let out = crate::adb::sh_script(&script());
    if !out.ok && out.stdout.trim().is_empty() {
        return Err(out.err_text());
    }
    Ok(evaluate(&out.stdout))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule_index(package: &str) -> usize {
        RULES.iter().position(|r| r.package == package).unwrap()
    }

    /// Output where only `package` is installed and its requirements answer `values` in order.
    fn output_for(package: &str, values: &[&str]) -> String {
        let r = rule_index(package);
        let start: usize = RULES[..r].iter().map(|rule| rule.reqs.len()).sum();
        let mut out = format!("p{r}=1\n");
        for (i, v) in values.iter().enumerate() {
            out.push_str(&format!("i{}={v}\n", start + i));
        }
        out
    }

    #[test]
    fn not_installed_emulators_are_not_listed() {
        assert!(evaluate("p0=0\n").is_empty());
        assert!(evaluate("").is_empty());
    }

    #[test]
    fn switch_ready_when_keys_and_firmware_are_there() {
        let checks = evaluate(&output_for("dev.eden.eden_emulator", &["2048", "212"]));
        assert_eq!(checks.len(), 1);
        assert_eq!(checks[0].console, "switch");
        assert!(checks[0].items.iter().all(|i| i.state == State::Ok));
    }

    #[test]
    fn missing_keys_and_tiny_firmware_are_reported() {
        let checks = evaluate(&output_for("dev.eden.eden_emulator", &["", "7"]));
        let items = &checks[0].items;
        assert_eq!(items[0].state, State::Missing);
        assert_eq!(items[1].state, State::Suspicious);
        assert!(items[0].required);
    }

    #[test]
    fn empty_directory_counts_as_missing() {
        let checks = evaluate(&output_for("xyz.aethersx2.android", &["0"]));
        assert_eq!(checks[0].console, "ps2");
        assert_eq!(checks[0].items[0].state, State::Missing);
    }

    #[test]
    fn several_emulators_of_one_console_share_a_block() {
        let mut out = output_for("dev.eden.eden_emulator", &["2048", "212"]);
        out.push_str(&output_for("org.yuzu.yuzu_emu", &["", ""]));
        let checks = evaluate(&out);
        assert_eq!(checks.len(), 1);
        assert_eq!(checks[0].items.len(), 4);
    }

    #[test]
    fn optional_ds_bios_is_not_required() {
        let checks = evaluate(&output_for("me.magnum.melonds", &["", "", ""]));
        assert!(checks[0].items.iter().all(|i| !i.required && i.state == State::Missing));
    }

    #[test]
    fn script_has_one_probe_per_requirement_and_package() {
        let total: usize = RULES.iter().map(|r| r.reqs.len() + 1).sum();
        assert_eq!(script().matches("echo ").count(), total);
    }

    #[test]
    fn packages_match_the_emulator_profiles() {
        let profiles = crate::emulators::load();
        for rule in RULES {
            assert!(profiles.iter().any(|p| p.package == rule.package && p.console == rule.console), "{} has no profile with that package and console", rule.package);
        }
    }
}
