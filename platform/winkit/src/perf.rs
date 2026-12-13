//! Opt-in UI timings. Set BEVEL95_TIMINGS=1 before starting a program. Post the registered
//! message Bevel95.Timings.Summary to its UI thread for a cumulative summary (a request
//! within 1 s of the last answered one on that thread is ignored). The outer message loop
//! also writes one on normal return. Only metric names and numbers are recorded.
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::fmt::Write;
use std::marker::PhantomData;
use std::rc::Rc;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use bevel_core::perf::LabelCount;
use windows_sys::Win32::System::SystemInformation::GetTickCount;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    MSG, WM_KEYFIRST, WM_KEYLAST, WM_MOUSEFIRST, WM_MOUSELAST, WM_MOUSEMOVE, WM_PAINT,
};

static REQUEST: crate::util::Private = crate::util::Private::new("Bevel95.Timings.Summary");

#[inline]
pub fn enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var_os("BEVEL95_TIMINGS").is_some_and(|s| s == "1"))
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Metric {
    Queue,
    Handler,
    InputQueue,
    InputHandler,
    Layout,
    Paint,
    Present,
    KitPaint,
    KitOver16ms,
    BarLayout,
    BarPaint,
    BarPresent,
    Refresh,
    StartOpen,
    Labels,
    MoveLabels,
    PaintLabels,
}

// Exact through 255, then 128 buckets per doubling. Percentiles report the bucket's
// upper bound (less than 0.8% high), capped at the exact maximum. Memory is bounded
// regardless of session length. No sorting, formatting or file access while sampling.
#[derive(Default)]
struct Samples {
    buckets: Vec<u64>,
    n: u64,
    worst: u64,
}

impl Samples {
    fn add(&mut self, value: u64) {
        let shift = 56u32.saturating_sub(value.leading_zeros());
        let index = (value >> shift) as usize + 128 * shift as usize;
        if self.buckets.len() <= index {
            self.buckets.resize(index + 1, 0);
        }
        self.buckets[index] += 1;
        self.n += 1;
        self.worst = self.worst.max(value);
    }

    fn percentile(&self, percent: u64) -> u64 {
        let rank = (self.n * percent).div_ceil(100);
        let mut total = 0;
        for (index, count) in self.buckets.iter().enumerate() {
            total += count;
            if total >= rank {
                let shift = (index / 128).saturating_sub(1);
                let lower = ((index - 128 * shift) as u64) << shift;
                return (lower | ((1 << shift) - 1)).min(self.worst);
            }
        }
        0
    }
}

#[derive(Default)]
struct Stats(BTreeMap<Metric, Samples>);

impl Stats {
    fn duration(&mut self, metric: Metric, elapsed: Duration) {
        let us = elapsed.as_micros() as u64;
        self.0.entry(metric).or_default().add(us);
        if metric == Metric::KitPaint {
            let slow = self.0.entry(Metric::KitOver16ms).or_default();
            if elapsed > Duration::from_millis(16) {
                slow.add(us);
            }
        }
    }

    fn labels(&mut self, message: u32, n: u64) {
        self.0.entry(Metric::Labels).or_default().add(n);
        match message {
            WM_MOUSEMOVE => self.0.entry(Metric::MoveLabels).or_default().add(n),
            WM_PAINT => self.0.entry(Metric::PaintLabels).or_default().add(n),
            _ => {}
        }
    }

    fn summary(&self) -> String {
        let mut line = String::from("timings (us, labels in counts)");
        for (metric, s) in &self.0 {
            let _ = write!(
                line,
                " {metric:?}(n={} p50={} p95={} max={})",
                s.n,
                s.percentile(50),
                s.percentile(95),
                s.worst
            );
        }
        line
    }
}

thread_local! {
    static STATS: RefCell<Stats> = RefCell::default();
    static INPUT: Cell<Option<Instant>> = const { Cell::new(None) };
    static DEPTH: Cell<usize> = const { Cell::new(0) };
    static LAST_REQUEST: Cell<Option<Instant>> = const { Cell::new(None) };
}

/// A summary request answered at `now`? One within a second of the last answered one on this
/// thread is ignored, so no flood of requests can flood the log.
fn request_due(now: Instant) -> bool {
    let due = LAST_REQUEST.get().is_none_or(|last| now.saturating_duration_since(last) >= Duration::from_secs(1));
    if due {
        LAST_REQUEST.set(Some(now));
    }
    due
}

fn summarize() {
    let line = STATS.with_borrow(Stats::summary);
    crate::log::log(&line);
}

/// Keep initial layout and paint samples taken before the message loop starts.
pub struct Session(PhantomData<Rc<()>>);

impl Session {
    pub fn start() -> Self {
        if enabled() {
            REQUEST.id();
            DEPTH.set(DEPTH.get() + 1);
        }
        Self(PhantomData)
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        if enabled() {
            DEPTH.set(DEPTH.get() - 1);
            if DEPTH.get() == 0 && !std::thread::panicking() {
                summarize();
                STATS.replace(Stats::default());
            }
        }
    }
}

pub fn record(metric: Metric, elapsed: Duration) {
    if enabled() {
        STATS.with_borrow_mut(|stats| stats.duration(metric, elapsed));
    }
}

#[must_use]
pub struct Timer {
    metric: Metric,
    start: Option<Instant>,
}

#[inline]
pub fn timer(metric: Metric) -> Timer {
    Timer { metric, start: enabled().then(Instant::now) }
}

impl Drop for Timer {
    fn drop(&mut self) {
        if let Some(start) = self.start {
            record(self.metric, start.elapsed());
        }
    }
}

// MSG.time and GetTickCount are milliseconds on the same wrapping 32-bit clock.
// Treat a timestamp slightly ahead of the clock as zero delay, not 49 days.
fn queue_age(now: u32, posted: u32) -> Duration {
    let age = now.wrapping_sub(posted) as i32;
    Duration::from_millis(age.max(0) as u64)
}

/// Mouse/keyboard input includes the time it spent queued. A synchronous opening with
/// no input message in flight starts at entry to the open routine.
pub fn input_start() -> Option<Instant> {
    enabled().then(|| INPUT.get().unwrap_or_else(Instant::now))
}

pub struct Event {
    start: Instant,
    age: Duration,
    message: u32,
    previous: Option<Instant>,
    labels: Option<LabelCount>,
}

/// Immediately after GetMessage, before translation, filters or dispatch. Blocking while
/// idle is excluded. A synchronous call made during dispatch is part of its caller's time.
#[must_use]
pub fn event(msg: &MSG, folders: bool) -> Option<Event> {
    if !enabled() {
        return None;
    }
    if msg.message == REQUEST.id() {
        if request_due(Instant::now()) {
            summarize();
        }
        return None;
    }
    // SAFETY: returns the system tick count, no arguments or pointers.
    let age = queue_age(unsafe { GetTickCount() }, msg.time);
    Some(Event::begin(msg.message, folders, age, Instant::now()))
}

fn is_input(message: u32) -> bool {
    matches!(message, WM_KEYFIRST..=WM_KEYLAST | WM_MOUSEFIRST..=WM_MOUSELAST)
}

impl Event {
    fn begin(message: u32, folders: bool, age: Duration, start: Instant) -> Self {
        let previous = INPUT.replace(if is_input(message) { start.checked_sub(age) } else { None });
        Self { start, age, message, previous, labels: folders.then(LabelCount::begin) }
    }
}

impl Drop for Event {
    fn drop(&mut self) {
        let elapsed = self.start.elapsed();
        INPUT.set(self.previous);
        STATS.with_borrow_mut(|stats| {
            stats.duration(Metric::Queue, self.age);
            stats.duration(Metric::Handler, elapsed);
            if is_input(self.message) {
                stats.duration(Metric::InputQueue, self.age);
                stats.duration(Metric::InputHandler, elapsed);
            }
            if let Some(labels) = self.labels.take() {
                stats.labels(self.message, labels.finish());
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentiles_use_all_samples_including_zeros_and_keep_the_exact_worst() {
        let mut samples = Samples::default();
        for i in (0..100).rev() {
            samples.add(i);
        }
        assert_eq!((samples.n, samples.percentile(50), samples.percentile(95), samples.worst), (100, 49, 94, 99));
        for i in [0, 127, 128, 255, 256, 511, 512, 16_000, 1_000_000, u64::MAX] {
            let mut s = Samples::default();
            s.add(i);
            s.add(u64::MAX);
            assert!((i..=i.saturating_add(i / 128)).contains(&s.percentile(50)));
            assert_eq!(s.percentile(95), u64::MAX);
        }
    }

    #[test]
    fn a_summary_request_within_a_second_of_the_last_is_ignored() {
        let t0 = Instant::now();
        assert!(request_due(t0), "the first request");
        assert!(!request_due(t0), "the same moment");
        assert!(!request_due(t0 + Duration::from_millis(999)));
        assert!(request_due(t0 + Duration::from_secs(1)), "a second later");
        // Ignored requests do not push the next one back.
        assert!(!request_due(t0 + Duration::from_millis(1500)));
        assert!(request_due(t0 + Duration::from_secs(2)));
        // A clock read before the last answered one counts as no time passed.
        assert!(!request_due(t0));
    }

    #[test]
    fn queue_ticks_wrap_and_do_not_go_negative() {
        assert_eq!(queue_age(5, u32::MAX - 1), Duration::from_millis(7));
        assert_eq!(queue_age(40, 41), Duration::ZERO);
    }

    #[test]
    fn nested_dispatch_restores_click_time_and_includes_zero_label_events() {
        let posted = Instant::now();
        let delay = Duration::from_millis(31);
        let now = posted + delay;
        let outer = Event::begin(WM_MOUSEMOVE, true, delay, now);
        assert_eq!(INPUT.get(), Some(posted));
        {
            let _inner = Event::begin(WM_PAINT, true, Duration::ZERO, now);
            assert_eq!(INPUT.get(), None);
        }
        assert_eq!(INPUT.get(), Some(posted));
        drop(outer);
        assert_eq!(INPUT.get(), None);
        let stats = STATS.replace(Stats::default());
        assert_eq!(stats.0[&Metric::Handler].n, 2);
        assert_eq!(stats.0[&Metric::InputHandler].n, 1);
        assert_eq!(stats.0[&Metric::InputQueue].worst, 31_000);
        assert_eq!(stats.0[&Metric::Labels].n, 2);
        assert_eq!(stats.0[&Metric::MoveLabels].worst, 0);
    }

    #[test]
    fn slow_paints_are_strict_and_requests_are_cumulative() {
        let mut stats = Stats::default();
        stats.duration(Metric::KitPaint, Duration::from_millis(16));
        assert!(stats.summary().contains("KitOver16ms(n=0 "));
        stats.duration(Metric::KitPaint, Duration::from_micros(16_001));
        stats.labels(WM_MOUSEMOVE, 0);
        stats.labels(WM_PAINT, 15_000);
        let line = stats.summary();
        assert!(line.contains("KitPaint(n=2 "));
        assert!(line.contains("KitOver16ms(n=1 p50=16001 p95=16001 max=16001)"));
        assert!(line.contains("Labels(n=2 p50=0 p95=15000 max=15000)"));
        assert!(line.contains("MoveLabels(n=1 p50=0 p95=0 max=0)"));
        assert_eq!(line, stats.summary());
    }
}
