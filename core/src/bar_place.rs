//! The bar's strip of the screen and the screen's work area (2026-12-08).
//!
//! The bar reserves its strip at the bottom of the main screen as an "appbar" (SHAppBarMessage:
//! ABM_NEW, then ABM_QUERYPOS and ABM_SETPOS with the strip `strip` gives), so that maximized
//! windows stop at its top edge. Windows answers through Explorer, which keeps the screen's work
//! area. Two reports showed maximized windows ending above the bar: a few pixels after changes of
//! look (the reservation still of another style's height) and about a whole bar on another PC.
//! Whatever lost or ignored the reservation, nothing looked back: the bar placed its window and
//! trusted that Explorer had done the same.
//!
//! This is the look back, as a rule without Windows: given the screen, its work area, the bar's
//! window, Windows' own taskbar window and the fullscreen state, `decide` says whether all is
//! well, whether the bar reserves its strip again, whether Windows' taskbar is asked to hide
//! itself again first (it still reserves its own strip), or whether the bar has tried enough.
//! `Watch` paces it (soon after every change of the bar's place, else every few seconds; not
//! before Explorer has settled after the start or after auto-hide was switched on) and bounds it
//! (a few tries until the two agree or the situation is new, one request to hide Windows' taskbar
//! again, a limit for the whole run); `Watch::step` gives the log line, numbers only.
//!
//! Repairs after the review of 2026-12-08: a moment when nothing can be corrected (Explorer not
//! there, or not answering) uses no try; a new situation (Explorer's restart, a display change, a
//! change of look or size, switching back from Windows' taskbar: `Watch::fresh`) gives the tries
//! in a row back; the first look waits `SETTLE_TICKS`; Windows' auto-hide is switched on again by
//! the net at most once a run; a correction that left the numbers exactly as they were is not
//! repeated; after the run's limit one line and then silence; the sliver scales with the DPI and
//! the auto-hide state, when known, comes before the rectangle.

use crate::start_failure::Edges;

/// Ticks of 100 ms between two looks while nothing changes: 3 s.
pub const CHECK_TICKS: u32 = 30;
/// Ticks after a change of the bar's place (a look, a size, a screen, Explorer's restart) before
/// the look: Explorer has had half a second to work the work area out.
pub const SOON_TICKS: u32 = 5;
/// Ticks after the bar's start, and after Windows' auto-hide was switched on, before any look: 2 s.
/// Explorer works the work area out and moves its own window after ABM_SETSTATE returns, not inside
/// it; a look 0.1 s later could see its strip still reserved and ask it to hide again for nothing.
/// Nothing was measured live: 2 s is a chosen margin (the review of 2026-12-08, finding 2).
pub const SETTLE_TICKS: u32 = 20;
/// Corrections in a row while the two disagree; then the bar leaves it and says so once.
pub const TRIES: u32 = 3;
/// Corrections in one run of the bar, whatever happened between them: never a loop.
pub const MOST: u32 = 20;

/// The most of an auto-hidden Windows taskbar that stays on the screen at `dpi`, in pixels: one
/// that shows more of itself at the bottom still reserves its strip. Windows leaves a thin edge of
/// its auto-hidden taskbar on the screen to catch the pointer: 2 px were measured at 150% on the
/// development PC (2026-12-08); the review of that day notes that some Windows versions scale the
/// edge with the display's DPI (about 2 px per 100%, so 5 to 6 px at 200% and 300%). The rule
/// allows 4 px per 100% of scale, rounded up, never fewer than 4: twice the edge at every scale,
/// and far below any taskbar that reserves its strip (about 48 px per 100%). Used only when the
/// auto-hide state itself could not be asked (`windows_reserves`).
pub fn sliver(dpi: u32) -> i32 {
    let dpi = dpi.max(96);
    (4 * dpi).div_ceil(96) as i32
}

/// The strip of `height` pixels along the bottom of `monitor`: what the bar asks Windows for, and
/// (as Windows approves it) where its window goes.
pub fn strip(monitor: Edges, height: i32) -> Edges {
    Edges { left: monitor.left, top: monitor.bottom - height, right: monitor.right, bottom: monitor.bottom }
}

/// How the bar's window stands under a style and its options (2026-12-10, Windows 3.1): shown and
/// reserving its strip; shown and reserving nothing (Bevel95's own Auto hide); or not shown and
/// reserving nothing (3.1 has no taskbar: the whole screen is the work area).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stand {
    Reserves,
    Slides,
    Hidden,
}

/// The bar's stand under `style` with its own Auto hide `auto_hide` (`bar::reposition`).
pub fn stand(style: crate::theme::BarStyle, auto_hide: bool) -> Stand {
    if style.is_bar_less() {
        Stand::Hidden
    } else if auto_hide {
        Stand::Slides
    } else {
        Stand::Reserves
    }
}

/// What is known at one look (all in the screen's own pixels).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Facts {
    /// The bar is meant to reserve its strip now: it is Bevel95's (not switched to Windows'
    /// taskbar), shown, not hiding itself (Bevel95's own Auto hide reserves nothing), and the
    /// session is not ending.
    pub reserving: bool,
    /// The bar stepped behind a fullscreen window.
    pub fullscreen: bool,
    /// The main screen and its work area (GetMonitorInfo).
    pub monitor: Edges,
    pub work: Edges,
    /// The bar's window (GetWindowRect).
    pub bar: Edges,
    /// Windows' own taskbar window (Explorer's Shell_TrayWnd), when it was found: hidden or not,
    /// it stays where it is, and an auto-hidden one sits below the screen's edge but a sliver.
    pub windows_taskbar: Option<Edges>,
    /// Explorer's own taskbar window is there (not while Explorer restarts or before it is up at
    /// logon): without it nothing can be compared or corrected.
    pub explorer: bool,
    /// The main screen's DPI (the sliver's size).
    pub dpi: u32,
    /// Whether Explorer's taskbar window answered just now (asked only before a correction:
    /// `Watch::would_correct`); None when not asked.
    pub answers: Option<bool>,
    /// Windows' taskbar's auto-hide setting as Explorer itself gave it (ABM_GETSTATE), when it
    /// could be asked safely (`needs_state`); None: the rectangle decides.
    pub windows_autohide: Option<bool>,
    /// The Windows 3.1 style with Bevel95 in charge: the bar reserves nothing (`reserving` is
    /// false) and the work area must be the whole screen; a work area left short by Windows' own
    /// taskbar still reserving its strip gets the run's one Rehide (the review of the 3.1 commits,
    /// finding 11).
    pub whole_screen: bool,
}

/// What a look found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seen {
    /// Nothing to compare: the bar reserves nothing now, a fullscreen window is in front, or the
    /// bar's window is not the bottom strip of the screen (another program's appbar below it, or
    /// a move in progress).
    NotNow,
    /// The work area ends exactly at the bar's top edge.
    Agree,
    /// The work area ends this many pixels above the bar's top: a strip of desktop between
    /// maximized windows and the bar.
    Gap(i32),
    /// The work area ends this many pixels below the bar's top: maximized windows run under it.
    Overlap(i32),
}

/// Compares the work area's bottom with the bar's top.
pub fn seen(f: &Facts) -> Seen {
    if f.whole_screen && !f.reserving && !f.fullscreen {
        // 3.1: the work area's bottom against the screen's.
        return if f.work.bottom < f.monitor.bottom { Seen::Gap(f.monitor.bottom - f.work.bottom) } else { Seen::Agree };
    }
    if !f.reserving || f.fullscreen {
        return Seen::NotNow;
    }
    let m = f.monitor;
    let b = f.bar;
    let bottom_strip = b.left == m.left && b.right == m.right && b.bottom == m.bottom && b.top > m.top && b.top < m.bottom;
    if !bottom_strip {
        return Seen::NotNow;
    }
    match f.work.bottom.cmp(&b.top) {
        std::cmp::Ordering::Equal => Seen::Agree,
        std::cmp::Ordering::Less => Seen::Gap(b.top - f.work.bottom),
        std::cmp::Ordering::Greater => Seen::Overlap(f.work.bottom - b.top),
    }
}

/// Windows' own taskbar window lies along the bottom edge of `monitor`, as wide as the screen (in
/// its lower half: not a taskbar at the top or the side, nor one on another screen).
pub fn along_bottom(monitor: Edges, t: Edges) -> bool {
    t.left <= monitor.left && t.right >= monitor.right && t.bottom >= monitor.bottom && t.top > monitor.top + monitor.height() / 2
}

/// Windows' own taskbar still reserves its strip of the screen's bottom: its window lies along the
/// bottom edge and auto-hide is not in force. The setting itself, when Explorer gave it
/// (`Facts::windows_autohide`), decides; otherwise the rectangle does: more than a sliver
/// (`sliver`) of it on the screen means auto-hide is not in force.
pub fn windows_reserves(f: &Facts) -> bool {
    let Some(t) = f.windows_taskbar else {
        return false;
    };
    if !along_bottom(f.monitor, t) {
        return false;
    }
    match f.windows_autohide {
        Some(autohide) => !autohide,
        None => t.top < f.monitor.bottom - sliver(f.dpi),
    }
}

/// Whether the auto-hide setting is worth asking of Explorer at this look: only for a gap with
/// Windows' taskbar window along the bottom, where it decides between Rehide and Reassert.
pub fn needs_state(f: &Facts) -> bool {
    matches!(seen(f), Seen::Gap(_)) && f.explorer && f.windows_taskbar.is_some_and(|t| along_bottom(f.monitor, t))
}

/// What the bar does after a look.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Nothing to compare now.
    Nothing,
    /// The two agree.
    Agree,
    /// Reserve the bar's strip again: given back and asked for afresh, so that Windows works the
    /// work area out anew.
    Reassert,
    /// Windows' own taskbar still reserves its strip: it is asked to hide itself again (the
    /// record's rules decide whether auto-hide may be switched on; nothing else is written), then
    /// the bar's strip is reserved again. At most once a run (`Watch`).
    Rehide,
    /// They disagree, but nothing can be corrected now: Explorer's taskbar is not there, or did not
    /// answer. No try is used; the next look comes at the normal pace.
    Wait,
    /// Windows' own taskbar reserves its strip again after the run's one Rehide: the person may
    /// have switched its auto-hide off. Left as it is (said once a run), never fought.
    Leave,
    /// Enough tries: left as it is (said once).
    GiveUp,
}

/// The rule: `tries` corrections in a row so far, `total` in this run.
pub fn decide(f: &Facts, tries: u32, total: u32) -> Action {
    match seen(f) {
        Seen::NotNow => Action::Nothing,
        Seen::Agree => Action::Agree,
        _ if !f.explorer => Action::Wait,
        _ if tries >= TRIES || total >= MOST => Action::GiveUp,
        _ if f.answers == Some(false) => Action::Wait,
        Seen::Gap(_) if windows_reserves(f) => Action::Rehide,
        // Under 3.1 the bar has no strip to reserve again: only Windows' own taskbar is corrected.
        _ if f.whole_screen => Action::Nothing,
        Seen::Gap(_) | Seen::Overlap(_) => Action::Reassert,
    }
}

#[cfg(test)]
mod whole_screen_tests {
    use super::*;
    use crate::start_failure::Edges;

    fn f(work_bottom: i32, taskbar_top: i32) -> Facts {
        Facts {
            whole_screen: true,
            monitor: Edges { left: 0, top: 0, right: 1920, bottom: 1080 },
            work: Edges { left: 0, top: 0, right: 1920, bottom: work_bottom },
            windows_taskbar: Some(Edges { left: 0, top: taskbar_top, right: 1920, bottom: 1080 }),
            explorer: true,
            dpi: 96,
            ..Facts::default()
        }
    }

    /// Under 3.1 a work area left short by Windows' own taskbar gets the run's one Rehide; a whole
    /// screen agrees; a short work area nobody of Windows' reserves is left; the bar itself
    /// reserves nothing, so without `whole_screen` nothing is compared (finding 11).
    #[test]
    fn under_3_1_a_short_work_area_is_corrected_once() {
        assert_eq!(decide(&f(1032, 1032), 0, 0), Action::Rehide);
        assert_eq!(decide(&f(1080, 1078), 0, 0), Action::Agree);
        assert_eq!(decide(&f(1032, 1078), 0, 0), Action::Nothing, "Windows' taskbar auto-hidden: someone else's strip");
        assert_eq!(decide(&Facts { whole_screen: false, ..f(1032, 1032) }, 0, 0), Action::Nothing);
        assert_eq!(decide(&Facts { fullscreen: true, ..f(1032, 1032) }, 0, 0), Action::Nothing);
        let mut w = Watch::default();
        assert_eq!(w.step(&f(1032, 1032)).action, Action::Rehide);
        assert_ne!(w.step(&f(1032, 1032)).action, Action::Rehide, "one Rehide a run");
    }
}

/// Why `Watch` stops for an episode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stop {
    /// `TRIES` corrections in a row.
    Tries,
    /// `MOST` corrections in this run.
    Limit,
    /// The last Reassert left every number as it was.
    Unchanged,
}

/// The pace and the bounds of the looks, kept by the bar between ticks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Watch {
    /// Ticks until the next look.
    wait: u32,
    /// Ticks during which no look comes (Explorer settling: `settle`).
    hold: u32,
    /// Corrections in a row (since the two last agreed or the situation was new).
    tries: u32,
    /// Corrections in this run.
    total: u32,
    /// The "left as it is" line was written for this episode.
    said: bool,
    /// The "does not answer" line was written for this episode.
    busy_said: bool,
    /// The last Reassert left the numbers as they were: nothing more this episode.
    stuck: bool,
    /// The numbers (work area bottom, bar top and bottom, screen bottom) at this episode's last
    /// Reassert.
    last: Option<[i32; 4]>,
    /// The run's one Rehide was made.
    rehidden: bool,
    /// The run's "left to the person" line was written.
    left_said: bool,
    /// The run's "limit reached" line was written.
    limit_said: bool,
}

impl Default for Watch {
    /// A bar just started: no look before Explorer has settled.
    fn default() -> Watch {
        Watch {
            wait: SETTLE_TICKS,
            hold: SETTLE_TICKS,
            tries: 0,
            total: 0,
            said: false,
            busy_said: false,
            stuck: false,
            last: None,
            rehidden: false,
            left_said: false,
            limit_said: false,
        }
    }
}

/// One look's outcome: what to do, and the log line (numbers only), if any.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub action: Action,
    pub line: Option<String>,
}

fn numbers_of(f: &Facts) -> [i32; 4] {
    [f.work.bottom, f.bar.top, f.bar.bottom, f.monitor.bottom]
}

impl Watch {
    /// The bar's place changed (or should be looked at): look again soon, but not before Explorer
    /// has settled (`settle`).
    pub fn soon(&mut self) {
        self.wait = self.wait.min(SOON_TICKS).max(self.hold);
    }

    /// Windows' auto-hide was just switched on: no look for `SETTLE_TICKS`.
    pub fn settle(&mut self) {
        self.hold = SETTLE_TICKS;
        self.wait = self.wait.max(SETTLE_TICKS);
    }

    /// A new situation (Explorer's restart, a display change, a change of look, style or size,
    /// switching back from Windows' taskbar): the tries in a row are given back and the episode's
    /// lines may be written again. The run's limit and its one Rehide stay spent.
    pub fn fresh(&mut self) {
        self.tries = 0;
        self.said = false;
        self.busy_said = false;
        self.stuck = false;
        self.last = None;
    }

    /// Called every tick; true when a look is due now (and the next one is set `CHECK_TICKS` away).
    pub fn due(&mut self) -> bool {
        self.hold = self.hold.saturating_sub(1);
        if self.wait > 0 {
            self.wait -= 1;
            return false;
        }
        self.wait = CHECK_TICKS;
        true
    }

    /// Corrections made in this run.
    pub fn total(&self) -> u32 {
        self.total
    }

    /// What this look leads to, with the run's and the episode's bounds, and why it stops if it does.
    fn action_for(&self, f: &Facts) -> (Action, Option<Stop>) {
        match decide(f, self.tries, self.total) {
            Action::Rehide | Action::Reassert if self.stuck => (Action::GiveUp, Some(Stop::Unchanged)),
            Action::Rehide if self.rehidden => (Action::Leave, None),
            Action::Reassert if self.last == Some(numbers_of(f)) => (Action::GiveUp, Some(Stop::Unchanged)),
            Action::GiveUp if self.total >= MOST => (Action::GiveUp, Some(Stop::Limit)),
            Action::GiveUp => (Action::GiveUp, Some(Stop::Tries)),
            other => (other, None),
        }
    }

    /// Whether this look would make a correction: only then is Explorer asked whether it answers
    /// (`Facts::answers`) and, where it decides, for its auto-hide setting (`needs_state`).
    pub fn would_correct(&self, f: &Facts) -> bool {
        matches!(self.action_for(f).0, Action::Reassert | Action::Rehide)
    }

    /// One look: decides, counts and words it. After a correction the next look comes soon.
    pub fn step(&mut self, f: &Facts) -> Step {
        let (action, stop) = self.action_for(f);
        let numbers = format!(
            "work area bottom {}, bar {}..{}, screen bottom {}",
            f.work.bottom, f.bar.top, f.bar.bottom, f.monitor.bottom
        );
        let how_far = match seen(f) {
            Seen::Gap(n) => format!("the work area ends {n} px above the bar"),
            Seen::Overlap(n) => format!("the work area ends {n} px below the bar's top"),
            _ => String::new(),
        };
        let line = match action {
            Action::Nothing => None,
            Action::Agree => {
                let line = (self.tries > 0)
                    .then(|| format!("bar place: the work area meets the bar again after {} correction(s) ({numbers})", self.tries));
                self.fresh();
                line
            }
            Action::Reassert | Action::Rehide => {
                self.tries += 1;
                self.total += 1;
                self.soon();
                let what = if action == Action::Rehide {
                    self.rehidden = true;
                    self.last = None;
                    let top = f.windows_taskbar.map_or(0, |t| t.top);
                    format!(
                        "Windows' own taskbar still reserves its strip (its top {top}): asking it to hide itself again (once a run), \
                         then reserving the bar's strip again"
                    )
                } else {
                    self.last = Some(numbers_of(f));
                    "reserving the bar's strip again".to_string()
                };
                Some(format!("bar place: {how_far} ({numbers}); {what} (try {}, {} this run)", self.tries, self.total))
            }
            Action::Wait => {
                // Explorer not there: nothing to say (it restarts, or the session is starting).
                if f.explorer && !self.busy_said {
                    self.busy_said = true;
                    Some(format!(
                        "bar place: {how_far} ({numbers}); Windows' taskbar did not answer just now: no correction, looked at again later"
                    ))
                } else {
                    None
                }
            }
            Action::Leave => (!std::mem::replace(&mut self.left_said, true)).then(|| {
                format!(
                    "bar place: {how_far} ({numbers}); Windows' own taskbar reserves its strip again after it was asked once to hide \
                     itself; left as it is (its auto-hide setting is not switched on again in this run)"
                )
            }),
            Action::GiveUp => match stop {
                Some(Stop::Limit) => (!std::mem::replace(&mut self.limit_said, true))
                    .then(|| format!("bar place: {how_far} ({numbers}) after {MOST} corrections this run already; left as it is for the rest of this run")),
                Some(Stop::Unchanged) => {
                    let first = !self.stuck;
                    self.stuck = true;
                    (first && !std::mem::replace(&mut self.said, true))
                        .then(|| format!("bar place: {how_far} ({numbers}) unchanged by the last correction; left as it is"))
                }
                _ => (!std::mem::replace(&mut self.said, true))
                    .then(|| format!("bar place: {how_far} ({numbers}) after {} tries in a row; left as it is", self.tries)),
            },
        };
        Step { action, line }
    }
}

/// A maximized window left above an older work area's bottom: its visible frame (DWM's, without
/// the invisible borders) fits the work area on three sides but ends above its bottom. Windows fits
/// maximized windows again when its own taskbar moves, not when Bevel95's reservation replaces it:
/// on a 2560x1440 screen (2026-12-09) a maximized Windows Terminal kept ending at row 1392,
/// Windows' taskbar's top while Bevel95 restarted, 8 rows above the bar. Returns the rows its
/// window grows by, or `None` when it fits or is not such a window. A window is only ever grown,
/// never shrunk, and nothing is touched while something is `fullscreen`.
pub fn stale_maximized(frame: Edges, work: Edges, fullscreen: bool) -> Option<i32> {
    let three_sides = (frame.left, frame.top, frame.right) == (work.left, work.top, work.right);
    (!fullscreen && three_sides && frame.bottom < work.bottom).then_some(work.bottom - frame.bottom)
}

/// How many of the rows of a bar `height` rows tall, its top at `top`, are on the main screen whose
/// bottom is `screen_bottom`: None when the whole bar is on it (no clip), else that many (0 at
/// least). The bar's window is clipped to them, its drawing and its input alike (an outside review
/// of 2026-12-12, finding 36: an auto-hidden bar moved down to leave its strip reached onto a
/// screen directly below the main one, 28 of an XP bar's 30 rows on it).
pub fn on_screen_rows(top: i32, height: i32, screen_bottom: i32) -> Option<i32> {
    let visible = (screen_bottom - top).clamp(0, height.max(0));
    (visible < height).then_some(visible)
}

/// The bar window's clip as a region: `(width, rows)` from its top-left corner, or None for the whole
/// window. Kept and compared whole, so a change of width alone (another screen width, a size) sets a
/// new region (a review of round 2 of the repairs after an outside review of 2026-12-12: the clip was
/// remembered by its rows only, and a wider bar kept the narrower region).
pub fn clip_region(top: i32, height: i32, width: i32, screen_bottom: i32) -> Option<(i32, i32)> {
    on_screen_rows(top, height, screen_bottom).map(|rows| (width, rows))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An outside review of 2026-12-12, finding 36: a 30-row XP bar on a 1080-row main screen
    /// with a screen below it. Hidden to its 2-row strip, only those 2 rows stay (the 28 below are
    /// clipped, drawing and input); every step of the slide clips to what is on the main screen;
    /// shown whole, no clip.
    #[test]
    fn an_auto_hidden_bar_keeps_off_a_screen_below() {
        let (height, bottom) = (30, 1080);
        assert_eq!(on_screen_rows(bottom - 2, height, bottom), Some(2), "the strip");
        assert_eq!(on_screen_rows(bottom - 15, height, bottom), Some(15), "half way");
        assert_eq!(on_screen_rows(bottom - height, height, bottom), None, "shown: no clip");
        assert_eq!(on_screen_rows(bottom - height - 4, height, bottom), None, "higher (a taller work area): whole");
        assert_eq!(on_screen_rows(bottom + 5, height, bottom), Some(0), "wholly below: nothing left");
        // The region is its width and rows: the same rows at another width are another region.
        assert_eq!(clip_region(bottom - 2, height, 1920, bottom), Some((1920, 2)));
        assert_ne!(clip_region(bottom - 2, height, 1920, bottom), clip_region(bottom - 2, height, 2560, bottom));
        assert_eq!(clip_region(bottom - height, height, 1920, bottom), None, "shown: no clip, whatever the width");
    }

    /// That Windows Terminal: its frame 0,0 to 2560,1392 under a work area to 1400 grows by 8;
    /// one that fits, one on another screen or only half the screen wide is left alone.
    #[test]
    fn maximized_windows_left_at_an_older_work_area_are_found() {
        let e = |left, top, right, bottom| Edges { left, top, right, bottom };
        let work = e(0, 0, 2560, 1400);
        assert_eq!(stale_maximized(e(0, 0, 2560, 1392), work, false), Some(8));
        assert_eq!(stale_maximized(e(0, 0, 2560, 1400), work, false), None);
        assert_eq!(stale_maximized(e(2560, 0, 4480, 1392), work, false), None);
        assert_eq!(stale_maximized(e(0, 0, 1280, 1392), work, false), None);
    }

    /// A maximized window that reaches below the work area is never shrunk to it.
    #[test]
    fn maximized_windows_are_never_shrunk() {
        let e = |left, top, right, bottom| Edges { left, top, right, bottom };
        assert_eq!(stale_maximized(e(0, 0, 2560, 1440), e(0, 0, 2560, 1400), false), None);
    }

    /// While something is fullscreen no maximized window is touched, even one left short.
    #[test]
    fn maximized_windows_are_left_alone_while_something_is_fullscreen() {
        let e = |left, top, right, bottom| Edges { left, top, right, bottom };
        assert_eq!(stale_maximized(e(0, 0, 2560, 1392), e(0, 0, 2560, 1400), true), None);
    }
    use crate::scale::Scale;
    use crate::theme::{self, BarStyle, Depth, Era};

    const SCREEN: Edges = Edges { left: 0, top: 0, right: 2560, bottom: 1440 };

    fn work(bottom: i32) -> Edges {
        Edges { bottom, ..SCREEN }
    }

    /// The bar `height` px high at the screen's bottom, the work area ending at `work_bottom`;
    /// Explorer there, 150%.
    fn facts(height: i32, work_bottom: i32) -> Facts {
        Facts {
            reserving: true,
            fullscreen: false,
            monitor: SCREEN,
            work: work(work_bottom),
            bar: strip(SCREEN, height),
            windows_taskbar: None,
            explorer: true,
            dpi: 144,
            answers: None,
            windows_autohide: None,
            whole_screen: false,
        }
    }

    /// Windows' taskbar auto-hidden as measured on this PC (2 px on the screen, 72 high at 150%).
    const HIDDEN_TASKBAR: Edges = Edges { left: 0, top: 1438, right: 2560, bottom: 1510 };
    /// Windows' taskbar NOT auto-hidden (its window hidden, its strip still reserved).
    const RESERVING_TASKBAR: Edges = Edges { left: 0, top: 1368, right: 2560, bottom: 1440 };

    fn reserves(monitor: Edges, taskbar: Option<Edges>, dpi: u32) -> bool {
        windows_reserves(&Facts { monitor, windows_taskbar: taskbar, dpi, ..Facts::default() })
    }

    /// Windows 3.1 (2026-12-10): no bar is shown and no strip reserved, whatever Auto hide says; every
    /// other style reserves unless it hides itself. And a bar that reserves nothing is never
    /// "corrected" into reserving: a whole-screen work area with the bar hidden, and a stale strip
    /// left by a classic bar before the switch, both leave the look alone (the strip itself is given
    /// back by `reposition`'s ABM_REMOVE).
    #[test]
    fn windows_3_1_reserves_nothing() {
        for auto_hide in [false, true] {
            assert_eq!(stand(BarStyle::Win31, auto_hide), Stand::Hidden);
        }
        for style in [BarStyle::Classic, BarStyle::Xp, BarStyle::Seven, BarStyle::Vista] {
            assert_eq!(stand(style, false), Stand::Reserves, "{style:?}");
            assert_eq!(stand(style, true), Stand::Slides, "{style:?}");
        }
        for work_bottom in [1440, 1384] {
            let f = Facts { reserving: false, ..facts(56, work_bottom) };
            assert_eq!(decide(&f, 0, 0), Action::Nothing, "{work_bottom}");
        }
    }

    #[test]
    fn the_strip_is_the_bottom_of_the_screen() {
        assert_eq!(strip(SCREEN, 56), Edges { left: 0, top: 1384, right: 2560, bottom: 1440 });
        let second = Edges { left: -1920, top: 200, right: 0, bottom: 1280 };
        assert_eq!(strip(second, 42), Edges { left: -1920, top: 1238, right: 0, bottom: 1280 });
    }

    /// Every style's height at every size the bar can have (the quarter sizes rounded as the
    /// window is sized: `Scale::len`, the one computation for both): the bar agreeing with a work
    /// area that ends at its top is never corrected; a work area of another style's or size's
    /// height is, both ways.
    #[test]
    fn each_style_and_size_agrees_only_with_its_own_height() {
        let mut heights = Vec::new();
        for (era, style) in [(Era::Win95, BarStyle::Classic), (Era::Win98, BarStyle::Classic), (Era::Win2000, BarStyle::Classic), (Era::Win2000, BarStyle::Xp), (Era::Win2000, BarStyle::Seven)] {
            let rows = theme::bar_theme(era, Depth::TrueColor, style).bar.height;
            for quarters in 4..=16 {
                heights.push(Scale::from_quarters(quarters).len(rows));
            }
        }
        // Windows 7's own heights at 125%, 150% and 200% (drawn at the screen's pixels).
        for quarters in [5, 6, 8] {
            heights.push(crate::seven::Dpi::from_quarters(quarters).unwrap().height());
        }
        // The heights the brief names: 28 rows at 1.25 and 1.5, XP's 30 at 1.5, 7's 1.5.
        for h in [35, 42, 45, 56] {
            assert!(heights.contains(&h), "{h}");
        }
        for &h in &heights {
            let f = facts(h, SCREEN.bottom - h);
            assert_eq!(seen(&f), Seen::Agree, "{h}");
            assert_eq!(decide(&f, 0, 0), Action::Agree);
            for &other in heights.iter().filter(|&&o| o != h) {
                let f = facts(h, SCREEN.bottom - other);
                let expected = if other > h { Seen::Gap(other - h) } else { Seen::Overlap(h - other) };
                assert_eq!(seen(&f), expected, "{h} against {other}");
                assert_eq!(decide(&f, 0, 0), Action::Reassert, "{h} against {other}");
            }
        }
    }

    /// The person's report: classic 28 rows at size 2 (56 px) with XP's 60 still reserved.
    #[test]
    fn a_reservation_left_from_another_style_is_a_gap() {
        let f = facts(56, 1380);
        assert_eq!(seen(&f), Seen::Gap(4));
        assert_eq!(decide(&f, 0, 0), Action::Reassert);
        // And the other way: XP's 60 with the classic 56 reserved: windows run under the bar.
        let f = facts(60, 1384);
        assert_eq!(seen(&f), Seen::Overlap(4));
        assert_eq!(decide(&f, 0, 0), Action::Reassert);
    }

    #[test]
    fn nothing_is_compared_when_the_bar_reserves_nothing() {
        let gap = facts(56, 1300);
        // Switched to Windows' taskbar, Bevel95's own Auto hide, the session ending: not reserving.
        assert_eq!(decide(&Facts { reserving: false, ..gap }, 0, 0), Action::Nothing);
        // A fullscreen window in front.
        assert_eq!(decide(&Facts { fullscreen: true, ..gap }, 0, 0), Action::Nothing);
        // The bar's window not the bottom strip: sliding (Auto hide), above another appbar, or on
        // a screen it does not span.
        let up = Edges { top: 1300, bottom: 1356, ..gap.bar };
        assert_eq!(decide(&Facts { bar: up, ..gap }, 0, 0), Action::Nothing);
        let narrow = Edges { right: 1280, ..gap.bar };
        assert_eq!(decide(&Facts { bar: narrow, ..gap }, 0, 0), Action::Nothing);
        let below = Edges { top: 1440, bottom: 1496, ..gap.bar };
        assert_eq!(decide(&Facts { bar: below, ..gap }, 0, 0), Action::Nothing);
    }

    #[test]
    fn windows_own_strip_is_told_by_its_window() {
        assert!(!reserves(SCREEN, None, 144));
        assert!(!reserves(SCREEN, Some(HIDDEN_TASKBAR), 144));
        assert!(reserves(SCREEN, Some(RESERVING_TASKBAR), 144));
        // A taskbar at the top or on the side, or on another screen, does not reserve this bottom.
        assert!(!reserves(SCREEN, Some(Edges { left: 0, top: 0, right: 2560, bottom: 72 }), 144));
        assert!(!reserves(SCREEN, Some(Edges { left: 0, top: 0, right: 72, bottom: 1440 }), 144));
        assert!(!reserves(SCREEN, Some(Edges { left: 2560, top: 1368, right: 4480, bottom: 1440 }), 144));
        // Narrower than the screen: not Windows' strip along this bottom.
        assert!(!reserves(SCREEN, Some(Edges { left: 100, ..RESERVING_TASKBAR }), 144));
        // Exactly the sliver: auto-hidden; one more pixel: reserving.
        for dpi in [96, 120, 144, 192, 288] {
            let s = sliver(dpi);
            assert!(!reserves(SCREEN, Some(Edges { top: 1440 - s, ..HIDDEN_TASKBAR }), dpi), "{dpi}");
            assert!(reserves(SCREEN, Some(Edges { top: 1440 - s - 1, ..HIDDEN_TASKBAR }), dpi), "{dpi}");
        }
    }

    /// The sliver's rule: 4 px per 100% rounded up, never fewer than 4.
    #[test]
    fn the_sliver_scales_with_the_dpi() {
        assert_eq!(sliver(96), 4);
        assert_eq!(sliver(120), 5);
        assert_eq!(sliver(144), 6);
        assert_eq!(sliver(192), 8);
        assert_eq!(sliver(288), 12);
        assert_eq!(sliver(0), 4, "an unknown DPI counts as 100%");
        // The measured case: 2 px showing at 150%.
        assert!(!reserves(SCREEN, Some(HIDDEN_TASKBAR), 144));
        // A 5 to 6 px edge at 200% and 300% is an auto-hidden taskbar: Reassert, not Rehide.
        for (dpi, edge, height) in [(192, 5, 96), (192, 6, 96), (288, 5, 144), (288, 6, 144)] {
            let t = Edges { left: 0, top: 1440 - edge, right: 2560, bottom: 1440 - edge + height };
            assert!(!reserves(SCREEN, Some(t), dpi), "{dpi} {edge}");
            let f = Facts { windows_taskbar: Some(t), dpi, ..facts(60, 1440 - 60 - height) };
            assert_eq!(decide(&f, 0, 0), Action::Reassert, "{dpi} {edge}");
            // A taskbar of that height that shows itself whole still reserves its strip.
            let whole = Edges { top: 1440 - height, bottom: 1440, ..t };
            assert!(reserves(SCREEN, Some(whole), dpi), "{dpi}");
        }
        // At 100% a 5 px edge is more than the sliver, as before.
        assert!(reserves(SCREEN, Some(Edges { top: 1435, ..HIDDEN_TASKBAR }), 96));
    }

    /// A screen whose top is not 0 (a second screen above or below the first): the lower half is
    /// measured from its own top.
    #[test]
    fn a_screen_whose_top_is_not_zero() {
        let screen = Edges { left: -1920, top: -1080, right: 0, bottom: 0 };
        let reserving = Edges { left: -1920, top: -48, right: 0, bottom: 0 };
        assert!(reserves(screen, Some(reserving), 96));
        let hidden = Edges { left: -1920, top: -2, right: 0, bottom: 46 };
        assert!(!reserves(screen, Some(hidden), 96));
        // At this screen's top: not its bottom strip.
        let top = Edges { left: -1920, top: -1080, right: 0, bottom: -1032 };
        assert!(!reserves(screen, Some(top), 96));
        let lower = Edges { left: 0, top: 200, right: 2560, bottom: 1640 };
        assert!(reserves(lower, Some(Edges { left: 0, top: 1568, right: 2560, bottom: 1640 }), 144));
        assert!(!reserves(lower, Some(Edges { left: 0, top: 200, right: 2560, bottom: 272 }), 144));
        // The rule on such a screen: a gap of Windows' strip is Rehide.
        let f = Facts {
            monitor: lower,
            work: Edges { bottom: 1568, ..lower },
            bar: strip(lower, 60),
            windows_taskbar: Some(Edges { left: 0, top: 1568, right: 2560, bottom: 1640 }),
            ..facts(60, 0)
        };
        assert_eq!(seen(&f), Seen::Gap(12));
        assert_eq!(decide(&f, 0, 0), Action::Rehide);
    }

    /// The auto-hide setting, when Explorer gave it, comes before the rectangle.
    #[test]
    fn the_setting_comes_before_the_rectangle() {
        let base = facts(60, 1368);
        // A whole taskbar's rectangle, but auto-hide on: not reserving (the window lags).
        let f = Facts { windows_taskbar: Some(RESERVING_TASKBAR), windows_autohide: Some(true), ..base };
        assert!(!windows_reserves(&f));
        assert_eq!(decide(&f, 0, 0), Action::Reassert);
        // A sliver's rectangle, but auto-hide off: reserving.
        let f = Facts { windows_taskbar: Some(HIDDEN_TASKBAR), windows_autohide: Some(false), ..base };
        assert!(windows_reserves(&f));
        assert_eq!(decide(&f, 0, 0), Action::Rehide);
        // Never for a taskbar that is not along the bottom, whatever the setting.
        let top = Edges { left: 0, top: 0, right: 2560, bottom: 72 };
        assert!(!windows_reserves(&Facts { windows_taskbar: Some(top), windows_autohide: Some(false), ..base }));
        // Asked only for a gap with Windows' window along the bottom.
        assert!(needs_state(&Facts { windows_taskbar: Some(HIDDEN_TASKBAR), ..base }));
        assert!(!needs_state(&Facts { windows_taskbar: Some(top), ..base }));
        assert!(!needs_state(&base), "no window found");
        assert!(!needs_state(&Facts { windows_taskbar: Some(HIDDEN_TASKBAR), ..facts(60, 1384) }), "an overlap");
        assert!(!needs_state(&Facts { windows_taskbar: Some(HIDDEN_TASKBAR), ..facts(60, 1380) }), "agreeing");
    }

    /// Case 2's shape: a gap of a whole Windows taskbar while Windows' taskbar is not auto-hidden:
    /// it is asked to hide itself first; an auto-hidden one is not.
    #[test]
    fn a_gap_with_windows_strip_still_reserved_asks_it_to_hide_again() {
        let f = Facts { windows_taskbar: Some(RESERVING_TASKBAR), ..facts(60, 1368) };
        assert_eq!(decide(&f, 0, 0), Action::Rehide);
        let f = Facts { windows_taskbar: Some(HIDDEN_TASKBAR), ..facts(60, 1368) };
        assert_eq!(decide(&f, 0, 0), Action::Reassert);
        // An overlap is never Windows' strip: the bar's own reservation is too small.
        let f = Facts { windows_taskbar: Some(RESERVING_TASKBAR), ..facts(60, 1384) };
        assert_eq!(decide(&f, 0, 0), Action::Reassert);
    }

    #[test]
    fn tries_are_bounded() {
        let f = facts(56, 1380);
        assert_eq!(decide(&f, TRIES - 1, 0), Action::Reassert);
        assert_eq!(decide(&f, TRIES, 0), Action::GiveUp);
        assert_eq!(decide(&f, 0, MOST), Action::GiveUp);
        // Agreement is agreement whatever was tried.
        assert_eq!(decide(&facts(56, 1384), TRIES, MOST), Action::Agree);
    }

    /// Explorer not there (restarting, logon) or not answering: nothing is corrected and no try is
    /// used; the one line for a taskbar that does not answer, none for one that is not there.
    #[test]
    fn a_moment_without_explorer_uses_no_try() {
        let gone = Facts { explorer: false, ..facts(56, 1380) };
        assert_eq!(decide(&gone, 0, 0), Action::Wait);
        assert_eq!(decide(&gone, TRIES, MOST), Action::Wait);
        let mut w = Watch::default();
        assert!(!w.would_correct(&gone));
        for _ in 0..10 {
            assert_eq!(w.step(&gone), Step { action: Action::Wait, line: None });
        }
        assert_eq!((w.tries, w.total), (0, 0));
        // Not answering: Wait, one line for the episode, no try.
        let busy = Facts { answers: Some(false), ..facts(56, 1380) };
        assert!(w.would_correct(&facts(56, 1380)), "asked only before a correction");
        let s = w.step(&busy);
        assert_eq!(s.action, Action::Wait);
        assert_eq!(
            s.line.as_deref(),
            Some(
                "bar place: the work area ends 4 px above the bar (work area bottom 1380, bar 1384..1440, screen bottom 1440); \
                 Windows' taskbar did not answer just now: no correction, looked at again later"
            )
        );
        for _ in 0..10 {
            assert_eq!(w.step(&busy), Step { action: Action::Wait, line: None });
        }
        assert_eq!((w.tries, w.total), (0, 0));
        // A Wait does not bring the next look sooner: the normal pace.
        let mut w = Watch { wait: 0, hold: 0, ..Watch::default() };
        assert!(w.due());
        w.step(&busy);
        let mut n = 0;
        while !w.due() {
            n += 1;
        }
        assert_eq!(n, CHECK_TICKS);
        // Once it answers, the correction comes with all its tries.
        let answering = Facts { answers: Some(true), ..facts(56, 1380) };
        assert_eq!(w.step(&answering).action, Action::Reassert);
    }

    /// A new situation after giving up: the tries in a row come back (the run's total stays);
    /// plain looks and the net's own corrections do not bring them back.
    #[test]
    fn a_new_situation_after_giving_up_gets_its_tries_again() {
        let mut w = Watch::default();
        for n in 0..TRIES as i32 {
            assert_eq!(w.step(&facts(56, 1380 - n)).action, Action::Reassert);
        }
        let s = w.step(&facts(56, 1370));
        assert_eq!(s.action, Action::GiveUp);
        assert!(s.line.unwrap().ends_with("after 3 tries in a row; left as it is"));
        // A plain look, or `soon` (every reposition, ABN_POSCHANGED included), changes nothing.
        w.soon();
        assert_eq!(w.step(&facts(56, 1370)), Step { action: Action::GiveUp, line: None });
        // Explorer restarted (or a display change, a new look, a new size, switching back).
        w.fresh();
        let s = w.step(&facts(56, 1370));
        assert_eq!(s.action, Action::Reassert);
        assert!(s.line.unwrap().ends_with("(try 1, 4 this run)"));
        assert_eq!(w.total(), TRIES + 1);
        // The run's limit is not given back.
        let mut w = Watch { total: MOST, ..Watch::default() };
        w.fresh();
        assert_eq!(w.step(&facts(56, 1380)).action, Action::GiveUp);
    }

    /// Another program's bar (or anything else) holding the strip below: a Reassert that leaves
    /// every number as it was is not repeated; one line; a new episode may try again.
    #[test]
    fn a_correction_that_changes_nothing_is_not_repeated() {
        let mut w = Watch::default();
        let other = facts(56, 1340);
        assert_eq!(w.step(&other).action, Action::Reassert);
        assert!(!w.would_correct(&other));
        let s = w.step(&other);
        assert_eq!(s.action, Action::GiveUp);
        assert_eq!(
            s.line.as_deref(),
            Some(
                "bar place: the work area ends 44 px above the bar (work area bottom 1340, bar 1384..1440, screen bottom 1440) \
                 unchanged by the last correction; left as it is"
            )
        );
        for _ in 0..20 {
            assert_eq!(w.step(&other), Step { action: Action::GiveUp, line: None });
        }
        assert_eq!(w.total(), 1);
        // Other numbers in the same episode: still left (nothing more this episode).
        assert_eq!(w.step(&facts(56, 1330)), Step { action: Action::GiveUp, line: None });
        // They agree again: a later disagreement is tried afresh.
        assert_eq!(w.step(&facts(56, 1384)).action, Action::Agree);
        assert_eq!(w.step(&other).action, Action::Reassert);
        // Numbers that changed after a Reassert are tried again (up to TRIES).
        let mut w = Watch::default();
        assert_eq!(w.step(&facts(56, 1340)).action, Action::Reassert);
        assert_eq!(w.step(&facts(56, 1341)).action, Action::Reassert);
    }

    /// The run's one Rehide: Windows' auto-hide is switched on again once; if it is off again
    /// afterwards, one line and never again in this run, whatever happens between.
    #[test]
    fn rehide_once_then_left_alone() {
        let mut w = Watch::default();
        let reserving = Facts { windows_taskbar: Some(RESERVING_TASKBAR), ..facts(60, 1368) };
        let s = w.step(&reserving);
        assert_eq!(s.action, Action::Rehide);
        assert!(s.line.unwrap().contains("asking it to hide itself again (once a run)"));
        assert!(!w.would_correct(&reserving));
        let s = w.step(&reserving);
        assert_eq!(s.action, Action::Leave);
        assert_eq!(
            s.line.as_deref(),
            Some(
                "bar place: the work area ends 12 px above the bar (work area bottom 1368, bar 1380..1440, screen bottom 1440); \
                 Windows' own taskbar reserves its strip again after it was asked once to hide itself; left as it is (its auto-hide \
                 setting is not switched on again in this run)"
            )
        );
        for _ in 0..20 {
            assert_eq!(w.step(&reserving), Step { action: Action::Leave, line: None });
        }
        // A new episode or a new situation: still left, silently.
        w.step(&facts(60, 1380));
        w.fresh();
        assert_eq!(w.step(&reserving), Step { action: Action::Leave, line: None });
        assert_eq!(w.total(), 1);
        // A gap that is not Windows' strip is still corrected.
        assert_eq!(w.step(&facts(60, 1376)).action, Action::Reassert);
    }

    /// The first look waits for Explorer to settle, at the start and after auto-hide was switched
    /// on; `soon` (the start's own reposition) does not bring it nearer.
    #[test]
    fn the_first_look_waits_for_explorer_to_settle() {
        let mut w = Watch::default();
        w.soon();
        for _ in 0..SETTLE_TICKS {
            assert!(!w.due(), "not at once");
        }
        assert!(w.due());
        // Afterwards, `soon` is half a second again.
        w.soon();
        let mut n = 0;
        while !w.due() {
            n += 1;
        }
        assert_eq!(n, SOON_TICKS);
        // Auto-hide switched on (a Rehide, Explorer's restart, the tick's hide): 2 s again, and a
        // correction's own `soon` right after does not shorten it.
        w.settle();
        w.step(&facts(56, 1380));
        w.soon();
        let mut n = 0;
        while !w.due() {
            n += 1;
        }
        assert_eq!(n, SETTLE_TICKS);
        // The hold runs out: `soon` is soon again.
        w.soon();
        let mut n = 0;
        while !w.due() {
            n += 1;
        }
        assert_eq!(n, SOON_TICKS);
    }

    #[test]
    fn the_watch_looks_soon_after_a_change_and_then_every_few_seconds() {
        let mut w = Watch { wait: 0, hold: 0, ..Watch::default() };
        assert!(w.due());
        for _ in 0..CHECK_TICKS {
            assert!(!w.due());
        }
        assert!(w.due());
        w.soon();
        for _ in 0..SOON_TICKS {
            assert!(!w.due());
        }
        assert!(w.due());
        // `soon` never puts a nearer look further away.
        let mut w = Watch { wait: 0, hold: 0, ..Watch::default() };
        w.soon();
        w.due();
        w.due();
        w.soon();
        let mut n = 0;
        while !w.due() {
            n += 1;
        }
        assert!(n <= SOON_TICKS);
    }

    /// A correction that works: one line for it, one when the two meet again, then quiet.
    #[test]
    fn a_correction_that_works_is_said_twice_and_then_nothing() {
        let mut w = Watch::default();
        let s = w.step(&facts(56, 1380));
        assert_eq!(s.action, Action::Reassert);
        assert_eq!(
            s.line.as_deref(),
            Some(
                "bar place: the work area ends 4 px above the bar (work area bottom 1380, bar 1384..1440, screen bottom 1440); \
                 reserving the bar's strip again (try 1, 1 this run)"
            )
        );
        let s = w.step(&facts(56, 1384));
        assert_eq!(s.action, Action::Agree);
        assert_eq!(
            s.line.as_deref(),
            Some("bar place: the work area meets the bar again after 1 correction(s) (work area bottom 1384, bar 1384..1440, screen bottom 1440)")
        );
        let s = w.step(&facts(56, 1384));
        assert_eq!(s, Step { action: Action::Agree, line: None });
        assert_eq!(w.total(), 1);
    }

    /// A disagreement that stays (each correction moving it a little): TRIES corrections, one line
    /// saying it is left, then silence; once they agree again a new disagreement gets its tries, up
    /// to MOST in the run, then one line for the rest of the run, not one per episode.
    #[test]
    fn a_disagreement_that_stays_is_never_a_loop() {
        let mut w = Watch::default();
        for n in 1..=TRIES {
            let s = w.step(&facts(60, 1368 - n as i32));
            assert_eq!(s.action, Action::Reassert);
            let line = s.line.unwrap();
            assert!(line.contains(&format!("(try {n}, {n} this run)")), "{line}");
        }
        let s = w.step(&facts(60, 1360));
        assert_eq!(s.action, Action::GiveUp);
        assert_eq!(
            s.line.as_deref(),
            Some(
                "bar place: the work area ends 20 px above the bar (work area bottom 1360, bar 1380..1440, screen bottom 1440) after 3 \
                 tries in a row; left as it is"
            )
        );
        for _ in 0..50 {
            assert_eq!(w.step(&facts(60, 1360)), Step { action: Action::GiveUp, line: None });
        }
        // A disagreement that comes and goes: bounded for the whole run, and after the limit one
        // line, not one per episode.
        let mut w = Watch::default();
        let mut corrections = 0;
        let mut limit_lines = Vec::new();
        for _ in 0..200 {
            let s = w.step(&facts(56, 1380));
            if matches!(s.action, Action::Reassert | Action::Rehide) {
                corrections += 1;
            }
            if s.action == Action::GiveUp {
                limit_lines.extend(s.line);
            }
            w.step(&facts(56, 1384));
        }
        assert_eq!(corrections, MOST);
        assert_eq!(limit_lines.len(), 1, "{limit_lines:?}");
        assert!(limit_lines[0].contains("after 20 corrections this run already; left as it is for the rest of this run"));
        // Nor after a new situation.
        w.fresh();
        assert_eq!(w.step(&facts(56, 1380)), Step { action: Action::GiveUp, line: None });
    }

    #[test]
    fn the_lines_hold_numbers_only() {
        let mut w = Watch::default();
        let s = w.step(&facts(60, 1384));
        let line = s.line.unwrap();
        assert!(line.starts_with("bar place: the work area ends 4 px below the bar's top (work area bottom 1384, bar 1380..1440"), "{line}");
    }
}
