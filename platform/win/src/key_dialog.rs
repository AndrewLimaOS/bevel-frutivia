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
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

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
/// The attempt whose thread is running (until it has ended, a cancelled one included): its number
/// and when it began. One at a time in the whole program: a cancelled one still ending (undoing its
/// profile) would otherwise meet the next attempt on the same network.
static IN_FLIGHT: Mutex<Option<(u64, Instant)>> = Mutex::new(None);
/// The cancels' threads still undoing an attempt (the person's own Cancel and Close).
static UNDOING: AtomicUsize = AtomicUsize::new(0);
/// How long an attempt's thread may run before it is abandoned (`in_flight`): its wait for the
/// connection (30 s) and its WLAN calls, with room to spare. A thread still running then is stuck
/// in Windows' WLAN service; it is left to end by itself, and no longer holds the next attempt up.
const ABANDON_AFTER: Duration = Duration::from_secs(45);

/// Whether an attempt's thread still runs; one that began `ABANDON_AFTER` ago is abandoned (the
/// flag cleared, logged), so the flag can never stay set for good.
fn in_flight() -> bool {
    let mut f = IN_FLIGHT.lock().unwrap_or_else(|e| e.into_inner());
    let (running, abandoned) = flight_now(&mut f, Instant::now(), ABANDON_AFTER);
    drop(f);
    if abandoned {
        log("Connect to a Network: an attempt's thread had not ended after 45 s; it is abandoned (it ends by itself; a later attempt may begin)");
    }
    running
}

/// `in_flight`'s rule on `slot` at `now`: (still running, abandoned just now).
fn flight_now(slot: &mut Option<(u64, Instant)>, now: Instant, limit: Duration) -> (bool, bool) {
    match *slot {
        Some((_, since)) if now.saturating_duration_since(since) >= limit => {
            *slot = None;
            (false, true)
        }
        Some(_) => (true, false),
        None => (false, false),
    }
}

/// The attempt `id`'s thread ended (however it ends, a panic's unwinding included): the flag is
/// cleared if it is still this attempt's (an abandoned one's late end leaves a newer one's alone).
struct Landed(u64);

impl Drop for Landed {
    fn drop(&mut self) {
        let mut f = IN_FLIGHT.lock().unwrap_or_else(|e| e.into_inner());
        if f.is_some_and(|(id, _)| id == self.0) {
            *f = None;
        }
    }
}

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
    /// OK was pressed while an earlier attempt's thread still ran: "Connecting to" shows, and the
    /// attempt begins once that thread has ended (`timer`), once.
    waiting: bool,
}

/// What OK hands to an attempt's thread: its number, the network, the key, "Connect
/// automatically", and what it shares with the dialog.
type Job = (u64, Available, bevel_core::secret::Secret, bool, Arc<Progress>, Arc<Mutex<Option<bool>>>);

impl KeyHost {
    /// OK, or the end of the wait for an earlier attempt's thread: the key is checked (a key the
    /// network cannot take is refused in the dialog, `KeyDialog::refused`); while an attempt's
    /// thread still runs "Connecting to" shows and the attempt waits (`waiting`); else the key
    /// moves out of the box into a new attempt, returned for its thread (`launch`).
    fn begin(&mut self) -> Option<Job> {
        if self.attempt.is_some() || self.form.key.is_empty() || !(self.form.stage == Stage::Key || self.waiting) {
            return None;
        }
        if !self.form.key_fits() {
            if !self.form.refused {
                log("Connect to a Network: the key typed cannot be this network's (its length or its letters); refused");
            }
            self.form.refused = true;
            return None;
        }
        self.form.refused = false;
        self.form.stage = Stage::Connecting;
        if in_flight() {
            if !self.waiting {
                log("Connect to a Network: the last attempt is still ending; this one begins once it has ended");
            }
            self.waiting = true;
            return None;
        }
        self.waiting = false;
        let a = Attempt::new();
        let job = (a.id, self.network.clone(), self.form.key.take(), self.auto, a.progress.clone(), a.answer.clone());
        self.attempt = Some(a);
        Some(job)
    }

    /// The person's own Cancel or Close: the attempt under way, if any, is cancelled and its answer
    /// no longer read. It is undone on a worker thread (WlanDisconnect and WlanDeleteProfile are
    /// calls to Windows' WLAN service, not made on the bar's thread while it goes on); the attempt's
    /// own thread also undoes it when it sees the flag (after every step, at least every half
    /// second), and the undoing happens once.
    fn cancel(&mut self) {
        self.waiting = false;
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
        self.waiting = false;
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
    if !wait_settled(SETTLE, || in_flight() || UNDOING.load(Relaxed) > 0 || joins_running()) {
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
        id == ANSWERED && (self.attempt.is_some() || self.waiting)
    }
    fn timer(&mut self, id: usize) -> bool {
        // Waiting for an earlier attempt's thread: once it has ended (or is abandoned), this one
        // begins, once.
        if id == ANSWERED && self.waiting {
            if let Some(job) = self.begin()
                && !launch(job)
            {
                self.attempt = None;
                self.form.stage = Stage::Failed;
            }
            return true;
        }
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

/// OK: the key is checked and moves out of the box into a new attempt on a worker thread
/// (`KeyHost::begin`); the dialog shows what came of it.
fn start() {
    let job = kit::with::<KeyHost, _>(KeyHost::begin).flatten();
    let failed = job.is_some_and(|job| !launch(job));
    kit::update::<KeyHost>(|h| {
        if failed {
            h.attempt = None;
            h.form.stage = Stage::Failed;
        }
    });
}

/// Starts the attempt's thread for `job` (false: it could not start; its key, dropped, is wiped).
fn launch(job: Job) -> bool {
    let (id, n, key, auto, progress, answer) = job;
    log("Connect to a Network: attempt started");
    *IN_FLIGHT.lock().unwrap_or_else(|e| e.into_inner()) = Some((id, Instant::now()));
    let spawned = bevel_winkit::worker::spawn("wi-fi key", move || {
        // (Cleared however the thread ends, a panic's unwinding included.)
        let _landed = Landed(id);
        let ok = crate::wifi::connect_new(&n, key, auto, &progress);
        *answer.lock().unwrap_or_else(|e| e.into_inner()) = Some(ok);
    });
    if let Err(e) = spawned {
        drop(Landed(id));
        log(&format!("wi-fi key: the thread could not start ({e})"));
        return false;
    }
    true
}

/// Whether two networks are the same target for a key: the same adapter, the same name's bytes as
/// heard and the same security (a dialog open for one is never reused for another).
fn same_target(a: &Available, b: &Available) -> bool {
    a.interface.data1 == b.interface.data1
        && a.interface.data2 == b.interface.data2
        && a.interface.data3 == b.interface.data3
        && a.interface.data4 == b.interface.data4
        && a.raw == b.raw
        && a.ssid == b.ssid
        && (a.auth, a.cipher) == (b.auth, b.cipher)
}

/// What `open` does with a dialog already open: brought forward for the same network, replaced for
/// another (an outside review of 2026-12-12, finding 18: it was brought forward still bound to the
/// first network, and a key typed for the second went to the first).
#[derive(Debug, PartialEq, Eq)]
enum Reopen {
    Forward,
    Replace,
}

fn reopen(open: &Available, wanted: &Available) -> Reopen {
    if same_target(open, wanted) { Reopen::Forward } else { Reopen::Replace }
}

/// The joins of open networks under way (the flyout's Connect, no key, no dialog): each one's number,
/// progress and network, so that the bar's end and the session's end cancel and undo them as they do
/// a keyed attempt (an outside review of 2026-12-12, finding 19: such a join made its profile outside
/// any tracked attempt, and the bar's end could leave it in Windows).
static OPEN_JOINS: Mutex<Vec<(u64, Arc<Progress>, Available)>> = Mutex::new(Vec::new());

/// Takes a join off `OPEN_JOINS` however its thread ends (a panic's unwinding included).
struct Joined(u64);

impl Drop for Joined {
    fn drop(&mut self) {
        OPEN_JOINS.lock().unwrap_or_else(|e| e.into_inner()).retain(|(id, ..)| *id != self.0);
    }
}

/// Joins the open network `n` (no key) on a worker thread, tracked until its thread ends.
pub fn join_open(n: Available, auto: bool) {
    let id = NEXT.fetch_add(1, Relaxed);
    let progress = Arc::new(Progress::default());
    OPEN_JOINS.lock().unwrap_or_else(|e| e.into_inner()).push((id, progress.clone(), n.clone()));
    let spawned = bevel_winkit::worker::spawn("wi-fi connect", move || {
        let _joined = Joined(id);
        let _ = crate::wifi::connect_new(&n, bevel_core::secret::Secret::new(0), auto, &progress);
    });
    if let Err(e) = spawned {
        drop(Joined(id));
        log(&format!("wi-fi connect: the thread could not start ({e})"));
    }
}

/// Cancels every open network's join under way and undoes it now, on this thread (`why`: Bevel95's
/// own words). True when there was one.
fn cancel_open_joins(why: &str) -> bool {
    let joins: Vec<(u64, Arc<Progress>, Available)> = OPEN_JOINS.lock().unwrap_or_else(|e| e.into_inner()).clone();
    for (_, progress, network) in &joins {
        progress.cancel(network);
    }
    let count = joins.len();
    if count > 0 {
        log(&format!("Connect: {count} join(s) of an open network cancelled ({why}); undone at once"));
    }
    !joins.is_empty()
}

/// Whether an open network's join still runs.
fn joins_running() -> bool {
    !OPEN_JOINS.lock().unwrap_or_else(|e| e.into_inner()).is_empty()
}

/// The session ends for certain (the bar's WM_ENDSESSION): every join of an open network under way is
/// cancelled and undone now, and their threads waited for (2 s at most). A keyed attempt's dialog
/// does the same for its own (`KeyHost::session_ending`).
pub fn end_open_joins(why: &str) {
    if cancel_open_joins(why) {
        settle(why);
    }
}

/// Opens the dialog for network `n`, "Connect automatically" given by the flyout. One open for the
/// same network comes forward; one open for another network is closed first (its attempt cancelled
/// and undone, its key box wiped as the window goes: `closing`), and the dialog opens anew for `n`,
/// naming it.
pub fn open(n: Available, auto: bool) {
    // The key box's buffer is overwritten by volatile writes and a fence (`wifi::wipe`), which the
    // compiler keeps, before any key is typed.
    bevel_core::secret::set_wiper(crate::wifi::wipe, crate::wifi::wipe_words);
    if let Some(hwnd) = kit::hwnd::<KeyHost>() {
        match kit::with::<KeyHost, _>(|h| reopen(&h.network, &n)) {
            Some(Reopen::Replace) => {
                log("Connect to a Network: open for another network; closed and opened again for the one chosen now");
                close();
                if kit::hwnd::<KeyHost>().is_some() {
                    log("Connect to a Network: the open dialog did not close; the new network is not offered");
                    return;
                }
            }
            _ => {
                take_focus(hwnd);
                return;
            }
        }
    }
    // Aero as the bar has it (`App::aero_glass`, at every size).
    let Some((m, color, aero)) = with_app(|app| (app.monitor, app.seven_color, app.aero_glass())) else {
        return;
    };
    // The frame's glass is one colour: the screen behind is never read for it.
    let glass = Glass { glass: Framebuffer::new(1, 1, color.opaque()), at: (0, 0), screen: (1, 1), basic: !aero, active: true, era: bevel_core::aero_frame::Era::Seven };
    let mut form = KeyDialog::new(&n.ssid, glass);
    // A WPA network's key is checked at OK (8 to 63 characters, or 64 hexadecimal digits).
    form.passphrase = crate::wifi::passphrase_rule(&n);
    let place = |w: i32, h: i32| (m.left + (m.right - m.left - w) / 2, m.top + (m.bottom - m.top - h) / 2);
    if kit::open_seven_window(KeyHost { form, network: n, auto, attempt: None, waiting: false }, place).is_some() {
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
        if in_flight() || joins_running() || kit::with::<KeyHost, _>(|h| h.attempt.is_some()).unwrap_or(false) {
            log("Connect to a Network: the bar ends after a panic during a connection; a profile it made may be left in Windows");
        }
        close();
        return;
    }
    // The joins of open networks under way are undone too (finding 19), and waited for below.
    cancel_open_joins("the bar ends");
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

    /// An attempt's thread counts as running until it ends, or until `limit` after it began, when
    /// it is abandoned once; the end of an abandoned thread leaves a newer attempt's flag alone.
    #[test]
    fn the_flight_flag_never_stays_set_for_good() {
        let began = Instant::now();
        let mut slot = Some((7, began));
        assert_eq!(flight_now(&mut slot, began + Duration::from_secs(44), ABANDON_AFTER), (true, false));
        assert_eq!(flight_now(&mut slot, began + ABANDON_AFTER, ABANDON_AFTER), (false, true));
        assert_eq!((slot, flight_now(&mut slot, began + ABANDON_AFTER, ABANDON_AFTER)), (None, (false, false)));
    }

    fn host(key: &str, passphrase: Option<bool>) -> KeyHost {
        let glass = Glass { glass: Framebuffer::new(1, 1, 0xFF00_0000), at: (0, 0), screen: (1, 1), basic: false, active: true, era: bevel_core::aero_frame::Era::Seven };
        let mut form = KeyDialog::new("Made-up", glass);
        form.passphrase = passphrase;
        for ch in key.chars() {
            bevel_core::kit::Form::typed(&mut form, ch);
        }
        let network = Available {
            ssid: "Made-up".into(),
            signal: 50,
            secured: true,
            connected: false,
            has_profile: false,
            profile: String::new(),
            interface: windows_sys::core::GUID::from_u128(0),
            raw: b"Made-up".to_vec(),
            auth: 7,
            cipher: 4,
        };
        KeyHost { form, network, auto: true, attempt: None, waiting: false }
    }

    /// An outside review of 2026-12-12, finding 18: the dialog open for one network is brought
    /// forward only for that same network (adapter, name's bytes, security); for any other it is
    /// replaced, so a key typed is never sent for the network named before.
    #[test]
    fn an_open_dialog_is_reused_only_for_its_own_network() {
        let a = host("", None).network;
        assert_eq!(reopen(&a, &a.clone()), Reopen::Forward);
        let b = Available { ssid: "Other".into(), raw: b"Other".to_vec(), ..a.clone() };
        assert_eq!(reopen(&a, &b), Reopen::Replace, "another network");
        let elsewhere = Available { interface: windows_sys::core::GUID::from_u128(9), ..a.clone() };
        assert_eq!(reopen(&a, &elsewhere), Reopen::Replace, "the same name on another adapter");
        let other_security = Available { auth: 1, cipher: 0, ..a.clone() };
        assert_eq!(reopen(&a, &other_security), Reopen::Replace, "the same name, another security");
        let other_bytes = Available { raw: b"Made-up\0".to_vec(), ..a.clone() };
        assert_eq!(reopen(&a, &other_bytes), Reopen::Replace, "a name heard with other bytes");
    }

    /// An outside review of 2026-12-12, finding 19: a join of an open network is tracked while its
    /// thread runs, cancelled by the bar's or the session's end, and taken off the list however its
    /// thread ends. No profile was made here, so nothing is asked of Windows.
    #[test]
    fn an_open_networks_join_is_tracked_and_cancelled_at_the_end() {
        let n = host("", None).network;
        let progress = Arc::new(Progress::default());
        let id = NEXT.fetch_add(1, Relaxed);
        OPEN_JOINS.lock().unwrap().push((id, progress.clone(), n));
        assert!(joins_running());
        assert!(cancel_open_joins("a test"));
        assert!(progress.was_cancelled(), "its thread stops and undoes at its next look");
        assert!(!wait_settled(Duration::from_millis(50), joins_running), "still tracked until its thread ends");
        drop(Joined(id));
        assert!(OPEN_JOINS.lock().unwrap().iter().all(|(i, ..)| *i != id), "off the list");
    }

    /// OK with a key the network cannot take is refused in the dialog (nothing starts); OK while an
    /// earlier attempt's thread still runs shows "Connecting to" and waits, the key still in the
    /// box; once that thread has ended the attempt begins, once. Made-up keys; no thread started.
    #[test]
    fn ok_is_refused_or_waits_then_begins_once() {
        let mut h = host("short", Some(true));
        assert!(h.begin().is_none());
        assert!(h.form.refused && h.form.stage == Stage::Key && h.attempt.is_none() && !h.waiting);
        let mut h = host("made-up passphrase", Some(true));
        let other = NEXT.fetch_add(1, Relaxed);
        *IN_FLIGHT.lock().unwrap() = Some((other, Instant::now()));
        assert!(h.begin().is_none());
        assert!(h.waiting && h.form.stage == Stage::Connecting && !h.form.key.is_empty() && h.attempt.is_none());
        assert!(h.timer_needed(ANSWERED));
        // Still running: still waiting.
        assert!(h.begin().is_none() && h.waiting);
        // The earlier thread ends.
        drop(Landed(other));
        let job = h.begin().expect("begins");
        assert_eq!(job.2.expose(), "made-up passphrase");
        assert!(!h.waiting && h.form.key.is_empty() && h.attempt.as_ref().is_some_and(|a| a.id == job.0));
        assert!(h.begin().is_none(), "once");
        // (The job's key is dropped here, wiped; nothing was launched.)
    }

    /// The bar's end and the session's end wait for a thread still undoing, but never longer than
    /// their limit; a thread that ends in time ends the wait at once.
    #[test]
    fn the_end_waits_for_an_undoing_thread_within_its_limit() {
        use std::sync::atomic::AtomicBool;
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
