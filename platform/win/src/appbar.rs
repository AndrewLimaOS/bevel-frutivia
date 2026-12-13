//! Reserving the bottom of the screen the official way: an "appbar" (SHAppBarMessage), so
//! maximized windows stop above the bar, as they do with the real taskbar.
//!
//! Every SHAppBarMessage is a SendMessage to the first "Shell_TrayWnd" Windows finds (Bevel95's
//! stand-in, Explorer's taskbar, another program's), with no time limit of its own. So each call
//! here is made only right after that window answered (`explorer::first_window_answers_soon`:
//! Windows' hung count at once, then a WM_NULL within 200 ms); one that does not answer is not
//! called, the call is OWED (`owed`), and the bar's tick makes it again once the window answers
//! (`bar::settle_owed`; an outside review of 2026-12-12, fifth round, item 4: the strip given back
//! on the switch to Windows' taskbar, the reservation at the start and on the way back, and the
//! moves while the bar runs could each hold the bar's thread for as long as Explorer stalled).

use std::sync::atomic::{AtomicBool, Ordering};

use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::UI::Shell::{
    ABE_BOTTOM, ABM_NEW, ABM_QUERYPOS, ABM_REMOVE, ABM_SETPOS, ABM_WINDOWPOSCHANGED, APPBARDATA, SHAppBarMessage,
};

fn data(hwnd: HWND) -> APPBARDATA {
    APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: hwnd, ..Default::default() }
}

/// A call skipped because the first taskbar window did not answer is still to be made.
static OWED: AtomicBool = AtomicBool::new(false);
/// The skip was logged in this run (once).
static SKIP_SAID: AtomicBool = AtomicBool::new(false);

/// Whether a call skipped for want of an answer is still to be made (`bar::settle_owed`).
pub fn owed() -> bool {
    OWED.load(Ordering::SeqCst)
}

/// The owed call is being made again now (by the caller, which calls this module again).
pub fn clear_owed() {
    OWED.store(false, Ordering::SeqCst);
}

/// What this module asks of Windows: the probe and the call (the tests put their own in place).
#[derive(Clone, Copy)]
struct Shell {
    answers: fn() -> bool,
    send: fn(u32, &mut APPBARDATA) -> usize,
}

fn windows_answers() -> bool {
    crate::explorer::first_window_answers_soon()
}

fn windows_send(message: u32, abd: &mut APPBARDATA) -> usize {
    // SAFETY: a correctly sized APPBARDATA.
    unsafe { SHAppBarMessage(message, abd) }
}

thread_local! {
    static SHELL: std::cell::Cell<Shell> = const { std::cell::Cell::new(Shell { answers: windows_answers, send: windows_send }) };
}

/// `message` sent only right after the first taskbar window answered; None (and owed, unless
/// `owes` is false) when it did not.
fn send(message: u32, abd: &mut APPBARDATA, what: &str, owes: bool) -> Option<usize> {
    let shell = SHELL.with(std::cell::Cell::get);
    if !(shell.answers)() {
        if owes {
            OWED.store(true, Ordering::SeqCst);
        }
        if !SKIP_SAID.swap(true, Ordering::SeqCst) {
            crate::log::log(&format!(
                "appbar: Windows' taskbar did not answer at once; {what} is not asked of it now (it is asked again once it answers)"
            ));
        }
        return None;
    }
    Some((shell.send)(message, abd))
}

/// Registers `hwnd` as an appbar; the shell will send it `callback` messages. False if it
/// was already registered, or when the first taskbar window did not answer (then owed).
pub fn register(hwnd: HWND, callback: u32) -> bool {
    let mut abd = data(hwnd);
    abd.uCallbackMessage = callback;
    send(ABM_NEW, &mut abd, "the bar's reservation", true).is_some_and(|r| r != 0)
}

/// Gives the reserved space back: true when it was asked of Windows (harmless if `hwnd` is not
/// registered, or no longer exists: that is how the watchdog cleans up after a killed bar); false
/// when the first taskbar window did not answer (then owed).
pub fn remove(hwnd: HWND) -> bool {
    let mut abd = data(hwnd);
    send(ABM_REMOVE, &mut abd, "giving the bar's strip back", true).is_some()
}

/// Reserves a strip `height` pixels tall along the bottom of `monitor` and returns where the
/// window should go. The shell may move the strip up (e.g. above another appbar) but only
/// fixes its bottom edge, so the top is recomputed from it, as ManagedShell does. The strip is
/// `bevel_core::bar_place::strip`'s, the one computation for the request and the window; whether
/// Windows really took it is looked at afterwards (`bar::check_place`). The strip asked for when
/// the first taskbar window does not answer (the reservation then owed).
pub fn place(hwnd: HWND, monitor: RECT, height: i32) -> RECT {
    let mut abd = data(hwnd);
    abd.uEdge = ABE_BOTTOM;
    let edges = bevel_core::start_failure::Edges { left: monitor.left, top: monitor.top, right: monitor.right, bottom: monitor.bottom };
    let s = bevel_core::bar_place::strip(edges, height);
    abd.rc = RECT { left: s.left, top: s.top, right: s.right, bottom: s.bottom };
    let Some(queried) = send(ABM_QUERYPOS, &mut abd, "the bar's reservation", true) else { return abd.rc };
    abd.rc.top = abd.rc.bottom - height;
    let Some(set) = send(ABM_SETPOS, &mut abd, "the bar's reservation", true) else { return abd.rc };
    // Windows always answers TRUE to both; 0 comes back only when the call never reached Explorer
    // (Bevel95's stand-in passes it on with a time limit). Said once per run: the look at the work
    // area puts it right.
    if !(queried != 0 && set != 0) && !SAID.swap(true, Ordering::SeqCst) {
        crate::log::log(&format!(
            "appbar: Windows did not answer the bar's reservation (query {}, set {}); the work area is looked at again soon",
            u8::from(queried != 0),
            u8::from(set != 0)
        ));
    }
    abd.rc
}

/// The unanswered reservation was logged in this run.
static SAID: AtomicBool = AtomicBool::new(false);

/// Appbars tell the shell when they have moved (WM_WINDOWPOSCHANGED), per the docs. Not owed when
/// skipped: the next move tells it again, and the look at the work area follows the strip.
pub fn window_pos_changed(hwnd: HWND) {
    let mut abd = data(hwnd);
    let _ = send(ABM_WINDOWPOSCHANGED, &mut abd, "the bar's move", false);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    thread_local! {
        static SENT: RefCell<Vec<u32>> = const { RefCell::new(Vec::new()) };
        static ANSWERS: std::cell::Cell<bool> = const { std::cell::Cell::new(true) };
    }

    fn fake_answers() -> bool {
        ANSWERS.with(std::cell::Cell::get)
    }

    fn fake_send(message: u32, _abd: &mut APPBARDATA) -> usize {
        SENT.with(|s| s.borrow_mut().push(message));
        1
    }

    fn sent() -> Vec<u32> {
        SENT.with(|s| std::mem::take(&mut *s.borrow_mut()))
    }

    /// The fifth round's item 4: no SHAppBarMessage reaches a first taskbar window that did not
    /// answer just before (it would wait on it without a limit): register, remove, the placing's
    /// two calls and the move's call are each skipped then; the strip asked for is still given for
    /// the window, the call is owed (not for a move), and with an answering window every call goes
    /// out in its order. A fake shell stands in: no message reaches Windows here.
    #[test]
    fn no_appbar_call_reaches_a_taskbar_that_does_not_answer() {
        SHELL.with(|s| s.set(Shell { answers: fake_answers, send: fake_send }));
        let bar = std::ptr::dangling_mut::<std::ffi::c_void>();
        let monitor = RECT { left: 0, top: 0, right: 1920, bottom: 1080 };

        ANSWERS.with(|a| a.set(false));
        clear_owed();
        assert!(!remove(bar), "not given back");
        assert!(owed(), "owed");
        clear_owed();
        assert!(!register(bar, 0x8000));
        assert!(owed());
        clear_owed();
        let rc = place(bar, monitor, 30);
        assert_eq!((rc.top, rc.bottom), (1050, 1080), "the strip asked for, for the window");
        assert!(owed());
        clear_owed();
        window_pos_changed(bar);
        assert!(!owed(), "a move is not owed");
        assert!(sent().is_empty(), "nothing was sent to a taskbar that did not answer");

        ANSWERS.with(|a| a.set(true));
        assert!(remove(bar));
        assert!(register(bar, 0x8000));
        let _ = place(bar, monitor, 30);
        window_pos_changed(bar);
        assert_eq!(sent(), vec![ABM_REMOVE, ABM_NEW, ABM_QUERYPOS, ABM_SETPOS, ABM_WINDOWPOSCHANGED]);
        assert!(!owed());
        SHELL.with(|s| s.set(Shell { answers: windows_answers, send: windows_send }));
    }
}
