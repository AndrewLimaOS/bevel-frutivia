//! The restore here and Windows' taskbar's calls, shared by the person's mode (`main.rs`) and the
//! watch mode (`watch.rs`). By construction this module starts no process and shows no window (no
//! call that does either: `tests/real_data_untouched.rs` reads it), so the watch mode, which uses
//! only this module, `decide` and the seam, cannot either.

use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use bevel_core::pointer_rule;
use bevel_core::taskbar_record::{
    self as record, AUTOHIDE, First, LOOK_WAITS, Places, RECORD_LOCK, RECORD_WAIT, RESTORE_WAITS, Restored, STAND_IN_MARK, Taskbar, Waits,
    first_answers_by,
};
use bevel_core::taskbar_report::{self as report, Known, LOOK_PAUSE, LOOKS, Outcome, View};

use crate::decide::Mode;

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, HWND, WAIT_ABANDONED, WAIT_OBJECT_0};
use windows_sys::Win32::System::DataExchange::{GlobalDeleteAtom, GlobalFindAtomW};
use windows_sys::Win32::System::Threading::{
    CreateMutexW, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW, ReleaseMutex,
    WaitForSingleObject,
};
use windows_sys::Win32::UI::Shell::{ABM_GETSTATE, ABM_REMOVE, ABM_SETSTATE, APPBARDATA, SHAppBarMessage};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, GetPropW, GetWindowThreadProcessId, HWND_BROADCAST, HWND_TOPMOST, IsWindowVisible, RegisterWindowMessageW,
    SPI_SETCURSORS, SW_SHOWNA, SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SendNotifyMessageW, SetWindowPos,
    ShowWindowAsync, SystemParametersInfoW,
};

/// How long the restore here (the record put back, Windows' taskbar windows shown and looked at) may
/// take before it counts as not finished: SHAppBarMessage sends to the first "Shell_TrayWnd", which
/// can be a hung Explorer's or a hung bar's stand-in. Its own work takes about 2 s.
pub const RESTORE_WAIT: Duration = Duration::from_secs(10);

/// A restore attempt runs now (the review of 2026-12-08, 5: at most one at a time; a stuck one is
/// never started again beside it, so no pile of stuck threads).
static BUSY: AtomicBool = AtomicBool::new(false);

/// How a restore takes the record's lock (the fourth round of the repairs after the outside review
/// of 2026-12-12, 1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Guard {
    /// The person's mode (the shortcut): the lock waited for at most `RECORD_WAIT`, then on without
    /// it, as every restore a person asks for goes on.
    Person,
    /// The watch mode: only WITH the lock, and only while no bar holds the place named here, asked
    /// again under the lock. The watcher was not asked by anyone: a new bar that took the place
    /// (a Restart, an update) owns the record, and a restore beside its `hide` could leave auto-hide
    /// on with no record at all.
    Watch(&'static str),
}

/// The minimal restore (`decide`, "restore here"), then what is seen; on a thread of its own, waited
/// for at most `limit` (never more than `RESTORE_WAIT`). None: it did not finish (a window it sent to
/// is hung), the one before still runs (then none is started), or, in the watch mode (`guard`), the
/// record's lock was not had or a bar holds the place (then nothing of the record or the strip is
/// touched). `strip`: the watch mode's bar's window (checked at the watcher's start to be the bar's),
/// whose strip of the screen is given back first (ABM_REMOVE), under the same guard.
pub fn restore_here(mode: Mode, guard: Guard, places: Places, known: Known, strip: Option<usize>, limit: Duration) -> Option<(Restored, Outcome)> {
    if BUSY.swap(true, Ordering::SeqCst) {
        return None;
    }
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let done = match mode {
            #[cfg(feature = "test-seam")]
            Mode::StandIn => crate::seam::restore(&places, known, guard),
            Mode::Real => {
                // Windows' taskbar windows are shown FIRST (posted calls: nothing waits), before any
                // call that waits on the first taskbar window (a review of round 2 of the repairs
                // after an outside review of 2026-12-12: this ran after the record's calls).
                show_trays();
                let restored = guarded(guard, || {
                    // The strip given back (ABM_REMOVE waits on the first taskbar window without a
                    // limit) only when that window answered just now; then the setting. The core's
                    // order (`record::give_back`, tested by behaviour); shown above already.
                    record::give_back(
                        || {},
                        || {},
                        || strip.is_some() && Windows.first_answers(),
                        || {
                            if let Some(window) = strip {
                                let mut abd = appbar_data(window as HWND);
                                // SAFETY: a correctly sized APPBARDATA; harmless for a window Windows dropped.
                                unsafe { SHAppBarMessage(ABM_REMOVE, &mut abd) };
                            }
                        },
                        || {},
                        || record::restore_with(&Windows, &places, &|_| {}),
                    )
                });
                // Skipped (the watch mode without the lock, or a bar holds the place): nothing more
                // either (the pointers and the broadcast belong to that bar now); the watcher looks
                // again.
                restored.map(|restored| {
                    broadcast_taskbar_created();
                    give_back_pointers();
                    (restored, seen_after(restored, &Live, known))
                })
            }
            // (Refused before; a released program has no stand-in.)
            #[allow(unreachable_patterns)]
            _ => Some((Restored::Nothing, Outcome::NothingToRestore)),
        };
        BUSY.store(false, Ordering::SeqCst);
        let _ = tx.send(done);
    });
    rx.recv_timeout(limit.min(RESTORE_WAIT)).ok().flatten()
}

/// `f` as `guard` allows (`Guard`): the person's mode under the lock if it comes within
/// `RECORD_WAIT`, else without it; the watch mode only under the lock and only while no bar holds
/// its place (None: nothing done).
pub fn guarded<T>(guard: Guard, f: impl FnOnce() -> T) -> Option<T> {
    match guard {
        Guard::Person => Some(locked(f)),
        Guard::Watch(place) => only_locked(RECORD_LOCK, RECORD_WAIT, || place_held(place), f),
    }
}

/// `f` only under the named lock `lock`, waited for at most `wait` (not had: None, nothing done),
/// and only when `held` (asked UNDER the lock, so a bar's `hide` cannot be in its middle) says no
/// bar holds the place (held: None, nothing done). Each side then sees the other's finished work or
/// none of it: a bar's `hide` reads the record only under the same lock.
pub fn only_locked<T>(lock: &str, wait: Duration, held: impl FnOnce() -> bool, f: impl FnOnce() -> T) -> Option<T> {
    let h = hold(lock, wait)?;
    let out = if held() { None } else { Some(f()) };
    // SAFETY: our own handle to a mutex this thread owns.
    unsafe {
        ReleaseMutex(h);
        CloseHandle(h);
    }
    out
}

/// Whether a bar (of any copy) holds the place `name` now: the named mutex exists (a bar started with
/// higher rights makes it one this program may not open: held too, as the bar itself reads it).
pub fn place_held(name: &str) -> bool {
    use windows_sys::Win32::Foundation::{ERROR_ACCESS_DENIED, GetLastError};
    use windows_sys::Win32::System::Threading::{OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE};
    let name = wide(name);
    // SAFETY: a null-terminated name; a handle opened is closed at once.
    unsafe {
        let held = OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, 0, name.as_ptr());
        if held.is_null() {
            return GetLastError() == ERROR_ACCESS_DENIED;
        }
        CloseHandle(held);
        true
    }
}

pub fn seen_after(restored: Restored, view: &dyn View, known: Known) -> Outcome {
    let setting = record::setting_of(restored);
    report::outcome(setting, report::look_with(view, setting, known, LOOKS), known)
}

/// `f` under the record's lock, waited for at most `RECORD_WAIT` (then without it, as every restore
/// a person asks for goes on; never the watch mode's way: `guarded`).
pub fn locked<T>(f: impl FnOnce() -> T) -> T {
    let held = hold(RECORD_LOCK, RECORD_WAIT);
    let out = f();
    if let Some(h) = held {
        // SAFETY: our own handle to a mutex this thread owns.
        unsafe {
            ReleaseMutex(h);
            CloseHandle(h);
        }
    }
    out
}

/// Takes the named lock `name`, waiting at most `limit` (one left by a program that ended holding
/// it is taken all the same). None when it was not had.
pub fn hold(name: &str, limit: Duration) -> Option<HANDLE> {
    let name = wide(name);
    // SAFETY: a null-terminated name; the handle is closed here or by the caller.
    unsafe {
        let h = CreateMutexW(null(), 0, name.as_ptr());
        if h.is_null() {
            return None;
        }
        match WaitForSingleObject(h, limit.as_millis() as u32) {
            WAIT_OBJECT_0 | WAIT_ABANDONED => Some(h),
            _ => {
                CloseHandle(h);
                None
            }
        }
    }
}

/// Whether Windows' taskbar windows show (for the watch mode's stay after a held place).
pub fn taskbar_shows() -> bool {
    Live.visible()
}

// ---- Windows' taskbar (the same calls as the bar's explorer.rs) ----

/// Windows' own taskbar, through SHAppBarMessage.
pub struct Windows;

impl Taskbar for Windows {
    fn present(&self) -> bool {
        !explorer_tray().is_null()
    }
    fn stand_in_in_the_way(&self) -> bool {
        stand_in_first() || main_tray() != explorer_tray()
    }
    fn state(&self) -> u32 {
        let mut abd = appbar_data(main_tray());
        // SAFETY: a correctly sized APPBARDATA.
        unsafe { SHAppBarMessage(ABM_GETSTATE, &mut abd) as u32 }
    }
    fn set_state(&self, value: u32) {
        let mut abd = appbar_data(main_tray());
        abd.lParam = value as isize;
        // SAFETY: a correctly sized APPBARDATA.
        unsafe { SHAppBarMessage(ABM_SETSTATE, &mut abd) };
    }
    fn pause(&self) {
        std::thread::sleep(Duration::from_millis(200));
    }
    /// The REAL first "Shell_TrayWnd", as SHAppBarMessage finds it (no stand-in skipped), answers
    /// now; `restore_with` asks it right before every state call.
    fn first_answers(&self) -> bool {
        first_answers_of(TRAY_CLASS, RESTORE_WAITS)
    }
}

/// The class of Windows' taskbar window (and of Bevel95's stand-ins).
const TRAY_CLASS: &str = "Shell_TrayWnd";

// The probe of the first window of `class`: the same code as platform/win/src/explorer.rs's
// (this program has no other file of Bevel95's to share it from; tests/same_probe.rs keeps the two
// equal).
// first_answers_of: begin
/// Whether the first top-level window of `class`, as Windows finds it (FindWindowExW from the top,
/// no window skipped: the one SHAppBarMessage sends to), answers now (`taskbar_record::first_answers_by`):
/// none, yes; counted as hung by Windows (IsHungAppWindow), no, and nothing is sent; else WM_NULL with
/// SMTO_ABORTIFHUNG and the wait for its kind (a Bevel95 stand-in or not, by `STAND_IN_MARK`).
fn first_answers_of(class: &str, waits: Waits) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{IsHungAppWindow, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_NULL};
    let class = wide(class);
    let mark = wide(STAND_IN_MARK);
    // SAFETY: valid null-terminated strings; GetPropW and IsHungAppWindow take any handle.
    let (first, seen) = unsafe {
        let first = FindWindowExW(null_mut(), null_mut(), class.as_ptr(), null());
        let seen = if first.is_null() {
            First::Nothing
        } else {
            First::Window { stand_in: !GetPropW(first, mark.as_ptr()).is_null(), hung: IsHungAppWindow(first) != 0 }
        };
        (first, seen)
    };
    first_answers_by(seen, waits, |wait| {
        let mut result = 0usize;
        let ms = wait.as_millis().min(u128::from(u32::MAX)) as u32;
        // SAFETY: a message that carries nothing, with a time limit; a stale handle fails harmlessly.
        unsafe { SendMessageTimeoutW(first, WM_NULL, 0, 0, SMTO_ABORTIFHUNG, ms, &mut result) != 0 }
    })
}
// first_answers_of: end

/// Windows' own taskbar as it is now (nothing is changed by looking).
pub struct Live;

impl View for Live {
    fn explorer(&self) -> bool {
        !explorer_tray().is_null()
    }
    fn visible(&self) -> bool {
        let all = trays();
        // SAFETY: IsWindowVisible accepts any handle.
        !all.is_empty() && all.into_iter().all(|h| unsafe { IsWindowVisible(h) } != 0)
    }
    fn autohide(&self) -> Option<bool> {
        let tray = explorer_tray();
        // Asked only right after the first window (Explorer's own here) answered, with a short wait.
        (!tray.is_null() && !stand_in_first() && main_tray() == tray && first_answers_of(TRAY_CLASS, LOOK_WAITS))
            .then(|| Windows.state() & AUTOHIDE != 0)
    }
    fn pause(&self) {
        std::thread::sleep(LOOK_PAUSE);
    }
}

fn appbar_data(hwnd: HWND) -> APPBARDATA {
    APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: hwnd, ..Default::default() }
}

/// The windows of class `class`, in Windows' order.
fn windows_of(class: &str) -> Vec<HWND> {
    let class = wide(class);
    let mut out = Vec::new();
    let mut after: HWND = null_mut();
    loop {
        // SAFETY: a valid class name; `after` is null or a window this loop just found.
        after = unsafe { FindWindowExW(null_mut(), after, class.as_ptr(), null()) };
        if after.is_null() {
            return out;
        }
        out.push(after);
    }
}

/// Whether `hwnd` is one of Bevel95's stand-ins for the notification area.
fn is_stand_in(hwnd: HWND) -> bool {
    let mark = wide(record::STAND_IN_MARK);
    // SAFETY: GetPropW takes any handle.
    !unsafe { GetPropW(hwnd, mark.as_ptr()) }.is_null()
}

/// The main Windows taskbar window: the first "Shell_TrayWnd" that is not a stand-in of Bevel95's.
fn main_tray() -> HWND {
    windows_of("Shell_TrayWnd").into_iter().find(|&h| !is_stand_in(h)).unwrap_or(null_mut())
}

/// Explorer's own taskbar window: such a window whose process is Windows' own explorer.exe.
pub fn explorer_tray() -> HWND {
    let explorer = windows_explorer_exe();
    windows_of("Shell_TrayWnd")
        .into_iter()
        .find(|&h| !is_stand_in(h) && program_of(h).is_some_and(|p| p.to_lowercase() == explorer))
        .unwrap_or(null_mut())
}

/// Whether the first "Shell_TrayWnd" (the one SHAppBarMessage talks to) is a stand-in of Bevel95's.
fn stand_in_first() -> bool {
    windows_of("Shell_TrayWnd").first().is_some_and(|&h| is_stand_in(h))
}

/// All of Windows' taskbar windows: the main one and one per other screen.
fn trays() -> Vec<HWND> {
    let main = main_tray();
    let mut out: Vec<HWND> = if main.is_null() { Vec::new() } else { vec![main] };
    out.extend(windows_of("Shell_SecondaryTrayWnd"));
    out
}

/// Shows Windows' taskbar windows again, above every window (posted calls: nothing waits on Explorer).
fn show_trays() {
    for h in trays() {
        // SAFETY: showing another process's window without activating it; posted.
        unsafe {
            ShowWindowAsync(h, SW_SHOWNA);
            SetWindowPos(h, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
        }
    }
}

/// Asks every program to add its notification icons to Windows' taskbar again (as `--restore` does).
fn broadcast_taskbar_created() {
    let name = wide("TaskbarCreated");
    // SAFETY: a valid name; a broadcast that does not wait for other programs.
    unsafe {
        let message = RegisterWindowMessageW(name.as_ptr());
        if message != 0 {
            SendNotifyMessageW(HWND_BROADCAST, message, 0, 0);
        }
    }
}

/// Puts the person's own mouse pointers back (decisions.md, "The look's mouse pointers") ONLY when
/// the session's mark says Bevel95's may be on (a bar that was killed left them): Windows reloads
/// them from the person's settings (`SPI_SETCURSORS`, nothing written, no message sent), then the
/// mark goes. With no mark Windows is not asked: a reload would wipe another program's pointers.
pub fn give_back_pointers() {
    let _ = pointer_rule::give_back_with(&SessionMark::new(), false, &mut || {
        // SAFETY: a plain request with no buffer.
        unsafe { SystemParametersInfoW(SPI_SETCURSORS, 0, null_mut(), 0) != 0 }
    });
}

/// The session's mark (a global atom, `pointer_rule::MARK`): only looked for and taken away here.
struct SessionMark {
    name: Vec<u16>,
}

impl SessionMark {
    fn new() -> SessionMark {
        SessionMark { name: wide(pointer_rule::MARK) }
    }
}

impl pointer_rule::Mark for SessionMark {
    fn present(&self) -> bool {
        // SAFETY: a null-terminated name.
        unsafe { GlobalFindAtomW(self.name.as_ptr()) != 0 }
    }
    /// Never added by this program.
    fn add(&self) -> bool {
        false
    }
    fn delete_one(&self) -> bool {
        // SAFETY: a null-terminated name; the atom just found.
        unsafe {
            let atom = GlobalFindAtomW(self.name.as_ptr());
            if atom == 0 {
                return false;
            }
            GlobalDeleteAtom(atom);
        }
        true
    }
}

/// The file of the program that owns window `hwnd`.
fn program_of(hwnd: HWND) -> Option<String> {
    let mut pid = 0;
    // SAFETY: plain calls; the process handle is closed; the buffer's size is passed.
    unsafe {
        GetWindowThreadProcessId(hwnd, &mut pid);
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return None;
        }
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut len) != 0;
        CloseHandle(process);
        ok.then(|| String::from_utf16_lossy(&buf[..len as usize]))
    }
}

/// Windows' own explorer.exe (in Windows' folder, the system folder's parent), lower case.
fn windows_explorer_exe() -> String {
    let mut buf = [0u16; 512];
    // SAFETY: the buffer's size is passed.
    let n = unsafe { windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW(buf.as_mut_ptr(), buf.len() as u32) } as usize;
    let system = PathBuf::from(String::from_utf16_lossy(&buf[..n.min(buf.len())]));
    let windows = system.parent().map_or_else(|| PathBuf::from("C:\\Windows"), Path::to_path_buf);
    windows.join("explorer.exe").to_string_lossy().to_lowercase()
}

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

#[cfg(test)]
mod tests {
    //! The watch mode's guard (the fourth round of the repairs after the outside review of
    //! 2026-12-12, 1), on named locks and places of the tests' own (never the real bar's), and a
    //! stand-in taskbar (never Windows' own).
    use super::*;
    use bevel_core::taskbar_record::{HidePlan, find_counted, hide_plan, places_for};
    use std::sync::atomic::AtomicU32;
    use std::sync::mpsc::channel;
    use std::time::Instant;

    /// A lock's and a place's names of this test's own.
    fn names(what: &str) -> (&'static str, &'static str) {
        let pid = std::process::id();
        let lock = Box::leak(format!("Local\\Bevel95 test watch lock {what} {pid}").into_boxed_str());
        let place = Box::leak(format!("Local\\Bevel95 test watch place {what} {pid}").into_boxed_str());
        (lock, place)
    }

    fn release(h: HANDLE) {
        // SAFETY: a handle `hold` gave this thread.
        unsafe {
            ReleaseMutex(h);
            CloseHandle(h);
        }
    }

    /// A taskbar shared by the threads of a test (the seam): takes every change.
    struct Shared(AtomicU32);

    impl Taskbar for Shared {
        fn present(&self) -> bool {
            true
        }
        fn stand_in_in_the_way(&self) -> bool {
            false
        }
        fn state(&self) -> u32 {
            self.0.load(Ordering::SeqCst)
        }
        fn set_state(&self, value: u32) {
            self.0.store(value, Ordering::SeqCst);
        }
        fn first_answers(&self) -> bool {
            true
        }
    }

    /// The new bar's `hide`, as platform/win/src/explorer.rs does it: under the lock (waited for at
    /// most `wait`, else nothing this time), the record read, the state recorded when there is none,
    /// then (after `slow`: a slow Explorer's probe) auto-hide switched on.
    fn bar_hide(lock: &str, wait: Duration, taskbar: &Shared, places: &Places, slow: impl FnOnce()) -> bool {
        let Some(h) = hold(lock, wait) else { return false };
        match hide_plan(&find_counted(places)) {
            HidePlan::Recorded => {}
            HidePlan::Record => std::fs::write(&places.list[0].path, format!("{}\n", taskbar.state())).unwrap(),
            HidePlan::LeaveAlone => {
                release(h);
                return false;
            }
        }
        slow();
        taskbar.set_state(AUTOHIDE);
        release(h);
        true
    }

    /// The person's original setting (auto-hide off) is lost when auto-hide is on with no record left.
    fn lost(taskbar: &Shared, places: &Places) -> bool {
        taskbar.state() & AUTOHIDE != 0 && find_counted(places).is_empty()
    }

    fn scratch(what: &str) -> (PathBuf, Places) {
        let base = std::env::temp_dir().join(format!("bevel95-watch-guard-{what}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let installed = base.join("Bevel95");
        std::fs::create_dir_all(&installed).unwrap();
        let places = places_for(None, &installed, true);
        (base, places)
    }

    #[test]
    fn the_watcher_does_nothing_while_the_lock_is_held_by_another() {
        let (lock, place) = names("lock");
        let (ready, is_ready) = channel();
        let (stop, stopped) = channel::<()>();
        let other = std::thread::spawn(move || {
            let h = hold(lock, Duration::from_secs(1)).expect("free");
            ready.send(()).unwrap();
            let _ = stopped.recv();
            release(h);
        });
        is_ready.recv().unwrap();
        let started = Instant::now();
        let done = only_locked(lock, Duration::from_millis(200), || place_held(place), || panic!("not done without the lock"));
        assert_eq!(done, None::<()>, "skipped, never on without the lock");
        assert!(started.elapsed() >= Duration::from_millis(150), "it waited its limit");
        stop.send(()).unwrap();
        other.join().unwrap();
        assert_eq!(only_locked(lock, Duration::from_secs(1), || place_held(place), || 7), Some(7), "done once the lock is free");
    }

    #[test]
    fn the_watcher_does_nothing_while_a_bar_holds_the_place() {
        let (lock, place) = names("place");
        assert!(!place_held(place));
        let bar = hold(place, Duration::ZERO).expect("the place made");
        assert!(place_held(place));
        assert_eq!(only_locked(lock, Duration::from_secs(1), || place_held(place), || panic!("not done while a bar holds the place")), None::<()>);
        // The lock was let go: another thread takes it at once.
        let other = std::thread::spawn(move || hold(lock, Duration::from_millis(100)).map(release).is_some());
        assert!(other.join().unwrap(), "the lock is not kept");
        release(bar);
        assert!(!place_held(place));
        assert_eq!(only_locked(lock, Duration::from_secs(1), || place_held(place), || 1), Some(1));
        // The watch mode's guard asks exactly this, with the real lock's name and wait.
        let src = include_str!("restore.rs");
        assert!(src.contains("Guard::Watch(place) => only_locked(RECORD_LOCK, RECORD_WAIT, || place_held(place), f)"));
        let watch = include_str!("watch.rs");
        assert!(watch.contains("restore::Guard::Watch(self.place)"));
        assert_eq!(watch.matches("restore_here(").count(), 1, "every attempt of the watch goes through `attempt`");
        // The strip's ABM_REMOVE (and its probe) only inside the guard.
        let here = &src[src.find("pub fn restore_here(").unwrap()..src.find("pub fn guarded<").unwrap()];
        let (inside, remove) = (here.find("guarded(guard, || {").unwrap(), here.find("SHAppBarMessage(ABM_REMOVE").unwrap());
        assert!(inside < remove && here.find("Windows.first_answers()").unwrap() > inside);
    }

    /// The interleaving the guard is for: an old bar's exit kept the record (Explorer slow), its
    /// watcher retries while a new bar (a Restart, an update) has taken the place and, holding the
    /// lock, waits on the slow Explorer before it switches auto-hide on. The old way (on without the
    /// lock after its wait) put the original back and removed the record in the middle: auto-hide on,
    /// no record. The watch mode's way leaves the record to the new bar; and a watcher that went first
    /// is seen whole by the new bar's `hide`.
    #[test]
    fn the_watcher_and_a_new_bar_never_leave_auto_hide_on_without_a_record() {
        let short = Duration::from_millis(200);
        for old_way in [true, false] {
            let (lock, place) = names(if old_way { "old" } else { "new" });
            let (base, places) = scratch(if old_way { "old" } else { "new" });
            std::fs::write(&places.list[0].path, "0\n").unwrap();
            let taskbar = std::sync::Arc::new(Shared(AtomicU32::new(AUTOHIDE)));
            // The new bar: its place, then its `hide` under the lock, slow before the switch.
            let bar_place = hold(place, Duration::ZERO).expect("the place made");
            let (inside, is_inside) = channel();
            let (go, gone) = channel::<()>();
            let (t, p) = (taskbar.clone(), places.clone());
            let bar = std::thread::spawn(move || {
                bar_hide(lock, Duration::from_secs(1), &t, &p, || {
                    inside.send(()).unwrap();
                    let _ = gone.recv();
                })
            });
            is_inside.recv().unwrap();
            // The watcher's attempt meanwhile.
            let restore = || bevel_core::taskbar_record::restore_with(&*taskbar, &places, &|_| {});
            if old_way {
                let held = hold(lock, short);
                assert!(held.is_none());
                restore();
            } else {
                assert_eq!(only_locked(lock, short, || place_held(place), restore), None);
            }
            go.send(()).unwrap();
            assert!(bar.join().unwrap());
            if old_way {
                assert!(lost(&taskbar, &places), "the old way: auto-hide on, no record (the fault this guards against)");
                release(bar_place);
            } else {
                assert!(!lost(&taskbar, &places), "the record stays for the new bar's own exit");
                // Once the bar's hide is done the place is still held: still nothing.
                assert_eq!(only_locked(lock, short, || place_held(place), restore), None);
                assert_eq!(std::fs::read_to_string(&places.list[0].path).unwrap(), "0\n");
                // The new bar's exit puts the person's setting back.
                release(bar_place);
                assert_eq!(only_locked(lock, short, || place_held(place), restore), Some(Restored::PutBack));
                assert_eq!(taskbar.state(), 0);
            }
            std::fs::remove_dir_all(base).unwrap();
        }
        // The mirror: the watcher went first (no bar held the place under the lock) and restores
        // slowly; a new bar takes the place meanwhile and its `hide` waits for the lock. It sees the
        // watcher's work whole: no record, auto-hide off, so it records "off" (the person's own) and
        // switches auto-hide on with that record.
        let (lock, place) = names("mirror");
        let (base, places) = scratch("mirror");
        std::fs::write(&places.list[0].path, "0\n").unwrap();
        let taskbar = std::sync::Arc::new(Shared(AtomicU32::new(AUTOHIDE)));
        let (inside, is_inside) = channel();
        let (go, gone) = channel::<()>();
        let (t, p) = (taskbar.clone(), places.clone());
        let watcher = std::thread::spawn(move || {
            only_locked(lock, Duration::from_secs(1), || place_held(place), || {
                inside.send(()).unwrap();
                let _ = gone.recv();
                bevel_core::taskbar_record::restore_with(&*t, &p, &|_| {})
            })
        });
        is_inside.recv().unwrap();
        let bar_place = hold(place, Duration::ZERO).expect("the place made");
        let (t, p) = (taskbar.clone(), places.clone());
        let bar = std::thread::spawn(move || bar_hide(lock, Duration::from_secs(10), &t, &p, || {}));
        std::thread::sleep(Duration::from_millis(100));
        go.send(()).unwrap();
        assert_eq!(watcher.join().unwrap(), Some(Restored::PutBack));
        assert!(bar.join().unwrap());
        assert!(!lost(&taskbar, &places));
        assert_eq!(std::fs::read_to_string(&places.list[0].path).unwrap(), "0\n", "the person's own, recorded by the new bar");
        release(bar_place);
        std::fs::remove_dir_all(base).unwrap();
    }
}
