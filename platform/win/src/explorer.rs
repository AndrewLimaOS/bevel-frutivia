//! Hiding the Windows taskbar while ours runs, and always putting it back.
//!
//! Hiding its window is not enough: it would still reserve its strip at the bottom of the
//! screen. So, like RetroBar (its ManagedShell library, `ExplorerHelper`), we also switch it
//! to auto-hide, which frees the strip. Auto-hide is the user's own setting, so its original
//! value is written to a file *before* it is changed, and every way out (normal exit,
//! sign-out, crash, the watchdog, `bevel95 --restore`) puts it back from that file.

use std::fs;
use std::path::{Path, PathBuf};

use bevel_winkit::state_file;
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::Shell::{ABM_GETSTATE, ABM_SETSTATE, ABS_AUTOHIDE, APPBARDATA, SHAppBarMessage};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, GetPropW, HWND_TOPMOST, IsWindowVisible, SW_HIDE, SW_SHOWNA, SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOSIZE, SetWindowPos, ShowWindowAsync,
};

use crate::log::{Home, log};
use crate::util::wide;

// The record's reading and deciding, and putting it back through the seam `Taskbar`, are the
// core's (`bevel_core::taskbar_record`, 2026-12-06), shared with restore-taskbar.exe, which needs no
// other file of Bevel95's; the Windows calls stay here.
use bevel_core::taskbar_record::{
    First, HidePlan, LOOK_WAITS, Place, Places, Pretend, RECORD_LOCK, RECORD_WAIT, RESTORE_WAITS, Record, SEEN_FILE, STATE_FILE, Waits,
    find, find_counted, first_answers_by, hide_plan, known_original,
};
#[cfg(test)]
use bevel_core::taskbar_record::{RestorePlan, TRIES, USED_NOTE, restore_plan, same_folder, used_note};
#[cfg(test)]
use bevel_core::taskbar_report::Setting;
// (`Kept`: for the tests here and in install.rs since the watchdog went, 2026-12-08.)
#[cfg_attr(not(test), allow(unused_imports))]
pub use bevel_core::taskbar_record::{Kept, Restored, STAND_IN_MARK, Taskbar};

/// Where a record of the Windows taskbar's original auto-hide state can be (its existence means
/// "Bevel95 changed the setting and has not put it back yet").
///
/// **One per-user place since 2026-12-06**: the record belongs to the signed-in person's Windows,
/// not to a copy, so every copy (installed, portable, started from anywhere) writes, reads and
/// removes it in the same place, `%LOCALAPPDATA%\Bevel95\windows-taskbar-state.txt`, under the
/// one named lock (`RECORD_LOCK`). It is where the installed copy always kept it, so an installed
/// copy's old record is the same file. Before, a portable copy wrote its record into its own
/// folder, which could go away with the folder (a zip program's temporary folder, a USB stick):
/// the next start then found auto-hide on with no record and took it for the person's own.
/// A record an older portable copy left in its own folder is still read and honoured (the oldest
/// understood record is the original, as before) and removed with the shared one once the setting
/// was put back.
fn places() -> Places {
    let home = crate::log::home();
    let exe = std::env::current_exe().ok();
    let exe_dir = exe.as_deref().and_then(Path::parent);
    places_for(&home, exe_dir, &crate::log::installed_dir())
}

/// Where the records can be for a run whose data folder is `home` (`exe_dir`: the folder of this
/// bevel95.exe): the per-user place first (written and removed), then the old place of this
/// copy's own folder when that is another folder (a portable copy's, or, while the data folder is
/// not known, the folder beside the program: the fifth safety review of 2026-11-18, A1), read and
/// removed. `known`: only then may `hide` write a record. The note of a used record (an older
/// portable copy's, `USED_NOTE`) is read in the copy's own folder; it is no longer written.
fn places_for(home: &Home, exe_dir: Option<&Path>, installed: &Path) -> Places {
    let own = match home {
        Home::Installed => None,
        Home::Portable(dir) => Some(dir.as_path()),
        Home::NotKnown => exe_dir,
    };
    bevel_core::taskbar_record::places_for(own, installed, *home != Home::NotKnown)
}

/// Writes the record of `original` in `place` (the safe way, through to the disk; its folder made
/// when it is missing: a portable copy on a PC where Bevel95 was never installed) and reads it
/// back: true only when it is there for certain.
fn record(place: &Place, original: u32) -> Result<(), String> {
    if let Some(folder) = place.path.parent() {
        fs::create_dir_all(folder).map_err(|e| format!("its folder could not be made ({e})"))?;
    }
    state_file::write_whole(&place.path, format!("{original}\n").as_bytes()).map_err(|e| e.to_string())?;
    match find(std::slice::from_ref(place)).first().map(|f| f.record) {
        Some(Record::Original(v)) if v == original => Ok(()),
        _ => Err("it did not read back".into()),
    }
}

thread_local! {
    /// This thread holds `RECORD_LOCK` (a panic inside `hide` runs the hook's `restore` here).
    static HOLDING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The lock held, until dropped.
struct Held(windows_sys::Win32::Foundation::HANDLE);

impl Drop for Held {
    fn drop(&mut self) {
        HOLDING.with(|h| h.set(false));
        // SAFETY: our own handle to a mutex this thread owns.
        unsafe {
            windows_sys::Win32::System::Threading::ReleaseMutex(self.0);
            windows_sys::Win32::Foundation::CloseHandle(self.0);
        }
    }
}

/// Takes the named lock `name`, waiting at most `limit`. None when this thread holds it already (a
/// panic in the middle of `hide`: no wait at all), the limit ran out or the lock could not be
/// made. A lock left by a program that ended holding it (abandoned) is taken all the same: the
/// record is written whole, so it is never half there.
fn hold(name: &str, limit: std::time::Duration) -> Option<Held> {
    use windows_sys::Win32::Foundation::{CloseHandle, WAIT_ABANDONED, WAIT_OBJECT_0};
    use windows_sys::Win32::System::Threading::{CreateMutexW, WaitForSingleObject};
    if HOLDING.with(std::cell::Cell::get) {
        return None;
    }
    let wide_name = wide(name);
    // SAFETY: a null-terminated name; the handle is closed by `Held` or here.
    unsafe {
        let h = CreateMutexW(null(), 0, wide_name.as_ptr());
        if h.is_null() {
            crate::log::log_win32("CreateMutexW(the taskbar record's lock)");
            return None;
        }
        match WaitForSingleObject(h, limit.as_millis().min(u128::from(u32::MAX - 1)) as u32) {
            WAIT_OBJECT_0 | WAIT_ABANDONED => {
                HOLDING.with(|c| c.set(true));
                Some(Held(h))
            }
            _ => {
                CloseHandle(h);
                None
            }
        }
    }
}

/// Logged once per program run: the records could not be understood.
static LEFT_ALONE_LOGGED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Logged once per program run: the setting could not be read for certain before a record.
static UNKNOWN_LOGGED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The main Windows taskbar window: the first "Shell_TrayWnd" that is not our stand-in.
pub fn main_tray() -> HWND {
    let class = wide("Shell_TrayWnd");
    let mark = wide(STAND_IN_MARK);
    let mut after: HWND = null_mut();
    loop {
        // SAFETY: valid null-terminated strings; `after` is null or a window this loop just found.
        unsafe {
            after = FindWindowExW(null_mut(), after, class.as_ptr(), null());
            if after.is_null() || GetPropW(after, mark.as_ptr()).is_null() {
                return after;
            }
        }
    }
}

/// Explorer's own taskbar window: the first "Shell_TrayWnd" that is not one of Bevel95's stand-ins
/// and whose process is Windows' own explorer.exe (the file in Windows' folder); another taskbar
/// program's window of that class is never taken. Nothing is sent to any window here (the windows
/// are found by class, their process asked of Windows), so a hung Explorer cannot hold it up.
/// Null when there is none.
pub fn explorer_tray() -> HWND {
    let class = wide("Shell_TrayWnd");
    let mark = wide(STAND_IN_MARK);
    let explorer = windows_explorer_exe();
    let mut after: HWND = null_mut();
    loop {
        // SAFETY: valid null-terminated strings; `after` is null or a window this loop just found.
        let (found, marked) = unsafe {
            after = FindWindowExW(null_mut(), after, class.as_ptr(), null());
            (after, !after.is_null() && !GetPropW(after, mark.as_ptr()).is_null())
        };
        if found.is_null() {
            return null_mut();
        }
        if !marked && Path::new(&crate::window_list::program_path(found).to_lowercase()) == explorer.as_path() {
            return found;
        }
    }
}

/// Windows' own explorer.exe, in Windows' folder (the system folder's parent). Compared without
/// regard to case, as Windows names files.
fn windows_explorer_exe() -> PathBuf {
    let system = PathBuf::from(bevel_winkit::shell::system_program("explorer.exe"));
    let windows = system.parent().and_then(Path::parent).map_or_else(|| PathBuf::from("C:\\Windows"), Path::to_path_buf);
    PathBuf::from(windows.join("explorer.exe").to_string_lossy().to_lowercase())
}

/// All Windows taskbar windows: the main one plus one per extra monitor.
fn trays() -> Vec<HWND> {
    let mut out = Vec::new();
    let main = main_tray();
    if !main.is_null() {
        out.push(main);
    }
    let class = wide("Shell_SecondaryTrayWnd");
    let mut after: HWND = null_mut();
    loop {
        // SAFETY: valid class name; `after` is null or a window this loop just found.
        after = unsafe { FindWindowExW(null_mut(), after, class.as_ptr(), null()) };
        if after.is_null() {
            return out;
        }
        out.push(after);
    }
}

fn appbar_data(hwnd: HWND) -> APPBARDATA {
    APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: hwnd, ..Default::default() }
}

/// The taskbar's auto-hide/always-on-top bits (ABM_GETSTATE).
fn state(tray: HWND) -> u32 {
    let mut abd = appbar_data(tray);
    // SAFETY: a correctly sized APPBARDATA.
    unsafe { SHAppBarMessage(ABM_GETSTATE, &mut abd) as u32 }
}

fn set_state(tray: HWND, state: u32) {
    let mut abd = appbar_data(tray);
    abd.lParam = state as isize;
    // SAFETY: a correctly sized APPBARDATA.
    unsafe { SHAppBarMessage(ABM_SETSTATE, &mut abd) };
}

/// Windows' own taskbar windows by their class names (the main one, not Bevel95's stand-in, and
/// how many on other screens): for the log (`start_failure`).
pub fn taskbar_windows() -> bevel_core::start_failure::TaskbarWindows {
    let all = trays();
    let main = !main_tray().is_null();
    bevel_core::start_failure::TaskbarWindows { main, secondary: all.len() - usize::from(main) }
}

/// True if any Windows taskbar window is showing.
pub fn any_visible() -> bool {
    // SAFETY: IsWindowVisible accepts any handle, even a stale one.
    trays().into_iter().any(|h| unsafe { IsWindowVisible(h) } != 0)
}

/// Frees the Windows taskbar's strip (auto-hide) and hides its windows. Safe to repeat:
/// the original setting is recorded only once, before the first change. True when auto-hide was
/// switched on by this call (Explorer then works the work area out after it returns: the bar's
/// look at its strip waits, `bar_place::Watch::settle`).
pub fn hide() -> bool {
    // After a panic the screen has been given back and the bar is ending: it stays given back.
    if bevel_winkit::panic::happened() {
        return false;
    }
    let Some(_held) = hold(RECORD_LOCK, RECORD_WAIT) else {
        log("hide: the restore of the Windows taskbar did not finish within a second; not hidden this time");
        return false;
    };
    // Again, now that a restore cannot run beside this (a panic hook's restore went first).
    if bevel_winkit::panic::happened() {
        return false;
    }
    let tray = main_tray();
    if tray.is_null() {
        log("hide: the Windows taskbar window was not found (is Explorer running?)");
        return false;
    }
    let places = places();
    if !places.known {
        // Never: the bar runs only once its data folder is known. Nothing is hidden then.
        return false;
    }
    SWITCHED_ON.with(|s| s.set(false));
    hide_with(&Windows, &places);
    for h in trays() {
        // SAFETY: hiding another process's window; harmless if it has gone away. Posted, so a
        // hung Explorer cannot hang us.
        unsafe { ShowWindowAsync(h, SW_HIDE) };
    }
    SWITCHED_ON.with(|s| s.replace(false))
}

thread_local! {
    /// `hide_with` switched auto-hide on (ABM_SETSTATE) in this call: `hide`'s answer.
    static SWITCHED_ON: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// How many hides in a row found Windows' auto-hide answer unknown (0: none, or a certain
    /// answer came since): the bar's tick asks again while `ask_again_due`.
    static UNKNOWN_TRIES: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// How many times an unknown auto-hide answer is asked again (on the bar's 2-second tick: about a
/// minute), then no more until something else hides the taskbar again.
const ASK_AGAIN_MOST: u32 = 30;

/// Whether the last hide found Windows' auto-hide answer unknown and it is to be asked again now
/// (a review of round 1 of the repairs after an outside review of 2026-12-12: the taskbar's windows
/// were hidden, but its strip could stay reserved for the whole run).
pub fn ask_again_due() -> bool {
    UNKNOWN_TRIES.with(|t| (1..ASK_AGAIN_MOST).contains(&t.get()))
}

/// Whether Explorer's own taskbar window `tray` answers now: not counted as hung by Windows, and a
/// WM_NULL answered within 200 ms. Asked before the bar's look at its strip makes a correction
/// (the review of 2026-12-08, finding 4: each correction's calls wait up to 2 s each for a slow
/// Explorer); a taskbar that does not answer is looked at again later instead.
pub fn answers(tray: HWND) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{IsHungAppWindow, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_NULL};
    if tray.is_null() {
        return false;
    }
    let mut result = 0usize;
    // SAFETY: plain calls on another process's window (a stale handle fails harmlessly); WM_NULL
    // carries nothing.
    unsafe { IsHungAppWindow(tray) == 0 && SendMessageTimeoutW(tray, WM_NULL, 0, 0, SMTO_ABORTIFHUNG, 200, &mut result) != 0 }
}

/// Windows' taskbar's auto-hide setting as Explorer gives it (ABM_GETSTATE), only when that is safe
/// and certain: Bevel95's stand-in is the first "Shell_TrayWnd" (so the question goes through its
/// time-limited `tray::forward`, never straight to Explorer without a limit) and passes it on to
/// Explorer's own window, and the answer arrived in time (a message not taken reads 0, which would
/// look like "off"). None otherwise: the rectangle decides (`bar_place::windows_reserves`). The
/// first window (a stand-in, perhaps a hung bar's) is proven to answer right before the question.
pub fn autohide_now() -> Option<bool> {
    let tray = explorer_tray();
    if tray.is_null() || !stand_in_first() || main_tray() != tray || !first_answers_of(TRAY_CLASS, LOOK_WAITS) {
        return None;
    }
    let before = crate::tray::not_taken();
    let s = state(tray);
    (crate::tray::not_taken() == before).then_some(s & ABS_AUTOHIDE != 0)
}

/// `hide`'s record and setting, through the seam `taskbar`: the original is recorded first when
/// no record counts, and only a record that is there for certain lets auto-hide be switched on. A
/// record left from an earlier run (a sign-out whose restore did not take, a power cut) counts as
/// it is: the state Windows has now, perhaps auto-hide switched on by Bevel95, is never recorded
/// as the person's own (the audit of 2026-12-02, finding 2). True when auto-hide may be on.
fn hide_with(taskbar: &dyn Taskbar, places: &Places) -> bool {
    let found = find_counted(places);
    let shared = &places.list[0];
    // Unrecorded, the setting could not be put back: it is left alone (the Windows taskbar then
    // still reserves its strip of the screen; its windows are hidden all the same).
    let not_saved = |e: String| {
        log(&format!(
            "could not save the Windows taskbar's state to {}: {e}; its auto-hide setting is left alone",
            crate::log::path_kind(&shared.path)
        ));
        false
    };
    let recorded = match hide_plan(&found) {
        HidePlan::Recorded => {
            // The original must be in the per-user place, which no folder takes away with it: an
            // older portable copy's record in its own folder is copied there first.
            let original = known_original(&found).unwrap_or_default();
            if found.iter().any(|f| f.place.shared && f.record == Record::Original(original)) {
                true
            } else {
                match record(shared, original) {
                    Ok(()) => {
                        log(&format!("the record of the Windows taskbar's original state ({original}) in this copy's folder is now kept in the per-user place too"));
                        true
                    }
                    Err(e) => not_saved(e),
                }
            }
        }
        HidePlan::Record => {
            // Only a certain answer is recorded as the person's own setting; an unknown one (a
            // stand-in's passing-on that ran out of time reads 0, "off") is never recorded as known:
            // nothing is recorded or changed this time, and a later hide asks again (an outside
            // review of 2026-12-12, finding 20).
            // The first taskbar window (the one the question reaches) is proven to answer first: a
            // hung bar's stand-in is never asked (a review of round 2 of the repairs after an outside
            // review of 2026-12-12).
            let known = if taskbar.first_answers() { taskbar.state_known() } else { None };
            let Some(original) = known else {
                if !UNKNOWN_LOGGED.swap(true, std::sync::atomic::Ordering::SeqCst) {
                    log("hide: Windows' taskbar's setting could not be read for certain (Explorer did not answer in time); nothing recorded, its auto-hide setting is left alone this time and asked again on the next ticks");
                }
                ask_again_later();
                return false;
            };
            UNKNOWN_TRIES.with(|t| t.set(0));
            match record(shared, original) {
                Ok(()) => {
                    if original & ABS_AUTOHIDE != 0 {
                        // Set to hide itself already, and no record of Bevel95's: kept as the
                        // person's own setting (it may be; no question is asked), said plainly, and
                        // remembered once for a diagnosis (`SEEN_FILE`).
                        log(&format!(
                            "saved the Windows taskbar's original state ({original}): it was set to hide itself already, with no \
                             record of Bevel95's; kept as the person's own setting"
                        ));
                        note_seen(shared);
                    } else {
                        log(&format!("saved the Windows taskbar's original state ({original})"));
                        // Not set to hide itself now: an older note that it was is no longer true,
                        // and would make a later exit take auto-hide for the person's own (S6).
                        forget_seen(shared);
                    }
                    true
                }
                Err(e) => not_saved(e),
            }
        }
        HidePlan::LeaveAlone => {
            if !LEFT_ALONE_LOGGED.swap(true, std::sync::atomic::Ordering::SeqCst) {
                log("hide: the record of the Windows taskbar's original state cannot be understood; its auto-hide setting is \
                     left alone this time (the restore at the end switches auto-hide off and removes the record)");
            }
            false
        }
    };
    // Each call that waits on the first taskbar window comes right after it answered; one that does
    // not answer leaves the setting as it is this time, and the tick asks again.
    if recorded {
        if !taskbar.first_answers() {
            ask_again_later();
        } else if taskbar.state() & ABS_AUTOHIDE != 0 {
            UNKNOWN_TRIES.with(|t| t.set(0));
        } else if taskbar.first_answers() {
            taskbar.set_state(ABS_AUTOHIDE);
            SWITCHED_ON.with(|s| s.set(true));
            UNKNOWN_TRIES.with(|t| t.set(0));
        } else {
            ask_again_later();
        }
    }
    recorded
}

/// The last hide could not finish for an answer it did not get: the bar's tick asks again
/// (`ask_again_due`), a bounded number of times. A hide for another reason (Explorer restarted, the
/// taskbar popped up, a switch back) starts the count afresh, so the tick's asking can begin again
/// after it stopped; the tick's own tries count on.
fn ask_again_later() {
    let retrying = RETRYING.with(std::cell::Cell::get);
    UNKNOWN_TRIES.with(|t| t.set(if retrying { t.get().saturating_add(1) } else { 1 }));
    if UNKNOWN_TRIES.with(|t| t.get()) == ASK_AGAIN_MOST && !STOPPED_LOGGED.swap(true, std::sync::atomic::Ordering::SeqCst) {
        log("hide: Windows' taskbar's setting stayed unknown; it is no longer asked on the tick (its strip may stay reserved until Explorer answers; asked again at the next hide, when the taskbar shows or Explorer restarts)");
    }
}

thread_local! {
    /// The hide running now is the tick's ask again (`ask_again_on_tick`).
    static RETRYING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Logged once per program run: the tick stopped asking.
static STOPPED_LOGGED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Logged once per program run: a tick's ask was skipped because Explorer did not answer.
static SKIPPED_LOGGED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The bar's 2-second tick, while the last hide's answer is unknown (`ask_again_due`): asked again
/// only when Explorer's own taskbar answers now (`answers`: IsHungAppWindow, then WM_NULL within
/// 200 ms), so a slow Explorer right after sign-in never holds the bar's thread for the stand-in's
/// 2 s passing-on (a review of round 2 of the repairs after an outside review of 2026-12-12: up to
/// a minute of a frozen bar and 30 log lines). A skipped tick counts as a try: after
/// `ASK_AGAIN_MOST` ticks (about a minute) the tick stops until another hide starts afresh.
pub fn ask_again_on_tick(answers: impl FnOnce() -> bool, hide: impl FnOnce()) {
    if !ask_again_due() {
        return;
    }
    if answers() {
        RETRYING.with(|r| r.set(true));
        hide();
        RETRYING.with(|r| r.set(false));
    } else {
        if !SKIPPED_LOGGED.swap(true, std::sync::atomic::Ordering::SeqCst) {
            log("hide: Windows' taskbar does not answer yet; its setting is asked again on a later tick");
        }
        RETRYING.with(|r| r.set(true));
        ask_again_later();
        RETRYING.with(|r| r.set(false));
    }
}

/// A start that finds Windows' taskbar NOT set to hide itself (with no record of Bevel95's) removes
/// the note of an earlier start that found it on (`SEEN_FILE`): the note now means "the person's own
/// setting is auto-hide", which the exit's check reads (`known_now`; the review of 2026-12-06, S6).
fn forget_seen(shared: &Place) {
    let path = shared.path.with_file_name(SEEN_FILE);
    if fs::symlink_metadata(&path).is_ok_and(|m| m.is_file()) {
        match fs::remove_file(&path) {
            Ok(()) => log(&format!("removed {SEEN_FILE}: Windows' taskbar is no longer set to hide itself")),
            Err(e) => log(&format!("could not remove {SEEN_FILE} ({e})")),
        }
    }
}

/// The first time a start finds Windows' taskbar set to hide itself with no record of Bevel95's,
/// one line in the per-user `SEEN_FILE` beside the record says so and when (written once; removed by
/// a start that finds auto-hide off, `forget_seen`, and by Remove), so the README and a diagnosis can
/// tell: after a lost record (an older Bevel95's), auto-hide stays on until the person switches it
/// off; and the exit's check knows auto-hide is the person's own (S6).
fn note_seen(shared: &Place) {
    let path = shared.path.with_file_name(SEEN_FILE);
    if !matches!(state_file::read(&path), state_file::Read::Missing) {
        return;
    }
    let mut t = windows_sys::Win32::Foundation::SYSTEMTIME::default();
    // SAFETY: a valid out-pointer.
    unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t) };
    let date = format!("{:04}-{:02}-{:02} {:02}:{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute);
    match state_file::write_whole(&path, seen_line(&date).as_bytes()) {
        Ok(()) => log(&format!("noted once in {SEEN_FILE}: Windows' taskbar was set to hide itself with no record of Bevel95's")),
        Err(e) => log(&format!("could not note in {SEEN_FILE} that Windows' taskbar was set to hide itself ({e})")),
    }
}

/// `SEEN_FILE`'s one line.
fn seen_line(date: &str) -> String {
    format!(
        "{date}: Windows' taskbar was set to hide itself (auto-hide) when Bevel95 started, with no record of Bevel95's; \
         kept as your own setting. To show it always: Settings > Personalization > Taskbar > Taskbar behaviors, untick \
         \"Automatically hide the taskbar\".\r\n"
    )
}

/// Windows' own taskbar.
struct Windows;

impl Taskbar for Windows {
    /// Windows' own taskbar: a "Shell_TrayWnd" of Windows' explorer.exe, never another taskbar
    /// program's window of that class (the review of 2026-12-03, C3).
    fn present(&self) -> bool {
        !explorer_tray().is_null()
    }
    /// Bevel95's stand-in, or another program's "Shell_TrayWnd", is the first one Windows finds:
    /// SHAppBarMessage then talks to it, not to Explorer.
    fn stand_in_in_the_way(&self) -> bool {
        stand_in_first() || main_tray() != explorer_tray()
    }
    fn state(&self) -> u32 {
        state(main_tray())
    }
    /// Certain only when the first taskbar window that is not Bevel95's stand-in is Explorer's own,
    /// and, with the stand-in in front, its passing-on was taken in time (`tray::not_taken`, as
    /// `autohide_now` asks).
    fn state_known(&self) -> Option<u32> {
        let tray = main_tray();
        if tray.is_null() || tray != explorer_tray() {
            return None;
        }
        let before = crate::tray::not_taken();
        let s = state(tray);
        (crate::tray::not_taken() == before).then_some(s)
    }
    fn set_state(&self, value: u32) {
        set_state(main_tray(), value);
    }
    fn pause(&self) {
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    /// The REAL first "Shell_TrayWnd", as SHAppBarMessage finds it (no stand-in skipped), answers
    /// now (`first_answers_of`).
    fn first_answers(&self) -> bool {
        first_answers_of(TRAY_CLASS, RESTORE_WAITS)
    }
}

/// The class of Windows' taskbar window (and of Bevel95's stand-ins).
const TRAY_CLASS: &str = "Shell_TrayWnd";

/// Whether the first "Shell_TrayWnd" answers now, with a restore's waits (asked before the bar's
/// own ABM_REMOVE at its end, which also waits on that window without a limit).
pub fn first_window_answers() -> bool {
    first_answers_of(TRAY_CLASS, RESTORE_WAITS)
}

/// Whether the first "Shell_TrayWnd" answers now, quickly: Windows' hung count at once, then a
/// WM_NULL with a look's short wait (`LOOK_WAITS`). The bar's wait at its exit asks this every
/// `taskbar_record::EXIT_LOOK` (`bar::wait_for_explorer_at_exit`).
pub fn first_window_answers_soon() -> bool {
    first_answers_of(TRAY_CLASS, LOOK_WAITS)
}

/// Whether the first "Shell_TrayWnd" answers within `waits` (appbar.rs chooses them per call:
/// `RESTORE_WAITS` before a reservation or the strip given back, `LOOK_WAITS` before a move).
pub fn first_window_answers_within(waits: Waits) -> bool {
    first_answers_of(TRAY_CLASS, waits)
}

/// The same probe on the first window of a made-up class (appbar.rs's tests: never the taskbar).
#[cfg(test)]
pub(crate) fn first_of_class_answers(class: &str, waits: Waits) -> bool {
    first_answers_of(class, waits)
}

/// One more restore at the bar's exit, after it gave up its place (`bar::wait_for_explorer_at_exit`):
/// only WITH the record's lock (not had within `RECORD_WAIT`: `Again::Busy`, nothing done) and only
/// while no bar holds `place`, asked under the lock (`Again::NewBar`, nothing done: a new bar started
/// meanwhile owns the record). The same guard as the watcher's (restore-taskbar.exe `Guard::Watch`):
/// a new bar's `hide` reads the record only under the same lock, so it sees this restore whole or not
/// at all.
pub fn restore_unless_a_bar_runs(place: &str) -> bevel_core::taskbar_record::Again {
    use bevel_core::taskbar_record::Again;
    let Some(_held) = hold(RECORD_LOCK, RECORD_WAIT) else { return Again::Busy };
    if place_held(place) {
        return Again::NewBar;
    }
    Again::Done(restore_through(&Windows, &places(), &show_trays))
}

/// Whether a bar (of any copy) holds the place `name` now: the named mutex exists (one made by a bar
/// started with higher rights cannot be opened here: held too).
fn place_held(name: &str) -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, ERROR_ACCESS_DENIED, GetLastError};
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

// The probe of the first window of `class` (the seam: the tests give a made-up class). The same code
// is in programs/taskbar-restore/src/restore.rs; a test there keeps the two equal.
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

/// Whether the first "Shell_TrayWnd" Windows finds (the one SHAppBarMessage talks to) is one of
/// Bevel95's stand-ins.
fn stand_in_first() -> bool {
    let class = wide("Shell_TrayWnd");
    let mark = wide(STAND_IN_MARK);
    // SAFETY: valid null-terminated strings; GetPropW takes any handle.
    unsafe {
        let first = FindWindowExW(null_mut(), null_mut(), class.as_ptr(), null());
        !first.is_null() && !GetPropW(first, mark.as_ptr()).is_null()
    }
}

/// The record's decision carried out through the seam `taskbar` (the caller holds the lock), with
/// this program's log: `bevel_core::taskbar_record::restore_with` (put back, READ BACK, and only
/// then the records retired; through Bevel95's own stand-in only asked, the record kept).
fn restore_with(taskbar: &dyn Taskbar, places: &Places) -> Restored {
    bevel_core::taskbar_record::restore_with(taskbar, places, &|line| log(line))
}

/// Remove's restore (the audit of 2026-12-02, finding 1): the installed folder `dir`'s record, if
/// there is one, is put back FIRST, under the record's lock, by the same code as `--restore`, and
/// read back; only then may the record be deleted. In Setup's test mode (`BEVEL95_SETUP_TEST`: a
/// scratch folder) Windows' taskbar is never touched: a stand-in taskbar that takes every change
/// answers instead.
/// Whether another copy's bar runs now (its stand-in notification area is the first one Windows
/// finds): Remove then removes nothing and asks the person to close it first, so that the installed
/// copy's record is never kept while that bar keeps auto-hide on, to be trusted later as the
/// person's setting (the review of 2026-12-03, C1). Never in Setup's test mode.
pub fn other_bar_running() -> bool {
    std::env::var_os("BEVEL95_SETUP_TEST").is_none() && stand_in_first()
}

pub fn restore_before_remove(dir: &Path) -> Restored {
    let _held = hold(RECORD_LOCK, RECORD_WAIT);
    let places = Places { list: vec![Place { path: dir.join(STATE_FILE), shared: true }], known: true, note: None };
    if std::env::var_os("BEVEL95_SETUP_TEST").is_some() {
        return restore_with(&Pretend::default(), &places);
    }
    let done = restore_through(&Windows, &places, &show_trays);
    show_trays();
    done
}

/// The plain words of what to do by hand when Windows' taskbar could not be given its auto-hide
/// setting back (Remove's message).
pub fn by_hand(autohide: bool) -> String {
    format!(
        "Windows' taskbar could not be given its own setting back just now. To set it by hand, open Settings > \
         Personalization > Taskbar > Taskbar behaviors and {} \"Automatically hide the taskbar\".",
        if autohide { "tick" } else { "untick" }
    )
}

/// Puts the Windows taskbar back: its original auto-hide setting (if we changed it) and its
/// windows. Never panics; safe to call any number of times, from any of our processes. The record
/// is removed only once the setting was read back as the record says (`restore_with`).
pub fn restore() -> Restored {
    // Waits for a `hide` running on another thread (at most `RECORD_WAIT`, then goes on as
    // before); inside `hide` on this very thread (its panic) it goes on at once.
    let held = hold(RECORD_LOCK, RECORD_WAIT);
    let done = restore_through(&Windows, &places(), &show_trays);
    drop(held);
    show_trays();
    done
}

/// The probe's waits at the session's end (WM_ENDSESSION): Windows allows a program only a few
/// seconds there, which Explorer's 5 s (`RESTORE_WAITS`) alone could pass; 1.5 s on this path only.
/// (The stand-in is stopped before; another bar's keeps its second.)
const SESSION_END_WAITS: Waits = Waits { stand_in: std::time::Duration::from_secs(1), other: std::time::Duration::from_millis(1500) };

/// Windows' own taskbar at the session's end: `Windows` with the session end's shorter probe.
struct AtSessionEnd;

impl Taskbar for AtSessionEnd {
    fn present(&self) -> bool {
        Windows.present()
    }
    fn stand_in_in_the_way(&self) -> bool {
        Windows.stand_in_in_the_way()
    }
    fn state(&self) -> u32 {
        Windows.state()
    }
    fn state_known(&self) -> Option<u32> {
        Windows.state_known()
    }
    fn set_state(&self, value: u32) {
        Windows.set_state(value);
    }
    fn pause(&self) {
        Windows.pause();
    }
    fn first_answers(&self) -> bool {
        first_answers_of(TRAY_CLASS, SESSION_END_WAITS)
    }
}

/// `restore` at WM_ENDSESSION (the session ends for certain): the same rules, with the probe's
/// shorter wait (`SESSION_END_WAITS`). A record kept is settled by the next start.
pub fn restore_at_session_end() -> Restored {
    let held = hold(RECORD_LOCK, RECORD_WAIT);
    let done = restore_through(&AtSessionEnd, &places(), &show_trays);
    drop(held);
    show_trays();
    done
}

/// Windows' taskbar windows shown FIRST (`show`: posted calls only, nothing waits), then the
/// record's decision (`restore_with`), which may wait on the first taskbar window. A hung bar left
/// alive for its file job keeps a stand-in that answers nothing: the taskbar is back all the same
/// (a review of round 1 of the repairs after an outside review of 2026-12-12: the person's restore
/// showed nothing while the state call waited).
fn restore_through(taskbar: &dyn Taskbar, places: &Places, show: &dyn Fn()) -> Restored {
    show();
    restore_with(taskbar, places)
}

// ---- Checking a restore (2026-12-06: the log said "restored" whatever had happened) ----

use bevel_core::taskbar_report::{self as report, LOOK_PAUSE, LOOKS, Outcome, View, look_with};
pub use bevel_core::taskbar_record::setting_of;

/// Windows' own taskbar, as it is now (nothing is changed here; IsWindowVisible sends nothing,
/// ABM_GETSTATE is asked only of Explorer's own window, never through a stand-in).
struct Live;

impl View for Live {
    fn explorer(&self) -> bool {
        !explorer_tray().is_null()
    }
    fn visible(&self) -> bool {
        let all = trays();
        // SAFETY: IsWindowVisible accepts any handle.
        !all.is_empty() && all.into_iter().all(|h| unsafe { IsWindowVisible(h) } != 0)
    }
    /// Asked only of Explorer's own window when it is the first one, right after it answered (a
    /// short wait: a look may be repeated); else not known.
    fn autohide(&self) -> Option<bool> {
        let tray = explorer_tray();
        (!tray.is_null() && !stand_in_first() && main_tray() == tray && first_answers_of(TRAY_CLASS, LOOK_WAITS))
            .then(|| state(tray) & ABS_AUTOHIDE != 0)
    }
    fn pause(&self) {
        std::thread::sleep(LOOK_PAUSE);
    }
}

/// What is known of the person's own setting besides the record: auto-hide is theirs when the
/// per-user note says a start found it on with no record of Bevel95's (`SEEN_FILE`; a start that
/// finds it off removes the note again, `hide_with`). The review of 2026-12-06, S6.
fn known_now() -> report::Known {
    report::Known { own_autohide: crate::log::installed_dir().join(SEEN_FILE).is_file() }
}

/// The outcome of a restore that did `restored`, looked at now (a second at most; at once when it is
/// as it should be, the person's own auto-hide included).
pub fn look_now(restored: Restored) -> Outcome {
    let setting = setting_of(restored);
    let known = known_now();
    report::outcome(setting, look_with(&Live, setting, known, LOOKS), known)
}

/// `restore`, then a look at what came of it: the bar's exit, the watchdog and `--restore` say
/// what was found (`taskbar_report::words`). Never for the panic hook or the session's end, which
/// must not wait.
pub fn restore_checked() -> Outcome {
    look_now(restore())
}

/// Shows Windows' taskbar windows again (posted calls only: nothing waits for any window).
pub fn show_trays() {
    for h in trays() {
        // SAFETY: showing another process's window without activating it. It goes back above
        // every window, as the Windows taskbar always is (our stand-in for its notification
        // area was kept above it while ours ran). Both are posted, so a hung Explorer cannot
        // hang us (this runs in the panic hook and the watchdog too).
        unsafe {
            ShowWindowAsync(h, SW_SHOWNA);
            SetWindowPos(
                h,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A scratch folder with an installed folder (the per-user place) and a portable copy's folder:
    /// the per-user place, and the portable copy's old place.
    fn scratch(name: &str) -> (PathBuf, [Place; 2]) {
        let dir = std::env::temp_dir().join(format!("bevel95-taskbar-record-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("portable")).unwrap();
        fs::create_dir_all(dir.join("installed")).unwrap();
        let shared = Place { path: dir.join("installed").join(STATE_FILE), shared: true };
        let old = Place { path: dir.join("portable").join(STATE_FILE), shared: false };
        (dir, [shared, old])
    }

    /// The places of a run: `list`, known, and an old note beside the copy when `note`.
    fn run_of(list: &[Place], note: Option<PathBuf>) -> Places {
        Places { list: list.to_vec(), known: true, note }
    }

    /// A taskbar for the tests (the seam): whether Explorer's is there, whether Bevel95's stand-in is
    /// in the way, whether it takes a change, and what it was told.
    struct Fake {
        present: std::cell::Cell<bool>,
        stand_in: bool,
        takes: bool,
        state: std::cell::Cell<u32>,
        told: std::cell::RefCell<Vec<u32>>,
        /// Its answer is not certain (a passing-on that ran out of time): `state` then reads 0.
        unknown: bool,
        /// The first taskbar window answers (false: a hung bar's stand-in, which would never answer
        /// the state calls: asking it is a failure of the test).
        answers: bool,
        /// A `first_answers` said yes and no call has been made since: every call that waits on the
        /// first window must come right after one (a review of round 2 of the repairs after an
        /// outside review of 2026-12-12).
        proven: std::cell::Cell<bool>,
    }

    impl Fake {
        fn new(state: u32) -> Fake {
            Fake {
                present: true.into(),
                stand_in: false,
                takes: true,
                state: state.into(),
                told: Vec::new().into(),
                unknown: false,
                answers: true,
                proven: false.into(),
            }
        }
        fn spend_proof(&self, what: &str) {
            assert!(self.answers, "a window that never answers was {what}");
            assert!(self.proven.replace(false), "{what} without a proof right before that the first window answers");
        }
    }

    impl Taskbar for Fake {
        fn present(&self) -> bool {
            self.present.get()
        }
        fn stand_in_in_the_way(&self) -> bool {
            self.stand_in
        }
        fn state(&self) -> u32 {
            self.spend_proof("asked its state");
            if self.unknown { 0 } else { self.state.get() }
        }
        fn state_known(&self) -> Option<u32> {
            self.spend_proof("asked its state");
            (!self.unknown).then(|| self.state.get())
        }
        fn first_answers(&self) -> bool {
            self.proven.set(self.answers);
            self.answers
        }
        fn set_state(&self, value: u32) {
            self.spend_proof("told a state");
            self.told.borrow_mut().push(value);
            if self.takes && !self.stand_in {
                self.state.set(value);
            }
        }
    }

    /// The audit of 2026-12-02, findings 1, 2 and 10, through the seam: the record goes only once
    /// Windows' taskbar itself read the setting back. Before, `restore` removed it whatever came of
    /// the call (a sign-out through a stand-in that did not answer, a taskbar that did not take
    /// it), and the next start saved "auto-hide on" as the person's own setting.
    #[test]
    fn the_record_goes_only_once_the_setting_is_read_back() {
        let (dir, places) = scratch("readback");
        let run = &run_of(&places[..1], None);
        let own = &places[..1];
        // Remove with no bar running: auto-hide still on (Bevel95's), the record says off.
        fs::write(&own[0].path, "0\n").unwrap();
        let taskbar = Fake::new(ABS_AUTOHIDE);
        assert_eq!(restore_with(&taskbar, run), Restored::PutBack);
        assert_eq!(taskbar.state.get(), 0, "put back");
        assert!(!own[0].path.exists(), "the record goes after it took");
        // Nothing to do without a record.
        assert_eq!(restore_with(&taskbar, run), Restored::Nothing);
        // A sign-out with the stand-in in the way (it did not answer in time): asked for, kept.
        fs::write(&own[0].path, "0\n").unwrap();
        let busy = Fake { stand_in: true, ..Fake::new(ABS_AUTOHIDE) };
        assert_eq!(restore_with(&busy, run), Restored::Kept { why: Kept::StandIn, autohide: false });
        assert_eq!(busy.told.borrow().as_slice(), [0], "asked once through the stand-in");
        assert!(own[0].path.exists(), "the record stays");
        // A taskbar that does not take the change: tried three times, the record stays.
        let stubborn = Fake { takes: false, ..Fake::new(ABS_AUTOHIDE) };
        assert_eq!(restore_with(&stubborn, run), Restored::Kept { why: Kept::NotTaken, autohide: false });
        assert_eq!(stubborn.told.borrow().len(), TRIES);
        assert!(own[0].path.exists());
        // Explorer down: nothing asked, the record stays; back: put back, the record goes.
        let down = Fake::new(ABS_AUTOHIDE);
        down.present.set(false);
        assert_eq!(restore_with(&down, run), Restored::Kept { why: Kept::NoTaskbar, autohide: false });
        assert!(down.told.borrow().is_empty());
        down.present.set(true);
        assert_eq!(restore_with(&down, run), Restored::PutBack);
        assert!(!own[0].path.exists());
        // The person's own auto-hide on (the record says so): put back as on, nothing to change.
        fs::write(&own[0].path, format!("{ABS_AUTOHIDE}\n")).unwrap();
        let already = Fake::new(ABS_AUTOHIDE);
        assert_eq!(restore_with(&already, run), Restored::PutBack);
        assert_eq!(already.state.get(), ABS_AUTOHIDE);
        fs::remove_dir_all(dir).unwrap();
    }

    /// A record left by a sign-out whose restore did not take: the next start keeps it as it is and
    /// never records the state Windows has now (auto-hide on, Bevel95's doing) as the person's own.
    #[test]
    fn a_leftover_record_is_kept_at_the_next_start() {
        let (dir, places) = scratch("leftover");
        let run = &run_of(&places[..1], None);
        let own = &places[..1];
        fs::write(&own[0].path, "0\n").unwrap();
        let taskbar = Fake::new(ABS_AUTOHIDE);
        SWITCHED_ON.with(|s| s.set(false));
        assert!(hide_with(&taskbar, run), "auto-hide may be on: the original is recorded");
        assert_eq!(fs::read_to_string(&own[0].path).unwrap(), "0\n", "the person's own setting, not today's");
        assert!(taskbar.told.borrow().is_empty(), "auto-hide is on already");
        assert!(!SWITCHED_ON.with(|s| s.get()), "nothing switched: the bar's look need not wait");
        // Without a record the state now is recorded first, then auto-hide switched on.
        fs::remove_file(&own[0].path).unwrap();
        let fresh = Fake::new(0);
        assert!(hide_with(&fresh, run));
        assert_eq!(fs::read_to_string(&own[0].path).unwrap(), "0\n");
        assert_eq!(fresh.state.get(), ABS_AUTOHIDE);
        assert!(SWITCHED_ON.with(|s| s.replace(false)), "switched on: the bar's look waits for Explorer to settle");
        fs::remove_dir_all(dir).unwrap();
    }

    /// An outside review of 2026-12-12, finding 20: a start whose question goes through the
    /// stand-in while Explorer does not answer in time reads 0, "auto-hide off". That unknown answer
    /// is never recorded as the person's own setting, and nothing is changed; once the answer is
    /// certain, the person's own setting (auto-hide on here) is recorded.
    #[test]
    fn an_unknown_answer_is_never_recorded_as_the_persons_setting() {
        let (dir, places) = scratch("unknown");
        let run = &run_of(&places[..1], None);
        let own = &places[..1];
        let lost = Fake { unknown: true, ..Fake::new(ABS_AUTOHIDE) };
        UNKNOWN_TRIES.with(|t| t.set(0));
        assert!(!ask_again_due());
        assert!(!hide_with(&lost, run), "nothing recorded: auto-hide is not switched");
        assert!(!own[0].path.exists(), "no record");
        assert!(lost.told.borrow().is_empty(), "the setting is left alone");
        // Marked: the tick asks again, a bounded number of times.
        assert!(ask_again_due(), "asked again on the next ticks");
        for _ in 1..ASK_AGAIN_MOST {
            ask_again_on_tick(|| true, || {
                hide_with(&lost, run);
            });
        }
        assert!(!ask_again_due(), "no longer asked after {ASK_AGAIN_MOST} tries");
        UNKNOWN_TRIES.with(|t| t.set(1));
        let answered = Fake::new(ABS_AUTOHIDE);
        assert!(hide_with(&answered, run));
        assert!(!ask_again_due(), "a certain answer ends the asking");
        assert_eq!(fs::read_to_string(&own[0].path).unwrap(), format!("{ABS_AUTOHIDE}\n"), "the person's own: on");
        fs::remove_dir_all(dir).unwrap();
    }

    /// `--restore` with a hung bar left alive for its file job (a review of round 1 of the repairs
    /// after an outside review of 2026-12-12): Windows' taskbar windows are shown before any call
    /// that may wait on the first taskbar window; a first window that never answers is not asked at
    /// all (the fake fails the test if it is), and the record stays for a later restore.
    #[test]
    fn a_restore_shows_the_taskbar_first_and_never_waits_on_a_hung_stand_in() {
        let (dir, places) = scratch("hung");
        let run = &run_of(&places[..1], None);
        fs::write(&places[0].path, "0\n").unwrap();
        // The order: shown while nothing was told yet.
        let taskbar = Fake::new(ABS_AUTOHIDE);
        let told_when_shown = std::cell::RefCell::new(Vec::new());
        let done = restore_through(&taskbar, run, &|| told_when_shown.borrow_mut().push(taskbar.told.borrow().len()));
        assert_eq!(done, Restored::PutBack);
        assert_eq!(told_when_shown.borrow().as_slice(), [0], "shown once, before the state call");
        assert_eq!(taskbar.told.borrow().as_slice(), [0], "then the setting was put back");
        // A hung stand-in first: shown, nothing asked, the record kept.
        fs::write(&places[0].path, "0\n").unwrap();
        let hung = Fake { stand_in: true, answers: false, ..Fake::new(ABS_AUTOHIDE) };
        let shown = std::cell::Cell::new(0);
        let done = restore_through(&hung, run, &|| shown.set(shown.get() + 1));
        assert_eq!(done, Restored::Kept { why: Kept::NoAnswer, autohide: false });
        assert_eq!(shown.get(), 1, "the taskbar was shown");
        assert!(hung.told.borrow().is_empty());
        assert!(places[0].path.exists(), "the record stays");
        fs::remove_dir_all(dir).unwrap();
    }

    /// A review of round 2 of the repairs after an outside review of 2026-12-12: a hide whose first
    /// taskbar window does not answer (a hung bar's stand-in in front) asks it nothing (the fake fails
    /// the test if it is asked), records nothing, changes nothing, and the tick asks again; with a
    /// record already there, the switch is left for the tick too.
    #[test]
    fn a_hide_never_asks_a_first_window_that_does_not_answer() {
        let (dir, places) = scratch("hide-hung");
        let run = &run_of(&places[..1], None);
        let hung = Fake { answers: false, ..Fake::new(0) };
        UNKNOWN_TRIES.with(|t| t.set(0));
        assert!(!hide_with(&hung, run));
        assert!(!places[0].path.exists() && hung.told.borrow().is_empty());
        assert!(ask_again_due());
        // A record there (an earlier run's): recorded, but auto-hide is not switched by this hide.
        fs::write(&places[0].path, "0\n").unwrap();
        SWITCHED_ON.with(|s| s.set(false));
        assert!(hide_with(&hung, run));
        assert!(hung.told.borrow().is_empty() && !SWITCHED_ON.with(|s| s.get()));
        // Once it answers, the switch is made and the asking ends.
        let fine = Fake::new(0);
        assert!(hide_with(&fine, run));
        assert_eq!(fine.told.borrow().as_slice(), [ABS_AUTOHIDE]);
        assert!(!ask_again_due());
        SWITCHED_ON.with(|s| s.set(false));
        fs::remove_dir_all(dir).unwrap();
    }

    /// A review of round 2 of the repairs after an outside review of 2026-12-12: the tick asks again
    /// only when Explorer answers now (a tick it does not is skipped, with no hide and so no call
    /// through the stand-in), a skipped tick counts toward the limit, and after the limit a hide for
    /// another reason starts the asking afresh.
    #[test]
    fn the_ticks_ask_again_waits_for_explorer_and_can_start_again() {
        let (dir, places) = scratch("tick");
        let run = &run_of(&places[..1], None);
        let lost = Fake { unknown: true, ..Fake::new(0) };
        UNKNOWN_TRIES.with(|t| t.set(0));
        assert!(!hide_with(&lost, run));
        assert!(ask_again_due());
        // Explorer does not answer: no hide on these ticks, each counted.
        let hides = std::cell::Cell::new(0);
        for _ in 1..ASK_AGAIN_MOST {
            ask_again_on_tick(|| false, || hides.set(hides.get() + 1));
        }
        assert_eq!(hides.get(), 0, "nothing asked of a taskbar that does not answer");
        assert!(!ask_again_due(), "stopped after {ASK_AGAIN_MOST} ticks");
        ask_again_on_tick(|| panic!("not asked once stopped"), || panic!("no hide once stopped"));
        // A hide for another reason (the taskbar showed again): the tick may ask again.
        assert!(!hide_with(&lost, run));
        assert!(ask_again_due());
        // Explorer answers now: the tick's hide runs and a certain answer ends the asking.
        let answered = Fake::new(0);
        ask_again_on_tick(|| true, || {
            hide_with(&answered, run);
        });
        assert!(!ask_again_due());
        assert_eq!(answered.told.borrow().as_slice(), [ABS_AUTOHIDE]);
        SWITCHED_ON.with(|s| s.set(false));
        fs::remove_dir_all(dir).unwrap();
    }

    /// The text of the function that begins at `head` in `src` (to its matching brace).
    fn body_of<'a>(src: &'a str, head: &str) -> &'a str {
        let at = src.find(head).unwrap_or_else(|| panic!("{head} not found"));
        let open = at + src[at..].find('{').unwrap();
        let mut depth = 0;
        for (i, c) in src[open..].char_indices() {
            match c {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        return &src[at..open + i + 1];
                    }
                }
                _ => {}
            }
        }
        panic!("{head}: no end");
    }

    /// The source guard of the review of round 2 (the fake's `first_answers` returned a field, so the
    /// real lookup was never tested): the probe takes the REAL first "Shell_TrayWnd" (FindWindowExW
    /// from the top, nothing skipped; never `main_tray`, which skips the stand-ins), asks Windows
    /// whether it is hung, then sends WM_NULL with SMTO_ABORTIFHUNG; and every direct ask of the
    /// setting in this file outside the record's own code comes after such a proof.
    #[test]
    fn the_probe_asks_the_first_window_as_windows_finds_it() {
        let src = include_str!("explorer.rs");
        let probe = body_of(src, "fn first_answers_of(");
        let trait_probe = body_of(src, "fn first_answers(&self)");
        for body in [probe, trait_probe] {
            assert!(!body.contains("main_tray") && !body.contains("explorer_tray"), "{body}");
        }
        assert!(trait_probe.contains("first_answers_of(TRAY_CLASS, RESTORE_WAITS)"));
        for needed in ["FindWindowExW(null_mut(), null_mut(), class.as_ptr(), null())", "IsHungAppWindow(first)", "SMTO_ABORTIFHUNG", "WM_NULL", "first_answers_by("] {
            assert!(probe.contains(needed), "{needed}");
        }
        assert!(!probe.contains("loop"), "one window, never a walk past the first");
        for head in ["pub fn autohide_now(", "fn autohide(&self)"] {
            let body = body_of(src, head);
            let (proof, ask) = (body.find("first_answers_of(").unwrap_or(usize::MAX), body.find("state(tray)").unwrap());
            assert!(proof < ask, "{head}: the setting asked before the first window was proven to answer");
        }
        // The raw calls are made only from the seam's Windows (state, state_known, set_state: the
        // record's code proves the window right before each) and the two looks above.
        let code = &src[..src.find("#[cfg(test)]\nmod tests").unwrap()];
        let calls = code.matches("state(tray)").count() + code.matches("state(main_tray()").count();
        assert_eq!(calls, 5, "a new direct ask of the setting: give it a proof first and count it here");
    }

    /// The bar's own end, the could-not-start box and the panic hook (a review of round 2 of the
    /// repairs after an outside review of 2026-12-12): the ORDER is the core's `give_back`, tested
    /// by behaviour there (`the_give_back_shows_first_and_asks_only_an_answering_taskbar`), and no
    /// ABM_REMOVE ever reaches a taskbar that did not answer just before (`appbar::tests::
    /// no_appbar_call_reaches_a_taskbar_that_does_not_answer`). What stays a look at the source
    /// (the fifth round replaced the order's text check by those two): these paths go through
    /// `give_back` with the bar's own calls, and a busy Explorer is waited for up to 5 s.
    #[test]
    fn the_bars_end_shows_the_taskbar_first_and_waits_on_nothing_unproven() {
        let bar = include_str!("bar.rs");
        let end = body_of(bar, "fn on_destroy(");
        assert!(end.contains("taskbar_record::give_back(\n        explorer::show_trays,\n        tray::stop,\n        explorer::first_window_answers,"), "{end}");
        let main = include_str!("main.rs");
        let hook = body_of(main, "fn install_panic_hook(");
        assert!(hook.contains("taskbar_record::give_back("));
        let failure = include_str!("start_failure.rs");
        assert!(failure.contains("taskbar_record::give_back("));
        assert_eq!(RESTORE_WAITS.other, std::time::Duration::from_secs(5));
        // The sixth round, item 2: after the proof, the strip is asked back straight away
        // (`appbar::remove_proven`, tested by behaviour in appbar.rs), never through a second probe.
        let give_back = body_of(failure, "fn give_back(");
        for (path, body, uses) in [("the bar's end", end, 1), ("the panic hook", hook, 2), ("could not start", give_back, 1)] {
            assert_eq!(body.matches("appbar::remove_proven(").count(), uses, "{path}");
            assert!(!body.contains("appbar::remove("), "{path}: a second probe");
        }
    }

    /// The session's end (the fourth round of the repairs after the outside review of 2026-12-12,
    /// 3): WM_ENDSESSION restores with the probe's 1.5 s, not Explorer's 5 s, which alone could pass
    /// the time Windows allows there; every other path keeps its waits.
    #[test]
    fn the_session_end_probes_briefly() {
        assert_eq!(SESSION_END_WAITS.other, std::time::Duration::from_millis(1500));
        assert!(SESSION_END_WAITS.stand_in <= RESTORE_WAITS.stand_in);
        let src = include_str!("explorer.rs");
        let probe = body_of(src, "impl Taskbar for AtSessionEnd");
        let probe = body_of(probe, "fn first_answers(&self)");
        assert!(probe.contains("first_answers_of(TRAY_CLASS, SESSION_END_WAITS)") && !probe.contains("main_tray"));
        let restore = body_of(src, "pub fn restore_at_session_end(");
        assert!(restore.contains("hold(RECORD_LOCK, RECORD_WAIT)") && restore.contains("restore_through(&AtSessionEnd, &places(), &show_trays)"));
        let bar = include_str!("bar.rs");
        let session = &bar[bar.find("        WM_ENDSESSION => {").unwrap()..bar.find("        WM_DESTROY => {").unwrap()];
        assert!(session.contains("explorer::restore_at_session_end()") && !session.contains("explorer::restore()"));
        // The query (the session may still go on) and the bar's own end keep the restore's waits.
        assert!(body_of(bar, "fn on_destroy(").contains("        explorer::restore,\n"));
        let code = &src[..src.find("#[cfg(test)]\nmod tests").unwrap()];
        assert_eq!(code.matches("SESSION_END_WAITS)").count(), 1, "used on this path only");
    }

    /// The probe on real windows of a made-up class (never the person's taskbar; the windows are never
    /// shown): none; one whose thread answers; one whose thread never takes a message (as a hung
    /// bar's stand-in), not answering within the wait, marked as a stand-in or not; and, once Windows
    /// counts that thread as hung (5 s), not asked at all.
    #[test]
    fn the_probe_on_real_windows_of_a_made_up_class() {
        use std::sync::mpsc::channel;
        use std::time::{Duration, Instant};
        use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, IsHungAppWindow, MSG, PM_NOREMOVE, PeekMessageW, PostThreadMessageW,
            RegisterClassW, SetPropW, WM_QUIT, WNDCLASSW, WS_POPUP,
        };
        let waits = Waits { stand_in: Duration::from_millis(150), other: Duration::from_millis(600) };
        let pid = std::process::id();
        // A window of `class` on a thread of its own; `pumps`: it takes its messages; `mark`: Bevel95's
        // stand-in mark. Returns the thread's id and a sender that lets a silent thread end.
        let make = |class: String, pumps: bool, mark: bool| {
            let (ready, wait) = channel();
            let (stop, stopped) = channel::<()>();
            let thread = std::thread::spawn(move || {
                let name = wide(&class);
                // SAFETY: a class of this test's own with the default procedure; a window never shown;
                // the strings live through the calls; the window goes with this thread.
                unsafe {
                    let instance = GetModuleHandleW(null());
                    let wc = WNDCLASSW { lpfnWndProc: Some(DefWindowProcW), hInstance: instance, lpszClassName: name.as_ptr(), ..Default::default() };
                    RegisterClassW(&wc);
                    let w = CreateWindowExW(0, name.as_ptr(), null(), WS_POPUP, 0, 0, 1, 1, null_mut(), null_mut(), instance, null());
                    assert!(!w.is_null());
                    if mark {
                        SetPropW(w, wide(STAND_IN_MARK).as_ptr(), 1 as windows_sys::Win32::Foundation::HANDLE);
                    }
                    let mut msg = MSG::default();
                    // Once, so that Windows counts the thread as started.
                    PeekMessageW(&mut msg, null_mut(), 0, 0, PM_NOREMOVE);
                    ready.send(windows_sys::Win32::System::Threading::GetCurrentThreadId()).unwrap();
                    if pumps {
                        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                            DispatchMessageW(&msg);
                        }
                    } else {
                        let _ = stopped.recv();
                    }
                }
            });
            (wait.recv().unwrap(), stop, thread)
        };
        // None of that class: yes, at once.
        assert!(first_answers_of(&format!("Bevel95TestNone{pid}"), waits));
        // A window whose thread answers.
        let (id, _stop, answering) = make(format!("Bevel95TestAnswers{pid}"), true, false);
        assert!(first_answers_of(&format!("Bevel95TestAnswers{pid}"), waits));
        // SAFETY: a message to a thread of this test.
        unsafe { PostThreadMessageW(id, WM_QUIT, 0, 0) };
        answering.join().unwrap();
        // A window whose thread never takes a message: not answered within the wait (another
        // program's wait), and a marked one within the stand-in's.
        let (_, stop_silent, silent) = make(format!("Bevel95TestSilent{pid}"), false, false);
        let started = Instant::now();
        assert!(!first_answers_of(&format!("Bevel95TestSilent{pid}"), waits));
        assert!(started.elapsed() >= Duration::from_millis(550), "{:?}", started.elapsed());
        let (_, stop_marked, marked) = make(format!("Bevel95TestMarked{pid}"), false, true);
        let started = Instant::now();
        assert!(!first_answers_of(&format!("Bevel95TestMarked{pid}"), waits));
        let took = started.elapsed();
        assert!(took >= Duration::from_millis(120), "{took:?}");
        let timed = std::env::var_os("BEVEL95_TIMED").is_some();
        if timed {
            assert!(took < Duration::from_millis(550), "the stand-in's wait: {took:?}");
        }
        // Windows counts the silent thread as hung after 5 s without a message: then it is not asked.
        let class = wide(&format!("Bevel95TestSilent{pid}"));
        // SAFETY: a class name; FindWindowExW and IsHungAppWindow take any handle.
        let first = unsafe { FindWindowExW(null_mut(), null_mut(), class.as_ptr(), null()) };
        let since = Instant::now();
        // SAFETY: as above.
        while unsafe { IsHungAppWindow(first) } == 0 && since.elapsed() < Duration::from_secs(8) {
            std::thread::sleep(Duration::from_millis(100));
        }
        // SAFETY: as above.
        assert!(unsafe { IsHungAppWindow(first) } != 0, "Windows counts a thread silent for 5 s as hung");
        let started = Instant::now();
        assert!(!first_answers_of(&format!("Bevel95TestSilent{pid}"), Waits { stand_in: Duration::from_secs(5), other: Duration::from_secs(5) }));
        if timed {
            assert!(started.elapsed() < Duration::from_millis(500), "not sent: {:?}", started.elapsed());
        }
        stop_silent.send(()).unwrap();
        stop_marked.send(()).unwrap();
        silent.join().unwrap();
        marked.join().unwrap();
    }

    /// Remove's restore in Setup's test mode takes a stand-in taskbar (never Windows' own) and the
    /// record goes; the words for doing it by hand name the box to tick or untick.
    #[test]
    fn removes_restore_and_its_words() {
        let (dir, places) = scratch("remove");
        fs::write(&places[0].path, "0\n").unwrap();
        assert_eq!(restore_with(&Pretend::default(), &run_of(&places[..1], None)), Restored::PutBack);
        assert!(!places[0].path.exists());
        assert!(by_hand(false).contains("Taskbar behaviors and untick \"Automatically hide the taskbar\""));
        assert!(by_hand(true).contains("and tick"));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_record_is_written_whole_and_read_back() {
        let (dir, places) = scratch("write");
        assert_eq!(hide_plan(&find(&places)), HidePlan::Record, "no record anywhere");
        record(&places[0], 2).unwrap();
        assert_eq!(fs::read_to_string(&places[0].path).unwrap(), "2\n");
        assert_eq!(hide_plan(&find(&places)), HidePlan::Recorded);
        assert_eq!(restore_plan(&find(&places)), RestorePlan::Restore { original: Some(2), remove: vec![places[0].path.clone()] });
        let left: Vec<_> = fs::read_dir(dir.join("installed")).unwrap().flatten().map(|e| e.file_name()).collect();
        assert_eq!(left, [STATE_FILE], "no temporary file");
        // A record that cannot be written: nothing is recorded, so the setting is left alone.
        fs::remove_file(&places[0].path).unwrap();
        fs::create_dir(&places[0].path).unwrap();
        assert!(record(&places[0], 2).is_err());
        fs::remove_dir_all(dir).unwrap();
    }

    /// An empty or cut record (a power cut before it reached the disk) is not "recorded": `hide`
    /// leaves the setting alone and `restore` switches auto-hide off and removes it. Before, `hide`
    /// took it as recorded (and switched auto-hide on), and `restore` removed it without putting
    /// anything back: auto-hide stayed on for good.
    #[test]
    fn a_record_that_cannot_be_understood_never_leaves_auto_hide_on() {
        let (dir, places) = scratch("cut");
        let utf16: Vec<u8> = [0xFEFFu16].into_iter().chain("2\n".encode_utf16()).flat_map(u16::to_le_bytes).collect();
        for bad in [&b""[..], b"\n", b"2x", b"\0\0\0", &utf16] {
            fs::write(&places[0].path, bad).unwrap();
            let found = find(&places);
            assert_eq!(found.len(), 1);
            assert_eq!(found[0].record, Record::NotUnderstood, "{bad:?}");
            assert_eq!(hide_plan(&found), HidePlan::LeaveAlone, "{bad:?}");
            assert_eq!(restore_plan(&found), RestorePlan::Restore { original: None, remove: vec![places[0].path.clone()] });
        }
        fs::remove_dir_all(dir).unwrap();
    }

    /// Sets a file's time back by `secs` seconds.
    fn age(path: &Path, secs: u64) {
        let f = fs::File::options().write(true).open(path).unwrap();
        f.set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(secs)).unwrap();
    }

    /// The record's one per-user place (2026-12-06): written once, by whichever copy hides; found
    /// by the installed copy and by a portable one alike; still there when the portable copy's
    /// folder is gone. Before, a portable copy wrote it into its own folder, and a folder that went
    /// away (a zip program's temporary folder) took it along: the next start then found auto-hide
    /// on with no record and kept it as the person's own setting.
    #[test]
    fn the_record_has_one_place_for_every_copy() {
        let (dir, _) = scratch("one-place");
        let (installed, portable) = (dir.join("installed"), dir.join("portable"));
        let as_installed = places_for(&Home::Installed, Some(&installed), &installed);
        let as_portable = places_for(&Home::Portable(portable.clone()), Some(&portable), &installed);
        assert_eq!(as_installed.list[0], Place { path: installed.join(STATE_FILE), shared: true });
        assert_eq!(as_portable.list[0], as_installed.list[0], "the same place for both copies");
        // The portable copy hides: the record goes into the per-user place, nothing beside it.
        let taskbar = Fake::new(0);
        assert!(hide_with(&taskbar, &as_portable));
        assert_eq!(fs::read_to_string(installed.join(STATE_FILE)).unwrap(), "0\n");
        assert!(!portable.join(STATE_FILE).exists());
        assert_eq!(taskbar.state.get(), ABS_AUTOHIDE);
        // Written once: a second hide (the tick, Explorer restarted) keeps it as it is.
        age(&installed.join(STATE_FILE), 600);
        let written = fs::metadata(installed.join(STATE_FILE)).unwrap().modified().unwrap();
        assert!(hide_with(&taskbar, &as_portable));
        assert_eq!(fs::metadata(installed.join(STATE_FILE)).unwrap().modified().unwrap(), written, "not written again");
        assert_eq!(fs::read_to_string(installed.join(STATE_FILE)).unwrap(), "0\n", "never today's auto-hide");
        // The portable copy ended hard and its folder went away: the installed copy's restore (or
        // its --restore, or the next start of any copy) still finds the record.
        fs::remove_dir_all(&portable).unwrap();
        assert_eq!(restore_with(&taskbar, &as_installed), Restored::PutBack);
        assert_eq!(taskbar.state.get(), 0);
        assert!(!installed.join(STATE_FILE).exists(), "spent, so removed");
        // And the other way: the installed copy's record is found and removed by a portable copy.
        fs::create_dir_all(&portable).unwrap();
        let taskbar = Fake::new(0);
        assert!(hide_with(&taskbar, &as_installed));
        assert_eq!(restore_with(&taskbar, &as_portable), Restored::PutBack);
        assert!(!installed.join(STATE_FILE).exists());
        // A PC where Bevel95 was never installed: the per-user folder is made for the record.
        fs::remove_dir_all(&installed).unwrap();
        assert!(hide_with(&Fake::new(0), &as_portable));
        assert_eq!(fs::read_to_string(installed.join(STATE_FILE)).unwrap(), "0\n");
        fs::remove_dir_all(dir).unwrap();
    }

    /// A record an older portable copy (0.1.13 and before) left in its own folder is still
    /// honoured: the oldest understood record is the original; the next hide copies it into the
    /// per-user place, so the folder can no longer take it along; a restore removes both.
    #[test]
    fn an_old_record_in_a_copys_folder_is_still_honoured() {
        let (dir, places) = scratch("old");
        let [shared, old] = places.clone();
        let run = run_of(&places, None);
        // The old portable copy ended hard with auto-hide switched on: its record says off (0).
        fs::write(&old.path, "0\n").unwrap();
        let found = find_counted(&run);
        assert_eq!(hide_plan(&found), HidePlan::Recorded, "nothing new is recorded");
        let taskbar = Fake::new(ABS_AUTOHIDE);
        assert!(hide_with(&taskbar, &run));
        assert_eq!(fs::read_to_string(&shared.path).unwrap(), "0\n", "now in the per-user place too");
        assert!(taskbar.told.borrow().is_empty(), "auto-hide on already");
        // Its folder goes now: the per-user record is enough.
        fs::remove_file(&old.path).unwrap();
        assert_eq!(restore_with(&taskbar, &run_of(&places[..1], None)), Restored::PutBack);
        assert_eq!(taskbar.state.get(), 0);
        // Both there, the per-user one younger (another value): the oldest is the original, and a
        // restore removes both.
        fs::write(&old.path, "0\n").unwrap();
        age(&old.path, 3600);
        fs::write(&shared.path, "1\n").unwrap();
        assert_eq!(known_original(&find_counted(&run)), Some(0));
        assert_eq!(restore_plan(&find_counted(&run)), RestorePlan::Restore { original: Some(0), remove: vec![shared.path.clone(), old.path.clone()] });
        let taskbar = Fake::new(ABS_AUTOHIDE);
        assert!(hide_with(&taskbar, &run), "the per-user place is made to hold the original");
        assert_eq!(fs::read_to_string(&shared.path).unwrap(), "0\n");
        assert_eq!(restore_with(&taskbar, &run), Restored::PutBack);
        assert!(!shared.path.exists() && !old.path.exists());
        // An old record cut short beside the copy, an understood per-user one: that one counts.
        fs::write(&old.path, "").unwrap();
        fs::write(&shared.path, "2\n").unwrap();
        assert_eq!(hide_plan(&find_counted(&run)), HidePlan::Recorded);
        assert_eq!(known_original(&find_counted(&run)), Some(2));
        fs::remove_dir_all(dir).unwrap();
    }

    /// The note an older portable copy kept of the installed copy's record it had used (the second
    /// safety review of 2026-11-18, B2) is still read: that record does not count for that copy
    /// (so it is neither used nor removed by it); a record written later counts again. No note is
    /// written any more (every copy removes the record it restored from).
    #[test]
    fn an_old_note_of_a_used_record_is_still_read() {
        let (dir, places) = scratch("note");
        let [shared, old] = places.clone();
        let note = old.path.with_file_name(USED_NOTE);
        fs::write(&shared.path, "0\n").unwrap();
        age(&shared.path, 7200);
        let noted = used_note(&find(std::slice::from_ref(&shared))[0]);
        fs::write(&note, &noted).unwrap();
        let run = run_of(&places, Some(note.clone()));
        assert!(find_counted(&run).is_empty(), "the used record no longer counts for this copy");
        let taskbar = Fake::new(ABS_AUTOHIDE);
        assert_eq!(restore_with(&taskbar, &run), Restored::Nothing);
        assert!(shared.path.exists(), "left for the installed copy, as before");
        // A record written later (another time) counts again.
        fs::write(&shared.path, "0\n").unwrap();
        assert_eq!(find_counted(&run).len(), 1);
        assert_eq!(restore_with(&taskbar, &run), Restored::PutBack);
        assert_eq!(fs::read_to_string(&note).unwrap(), noted, "the note is never written again");
        // Without a folder of its own (the installed copy) no note is read.
        let installed_run = places_for(&Home::Installed, None, &dir.join("installed"));
        assert_eq!(installed_run.note, None);
        fs::remove_dir_all(dir).unwrap();
    }

    /// Part 3 of the 2026-12-06 job: a start that finds Windows' taskbar set to hide itself with no
    /// record keeps that as the person's own setting (no question, no change), and notes it once in
    /// the per-user `SEEN_FILE`.
    #[test]
    fn auto_hide_on_with_no_record_is_kept_and_noted_once() {
        let (dir, places) = scratch("seen");
        let run = run_of(&places[..1], None);
        let seen = places[0].path.with_file_name(SEEN_FILE);
        let taskbar = Fake::new(ABS_AUTOHIDE | 2);
        assert!(hide_with(&taskbar, &run));
        assert_eq!(fs::read_to_string(&places[0].path).unwrap(), format!("{}\n", ABS_AUTOHIDE | 2), "kept as the person's own");
        assert!(taskbar.told.borrow().is_empty(), "nothing changed");
        let line = fs::read_to_string(&seen).unwrap();
        assert!(line.contains("set to hide itself (auto-hide) when Bevel95 started, with no record") && line.ends_with("\r\n"), "{line}");
        assert_eq!(line.lines().count(), 1);
        // Once only: the next such start leaves the line as it is.
        fs::remove_file(&places[0].path).unwrap();
        fs::write(&seen, "the first one\r\n").unwrap();
        assert!(hide_with(&Fake::new(ABS_AUTOHIDE), &run));
        assert_eq!(fs::read_to_string(&seen).unwrap(), "the first one\r\n");
        // Auto-hide off at the start: nothing noted, and an older note goes (S6: the note now means
        // "the person's own setting is auto-hide").
        fs::remove_file(&places[0].path).unwrap();
        assert!(seen.exists());
        assert!(hide_with(&Fake::new(0), &run));
        assert!(!seen.exists(), "the note of an earlier start is removed");
        fs::remove_file(&places[0].path).unwrap();
        assert!(hide_with(&Fake::new(0), &run));
        assert!(!seen.exists());
        assert!(seen_line("2026-12-06 10:00").starts_with("2026-12-06 10:00: Windows' taskbar was set to hide itself"));
        fs::remove_dir_all(dir).unwrap();
    }

    /// `hide` and `restore` take turns (the second safety review of 2026-11-18, suspected 1): a
    /// restore asked for on another thread (the panic hook's) while a hide runs waits until the
    /// hide is done, so it can never be in its middle; the wait has a limit, so a hide that never
    /// ends cannot hang the panic hook; and on the thread inside the hide (a panic there) the
    /// restore goes on at once. Before, nothing made them take turns.
    #[test]
    fn hide_and_restore_take_turns_and_never_hang_the_panic_hook() {
        use std::sync::{Arc, Mutex as M};
        use std::time::{Duration, Instant};
        // A name of this test's own: the owner's bar takes the real one.
        let name = format!("Local\\Bevel95 test record lock {}", std::process::id());
        let lock: &'static str = Box::leak(name.into_boxed_str());
        let order = Arc::new(M::new(Vec::new()));
        let (o, (ready, wait)) = (order.clone(), std::sync::mpsc::channel());
        let hiding = std::thread::spawn(move || {
            let _held = hold(lock, Duration::from_secs(1)).expect("free");
            ready.send(()).unwrap();
            o.lock().unwrap().push("hide begins");
            std::thread::sleep(Duration::from_millis(300));
            o.lock().unwrap().push("hide ends");
        });
        wait.recv().unwrap();
        let started = Instant::now();
        let held = hold(lock, Duration::from_secs(1));
        order.lock().unwrap().push("restore");
        assert!(held.is_some(), "the restore got the lock once the hide was done");
        assert!(started.elapsed() >= Duration::from_millis(200), "it waited for the hide");
        hiding.join().unwrap();
        assert_eq!(*order.lock().unwrap(), ["hide begins", "hide ends", "restore"]);
        // On the same thread (a panic inside the hide): at once, without the lock.
        let started = Instant::now();
        assert!(hold(lock, Duration::from_secs(1)).is_none());
        // Upper bounds on the clock only on request (BEVEL95_TIMED=1): a busy PC must not fail the
        // default run (brief 104); the lower bounds cannot be broken by a slow PC and stay.
        let timed = std::env::var_os("BEVEL95_TIMED").is_some();
        if timed {
            assert!(started.elapsed() < Duration::from_millis(100));
        }
        drop(held);
        // A hide that does not end: the restore stops waiting at the limit and goes on.
        let (ready, wait) = std::sync::mpsc::channel();
        let (stop, stopped) = std::sync::mpsc::channel::<()>();
        let stuck = std::thread::spawn(move || {
            let _held = hold(lock, Duration::from_secs(1)).expect("free");
            ready.send(()).unwrap();
            let _ = stopped.recv();
        });
        wait.recv().unwrap();
        let started = Instant::now();
        assert!(hold(lock, Duration::from_millis(300)).is_none(), "the limit ran out");
        let took = started.elapsed();
        assert!(took >= Duration::from_millis(250), "{took:?}");
        if timed {
            assert!(took < Duration::from_secs(2), "{took:?}");
        }
        stop.send(()).unwrap();
        stuck.join().unwrap();
        // A lock left by a panic (poisoned) is taken all the same.
        let _ = std::thread::spawn(move || {
            let _held = hold(lock, Duration::from_secs(1));
            panic!("a test panic while holding the lock");
        })
        .join();
        assert!(hold(lock, Duration::from_millis(100)).is_some());
    }

    /// The lock is one for every Bevel95 process (the third safety review of 2026-11-18, C2: it
    /// held inside one process only, so an old bar's watchdog or a `--restore` could restore in the
    /// middle of a new bar's `hide`). Another process holding the lock by its name (Windows
    /// PowerShell, standing for the watchdog) makes this one wait, at most its limit, and get it
    /// once that process lets go. Before, the lock was a `std::sync::Mutex` of this process only.
    #[test]
    fn the_record_lock_is_shared_with_other_processes() {
        use std::time::{Duration, Instant};
        let name = format!("Local\\Bevel95 test record lock other {}", std::process::id());
        let shell = std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into()))
            .join("System32\\WindowsPowerShell\\v1.0\\powershell.exe");
        let script = format!(
            "$m = [System.Threading.Mutex]::new($true, '{name}'); [Console]::Out.WriteLine('held'); [Console]::Out.Flush(); \
             Start-Sleep -Milliseconds 1500; $m.ReleaseMutex(); $m.Dispose()"
        );
        let mut child = bevel_winkit::quiet::command(shell)
            .args(["-NoProfile", "-NonInteractive", "-Command", &script])
            .stdout(std::process::Stdio::piped())
            .spawn()
            .expect("Windows PowerShell starts");
        let mut line = String::new();
        std::io::BufRead::read_line(&mut std::io::BufReader::new(child.stdout.take().unwrap()), &mut line).unwrap();
        assert_eq!(line.trim(), "held");
        let started = Instant::now();
        assert!(hold(&name, Duration::from_millis(300)).is_none(), "the other process holds it: the limit ran out");
        assert!(started.elapsed() >= Duration::from_millis(250));
        let held = hold(&name, Duration::from_secs(10));
        assert!(held.is_some(), "it came once the other process let go");
        drop(held);
        assert!(child.wait().unwrap().success());
    }

    /// What `--restore` (and every restore) does with the record, for each state of the data
    /// folder (the fifth safety review of 2026-11-18, A1: a `--restore` that could not know its
    /// folder only asked a running bar to close). Every run: the per-user place first, written by
    /// `hide` only when the data folder is known; a copy with a folder of its own (portable, or the
    /// folder beside the program while it is not known) also reads its old place there. A restore
    /// puts the setting back by the same rules (the oldest understood original, or auto-hide off)
    /// and removes what it used (the sixth review of 2026-11-18, B1: a kept record decided again
    /// later, over a setting the person had made since).
    #[test]
    fn a_restore_puts_the_setting_back_whatever_is_known_of_the_data_folder() {
        let (dir, _) = scratch("states");
        let (copy, installed) = (dir.join("portable"), dir.join("installed"));
        let record = |folder: &Path| folder.join(STATE_FILE);
        let shared = Place { path: record(&installed), shared: true };
        let old = Place { path: record(&copy), shared: false };
        // The installed copy: the per-user place only.
        let p = places_for(&Home::Installed, Some(&copy), &installed);
        assert_eq!((p.list.clone(), p.known, p.note.clone()), (vec![shared.clone()], true, None));
        // A portable copy: the per-user place, then its old place (read, removed by a restore).
        let p = places_for(&Home::Portable(copy.clone()), Some(&copy), &installed);
        assert_eq!((p.list.clone(), p.known), (vec![shared.clone(), old.clone()], true));
        assert_eq!(p.note, Some(copy.join(USED_NOTE)));
        // Not known: the same two places; nothing is recorded (`hide`), what a restore used goes.
        let p = places_for(&Home::NotKnown, Some(&copy), &installed);
        assert_eq!((p.list.clone(), p.known), (vec![shared.clone(), old.clone()], false));
        assert_eq!(restore_plan(&find_counted(&p)), RestorePlan::Nothing, "no record: nothing to put back");
        fs::write(record(&copy), "0\n").unwrap();
        assert_eq!(restore_plan(&find_counted(&p)), RestorePlan::Restore { original: Some(0), remove: vec![record(&copy)] });
        fs::remove_file(record(&copy)).unwrap();
        fs::write(record(&installed), "1\n").unwrap();
        assert_eq!(restore_plan(&find_counted(&p)), RestorePlan::Restore { original: Some(1), remove: vec![record(&installed)] });
        fs::write(record(&copy), "").unwrap();
        fs::write(record(&installed), "").unwrap();
        assert_eq!(
            restore_plan(&find_counted(&p)),
            RestorePlan::Restore { original: None, remove: vec![record(&installed), record(&copy)] },
            "records that cannot be understood: auto-hide off, both removed"
        );
        // A not-known `hide` writes nothing (`hide` returns before `hide_with`).
        // Not known and no program folder (current_exe failed): the per-user place only.
        let p = places_for(&Home::NotKnown, None, &installed);
        assert_eq!((p.list.clone(), p.known, p.note.clone()), (vec![shared], false, None));
        fs::remove_dir_all(dir).unwrap();
    }

    /// A taskbar to look at (the seam): Explorer there or not, visible from the `shows_at`-th look
    /// on (never with `None`), set to hide itself or not; counts the looks.
    struct Seen {
        explorer: bool,
        shows_at: Option<usize>,
        autohide: bool,
        looks: std::cell::Cell<usize>,
    }

    impl View for Seen {
        fn explorer(&self) -> bool {
            self.looks.set(self.looks.get() + 1);
            self.explorer
        }
        fn visible(&self) -> bool {
            self.shows_at.is_some_and(|at| self.looks.get() >= at)
        }
        fn autohide(&self) -> Option<bool> {
            Some(self.autohide)
        }
    }

    /// The check after a restore (2026-12-06): the outcome the bar's exit, the watchdog and
    /// `--restore` log, for each case, through the seam; the looks are bounded.
    #[test]
    fn a_restore_is_checked_and_the_log_says_what_was_seen() {
        let seen = |explorer, shows_at, autohide| Seen { explorer, shows_at, autohide, looks: 0.into() };
        let none = report::Known::default();
        let outcome = |view: &Seen, r: Restored| report::outcome(setting_of(r), look_with(view, setting_of(r), none, LOOKS), none);
        // Put back, the windows visible at the third look: restored and seen, no more looks.
        let v = seen(true, Some(3), false);
        assert_eq!(outcome(&v, Restored::PutBack), Outcome::RestoredAndSeen);
        assert_eq!(v.looks.get(), 3);
        // No record, visible, not hiding itself: nothing to restore.
        assert_eq!(outcome(&seen(true, Some(1), false), Restored::Nothing), Outcome::NothingToRestore);
        // No record and set to hide itself: said plainly, left as it is (the windows were shown).
        let v = seen(true, Some(1), true);
        assert_eq!(outcome(&v, Restored::Nothing), Outcome::NotSeen(report::Why::AutoHideWithoutRecord));
        assert_eq!(v.looks.get(), LOOKS, "looked again in case, then said");
        // Never visible: asked but not seen, after the bounded looks.
        let v = seen(true, None, false);
        assert_eq!(outcome(&v, Restored::PutBack), Outcome::NotSeen(report::Why::WindowsNotVisible));
        assert_eq!(v.looks.get(), LOOKS);
        // Explorer not running.
        assert_eq!(outcome(&seen(false, None, false), Restored::Nothing), Outcome::NotSeen(report::Why::ExplorerNotRunning));
        // The record kept: said with its reason.
        let kept = Restored::Kept { why: Kept::NotTaken, autohide: false };
        assert_eq!(outcome(&seen(true, Some(1), true), kept), Outcome::NotSeen(report::Why::RecordKept(Setting::KeptNotTaken)));
        assert!(report::words(Outcome::NotSeen(report::Why::AutoHideWithoutRecord)).contains("no record"));
        // S6: the person's own auto-hide (the note of a start that found it on): restored and seen at
        // the first look, no second of looks, no advice to untick it.
        let own = report::Known { own_autohide: true };
        let v = seen(true, Some(1), true);
        let r = Restored::Nothing;
        assert_eq!(report::outcome(setting_of(r), look_with(&v, setting_of(r), own, LOOKS), own), Outcome::RestoredOwnAutoHide);
        assert_eq!(v.looks.get(), 1, "the one-second wait is skipped");
    }

    #[test]
    fn an_installed_copy_has_one_place() {
        assert!(same_folder(Path::new("C:\\Users\\x\\AppData\\Local\\Bevel95"), Path::new("c:\\users\\x\\appdata\\local\\bevel95\\")));
        assert!(!same_folder(Path::new("D:\\Tools\\Bevel95"), Path::new("C:\\Users\\x\\AppData\\Local\\Bevel95")));
        // The core's numbers and names are Windows' and the bar's own.
        assert_eq!(bevel_core::taskbar_record::AUTOHIDE, ABS_AUTOHIDE);
        assert_eq!(crate::bar::BAR_CLASS, "Bevel95Bar");
    }
}
