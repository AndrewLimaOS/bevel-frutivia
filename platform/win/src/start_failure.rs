//! When Bevel95 cannot start, it says so (decisions.md, "When Bevel95 cannot start"; GitHub issue
//! 16). A failure that keeps the bar from showing gives Windows' taskbar back first, logs the step
//! and Windows' error number, and ends with ONE box by Windows itself (MessageBoxW: none of
//! Bevel95's own drawing, so it shows even when that is what failed). The words are
//! `bevel_core::start_failure`'s. Never a box for an ordinary exit, a second start while a bar
//! runs, `--restore`, `--uninstall`, the watchdog, or Bevel95's test modes (`BEVEL95_NO_SETUP`,
//! `BEVEL95_SETUP_TEST`); never more than one; the tests see the box's text through a seam and
//! never open one.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;

use bevel_core::start_failure::{self as words, LogPlace, Step, Taskbar};

use crate::log;

/// Set once the bar has shown (its start sequence is done): a panic after it is no start's.
static SHOWN: AtomicBool = AtomicBool::new(false);
/// Set once a box was given (or would have been): never a second.
static GIVEN: AtomicBool = AtomicBool::new(false);
/// The box's own thread, waited for before the process ends (`wait`).
static BOX: Mutex<Option<JoinHandle<()>>> = Mutex::new(None);

/// The bar has shown: from now on a panic is no failed start.
pub fn bar_showed() {
    SHOWN.store(true, Ordering::SeqCst);
}

/// Whether Bevel95's test modes are on (no box then): for the copy check's question too.
pub fn in_test_mode() -> bool {
    test_mode()
}

/// Whether Bevel95's test modes are on (no box then, only the log).
fn test_mode() -> bool {
    #[cfg(test)]
    if AS_IF_TEST_MODE.load(Ordering::SeqCst) {
        return true;
    }
    std::env::var_os("BEVEL95_NO_SETUP").is_some() || std::env::var_os("BEVEL95_SETUP_TEST").is_some()
}

/// The tests' stand-in for the two variables (setting them would reach the other tests).
#[cfg(test)]
static AS_IF_TEST_MODE: AtomicBool = AtomicBool::new(false);

/// Where this run's log is, as a person can find it.
pub fn log_place() -> LogPlace {
    match log::home() {
        log::Home::Portable(dir) => LogPlace::Portable(dir.join("bevel95.log").display().to_string()),
        log::Home::Installed => LogPlace::Installed(log::installed_dir().join("bevel95.log").display().to_string()),
        log::Home::NotKnown => LogPlace::NotKnown,
    }
}

/// A step of the bar's start failed with Windows' error `error`: the taskbar given back first
/// (when `hidden`: this bar may have hidden it), the log, then the one box.
pub fn failed(step: Step, error: Option<u32>, hidden: bool) {
    let taskbar = if hidden {
        give_back();
        Taskbar::GivenBack
    } else {
        Taskbar::Untouched
    };
    let number = error.map_or_else(|| "none".to_string(), |e| e.to_string());
    log::log(&format!(
        "could not start: step {}, Win32 error {number}; Windows' taskbar {}",
        step.name(),
        if hidden { "given back" } else { "not changed" }
    ));
    show(words::message(step, error, &log_place(), taskbar));
}

/// A start the copy check refused (`copy_check`: started from inside a zip, or a copy missing what
/// it needs): nothing of Windows' taskbar was touched, nothing logged here (the caller decides), the
/// one box with `text`, waited for before the process ends.
pub fn refuse(text: &str) {
    // Bevel95's test modes: no box, and no line either (`show` would log one, perhaps into a
    // temporary folder).
    #[cfg(not(test))]
    if test_mode() {
        return;
    }
    show(text.to_string());
    wait();
}

/// The panic hook's part (`main::install_panic_hook`, and the hook before Setup): a panic before
/// the bar showed gets the box, with only the thread and the place (never the panic's message).
/// The hook has given the screen back already (`taskbar`). On the main thread the box is waited
/// for here (the process ends after the hook); on a worker, `wait` in `main` waits for it.
pub fn panic_before_shown(on_main_thread: bool, taskbar: Taskbar) {
    if SHOWN.load(Ordering::SeqCst) {
        return;
    }
    let (thread, at) = bevel_winkit::panic::last_place().unwrap_or_else(|| ("unnamed".to_string(), "an unknown place".to_string()));
    show(words::panic_message(&thread, &at, &log_place(), taskbar));
    if on_main_thread {
        wait();
    }
}

/// Waits until the person has closed the box, if one shows (called before the process ends).
pub fn wait() {
    let handle = BOX.lock().ok().and_then(|mut b| b.take());
    if let Some(h) = handle {
        let _ = h.join();
    }
}

/// Gives Windows' taskbar back: the bar's strip and Windows' own windows and setting.
#[cfg(not(test))]
fn give_back() {
    let bar = crate::bar::BAR_HWND.load(Ordering::SeqCst);
    // Windows' taskbar shown first (posted); the strip asked back only of a first taskbar window
    // that answers (as the bar's end and the panic hook do; fifth round, item 4: unproven here, a
    // stalled Explorer held this give-back without a limit). One that does not answer drops the
    // appbar of the bar's window when the window goes. The ABM_REMOVE is sent straight after the
    // proof (`remove_proven`: no second probe; the sixth round, item 2).
    bevel_core::taskbar_record::give_back(
        crate::explorer::show_trays,
        || {},
        || bar != 0 && crate::explorer::first_window_answers(),
        || crate::appbar::remove_proven(bar as windows_sys::Win32::Foundation::HWND),
        || {
            if bar != 0 {
                log::log("could not start: Windows' taskbar did not answer in time; its strip is not asked for back (it follows the bar's window)");
            }
        },
        crate::explorer::restore,
    );
}

/// Shows `text` once, in Windows' own box, on a thread of its own (so a panicking window thread
/// never runs a message loop inside its hook).
#[cfg(not(test))]
fn show(text: String) {
    if GIVEN.swap(true, Ordering::SeqCst) {
        return;
    }
    if test_mode() {
        log::log("could not start: no message box in Bevel95's test modes");
        return;
    }
    // A plain thread (not `worker::spawn`): the box is shown after a panic already, and the
    // program's end waits for it by its handle.
    let spawned = std::thread::Builder::new().name("could not start".into()).spawn(move || {
        use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MB_SETFOREGROUND, MB_TOPMOST, MessageBoxW};
        let text = crate::util::wide(&text);
        let title = crate::util::wide(&words::title());
        // SAFETY: null-terminated strings; no owner window.
        unsafe { MessageBoxW(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), MB_OK | MB_ICONERROR | MB_SETFOREGROUND | MB_TOPMOST) };
    });
    if let (Ok(h), Ok(mut b)) = (spawned, BOX.lock()) {
        *b = Some(h);
    }
}

// ---- The seam for the tests: no real box, no real taskbar ----

#[cfg(test)]
static SEEN: Mutex<Vec<String>> = Mutex::new(Vec::new());

#[cfg(test)]
fn give_back() {
    SEEN.lock().unwrap().push("taskbar given back".to_string());
}

#[cfg(test)]
fn show(text: String) {
    if GIVEN.swap(true, Ordering::SeqCst) {
        return;
    }
    if test_mode() {
        SEEN.lock().unwrap().push("no box (test mode)".to_string());
        return;
    }
    SEEN.lock().unwrap().push(format!("box: {text}"));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One test, as the statics are the process's (one box per process).
    #[test]
    fn a_failed_step_gives_the_taskbar_back_first_and_shows_one_box() {
        let take = || std::mem::take(&mut *SEEN.lock().unwrap());
        let reset = || {
            GIVEN.store(false, Ordering::SeqCst);
            SHOWN.store(false, Ordering::SeqCst);
        };
        // The window could not be made after the taskbar was hidden: back first, then the box.
        reset();
        take();
        failed(Step::Window, Some(1407), true);
        let seen = take();
        assert_eq!(seen.len(), 2, "{seen:?}");
        assert_eq!(seen[0], "taskbar given back");
        assert!(seen[1].starts_with("box: Bevel95 could not start.") && seen[1].contains("Step: window. Windows' error number: 1407."), "{seen:?}");
        assert!(seen[1].contains("was given back"));
        // Never a second box.
        failed(Step::Showing, None, true);
        assert_eq!(take(), vec!["taskbar given back".to_string()]);
        // The place: nothing hidden, nothing given back.
        reset();
        failed(Step::Place, Some(5), false);
        let seen = take();
        assert!(seen.len() == 1 && seen[0].contains("Step: place. Windows' error number: 5.") && seen[0].contains("not changed"), "{seen:?}");
        // A panic before the bar showed: the box, with the place only.
        reset();
        panic_before_shown(false, Taskbar::GivenBack);
        let seen = take();
        assert!(seen.len() == 1 && seen[0].contains("An error in Bevel95's own program") && seen[0].contains("Step: start (thread"), "{seen:?}");
        // After the bar showed: no box for a panic.
        reset();
        bar_showed();
        panic_before_shown(false, Taskbar::GivenBack);
        assert!(take().is_empty());
        // Bevel95's test modes: no box.
        reset();
        AS_IF_TEST_MODE.store(true, Ordering::SeqCst);
        failed(Step::Window, Some(8), false);
        AS_IF_TEST_MODE.store(false, Ordering::SeqCst);
        assert_eq!(take(), vec!["no box (test mode)".to_string()]);
    }
}
