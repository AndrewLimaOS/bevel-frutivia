//! Maximized windows and the bar (GitHub issue 59, 2026-12-12: "If you maximise file explorer
//! window (95, 98, 2000, xp), this will hide the taskbar").
//!
//! Two rules without Windows, in screen pixels:
//!
//! - `place`: where a maximized program window of Bevel95's own goes (folder windows, Notepad,
//!   Paint, Help, every kit window with a sizing frame). Those windows draw their own title bar and
//!   have no WS_CAPTION, and Windows treats a window without a caption that covers a whole screen as
//!   a fullscreen program: it announces it (the shell's fullscreen message), and the bar steps
//!   behind it. So the window gets its screen's work area, and never the whole screen: where the
//!   work area is the whole screen (Bevel95's own Auto hide, Windows' taskbar set to hide itself, a
//!   screen without a taskbar, a reservation Windows did not take) one row is left free at the
//!   bottom, as browsers that draw their own frame do for an auto-hidden taskbar.
//! - `fullscreen`: the bar's rule for a window in front (`platform/win/src/fullscreen.rs`). A
//!   maximized window with a title bar never counts (Bevel95's rule since 2026-11-08), and since
//!   issue 59 neither does any maximized window that does not cover the whole screen, even when
//!   Windows announced it: a maximized window that fills only the work area is an ordinary window.
//!
//! Nothing here depends on the DPI or on Bevel95's size: every rectangle is in the screen's own
//! pixels, as Windows gives them to a per-monitor-aware program, and the bar's strip has been
//! rounded once already (`Scale::len`) when it was reserved.

use crate::start_failure::Edges;

/// Whether `r` covers the whole of `screen`.
pub fn covers(r: Edges, screen: Edges) -> bool {
    r.left <= screen.left && r.top <= screen.top && r.right >= screen.right && r.bottom >= screen.bottom
}

/// Where a maximized program window goes on the screen `monitor` whose work area is `work`: the
/// work area (cut to the screen; a reading with no size counts as the whole screen), less its
/// bottom row when that would be the whole screen.
pub fn place(monitor: Edges, work: Edges) -> Edges {
    let mut r = Edges {
        left: work.left.max(monitor.left),
        top: work.top.max(monitor.top),
        right: work.right.min(monitor.right),
        bottom: work.bottom.min(monitor.bottom),
    };
    if r.width() <= 0 || r.height() <= 0 {
        r = monitor;
    }
    if covers(r, monitor) && monitor.height() > 1 {
        r.bottom = monitor.bottom - 1;
    }
    r
}

/// The answer to WM_GETMINMAXINFO for `place` on `monitor`: ptMaxPosition (relative to the
/// screen's corner, as Windows reads it) and ptMaxSize. Windows reads both as if for the main
/// screen and moves them to the window's own screen; a size at least as large as the main screen
/// it also grows by the difference between the two screens (a second screen larger than the main
/// one). The kit therefore also puts a maximized window exactly at `place` when Windows moves it
/// (WM_WINDOWPOSCHANGING), which is the final word.
pub fn min_max(place: Edges, monitor: Edges) -> ((i32, i32), (i32, i32)) {
    ((place.left - monitor.left, place.top - monitor.top), (place.width(), place.height()))
}

/// What the bar reads of a window in front for its fullscreen rule.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Seen {
    /// Maximized (IsZoomed).
    pub zoomed: bool,
    /// It has Windows' own title bar (WS_CAPTION).
    pub caption: bool,
    /// Its outline (GetWindowRect).
    pub outline: Edges,
    /// What must cover the screen: the inside of a window with a frame, else its outline.
    pub inside: Edges,
    /// Windows announced it as fullscreen and has not said it left.
    pub reported: bool,
}

/// Whether the window `seen` counts as a fullscreen program on `screen` (the main screen): Windows
/// announced it or it covers the screen, unless it is maximized with a title bar, or maximized and
/// not covering the whole screen.
pub fn fullscreen(seen: Seen, screen: Edges) -> bool {
    if seen.zoomed && (seen.caption || !covers(seen.outline, screen)) {
        return false;
    }
    seen.reported || covers(seen.inside, screen)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bar_place::strip;
    use crate::scale::Scale;

    fn e(left: i32, top: i32, right: i32, bottom: i32) -> Edges {
        Edges { left, top, right, bottom }
    }

    /// The classic bar's height in 1x pixels (28 rows) at a size given in quarters.
    fn bar(quarters: i32) -> i32 {
        Scale::from_quarters(quarters).len(28)
    }

    /// The report's layout: the main screen 2560x1440 at 120 DPI with the bar at size 1.75 (49 rows)
    /// and at size 2 (56: the log's "0,1384 2560x56"), a second screen 1280x1024 at 96 DPI to its
    /// right and to its left (top-aligned and bottom-aligned). On the main screen a maximized window
    /// ends exactly at the bar's top; on the second screen, which has no bar, one row above its
    /// bottom. The DPI enters nowhere: the rectangles are the screens' own pixels.
    #[test]
    fn the_reports_two_screens() {
        let main = e(0, 0, 2560, 1440);
        for (quarters, top) in [(7, 1391), (8, 1384)] {
            let strip = strip(main, bar(quarters));
            assert_eq!(strip.top, top);
            let work = e(0, 0, 2560, strip.top);
            let p = place(main, work);
            assert_eq!(p, work, "size {quarters} quarters");
            assert!(p.bottom <= strip.top && !covers(p, main));
            assert_eq!(min_max(p, main), ((0, 0), (2560, top)));
        }
        for second in [e(2560, 0, 3840, 1024), e(-1280, 0, 0, 1024), e(2560, 416, 3840, 1440), e(-1280, 416, 0, 1440)] {
            let p = place(second, second);
            assert_eq!(p, Edges { bottom: second.bottom - 1, ..second });
            assert!(!covers(p, second));
            assert_eq!(min_max(p, second), ((0, 0), (1280, 1023)));
        }
    }

    /// Every size from 1 to 4 in quarter steps on a main screen at 100 to 300%: a maximized window
    /// never reaches into the bar's strip and never covers the screen.
    #[test]
    fn never_into_the_strip_at_any_size() {
        for (w, h) in [(1920, 1080), (2560, 1440), (3840, 2160), (1366, 768)] {
            let main = e(0, 0, w, h);
            for quarters in 4..=16 {
                let strip = strip(main, bar(quarters));
                let p = place(main, e(0, 0, w, strip.top));
                assert_eq!((p.top, p.bottom, p.left, p.right), (0, strip.top, 0, w));
            }
        }
    }

    /// Nothing reserved (Bevel95's own Auto hide, Windows' taskbar hiding itself, a reservation
    /// Windows did not take): the whole screen less one row. A work area elsewhere is cut to the
    /// screen; one with no size counts as the screen.
    #[test]
    fn never_the_whole_screen() {
        let main = e(0, 0, 2560, 1440);
        assert_eq!(place(main, main), e(0, 0, 2560, 1439));
        assert_eq!(place(main, e(-10, -10, 3000, 2000)), e(0, 0, 2560, 1439));
        assert_eq!(place(main, e(0, 0, 0, 0)), e(0, 0, 2560, 1439));
        // Windows' own taskbar on the left or at the top: its work area as it is.
        assert_eq!(place(main, e(62, 0, 2560, 1440)), e(62, 0, 2560, 1440));
        assert_eq!(place(main, e(0, 48, 2560, 1440)), e(0, 48, 2560, 1440));
        // A screen whose top is not 0.
        let low = e(0, -1024, 1280, 0);
        assert_eq!(min_max(place(low, low), low), ((0, 0), (1280, 1023)));
    }

    /// The bar's rule: a maximized window equal to the work area does not count, even announced by
    /// Windows; one equal to the screen without a title bar does (a game, a video), with one it
    /// does not; a window that is not maximized counts when announced or when it covers the screen.
    #[test]
    fn the_bars_fullscreen_rule() {
        let screen = e(0, 0, 2560, 1440);
        let work = e(0, 0, 2560, 1384);
        let kit = |outline: Edges, reported| Seen { zoomed: true, caption: false, outline, inside: outline, reported };
        // Bevel95's own maximized folder window, now and before the repair under Auto hide.
        assert!(!fullscreen(kit(work, false), screen));
        assert!(!fullscreen(kit(work, true), screen));
        assert!(!fullscreen(kit(place(screen, screen), true), screen));
        // A borderless maximized window covering the screen: a fullscreen program.
        assert!(fullscreen(kit(screen, false), screen));
        assert!(fullscreen(kit(screen, true), screen));
        // Maximized with Windows' title bar (a browser under Auto hide): never.
        let framed = Seen {
            zoomed: true,
            caption: true,
            outline: e(-8, -8, 2568, 1448),
            inside: e(0, 0, 2560, 1440),
            reported: true,
        };
        assert!(!fullscreen(framed, screen));
        // Not maximized: announced, or covering the screen.
        let window =
            |outline: Edges, reported| Seen { zoomed: false, caption: false, outline, inside: outline, reported };
        assert!(fullscreen(window(screen, false), screen));
        assert!(fullscreen(window(work, true), screen));
        assert!(!fullscreen(window(work, false), screen));
    }
}
