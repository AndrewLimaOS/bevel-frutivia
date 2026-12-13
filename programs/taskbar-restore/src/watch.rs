//! The watch mode (2026-12-08; `decide`, "The watch mode"): `restore-taskbar.exe --watch <bar pid>
//! <bar window> <copy>`, started by the bar. It uses only `restore`, `decide` and the trials' seam, so
//! it starts no process and shows no window by construction (no such call here or there:
//! `tests/real_data_untouched.rs` reads both files).
//!
//! 1. Opens the bar's process (SYNCHRONIZE to wait, PROCESS_QUERY_LIMITED_INFORMATION for its exit
//!    code only) and checks that the window it was given is there, belongs to that process and is of
//!    the bar's class (`decide::window_is_the_bars`); else it ends with `WATCH_CANNOT` and does not
//!    signal (the bar then knows it is not watched).
//! 2. Signals the bar (the handshake: the named event the bar made).
//! 3. Waits for the process, `WINDOW_LOOK` at a time, looking at the window: gone while the process
//!    stays, after `WINDOW_GRACE`: the restore now (`restore_flow`), then on waiting.
//! 4. At the process's end: `decide::after_end`, then `restore_flow` unless the bar gave the taskbar
//!    back or it cannot be watched.

use std::path::Path;
use std::time::{Duration, Instant};

use bevel_core::taskbar_record::{self as record, Places};
use bevel_core::taskbar_report::Known;
use bevel_core::taskbar_watch::Watch;

use crate::decide::{self, Ended, Mode, Stayed, Waited, Watched, Watching};
use crate::restore::{self, place_held, wide};

use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, HANDLE, HWND, WAIT_OBJECT_0, WAIT_TIMEOUT};
use windows_sys::Win32::System::Threading::{
    EVENT_MODIFY_STATE, GetExitCodeProcess, OpenEventW, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
    SetEvent, WaitForSingleObject,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetClassNameW, GetWindowThreadProcessId, IsWindow};

/// What the watcher needs for a restore.
struct Restoring<'a> {
    mode: Mode,
    place: &'static str,
    dir: Option<&'a Path>,
    installed: std::path::PathBuf,
    known: Known,
    strip: Option<usize>,
}

impl Restoring<'_> {
    fn places(&self) -> Places {
        record::places_for(self.dir, &self.installed, false)
    }

    /// Whether Windows' taskbar is back: no record of Bevel95's left and its windows showing (the
    /// trials' stand-in taskbar always shows).
    fn back(&self) -> bool {
        record::find_counted(&self.places()).is_empty() && (self.mode != Mode::Real || restore::taskbar_shows())
    }

    /// One bounded attempt (none while one still runs), only under the record's lock and only while
    /// no bar holds the place (`restore::Guard::Watch`: else skipped, None, and looked at again).
    fn attempt(&self, strip: Option<usize>, until: Instant) -> Option<(bevel_core::taskbar_record::Restored, bevel_core::taskbar_report::Outcome)> {
        let left = until.saturating_duration_since(Instant::now());
        restore::restore_here(self.mode, restore::Guard::Watch(self.place), self.places(), self.known, strip, left)
    }
}

/// The watch. Its exit code tells (`decide::watch_exit` and the other codes).
pub fn run(mode: Mode, w: &Watch, dir: Option<&Path>, local: &Path) -> i32 {
    let installed = local.join("Bevel95");
    let known = Known { own_autohide: installed.join(record::SEEN_FILE).is_file() };
    let r = Restoring { mode, place: place_name(mode), dir, installed, known, strip: None };
    // SAFETY: a process handle opened here, waited on and closed before returning.
    let process = unsafe { OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, 0, w.bar_pid) };
    if process.is_null() {
        use windows_sys::Win32::Foundation::ERROR_INVALID_PARAMETER;
        // SAFETY: this thread's last error.
        return if unsafe { GetLastError() } == ERROR_INVALID_PARAMETER {
            // The bar ended before the watcher could open it: decided as after an end (no strip:
            // its window cannot be checked any more).
            end(&r, Ended::Gone)
        } else {
            decide::WATCH_CANNOT
        };
    }
    let window = w.bar_window as HWND;
    if !decide::window_is_the_bars(window_pid(window), &class_of(window), w.bar_pid, bar_class(mode)) {
        // SAFETY: the handle opened above.
        unsafe { CloseHandle(process) };
        return decide::WATCH_CANNOT;
    }
    let r = Restoring { strip: Some(w.bar_window), ..r };
    signal(&bevel_core::taskbar_watch::signal_name(&w.copy, w.bar_pid));
    let ended = wait(process, window, w.bar_pid, &r);
    // SAFETY: the handle opened above.
    unsafe { CloseHandle(process) };
    end(&r, ended)
}

/// Waits for the process, looking at the bar's window (the review of 2026-12-08, 1).
fn wait(process: HANDLE, window: HWND, bar_pid: u32, r: &Restoring) -> Ended {
    let started = Instant::now();
    let mut watching = Watching::default();
    loop {
        // SAFETY: the process handle the caller holds.
        match unsafe { WaitForSingleObject(process, decide::WINDOW_LOOK.as_millis() as u32) } {
            WAIT_OBJECT_0 => {
                let mut code = 0;
                // SAFETY: as above; a sized out-value.
                return if unsafe { GetExitCodeProcess(process, &mut code) } != 0 { Ended::Code(code) } else { Ended::Gone };
            }
            WAIT_TIMEOUT => {
                // SAFETY: IsWindow takes any handle.
                let there = unsafe { IsWindow(window) } != 0 && window_pid(window) == Some(bar_pid);
                if watching.look(started.elapsed(), there) {
                    let _ = restore_flow(r);
                }
            }
            // The wait itself failed: the process is not known to have ended.
            _ => return Ended::CannotWatch,
        }
    }
}

/// At the process's end: the table.
fn end(r: &Restoring, ended: Ended) -> i32 {
    match decide::after_end(ended, || false) {
        Watched::GaveBack => decide::WATCH_GAVE_BACK,
        Watched::CannotWatch => decide::WATCH_CANNOT,
        _ => restore_flow(r),
    }
}

/// The restore by the rules (the place held by another bar: stay and look, `stay_while_held`), the
/// wait for a missing Explorer bounded by the clock (`EXPLORER_WAIT`), at most one attempt at a time.
fn restore_flow(r: &Restoring) -> i32 {
    let pause = |d: Duration| move || std::thread::sleep(d);
    let stay = || {
        let began = Instant::now();
        decide::stay_while_held(|| began.elapsed(), || place_held(r.place), || r.back(), pause(decide::NEW_BAR_LOOK))
    };
    if place_held(r.place) && stay() != Stayed::FreedNotBack {
        return decide::WATCH_NEW_BAR;
    }
    let began = Instant::now();
    let until = began + decide::EXPLORER_WAIT;
    let first = r.attempt(r.strip, until);
    let mut last = first.map(|(_, outcome)| outcome);
    if decide::needs_explorer(first.map(|(restored, _)| restored)) {
        let waited = decide::wait_for_explorer(
            decide::EXPLORER_WAIT,
            || began.elapsed(),
            || place_held(r.place),
            || taskbar_there(r.mode),
            || {
                let again = r.attempt(None, until);
                last = again.map(|(_, outcome)| outcome);
                again.map(|(restored, _)| restored)
            },
            pause(decide::EXPLORER_LOOK),
        );
        match waited {
            Waited::NewBar => {
                if stay() != Stayed::FreedNotBack {
                    return decide::WATCH_NEW_BAR;
                }
                last = r.attempt(None, Instant::now() + restore::RESTORE_WAIT).map(|(_, outcome)| outcome);
            }
            Waited::NotBack => last = None,
            Waited::Back(_) => {}
        }
    }
    decide::watch_exit(Watched::Restore, !decide::tell_after(last))
}

/// The handshake: sets the bar's event (made by the bar before it started the watcher). A bar that
/// made none simply does not learn it.
fn signal(name: &str) {
    let name = wide(name);
    // SAFETY: a null-terminated name; the handle opened is closed at once.
    unsafe {
        let event = OpenEventW(EVENT_MODIFY_STATE, 0, name.as_ptr());
        if !event.is_null() {
            SetEvent(event);
            CloseHandle(event);
        }
    }
}

/// The process that owns window `hwnd` (None: no such window).
fn window_pid(hwnd: HWND) -> Option<u32> {
    let mut pid = 0;
    // SAFETY: GetWindowThreadProcessId takes any handle; a sized out-value.
    let thread = unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
    (thread != 0 && pid != 0).then_some(pid)
}

/// The class name of window `hwnd` ("" when none).
fn class_of(hwnd: HWND) -> String {
    let mut buf = [0u16; 64];
    // SAFETY: a sized buffer; any handle.
    let n = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) }.max(0) as usize;
    String::from_utf16_lossy(&buf[..n])
}

/// The bar's window class: the real one, or in a trial build's test mode the trials' own (never the
/// real bar's).
fn bar_class(mode: Mode) -> &'static str {
    match mode {
        #[cfg(feature = "test-seam")]
        Mode::StandIn => crate::seam::TRIAL_BAR_CLASS,
        _ => record::BAR_CLASS,
    }
}

/// The bar's place the watcher looks at: the real one, or in a trial build's test mode the trials' own.
fn place_name(mode: Mode) -> &'static str {
    match mode {
        #[cfg(feature = "test-seam")]
        Mode::StandIn => crate::seam::TRIAL_PLACE,
        _ => record::PLACE_NAME,
    }
}

/// Whether Explorer's own taskbar is there (the stand-in taskbar of a trial build always is).
fn taskbar_there(mode: Mode) -> bool {
    mode != Mode::Real || !restore::explorer_tray().is_null()
}
