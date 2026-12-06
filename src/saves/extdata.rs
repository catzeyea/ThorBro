//! 3DS extra data ("extdata"): data a game keeps next to its save, e.g. photos, downloaded
//! content or settings. Azahar stores it in the same `sdmc/Nintendo 3DS` tree as the save:
//!
//! ```text
//! …/Nintendo 3DS/<id0>/<id1>/title/00040000/<low>/data/00000001   save (the folder we sync)
//! …/Nintendo 3DS/<id0>/<id1>/extdata/00000000/<extdata id>        extdata
//! ```
//!
//! Most games use their unique ID as extdata ID: the middle 5 digits of the low half of the
//! title ID (`000ee000` -> `00000ee0`). Games with another extdata ID (some share one) don't get
//! theirs; this is the same rule as in ThorBroAndroid (`IdRule.N3dsTitleId.extdataFolder`).
//!
//! The path is derived from the save path alone, so it works the same on the PC and on the Thor
//! and needs nothing new in games.json. Used by `sync.rs`.

/// High half of the title ID of 3DS applications.
const APPLICATIONS: &str = "00040000";

/// The extdata folder that belongs to the 3DS save folder `save`, or `None` if `save` isn't in
/// Azahar's layout. Accepts `…/<low>/data/00000001` and `…/<low>/data`, with `/` or `\`.
/// The folder may not exist.
pub fn extdata_folder(save: &str) -> Option<String> {
    let sep = if save.contains('/') { '/' } else { '\\' };
    let mut parts: Vec<&str> = save.trim_end_matches(['/', '\\']).split(sep).collect();
    if parts.last() == Some(&"00000001") {
        parts.pop();
    }
    // parts now ends with: …, <id1>, "title", "00040000", <low>, "data"
    let n = parts.len();
    if n < 5 || parts[n - 1] != "data" || parts[n - 3] != APPLICATIONS || !parts[n - 4].eq_ignore_ascii_case("title") {
        return None;
    }
    let low = parts[n - 2];
    if low.len() != 8 || !low.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let id1 = &parts[..n - 4];
    if id1.last().is_none_or(|part| part.is_empty()) {
        return None;
    }
    let extdata_id = format!("000{}", low[1..6].to_lowercase());
    let mut out: Vec<&str> = id1.to_vec();
    out.extend(["extdata", "00000000", &extdata_id]);
    Some(out.join(&sep.to_string()))
}

/// Name of the backup folder that holds the extdata next to the save backup `<save_backup>`.
pub fn backup_name(save_backup: &str) -> String {
    format!("{save_backup}-extdata")
}

/// Key prefix of extdata files in a combined snapshot (`sync::game_snapshot`). The brackets can't
/// clash with a real relative path from a save folder walk.
pub const SNAP_PREFIX: &str = "[extdata]/";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thor_save_path_gets_its_extdata_folder() {
        let save = "/storage/EEFF-BF6C/ROMs/n3ds/sdmc/Nintendo 3DS/00000000000000000000000000000000/00000000000000000000000000000000/title/00040000/000ee000/data/00000001";
        assert_eq!(
            extdata_folder(save).as_deref(),
            Some("/storage/EEFF-BF6C/ROMs/n3ds/sdmc/Nintendo 3DS/00000000000000000000000000000000/00000000000000000000000000000000/extdata/00000000/00000ee0")
        );
        // Without the trailing 00000001, with a trailing slash, upper case hex.
        let short = "/x/Nintendo 3DS/a/b/title/00040000/00055D00/data/";
        assert_eq!(extdata_folder(short).as_deref(), Some("/x/Nintendo 3DS/a/b/extdata/00000000/0000055d"));
    }

    #[test]
    fn windows_pc_paths_work_too() {
        let save = r"C:\Users\me\AppData\Roaming\Azahar\sdmc\Nintendo 3DS\0\0\title\00040000\00030700\data\00000001";
        assert_eq!(extdata_folder(save).as_deref(), Some(r"C:\Users\me\AppData\Roaming\Azahar\sdmc\Nintendo 3DS\0\0\extdata\00000000\00000307"));
    }

    #[test]
    fn other_layouts_have_no_extdata() {
        for path in [
            "/sdcard/Android/data/dev.igawa6.edenduo/files/nand/user/save/0000000000000000/5D1B/01007EF00011E000",
            "/x/title/00040010/000ee000/data/00000001", // system title, not an application
            "/x/title/00040000/zzzzzzzz/data/00000001",
            "/x/title/00040000/000ee000/content",
            "title/00040000/000ee000/data",
            "",
        ] {
            assert_eq!(extdata_folder(path), None, "{path}");
        }
    }
}
