//! The animations' frame clock: while one runs, its window gets a `WM_TIMER` at the screen's own
//! frames (`DwmFlush`), at most one each `MIN_GAP` (a 60 Hz screen: every frame; faster ones:
//! every few), as Windows 7's DWM drew its animations at the screen's pace. A 15 ms `SetTimer`
//! runs at Windows' 64 Hz timer instead (15.5 ms on average, 30 ms at worst, measured 2026-12-10
//! by `examples/frame_cost.rs`), out of step with the screen: a frame shown twice every quarter
//! second, and a 16 ms one at 32 Hz. Every animation works from the time elapsed, not the steps.
//!
//! The windows' `WM_TIMER` handlers stay as they were: `start` and `stop` stand for `SetTimer`
//! and `KillTimer`. A step is posted again only once the last was taken from the queue (`took`,
//! from the message loop) or `RESEND` after, so a busy thread never finds a pile of them.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::Graphics::Dwm::DwmFlush;
use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_TIMER};

const MIN_GAP: Duration = Duration::from_millis(12);
const RESEND: Duration = Duration::from_millis(50);

/// A running animation: its window, its timer id, and when its last step was posted (None: taken).
struct Run {
    hwnd: usize,
    id: usize,
    posted: Option<Instant>,
}

static RUNS: Mutex<Vec<Run>> = Mutex::new(Vec::new());
static CLOCK: Mutex<Option<std::thread::Thread>> = Mutex::new(None);

fn runs() -> std::sync::MutexGuard<'static, Vec<Run>> {
    RUNS.lock().unwrap_or_else(|e| e.into_inner())
}

/// Window `hwnd` gets `WM_TIMER` `id` at each frame from now on, until `stop`.
pub fn start(hwnd: HWND, id: usize) {
    {
        let mut runs = runs();
        if runs.iter().any(|r| r.hwnd == hwnd as usize && r.id == id) {
            return;
        }
        runs.push(Run { hwnd: hwnd as usize, id, posted: None });
    }
    let mut clock = CLOCK.lock().unwrap_or_else(|e| e.into_inner());
    match clock.as_ref() {
        Some(t) => t.unpark(),
        None => match bevel_winkit::worker::spawn("frame clock", tick) {
            Ok(handle) => *clock = Some(handle.thread().clone()),
            Err(e) => crate::log::log(&format!("the frame clock could not start ({e})")),
        },
    }
}

/// Window `hwnd`'s `WM_TIMER` `id` stops.
pub fn stop(hwnd: HWND, id: usize) {
    runs().retain(|r| r.hwnd != hwnd as usize || r.id != id);
}

/// Starts (`on`) or stops window `hwnd`'s `WM_TIMER` `id`: on the frame clock under Aero, else on
/// Windows' plain 15 ms timer (Windows 7 Basic stays off the frame clock, as main has it).
pub fn run(hwnd: HWND, id: usize, aero: bool, on: bool) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{KillTimer, SetTimer};
    match (aero, on) {
        (true, true) => start(hwnd, id),
        (true, false) => stop(hwnd, id),
        // SAFETY: the caller's own window and timer.
        (false, true) => {
            unsafe { SetTimer(hwnd, id, 15, None) };
        }
        (false, false) => {
            // SAFETY: as above.
            unsafe { KillTimer(hwnd, id) };
        }
    }
}

/// The message loop took `WM_TIMER` `id` for `hwnd`: the next frame may post it again.
pub fn took(hwnd: HWND, id: usize) {
    if let Some(r) = runs().iter_mut().find(|r| r.hwnd == hwnd as usize && r.id == id) {
        r.posted = None;
    }
}

/// How long something took, logged every 600 times (mean and worst): what a frame's parts cost on
/// the person's PC.
pub struct Times {
    what: &'static str,
    n: u32,
    sum: Duration,
    worst: Duration,
}

impl Times {
    pub const fn new(what: &'static str) -> Times {
        Times { what, n: 0, sum: Duration::ZERO, worst: Duration::ZERO }
    }

    pub fn add(&mut self, took: Duration) {
        self.n += 1;
        self.sum += took;
        self.worst = self.worst.max(took);
        if self.n == 600 {
            let ms = |d: Duration| d.as_secs_f64() * 1000.0;
            crate::log::log(&format!("{}: {:.2} ms on average over 600, worst {:.2} ms", self.what, ms(self.sum) / 600.0, ms(self.worst)));
            *self = Times::new(self.what);
        }
    }
}

fn tick() {
    let mut last = Instant::now();
    loop {
        if runs().is_empty() {
            std::thread::park();
            continue;
        }
        let waited = Instant::now();
        // SAFETY: a plain wait for DWM's next frame.
        if unsafe { DwmFlush() } < 0 || waited.elapsed() < Duration::from_millis(1) {
            // No composition to wait for (it returned at once): Windows' own pace instead.
            std::thread::sleep(Duration::from_millis(4));
        }
        if last.elapsed() < MIN_GAP {
            continue;
        }
        last = Instant::now();
        // A window destroyed with its animation running loses it (as its timers went with it).
        runs().retain_mut(|r| {
            if r.posted.is_some_and(|at| at.elapsed() < RESEND) {
                return true;
            }
            r.posted = Some(last);
            // SAFETY: a message posted to a window of ours; refused for a window gone.
            unsafe { PostMessageW(r.hwnd as HWND, WM_TIMER, r.id, 0) != 0 }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, GetMessageW, MSG, WS_POPUP};

    /// A window started gets its steps at the screen's pace, no closer than `MIN_GAP`, and none
    /// once stopped.
    #[test]
    fn steps_come_at_the_screens_pace() {
        let stat = crate::util::wide("Static");
        // SAFETY: a window of ours, never shown; this thread's own messages.
        unsafe {
            let hwnd = CreateWindowExW(0, stat.as_ptr(), null(), WS_POPUP, 0, 0, 1, 1, null_mut(), null_mut(), GetModuleHandleW(null()), null());
            start(hwnd, 42);
            let (began, mut msg) = (Instant::now(), MSG::default());
            let mut steps = 0;
            while steps < 20 && GetMessageW(&mut msg, hwnd, 0, 0) > 0 {
                if msg.message == WM_TIMER && msg.wParam == 42 {
                    took(hwnd, 42);
                    steps += 1;
                }
            }
            let gap = began.elapsed() / 20;
            stop(hwnd, 42);
            assert!(runs().iter().all(|r| r.hwnd != hwnd as usize));
            DestroyWindow(hwnd);
            assert!(gap >= MIN_GAP - Duration::from_millis(1) && gap < Duration::from_millis(40), "{gap:?}");
        }
    }
}
