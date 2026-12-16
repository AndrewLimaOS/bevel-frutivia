//! The tab strip of Internet Explorer 7 and 8 (lot 4, 2026-12-16), and the Aero frame drawn
//! around it: glass colours by code (a vertical aqua gradient, a bright top line, white title
//! words), no Microsoft picture. The model is testable headless: the tabs, which is in front,
//! opening, closing (the last one closing is the window's business, told by `close` returning
//! `Close::Last`), and where each tab, its close box and the new-tab button stand.
//!
//! One web engine view serves the window (the host's): a tab remembers its page's title and
//! address, and bringing a tab to the front goes to its address again. That is honest and is
//! the limit until the host keeps a view per tab; the strip itself behaves as IE 7/8's did
//! (Ctrl+T, Ctrl+W, Ctrl+Tab, middle-click closes, the close box on the tab in front and on
//! the one under the pointer).

use crate::fb::{Framebuffer, Rect};
use crate::text::Font;
use crate::theme::rgb;

/// The strip's height (IE 7's tabs at the classic scale; PROVISIONAL, no Reference PC ran it).
pub const STRIP_H: i32 = 26;
/// A tab's widest and narrowest (they share the strip as IE's did, down to the narrowest).
pub const TAB_WIDEST: i32 = 180;
pub const TAB_NARROWEST: i32 = 64;
/// The new-tab button's width, and the favorites star's at the strip's right end.
pub const NEW_W: i32 = 28;
pub const STAR_W: i32 = 28;
/// The most tabs one window holds (past it, a new tab is refused rather than lost).
pub const MAX_TABS: usize = 32;

/// One tab: its page's title and address as last reported.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tab {
    pub title: String,
    pub url: String,
}

impl Tab {
    pub fn new() -> Tab {
        Tab { title: String::new(), url: String::new() }
    }

    /// What the tab says: the page's title, else its address, else IE's words for a fresh tab.
    pub fn label(&self) -> &str {
        if !self.title.is_empty() {
            &self.title
        } else if !self.url.is_empty() {
            &self.url
        } else {
            "New Tab"
        }
    }
}

/// What closing a tab did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Close {
    /// The tab went; the one now in front is `Tabs::active`.
    Closed,
    /// It was the last tab: IE closes the window.
    Last,
    /// No such tab.
    Nothing,
}

/// The window's tabs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tabs {
    tabs: Vec<Tab>,
    active: usize,
}

impl Default for Tabs {
    fn default() -> Tabs {
        Tabs { tabs: vec![Tab::new()], active: 0 }
    }
}

impl Tabs {
    pub fn len(&self) -> usize {
        self.tabs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tabs.is_empty()
    }

    pub fn active(&self) -> usize {
        self.active
    }

    pub fn tab(&self, i: usize) -> Option<&Tab> {
        self.tabs.get(i)
    }

    pub fn active_tab(&self) -> &Tab {
        &self.tabs[self.active]
    }

    /// The page in front reported its title and address: its tab follows.
    pub fn follow(&mut self, title: &str, url: &str) {
        let tab = &mut self.tabs[self.active];
        if !title.is_empty() {
            tab.title = title.to_string();
        }
        if !url.is_empty() {
            tab.url = url.to_string();
        }
    }

    /// Opens a tab after the one in front and brings it to the front, as Ctrl+T did. Its place,
    /// or `None` at `MAX_TABS`.
    pub fn open(&mut self) -> Option<usize> {
        if self.tabs.len() >= MAX_TABS {
            return None;
        }
        let at = self.active + 1;
        self.tabs.insert(at, Tab::new());
        self.active = at;
        Some(at)
    }

    /// Brings tab `i` to the front. True if it changed.
    pub fn select(&mut self, i: usize) -> bool {
        if i >= self.tabs.len() || i == self.active {
            return false;
        }
        self.active = i;
        true
    }

    /// Ctrl+Tab (or Ctrl+Shift+Tab back): the next tab round.
    pub fn cycle(&mut self, back: bool) -> bool {
        if self.tabs.len() < 2 {
            return false;
        }
        let n = self.tabs.len();
        self.active = if back { (self.active + n - 1) % n } else { (self.active + 1) % n };
        true
    }

    /// Closes tab `i`. The tab after it comes to the front (the one before, at the end), as
    /// IE's did; closing one behind the front leaves the front where it was.
    pub fn close(&mut self, i: usize) -> Close {
        if i >= self.tabs.len() {
            return Close::Nothing;
        }
        if self.tabs.len() == 1 {
            return Close::Last;
        }
        self.tabs.remove(i);
        if i < self.active {
            self.active -= 1;
        } else if self.active >= self.tabs.len() {
            self.active = self.tabs.len() - 1;
        }
        Close::Closed
    }

    /// Where tab `i` stands in a strip `strip` wide at (x, y): the tabs share the room the
    /// new-tab button and the star leave, widest first.
    pub fn tab_rect(&self, strip: Rect, i: usize) -> Option<Rect> {
        if i >= self.tabs.len() {
            return None;
        }
        let room = (strip.w - NEW_W - STAR_W - 8).max(0);
        let each = (room / self.tabs.len() as i32).clamp(TAB_NARROWEST.min(room.max(1)), TAB_WIDEST);
        let x = strip.x + 4 + each * i as i32;
        if x >= strip.x + 4 + room {
            return None; // past the room: the strip's overflow, not painted in this pass
        }
        Some(Rect::new(x, strip.y + 3, each - 2, STRIP_H - 3))
    }

    /// Tab `i`'s close box (its right end).
    pub fn close_rect(&self, strip: Rect, i: usize) -> Option<Rect> {
        let r = self.tab_rect(strip, i)?;
        Some(Rect::new(r.right() - 16, r.y + 4, 13, 13))
    }

    /// The new-tab button, after the last tab that fits.
    pub fn new_rect(&self, strip: Rect) -> Rect {
        let room = (strip.w - NEW_W - STAR_W - 8).max(0);
        let each = (room / self.tabs.len().max(1) as i32).clamp(TAB_NARROWEST.min(room.max(1)), TAB_WIDEST);
        let used = (each * self.tabs.len() as i32).min(room);
        Rect::new(strip.x + 4 + used, strip.y + 3, NEW_W - 2, STRIP_H - 6)
    }

    /// The favorites star at the strip's right end (IE 7's Favorites Center button).
    pub fn star_rect(&self, strip: Rect) -> Rect {
        Rect::new(strip.right() - STAR_W, strip.y + 2, STAR_W - 4, STRIP_H - 4)
    }

    /// What is at (x, y) in the strip.
    pub fn hit(&self, strip: Rect, x: i32, y: i32) -> Option<Hit> {
        if !strip.contains(x, y) {
            return None;
        }
        if self.star_rect(strip).contains(x, y) {
            return Some(Hit::Star);
        }
        if self.new_rect(strip).contains(x, y) {
            return Some(Hit::New);
        }
        for i in 0..self.tabs.len() {
            if self.close_rect(strip, i).is_some_and(|r| r.contains(x, y)) {
                return Some(Hit::Close(i));
            }
            if self.tab_rect(strip, i).is_some_and(|r| r.contains(x, y)) {
                return Some(Hit::Tab(i));
            }
        }
        None
    }
}

/// What a press in the strip lands on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    Tab(usize),
    Close(usize),
    New,
    Star,
}

/// Aero glass, by code: the colours of Vista's and 7's frame at the classic scale (a pale aqua
/// gradient, brighter at the top where the light catches it). PROVISIONAL until measured
/// against the Vista/7 media; no picture is copied.
pub mod glass {
    use crate::theme::rgb;
    pub const TOP: u32 = rgb(0xDCEFF5);
    pub const MIDDLE: u32 = rgb(0xA8CFE0);
    pub const BOTTOM: u32 = rgb(0x7FB2C9);
    pub const EDGE: u32 = rgb(0x4A6B7A);
    pub const TAB_FRONT: u32 = rgb(0xF4FAFC);
    pub const TAB_BACK: u32 = rgb(0xB9D9E6);
    pub const TAB_HOT: u32 = rgb(0xD8EDF5);
    pub const TITLE_TEXT: u32 = rgb(0x14303E);
}

fn blend(a: u32, b: u32, t: i32, of: i32) -> u32 {
    let (ar, ag, ab) = ((a >> 16) & 0xFF, (a >> 8) & 0xFF, a & 0xFF);
    let (br, bg, bb) = ((b >> 16) & 0xFF, (b >> 8) & 0xFF, b & 0xFF);
    let mix = |x: u32, y: u32| (x as i32 + (y as i32 - x as i32) * t / of.max(1)) as u32;
    0xFF00_0000 | (mix(ar, br) << 16) | (mix(ag, bg) << 8) | mix(ab, bb)
}

/// Paints Aero glass over `r`: the vertical gradient with its bright top line.
pub fn paint_glass(fb: &mut Framebuffer, r: Rect) {
    if r.w <= 0 || r.h <= 0 {
        return;
    }
    for row in 0..r.h {
        let color = if row < r.h / 2 {
            blend(glass::TOP, glass::MIDDLE, row, (r.h / 2).max(1))
        } else {
            blend(glass::MIDDLE, glass::BOTTOM, row - r.h / 2, (r.h - r.h / 2).max(1))
        };
        fb.hline(r.x, r.y + row, r.w, color);
    }
    fb.hline(r.x, r.y, r.w, rgb(0xFFFFFF));
}

/// Paints the strip: glass behind, the tabs (the front one pale and joined to the page), each
/// close box, the new-tab button and the favorites star. `hot` is the tab under the pointer.
pub fn paint(fb: &mut Framebuffer, font: &Font, tabs: &Tabs, strip: Rect, hot: Option<usize>, pressed_new: bool) {
    paint_glass(fb, strip);
    for i in 0..tabs.len() {
        let Some(r) = tabs.tab_rect(strip, i) else { continue };
        let front = i == tabs.active();
        let face = if front {
            glass::TAB_FRONT
        } else if hot == Some(i) {
            glass::TAB_HOT
        } else {
            glass::TAB_BACK
        };
        fb.fill(r, face);
        fb.frame(r, glass::EDGE, glass::EDGE);
        fb.hline(r.x, r.y, r.w, rgb(0xFFFFFF));
        if front {
            fb.hline(r.x, r.bottom() - 1, r.w, face);
        }
        let label = tabs.tab(i).map_or("", |t| t.label());
        let room = (r.w - 34).max(0);
        let mut text = label.to_string();
        while font.measure(&text) > room && text.chars().count() > 1 {
            text.pop();
        }
        if text.len() < label.len() && room > 12 {
            while font.measure(&format!("{text}...")) > room && text.chars().count() > 1 {
                text.pop();
            }
            text.push_str("...");
        }
        font.draw(fb, r.x + 6, r.y + 5, &text, glass::TITLE_TEXT);
        // The close box: on the front tab and the hot one, as IE 7's.
        if front || hot == Some(i) {
            if let Some(c) = tabs.close_rect(strip, i) {
                fb.frame(c, glass::EDGE, glass::EDGE);
                for d in 0..7 {
                    fb.set(c.x + 3 + d, c.y + 3 + d, glass::TITLE_TEXT);
                    fb.set(c.x + 9 - d, c.y + 3 + d, glass::TITLE_TEXT);
                }
            }
        }
    }
    // The new-tab button: a pale tab with a plus.
    let n = tabs.new_rect(strip);
    fb.fill(n, if pressed_new { glass::TAB_FRONT } else { glass::TAB_BACK });
    fb.frame(n, glass::EDGE, glass::EDGE);
    let (cx, cy) = (n.x + n.w / 2, n.y + n.h / 2);
    fb.hline(cx - 4, cy, 9, glass::TITLE_TEXT);
    fb.vline(cx, cy - 4, 9, glass::TITLE_TEXT);
    // The favorites star, drawn by code (five points, filled by rows).
    let s = tabs.star_rect(strip);
    let (cx, cy) = (s.x + s.w / 2, s.y + s.h / 2);
    for (dy, half) in [(-7, 0), (-5, 1), (-3, 6), (-1, 3), (1, 4), (3, 5), (5, 3), (7, 4)] {
        fb.hline(cx - half, cy + dy, half * 2 + 1, rgb(0xE8B400));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabs_open_select_cycle_and_close_as_ies_did() {
        let mut tabs = Tabs::default();
        assert_eq!(tabs.len(), 1);
        assert_eq!(tabs.active_tab().label(), "New Tab");
        tabs.follow("Example", "https://example.com/");
        assert_eq!(tabs.active_tab().label(), "Example");
        assert_eq!(tabs.open(), Some(1));
        assert_eq!(tabs.active(), 1);
        tabs.follow("Other", "https://example.org/");
        assert_eq!(tabs.open(), Some(2), "a new tab opens after the front one");
        assert!(tabs.select(0));
        assert!(!tabs.select(0), "already in front");
        assert!(tabs.cycle(false));
        assert_eq!(tabs.active(), 1);
        assert!(tabs.cycle(true));
        assert!(tabs.cycle(true));
        assert_eq!(tabs.active(), 2, "round the back");
        // Closing behind the front leaves the front; closing the front brings the next.
        assert_eq!(tabs.close(0), Close::Closed);
        assert_eq!(tabs.active(), 1);
        assert_eq!(tabs.active_tab().label(), "New Tab");
        assert_eq!(tabs.close(1), Close::Closed);
        assert_eq!(tabs.active_tab().label(), "Other");
        assert_eq!(tabs.close(0), Close::Last, "the last tab closing is the window's business");
        assert_eq!(tabs.close(9), Close::Nothing);
    }

    #[test]
    fn the_strip_lays_out_and_is_hit() {
        let mut tabs = Tabs::default();
        tabs.open();
        let strip = Rect::new(4, 100, 592, STRIP_H);
        let first = tabs.tab_rect(strip, 0).unwrap();
        let second = tabs.tab_rect(strip, 1).unwrap();
        assert_eq!(first.w, TAB_WIDEST - 2, "room to spare: the widest");
        assert!(second.x > first.right());
        assert_eq!(tabs.hit(strip, first.x + 10, first.y + 5), Some(Hit::Tab(0)));
        let close = tabs.close_rect(strip, 1).unwrap();
        assert_eq!(tabs.hit(strip, close.x + 2, close.y + 2), Some(Hit::Close(1)));
        let new = tabs.new_rect(strip);
        assert_eq!(tabs.hit(strip, new.x + 2, new.y + 2), Some(Hit::New));
        let star = tabs.star_rect(strip);
        assert_eq!(tabs.hit(strip, star.x + 2, star.y + 2), Some(Hit::Star));
        assert_eq!(tabs.hit(strip, 0, 0), None);
        // Many tabs: they narrow to the narrowest and the rest overflow unpainted.
        for _ in 0..20 {
            tabs.open();
        }
        assert!(tabs.tab_rect(strip, 0).unwrap().w <= TAB_NARROWEST);
        assert_eq!(tabs.tab_rect(strip, 20), None);
    }

    #[test]
    fn there_is_a_most_that_is_kept() {
        let mut tabs = Tabs::default();
        for _ in 1..MAX_TABS {
            assert!(tabs.open().is_some());
        }
        assert_eq!(tabs.open(), None);
    }
}
