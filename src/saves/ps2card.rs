//! PS2 memory cards (`Mcd001.ps2`, raw 8 MB cards as AetherSX2 / NetherSX2 and PCSX2 keep them):
//! whether a card is formatted, which game saves are on it, and what a restore would change per
//! game. Read only. Port of ThorBroAndroid's `Ps2MemoryCard.kt` and `Ps2CardDiff.kt`.
//!
//! Format: Ross Ridge's "PlayStation 2 Memory Card File System"
//! (<https://ps2savetools.com/ps2memcardformat.html>) and the icon.sys table at
//! <https://ps2savetools.com/documents/iconsys-format/>, checked against a NetherSX2 card from the Thor:
//! - Pages of 512 data bytes; with the ECC flag (bit 0 of `card_flags` at 0x151) each page is
//!   followed by 16 spare bytes (8 MB card: 16384 pages of 528 bytes).
//! - Superblock in page 0: magic, `page_len` 0x28, `pages_per_cluster` 0x2A, `clusters_per_card`
//!   0x30, `alloc_offset` 0x34, `rootdir_cluster` 0x3C, `ifc_list` 0x50 (32 absolute clusters).
//! - Double-indirect FAT: `ifc_list` -> indirect clusters -> FAT clusters -> one 32 bit entry per
//!   allocatable cluster. Bit 31: allocated; low 31 bits: next cluster; 0xFFFFFFFF: last one.
//! - Directory entries of 512 bytes: mode 0x00, length 0x04, cluster 0x10, modified 0x18, name
//!   0x40. The root's first entry holds the number of entries in the root.
//! - Times: second, minute, hour, day, month at bytes 1-5, year (16 bit LE) at 6, Japan time.
//! - icon.sys: magic `PS2D`, at 6 the offset of the title's second line, the title at 192
//!   (68 bytes, Shift-JIS). Full-width characters are turned into plain ones (NFKC).
//!
//! Used by `sync.rs` (plan and guard of a card sync) and `commands.rs` (card contents).

use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use unicode_normalization::UnicodeNormalization;

/// State of a card file.
#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    /// A PS2 file system was found; `Card::saves` lists its save folders (maybe none).
    Formatted,
    /// Erased flash only, the size of a card: never formatted.
    Unformatted,
    /// Missing, too short, broken or not a PS2 card.
    Unreadable,
}

/// One save folder in the card's root. `modified`: Unix seconds, `None` if not a valid date.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct CardSave {
    pub folder: String,
    pub title: Option<String>,
    pub serial: Option<String>,
    pub modified: Option<i64>,
}

/// A card's state and its save folders, in the order of the card's root directory.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Card {
    pub status: Status,
    pub saves: Vec<CardSave>,
}

impl Card {
    fn unreadable() -> Card {
        Card { status: Status::Unreadable, saves: vec![] }
    }

    /// Why this card may not be the source of a sync, or `None`.
    pub fn source_refusal(&self) -> Option<&'static str> {
        match self.status {
            Status::Formatted => None,
            Status::Unformatted => Some("This memory card is empty (never formatted), so there's nothing to copy."),
            Status::Unreadable => Some("This memory card can't be read, so ThorBro won't copy it."),
        }
    }
}

const MAGIC: &[u8] = b"Sony PS2 Memory Card Format ";
const PAGE_LEN: usize = 512;
const SPARE_LEN: usize = 16;
const FLAGS_AT: usize = 0x151;
const FLAG_ECC: u8 = 0x01;
const IFC_SLOTS: usize = 32;
const MAX_PAGES_PER_CLUSTER: usize = 16;
const ENTRY_LEN: usize = 512;
const DF_EXISTS: u32 = 0x8000;
const DF_FILE: u32 = 0x0010;
const DF_DIRECTORY: u32 = 0x0020;
const ALLOCATED: u32 = 0x8000_0000;
const LAST: u32 = 0xFFFF_FFFF;
const NEXT_MASK: u32 = 0x7FFF_FFFF;
/// An unformatted card is only recognised at the size of the smallest card (8 MB without spare bytes).
const MIN_CARD_SIZE: u64 = 8 * 1024 * 1024;
const ICON_SYS: &str = "icon.sys";
const ICON_MAGIC: &[u8] = b"PS2D";
const LINE_BREAK_AT: usize = 6;
const TITLE_AT: usize = 192;
const TITLE_LEN: usize = 68;
const MAX_ICON_SYS: u64 = 64 * 1024;
/// Card times are Japan time (UTC+9).
const JAPAN_OFFSET: i64 = 9 * 3600;

/// The product code in a save folder's name (`BESLES-54186DMC3SE` -> `SLES-54186`), or `None`.
/// Folders start with `B`, a region letter and the code (observed, not from a specification).
pub fn serial(folder: &str) -> Option<String> {
    let bytes = folder.as_bytes();
    if bytes.len() < 12 || bytes[0] != b'B' || !bytes[1].is_ascii_uppercase() || bytes[6] != b'-' {
        return None;
    }
    let letters = &folder[2..6];
    let digits = &folder[7..12];
    (letters.bytes().all(|b| b.is_ascii_uppercase()) && digits.bytes().all(|b| b.is_ascii_digit())).then(|| format!("{letters}-{digits}"))
}

/// Reads the card at `path`; never writes, never panics on bad data.
pub fn read(path: &Path) -> Card {
    let Ok(mut file) = File::open(path) else { return Card::unreadable() };
    let Ok(meta) = file.metadata() else { return Card::unreadable() };
    if !meta.is_file() {
        return Card::unreadable();
    }
    read_card(&mut file, meta.len()).unwrap_or_else(Card::unreadable)
}

fn le16(bytes: &[u8], at: usize) -> u32 {
    u16::from_le_bytes([bytes[at], bytes[at + 1]]) as u32
}

fn le32(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

/// `size` bytes at `offset`, or `None` if the file doesn't hold all of them.
fn bytes_at<R: Read + Seek>(file: &mut R, len: u64, offset: u64, size: usize) -> Option<Vec<u8>> {
    if offset.checked_add(size as u64)? > len {
        return None;
    }
    file.seek(SeekFrom::Start(offset)).ok()?;
    let mut out = vec![0; size];
    file.read_exact(&mut out).ok()?;
    Some(out)
}

fn read_card<R: Read + Seek>(file: &mut R, len: u64) -> Option<Card> {
    let head = bytes_at(file, len, 0, PAGE_LEN)?;
    if head.iter().all(|b| *b == 0xFF) {
        return (len >= MIN_CARD_SIZE).then(|| Card { status: Status::Unformatted, saves: vec![] });
    }
    if !head.starts_with(MAGIC) {
        return None;
    }
    let page_len = le16(&head, 0x28) as usize;
    let pages_per_cluster = le16(&head, 0x2A) as usize;
    let clusters = le32(&head, 0x30) as u64;
    let alloc_offset = le32(&head, 0x34) as u64;
    let root_cluster = le32(&head, 0x3C) as u64;
    let ifc: Vec<u64> = (0..IFC_SLOTS).map(|i| le32(&head, 0x50 + 4 * i) as u64).collect();
    if page_len != PAGE_LEN || !(1..=MAX_PAGES_PER_CLUSTER).contains(&pages_per_cluster) {
        return None;
    }
    if clusters == 0 || alloc_offset >= clusters || root_cluster >= clusters - alloc_offset || ifc[0] == 0 || ifc[0] >= clusters {
        return None;
    }
    let raw_page = PAGE_LEN + if head[FLAGS_AT] & FLAG_ECC != 0 { SPARE_LEN } else { 0 };
    if len < clusters * pages_per_cluster as u64 * raw_page as u64 {
        return None;
    }
    let mut image = Image { file, len, pages_per_cluster, raw_page, clusters, alloc_offset, ifc, tables: HashMap::new() };
    let first = image.chain(root_cluster, ENTRY_LEN as u64)?;
    let count = le32(&first, 4) as u64;
    if count < 2 || count > image.max_entries() {
        return None;
    }
    let root = image.chain(root_cluster, count * ENTRY_LEN as u64)?;
    let saves = entries(&root, count as usize)
        .into_iter()
        .filter(|entry| entry.is_dir() && entry.name != "." && entry.name != "..")
        .map(|entry| CardSave { title: title(&mut image, &entry), serial: serial(&entry.name), modified: entry.modified, folder: entry.name })
        .collect();
    Some(Card { status: Status::Formatted, saves })
}

struct Entry {
    mode: u32,
    length: u64,
    cluster: u64,
    name: String,
    modified: Option<i64>,
}

impl Entry {
    fn exists(&self) -> bool {
        self.mode & DF_EXISTS != 0
    }
    fn is_dir(&self) -> bool {
        self.exists() && self.mode & DF_DIRECTORY != 0
    }
    fn is_file(&self) -> bool {
        self.exists() && self.mode & DF_FILE != 0
    }
}

fn entries(dir: &[u8], count: usize) -> Vec<Entry> {
    (0..count)
        .map(|i| {
            let at = i * ENTRY_LEN;
            let raw = &dir[at + 0x40..at + 0x60];
            let name: String = raw.iter().take_while(|b| **b != 0).map(|b| *b as char).collect();
            Entry { mode: le16(dir, at), length: le32(dir, at + 4) as u64, cluster: le32(dir, at + 0x10) as u64, name, modified: time(dir, at + 0x18) }
        })
        .collect()
}

/// The 8 byte card time at `at` in Unix seconds, or `None` if it is no valid date.
fn time(bytes: &[u8], at: usize) -> Option<i64> {
    let date = chrono::NaiveDate::from_ymd_opt(le16(bytes, at + 6) as i32, bytes[at + 5] as u32, bytes[at + 4] as u32)?;
    let moment = date.and_hms_opt(bytes[at + 3] as u32, bytes[at + 2] as u32, bytes[at + 1] as u32)?;
    Some(moment.and_utc().timestamp() - JAPAN_OFFSET)
}

/// The title in the save folder's icon.sys, or `None`.
fn title<R: Read + Seek>(image: &mut Image<R>, save: &Entry) -> Option<String> {
    if save.length < 2 || save.length > image.max_entries() {
        return None;
    }
    let dir = image.chain(save.cluster, save.length * ENTRY_LEN as u64)?;
    let icon = entries(&dir, save.length as usize).into_iter().find(|entry| entry.is_file() && entry.name == ICON_SYS)?;
    if icon.length < (TITLE_AT + TITLE_LEN) as u64 || icon.length > MAX_ICON_SYS {
        return None;
    }
    let data = image.chain(icon.cluster, icon.length)?;
    if !data.starts_with(ICON_MAGIC) {
        return None;
    }
    let raw: Vec<u8> = data[TITLE_AT..TITLE_AT + TITLE_LEN].iter().copied().take_while(|b| *b != 0).collect();
    let line_break = le16(&data, LINE_BREAK_AT) as usize;
    let lines: Vec<&[u8]> = if (1..raw.len()).contains(&line_break) { vec![&raw[..line_break], &raw[line_break..]] } else { vec![&raw] };
    let text = lines
        .into_iter()
        .map(|line| encoding_rs::SHIFT_JIS.decode(line).0.nfkc().collect::<String>().trim().to_string())
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    (!text.is_empty()).then_some(text)
}

/// Cluster and FAT access on the open card. Clusters are relative to `alloc_offset` unless named absolute.
struct Image<'a, R> {
    file: &'a mut R,
    len: u64,
    pages_per_cluster: usize,
    raw_page: usize,
    clusters: u64,
    alloc_offset: u64,
    ifc: Vec<u64>,
    tables: HashMap<u64, Vec<u8>>,
}

impl<R: Read + Seek> Image<'_, R> {
    fn cluster_len(&self) -> usize {
        PAGE_LEN * self.pages_per_cluster
    }

    fn allocatable(&self) -> u64 {
        self.clusters - self.alloc_offset
    }

    /// More entries than the allocatable clusters can hold means a broken length.
    fn max_entries(&self) -> u64 {
        self.allocatable() * self.cluster_len() as u64 / ENTRY_LEN as u64
    }

    /// The data bytes of absolute cluster `abs` (spare bytes left out).
    fn cluster(&mut self, abs: u64) -> Option<Vec<u8>> {
        if abs >= self.clusters {
            return None;
        }
        let mut out = Vec::with_capacity(self.cluster_len());
        for page in 0..self.pages_per_cluster as u64 {
            let offset = (abs * self.pages_per_cluster as u64 + page) * self.raw_page as u64;
            out.extend(bytes_at(self.file, self.len, offset, PAGE_LEN)?);
        }
        Some(out)
    }

    /// A FAT or indirect table cluster, read once.
    fn table(&mut self, abs: u64) -> Option<Vec<u8>> {
        if let Some(table) = self.tables.get(&abs) {
            return Some(table.clone());
        }
        let table = self.cluster(abs)?;
        self.tables.insert(abs, table.clone());
        Some(table)
    }

    /// The FAT entry of relative cluster `rel`.
    fn fat(&mut self, rel: u64) -> Option<u32> {
        let per_cluster = (self.cluster_len() / 4) as u64;
        let table_index = rel / per_cluster;
        let slot = (table_index / per_cluster) as usize;
        if slot >= IFC_SLOTS {
            return None;
        }
        let indirect = self.table(self.ifc[slot])?;
        let fat_cluster = le32(&indirect, ((table_index % per_cluster) * 4) as usize) as u64;
        let fat = self.table(fat_cluster)?;
        Some(le32(&fat, ((rel % per_cluster) * 4) as usize))
    }

    /// The first `length` bytes of the chain that starts at relative cluster `first`, or `None`
    /// when the chain is shorter, leaves the card, runs through a free cluster or loops.
    fn chain(&mut self, first: u64, length: u64) -> Option<Vec<u8>> {
        if length > self.allocatable() * self.cluster_len() as u64 {
            return None;
        }
        let length = length as usize;
        let mut out = Vec::with_capacity(length);
        let mut seen = HashSet::new();
        let mut rel = first;
        while out.len() < length {
            if rel >= self.allocatable() || !seen.insert(rel) {
                return None;
            }
            let entry = self.fat(rel)?;
            if entry & ALLOCATED == 0 {
                return None;
            }
            let data = self.cluster(self.alloc_offset + rel)?;
            let n = (length - out.len()).min(data.len());
            out.extend_from_slice(&data[..n]);
            if out.len() < length {
                if entry == LAST {
                    return None;
                }
                rel = (entry & NEXT_MASK) as u64;
            }
        }
        Some(out)
    }
}

/// A game on both cards with different times: `card` as it is now, `backup` as in the source.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Changed {
    pub card: CardSave,
    pub backup: CardSave,
}

/// What replacing the target card with the source card changes, game by game.
#[derive(Serialize, Clone, Debug, PartialEq, Default)]
pub struct Diff {
    /// Saved again on the target after the source's save: lost.
    pub newer_on_card: Vec<Changed>,
    /// Only on the target: lost.
    pub only_on_card: Vec<CardSave>,
    /// Only on the source: added.
    pub only_in_backup: Vec<CardSave>,
    /// Older on the target: the source's newer save comes over.
    pub newer_in_backup: Vec<Changed>,
    /// The same time on both.
    pub unchanged: Vec<CardSave>,
}

/// Compares the target card (`card`) with the card that will replace it (`backup`). Games are
/// matched by folder name. Unknown or differing times count as `newer_on_card` unless the
/// source's time is known to be later: a possible loss is never hidden.
pub fn diff(card: &[CardSave], backup: &[CardSave]) -> Diff {
    let in_backup: HashMap<&str, &CardSave> = backup.iter().map(|save| (save.folder.as_str(), save)).collect();
    let on_card: HashSet<&str> = card.iter().map(|save| save.folder.as_str()).collect();
    let mut result = Diff::default();
    for game in card {
        match in_backup.get(game.folder.as_str()) {
            None => result.only_on_card.push(game.clone()),
            Some(old) if old.modified == game.modified => result.unchanged.push(game.clone()),
            Some(old) => {
                let changed = Changed { card: game.clone(), backup: (*old).clone() };
                match (game.modified, old.modified) {
                    (Some(now), Some(then)) if now < then => result.newer_in_backup.push(changed),
                    _ => result.newer_on_card.push(changed),
                }
            }
        }
    }
    result.only_in_backup = backup.iter().filter(|save| !on_card.contains(save.folder.as_str())).cloned().collect();
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    const PAGES_PER_CLUSTER: usize = 2;
    const CLUSTER: usize = PAGE_LEN * PAGES_PER_CLUSTER;
    const CLUSTERS: usize = 64;
    const ALLOC_OFFSET: usize = 8;

    /// Builds a small formatted card (no ECC, 2 pages = 2 directory entries per cluster).
    /// Absolute cluster 1 = indirect table, 2 = FAT. Relative clusters: the root is 0 -> 3
    /// (".", ".." and the save), the save folder 1 -> 4 (".", ".." and icon.sys), icon.sys is 2.
    fn small_card(title_sjis: &[u8], line_break: u16) -> Vec<u8> {
        let mut img = vec![0u8; CLUSTERS * CLUSTER];
        img[..MAGIC.len()].copy_from_slice(MAGIC);
        let put16 = |img: &mut Vec<u8>, at: usize, v: u16| img[at..at + 2].copy_from_slice(&v.to_le_bytes());
        let put32 = |img: &mut Vec<u8>, at: usize, v: u32| img[at..at + 4].copy_from_slice(&v.to_le_bytes());
        put16(&mut img, 0x28, PAGE_LEN as u16);
        put16(&mut img, 0x2A, PAGES_PER_CLUSTER as u16);
        put32(&mut img, 0x30, CLUSTERS as u32);
        put32(&mut img, 0x34, ALLOC_OFFSET as u32);
        put32(&mut img, 0x3C, 0);
        put32(&mut img, 0x50, 1);
        put32(&mut img, CLUSTER, 2); // indirect[0] -> FAT in absolute cluster 2
        let fat = |rel: usize| 2 * CLUSTER + 4 * rel;
        for (rel, next) in [(0, ALLOCATED | 3), (1, ALLOCATED | 4), (2, LAST), (3, LAST), (4, LAST)] {
            put32(&mut img, fat(rel), next);
        }
        let abs = |rel: usize| (ALLOC_OFFSET + rel) * CLUSTER;
        let entry = |img: &mut Vec<u8>, at: usize, mode: u32, length: u32, cluster: u32, name: &str| {
            img[at..at + 2].copy_from_slice(&(mode as u16).to_le_bytes());
            img[at + 4..at + 8].copy_from_slice(&length.to_le_bytes());
            img[at + 0x10..at + 0x14].copy_from_slice(&cluster.to_le_bytes());
            // 2025-03-04 05:06:07 Japan time.
            img[at + 0x19..at + 0x1E].copy_from_slice(&[7, 6, 5, 4, 3]);
            img[at + 0x1E..at + 0x20].copy_from_slice(&2025u16.to_le_bytes());
            img[at + 0x40..at + 0x40 + name.len()].copy_from_slice(name.as_bytes());
        };
        let dir = DF_EXISTS | DF_DIRECTORY;
        entry(&mut img, abs(0), dir, 3, 0, ".");
        entry(&mut img, abs(0) + ENTRY_LEN, dir, 0, 0, "..");
        entry(&mut img, abs(3), dir, 3, 1, "BESLES-54186DMC3SE");
        entry(&mut img, abs(1), dir, 3, 1, ".");
        entry(&mut img, abs(1) + ENTRY_LEN, dir, 0, 0, "..");
        entry(&mut img, abs(4), DF_EXISTS | DF_FILE, 964, 2, ICON_SYS);
        let icon = abs(2);
        img[icon..icon + 4].copy_from_slice(ICON_MAGIC);
        img[icon + LINE_BREAK_AT..icon + LINE_BREAK_AT + 2].copy_from_slice(&line_break.to_le_bytes());
        img[icon + TITLE_AT..icon + TITLE_AT + title_sjis.len()].copy_from_slice(title_sjis);
        img
    }

    fn read_bytes(bytes: Vec<u8>) -> Card {
        let len = bytes.len() as u64;
        read_card(&mut Cursor::new(bytes), len).unwrap_or_else(Card::unreadable)
    }

    #[test]
    fn reads_saves_with_titles_and_times() {
        // "ＤＭＣ３" in full-width Shift-JIS, then a second line "SE".
        let title = [0x82, 0x63, 0x82, 0x6C, 0x82, 0x62, 0x82, 0x52, b'S', b'E'];
        let card = read_bytes(small_card(&title, 8));
        assert_eq!(card.status, Status::Formatted);
        assert_eq!(card.saves.len(), 1, "{card:?}");
        let save = &card.saves[0];
        assert_eq!(save.folder, "BESLES-54186DMC3SE");
        assert_eq!(save.serial.as_deref(), Some("SLES-54186"));
        assert_eq!(save.title.as_deref(), Some("DMC3 SE"));
        let expected = chrono::NaiveDate::from_ymd_opt(2025, 3, 4).unwrap().and_hms_opt(5, 6, 7).unwrap().and_utc().timestamp() - JAPAN_OFFSET;
        assert_eq!(save.modified, Some(expected));
    }

    #[test]
    fn empty_broken_and_foreign_cards() {
        assert_eq!(read_bytes(vec![0xFF; MIN_CARD_SIZE as usize]).status, Status::Unformatted);
        assert_eq!(read_bytes(vec![0xFF; 4096]).status, Status::Unreadable);
        assert_eq!(read_bytes(vec![0; 4096]).status, Status::Unreadable);
        let mut free_root = small_card(b"X", 0);
        free_root[2 * CLUSTER..2 * CLUSTER + 4].copy_from_slice(&0u32.to_le_bytes()); // root cluster not allocated
        assert_eq!(read_bytes(free_root).status, Status::Unreadable);
        assert_eq!(read(Path::new("/does/not/exist.ps2")).status, Status::Unreadable);
        assert!(Card { status: Status::Unformatted, saves: vec![] }.source_refusal().is_some());
    }

    #[test]
    fn serials() {
        assert_eq!(serial("BASLUS-21065SAVE").as_deref(), Some("SLUS-21065"));
        assert_eq!(serial("SAVEDATA"), None);
        assert_eq!(serial("BESLES-5418"), None);
    }

    fn save(folder: &str, modified: Option<i64>) -> CardSave {
        CardSave { folder: folder.into(), title: None, serial: None, modified }
    }

    #[test]
    fn diff_never_hides_a_loss() {
        let card = [save("A", Some(10)), save("B", Some(5)), save("C", Some(7)), save("D", None), save("E", Some(1))];
        let backup = [save("A", Some(10)), save("B", Some(9)), save("C", Some(3)), save("D", Some(4)), save("F", Some(2))];
        let d = diff(&card, &backup);
        let folders = |list: &[CardSave]| list.iter().map(|s| s.folder.clone()).collect::<Vec<_>>();
        let changed = |list: &[Changed]| list.iter().map(|c| c.card.folder.clone()).collect::<Vec<_>>();
        assert_eq!(folders(&d.unchanged), ["A"]);
        assert_eq!(changed(&d.newer_in_backup), ["B"]);
        assert_eq!(changed(&d.newer_on_card), ["C", "D"]);
        assert_eq!(folders(&d.only_on_card), ["E"]);
        assert_eq!(folders(&d.only_in_backup), ["F"]);
    }
}
