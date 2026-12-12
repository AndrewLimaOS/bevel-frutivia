//! The Jump Lists programs publish, read from Windows' own files (never written): the categories
//! and tasks a program gives through ICustomDestinationList (`CustomDestinations\<AppID>.customDestinations-ms`)
//! and the items Windows recorded for it (`AutomaticDestinations\<AppID>.automaticDestinations-ms`,
//! a compound file whose `DestList` stream lists them, each also a shortcut in its own stream).
//! `<AppID>` is the CRC-64 of the program's AppUserModelID in capitals (`app_id_hash`).

use std::collections::HashMap;
use std::path::PathBuf;

/// What Windows 7 shows of a program's list above its own three tasks, in order.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    /// The category's title ("Pinned", "Recent", "Frequent", the program's own, "Tasks").
    pub title: String,
    /// Its words; empty for a separator.
    pub name: String,
    /// What it starts: a shortcut's bytes (a task or the program's own item), else a file or a place.
    pub link: Option<Vec<u8>>,
    pub path: Option<String>,
    /// Its picture: a file and an index (a shortcut's icon location).
    pub icon_at: Option<(String, i32)>,
    /// One of the items Windows recorded: pinned or not.
    pub pinned: Option<bool>,
}

/// At most this many recent or frequent items (Windows 7's "Number of recent items to display in
/// Jump Lists", 10 by default).
const MOST: usize = 10;

/// The AppID Windows names a program's files by: the CRC-64 (polynomial 0x92C64265D32139A4, from
/// all ones, not inverted) of its AppUserModelID in capitals, UTF-16.
pub fn app_id_hash(id: &str) -> String {
    let mut c = u64::MAX;
    for b in id.to_uppercase().encode_utf16().flat_map(u16::to_le_bytes) {
        c ^= u64::from(b);
        for _ in 0..8 {
            c = if c & 1 == 1 { (c >> 1) ^ 0x92C6_4265_D321_39A4 } else { c >> 1 };
        }
    }
    format!("{c:x}")
}

fn recent_folder() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join(r"Microsoft\Windows\Recent"))
}

/// The list of the first of `ids` (AppUserModelIDs, explicit or computed) Windows has files for;
/// `None` when none has (the program shows only its own three tasks).
pub fn read(ids: &[String]) -> Option<Vec<Item>> {
    let folder = recent_folder()?;
    // A file larger than any list is not read (`MOST_BYTES`).
    let small = |path: PathBuf| std::fs::metadata(&path).ok().filter(|m| m.len() <= MOST_BYTES as u64).and_then(|_| std::fs::read(path).ok());
    let files = |id: &str| {
        let hash = app_id_hash(id);
        let custom = small(folder.join("CustomDestinations").join(format!("{hash}.customDestinations-ms")));
        let auto = small(folder.join("AutomaticDestinations").join(format!("{hash}.automaticDestinations-ms")));
        (custom.is_some() || auto.is_some()).then_some((custom, auto))
    };
    let (custom, auto) = ids.iter().find_map(|id| files(id))?;
    let recorded = auto.as_deref().and_then(dest_list).unwrap_or_default();
    Some(items(custom.as_deref().and_then(custom_list), recorded))
}

/// One of the items Windows recorded (a `DestList` entry and its stream's shortcut).
#[derive(Clone, Debug, PartialEq)]
pub struct Recorded {
    pub path: String,
    /// Its place among the pinned ones, if pinned.
    pub pin: Option<i32>,
    pub count: u32,
    /// When it was last used (FILETIME).
    pub used: u64,
}

/// One category of a program's own list.
#[derive(Clone, Debug, PartialEq)]
pub enum Category {
    /// A category Windows fills from the recorded items: 2 recent, else frequent.
    Known(i32),
    Custom(String, Vec<Vec<u8>>),
    Tasks(Vec<Vec<u8>>),
}

/// Windows 7's list from a program's own categories (`custom`; none: the recent items alone) and
/// its recorded items: pinned first, then each category in order, the tasks last.
pub fn items(custom: Option<Vec<Category>>, recorded: Vec<Recorded>) -> Vec<Item> {
    let mut out = Vec::new();
    let mut pinned: Vec<&Recorded> = recorded.iter().filter(|r| r.pin.is_some()).collect();
    pinned.sort_by_key(|r| r.pin);
    let place = |title: &str, r: &Recorded, pin: bool| Item {
        title: title.into(),
        name: display_name(&r.path),
        link: None,
        path: Some(r.path.clone()),
        icon_at: None,
        pinned: Some(pin),
    };
    out.extend(pinned.iter().map(|r| place("Pinned", r, true)));
    let link = |title: &str, bytes: &Vec<u8>| {
        let l = parse_link(bytes)?;
        Some(Item { title: title.into(), name: if l.separator { String::new() } else { l.title? }, link: Some(bytes.clone()), path: None, icon_at: l.icon, pinned: None })
    };
    let mut tasks = Vec::new();
    for category in custom.unwrap_or_else(|| vec![Category::Known(2)]) {
        match category {
            Category::Known(kind) => {
                let mut rest: Vec<&Recorded> = recorded.iter().filter(|r| r.pin.is_none()).collect();
                let title = if kind == 2 {
                    rest.sort_by_key(|r| std::cmp::Reverse(r.used));
                    "Recent"
                } else {
                    // shortcut: frequent by use count alone (Windows also weighs how recent), until it shows wrong.
                    rest.sort_by_key(|r| (std::cmp::Reverse(r.count), std::cmp::Reverse(r.used)));
                    "Frequent"
                };
                out.extend(rest.iter().take(MOST).map(|r| place(title, r, false)));
            }
            Category::Custom(name, links) => out.extend(links.iter().filter_map(|b| link(&name, b))),
            Category::Tasks(links) => tasks.extend(links.iter().filter_map(|b| link("Tasks", b))),
        }
    }
    // No separator first, last or twice.
    tasks.dedup_by(|b, a| a.name.is_empty() && b.name.is_empty());
    while tasks.first().is_some_and(|t| t.name.is_empty()) {
        tasks.remove(0);
    }
    while tasks.last().is_some_and(|t| t.name.is_empty()) {
        tasks.pop();
    }
    out.extend(tasks);
    out
}

/// A recorded item's words: the shell's name for it.
fn display_name(path: &str) -> String {
    crate::jump_list::shell_name(path).unwrap_or_else(|| path.rsplit(['\\', '/']).find(|s| !s.is_empty()).unwrap_or(path).to_string())
}

fn u16_at(b: &[u8], o: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(o..o + 2)?.try_into().ok()?))
}
fn u32_at(b: &[u8], o: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(o..o + 4)?.try_into().ok()?))
}
fn u64_at(b: &[u8], o: usize) -> Option<u64> {
    Some(u64::from_le_bytes(b.get(o..o + 8)?.try_into().ok()?))
}
fn utf16(b: &[u8]) -> String {
    String::from_utf16_lossy(&b.as_chunks::<2>().0.iter().map(|&c| u16::from_le_bytes(c)).collect::<Vec<_>>())
}

/// CLSID_ShellLink's bytes, before each shortcut of a `.customDestinations-ms`.
const SHELL_LINK: [u8; 16] = [1, 0x14, 2, 0, 0, 0, 0, 0, 0xC0, 0, 0, 0, 0, 0, 0, 0x46];
const FOOTER: u32 = 0xBABF_FBAB;

/// A `.customDestinations-ms`: version 2, its categories (each ending with `FOOTER`). A category
/// holding anything but shortcuts ends the reading there.
pub fn custom_list(b: &[u8]) -> Option<Vec<Category>> {
    let count = u32_at(b, 4)?;
    let mut o = 12;
    let mut out = Vec::new();
    let links = |o: &mut usize| -> Option<Vec<Vec<u8>>> {
        let n = u32_at(b, *o)?;
        *o += 4;
        let mut v = Vec::new();
        for _ in 0..n {
            if b.get(*o..*o + 16)? != SHELL_LINK {
                return None;
            }
            let len = link_len(&b[*o + 16..])?;
            v.push(b[*o + 16..*o + 16 + len].to_vec());
            *o += 16 + len;
        }
        Some(v)
    };
    for _ in 0..count {
        let kind = u32_at(b, o)?;
        o += 4;
        let category = match kind {
            0 => {
                let n = usize::from(u16_at(b, o)?);
                let name = utf16(b.get(o + 2..o + 2 + 2 * n)?);
                o += 2 + 2 * n;
                Category::Custom(name, links(&mut o)?)
            }
            1 => {
                o += 4;
                Category::Known(u32_at(b, o - 4)? as i32)
            }
            2 => Category::Tasks(links(&mut o)?),
            _ => return Some(out),
        };
        if u32_at(b, o)? != FOOTER {
            return Some(out);
        }
        o += 4;
        out.push(category);
    }
    Some(out)
}

/// The length of the shortcut (MS-SHLLINK) at the start of `b`.
fn link_len(b: &[u8]) -> Option<usize> {
    if u32_at(b, 0)? != 0x4C {
        return None;
    }
    let flags = u32_at(b, 20)?;
    let mut o = 0x4C;
    if flags & 1 != 0 {
        o += 2 + usize::from(u16_at(b, o)?);
    }
    if flags & 2 != 0 {
        o += u32_at(b, o)? as usize;
    }
    let unit = if flags & 0x80 != 0 { 2 } else { 1 };
    for bit in [4, 8, 16, 32, 64] {
        if flags & bit != 0 {
            o += 2 + unit * usize::from(u16_at(b, o)?);
        }
    }
    loop {
        let n = u32_at(b, o)? as usize;
        if n < 4 {
            return Some(o + 4);
        }
        o += n;
    }
}

/// What the list shows of a shortcut: its title (PKEY_Title), whether it is a separator
/// (PKEY_AppUserModel_IsDestListSeparator), its icon location.
#[derive(Debug, Default, PartialEq)]
pub struct Link {
    pub title: Option<String>,
    pub separator: bool,
    pub icon: Option<(String, i32)>,
}

const TITLE: [u8; 16] = [0xE0, 0x85, 0x9F, 0xF2, 0xF9, 0x4F, 0x68, 0x10, 0xAB, 0x91, 0x08, 0x00, 0x2B, 0x27, 0xB3, 0xD9];
const APP_USER_MODEL: [u8; 16] = [0x55, 0x28, 0x4C, 0x9F, 0x79, 0x9F, 0x39, 0x4B, 0xA8, 0xD0, 0xE1, 0xD4, 0x2D, 0xE1, 0xD5, 0xF3];

pub fn parse_link(b: &[u8]) -> Option<Link> {
    let end = link_len(b)?;
    let flags = u32_at(b, 20)?;
    let icon_index = u32_at(b, 0x38)? as i32;
    let mut o = 0x4C;
    if flags & 1 != 0 {
        o += 2 + usize::from(u16_at(b, o)?);
    }
    if flags & 2 != 0 {
        o += u32_at(b, o)? as usize;
    }
    let unit = if flags & 0x80 != 0 { 2 } else { 1 };
    let mut link = Link::default();
    for bit in [4, 8, 16, 32, 64] {
        if flags & bit != 0 {
            let n = unit * usize::from(u16_at(b, o)?);
            let text = b.get(o + 2..o + 2 + n)?;
            if bit == 64 {
                let text = if unit == 2 { utf16(text) } else { String::from_utf8_lossy(text).into() };
                link.icon = Some((text, icon_index));
            }
            o += 2 + n;
        }
    }
    // The extra blocks: the property store's (0xA0000009) holds the title and the separator flag.
    while o + 8 <= end {
        let n = u32_at(b, o)? as usize;
        if n < 4 {
            break;
        }
        if u32_at(b, o + 4)? == 0xA000_0009 {
            properties(b.get(o + 8..o + n)?, &mut link);
        }
        o += n;
    }
    Some(link)
}

/// Reads the title and the separator flag from a serialized property store (MS-PROPSTORE).
fn properties(b: &[u8], link: &mut Link) {
    let mut o = 0;
    while let Some(size) = u32_at(b, o).filter(|&s| s >= 24).map(|s| s as usize) {
        let Some(store) = b.get(o..o + size) else { return };
        let format = &store[8..24];
        let mut v = 24;
        while let Some(n) = u32_at(store, v).filter(|&n| n >= 13).map(|n| n as usize) {
            let (Some(id), Some(kind)) = (u32_at(store, v + 4), u16_at(store, v + 9)) else { break };
            match (format == TITLE && id == 2, format == APP_USER_MODEL && id == 6, kind) {
                (true, _, 0x1F) => {
                    let chars = u32_at(store, v + 13).unwrap_or(0) as usize;
                    if let Some(t) = store.get(v + 17..v + 17 + 2 * chars) {
                        link.title = Some(utf16(t).trim_end_matches('\0').to_string());
                    }
                }
                (_, true, 0x0B) => link.separator = u16_at(store, v + 13).is_some_and(|x| x != 0),
                _ => {}
            }
            v += n;
        }
        o += size;
    }
}

/// The most a compound file may hold, and its streams together: Windows' lists are a few hundred
/// kilobytes; a damaged or hostile file must not take the memory.
const MOST_BYTES: usize = 16 << 20;

/// The streams of a compound file (MS-CFB) by name. None for a file that is not one, or damaged:
/// sectors of 512 or 4096 bytes only, no more DIFAT sectors or chained sectors than the file has
/// (a chain that loops ends the reading), at most `MOST_BYTES` in all.
pub fn streams(b: &[u8]) -> Option<HashMap<String, Vec<u8>>> {
    if b.len() > MOST_BYTES || b.get(..8)? != [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1] {
        return None;
    }
    let shift = u16_at(b, 0x1E)?;
    if shift != 9 && shift != 12 {
        return None;
    }
    let size = 1usize << shift;
    // No table or chain can name more sectors than the file holds.
    let sectors = b.len() / size;
    let sector = |n: u32| b.get((n as usize + 1) * size..(n as usize + 2) * size);
    // The FAT: the sectors the header's 109 entries and the DIFAT sectors name.
    let mut fat_sectors: Vec<u32> = (0..109).filter_map(|i| u32_at(b, 0x4C + 4 * i)).filter(|&s| s < 0xFFFF_FFFA).collect();
    let mut difat = u32_at(b, 0x44)?;
    let difat_count = u32_at(b, 0x48)? as usize;
    if difat_count > sectors {
        return None;
    }
    for _ in 0..difat_count {
        let s = sector(difat)?;
        fat_sectors.extend((0..size / 4 - 1).filter_map(|i| u32_at(s, 4 * i)).filter(|&s| s < 0xFFFF_FFFA));
        difat = u32_at(s, size - 4)?;
    }
    if fat_sectors.len() > sectors {
        return None;
    }
    let fat: Vec<u32> = fat_sectors.iter().filter_map(|&n| sector(n)).flat_map(|s| s.as_chunks::<4>().0.iter().map(|&c| u32::from_le_bytes(c))).collect();
    // A chain of at most `most` sectors: a longer one loops, and the file is damaged.
    let chain = |start: u32, table: &[u32], most: usize| {
        let mut v = Vec::new();
        let mut n = start;
        while n < 0xFFFF_FFFA {
            if v.len() >= most {
                return None;
            }
            v.push(n);
            n = *table.get(n as usize)?;
        }
        Some(v)
    };
    // The whole chain (the directory, the mini FAT, the mini stream: each read once, at most the
    // file's size).
    let read = |start: u32| -> Option<Vec<u8>> { chain(start, &fat, sectors)?.into_iter().map(sector).collect::<Option<Vec<_>>>().map(|v| v.concat()) };
    let dir = read(u32_at(b, 0x30)?)?;
    // Windows' own files have this many entries at most by far (a list of a few hundred items).
    if dir.len() / 128 > MOST_ENTRIES {
        return None;
    }
    let mini_fat: Vec<u32> = if u32_at(b, 0x40)? > 0 { read(u32_at(b, 0x3C)?)?.as_chunks::<4>().0.iter().map(|&c| u32::from_le_bytes(c)).collect() } else { Vec::new() };
    // The mini stream's cutoff is 4096 in every compound file (MS-CFB 2.2): any other refuses it.
    if u32_at(b, 0x38)? != 4096 {
        return None;
    }
    let cutoff = 4096u64;
    let root_start = u32_at(&dir, 116)?;
    let mini = if root_start < 0xFFFF_FFFA { read(root_start)? } else { Vec::new() };
    let mini_sector = |n: u32| mini.get(n as usize * 64..n as usize * 64 + 64);
    let mut out = HashMap::new();
    // What was copied in all, by the bytes copied (a sector each started), not by what the
    // entries say.
    let mut total = 0usize;
    for e in dir.as_chunks::<128>().0 {
        if e[66] != 2 {
            continue;
        }
        let name_len = usize::from(u16_at(e, 64)?).saturating_sub(2).min(62);
        let (start, len) = (u32_at(e, 116)?, (u64_at(e, 120)? & 0xFFFF_FFFF) as usize);
        let unit = if (len as u64) < cutoff { 64 } else { size };
        total += len.div_ceil(unit) * unit;
        if total > MOST_BYTES {
            return None;
        }
        let data = if unit == 64 { first(start, len, &mini_fat, 64, mini_sector)? } else { first(start, len, &fat, size, sector)? };
        out.insert(utf16(&e[..name_len]), data);
    }
    Some(out)
}

/// A stream's first `len` bytes, from its chain in `table` of `unit`-byte sectors (`at` gives
/// one): only the sectors that hold them are followed and copied (a chain may lead on; one that
/// ends short refuses the file).
fn first<'a>(start: u32, len: usize, table: &[u32], unit: usize, at: impl Fn(u32) -> Option<&'a [u8]>) -> Option<Vec<u8>> {
    let mut data = Vec::with_capacity(len);
    let mut n = start;
    for _ in 0..len.div_ceil(unit) {
        if n >= 0xFFFF_FFFA {
            return None;
        }
        data.extend_from_slice(at(n)?);
        n = *table.get(n as usize)?;
    }
    data.truncate(len);
    Some(data)
}

/// The most directory entries a compound file read here may have (128 bytes each).
const MOST_ENTRIES: usize = 4096;

/// The items of an `.automaticDestinations-ms`'s `DestList` (Windows 10 and 11's format: version 3
/// or more, entries of 130 bytes, the path, 4 more).
pub fn dest_list(file: &[u8]) -> Option<Vec<Recorded>> {
    let streams = streams(file)?;
    let b = streams.get("DestList")?;
    if u32_at(b, 0)? < 3 {
        return None;
    }
    let mut out = Vec::new();
    let mut o = 32;
    for _ in 0..u32_at(b, 4)? {
        let chars = usize::from(u16_at(b, o + 128)?);
        let path = utf16(b.get(o + 130..o + 130 + 2 * chars)?);
        let pin = u32_at(b, o + 108)? as i32;
        out.push(Recorded { path, pin: (pin >= 0).then_some(pin), count: u32_at(b, o + 116)?, used: u64_at(b, o + 100)? });
        o += 130 + 2 * chars + 4;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_ids_hash_as_windows_names_their_files() {
        assert_eq!(app_id_hash("Microsoft.Windows.Explorer"), "f01b4d95cf55d32a");
        assert_eq!(app_id_hash("Valve.Steam.Client"), "d356105fac5527ef");
        assert_eq!(app_id_hash("MSEdge"), "ccba5a5986c77e43");
    }

    #[test]
    fn separators_are_never_first_last_or_twice() {
        // A shortcut of nothing but a separator's property store.
        let sep = |title: Option<&str>| {
            let mut store = Vec::new();
            let mut value = vec![0u8; 13];
            if let Some(t) = title {
                let w: Vec<u8> = t.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
                value[4..8].copy_from_slice(&2u32.to_le_bytes());
                value[9] = 0x1F;
                value.extend(((w.len() / 2) as u32).to_le_bytes());
                value.extend(w);
                value.resize(value.len().div_ceil(4) * 4, 0);
                store.extend(TITLE);
            } else {
                value[4..8].copy_from_slice(&6u32.to_le_bytes());
                value[9] = 0x0B;
                value.extend([0xFF, 0xFF, 0, 0]);
                store.extend(APP_USER_MODEL);
            }
            let len = value.len() as u32;
            value[..4].copy_from_slice(&len.to_le_bytes());
            let mut s = Vec::new();
            s.extend(((24 + value.len() + 4) as u32).to_le_bytes());
            s.extend(b"1SPS");
            s.extend(store);
            s.extend(value);
            s.extend([0; 4]);
            s.extend([0; 4]);
            let mut link = vec![0u8; 0x4C];
            link[0] = 0x4C;
            link.extend(((s.len() + 8) as u32).to_le_bytes());
            link.extend(0xA000_0009u32.to_le_bytes());
            link.extend(s);
            link.extend([0; 4]);
            link
        };
        assert_eq!(parse_link(&sep(Some("Store"))).unwrap().title.as_deref(), Some("Store"));
        assert!(parse_link(&sep(None)).unwrap().separator);
        let tasks = vec![sep(None), sep(Some("A")), sep(None), sep(None), sep(Some("B")), sep(None)];
        let names: Vec<String> = items(Some(vec![Category::Tasks(tasks)]), Vec::new()).into_iter().map(|i| i.name).collect();
        assert_eq!(names, ["A", "", "B"]);
    }

    /// The length of the stream "S" in `compound`: above the mini stream's cutoff, so in the FAT.
    const S_LEN: u32 = 4600;

    /// A compound file of 512-byte sectors: the header, the FAT (sector 0), the directory (1: the
    /// root and the stream "S", `S_LEN` bytes from sector 2, in the FAT: no mini stream), and
    /// `fat` from entry 2 on; room for 10 sectors of data.
    fn compound(fat_from_2: &[u32]) -> Vec<u8> {
        let mut b = vec![0u8; 512 * 13];
        b[..8].copy_from_slice(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1]);
        let put = |b: &mut Vec<u8>, at: usize, v: u32| b[at..at + 4].copy_from_slice(&v.to_le_bytes());
        b[0x1E] = 9;
        put(&mut b, 0x30, 1); // the directory's first sector
        put(&mut b, 0x38, 4096); // the mini stream's cutoff (none here)
        put(&mut b, 0x44, 0xFFFF_FFFE);
        put(&mut b, 0x4C, 0); // the FAT in sector 0
        for i in 1..109 {
            put(&mut b, 0x4C + 4 * i, 0xFFFF_FFFF);
        }
        let fat = 512;
        for (i, v) in [0xFFFF_FFFD, 0xFFFF_FFFE].iter().chain(fat_from_2).enumerate() {
            put(&mut b, fat + 4 * i, *v);
        }
        for i in 2 + fat_from_2.len()..128 {
            put(&mut b, fat + 4 * i, 0xFFFF_FFFF);
        }
        let dir = 1024;
        b[dir..dir + 10].copy_from_slice(&[b'R', 0, b'o', 0, b'o', 0, b't', 0, 0, 0]);
        b[dir + 64] = 10;
        b[dir + 66] = 5;
        put(&mut b, dir + 116, 0xFFFF_FFFE);
        let e = dir + 128;
        b[e..e + 4].copy_from_slice(&[b'S', 0, 0, 0]);
        b[e + 64] = 4;
        b[e + 66] = 2;
        put(&mut b, e + 116, 2);
        put(&mut b, e + 120, S_LEN);
        b
    }

    /// The stream's chain through all ten sectors (2 to 11, then its end).
    const WHOLE: [u32; 10] = [3, 4, 5, 6, 7, 8, 9, 10, 11, 0xFFFF_FFFE];

    #[test]
    fn a_compound_file_is_read() {
        let s = streams(&compound(&WHOLE)).expect("read");
        assert_eq!(s.get("S").map(Vec::len), Some(S_LEN as usize));
    }

    /// Damaged or hostile files end the reading at once, without a loop, a large allocation or a
    /// long copy.
    #[test]
    fn damaged_compound_files_are_refused() {
        // A chain that ends before the stream's length, and one that loops back on itself.
        assert_eq!(streams(&compound(&[3, 0xFFFF_FFFE])), None);
        // (a loop within the stream's length copies no more than that length)
        let looped = streams(&compound(&[3, 2])).expect("read");
        assert_eq!(looped.get("S").map(Vec::len), Some(S_LEN as usize));
        // A mini stream's cutoff other than 4096.
        for cutoff in [0u32, 600, 4095, u32::MAX] {
            let mut b = compound(&WHOLE);
            b[0x38..0x3C].copy_from_slice(&cutoff.to_le_bytes());
            assert_eq!(streams(&b), None, "cutoff {cutoff}");
        }
        // A sector shift other than 9 or 12 (64 would overflow the shift).
        for shift in [0, 7, 13, 64, 0xFFFF] {
            let mut b = compound(&WHOLE);
            b[0x1E..0x20].copy_from_slice(&u16::to_le_bytes(shift));
            assert_eq!(streams(&b), None, "shift {shift}");
        }
        // More DIFAT sectors than the file holds.
        let mut b = compound(&WHOLE);
        b[0x48..0x4C].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(streams(&b), None);
        // A stream longer than the limit.
        let mut b = compound(&WHOLE);
        b[1024 + 128 + 120..1024 + 128 + 124].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(streams(&b), None);
        // A file larger than the limit, cut short, and nothing at all.
        let mut big = compound(&WHOLE);
        big.resize(MOST_BYTES + 1, 0);
        assert_eq!(streams(&big), None);
        assert_eq!(streams(&compound(&WHOLE)[..700]), None);
        assert_eq!(streams(&[]), None);
        assert_eq!(dest_list(&compound(&[3, 2])), None);
    }

    /// A file under the size limit whose directory holds many streams on one long chain (the
    /// whole file): only the sectors of each stream's own length are copied, so it is read at
    /// once (before, each entry copied the whole chain, a stream of length 0 included: about
    /// 131,000 entries times 16 MB). Too many entries refuse the file.
    #[test]
    fn many_empty_streams_on_a_long_chain_cost_nothing() {
        let put = |b: &mut Vec<u8>, at: usize, v: u32| b[at..at + 4].copy_from_slice(&v.to_le_bytes());
        // 4,000 sectors: the FAT in sector 0 to 31 (128 entries each), the directory from 32 on
        // (one chain to the end), every entry a stream of length 0 starting at sector 32.
        let sectors = 4000usize;
        let mut b = vec![0u8; 512 * (sectors + 1)];
        b[..8].copy_from_slice(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1]);
        b[0x1E] = 9;
        put(&mut b, 0x30, 32);
        put(&mut b, 0x38, 4096);
        put(&mut b, 0x44, 0xFFFF_FFFE);
        for i in 0..109 {
            put(&mut b, 0x4C + 4 * i, if i < 32 { i as u32 } else { 0xFFFF_FFFF });
        }
        let fat = |n: usize| 512 + 4 * n;
        for n in 0..32 {
            put(&mut b, fat(n), 0xFFFF_FFFD);
        }
        for n in 32..sectors {
            put(&mut b, fat(n), if n + 1 < sectors { n as u32 + 1 } else { 0xFFFF_FFFE });
        }
        let dir = |entries: usize, b: &mut Vec<u8>| {
            for k in 0..entries {
                let e = 512 * 33 + 128 * k;
                b[e + 66] = if k == 0 { 5 } else { 2 };
                put(b, e + 116, if k == 0 { 0xFFFF_FFFE } else { 32 });
                // Half of them a stream of the cutoff's length (in the FAT), half empty.
                put(b, e + 120, if k % 2 == 0 { 4096 } else { 0 });
            }
        };
        // Within the limit of entries (the directory's chain is longer, but its entries beyond
        // these are empty): read at once.
        let mut ok = b.clone();
        ok.truncate(512 * (32 + 1 + MOST_ENTRIES / 4));
        let mut ok_fat = ok.clone();
        put(&mut ok_fat, fat(32 + MOST_ENTRIES / 4 - 1), 0xFFFF_FFFE);
        dir(MOST_ENTRIES, &mut ok_fat);
        let began = std::time::Instant::now();
        let s = streams(&ok_fat).expect("read");
        assert!(began.elapsed() < std::time::Duration::from_secs(1), "{:?}", began.elapsed());
        assert!(s.values().all(|v| v.is_empty() || v.len() == 4096));
        // More entries than the limit: refused.
        dir(sectors - 32, &mut b);
        assert_eq!(streams(&b), None);
    }

    /// The lists of the programs on this PC (run by hand: `cargo test -p bevel95 destinations -- --ignored --nocapture`).
    #[test]
    #[ignore]
    fn this_pcs_lists_are_read() {
        let folder = recent_folder().unwrap();
        for entry in std::fs::read_dir(folder.join("CustomDestinations")).unwrap().flatten() {
            let list = custom_list(&std::fs::read(entry.path()).unwrap()).expect("a custom list");
            // Counts only: the items' names are the person's.
            println!("a custom list: {} items", items(Some(list), Vec::new()).len());
        }
        for entry in std::fs::read_dir(folder.join("AutomaticDestinations")).unwrap().flatten() {
            let recorded = dest_list(&std::fs::read(entry.path()).unwrap()).expect("a DestList");
            println!("a DestList: {} items, {} pinned", recorded.len(), recorded.iter().filter(|r| r.pin.is_some()).count());
        }
    }
}
