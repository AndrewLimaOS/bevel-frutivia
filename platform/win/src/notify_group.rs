//! Program Manager's "Notification Area" group, the bar's side (2026-12-10; the person's decision:
//! "Yes, a group"; `bevel_core::progman::notify`). The bar owns the notification area's stand-in, so
//! it owns the list: this copy's Program Manager asks for it (`WM_NOTIFY_LIST`, naming its own hidden
//! window), and is sent it (WM_COPYDATA, `LIST_DATA`) whenever it changes while the 3.1 style is the
//! bar's and the bar is in charge; when that stops (Windows' taskbar, another style) it is told the
//! group goes (`GONE_DATA`). An item acted on comes back (`WM_NOTIFY_ACT`: the icon's owner window and
//! number, never a place in the group) and is passed on to the icon's program by the very code that
//! passes a click beside the clock on in the other looks (`tray::mouse_down`, `mouse_up`), at the
//! pointer's place; an icon gone by then gets nothing.

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use bevel_core::progman::notify::{self, Act};
use windows_sys::Win32::Foundation::{HWND, POINT};
use windows_sys::Win32::System::DataExchange::COPYDATASTRUCT;
use windows_sys::Win32::UI::WindowsAndMessaging::{GetCursorPos, GetWindowThreadProcessId, IsWindow, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_COPYDATA};

use crate::log::log;
use crate::tray::{self, Button};
use crate::util::Private;

/// Program Manager asks for the list: wParam its hidden window (which must be this copy's Program
/// Manager's: same process as `win31::progman_window`).
pub static WM_NOTIFY_LIST: Private = Private::new("Bevel95.Bar.NotifyList");
/// Program Manager acts on an item: wParam the icon's owner window, lParam its number shifted left by
/// 8 bits with the act's code (`notify::Act::code`) in the low 8.
pub static WM_NOTIFY_ACT: Private = Private::new("Bevel95.Bar.NotifyAct");
/// WM_COPYDATA's dwData for the list (`notify::encode`) and for "the group goes".
pub const LIST_DATA: usize = 0xB95A;
pub const GONE_DATA: usize = 0xB95B;

/// The project's test icon's number (`tools\dev\testicon.ps1`: 0xBE957E57, "Bevel95 test").
const TEST_ICON_NUMBER: u32 = 0xBE95_7E57;

/// A live test's seam (2026-12-10): `BEVEL95_TEST_NOTIFY_ONLY=1` in a portable copy (only there, as
/// `BEVEL95_TEST_DESKTOP`) makes the group hold the test icon alone and refuses an act on any other
/// icon, so a live try can never reach one of the person's own notification icons.
fn test_icon_only() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        let on = std::env::var("BEVEL95_TEST_NOTIFY_ONLY").is_ok_and(|v| v == "1") && crate::portable_links::portable_folder().is_some();
        if on {
            log("Notification Area group: a live test's seam: the test icon alone (BEVEL95_TEST_NOTIFY_ONLY, a portable copy)");
        }
        on
    })
}

/// The stand-in's icons as the group takes them (the test icon alone under the seam).
fn sources() -> Vec<notify::Source> {
    let all = tray::for_group();
    if test_icon_only() { all.into_iter().filter(|s| s.uid == TEST_ICON_NUMBER).collect() } else { all }
}

/// Program Manager's hidden window that asked (0: none).
static HUB: AtomicUsize = AtomicUsize::new(0);

#[derive(Clone, Debug, PartialEq)]
enum Sent {
    Nothing,
    List(Vec<u8>),
    Gone,
}

/// What Program Manager has for certain (`sent`: only what it took), the stand-in's changes counted
/// (`tray::changes`) when that list was taken, and when a failed send may be tried again. An outside
/// review of 2026-12-12, finding 37: the count moved on before a send succeeded (a timed-out A+B
/// was never sent again), and a failed removal was taken for done.
struct Delivery {
    sent: Sent,
    sent_at: u64,
    retry_at: Option<Instant>,
    /// Sends not taken in a row (0 after one is taken).
    failures: u32,
    /// After `RETRY_MOST` failures in a row: the situation (in charge, the icons' change count) in
    /// which the tries stopped; nothing is sent again until it changes.
    stopped: Option<(bool, u64)>,
}

/// What the tick is to send now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Want {
    List,
    Gone,
}

/// How long the first failed send waits before it is tried again (each try may wait 2 s for
/// Program Manager on the bar's thread); each further failure in a row doubles the wait (5, 10, 20,
/// 40, 80 s), and after `RETRY_MOST` failures in a row the tries stop until something changes (the
/// icons, or whether the 3.1 notification area is the bar's), and even then come at most every 80 s.
/// A review of round 2 of the repairs after an outside review of 2026-12-12: a slow Program Manager
/// was asked every 5 s for ever.
const RETRY_AFTER: Duration = Duration::from_secs(5);
const RETRY_MOST: u32 = 5;

impl Delivery {
    const fn new() -> Delivery {
        Delivery { sent: Sent::Nothing, sent_at: u64::MAX, retry_at: None, failures: 0, stopped: None }
    }

    /// What to send now: the group's end when the 3.1 notification area is not the bar's; else the
    /// list when the icons changed since the one taken (or none was); nothing while a failed send
    /// waits for its retry, nor after the tries stopped while nothing changed.
    fn wants(&self, in_charge_31: bool, changes: u64, now: Instant) -> Option<Want> {
        if self.retry_at.is_some_and(|at| now < at) || self.stopped == Some((in_charge_31, changes)) {
            return None;
        }
        if !in_charge_31 {
            return (self.sent != Sent::Gone).then_some(Want::Gone);
        }
        let current = self.sent_at == changes && matches!(self.sent, Sent::List(_));
        (!current).then_some(Want::List)
    }

    /// Program Manager took the list `bytes` made at `changes` (or it already had those bytes).
    fn took_list(&mut self, bytes: Vec<u8>, changes: u64) {
        (self.sent, self.sent_at, self.retry_at, self.failures, self.stopped) = (Sent::List(bytes), changes, None, 0, None);
    }

    /// Program Manager took that the group goes.
    fn took_gone(&mut self) {
        (self.sent, self.sent_at, self.retry_at, self.failures, self.stopped) = (Sent::Gone, u64::MAX, None, 0, None);
    }

    /// A send in the situation (`in_charge_31`, `changes`) was not taken: what Program Manager has
    /// stays as it was; the next try waits longer each time, and after `RETRY_MOST` in a row only a
    /// change brings one. True when the tries stop now (the caller logs it once).
    fn failed(&mut self, now: Instant, in_charge_31: bool, changes: u64) -> bool {
        self.failures = self.failures.saturating_add(1);
        self.retry_at = Some(now + RETRY_AFTER * 2u32.pow(self.failures.min(RETRY_MOST) - 1));
        let stops = self.failures >= RETRY_MOST;
        let first_stop = stops && self.stopped.is_none();
        self.stopped = stops.then_some((in_charge_31, changes));
        first_stop
    }
}

static SENT: Mutex<Delivery> = Mutex::new(Delivery::new());

/// The log's words when the tries stop.
const STOPPED: &str = "Notification Area group: Program Manager did not take what was sent 5 times in a row; it is sent again only when the icons or the style change";

fn pid_of(w: HWND) -> u32 {
    let mut pid = 0;
    // SAFETY: a plain query of any window.
    unsafe { GetWindowThreadProcessId(w, &mut pid) };
    pid
}

/// Program Manager asked (`hub`): kept when it is this copy's Program Manager's, and sent what holds
/// now at the next look (`tick`).
pub fn asked(hub: HWND) {
    let Some(pm) = crate::win31::progman_window() else {
        log("Notification Area group: asked by a window that is not this copy's Program Manager; nothing sent");
        return;
    };
    let pid = pid_of(hub);
    if pid == 0 || pid != pid_of(pm) {
        log("Notification Area group: asked by a window that is not this copy's Program Manager; nothing sent");
        return;
    }
    HUB.store(hub as usize, Ordering::SeqCst);
    if let Ok(mut s) = SENT.lock() {
        *s = Delivery::new();
    }
}

/// The class of Program Manager's hidden window for the group (programs/progman/src/notify.rs).
const HUB_CLASS: &str = "Bevel95ProgmanNotify";

/// A Program Manager of this copy already running when the 3.1 style comes up (a bar started again
/// while it stayed open) never asks again: its hidden window is found here and taken as if it had
/// asked (an outside review of 2026-12-12, finding 37: the new bar never sent it the list).
pub fn adopt_running() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowExW, HWND_MESSAGE};
    if HUB.load(Ordering::SeqCst) != 0 {
        return;
    }
    let Some(pm) = crate::win31::progman_window() else { return };
    let class = crate::util::wide(HUB_CLASS);
    let mut after: HWND = std::ptr::null_mut();
    loop {
        // SAFETY: a terminated class name; the previous window is only a cursor among message-only windows.
        after = unsafe { FindWindowExW(HWND_MESSAGE, after, class.as_ptr(), std::ptr::null()) };
        if after.is_null() {
            return;
        }
        if pid_of(after) == pid_of(pm) {
            log("Notification Area group: this copy's Program Manager was running already; the list goes to it");
            asked(after);
            return;
        }
    }
}

fn send(hub: HWND, kind: usize, data: &[u8], bar: HWND) -> bool {
    let cds = COPYDATASTRUCT { dwData: kind, cbData: data.len() as u32, lpData: data.as_ptr() as *mut _ };
    let mut answer = 0usize;
    // SAFETY: `cds` and `data` live through the call; Windows copies the data; at most 2 s.
    unsafe { SendMessageTimeoutW(hub, WM_COPYDATA, bar as usize, &cds as *const COPYDATASTRUCT as isize, SMTO_ABORTIFHUNG, 2000, &mut answer) != 0 }
}

/// The bar's look (every half second): `in_charge_31` is whether the 3.1 style is the bar's and the
/// bar is in charge. Sends the list when it changed, or that the group goes.
pub fn tick(bar: HWND, in_charge_31: bool) {
    let hub = HUB.load(Ordering::SeqCst) as HWND;
    if hub.is_null() {
        return;
    }
    // SAFETY: a plain query of any handle.
    if unsafe { IsWindow(hub) } == 0 || crate::win31::progman_window().is_none_or(|pm| pid_of(pm) != pid_of(hub)) {
        HUB.store(0, Ordering::SeqCst);
        return;
    }
    let now = Instant::now();
    let changes = tray::changes();
    let Some(want) = SENT.lock().ok().and_then(|d| d.wants(in_charge_31, changes, now)) else { return };
    // The lock is not held while Program Manager is waited for; what it took is noted after, only
    // on its answer.
    match want {
        Want::Gone => {
            let took = send(hub, GONE_DATA, &[], bar);
            if let Ok(mut d) = SENT.lock() {
                if took {
                    d.took_gone();
                } else if d.failed(now, in_charge_31, changes) {
                    log(STOPPED);
                }
            }
            if took {
                log("Notification Area group: Program Manager is told it goes (no 3.1 notification area now)");
            }
        }
        Want::List => {
            let bytes = notify::encode(&notify::listed(&sources()));
            let had = SENT.lock().is_ok_and(|d| d.sent == Sent::List(bytes.clone()));
            let took = had || send(hub, LIST_DATA, &bytes, bar);
            if let Ok(mut d) = SENT.lock() {
                if took {
                    d.took_list(bytes, changes);
                } else if d.failed(now, in_charge_31, changes) {
                    log(STOPPED);
                }
            }
        }
    }
}

/// Program Manager acted on an item: passed on to the icon, at the pointer's place, while the 3.1
/// style is the bar's and the bar is in charge; an icon gone (or another one now) gets nothing.
pub fn act(in_charge_31: bool, wparam: usize, lparam: isize) {
    if !in_charge_31 {
        return;
    }
    let Some(act) = Act::from_code((lparam & 0xFF) as u32) else { return };
    let key = (wparam as isize, ((lparam as u64) >> 8) as u32);
    let now: Vec<(u64, u32)> = sources().iter().map(|s| (s.hwnd, s.uid)).collect();
    if !notify::still_there(&now, key.0 as u64, key.1) {
        log("Notification Area group: an item's icon is gone; nothing done");
        return;
    }
    let mut at = POINT::default();
    // SAFETY: a valid out-pointer.
    unsafe { GetCursorPos(&mut at) };
    match act {
        Act::Click => {
            tray::mouse_down(key, Button::Left, at);
            tray::mouse_up(key, Button::Left, at);
        }
        // As a double-click beside the clock reaches the program: a click, then the double-click
        // (`tray::mouse_down` tells the second press from the first by the time and the place).
        Act::DoubleClick => {
            for _ in 0..2 {
                tray::mouse_down(key, Button::Left, at);
                tray::mouse_up(key, Button::Left, at);
            }
        }
        Act::RightClick => {
            tray::mouse_down(key, Button::Right, at);
            tray::mouse_up(key, Button::Right, at);
        }
    }
    log(&format!("Notification Area group: {act:?} passed on to its icon"));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An outside review of 2026-12-12, finding 37, in the order of the events: list A taken
    /// (changes 1); an icon comes (changes 2) and A+B times out; with no further change the list is
    /// still owed and sent again after the wait (before, the count had moved on and nothing
    /// followed); the 3.1 notification area goes and that send fails: it is owed too, not taken
    /// for done.
    #[test]
    fn a_list_or_removal_not_taken_is_sent_again() {
        let t0 = Instant::now();
        let mut d = Delivery::new();
        assert_eq!(d.wants(true, 1, t0), Some(Want::List), "nothing taken yet");
        d.took_list(b"A".to_vec(), 1);
        assert_eq!(d.wants(true, 1, t0), None, "A is current");
        assert_eq!(d.wants(true, 2, t0), Some(Want::List), "an icon came");
        d.failed(t0, true, 2);
        assert_eq!(d.wants(true, 2, t0 + Duration::from_secs(1)), None, "waits before trying again");
        assert_eq!(d.wants(true, 2, t0 + RETRY_AFTER), Some(Want::List), "still owed: sent again");
        d.took_list(b"AB".to_vec(), 2);
        assert_eq!(d.wants(true, 2, t0 + RETRY_AFTER), None);
        // The group goes; the send fails: owed again later, never taken for done.
        let t1 = t0 + RETRY_AFTER;
        assert_eq!(d.wants(false, 2, t1), Some(Want::Gone));
        d.failed(t1, false, 2);
        assert_eq!(d.wants(false, 2, t1 + RETRY_AFTER), Some(Want::Gone), "the removal is owed");
        d.took_gone();
        assert_eq!(d.wants(false, 2, t1 + RETRY_AFTER), None);
        assert_eq!(d.wants(true, 2, t1 + RETRY_AFTER), Some(Want::List), "back in charge: the list again");
    }

    /// A review of round 2 of the repairs after an outside review of 2026-12-12: a Program Manager
    /// that never takes the list is tried after growing gaps (5, 10, 20, 40, 80 s), then no more
    /// until the icons change, and then at most every 80 s; one that takes it starts afresh.
    #[test]
    fn a_slow_program_manager_is_tried_less_and_less_then_only_on_a_change() {
        let s = Duration::from_secs;
        let t0 = Instant::now();
        let mut d = Delivery::new();
        let mut now = t0;
        let mut gaps = Vec::new();
        for i in 1..=RETRY_MOST {
            assert_eq!(d.wants(true, 1, now), Some(Want::List), "try {i}");
            let stops = d.failed(now, true, 1);
            assert_eq!(stops, i == RETRY_MOST, "the stop is said once, at the last");
            let next = d.retry_at.unwrap();
            assert_eq!(d.wants(true, 1, next - s(1)), None, "waits");
            gaps.push((next - now).as_secs());
            now = next;
        }
        assert_eq!(gaps, [5, 10, 20, 40, 80]);
        // Stopped: nothing at any time while nothing changes.
        assert_eq!(d.wants(true, 1, now + s(3600)), None);
        // An icon changes: tried again (not before the last gap ran out).
        assert_eq!(d.wants(true, 2, now - s(1)), None);
        assert_eq!(d.wants(true, 2, now), Some(Want::List));
        assert!(!d.failed(now, true, 2), "said once only");
        assert_eq!((d.retry_at.unwrap() - now).as_secs(), 80, "the gap stays at its most");
        assert_eq!(d.wants(true, 2, now + s(3600)), None, "stopped again in the new situation");
        // Taken: back to the first gap on the next failure.
        d.took_list(b"A".to_vec(), 3);
        assert_eq!(d.wants(true, 4, now), Some(Want::List));
        d.failed(now, true, 4);
        assert_eq!((d.retry_at.unwrap() - now).as_secs(), 5);
    }
}
