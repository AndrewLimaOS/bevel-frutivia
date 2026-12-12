//! A list's vertical scroll bar: where its thumb is, what a click or a drag does, how it is
//! drawn. Measured in Windows 2000's Start Menu Settings list (Taskbar Properties, Advanced)
//! and shared by Bevel95 Settings' tree of programs and the Remove Shortcuts/Folders window.

use crate::fb::{Framebuffer, Rect};
use crate::properties::scroll_arrow;
use crate::theme::Colors;

/// A scroll bar: its place (16 wide, a 16px button at each end, the track between them), and
/// the list's rows: `total`, of which `page` show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ScrollBar {
    pub bar: Rect,
    pub total: usize,
    pub page: usize,
}

/// What of a scroll bar takes clicks: the two buttons, the thumb, and the track above and
/// below it (a click there turns a page).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ScrollRects {
    pub up: Rect,
    pub down: Rect,
    pub thumb: Rect,
    pub page_up: Rect,
    pub page_down: Rect,
}

impl ScrollBar {
    fn track(self) -> Rect {
        Rect::new(self.bar.x, self.bar.y + 16, 16, self.bar.h - 32)
    }

    /// The thumb: its length is the track's share of the rows shown, rounded (as Windows'
    /// MulDiv rounds); its place follows `top`, the first row shown.
    pub fn thumb(self, top: usize) -> Rect {
        let track = self.track();
        let (total, page) = (self.total.max(1) as i32, self.page as i32);
        let len = ((track.h * page + total / 2) / total).max(8);
        let range = (total - page).max(1);
        let pos = ((track.h - len) * top as i32 + range / 2) / range;
        Rect::new(track.x, track.y + pos, 16, len)
    }

    /// The first row shown once the thumb, grabbed while `grab_top` was the first, has been
    /// dragged `dy` pixels: one row per (track - thumb) / (rows - page), rounded.
    pub fn dragged(self, grab_top: i32, dy: i32) -> usize {
        let span = (self.track().h - self.thumb(0).h).max(1);
        let range = self.total.saturating_sub(self.page) as i32;
        let delta = (dy * range + dy.signum() * span / 2) / span;
        (grab_top + delta).clamp(0, range) as usize
    }

    /// What takes clicks while `top` is the first row shown.
    pub fn rects(self, top: usize) -> ScrollRects {
        let (bar, thumb) = (self.bar, self.thumb(top));
        ScrollRects {
            up: Rect::new(bar.x, bar.y, 16, 16),
            down: Rect::new(bar.x, bar.bottom() - 16, 16, 16),
            thumb,
            page_up: Rect::new(bar.x, bar.y + 16, 16, thumb.y - bar.y - 16),
            page_down: Rect::new(bar.x, thumb.bottom(), 16, bar.bottom() - 16 - thumb.bottom()),
        }
    }

    /// Paints it: the track's checkerboard, the buttons (each pushed in while held), the thumb.
    pub fn paint(self, fb: &mut Framebuffer, c: &Colors, top: usize, up_held: bool, down_held: bool) {
        self.paint_from(fb, c, top, up_held, down_held, (0, 0));
    }

    /// paint with the track's checkerboard counted from origin (Windows lines it up with the
    /// list's own window: Display Properties' lists, measured on the Reference PCs).
    pub fn paint_from(self, fb: &mut Framebuffer, c: &Colors, top: usize, up_held: bool, down_held: bool, origin: (i32, i32)) {
        let bar = self.bar;
        if c.aero {
            crate::aero_controls::scroll_bar(fb, bar, self.thumb(top), up_held, down_held);
            return;
        }
        if c.luna {
            self.paint_luna(fb, top, up_held, down_held);
            return;
        }
        for y in bar.y + 16..bar.bottom() - 16 {
            for x in bar.x..bar.right() {
                fb.set(x, y, if (x - origin.0 + y - origin.1).rem_euclid(2) == 1 { c.highlight } else { c.face });
            }
        }
        scroll_arrow(fb, c, Rect::new(bar.x, bar.y, 16, 16), true, up_held);
        scroll_arrow(fb, c, Rect::new(bar.x, bar.bottom() - 16, 16, 16), false, down_held);
        let thumb = self.thumb(top);
        fb.fill(thumb, c.face);
        fb.frame(thumb, c.light, c.dark_shadow);
        fb.frame(thumb.inset(1, 1, 1, 1), c.highlight, c.shadow);
    }

    /// Under the XP style: XP's own scroll bar (`luna_scroll`, the folder windows' parts: the track,
    /// the arrows with their glyphs, the thumb with its gripper), hot under the pointer, an arrow
    /// pressed while held. In the classic bar's places (16 wide: XP's own were 17, PROVISIONAL).
    fn paint_luna(self, fb: &mut Framebuffer, top: usize, up_held: bool, down_held: bool) {
        use crate::luna_scroll::{self, Arrow, State};
        let r = self.rects(top);
        let state = |rect: Rect, held: bool| {
            if held {
                State::Pressed
            } else if crate::luna_controls::is_hot(rect) {
                State::Hot
            } else {
                State::Normal
            }
        };
        luna_scroll::track(fb, self.track(), true, State::Normal);
        luna_scroll::arrow(fb, r.up, Arrow::Up, state(r.up, up_held));
        luna_scroll::arrow(fb, r.down, Arrow::Down, state(r.down, down_held));
        luna_scroll::thumb(fb, r.thumb, true, state(r.thumb, false));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Under the XP style a dialog list's bar is XP's (no classic checkerboard, its blue thumb); the
    /// classic looks keep theirs.
    #[test]
    fn a_dialog_lists_bar_is_xps_under_the_xp_style() {
        let bar = ScrollBar { bar: Rect::new(0, 0, 16, 100), total: 20, page: 5 };
        let mut xp = Framebuffer::new(16, 100, 0);
        bar.paint(&mut xp, &crate::theme::WINXP_DIALOGS.colors, 0, false, false);
        let classic_colors = crate::theme::WIN2000.colors;
        let mut classic = Framebuffer::new(16, 100, 0);
        bar.paint(&mut classic, &classic_colors, 0, false, false);
        assert_ne!(xp.pixels, classic.pixels);
        // The track below the thumb: the classic checkerboard of face and highlight, XP's light track.
        let (x, y) = (8, 90);
        assert!([classic_colors.face, classic_colors.highlight].contains(&classic.get(x, y - 10)));
        assert!(![classic_colors.face, classic_colors.highlight].contains(&xp.get(x, y - 10)));
    }
}
