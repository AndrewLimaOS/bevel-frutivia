//! What Windows 7's slots, XP's and 7's live pictures and 7's Start menu show of files (brief
//! 114; the review of brief 114, finding 2; the owner, 2026-11-25): the program file each Quick
//! Launch shortcut points at, and the shell's picture of each shortcut and program, 32×32 for the
//! 1x painting and at each final size above size 1. Read on a thread of its own, never on the
//! bar's (a shortcut on a network place that does not answer would hold the bar's paint, and with
//! it the whole bar). The bar says what it wants (`want`, `want_sized`) and paints what is known
//! meanwhile (`program_of`, `picture`, `picture_at`: a lookup only, never a file call); the thread
//! reads each file once, when it is first wanted (a program's picture when its first window
//! appears, a pinned shortcut's at the bar's start), forgets what is no longer wanted (a size no
//! longer in use too), and repaints the bar when something arrived. Brief 116, step 6: no timer.
//! The thread sleeps until a wish changes or Windows says Quick Launch's folder changed (a change
//! notification, open only while something is wanted); then the shortcuts whose size or time of
//! change differ are read again. A window's program changing is a new file wanted. The log names
//! no file.

use std::collections::HashMap;
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use bevel_core::fb::Icon;
use bevel_core::picture_store::{self, State};
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, HWND, INVALID_HANDLE_VALUE, WAIT_OBJECT_0};
use windows_sys::Win32::Graphics::Gdi::InvalidateRect;
use windows_sys::Win32::Storage::FileSystem::{
    FILE_NOTIFY_CHANGE_FILE_NAME, FILE_NOTIFY_CHANGE_LAST_WRITE, FILE_NOTIFY_CHANGE_SIZE, FindCloseChangeNotification,
    FindFirstChangeNotificationW, FindNextChangeNotification,
};
use windows_sys::Win32::System::Threading::{CreateEventW, INFINITE, SetEvent, WaitForMultipleObjects};

use crate::log::{log, log_win32};

/// Who wants files read: the bar's 1x paint, the bar's final-size pictures, the Start menu's 1x
/// pictures and its final-size ones (each replaces only its own list).
#[derive(Clone, Copy, Debug)]
pub enum Asker {
    Bar = 0,
    BarSized = 1,
    Menu = 2,
    MenuSized = 3,
    /// The XP desktop's pictures of the person's own items at their final size.
    Desktop = 4,
}

/// The 1x pictures' size.
pub const ONE_X: i32 = 32;

#[derive(Clone, Debug, Default)]
struct Entry {
    /// The file's size and time of change when it was read (`None`: it could not be looked at).
    stamp: Option<(u64, u64)>,
    /// A shortcut's program file (read with its 32×32 picture).
    program: Option<String>,
    icon: Option<Icon>,
    /// Reads that found no picture, and when the last one was (brief 125: such a read is tried
    /// again, at most `picture_store::TRIES` in all: `picture_store`).
    tries: u8,
    failed: Option<Instant>,
}

impl Entry {
    /// The entry's state in the store's rule.
    fn state(&self) -> State {
        match (&self.icon, self.failed) {
            (Some(_), _) => State::Have,
            (None, Some(at)) => State::Missing { tries: self.tries, since: at.elapsed() },
            (None, None) => State::Missing { tries: self.tries.max(1), since: Duration::MAX },
        }
    }
}

/// The state of `key` in the store (`Unread`: not read yet).
fn state_of(key: &Key) -> State {
    KNOWN.lock().ok().and_then(|k| k.as_ref().and_then(|k| k.get(key).map(Entry::state))).unwrap_or(State::Unread)
}

/// Asks the bar to let an open XP or 7 Start menu take up the pictures that arrived (brief 125:
/// before, only the bar was painted again, and an open menu kept its enlarged stand-ins until it
/// was opened again). Posted once until the bar has taken it.
fn tell_menus() {
    let bar = crate::bar::BAR_HWND.load(Ordering::SeqCst) as HWND;
    if bar.is_null() || TOLD.swap(true, Ordering::SeqCst) {
        return;
    }
    // SAFETY: posting to the bar's window from any thread; it may be gone (then it fails).
    if unsafe { windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(bar, crate::bar::WM_PICTURES_ARRIVED, 0, 0) } == 0 {
        TOLD.store(false, Ordering::SeqCst);
    }
}

/// A message about arrived pictures waits for the bar (`tell_menus`, `menus_told`).
static TOLD: AtomicBool = AtomicBool::new(false);

/// The bar has taken up the pictures that arrived: the next arrival posts again.
pub fn menus_told() {
    TOLD.store(false, Ordering::SeqCst);
}

type Key = (String, i32);

static WANTED: Mutex<[Vec<Key>; 5]> = Mutex::new([Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new()]);
static KNOWN: Mutex<Option<HashMap<Key, Entry>>> = Mutex::new(None);
/// Shortcuts just made by "Pin this program to taskbar" and the program each points at, until the
/// store has read them (`pinned_now`).
static PINNING: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());

/// "Pin this program to taskbar" made shortcut `link` to `program`. Until the store reads `link`,
/// it is that program, with its picture: the new slot takes the program's running button at once.
/// Before (2026-12-09), Quick Launch's list held the shortcut before the store had read it: for a
/// moment it was a slot of its own with the default program's picture beside the running button,
/// which then vanished into it.
pub fn pinned_now(link: String, program: String) {
    if let Ok(mut p) = PINNING.lock() {
        p.push((link, program));
    }
}

/// The program `link` was pinned for, while the store has not read it (`pinned_now`).
fn pinning(link: &str) -> Option<String> {
    PINNING.lock().ok()?.iter().find(|(l, _)| l.eq_ignore_ascii_case(link)).map(|(_, p)| p.clone())
}
static RUNNING: AtomicBool = AtomicBool::new(false);
/// The event that wakes the thread when the wanted lists changed (auto-reset, made once; 0: not
/// made yet).
static WISH: AtomicUsize = AtomicUsize::new(0);
/// How many files the thread has read, and how many times it has woken (for the test: nothing is
/// looked at again without a change, there being no timer).
static READS: AtomicUsize = AtomicUsize::new(0);
static LOOKS: AtomicUsize = AtomicUsize::new(0);

/// The wish event, made at the first call (null if Windows refused it).
fn wish_event() -> HANDLE {
    let h = WISH.load(Ordering::SeqCst);
    if h != 0 {
        return h as HANDLE;
    }
    // SAFETY: plain Win32 call: an unnamed auto-reset event, not signalled.
    let made = unsafe { CreateEventW(null(), 0, 0, null()) };
    if made.is_null() {
        log_win32("CreateEventW(Windows 7's pictures)");
        return null_mut();
    }
    match WISH.compare_exchange(0, made as usize, Ordering::SeqCst, Ordering::SeqCst) {
        Ok(_) => made,
        Err(other) => {
            // SAFETY: our own event, never handed out.
            unsafe { CloseHandle(made) };
            other as HANDLE
        }
    }
}

/// Wakes the thread (the wanted lists changed).
fn wake() {
    let h = wish_event();
    if !h.is_null() {
        // SAFETY: our own event, never closed.
        unsafe { SetEvent(h) };
    }
}

/// The folder whose changes are watched: Quick Launch's (a test's own folder in the tests).
fn watched_folder() -> Option<PathBuf> {
    #[cfg(test)]
    if let Some(p) = TEST_FOLDER.lock().ok().and_then(|f| f.clone()) {
        return Some(p);
    }
    crate::quick_launch::folder()
}

#[cfg(test)]
static TEST_FOLDER: Mutex<Option<PathBuf>> = Mutex::new(None);

/// Windows' change notification for `folder` (its files' names, sizes and times; not its
/// subfolders), or null.
fn watch(folder: &std::path::Path) -> HANDLE {
    let wide: Vec<u16> = folder.as_os_str().encode_wide_z();
    // SAFETY: a NUL-terminated path that lives through the call.
    let h = unsafe {
        FindFirstChangeNotificationW(wide.as_ptr(), 0, FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_SIZE | FILE_NOTIFY_CHANGE_LAST_WRITE)
    };
    if h == INVALID_HANDLE_VALUE || h.is_null() {
        log_win32("FindFirstChangeNotificationW(Quick Launch's folder)");
        return null_mut();
    }
    h
}

/// A path as a NUL-terminated wide string.
trait WideZ {
    fn encode_wide_z(&self) -> Vec<u16>;
}

impl WideZ for std::ffi::OsStr {
    fn encode_wide_z(&self) -> Vec<u16> {
        use std::os::windows::ffi::OsStrExt;
        self.encode_wide().chain(Some(0)).collect()
    }
}

/// Whether a window's key or a shortcut is a file the shell can be asked about (a window known
/// only by its frame's title or its class, `frame:` and `class:`, is not), or a Store-style app
/// (`programs::APP_PREFIX` and its ID: no file, but the shell has its picture; brief 123).
pub fn is_file(key: &str) -> bool {
    let b = key.as_bytes();
    (b.len() > 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/'))
        || key.starts_with("\\\\")
        || bevel_core::programs::is_app_target(key)
        || key == DEFAULT_PROGRAM
}

/// Windows' own picture of a program that has none of its own (the shell's for a made-up ".exe":
/// no file is looked at), which a row or a slot shows while its own is not read yet or does not
/// exist: never a blank (brief 123). It is today's Windows' picture: Windows 7's own is not among
/// the pictures cut from the Reference PCs yet (PROVISIONAL).
pub const DEFAULT_PROGRAM: &str = "shell:default-program";

/// `file`'s 32×32 picture, else the default program's (`DEFAULT_PROGRAM`, which the asker wants
/// too), as far as they are read.
pub fn picture_or_default(file: &str) -> Option<Icon> {
    picture_at_or_default(file, ONE_X)
}

/// `file`'s picture at `size`; while `file` is known to have no 32×32 picture of its own (none
/// read yet, or none at all), the default program's at that size.
/// A shortcut with no picture of its own yet (just pinned, or read before it was whole) shows its
/// program's first.
pub fn picture_at_or_default(file: &str, size: i32) -> Option<Icon> {
    let program = || program_of(file).and_then(|p| picture_at(&p, size));
    picture_at(file, size).or_else(|| picture(file).is_none().then(|| program().or_else(|| picture_at(DEFAULT_PROGRAM, size))).flatten())
}

/// `asker` now wants these files (shortcuts and programs) read at 32×32.
pub fn want(asker: Asker, files: &[String]) {
    want_sized(asker, &files.iter().map(|f| (f.clone(), ONE_X)).collect::<Vec<_>>());
}

/// The bar is in Windows XP's or 7's style (`set_later`): only then does the store take wishes and
/// its thread start.
static LATER: AtomicBool = AtomicBool::new(false);
/// The bar is in Windows XP's style (`set_xp`): Bevel95's own programs get XP's pictures.
static XP: AtomicBool = AtomicBool::new(false);

/// The bar's style is XP's (`xp`) or not, decided at its start or changed: a change between XP and 7
/// forgets what was read, since Bevel95's own programs show other pictures under each.
pub fn set_xp(xp: bool) {
    if XP.swap(xp, Ordering::SeqCst) != xp
        && let Ok(mut known) = KNOWN.lock()
    {
        *known = None;
    }
}

/// The thread sleeps with no timer (nothing wanted).
static IDLE: AtomicBool = AtomicBool::new(false);

/// The bar's style changed (or was decided at its start): `later`, XP or 7. Under the classic
/// style the store takes no wish, its thread never starts, and a thread already started forgets
/// everything and sleeps with no timer until XP or 7 wants something again (brief 115: a person
/// of the classic looks gets nothing of XP or 7 running).
pub fn set_later(later: bool) {
    LATER.store(later, Ordering::SeqCst);
    if later {
        return;
    }
    if let Ok(mut wanted) = WANTED.lock() {
        wanted.iter_mut().for_each(Vec::clear);
    }
    if RUNNING.load(Ordering::SeqCst) {
        wake();
    }
}

/// `asker` now wants these files' pictures at these sizes. Only a lock and a comparison on the
/// caller's thread; the reading thread is started at the first call under XP or 7 and woken by
/// a change. Under the classic style nothing happens (`set_later`).
pub fn want_sized(asker: Asker, files: &[Key]) {
    if !LATER.load(Ordering::SeqCst) {
        return;
    }
    let files: Vec<Key> = files.iter().filter(|(f, size)| is_file(f) && (1..=256).contains(size)).cloned().collect();
    let changed = match WANTED.lock() {
        Ok(mut wanted) => {
            let slot = &mut wanted[asker as usize];
            let changed = *slot != files;
            if changed {
                *slot = files;
            }
            changed
        }
        Err(_) => false,
    };
    if !RUNNING.swap(true, Ordering::SeqCst)
        && let Err(e) = bevel_winkit::worker::spawn("windows 7 pictures", run)
    {
        RUNNING.store(false, Ordering::SeqCst);
        log(&format!("Windows 7's slots: could not start reading their pictures: {e}"));
        return;
    }
    // Also when a wanted picture could not be read before and may be tried again (brief 125: the
    // next opening of the menu, the next paint of the bar).
    if changed || WANTED.lock().ok().is_some_and(|w| w[asker as usize].iter().any(|k| picture_store::needs_read(state_of(k)) && state_of(k) != State::Unread)) {
        wake();
    }
}

fn known<T>(file: &str, size: i32, f: impl FnOnce(&Entry) -> Option<T>) -> Option<T> {
    KNOWN.lock().ok()?.as_ref()?.get(&(file.to_string(), size)).and_then(f)
}

/// The program file shortcut `link` points at, as far as it is read yet.
pub fn program_of(link: &str) -> Option<String> {
    known(link, ONE_X, |e| e.program.clone()).or_else(|| pinning(link))
}

/// The shell's 32×32 picture of `file`, as far as it is read yet.
pub fn picture(file: &str) -> Option<Icon> {
    picture_at(file, ONE_X)
}

/// The shell's picture of `file` at `size`, as far as it is read yet.
pub fn picture_at(file: &str, size: i32) -> Option<Icon> {
    known(file, size, |e| e.icon.clone()).or_else(|| pinning(file).and_then(|p| known(&p, size, |e| e.icon.clone())))
}

/// Whether `file` has been read at `size` (its picture or its lack of one is known).
#[cfg(test)]
fn is_read(file: &str, size: i32) -> bool {
    KNOWN.lock().ok().and_then(|k| k.as_ref().map(|k| k.contains_key(&(file.to_string(), size)))).unwrap_or(false)
}

fn stamp_of(file: &str) -> Option<(u64, u64)> {
    use std::os::windows::fs::MetadataExt;
    std::fs::metadata(file).ok().map(|m| (m.len(), m.last_write_time()))
}

/// Compared as bytes (`find_window::is_shortcut`): cutting the text four bytes from its end
/// panicked inside a letter of another alphabet ("文.7z"), and the panic rule ended the bar.
fn is_shortcut(file: &str) -> bool {
    crate::find_window::is_shortcut(file)
}

fn read((file, size): &Key, stamp: Option<(u64, u64)>) -> Entry {
    READS.fetch_add(1, Ordering::SeqCst);
    if file == DEFAULT_PROGRAM {
        return Entry { stamp, program: None, icon: crate::window_list::read_default_program_icon(*size), ..Entry::default() };
    }
    let program = if is_shortcut(file) { crate::find_window::read_shortcut_program(file) } else { None };
    // Under XP's style one of Bevel95's own programs (or a shortcut to one) shows the look's own
    // picture, never the 95 look's built into its file (2026-12-02, the owner's photograph of
    // Windows Explorer in the XP Start menu; `programs::picture_under_xp`).
    if XP.load(Ordering::SeqCst)
        && let Some(own) = crate::start_menu::own_program_file(program.as_deref().unwrap_or(file))
        && let Some(icon) = bevel_core::programs::picture_under_xp(own, *size)
    {
        let program = if *size == ONE_X { program } else { None };
        return Entry { stamp, program, icon: Some(icon), ..Entry::default() };
    }
    if *size == ONE_X {
        // The large picture averaged down to 32 (the owner, 2026-11-25: the shell's own 32 comes
        // at the screen's scale, 48 at 150%, and was shrunk crudely); the shell's own only for a
        // program with nothing larger.
        let icon = crate::window_list::read_icon_at(file, ONE_X).or_else(|| crate::window_list::read_big_icon(file));
        Entry { stamp, program, icon, ..Entry::default() }
    } else {
        Entry { stamp, program: None, icon: crate::window_list::read_icon_at(file, *size), ..Entry::default() }
    }
}

fn run() {
    // COM for this thread (shortcuts and the shell's pictures need it).
    bevel_winkit::com::init();
    // Quick Launch's folder's change notification (open while something is wanted), and whether
    // it said the folder changed since the last look.
    let mut watching: HANDLE = null_mut();
    let mut folder_changed = false;
    loop {
        LOOKS.fetch_add(1, Ordering::SeqCst);
        let wanted: Vec<Key> = match WANTED.lock() {
            Ok(w) => {
                let mut all: Vec<Key> = w.iter().flatten().cloned().collect();
                all.sort();
                all.dedup();
                all
            }
            Err(_) => Vec::new(),
        };
        let stamp_known = |k: &Key| KNOWN.lock().ok().and_then(|known| known.as_ref().and_then(|known| known.get(k).map(|e| e.stamp)));
        // What was never read, and what could not be read before and may be tried again
        // (`picture_store`: never a stand-in kept for good while tries remain; brief 125); files on
        // this PC before network places and the 1x pictures before the larger ones (a file that does
        // not answer then delays only the files after it). After a change in Quick Launch's folder,
        // the shortcuts read before (each again only if its size or time of change differs).
        let (mut new, old): (Vec<&Key>, Vec<&Key>) = wanted.iter().partition(|k| picture_store::needs_read(state_of(k)));
        new.sort_by_key(|(file, size)| (file.starts_with("\\\\"), *size != ONE_X));
        let again: Vec<&Key> = if folder_changed { old.into_iter().filter(|(file, _)| is_shortcut(file)).collect() } else { Vec::new() };
        folder_changed = false;
        let mut arrived = 0usize;
        let started = Instant::now();
        let fresh = new.len();
        for (i, key) in new.into_iter().chain(again).enumerate() {
            let stamp = stamp_of(&key.0);
            // A shortcut gone (unpinned) keeps what it showed until Quick Launch's list drops it:
            // read again it would show the default picture for a moment.
            if i >= fresh && (stamp.is_none() || stamp_known(key).is_some_and(|known| known == stamp)) {
                continue;
            }
            let before = state_of(key);
            let mut entry = read(key, stamp);
            if let State::Missing { tries, .. } = picture_store::after_read(before, entry.icon.is_some()) {
                entry.tries = tries;
                entry.failed = Some(Instant::now());
            }
            let whole = entry.program.is_some();
            if let Ok(mut k) = KNOWN.lock() {
                k.get_or_insert_with(HashMap::new).insert(key.clone(), entry);
            }
            // A shortcut read before it was whole (no program yet) stays its program meanwhile.
            if whole
                && let Ok(mut p) = PINNING.lock()
            {
                p.retain(|(l, _)| !l.eq_ignore_ascii_case(&key.0));
            }
            arrived += 1;
            repaint();
        }
        if arrived > 0 {
            tell_menus();
        }
        // What is no longer wanted goes (a size no longer in use too).
        if let Ok(mut k) = KNOWN.lock()
            && let Some(k) = k.as_mut()
        {
            k.retain(|key, _| wanted.binary_search(key).is_ok());
        }
        let took = started.elapsed().as_millis();
        if took > 1000 {
            // Counts only: the log names no file (the log's rule: CONTRIBUTING.md).
            log(&format!("Windows 7's slots: reading {arrived} of {} pictures took {took} ms", wanted.len()));
        }
        // The folder is watched only while something is wanted (nothing of 7 is awake under the
        // classic style: brief 115).
        if wanted.is_empty() {
            if !watching.is_null() {
                // SAFETY: our own change notification, closed once.
                unsafe { FindCloseChangeNotification(watching) };
                watching = null_mut();
            }
        } else if watching.is_null()
            && let Some(folder) = watched_folder()
        {
            watching = watch(&folder);
        }
        // Asleep with no timer until a wish changes or the folder changes.
        let wish = wish_event();
        if wish.is_null() {
            // No event (Windows refused it, logged): a slow look instead of none at all.
            std::thread::sleep(Duration::from_secs(10));
            continue;
        }
        let handles = [wish, watching];
        let count = if watching.is_null() { 1 } else { 2 };
        IDLE.store(wanted.is_empty(), Ordering::SeqCst);
        // SAFETY: `count` valid handles of ours that live through the wait.
        let woke = unsafe { WaitForMultipleObjects(count, handles.as_ptr(), 0, INFINITE) };
        IDLE.store(false, Ordering::SeqCst);
        if count == 2 && woke == WAIT_OBJECT_0 + 1 {
            folder_changed = true;
            // SAFETY: our own change notification.
            if unsafe { FindNextChangeNotification(watching) } == 0 {
                log_win32("FindNextChangeNotification(Quick Launch's folder)");
                // SAFETY: as above, closed once.
                unsafe { FindCloseChangeNotification(watching) };
                watching = null_mut();
            }
        }
    }
}

fn repaint() {
    let bar = crate::bar::BAR_HWND.load(Ordering::SeqCst) as HWND;
    if !bar.is_null() {
        // SAFETY: InvalidateRect may be called from any thread; the bar may be gone (then it fails).
        unsafe { InvalidateRect(bar, null(), 0) };
    }
    // The XP desktop takes up its pictures too (it paints into its own picture of the screen).
    crate::desktop::live_pictures_arrived();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Brief 123: a Store-style app (no file: Paint on Windows 11) is asked about like a file, its
    /// picture read by its place in the shell's list; a row or slot with no picture of its own shows
    /// the default program's, never a blank; a made-up app ID that is not Store-style is not asked.
    #[test]
    fn store_apps_and_the_default_are_asked_about() {
        let app = format!("{}Contoso.MadeUpPaint_1a2b3c4d5e6f7!App", bevel_core::programs::APP_PREFIX);
        assert!(is_file(&app) && is_file(DEFAULT_PROGRAM));
        assert!(!is_file(&format!("{}NotAnApp", bevel_core::programs::APP_PREFIX)));
        let one = |c: u32| Icon { width: 1, height: 1, pixels: vec![c] };
        let put = |file: &str, size: i32, icon: Option<Icon>| {
            KNOWN.lock().unwrap().get_or_insert_with(HashMap::new).insert((file.to_string(), size), Entry { stamp: None, program: None, icon, ..Entry::default() });
        };
        put(DEFAULT_PROGRAM, ONE_X, Some(one(1)));
        put(DEFAULT_PROGRAM, 48, Some(one(2)));
        put(&app, ONE_X, None);
        assert_eq!(picture_or_default(&app).map(|i| i.pixels[0]), Some(1), "no picture of its own: the default");
        assert_eq!(picture_at_or_default(&app, 48).map(|i| i.pixels[0]), Some(2));
        put(&app, ONE_X, Some(one(3)));
        assert_eq!(picture_or_default(&app).map(|i| i.pixels[0]), Some(3), "its own once read");
        assert_eq!(picture_at_or_default(&app, 48), None, "its own large one still to come: not the default");
        put(&app, 48, Some(one(4)));
        assert_eq!(picture_at_or_default(&app, 48).map(|i| i.pixels[0]), Some(4));
        // A file never read: the default too (its row is not blank meanwhile).
        assert_eq!(picture_or_default("C:\\nowhere\\made-up.exe").map(|i| i.pixels[0]), Some(1));
    }

    /// A shortcut just made by Pin is its program, with the program's picture, until the store has
    /// read it (no default picture, no slot apart from the running button meanwhile).
    #[test]
    fn a_shortcut_just_pinned_is_its_program_until_read() {
        let (link, program) = ("C:\\QL\\Made Up Pinned.lnk", "C:\\made\\up-pinned.exe");
        let one = |c: u32| Icon { width: 1, height: 1, pixels: vec![c] };
        KNOWN.lock().unwrap().get_or_insert_with(HashMap::new).insert((program.to_string(), ONE_X), Entry { icon: Some(one(7)), ..Entry::default() });
        assert_eq!(program_of(link), None);
        pinned_now(link.to_string(), program.to_string());
        assert_eq!(program_of(&link.to_uppercase()).as_deref(), Some(program));
        assert_eq!(picture(link).map(|i| i.pixels[0]), Some(7));
        // Read before it was whole (no program, no picture): still its program, never the default.
        KNOWN.lock().unwrap().get_or_insert_with(HashMap::new).insert((DEFAULT_PROGRAM.to_string(), ONE_X), Entry { icon: Some(one(1)), ..Entry::default() });
        KNOWN.lock().unwrap().get_or_insert_with(HashMap::new).insert((link.to_string(), ONE_X), Entry::default());
        assert_eq!(program_of(link).as_deref(), Some(program));
        assert_eq!(picture_or_default(link).map(|i| i.pixels[0]), Some(7));
        // Read: the store's own answer, whatever it is.
        KNOWN.lock().unwrap().get_or_insert_with(HashMap::new).insert((link.to_string(), ONE_X), Entry { program: None, icon: Some(one(8)), ..Entry::default() });
        PINNING.lock().unwrap().retain(|(l, _)| l != link);
        assert_eq!((program_of(link), picture(link).map(|i| i.pixels[0])), (None, Some(8)));
    }

    /// Brief 123, live (reads this PC's list of apps; prints counts only, no names): the shell gives
    /// the Store-style apps' pictures through `window_list`'s readers, and the default program's.
    #[test]
    #[ignore = "reads this PC's own list of apps"]
    fn store_apps_have_pictures_on_this_pc() {
        bevel_winkit::com::init();
        let apps = crate::apps::read_now();
        let some: Vec<_> = apps.iter().filter(|a| bevel_core::programs::is_app_target(&a.target)).take(15).collect();
        let at48 = some.iter().filter(|a| crate::window_list::read_icon_at(&a.target, 48).is_some()).count();
        let big = some.iter().filter(|a| crate::window_list::read_big_icon(&a.target).is_some()).count();
        println!("{} Store-style apps tried: {at48} with a picture at 48, {big} with a 32x32", some.len());
        assert!(!some.is_empty() && at48 + big > 0);
        assert!(crate::window_list::read_default_program_icon(32).is_some() && crate::window_list::read_default_program_icon(48).is_some());
    }

    #[test]
    fn only_files_are_asked_about() {
        assert!(is_file("C:\\Windows\\notepad.exe"));
        assert!(is_file("\\\\server\\share\\Some program.lnk"));
        assert!(!is_file("frame:Some title"));
        assert!(!is_file("class:SomeClass"));
        assert!(!is_file(""));
        assert!(is_shortcut("C:\\a\\Some program.LNK"));
        assert!(!is_shortcut("C:\\a\\Some program.exe"));
    }

    /// An outside review of 2026-12-12, finding 2: a name whose fourth byte from the end falls inside
    /// a letter of another alphabet ("文.7z": a three-byte letter, then three bytes) panicked, and the
    /// panic rule ended the bar. Short endings, none, multibyte names and mixed case.
    #[test]
    fn any_name_is_tested_for_a_shortcut_without_a_panic() {
        for name in ["文.7z", "C:\\d\\文.7z", "文", "a", "", ".lnk", "ab", "C:\\d\\noext", "C:\\d\\名前.lnk", "C:\\d\\x.LnK", "\u{1F600}.z", "é.lnk"] {
            let want = name.len() > 4 && name.to_ascii_lowercase().ends_with(".lnk");
            assert_eq!(is_shortcut(name), want, "{name}");
        }
    }

    /// The review of brief 114, finding 2: wanting and looking up never touch a file on the
    /// caller's thread (a network place that does not answer, TEST-NET-1, is wanted beside a real
    /// program); the real program's picture arrives from the store's thread, at 32 and at 64
    /// (the owner, 2026-11-25: a true larger picture, its soft edges kept); what is no longer
    /// wanted is forgotten, a size no longer in use too. Brief 115: under the classic style the
    /// store takes no wish and its thread never starts; back to the classic style, it forgets
    /// everything and sleeps with no timer. (One test: the store is one for the whole process.)
    ///
    /// Brief 116, step 6: no timer. A file is read once; nothing is read again while nothing
    /// changes; a shortcut changed in the watched folder (the test's own, standing in for Quick
    /// Launch's) is read again on Windows' change notification.
    #[test]
    fn the_bars_thread_never_waits_for_a_file() {
        let _one_at_a_time = crate::window_list::tests::SHELL_PICTURES.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let program = bevel_winkit::shell::system_program("notepad.exe");
        let dead = "\\\\192.0.2.1\\nothing here\\Some program.lnk".to_string();
        let folder = std::env::temp_dir().join(format!("bevel95-seven-store-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let link = folder.join("Test.lnk");
        std::fs::write(&link, b"not a shortcut").unwrap();
        let link = link.display().to_string();
        *TEST_FOLDER.lock().unwrap() = Some(folder.clone());
        // The classic style: nothing taken, nothing started.
        set_later(false);
        want(Asker::Bar, std::slice::from_ref(&program));
        want_sized(Asker::BarSized, &[(program.clone(), 64)]);
        assert!(!RUNNING.load(Ordering::SeqCst), "no thread under the classic style");
        assert!(WANTED.lock().unwrap().iter().all(Vec::is_empty), "no wish taken");
        set_later(true);
        let t0 = Instant::now();
        want(Asker::Menu, &[program.clone(), dead.clone()]);
        want_sized(Asker::BarSized, &[(program.clone(), 64)]);
        assert!(picture(&dead).is_none() && program_of(&dead).is_none(), "nothing known yet, and nothing waited for");
        let asked = t0.elapsed();
        if std::env::var_os("BEVEL95_TIMED").is_some() {
            assert!(asked < Duration::from_millis(50), "wanting and looking up took {asked:?}");
        }
        let deadline = Instant::now() + Duration::from_secs(20);
        while !(is_read(&program, ONE_X) && is_read(&program, 64)) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
        }
        let icon = picture(&program).expect("the program's picture arrived");
        assert_eq!((icon.width, icon.height), (32, 32));
        let big = picture_at(&program, 64).expect("Notepad has a picture larger than 48");
        assert_eq!((big.width, big.height), (64, 64));
        assert!(big.pixels.iter().any(|p| p >> 24 == 0), "see-through corners kept");
        want(Asker::Menu, &[]);
        want_sized(Asker::BarSized, &[]);
        let deadline = Instant::now() + Duration::from_secs(60);
        while (is_read(&program, ONE_X) || is_read(&program, 64)) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(!is_read(&program, ONE_X) && !is_read(&program, 64), "what is no longer wanted is forgotten");
        // No timer: read once, never again while nothing changes; a changed shortcut again.
        want(Asker::Bar, std::slice::from_ref(&link));
        let deadline = Instant::now() + Duration::from_secs(20);
        while !is_read(&link, ONE_X) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(is_read(&link, ONE_X), "the shortcut read");
        std::thread::sleep(Duration::from_millis(300));
        let (reads, looks) = (READS.load(Ordering::SeqCst), LOOKS.load(Ordering::SeqCst));
        std::thread::sleep(Duration::from_millis(2500));
        assert_eq!(READS.load(Ordering::SeqCst), reads, "nothing read again without a change");
        assert_eq!(LOOKS.load(Ordering::SeqCst), looks, "asleep: no timer wakes the thread");
        std::fs::write(&link, b"not a shortcut, changed").unwrap();
        let changed = stamp_of(&link);
        let deadline = Instant::now() + Duration::from_secs(20);
        while known(&link, ONE_X, |e| Some(e.stamp)) != Some(changed) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(known(&link, ONE_X, |e| Some(e.stamp)), Some(changed), "read again on the folder's change");
        assert!(READS.load(Ordering::SeqCst) > reads);
        want(Asker::Bar, &[]);
        // Wanted again, then the classic style: everything forgotten, asleep with no timer, and
        // a wish under the classic style changes nothing.
        want(Asker::Bar, std::slice::from_ref(&program));
        let deadline = Instant::now() + Duration::from_secs(20);
        while !is_read(&program, ONE_X) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
        }
        set_later(false);
        want(Asker::Bar, std::slice::from_ref(&program));
        let deadline = Instant::now() + Duration::from_secs(20);
        while !(IDLE.load(Ordering::SeqCst) && !is_read(&program, ONE_X)) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(IDLE.load(Ordering::SeqCst), "asleep with no timer");
        assert!(!is_read(&program, ONE_X) && WANTED.lock().unwrap().iter().all(Vec::is_empty), "everything forgotten");
        let _ = std::fs::remove_dir_all(&folder);
    }
}
