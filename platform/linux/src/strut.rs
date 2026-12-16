//! Where the bar stands and what strip it reserves: the monitor geometry
//! (from XRandR on X11, the output on Wayland) and the EWMH strut numbers
//! for a bottom bar spanning one monitor. Pure arithmetic, no X11 or
//! Wayland types, so the multi-monitor cases are unit-tested headless.
//!
//! `_NET_WM_STRUT_PARTIAL` is twelve cardinals: left, right, top, bottom
//! widths, then the start/end span of each edge. For a bottom bar the
//! bottom width is measured from the screen's bottom edge up to the top of
//! the reserved strip, so a monitor that does not reach the screen's
//! bottom (one stacked above another) reserves its own bottom strip plus
//! everything below it, and the span names only that monitor's columns.
//! The legacy `_NET_WM_STRUT` is the same four widths with no span, which
//! over-reserves across monitors; window managers that read the partial
//! form ignore it, and the ones that only read the legacy form get a
//! strip that is at least tall enough.

/// One monitor's rectangle in screen pixels.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Monitor {
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub primary: bool,
}

impl Monitor {
    /// The whole screen as one monitor: the fallback when XRandR is not
    /// there to ask (or answers nothing).
    pub fn whole_screen(width: i32, height: i32) -> Monitor {
        Monitor { name: "screen".into(), x: 0, y: 0, width, height, primary: true }
    }

    pub fn bottom(&self) -> i32 {
        self.y + self.height
    }
}

/// Picks the monitor `--monitor` named: an index, a name, or `primary`
/// (also the default when nothing is named). A name or index that matches
/// nothing falls back to the primary with the reason, so a typo in a
/// config file never leaves the desktop without a bar.
pub fn choose<'a>(monitors: &'a [Monitor], want: Option<&str>) -> (&'a Monitor, Option<String>) {
    let primary = monitors.iter().find(|m| m.primary).unwrap_or(&monitors[0]);
    match want {
        None | Some("primary") => (primary, None),
        Some(word) => {
            if let Ok(index) = word.parse::<usize>() {
                if let Some(monitor) = monitors.get(index) {
                    return (monitor, None);
                }
            }
            if let Some(monitor) = monitors.iter().find(|m| m.name == word) {
                return (monitor, None);
            }
            (primary, Some(format!("no monitor {word:?}; using the primary ({})", primary.name)))
        }
    }
}

/// `_NET_WM_STRUT_PARTIAL` for a bottom bar `bar_h` pixels tall spanning
/// `monitor`, on a screen `screen_h` pixels tall.
pub fn strut_partial(screen_h: i32, monitor: &Monitor, bar_h: i32) -> [u32; 12] {
    let bottom = (screen_h - monitor.bottom() + bar_h).max(0) as u32;
    let start_x = monitor.x.max(0) as u32;
    let end_x = (monitor.x + monitor.width - 1).max(0) as u32;
    // left, right, top, bottom, left_start_y, left_end_y, right_start_y,
    // right_end_y, top_start_x, top_end_x, bottom_start_x, bottom_end_x
    [0, 0, 0, bottom, 0, 0, 0, 0, 0, 0, start_x, end_x]
}

/// `_NET_WM_STRUT` (the legacy four widths) for the same bar.
pub fn strut_legacy(screen_h: i32, monitor: &Monitor, bar_h: i32) -> [u32; 4] {
    let partial = strut_partial(screen_h, monitor, bar_h);
    [partial[0], partial[1], partial[2], partial[3]]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn monitor(name: &str, x: i32, y: i32, width: i32, height: i32, primary: bool) -> Monitor {
        Monitor { name: name.into(), x, y, width, height, primary }
    }

    #[test]
    fn one_screen_reserves_the_bars_own_height() {
        let screen = Monitor::whole_screen(1280, 720);
        // A 56-pixel bar (95 style at 2x) on a 720-row screen.
        assert_eq!(strut_partial(720, &screen, 56), [0, 0, 0, 56, 0, 0, 0, 0, 0, 0, 0, 1279]);
        assert_eq!(strut_legacy(720, &screen, 56), [0, 0, 0, 56]);
        // A taller bar (7 style at 2x) reserves more; nothing else moves.
        assert_eq!(strut_partial(720, &screen, 80)[3], 80);
    }

    #[test]
    fn side_by_side_monitors_reserve_only_their_own_columns() {
        // Two 1920x1080 monitors, the bar on the right one.
        let right = monitor("DP-1", 1920, 0, 1920, 1080, false);
        assert_eq!(strut_partial(1080, &right, 80), [0, 0, 0, 80, 0, 0, 0, 0, 0, 0, 1920, 3839]);
        let left = monitor("HDMI-1", 0, 0, 1920, 1080, true);
        assert_eq!(strut_partial(1080, &left, 80)[10..], [0, 1919]);
    }

    #[test]
    fn a_stacked_monitor_reserves_down_to_the_screens_bottom() {
        // A 1280x720 monitor stacked above another: screen is 1440 tall.
        // The bar on the top monitor reserves its strip plus the whole
        // monitor below it in the bottom width, over its own columns.
        let top = monitor("DP-1", 0, 0, 1280, 720, true);
        assert_eq!(strut_partial(1440, &top, 56), [0, 0, 0, 720 + 56, 0, 0, 0, 0, 0, 0, 0, 1279]);
        let bottom = monitor("DP-2", 0, 720, 1280, 720, false);
        assert_eq!(strut_partial(1440, &bottom, 56)[3], 56);
    }

    #[test]
    fn choosing_a_monitor_by_index_name_or_primary() {
        let monitors = vec![monitor("HDMI-1", 0, 0, 1920, 1080, false), monitor("DP-1", 1920, 0, 1920, 1080, true)];
        assert_eq!(choose(&monitors, None).0.name, "DP-1");
        assert_eq!(choose(&monitors, Some("primary")).0.name, "DP-1");
        assert_eq!(choose(&monitors, Some("0")).0.name, "HDMI-1");
        assert_eq!(choose(&monitors, Some("HDMI-1")).0.name, "HDMI-1");
        let (fallback, why) = choose(&monitors, Some("VGA-9"));
        assert_eq!(fallback.name, "DP-1");
        assert!(why.unwrap().contains("VGA-9"));
        let (fallback, why) = choose(&monitors, Some("7"));
        assert_eq!(fallback.name, "DP-1");
        assert!(why.is_some());
    }
}
