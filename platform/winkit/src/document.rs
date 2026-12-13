//! Saving a person's document: Paint's pictures, Notepad's texts (and later a message saved by the
//! mail program). Bevel95's own settings and state files keep `state_file::write_whole`; a person's
//! file is more than its bytes, so it is written this way (the review of 2026-12-01, findings 4, 5,
//! 10 and 11; decisions.md, "Notepad", "Repairs after the review of 2026-12-01"):
//!
//! - The new bytes go into a temporary file beside the document first, flushed to the disk. Its
//!   name says what it is (`<name>.bevel95-save-<process>-<n>.tmp`), so a person who finds one
//!   left by a power cut knows it; such a leftover is cleared at a later save in that folder only
//!   when it was made more than a day ago (its creation time), the process that made it is gone
//!   and its document is there (only names of exactly that form are ever removed). A backup of an
//!   old document (`.bevel95-old-...tmp`) is never cleared by Bevel95 (the review of 2026-12-02,
//!   finding 2).
//! - A document that exists is replaced through Windows' own `ReplaceFileW`, which carries the old
//!   file's attributes (hidden, compressed), its permissions, its other streams, its object id, its
//!   encryption and its creation time over to the new one. The old file is first moved to a backup
//!   name of the same kind (`.bevel95-old-...tmp`), so that every failure Windows can report leaves
//!   the old file or the new one under the document's name; the backup is deleted after. The one
//!   case Windows documents where neither is (1177, and both moves back refused) keeps both copies
//!   beside the name and says so (`Refusal::Parted`). Only where `ReplaceFileW` is not offered (some network servers) is the new file
//!   moved over the old one, as Bevel95's own files are.
//! - A new document is moved into place without replacing anything (a file that appeared
//!   meanwhile is never written over).
//! - Never written in place: a document with more than one name (hard link) cannot be replaced
//!   without parting it from its other names, and writing it in place could leave it short after
//!   a power cut, so it is refused with a plain message (Save As writes another file). A read-only
//!   document is refused too.
//! - Every call takes the long-path form (`\\?\`), so a path longer than 260 characters saves.
//! - Names Windows cannot keep (a name ending in a dot or a space, CON, PRN, AUX, NUL, COM1..9,
//!   LPT1..9 with or without an extension) are refused before anything is written.
//! - Nothing of a file's name or path is logged.

use std::ffi::OsStr;
use std::io::{self, Write};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use windows_sys::Win32::Storage::FileSystem::{
    BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, MoveFileExW,
    REPLACEFILE_IGNORE_ACL_ERRORS, REPLACEFILE_IGNORE_MERGE_ERRORS, ReplaceFileW,
};

use crate::log::log;

/// Why a document was not saved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The file is read-only.
    ReadOnly,
    /// The file has more than one name (hard links): never written in place.
    SeveralNames,
    /// A name Windows cannot keep (ends in a dot or a space, or is a device's name).
    BadName,
    /// Writing or replacing failed: Windows' error number. The document is as it was.
    Failed(Option<i32>),
    /// Windows moved the old document aside and then could neither put the new words in its place
    /// nor the old copy back (ReplaceFileW's 1177, then both moves refused): the document's name
    /// holds nothing now. Both copies are kept beside it under these file names: the old document
    /// (`old`) and the new words (`new`). Never cleared by Bevel95 (the review of 2026-12-02,
    /// finding 2).
    Parted { old: String, new: String },
}

impl Refusal {
    /// What to tell the person about a `Parted` save (the words are true in that state only).
    pub fn parted_words(name: &str, old: &str, new: &str) -> String {
        format!(
            "Saving '{name}' went wrong part way, and nothing is under that name now. Both copies are kept beside it: your earlier version as '{old}' and the new one as '{new}'. Rename the one you want back to '{name}'."
        )
    }
}

impl Refusal {
    fn of(e: &io::Error) -> Refusal {
        Refusal::Failed(e.raw_os_error())
    }
}

/// A leftover of a save is cleared at the next save in its folder once it is this old.
const LEFTOVER_AGE: Duration = Duration::from_secs(24 * 60 * 60);
const SAVE_MARK: &str = ".bevel95-save-";
const OLD_MARK: &str = ".bevel95-old-";

/// Whether Windows cannot keep `path`'s file name: empty, ending in a dot or a space, holding a
/// character no file name may hold, or a device's name (CON, PRN, AUX, NUL, COM1..9, LPT1..9,
/// with any extension).
pub fn bad_name(path: &str) -> bool {
    let name = path.rsplit(['\\', '/']).next().unwrap_or(path);
    if name.is_empty() || name.ends_with('.') || name.ends_with(' ') {
        return true;
    }
    if name.chars().any(|c| (c as u32) < 32 || "<>:\"|?*".contains(c)) {
        return true;
    }
    let stem = name.split('.').next().unwrap_or(name).trim_end().to_ascii_uppercase();
    matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.as_bytes()[3].is_ascii_digit()
            && stem.as_bytes()[3] != b'0')
}

/// The long-path form of `path` (`\\?\C:\...`, `\\?\UNC\server\share\...`), made whole first.
pub fn verbatim(path: &Path) -> io::Result<PathBuf> {
    let whole = std::path::absolute(path)?;
    let s = whole.as_os_str().to_string_lossy();
    if s.starts_with(r"\\?\") {
        return Ok(whole);
    }
    if let Some(rest) = s.strip_prefix(r"\\") {
        if whole.to_str().is_none() {
            return Err(io::Error::other("a path that is not text"));
        }
        return Ok(PathBuf::from(format!(r"\\?\UNC\{rest}")));
    }
    let mut v = std::ffi::OsString::from(r"\\?\");
    v.push(whole.as_os_str());
    Ok(PathBuf::from(v))
}

fn wide(p: &Path) -> Vec<u16> {
    p.as_os_str().encode_wide().chain([0]).collect()
}

/// A file as found: its size, last change, and identity (the volume and the file's own number):
/// Notepad compares it before a save (the review's finding 9).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Identity {
    pub len: u64,
    pub written: u64,
    pub volume: u32,
    pub index: u64,
    pub links: u32,
}

/// The identity of an open file, from its handle.
pub fn identity_of(file: &std::fs::File) -> Option<Identity> {
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: an open file's handle and a correctly sized out-struct.
    let ok = unsafe { GetFileInformationByHandle(file.as_raw_handle() as _, &mut info) } != 0;
    ok.then(|| Identity {
        len: (u64::from(info.nFileSizeHigh) << 32) | u64::from(info.nFileSizeLow),
        written: (u64::from(info.ftLastWriteTime.dwHighDateTime) << 32) | u64::from(info.ftLastWriteTime.dwLowDateTime),
        volume: info.dwVolumeSerialNumber,
        index: (u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow),
        links: info.nNumberOfLinks,
    })
}

/// The identity of the file at `path` (opened for reading only, every kind of sharing allowed).
pub fn identity(path: &Path) -> Option<Identity> {
    let file = std::fs::File::open(verbatim(path).ok()?).ok()?;
    identity_of(&file)
}

impl Identity {
    /// The same version of the same file: the same file (volume, number), size and last change.
    pub fn same_version(&self, other: &Identity) -> bool {
        (self.len, self.written, self.volume, self.index) == (other.len, other.written, other.volume, other.index)
    }
}

/// The version a replace moved aside, compared with the one the save expected (`aside_is`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Aside {
    Expected,
    /// Proven another: kept beside the name.
    Changed,
    /// It could not be read just now: never claimed as a change.
    CannotTell,
}

/// The moved-aside version `aside` (its identity, and whether its volume keeps file numbers
/// stable; None: it could not be read) against the `expected` one. Only a volume that keeps them
/// (FILE_SUPPORTS_OPEN_BY_FILE_ID: NTFS, ReFS) has its file number compared: on FAT and exFAT (USB
/// sticks, SD cards) the number is the directory entry's place, which the rename aside changes, so
/// there size and time of last change decide (a review of round 1 of the repairs after an outside
/// review of 2026-12-12: every save of an existing file there kept a copy and said it was changed).
fn aside_is(expected: &Identity, aside: Option<(Identity, bool)>) -> Aside {
    let Some((a, stable_ids)) = aside else { return Aside::CannotTell };
    let same = (a.len, a.written) == (expected.len, expected.written) && (!stable_ids || (a.volume, a.index) == (expected.volume, expected.index));
    if same { Aside::Expected } else { Aside::Changed }
}

/// FILE_SUPPORTS_OPEN_BY_FILE_ID (windows-sys has it under System::SystemServices).
const SUPPORTS_FILE_IDS: u32 = 0x0100_0000;

/// The moved-aside file's identity and whether its volume keeps file numbers stable; tried a few
/// times (an antivirus may hold it a moment); None when it cannot be read.
fn read_aside(path: &Path) -> Option<(Identity, bool)> {
    for i in 0..5 {
        if i > 0 {
            std::thread::sleep(Duration::from_millis(40));
        }
        let Ok(file) = verbatim(path).and_then(std::fs::File::open) else { continue };
        let Some(id) = identity_of(&file) else { continue };
        let mut flags = 0u32;
        // SAFETY: an open file's handle; only the flags are asked for.
        let ok = unsafe {
            windows_sys::Win32::Storage::FileSystem::GetVolumeInformationByHandleW(
                file.as_raw_handle() as _,
                std::ptr::null_mut(),
                0,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                &mut flags,
                std::ptr::null_mut(),
                0,
            )
        } != 0;
        // Flags that cannot be read: the number is not trusted (size and time decide).
        return Some((id, ok && flags & SUPPORTS_FILE_IDS != 0));
    }
    None
}

/// What a save that expects a version of the file found (`write_document_expecting`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Commit {
    /// Saved; the identity of the file as saved, read back under the save's lock (None: it could
    /// not be read back).
    Saved(Option<Identity>),
    /// Saved, but the file it replaced was not the version expected: another program changed it
    /// at the last moment. That version is kept beside the name as `kept` (never cleared by
    /// Bevel95), so nothing is lost; the person is to be told.
    SavedBesideAChange { kept: String, stamp: Option<Identity> },
    /// The file is no longer the version expected (changed or gone): nothing was written.
    Changed,
    /// Whether it changed cannot be told now (it cannot be read, or another save of it still
    /// runs): nothing was written.
    Unknown,
    /// Refused or failed (`Refusal`); the document is as it was, or both copies are kept.
    Refused(Refusal),
    /// The name was chosen as a NEW file, and another program made a file of that name since:
    /// nothing was written over it (`write_chosen`).
    Appeared,
}

/// What a Save As window's chosen name held right after the window closed (read on that window's
/// own thread, `look_at_chosen`): the ground for the write (`write_chosen`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chosen {
    /// No file of that name: the save may only make a new one.
    New,
    /// This file, which the person agreed to replace (Windows' Save As window asked).
    Existing(Identity),
    /// Something is there that cannot be read just now.
    CannotTell,
}

/// What is at `path` now, for `write_chosen`.
pub fn look_at_chosen(path: &Path) -> Chosen {
    if let Some(i) = identity(path) {
        return Chosen::Existing(i);
    }
    match verbatim(path).and_then(std::fs::symlink_metadata) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Chosen::New,
        _ => Chosen::CannotTell,
    }
}

/// Save As's write (Notepad, Paint's Save As and Copy To; an outside review of 2026-12-12, fifth
/// round, item 3: the Save As window asks about a file that exists while it is open, but a file
/// another program made after it closed was replaced without a word). A name chosen as new is
/// written only as a new file, under the save's lock: a file there now is never written over
/// (`Commit::Appeared`); an existing file only while it is still the version the person agreed to
/// replace (`write_document_expecting`: else `Commit::Changed`); one that could not be read is
/// not written (`Commit::Unknown`).
pub fn write_chosen(path: &Path, bytes: &[u8], chosen: Chosen) -> Commit {
    match chosen {
        Chosen::Existing(expected) => write_document_expecting(path, bytes, expected),
        Chosen::CannotTell => Commit::Unknown,
        Chosen::New => {
            let Ok(target) = verbatim(path) else { return Commit::Refused(Refusal::Failed(None)) };
            let Some(_lock) = SaveLock::take(&target, SAVE_LOCK_WAIT) else {
                log("a save waited too long for another save of the same file; nothing was written");
                return Commit::Unknown;
            };
            match write_whole_document(path, bytes, None, true) {
                Ok(_) => Commit::Saved(read_back(path)),
                Err(Refusal::Failed(Some(ERROR_FILE_EXISTS | ERROR_ALREADY_EXISTS))) => {
                    log("a file chosen as new in Save As was made by another program meanwhile; it was not written over");
                    Commit::Appeared
                }
                Err(r) => Commit::Refused(r),
            }
        }
    }
}

/// Windows' "the file exists" (a new document found something at its name) and MoveFileExW's "a
/// file of that name already exists".
const ERROR_FILE_EXISTS: i32 = 80;
const ERROR_ALREADY_EXISTS: i32 = 183;

/// How long a save waits for another save of the same file (any Bevel95 program's) to finish.
const SAVE_LOCK_WAIT: u32 = 20_000;

/// A save's lock on one file, across all of Bevel95's programs (two Notepads saving the same
/// file take turns), released when dropped.
struct SaveLock(windows_sys::Win32::Foundation::HANDLE);

impl SaveLock {
    /// The lock for `target` (its long-path form, case ignored), waited for at most `wait` ms. None
    /// when it was not had in time or Windows refused it.
    fn take(target: &Path, wait: u32) -> Option<SaveLock> {
        use windows_sys::Win32::Foundation::{WAIT_ABANDONED, WAIT_OBJECT_0};
        use windows_sys::Win32::System::Threading::{CreateMutexW, WaitForSingleObject};
        // FNV-1a of the name, lower case: the lock's name holds no part of the path.
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for unit in target.as_os_str().to_string_lossy().to_lowercase().encode_utf16() {
            h ^= u64::from(unit);
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
        let name: Vec<u16> = format!("Local\\Bevel95.Saving.{h:016x}").encode_utf16().chain([0]).collect();
        // SAFETY: a null-terminated name; the handle is closed by `Drop` (or below when not had).
        unsafe {
            let m = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
            if m.is_null() {
                crate::log::log_win32("CreateMutexW(a save's lock)");
                return None;
            }
            match WaitForSingleObject(m, wait) {
                WAIT_OBJECT_0 | WAIT_ABANDONED => Some(SaveLock(m)),
                _ => {
                    windows_sys::Win32::Foundation::CloseHandle(m);
                    None
                }
            }
        }
    }
}

impl Drop for SaveLock {
    fn drop(&mut self) {
        // SAFETY: the mutex this lock holds, released and closed once.
        unsafe {
            windows_sys::Win32::System::Threading::ReleaseMutex(self.0);
            windows_sys::Win32::Foundation::CloseHandle(self.0);
        }
    }
}

/// Writes `bytes` as the whole of the person's document at `path` (the module's rules). On every
/// refusal or failure the document is as it was.
pub fn write_document(path: &Path, bytes: &[u8]) -> Result<(), Refusal> {
    write_whole_document(path, bytes, None, false).map(|_| ())
}

/// `write_document` for a file that must still be the version `expected` (Notepad's Save: an
/// outside review of 2026-12-12, finding 10: two Notepads saving the same file could both pass
/// their check and the second write over the first's words). Every save of a file through here
/// takes turns with every other (a lock across Bevel95's programs); the version is compared under
/// that lock, right before the file is written; and the version ReplaceFileW moved aside is
/// compared again after: a version changed by another program at the very last moment is kept
/// beside the name (`Commit::SavedBesideAChange`), never deleted. The identity returned is read
/// back under the lock, the version actually saved.
pub fn write_document_expecting(path: &Path, bytes: &[u8], expected: Identity) -> Commit {
    let Ok(target) = verbatim(path) else { return Commit::Refused(Refusal::Failed(None)) };
    let Some(_lock) = SaveLock::take(&target, SAVE_LOCK_WAIT) else {
        log("a save waited too long for another save of the same file; nothing was written");
        return Commit::Unknown;
    };
    match identity(path) {
        Some(now) if now.same_version(&expected) => {}
        Some(_) => return Commit::Changed,
        None if path.exists() => return Commit::Unknown,
        None => return Commit::Changed,
    }
    match write_whole_document(path, bytes, Some(expected), false) {
        Ok(None) => Commit::Saved(read_back(path)),
        Ok(Some(kept)) => Commit::SavedBesideAChange { kept, stamp: read_back(path) },
        Err(r) => Commit::Refused(r),
    }
}

/// The saved file's identity; an antivirus may hold the new file for a moment.
fn read_back(path: &Path) -> Option<Identity> {
    for _ in 0..5 {
        if let Some(i) = identity(path) {
            return Some(i);
        }
        std::thread::sleep(Duration::from_millis(40));
    }
    identity(path)
}

/// `write_document`; with `expected`, the version moved aside by the replace is kept when it is not
/// that one (its file name is returned). With `new_only` a file found at the name is never
/// replaced: `Refusal::Failed(Some(ERROR_FILE_EXISTS))` (one made after this look is refused by
/// `move_new` itself, ERROR_ALREADY_EXISTS).
fn write_whole_document(path: &Path, bytes: &[u8], expected: Option<Identity>, new_only: bool) -> Result<Option<String>, Refusal> {
    if crate::log::not_known() {
        return Err(Refusal::Failed(None));
    }
    if bad_name(&path.to_string_lossy()) {
        return Err(Refusal::BadName);
    }
    let mut target = verbatim(path).map_err(|e| Refusal::of(&e))?;
    if new_only {
        match std::fs::symlink_metadata(&target) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Ok(_) => return Err(Refusal::Failed(Some(ERROR_FILE_EXISTS))),
            Err(e) => return Err(Refusal::of(&e)),
        }
    }
    // A symbolic link stays a link: the file it points at gets the bytes.
    if std::fs::symlink_metadata(&target).is_ok_and(|m| m.file_type().is_symlink()) {
        target = std::fs::canonicalize(&target).map_err(|e| Refusal::of(&e))?;
    }
    let exists = match std::fs::metadata(&target) {
        Ok(m) if m.is_dir() => return Err(Refusal::Failed(Some(5))),
        Ok(m) => {
            if m.permissions().readonly() {
                return Err(Refusal::ReadOnly);
            }
            let file = std::fs::File::open(&target).map_err(|e| Refusal::of(&e))?;
            if identity_of(&file).is_some_and(|i| i.links > 1) {
                return Err(Refusal::SeveralNames);
            }
            true
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => false,
        Err(e) => return Err(Refusal::of(&e)),
    };
    let dir = target.parent().map(Path::to_path_buf).ok_or(Refusal::Failed(None))?;
    clear_leftovers(&dir, LEFTOVER_AGE);
    let name = target.file_name().unwrap_or(OsStr::new("document")).to_string_lossy().into_owned();
    // At most 100 characters of the name: a name near Windows' 255 stays within it.
    let short: String = name.chars().take(100).collect();
    let (temp, mut file) = new_temp(&dir, &short, SAVE_MARK).map_err(|e| Refusal::of(&e))?;
    let written = file.write_all(bytes).and_then(|()| file.sync_all());
    drop(file);
    if let Err(e) = written {
        remove_or_say(&temp);
        return Err(Refusal::of(&e));
    }
    let result = if exists { replace(&target, &temp, &dir, &short, &Windows, expected) } else { move_new(&temp, &target).map(|()| None) };
    // The new words are kept when they are the only copy of them left (`Parted`).
    if matches!(result, Err(Refusal::Failed(_) | Refusal::ReadOnly | Refusal::SeveralNames | Refusal::BadName)) {
        remove_or_say(&temp);
    }
    result
}

/// What `replace` asks of Windows: the real calls, or a test's (`tests::Script`), so that every
/// failure branch can be tried without a disk that fails.
trait Calls {
    /// ReplaceFileW: Ok, or Windows' error number.
    fn replace_file(&self, target: &[u16], temp: &[u16], backup: &[u16]) -> Result<(), i32>;
    /// MoveFileExW without replacing anything.
    fn move_new(&self, from: &[u16], to: &[u16]) -> bool;
    /// The moved-aside version's identity (`read_aside`).
    fn read_aside(&self, path: &Path) -> Option<(Identity, bool)> {
        read_aside(path)
    }
}

struct Windows;

impl Calls for Windows {
    fn replace_file(&self, target: &[u16], temp: &[u16], backup: &[u16]) -> Result<(), i32> {
        // SAFETY: three NUL-terminated paths that live through the call.
        let ok = unsafe {
            ReplaceFileW(
                target.as_ptr(),
                temp.as_ptr(),
                backup.as_ptr(),
                REPLACEFILE_IGNORE_MERGE_ERRORS | REPLACEFILE_IGNORE_ACL_ERRORS,
                std::ptr::null(),
                std::ptr::null(),
            )
        } != 0;
        if ok { Ok(()) } else { Err(io::Error::last_os_error().raw_os_error().unwrap_or(0)) }
    }
    fn move_new(&self, from: &[u16], to: &[u16]) -> bool {
        // SAFETY: two NUL-terminated paths that live through the call.
        unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), MOVEFILE_WRITE_THROUGH) != 0 }
    }
}

static SERIAL: AtomicU32 = AtomicU32::new(0);

/// A temporary file of this process beside the document: `<short><mark><pid>-<n>.tmp`.
fn new_temp(dir: &Path, short: &str, mark: &str) -> io::Result<(PathBuf, std::fs::File)> {
    loop {
        let path = dir.join(temp_name(short, mark));
        match std::fs::File::create_new(&path) {
            Ok(file) => return Ok((path, file)),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
}

fn temp_name(short: &str, mark: &str) -> String {
    let n = SERIAL.fetch_add(1, Ordering::Relaxed);
    format!("{short}{mark}{}-{n}.tmp", std::process::id())
}

/// Removes a temporary file of this save; one that cannot go is left under its plain name (and
/// cleared at a later save in that folder) and the log says so (without its name).
fn remove_or_say(path: &Path) {
    if path.exists() && std::fs::remove_file(path).is_err() {
        log("a temporary file of a save could not be removed; it is cleared at a later save in that folder");
    }
}

/// How often, and how far apart, a replace is tried again while another program has the file
/// open just now (an antivirus scan, a backup).
const TRIES: u32 = 25;
const PAUSE: Duration = Duration::from_millis(20);

/// The existing `target` replaced by `temp` through `ReplaceFileW` (the old file moved to a backup
/// name first, deleted after); `MoveFileExW` only where ReplaceFileW is not offered. With
/// `expected`, the backup is deleted only when it is that version; another is kept and its file name
/// returned (`write_document_expecting`).
fn replace(target: &Path, temp: &Path, dir: &Path, short: &str, calls: &dyn Calls, expected: Option<Identity>) -> Result<Option<String>, Refusal> {
    let backup = dir.join(temp_name(short, OLD_MARK));
    let (w_target, w_temp, w_backup) = (wide(target), wide(temp), wide(&backup));
    let mut tries = 0;
    loop {
        let code = match calls.replace_file(&w_target, &w_temp, &w_backup) {
            Ok(()) => {
                match expected.map(|e| aside_is(&e, calls.read_aside(&backup))) {
                    Some(Aside::Changed) if backup.exists() => {
                        log("a save found the file changed by another program at the last moment; that version is kept beside it (.bevel95-old-...tmp)");
                        return Ok(Some(backup.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()));
                    }
                    // Not proven changed and not proven the same (a review of round 2 of the repairs
                    // after an outside review of 2026-12-12: it was deleted): no claim of a change,
                    // and no deletion either. It stays beside the document under its `-old-` name,
                    // which Bevel95 never clears; the person sees nothing, the log says so without
                    // the name (the log's rule).
                    Some(Aside::CannotTell) => {
                        log("a save could not read the version it moved aside just now; it is not counted as changed, and it is kept beside the document (.bevel95-old-...tmp)");
                        return Ok(None);
                    }
                    _ => {}
                }
                remove_or_say(&backup);
                return Ok(None);
            }
            Err(code) => code,
        };
        match code {
            // Open just now in another program: again in a moment.
            5 | 32 if tries < TRIES => {
                tries += 1;
                std::thread::sleep(PAUSE);
            }
            // ERROR_INVALID_FUNCTION, ERROR_NOT_SUPPORTED: the file system offers no replace (the
            // version was compared just before, under the save's lock).
            1 | 50 => {
                return move_over(temp, target).map(|()| None);
            }
            // ERROR_UNABLE_TO_MOVE_REPLACEMENT_2: the old file is under the backup name, the new one
            // under its temporary name: the old one goes back. If it cannot (another program made a
            // file of that name meanwhile, or the name is held), the new words go into the name
            // instead (then the save is done and the old copy stays beside it under its backup
            // name); if neither can, both are kept and the person is told both names (the review
            // of 2026-12-02, finding 2).
            1177 => {
                if calls.move_new(&w_backup, &w_target) {
                    return Err(Refusal::Failed(Some(1177)));
                }
                if calls.move_new(&w_temp, &w_target) {
                    log("a save could not put the old file back; the new words went under the name, the old copy is kept beside it (.bevel95-old-...tmp)");
                    return Ok(None);
                }
                log("a save could put neither the old file back nor the new one in place; both are kept beside the name");
                let name = |p: &Path| p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                return Err(Refusal::Parted { old: name(&backup), new: name(temp) });
            }
            // ERROR_UNABLE_TO_REMOVE_REPLACED, ERROR_UNABLE_TO_MOVE_REPLACEMENT (with a backup name
            // both files keep their names) and every other failure: the document is as it was.
            code => return Err(Refusal::Failed(Some(code))),
        }
    }
}

/// The new file moved over the old one (where ReplaceFileW is not offered).
fn move_over(temp: &Path, target: &Path) -> Result<(), Refusal> {
    // SAFETY: two NUL-terminated paths that live through the call.
    if unsafe { MoveFileExW(wide(temp).as_ptr(), wide(target).as_ptr(), MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH) } != 0 {
        return Ok(());
    }
    Err(Refusal::of(&io::Error::last_os_error()))
}

/// A new document moved into place; a file that appeared meanwhile is never written over.
fn move_new(temp: &Path, target: &Path) -> Result<(), Refusal> {
    // SAFETY: two NUL-terminated paths that live through the call.
    if unsafe { MoveFileExW(wide(temp).as_ptr(), wide(target).as_ptr(), MOVEFILE_WRITE_THROUGH) } != 0 {
        return Ok(());
    }
    Err(Refusal::of(&io::Error::last_os_error()))
}

/// Whether `name` is a temporary name of a document's save: `<name>.bevel95-save-<n>-<n>.tmp` or
/// `<name>.bevel95-old-<n>-<n>.tmp`.
fn is_leftover(name: &str) -> bool {
    let Some(rest) = name.strip_suffix(".tmp") else { return false };
    let Some(at) = rest.rfind(SAVE_MARK).map(|i| i + SAVE_MARK.len()).or_else(|| rest.rfind(OLD_MARK).map(|i| i + OLD_MARK.len())) else {
        return false;
    };
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let mut parts = rest[at..].split('-');
    matches!((parts.next(), parts.next(), parts.next()), (Some(p), Some(n), None) if digits(p) && digits(n))
}

/// Whether a leftover `name` may go (the review of 2026-12-02, finding 2): only a `-save-` name
/// (a copy of new words that never reached their document), never an `-old-` one (a person's old
/// document moved aside: Bevel95 never clears it); only when the process that made it is gone,
/// and only while the document it belongs to is there (so it is not the only copy left).
fn may_clear(name: &str, dir: &Path, alive: &dyn Fn(u32) -> bool) -> bool {
    if !is_leftover(name) {
        return false;
    }
    let Some(at) = name.rfind(SAVE_MARK) else { return false };
    let document = &name[..at];
    let pid = name[at + SAVE_MARK.len()..].split('-').next().and_then(|p| p.parse::<u32>().ok());
    // A name cut at 100 characters names no document for certain: kept.
    pid.is_some_and(|pid| !alive(pid)) && document.chars().count() < 100 && dir.join(document).is_file()
}

/// Whether process `pid` runs now.
fn process_alive(pid: u32) -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, STILL_ACTIVE};
    use windows_sys::Win32::System::Threading::{GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
    if pid == std::process::id() {
        return true;
    }
    // SAFETY: a plain query; the handle is closed below.
    let h = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if h.is_null() {
        // Gone, or not ours to ask (access denied: it runs). Only "no such process" counts as gone.
        return io::Error::last_os_error().raw_os_error() != Some(87);
    }
    let mut code = 0u32;
    // SAFETY: a handle opened above and a valid out-pointer.
    let ok = unsafe { GetExitCodeProcess(h, &mut code) } != 0;
    // SAFETY: the handle opened above.
    unsafe { CloseHandle(h) };
    !ok || code == STILL_ACTIVE as u32
}

/// Clears the leftovers of earlier saves in `dir` that `may_clear` lets go and that were made at
/// least `age` ago (their creation time: a rename keeps the last-write time of what it moved).
/// Returns how many went.
fn clear_leftovers(dir: &Path, age: Duration) -> usize {
    clear_leftovers_with(dir, age, &process_alive)
}

fn clear_leftovers_with(dir: &Path, age: Duration, alive: &dyn Fn(u32) -> bool) -> usize {
    let Ok(entries) = std::fs::read_dir(dir) else { return 0 };
    let mut cleared = 0;
    for entry in entries.flatten() {
        if !may_clear(&entry.file_name().to_string_lossy(), dir, alive) {
            continue;
        }
        let Ok(meta) = entry.path().symlink_metadata() else { continue };
        let old = meta.created().ok().and_then(|t| t.elapsed().ok()).is_some_and(|e| e >= age);
        if meta.is_file() && old && std::fs::remove_file(entry.path()).is_ok() {
            cleared += 1;
        }
    }
    if cleared > 0 {
        log(&format!("cleared {cleared} leftover temporary file(s) of an earlier save beside a document"));
    }
    cleared
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use windows_sys::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_HIDDEN, GetFileAttributesW, SetFileAttributesW};

    /// The version a replace moved aside (a review of round 1 of the repairs after an outside
    /// review of 2026-12-12): on FAT and exFAT the rename aside gives the old file another number,
    /// so there only size and time decide; on NTFS and ReFS the number counts too; a version that
    /// cannot be read just now is never claimed as changed. No FAT volume can be made here without
    /// elevation: the volume's kind is the input.
    #[test]
    fn the_version_moved_aside_is_judged_by_what_its_volume_keeps() {
        let expected = Identity { len: 10, written: 500, volume: 7, index: 41, links: 1 };
        let renumbered = Identity { index: 99, ..expected };
        assert_eq!(aside_is(&expected, Some((renumbered, false))), Aside::Expected, "FAT: a new number alone is no change");
        assert_eq!(aside_is(&expected, Some((renumbered, true))), Aside::Changed, "NTFS: another file");
        assert_eq!(aside_is(&expected, Some((expected, true))), Aside::Expected);
        for stable in [false, true] {
            assert_eq!(aside_is(&expected, Some((Identity { written: 501, ..expected }, stable))), Aside::Changed, "written again");
            assert_eq!(aside_is(&expected, Some((Identity { len: 11, ..renumbered }, stable))), Aside::Changed, "another size");
        }
        assert_eq!(aside_is(&expected, None), Aside::CannotTell, "not readable just now: no claim");
        // This disk (the scratch folder's) answers its kind; a file of it is read with its flags.
        let dir = std::env::temp_dir().join(format!("bevel95-aside-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let f = dir.join("aside.bin");
        fs::write(&f, b"x").unwrap();
        assert!(read_aside(&f).is_some());
        assert!(read_aside(&dir.join("none.bin")).is_none());
        let _ = fs::remove_dir_all(&dir);
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("bevel95-document-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn names(dir: &Path) -> Vec<String> {
        let mut v: Vec<String> = fs::read_dir(dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        v.sort();
        v
    }

    #[test]
    fn a_new_document_and_a_replaced_one() {
        let dir = scratch("plain");
        let p = dir.join("note.text");
        write_document(&p, b"one").unwrap();
        assert_eq!(fs::read(&p).unwrap(), b"one");
        write_document(&p, b"two, longer").unwrap();
        assert_eq!(fs::read(&p).unwrap(), b"two, longer");
        assert_eq!(names(&dir), vec!["note.text"], "no temporary or backup file is left");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn hidden_and_a_second_stream_are_kept() {
        let dir = scratch("kept");
        let p = dir.join("secret.text");
        fs::write(&p, b"old").unwrap();
        let stream = PathBuf::from(format!("{}:tag", p.display()));
        fs::write(&stream, b"kept").unwrap();
        let w = wide(&p);
        // SAFETY: a NUL-terminated path of the test's own file.
        assert!(unsafe { SetFileAttributesW(w.as_ptr(), FILE_ATTRIBUTE_HIDDEN) } != 0);
        write_document(&p, b"new").unwrap();
        assert_eq!(fs::read(&p).unwrap(), b"new");
        // SAFETY: as above.
        assert!(unsafe { GetFileAttributesW(w.as_ptr()) } & FILE_ATTRIBUTE_HIDDEN != 0, "still hidden");
        assert_eq!(fs::read(&stream).unwrap(), b"kept", "the other stream came over");
        // SAFETY: as above (so the folder can go).
        unsafe { SetFileAttributesW(w.as_ptr(), 0x80) };
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn read_only_several_names_and_a_held_file_are_refused_unchanged() {
        let dir = scratch("refused");
        let ro = dir.join("ro.text");
        fs::write(&ro, b"keep").unwrap();
        let mut perm = fs::metadata(&ro).unwrap().permissions();
        perm.set_readonly(true);
        fs::set_permissions(&ro, perm.clone()).unwrap();
        assert_eq!(write_document(&ro, b"x"), Err(Refusal::ReadOnly));
        assert_eq!(fs::read(&ro).unwrap(), b"keep");
        #[allow(clippy::permissions_set_readonly_false)]
        perm.set_readonly(false);
        fs::set_permissions(&ro, perm).unwrap();

        let a = dir.join("a.text");
        fs::write(&a, b"linked").unwrap();
        fs::hard_link(&a, dir.join("b.text")).unwrap();
        assert_eq!(write_document(&a, b"x"), Err(Refusal::SeveralNames));
        assert_eq!(fs::read(&a).unwrap(), b"linked");
        assert_eq!(fs::read(dir.join("b.text")).unwrap(), b"linked");

        let held = dir.join("held.text");
        fs::write(&held, b"held").unwrap();
        {
            use std::os::windows::fs::OpenOptionsExt;
            let _h = fs::OpenOptions::new().read(true).share_mode(0).open(&held).unwrap();
            assert!(matches!(write_document(&held, b"x"), Err(Refusal::Failed(_))));
        }
        assert_eq!(fs::read(&held).unwrap(), b"held");
        assert_eq!(names(&dir), vec!["a.text", "b.text", "held.text", "ro.text"], "no temporary file is left");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_long_path_saves() {
        let dir = scratch("long");
        let mut deep = verbatim(&dir).unwrap();
        for _ in 0..6 {
            deep.push("a-folder-name-of-forty-characters-long-x");
        }
        fs::create_dir_all(&deep).unwrap();
        let p = deep.join("note.text");
        assert!(p.as_os_str().len() > 260);
        write_document(&p, b"first").unwrap();
        write_document(&p, b"second").unwrap();
        assert_eq!(fs::read(&p).unwrap(), b"second");
        let _ = fs::remove_dir_all(verbatim(&dir).unwrap());
    }

    #[test]
    fn names_windows_cannot_keep_are_refused() {
        for bad in ["C:\\x\\cat.", "C:\\x\\cat ", "C:\\x\\CON", "C:\\x\\nul.text", "C:\\x\\com1.bmp", "C:\\x\\LPT9", "C:\\x\\a?b"] {
            assert!(bad_name(bad), "{bad}");
        }
        for good in ["C:\\x\\cat.bmp", "C:\\x\\.drawing", "C:\\x\\console.text", "C:\\x\\com0.text", "C:\\x\\COM10"] {
            assert!(!bad_name(good), "{good}");
        }
        let dir = scratch("bad");
        assert_eq!(write_document(&dir.join("cat."), b"x"), Err(Refusal::BadName));
        assert!(names(&dir).is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn only_old_leftovers_of_exactly_that_form_are_cleared() {
        assert!(is_leftover("note.txt.bevel95-save-123-4.tmp"));
        assert!(is_leftover("note.txt.bevel95-old-1-0.tmp"));
        for not in ["note.text", "note.txt.123.4.tmp", "x.bevel95-save-1-2-3.tmp", "x.bevel95-save--2.tmp", "x.bevel95-save-1-2.text"] {
            assert!(!is_leftover(not), "{not}");
        }
        let dir = scratch("leftovers");
        let gone = |_: u32| false;
        fs::write(dir.join("note.text"), b"the document").unwrap();
        fs::write(dir.join("note.text.bevel95-save-1-1.tmp"), b"x").unwrap();
        // An old document moved aside, with an old date of its own: never cleared (finding 2).
        fs::write(dir.join("note.text.bevel95-old-1-2.tmp"), b"old").unwrap();
        let old = fs::OpenOptions::new().write(true).open(dir.join("note.text.bevel95-old-1-2.tmp")).unwrap();
        old.set_modified(std::time::SystemTime::now() - Duration::from_secs(400 * 86_400)).unwrap();
        drop(old);
        // New words whose document is not there: the only copy, kept.
        fs::write(dir.join("gone.text.bevel95-save-1-3.tmp"), b"x").unwrap();
        fs::write(dir.join("mine.tmp"), b"x").unwrap();
        assert_eq!(clear_leftovers_with(&dir, Duration::from_secs(3600), &gone), 0, "too young");
        assert_eq!(clear_leftovers_with(&dir, Duration::ZERO, &|_| true), 0, "its process still runs");
        assert_eq!(clear_leftovers_with(&dir, Duration::ZERO, &gone), 1);
        assert_eq!(names(&dir), vec!["gone.text.bevel95-save-1-3.tmp", "mine.tmp", "note.text", "note.text.bevel95-old-1-2.tmp"]);
        assert!(process_alive(std::process::id()));
        let _ = fs::remove_dir_all(&dir);
    }

    /// A scripted Windows for `replace`: ReplaceFileW's answer and each move's.
    struct Script {
        replace: i32,
        moves: std::cell::RefCell<Vec<bool>>,
    }

    impl Calls for Script {
        /// As Windows does for 1177: the old file is moved to the backup name first.
        fn replace_file(&self, target: &[u16], _: &[u16], backup: &[u16]) -> Result<(), i32> {
            let path = |w: &[u16]| PathBuf::from(String::from_utf16_lossy(&w[..w.len() - 1]));
            if self.replace == 1177 {
                fs::rename(path(target), path(backup)).unwrap();
            }
            Err(self.replace)
        }
        fn move_new(&self, from: &[u16], to: &[u16]) -> bool {
            let ok = self.moves.borrow_mut().remove(0);
            if ok {
                Windows.move_new(from, to)
            } else {
                false
            }
        }
    }

    /// Every failure branch of a replace leaves at least one whole copy of the old document, and
    /// the new words where they were written; what is said is what is there (finding 2).
    #[test]
    fn every_failed_replace_keeps_the_old_document_and_the_new_words() {
        let run = |replace: i32, moves: Vec<bool>| {
            let dir = scratch(&format!("parted-{replace}-{}", moves.len()));
            let doc = dir.join("letter.text");
            fs::write(&doc, b"old words").unwrap();
            let (temp, mut f) = new_temp(&dir, "letter.text", SAVE_MARK).unwrap();
            f.write_all(b"new words").unwrap();
            drop(f);
            let script = Script { replace, moves: std::cell::RefCell::new(moves) };
            let r = replace_with_cleanup(&doc, &temp, &dir, &script);
            let contents: Vec<Vec<u8>> = names(&dir).iter().map(|n| fs::read(dir.join(n)).unwrap()).collect();
            let at_name = fs::read(&doc).ok();
            let _ = fs::remove_dir_all(&dir);
            (r, at_name, contents)
        };
        // Another failure: as it was, nothing else left.
        let (r, at, all) = run(1175, vec![]);
        assert_eq!((r, at.as_deref()), (Err(Refusal::Failed(Some(1175))), Some(&b"old words"[..])));
        assert_eq!(all.len(), 1);
        // 1177, the old file put back: as it was.
        let (r, at, all) = run(1177, vec![true]);
        assert_eq!((r, at.as_deref(), all.len()), (Err(Refusal::Failed(Some(1177))), Some(&b"old words"[..]), 1));
        // 1177, the old file cannot go back: the new words take the name, the old copy stays beside.
        let (r, at, all) = run(1177, vec![false, true]);
        assert_eq!((r, at.as_deref()), (Ok(()), Some(&b"new words"[..])));
        assert!(all.contains(&b"old words".to_vec()) && all.len() == 2);
        // Neither can move: the name is empty, both copies kept and named.
        let (r, at, all) = run(1177, vec![false, false]);
        assert!(at.is_none());
        assert!(all.contains(&b"old words".to_vec()) && all.contains(&b"new words".to_vec()));
        let Err(Refusal::Parted { old, new }) = r else { panic!("{r:?}") };
        assert!(old.contains(OLD_MARK) && new.contains(SAVE_MARK));
        let words = Refusal::parted_words("letter.text", &old, &new);
        assert!(words.contains("nothing is under that name now") && words.contains(&old) && words.contains(&new));
    }

    /// Windows' own calls, except that the moved-aside version cannot be read (an antivirus holding
    /// it, a stick pulled at that moment).
    struct AsideUnreadable;

    impl Calls for AsideUnreadable {
        fn replace_file(&self, target: &[u16], temp: &[u16], backup: &[u16]) -> Result<(), i32> {
            Windows.replace_file(target, temp, backup)
        }
        fn move_new(&self, from: &[u16], to: &[u16]) -> bool {
            Windows.move_new(from, to)
        }
        fn read_aside(&self, _: &Path) -> Option<(Identity, bool)> {
            None
        }
    }

    /// A review of round 2 of the repairs after an outside review of 2026-12-12: a version moved
    /// aside that could not be read was deleted although it was never proven to be the one expected.
    /// Now it is kept beside the document under its `-old-` name (never cleared by Bevel95), and the
    /// save is not reported as a change; when it can be read and is the one expected, it goes.
    #[test]
    fn a_version_moved_aside_that_cannot_be_read_is_kept() {
        let dir = scratch("aside-unread");
        let doc = dir.join("letter.text");
        fs::write(&doc, b"old words").unwrap();
        let expected = identity(&doc).unwrap();
        let (temp, mut f) = new_temp(&dir, "letter.text", SAVE_MARK).unwrap();
        f.write_all(b"new words").unwrap();
        drop(f);
        assert_eq!(replace(&doc, &temp, &dir, "letter.text", &AsideUnreadable, Some(expected)), Ok(None), "no claim of a change");
        assert_eq!(fs::read(&doc).unwrap(), b"new words");
        let left = names(&dir);
        assert_eq!(left.len(), 2, "{left:?}");
        let aside = left.iter().find(|n| n.contains(OLD_MARK)).expect("the version moved aside is kept");
        assert_eq!(fs::read(dir.join(aside)).unwrap(), b"old words");
        assert!(!may_clear(aside, &dir, &|_| false), "and never cleared by a later save");
        // Readable and the one expected: it goes, as before.
        fs::remove_file(dir.join(aside)).unwrap();
        let expected = identity(&doc).unwrap();
        let (temp, mut f) = new_temp(&dir, "letter.text", SAVE_MARK).unwrap();
        f.write_all(b"newer words").unwrap();
        drop(f);
        assert_eq!(replace(&doc, &temp, &dir, "letter.text", &Windows, Some(expected)), Ok(None));
        assert_eq!(names(&dir), vec!["letter.text"]);
        let _ = fs::remove_dir_all(&dir);
    }

    /// `write_document`'s tail with a scripted Windows: the temporary file goes only when the new
    /// words are not the last copy of them.
    fn replace_with_cleanup(doc: &Path, temp: &Path, dir: &Path, calls: &dyn Calls) -> Result<(), Refusal> {
        let r = replace(doc, temp, dir, "letter.text", calls, None).map(|_| ());
        if matches!(r, Err(Refusal::Failed(_))) {
            remove_or_say(temp);
        }
        r
    }

    /// An outside review of 2026-12-12, finding 10: a save that expects a version writes only over
    /// that version; a file changed since is not written; two saves of one file take turns (the
    /// lock); and the version moved aside by the replace is kept when another program changed the
    /// file at the very last moment (here: the expected version given is not the one on the disk
    /// when the replace runs, as after a change between the check and the replace).
    #[test]
    fn a_save_writes_only_over_the_version_it_expects_and_keeps_any_other() {
        let dir = scratch("expecting");
        let p = dir.join("n.text");
        fs::write(&p, b"read by Notepad").unwrap();
        let read = identity(&p).unwrap();
        let Commit::Saved(Some(saved)) = write_document_expecting(&p, b"first save", read) else { panic!("the version expected: saved") };
        assert_eq!(fs::read(&p).unwrap(), b"first save");
        assert_eq!(names(&dir), vec!["n.text"], "the version replaced was the one expected: no copy kept");
        assert_eq!(Some(saved), identity(&p), "the identity of what was saved");
        // A second Notepad still holding the first version: refused, the first save's words stay.
        assert_eq!(write_document_expecting(&p, b"second save", read), Commit::Changed);
        assert_eq!(fs::read(&p).unwrap(), b"first save");
        // Gone since: refused.
        let gone = dir.join("gone.text");
        assert_eq!(write_document_expecting(&gone, b"x", read), Commit::Changed);
        assert!(!gone.exists());
        // Another save of the same file holds the lock: this one waits, then says it cannot tell.
        let held = SaveLock::take(&verbatim(&p).unwrap(), 0).unwrap();
        let other = std::thread::spawn({
            let p = p.clone();
            move || SaveLock::take(&verbatim(&p).unwrap(), 50).is_some()
        });
        assert!(!other.join().unwrap(), "the same file's lock is taken in turn");
        drop(held);
        assert!(SaveLock::take(&verbatim(&p).unwrap(), 0).is_some(), "and free again");
        // The replace's own look at what it moved aside: not the version expected, so kept.
        let (temp, mut f) = new_temp(&dir, "n.text", SAVE_MARK).unwrap();
        f.write_all(b"third save").unwrap();
        drop(f);
        let kept = replace(&verbatim(&p).unwrap(), &temp, &verbatim(&dir).unwrap(), "n.text", &Windows, Some(read)).unwrap();
        let kept = kept.expect("another version than expected was replaced: kept");
        assert!(kept.contains(OLD_MARK));
        assert_eq!(fs::read(dir.join(&kept)).unwrap(), b"first save", "the other program's words are kept");
        assert_eq!(fs::read(&p).unwrap(), b"third save");
        let _ = fs::remove_dir_all(&dir);
    }

    /// The fifth round's item 3: Save As chose a name that did not exist; another program makes a
    /// file there before the write: it is not written over (`Commit::Appeared`), its bytes stay and
    /// no temporary file is left. The same name chosen while the file exists (the person agreed in
    /// the Save As window) is replaced, but not once another program changed it after the choice.
    /// Driven as Notepad and Paint do it: `look_at_chosen` on the window's thread, then the write.
    #[test]
    fn save_as_never_writes_over_a_file_made_after_the_choice() {
        let dir = scratch("chosen");
        let p = dir.join("new.text");
        let found = look_at_chosen(&p);
        assert_eq!(found, Chosen::New, "nothing there when the Save As window closed");
        fs::write(&p, b"another program's file").unwrap();
        assert_eq!(write_chosen(&p, b"Notepad's words", found), Commit::Appeared);
        assert_eq!(fs::read(&p).unwrap(), b"another program's file", "not written over");
        assert_eq!(names(&dir), vec!["new.text"], "no temporary file left");
        // Nothing appeared: a new file is made.
        let q = dir.join("free.text");
        let found = look_at_chosen(&q);
        assert!(matches!(write_chosen(&q, b"saved", found), Commit::Saved(Some(_))));
        assert_eq!(fs::read(&q).unwrap(), b"saved");
        // An existing file the person agreed to replace: replaced while it is that version...
        let found = look_at_chosen(&p);
        assert!(matches!(found, Chosen::Existing(_)));
        assert!(matches!(write_chosen(&p, b"replaced", found), Commit::Saved(Some(_))));
        assert_eq!(fs::read(&p).unwrap(), b"replaced");
        // ...but not once another program wrote it after the choice.
        let found = look_at_chosen(&p);
        std::thread::sleep(std::time::Duration::from_millis(20));
        fs::write(&p, b"written again by another program, longer").unwrap();
        assert_eq!(write_chosen(&p, b"late", found), Commit::Changed);
        assert_eq!(fs::read(&p).unwrap(), b"written again by another program, longer");
        // What cannot be read just now is not written.
        assert_eq!(write_chosen(&p, b"x", Chosen::CannotTell), Commit::Unknown);
        assert_eq!(fs::read(&p).unwrap(), b"written again by another program, longer");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_identity_changes_with_the_file() {
        let dir = scratch("identity");
        let p = dir.join("n.text");
        fs::write(&p, b"one").unwrap();
        let a = identity(&p).unwrap();
        assert_eq!(identity(&p), Some(a));
        write_document(&p, b"two!").unwrap();
        assert_ne!(identity(&p), Some(a));
        let _ = fs::remove_dir_all(&dir);
    }
}
