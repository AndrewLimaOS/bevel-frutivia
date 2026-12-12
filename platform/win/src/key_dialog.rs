//! Windows 7's "Connect to a Network" (`bevel_core::seven::key_dialog`, a window of the control
//! kit), which the network flyout's Connect opens for a secured network without a profile: OK
//! makes the profile with the key typed and connects (`wifi::connect_new`, on a worker thread),
//! the dialog showing "Connecting to"; it closes once connected, or says Windows was unable to.
//!
//! The key passes through and is not kept: OK moves it out of the box (which is left empty) into
//! the attempt's thread, where it is wiped once the profile's XML holds it; it is never logged.
//! One attempt at a time, each with its own answer: Cancel, Close, the session's end or a change of
//! look while it connects cancels it (`wifi::Progress::cancel`: WlanDisconnect, then
//! WlanDeleteProfile), and an answer that comes after goes nowhere. The IME is off on the dialog,
//! the glass reads leave it out (`glass::leave_out`, so the magnifier never sees it),
//! and no picture of it is taken for Windows 7's opening and closing animation.

use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

use bevel_core::aero_controls::Glass;
use bevel_core::fb::Framebuffer;
use bevel_core::seven::key_dialog::{KeyDialog, Part, Stage};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::Input::Ime::{IACE_DEFAULT, ImmAssociateContextEx};
use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_CLOSE};

use crate::bar::with_app;
use crate::kit::{self, Hosted};
use crate::log::log;
use crate::util::take_focus;
use crate::wifi::{Available, Progress};

/// The timer that looks for the attempt's answer.
const ANSWERED: usize = 2;

/// The next attempt's number.
static NEXT: AtomicU64 = AtomicU64::new(1);
/// An attempt's thread is running (until it has ended, a cancelled one included).
static IN_FLIGHT: AtomicBool = AtomicBool::new(false);
/// The cancels' threads still undoing an attempt (the person's own Cancel and Close).
static UNDOING: AtomicUsize = AtomicUsize::new(0);

/// One connection's attempt: its number, what it shares with its thread, and its answer (true:
/// connected), which its thread alone writes.
struct Attempt {
    id: u64,
    progress: Arc<Progress>,
    answer: Arc<Mutex<Option<bool>>>,
}

impl Attempt {
    fn new() -> Attempt {
        Attempt { id: NEXT.fetch_add(1, Relaxed), progress: Arc::default(), answer: Arc::default() }
    }

    /// Its answer, once its thread gave it.
    fn answer(&self) -> Option<bool> {
        self.answer.lock().unwrap_or_else(|e| e.into_inner()).take()
    }
}

pub struct KeyHost {
    form: KeyDialog,
    network: Available,
    auto: bool,
    /// The attempt under way (none before OK, after its answer, or once cancelled).
    attempt: Option<Attempt>,
}

impl KeyHost {
    /// The person's own Cancel or Close: the attempt under way, if any, is cancelled and its answer
    /// no longer read. It is undone on a worker thread (WlanDisconnect and WlanDeleteProfile are
    /// calls to Windows' WLAN service, not made on the bar's thread while it goes on); the attempt's
    /// own thread also undoes it when it sees the flag (after every step, at least every half
    /// second), and the undoing happens once.
    fn cancel(&mut self) {
        if let Some(a) = self.attempt.take() {
            log("Connect to a Network: attempt cancelled");
            let (progress, network) = (a.progress, self.network.clone());
            progress.mark_cancelled();
            UNDOING.fetch_add(1, Relaxed);
            let spawned = bevel_winkit::worker::spawn("wi-fi cancel", move || {
                let _ended = Ended(&UNDOING);
                progress.cancel(&network);
            });
            if let Err(e) = spawned {
                // (The closure, its count's guard with it, never ran.)
                UNDOING.fetch_sub(1, Relaxed);
                log(&format!("wi-fi: the cancel's thread could not start ({e})"));
            }
        }
    }

    /// The session's end or the bar's end (`why`, Bevel95's own words): the attempt under way, if
    /// any, is cancelled and undone NOW, on this thread (the WLAN calls are short), since the
    /// process may be ended before a worker runs; then up to `SETTLE` is waited for an attempt's or
    /// a cancel's thread still undoing, so that no profile made with a key is left in Windows.
    fn cancel_now(&mut self, why: &str) {
        if let Some(a) = self.attempt.take() {
            log(&format!("Connect to a Network: attempt cancelled ({why}); undone at once"));
            a.progress.cancel(&self.network);
        }
        settle(why);
    }
}

/// How long the session's end and the bar's end wait for an attempt's thread to end.
const SETTLE: std::time::Duration = std::time::Duration::from_secs(2);

/// Waits (up to `SETTLE`) until no attempt's thread nor cancel's thread runs; one log line, with no
/// names, when one still does (a profile it made may then be left in Windows).
fn settle(why: &str) {
    if !wait_settled(SETTLE, || IN_FLIGHT.load(Relaxed) || UNDOING.load(Relaxed) > 0) {
        log(&format!("Connect to a Network: {why}: a connection's thread had not ended after 2 s; a profile it made may be left in Windows"));
    }
}

/// Polls `busy` until it is false (true) or `limit` has passed (false).
fn wait_settled(limit: std::time::Duration, busy: impl Fn() -> bool) -> bool {
    let until = std::time::Instant::now() + limit;
    while busy() {
        if std::time::Instant::now() >= until {
            return false;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    true
}

/// Lowers a count of running threads however its thread ends (a panic's unwinding included).
struct Ended(&'static AtomicUsize);

impl Drop for Ended {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Relaxed);
    }
}

impl Hosted for KeyHost {
    type F = KeyDialog;
    fn form(&self) -> &KeyDialog {
        &self.form
    }
    fn form_mut(&mut self) -> &mut KeyDialog {
        &mut self.form
    }
    fn activate(part: Part) {
        match part {
            Part::Ok => start(),
            Part::Hide | Part::Field => {}
            Part::Cancel | Part::Close => close(),
        }
    }
    fn created(hwnd: HWND) {
        // SAFETY: our own window, just made.
        unsafe {
            // No input context: the IME is off for the window, the key box with it.
            ImmAssociateContextEx(hwnd, null_mut(), 0);
        }
        // Out of the glass reads only: a capture exclusion would also hide it from remote-desktop streams.
        crate::glass::leave_out(hwnd);
        // Windows' own animation off (7 style), and none of Windows 7's: no picture of it is taken.
        crate::window_anim::opened::<KeyHost>(hwnd, true, false);
    }
    fn closing(&mut self, hwnd: HWND) {
        self.cancel();
        // SAFETY: our own window, still there.
        unsafe { ImmAssociateContextEx(hwnd, null_mut(), IACE_DEFAULT) };
        crate::glass::let_in(hwnd);
    }
    fn session_ending(&mut self) {
        // Not on a worker: the process may be ended before one runs.
        self.cancel_now("the session ends");
    }
    fn holds_secret() -> bool {
        true
    }
    fn request_close() {
        close();
    }
    fn timers() -> &'static [(usize, u32)] {
        &[(ANSWERED, 250)]
    }
    fn timer_needed(&self, id: usize) -> bool {
        id == ANSWERED && self.attempt.is_some()
    }
    fn timer(&mut self, id: usize) -> bool {
        let Some(ok) = self.attempt.as_ref().filter(|_| id == ANSWERED).and_then(Attempt::answer) else {
            return false;
        };
        // Answered: nothing left to cancel.
        if self.attempt.take().is_some() {
            log(if ok { "Connect to a Network: attempt connected" } else { "Connect to a Network: attempt failed" });
        }
        if ok {
            // Closed after this message, not inside the host's own handling of it.
            if let Some(hwnd) = kit::hwnd::<KeyHost>() {
                // SAFETY: a plain post to our own window.
                unsafe { PostMessageW(hwnd, WM_CLOSE, 0, 0) };
            }
            return false;
        }
        self.form.stage = Stage::Failed;
        true
    }
}

/// OK: the key moves out of the box into a new attempt on a worker thread, unless one is under way.
fn start() {
    // One attempt's thread at a time in the whole program: a cancelled one still ending (undoing
    // its profile) would otherwise meet the next attempt on the same network.
    if IN_FLIGHT.load(Relaxed) {
        log("Connect to a Network: the last attempt is still ending; OK waits for it");
        return;
    }
    let started = kit::with::<KeyHost, _>(|h| {
        if h.attempt.is_some() || h.form.key.is_empty() || h.form.stage != Stage::Key {
            return None;
        }
        h.form.stage = Stage::Connecting;
        let a = Attempt::new();
        let job = (a.id, h.network.clone(), h.form.key.take(), h.auto, a.progress.clone(), a.answer.clone());
        h.attempt = Some(a);
        Some(job)
    })
    .flatten();
    let Some((_id, n, key, auto, progress, answer)) = started else {
        return;
    };
    log("Connect to a Network: attempt started");
    IN_FLIGHT.store(true, Relaxed);
    let spawned = bevel_winkit::worker::spawn("wi-fi key", move || {
        // (Cleared however the thread ends, a panic's unwinding included.)
        struct Ended;
        impl Drop for Ended {
            fn drop(&mut self) {
                IN_FLIGHT.store(false, Relaxed);
            }
        }
        let _ended = Ended;
        let ok = crate::wifi::connect_new(&n, key, auto, &progress);
        *answer.lock().unwrap_or_else(|e| e.into_inner()) = Some(ok);
    });
    // (A thread not started dropped its key, wiped.)
    if let Err(e) = spawned {
        IN_FLIGHT.store(false, Relaxed);
        log(&format!("wi-fi key: the thread could not start ({e})"));
        kit::update::<KeyHost>(|h| {
            h.attempt = None;
            h.form.stage = Stage::Failed;
        });
        return;
    }
    kit::update::<KeyHost>(|_| {});
}

/// Opens the dialog for network `n`, "Connect automatically" given by the flyout (if it is open
/// already, it comes forward).
pub fn open(n: Available, auto: bool) {
    // The key box's buffer is overwritten by volatile writes and a fence (`wifi::wipe`), which the
    // compiler keeps, before any key is typed.
    bevel_core::secret::set_wiper(crate::wifi::wipe);
    if let Some(hwnd) = kit::hwnd::<KeyHost>() {
        take_focus(hwnd);
        return;
    }
    // Aero as the bar has it (`App::aero_glass`): above 100% the frame is Basic's, as the bar.
    let Some((m, color, aero)) = with_app(|app| (app.monitor, app.seven_color, app.aero_glass())) else {
        return;
    };
    // The frame's glass is one colour: the screen behind is never read for it.
    let glass = Glass { glass: Framebuffer::new(1, 1, color.opaque()), at: (0, 0), screen: (1, 1), basic: !aero, active: true };
    let form = KeyDialog::new(&n.ssid, glass);
    let place = |w: i32, h: i32| (m.left + (m.right - m.left - w) / 2, m.top + (m.bottom - m.top - h) / 2);
    if kit::open_seven_window(KeyHost { form, network: n, auto, attempt: None }, place).is_some() {
        log("opened Connect to a Network");
    }
}

/// Closes the dialog, if open, cancelling its attempt (`closing`); it goes at once, no picture taken.
pub fn close() {
    crate::window_anim::close::<KeyHost>(false);
}

/// The bar ends (Exit, a restart, an update, Restart Manager): the attempt under way is undone now,
/// on this thread, an attempt's or a cancel's thread still undoing is waited for (2 s at most),
/// and the dialog closes. After a panic (the bar closed by the panic hook's WM_CLOSE) nothing waits
/// on Windows' WLAN service: the dialog closes as at Close (the undoing on a worker, which the
/// process may not outlive), and a line says a profile may be left. A panic on the bar's own
/// thread ends the process at once and comes nowhere here; nothing records which network a profile
/// was made for, so neither `--restore` nor restore-taskbar.exe can undo it (Windows' own list
/// of saved networks can: Forget).
pub fn end_now() {
    if bevel_winkit::panic::happened() {
        if IN_FLIGHT.load(Relaxed) || kit::with::<KeyHost, _>(|h| h.attempt.is_some()).unwrap_or(false) {
            log("Connect to a Network: the bar ends after a panic during a connection; a profile it made may be left in Windows");
        }
        close();
        return;
    }
    if kit::with::<KeyHost, _>(|h| h.cancel_now("the bar ends")).is_none() {
        // No dialog open: a cancel's thread may still be undoing one closed just before.
        settle("the bar ends");
    }
    close();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each attempt has a number of its own and its own answer: a late answer of an attempt that
    /// was dropped (cancelled) is never read as the next one's.
    #[test]
    fn a_late_answer_goes_to_its_own_attempt() {
        let first = Attempt::new();
        let late = first.answer.clone();
        drop(first);
        let second = Attempt::new();
        *late.lock().unwrap() = Some(true);
        assert_eq!(second.answer(), None);
        *second.answer.lock().unwrap() = Some(false);
        assert_eq!((second.answer(), second.answer()), (Some(false), None));
        assert!(Attempt::new().id > second.id);
    }

    /// The bar's end and the session's end wait for a thread still undoing, but never longer than
    /// their limit; a thread that ends in time ends the wait at once.
    #[test]
    fn the_end_waits_for_an_undoing_thread_within_its_limit() {
        use std::time::{Duration, Instant};
        let began = Instant::now();
        assert!(!wait_settled(Duration::from_millis(100), || true));
        assert!(began.elapsed() < Duration::from_secs(1));
        let busy = std::sync::Arc::new(AtomicBool::new(true));
        let worker = busy.clone();
        let t = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(60));
            worker.store(false, Relaxed);
        });
        let began = Instant::now();
        assert!(wait_settled(Duration::from_secs(5), || busy.load(Relaxed)));
        assert!(began.elapsed() < Duration::from_secs(2));
        t.join().unwrap();
        // A count of running threads goes down however its thread ends.
        static COUNT: AtomicUsize = AtomicUsize::new(1);
        let _ = std::thread::spawn(|| {
            let _ended = Ended(&COUNT);
            panic!("a thread that panics");
        })
        .join();
        assert_eq!(COUNT.load(Relaxed), 0);
    }
}
