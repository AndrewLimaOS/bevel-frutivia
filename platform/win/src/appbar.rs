//! Reserving the bottom of the screen the official way: an "appbar" (SHAppBarMessage), so
//! maximized windows stop above the bar, as they do with the real taskbar.
//!
//! Every SHAppBarMessage is a SendMessage to the first "Shell_TrayWnd" Windows finds (Bevel95's
//! stand-in, Explorer's taskbar, another program's), with no time limit of its own. So each call
//! here is made only right after that window answered; one that does not answer is not called, the
//! call is OWED (`owed`), and the bar's tick makes it again once the window answers
//! (`bar::settle_owed`; an outside review of 2026-12-12, fifth round, item 4: the strip given back
//! on the switch to Windows' taskbar, the reservation at the start and on the way back, and the
//! moves while the bar runs could each hold the bar's thread for as long as Explorer stalled).
//!
//! The proof before a reservation (ABM_NEW, ABM_QUERYPOS, ABM_SETPOS) or the strip given back
//! (ABM_REMOVE) is the restore's (`RESTORE_WAITS`: Windows' hung count at once, then a WM_NULL
//! within 1 s for a stand-in, 5 s for Explorer): those calls are made when Explorer is busy (auto-hide
//! just switched, a sign-in, a restart), and a reservation skipped at the start or on the way back
//! was asked again only through the stand-in, which after an ABM_REMOVE left the whole screen as the
//! work area (the 3.1 strip, 2026-12-10). Only the move's call (ABM_WINDOWPOSCHANGED, many and never
//! owed) keeps a look's 200 ms (`LOOK_WAITS`; the sixth round, item 1). A thread silent for 5 s is
//! counted as hung by Windows, so after one proof run out the next ones return at once.

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

use bevel_core::taskbar_record::{LOOK_WAITS, RESTORE_WAITS, Waits};
use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::UI::Shell::{
    ABE_BOTTOM, ABM_NEW, ABM_QUERYPOS, ABM_REMOVE, ABM_SETPOS, ABM_WINDOWPOSCHANGED, APPBARDATA, SHAppBarMessage,
};

fn data(hwnd: HWND) -> APPBARDATA {
    APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: hwnd, ..Default::default() }
}

/// What a call skipped for want of an answer left to do (the sixth round, item 3: one flag served
/// both, and a later call that succeeded never cleared it). The latest wish wins: the strip given
/// back (sent) leaves nothing owed, also a reservation (the bar no longer wants one); a reservation
/// made whole (registered, then placed) leaves nothing owed, also a strip to give back (the bar wants
/// it again).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Owed {
    Nothing,
    /// ABM_NEW, ABM_QUERYPOS or ABM_SETPOS skipped: the reservation is to be asked again.
    Reservation,
    /// ABM_REMOVE skipped: the strip is to be given back.
    GiveBack,
}

static OWED: AtomicU8 = AtomicU8::new(0);
/// ABM_NEW went out since the last ABM_REMOVE (a skipped ABM_NEW makes it unknown: false), so that a
/// placing alone does not count as a whole reservation.
static REGISTERED: AtomicBool = AtomicBool::new(false);
/// The skip was logged in this run (once).
static SKIP_SAID: AtomicBool = AtomicBool::new(false);

fn set_owed(owed: Owed) {
    OWED.store(owed as u8, Ordering::SeqCst);
}

/// What is owed now (`bar::settle_owed`).
pub fn owed_now() -> Owed {
    match OWED.load(Ordering::SeqCst) {
        1 => Owed::Reservation,
        2 => Owed::GiveBack,
        _ => Owed::Nothing,
    }
}

/// Whether a call skipped for want of an answer is still to be made (`bar::settle_owed`).
pub fn owed() -> bool {
    owed_now() != Owed::Nothing
}

/// The tests start from nothing owed and nothing registered.
#[cfg(test)]
fn clear_owed() {
    REGISTERED.store(false, Ordering::SeqCst);
    set_owed(Owed::Nothing);
}

/// The strip went back (ABM_REMOVE sent): nothing is owed, no registration is known.
fn given_back() {
    REGISTERED.store(false, Ordering::SeqCst);
    set_owed(Owed::Nothing);
}

/// What this module asks of Windows: the probe and the call (the tests put their own in place).
#[derive(Clone, Copy)]
struct Shell {
    answers: fn(Waits) -> bool,
    send: fn(u32, &mut APPBARDATA) -> usize,
}

fn windows_answers(waits: Waits) -> bool {
    crate::explorer::first_window_answers_within(waits)
}

fn windows_send(message: u32, abd: &mut APPBARDATA) -> usize {
    // SAFETY: a correctly sized APPBARDATA.
    unsafe { SHAppBarMessage(message, abd) }
}

thread_local! {
    static SHELL: std::cell::Cell<Shell> = const { std::cell::Cell::new(Shell { answers: windows_answers, send: windows_send }) };
}

/// `message` sent only right after the first taskbar window answered; None (and `owes` owed, when
/// given) when it did not. An owed call is proven with the restore's waits, a move's with a look's
/// (see the top of this file).
fn send(message: u32, abd: &mut APPBARDATA, what: &str, owes: Option<Owed>) -> Option<usize> {
    let shell = SHELL.with(std::cell::Cell::get);
    if !(shell.answers)(if owes.is_some() { RESTORE_WAITS } else { LOOK_WAITS }) {
        if let Some(owed) = owes {
            set_owed(owed);
        }
        let owes = owes.is_some();
        // True on every path that comes here: an owed call is asked again by the bar's tick while it
        // runs (`bar::settle_owed`); the give-back paths at the end never come here (`remove_proven`).
        if !SKIP_SAID.swap(true, Ordering::SeqCst) {
            let again = if owes { "it is asked again once it answers" } else { "the next move tells it" };
            crate::log::log(&format!("appbar: Windows' taskbar did not answer in time; {what} is not asked of it now ({again})"));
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
    let Some(answer) = send(ABM_NEW, &mut abd, "the bar's reservation", Some(Owed::Reservation)) else {
        REGISTERED.store(false, Ordering::SeqCst);
        return false;
    };
    // Registered (FALSE: it already was). A strip owed back is not wanted any more; an owed
    // reservation stays owed until the placing goes out.
    REGISTERED.store(true, Ordering::SeqCst);
    if owed_now() == Owed::GiveBack {
        set_owed(Owed::Nothing);
    }
    answer != 0
}

/// Gives the reserved space back: true when it was asked of Windows (harmless if `hwnd` is not
/// registered, or no longer exists: that is how the watchdog cleans up after a killed bar); false
/// when the first taskbar window did not answer (then owed).
pub fn remove(hwnd: HWND) -> bool {
    let mut abd = data(hwnd);
    let sent = send(ABM_REMOVE, &mut abd, "giving the bar's strip back", Some(Owed::GiveBack)).is_some();
    if sent {
        given_back();
    }
    sent
}

/// Gives the reserved space back right after the CALLER proved the first taskbar window answers (the
/// give-back's `answers`: `explorer::first_window_answers`, 5 s for Explorer): no probe of its own.
/// The bar's end, the could-not-start box and the panic hook use it (the sixth round, item 2: a
/// second, 200 ms probe right after `show_trays` had made Explorer busy skipped ABM_REMOVE at Exit,
/// with nothing left to ask it again).
pub fn remove_proven(hwnd: HWND) {
    let mut abd = data(hwnd);
    let shell = SHELL.with(std::cell::Cell::get);
    let _ = (shell.send)(ABM_REMOVE, &mut abd);
    given_back();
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
    let Some(queried) = send(ABM_QUERYPOS, &mut abd, "the bar's reservation", Some(Owed::Reservation)) else { return abd.rc };
    abd.rc.top = abd.rc.bottom - height;
    let Some(set) = send(ABM_SETPOS, &mut abd, "the bar's reservation", Some(Owed::Reservation)) else { return abd.rc };
    // Both went out: the reservation is whole when the bar is registered; else (its ABM_NEW skipped)
    // it is still owed.
    set_owed(if REGISTERED.load(Ordering::SeqCst) { Owed::Nothing } else { Owed::Reservation });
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
    let _ = send(ABM_WINDOWPOSCHANGED, &mut abd, "the bar's move", None);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    thread_local! {
        static SENT: RefCell<Vec<u32>> = const { RefCell::new(Vec::new()) };
        static ANSWERS: std::cell::Cell<bool> = const { std::cell::Cell::new(true) };
        static WAITS: RefCell<Vec<Waits>> = const { RefCell::new(Vec::new()) };
    }

    /// The owed state is the process's: the tests that read it take turns.
    static TURNS: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn turn() -> std::sync::MutexGuard<'static, ()> {
        TURNS.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn fake_answers(waits: Waits) -> bool {
        WAITS.with(|w| w.borrow_mut().push(waits));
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
        let _turn = turn();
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
        let waits = WAITS.with(|w| std::mem::take(&mut *w.borrow_mut()));
        assert_eq!(waits, [RESTORE_WAITS, RESTORE_WAITS, RESTORE_WAITS, LOOK_WAITS], "the placing stops at its first skip");

        ANSWERS.with(|a| a.set(true));
        assert!(remove(bar));
        assert!(register(bar, 0x8000));
        let _ = place(bar, monitor, 30);
        window_pos_changed(bar);
        assert_eq!(sent(), vec![ABM_REMOVE, ABM_NEW, ABM_QUERYPOS, ABM_SETPOS, ABM_WINDOWPOSCHANGED]);
        assert!(!owed());
        // The sixth round, item 1: every call but the move's proven with the restore's waits.
        let waits = WAITS.with(|w| std::mem::take(&mut *w.borrow_mut()));
        assert_eq!(waits, [RESTORE_WAITS, RESTORE_WAITS, RESTORE_WAITS, RESTORE_WAITS, LOOK_WAITS]);
        SHELL.with(|s| s.set(Shell { answers: windows_answers, send: windows_send }));
    }

    /// The sixth round, item 2: at the give-back the caller has just proven the taskbar (5 s for
    /// Explorer); `remove_proven` sends ABM_REMOVE straight away and asks no probe of its own, so a
    /// busy moment right after `show_trays` can no longer skip it. The probe here would say no: it is
    /// never asked.
    #[test]
    fn the_strip_given_back_after_the_callers_proof_asks_no_second_probe() {
        let _turn = turn();
        SHELL.with(|s| s.set(Shell { answers: fake_answers, send: fake_send }));
        ANSWERS.with(|a| a.set(false));
        clear_owed();
        let bar = std::ptr::dangling_mut::<std::ffi::c_void>();
        remove_proven(bar);
        assert_eq!(sent(), vec![ABM_REMOVE]);
        assert!(WAITS.with(|w| w.borrow().is_empty()), "no probe asked");
        assert!(!owed());
        ANSWERS.with(|a| a.set(true));
        SHELL.with(|s| s.set(Shell { answers: windows_answers, send: windows_send }));
    }

    /// The sixth round, item 3: what is owed is the reservation or the strip given back, apart, and
    /// a later call that goes out clears it: the latest wish wins. A reservation is whole only when
    /// the bar is registered and the placing went out; a move's skip changes nothing.
    #[test]
    fn what_is_owed_is_told_apart_and_cleared_by_the_call_that_goes_out() {
        let _turn = turn();
        SHELL.with(|s| s.set(Shell { answers: fake_answers, send: fake_send }));
        let bar = std::ptr::dangling_mut::<std::ffi::c_void>();
        let monitor = RECT { left: 0, top: 0, right: 1920, bottom: 1080 };
        let answering = |yes: bool| ANSWERS.with(|a| a.set(yes));
        clear_owed();

        // The registration skipped: the reservation owed; registered later, still owed until placed.
        answering(false);
        register(bar, 0x8000);
        assert_eq!(owed_now(), Owed::Reservation);
        answering(true);
        register(bar, 0x8000);
        assert_eq!(owed_now(), Owed::Reservation, "registered, not yet placed");
        let _ = place(bar, monitor, 30);
        assert_eq!(owed_now(), Owed::Nothing, "the reservation whole");

        // The placing skipped after a registration: owed; then the strip given back: nothing owed
        // (the bar no longer wants a reservation).
        answering(false);
        let _ = place(bar, monitor, 30);
        assert_eq!(owed_now(), Owed::Reservation);
        window_pos_changed(bar);
        assert_eq!(owed_now(), Owed::Reservation, "a move's skip changes nothing");
        answering(true);
        assert!(remove(bar));
        assert_eq!(owed_now(), Owed::Nothing);

        // The strip given back skipped: owed back; asked again and sent: cleared.
        answering(false);
        assert!(!remove(bar));
        assert_eq!(owed_now(), Owed::GiveBack);
        answering(true);
        assert!(remove(bar));
        assert_eq!(owed_now(), Owed::Nothing);

        // Owed back, then the bar reserves again (the way back from Windows' taskbar): the
        // registration clears it.
        answering(false);
        remove(bar);
        assert_eq!(owed_now(), Owed::GiveBack);
        answering(true);
        register(bar, 0x8000);
        assert_eq!(owed_now(), Owed::Nothing);

        // A placing that goes out without the bar registered (its ABM_NEW skipped, the strip given
        // back since): still owed. remove_proven clears as remove does.
        assert!(remove(bar));
        let _ = place(bar, monitor, 30);
        assert_eq!(owed_now(), Owed::Reservation, "placed, never registered");
        remove_proven(bar);
        assert_eq!(owed_now(), Owed::Nothing);
        let _ = sent();
        let _ = WAITS.with(|w| std::mem::take(&mut *w.borrow_mut()));
        SHELL.with(|s| s.set(Shell { answers: windows_answers, send: windows_send }));
    }

    thread_local! {
        /// The made-up class the real probe asks in `real_probe` (never "Shell_TrayWnd").
        static CLASS: RefCell<String> = const { RefCell::new(String::new()) };
    }

    fn real_probe(waits: Waits) -> bool {
        CLASS.with(|c| crate::explorer::first_of_class_answers(&c.borrow(), waits))
    }

    /// A window procedure that takes 300 ms over each WM_NULL (a busy taskbar that still answers).
    unsafe extern "system" fn slow_window(hwnd: HWND, msg: u32, wparam: usize, lparam: isize) -> isize {
        use windows_sys::Win32::UI::WindowsAndMessaging::{DefWindowProcW, WM_NULL};
        if msg == WM_NULL {
            std::thread::sleep(std::time::Duration::from_millis(300));
        }
        // SAFETY: the default handling of this test's own window.
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    }

    /// A never-shown window of `class` on a thread of its own: `pumps` whether its thread takes its
    /// messages (through `slow_window`) or never takes one. Returns the thread's id, a sender that ends
    /// a silent thread, and the thread.
    fn test_window(class: String, pumps: bool) -> (u32, std::sync::mpsc::Sender<()>, std::thread::JoinHandle<()>) {
        use crate::util::wide;
        use std::ptr::{null, null_mut};
        use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DispatchMessageW, GetMessageW, MSG, PM_NOREMOVE, PeekMessageW, RegisterClassW, WNDCLASSW, WS_POPUP,
        };
        let (ready, wait) = std::sync::mpsc::channel();
        let (stop, stopped) = std::sync::mpsc::channel::<()>();
        let thread = std::thread::spawn(move || {
            let name = wide(&class);
            // SAFETY: a class of this test's own; a window never shown; the strings live through the
            // calls; the window goes with this thread.
            unsafe {
                let instance = GetModuleHandleW(null());
                let wc = WNDCLASSW { lpfnWndProc: Some(slow_window), hInstance: instance, lpszClassName: name.as_ptr(), ..Default::default() };
                RegisterClassW(&wc);
                let w = CreateWindowExW(0, name.as_ptr(), null(), WS_POPUP, 0, 0, 1, 1, null_mut(), null_mut(), instance, null());
                assert!(!w.is_null());
                let mut msg = MSG::default();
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
    }

    /// The sixth round, item 1, through the seam with the REAL probe on windows of made-up classes
    /// (never the taskbar; no message reaches Windows' shell: the send is the fake). A taskbar that
    /// answers after 300 ms gets the reservation and the strip given back (proven with the restore's
    /// waits), nothing is owed, and only the move's call (a look's 200 ms) is skipped. One that never
    /// answers is waited on only up to the bound (5 s for Explorer), the reservation is owed, and the
    /// placing's two calls after it cost nothing more (Windows counts the silent thread as hung by
    /// then).
    #[test]
    fn the_reservation_waits_for_a_busy_taskbar_up_to_the_bound() {
        use std::time::{Duration, Instant};
        use windows_sys::Win32::UI::WindowsAndMessaging::{PostThreadMessageW, WM_QUIT};
        let _turn = turn();
        let pid = std::process::id();
        let bar = std::ptr::dangling_mut::<std::ffi::c_void>();
        let monitor = RECT { left: 0, top: 0, right: 1920, bottom: 1080 };
        SHELL.with(|s| s.set(Shell { answers: real_probe, send: fake_send }));
        clear_owed();

        // Busy: answers each WM_NULL after 300 ms.
        CLASS.with(|c| *c.borrow_mut() = format!("Bevel95TestSlowTray{pid}"));
        let (id, _stop, slow) = test_window(format!("Bevel95TestSlowTray{pid}"), true);
        let started = Instant::now();
        assert!(register(bar, 0x8000), "registered with a taskbar that answers after 300 ms");
        assert!(started.elapsed() >= Duration::from_millis(280), "{:?}", started.elapsed());
        assert!(!owed(), "not owed");
        let rc = place(bar, monitor, 30);
        assert_eq!((rc.top, rc.bottom), (1050, 1080));
        assert!(remove(bar));
        assert!(!owed());
        window_pos_changed(bar);
        assert!(!owed(), "a move is never owed");
        assert_eq!(sent(), vec![ABM_NEW, ABM_QUERYPOS, ABM_SETPOS, ABM_REMOVE], "the move's call skipped: a look's 200 ms is less than 300");
        // SAFETY: a message to a thread of this test.
        unsafe { PostThreadMessageW(id, WM_QUIT, 0, 0) };
        slow.join().unwrap();

        // Never answers: waited on up to Explorer's 5 s, owed.
        CLASS.with(|c| *c.borrow_mut() = format!("Bevel95TestSilentTray{pid}"));
        let (_, stop_silent, silent) = test_window(format!("Bevel95TestSilentTray{pid}"), false);
        let started = Instant::now();
        assert!(!register(bar, 0x8000));
        let took = started.elapsed();
        assert!(owed(), "owed");
        assert!(took >= Duration::from_millis(4500), "the bound waited for: {took:?}");
        let _ = place(bar, monitor, 30);
        let all = started.elapsed();
        assert!(sent().is_empty(), "nothing sent to a taskbar that never answered");
        if std::env::var_os("BEVEL95_TIMED").is_some() {
            assert!(took < Duration::from_millis(5800), "not beyond the bound: {took:?}");
            assert!(all < Duration::from_millis(7000), "the placing after it: {all:?}");
        }
        stop_silent.send(()).unwrap();
        silent.join().unwrap();
        clear_owed();
        SHELL.with(|s| s.set(Shell { answers: windows_answers, send: windows_send }));
    }
}
