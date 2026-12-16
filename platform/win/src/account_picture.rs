//! The signed-in account's own picture, which the XP and 7 Start menus show in their user tile
//! (2026-12-09; their stock picture when there is none).
//!
//! Windows 10 and 11 name its files in HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\AccountPicture\
//! Users\<the account's SID>, one value a size (Image32 to Image1080, square pictures Windows made
//! from the one chosen). The 96 is read (else the next larger, else the largest smaller), on a
//! thread of its own (picture files are never read on the bar's thread: `picture_file`), and kept
//! cropped and fitted to 96 (`Icon::square`), the largest the tiles draw. A Start menu opening
//! takes what was read last and has the file looked at again (read again only when its name or
//! time changed): a picture changed meanwhile shows at the next opening.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::SystemTime;

use bevel_core::fb::Icon;
use windows_sys::Win32::System::Registry::HKEY_LOCAL_MACHINE;

/// The side the picture is kept at: the 7 tile's largest picture (its 128 frame's).
const SIDE: i32 = 96;

/// The picture's file, its time, and the picture read from it (`None`: the file could not be read).
type Read = (PathBuf, SystemTime, Option<Arc<Icon>>);

/// The picture as last read.
static LAST: Mutex<Option<Read>> = Mutex::new(None);
/// A reading is under way.
static READING: AtomicBool = AtomicBool::new(false);

/// The account's picture as last read (`None`: it has none, or it is not read yet), the file
/// looked at again meanwhile. Called at the start (so the first opening has it) and at each
/// Start menu opening.
pub fn get() -> Option<Arc<Icon>> {
    if !READING.swap(true, Ordering::SeqCst) {
        // Through the workers' helper (a panic there ends the program the panic rule's way).
        let spawned = bevel_winkit::worker::spawn("account picture", || {
            refresh();
            READING.store(false, Ordering::SeqCst);
        });
        if let Err(e) = spawned {
            crate::log::log(&format!("account picture: the thread could not start ({e})"));
            READING.store(false, Ordering::SeqCst);
        }
    }
    LAST.lock().ok()?.as_ref().and_then(|(.., icon)| icon.clone())
}

/// Reads the picture again if its file is another or has changed; forgets it when it has gone.
fn refresh() {
    let found = file().and_then(|path| Some((std::fs::metadata(&path).ok()?.modified().ok()?, path)));
    let Some((time, path)) = found else {
        if LAST.lock().is_ok_and(|mut last| last.take().is_some()) {
            crate::log::log("account picture: none any more (the Start menus show their stock picture)");
        }
        return;
    };
    if LAST.lock().is_ok_and(|last| last.as_ref().is_some_and(|(p, t, _)| *p == path && *t == time)) {
        return;
    }
    // Nothing of the file's name is logged (`pictures`).
    let read = crate::picture_file::load_file(&path).and_then(|bytes| crate::picture_file::read_owned_within(std::borrow::Cow::Owned(bytes), 4096));
    let icon = match read {
        Ok(p) => {
            crate::log::log(&format!("account picture: read ({}x{})", p.width, p.height));
            Some(Arc::new(Icon { width: p.width, height: p.height, pixels: p.pixels }.square(SIDE)))
        }
        Err(why) => {
            crate::log::log(&format!("account picture: not read ({why:?}); the Start menus show their stock picture"));
            None
        }
    };
    if let Ok(mut last) = LAST.lock() {
        *last = Some((path, time, icon));
    }
}

/// The file of the account's picture Windows names for the size nearest above 96.
fn file() -> Option<PathBuf> {
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    // SAFETY: the process's own pseudo handle, always valid.
    let sid = sid_string(&unsafe { crate::install::user_sid_of(GetCurrentProcess()) }?)?;
    file_for_sid(&sid)
}

/// The picture file Windows names for the account with this SID (read only).
fn file_for_sid(sid: &str) -> Option<PathBuf> {
    let key = format!("SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\AccountPicture\\Users\\{sid}");
    [96, 192, 208, 240, 424, 448, 1080, 64, 48, 40, 32]
        .iter()
        .find_map(|n| crate::quick_launch::reg_string(HKEY_LOCAL_MACHINE, &key, &format!("Image{n}")))
        .filter(|p| !p.is_empty())
        .map(PathBuf::from)
}

/// Another account's picture, for the logon screens' user list (lot 4): the
/// account's SID by `LookupAccountNameW` (documented), then the same picture
/// file Windows names for it, read only. `None` where the account or its
/// picture cannot be read: the screens draw their neutral silhouette then.
/// Read on the caller's thread: the file is one small square picture, and the
/// list is built when a screen opens, not on a tick.
pub fn for_user(name: &str) -> Option<Icon> {
    use windows_sys::Win32::Security::{LookupAccountNameW, SID_NAME_USE};
    let wide_name = crate::util::wide(name);
    let mut sid = [0u8; 68];
    let mut sid_len = sid.len() as u32;
    let mut domain = [0u16; 256];
    let mut domain_len = domain.len() as u32;
    let mut kind = SID_NAME_USE::default();
    // SAFETY: documented query with valid buffers and lengths.
    let ok = unsafe {
        LookupAccountNameW(
            std::ptr::null(),
            wide_name.as_ptr(),
            sid.as_mut_ptr().cast(),
            &mut sid_len,
            domain.as_mut_ptr(),
            &mut domain_len,
            &mut kind,
        )
    };
    if ok == 0 {
        return None;
    }
    let path = file_for_sid(&sid_string(&sid[..sid_len as usize])?)?;
    let bytes = crate::picture_file::load_file(&path).ok()?;
    let picture = crate::picture_file::read_owned_within(std::borrow::Cow::Owned(bytes), 4096).ok()?;
    Some(Icon { width: picture.width, height: picture.height, pixels: picture.pixels }.square(SIDE))
}

/// A SID's bytes as Windows writes it ("S-1-5-21-…-1001"): its revision, its authority (six
/// bytes, most significant first) and each sub-authority (four bytes, least significant first).
fn sid_string(b: &[u8]) -> Option<String> {
    let count = usize::from(*b.get(1)?);
    let subs = b.get(8..8 + 4 * count)?;
    let authority = b[2..8].iter().fold(0u64, |a, &x| a << 8 | u64::from(x));
    let mut s = format!("S-{}-{authority}", b[0]);
    for c in subs.chunks(4) {
        s += &format!("-{}", u32::from_le_bytes([c[0], c[1], c[2], c[3]]));
    }
    Some(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A user's SID (authority 5, five sub-authorities) and one cut short.
    #[test]
    fn a_sid_is_written_as_windows_writes_it() {
        let mut b = vec![1, 5, 0, 0, 0, 0, 0, 5];
        for n in [21u32, 1_111_111_111, 2_222_222_222, 3_333_333_333, 1001] {
            b.extend(n.to_le_bytes());
        }
        assert_eq!(sid_string(&b).as_deref(), Some("S-1-5-21-1111111111-2222222222-3333333333-1001"));
        assert_eq!(sid_string(&b[..20]), None);
    }
}
