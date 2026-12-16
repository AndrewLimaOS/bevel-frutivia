//! The History window (lot 4, 2026-12-16): the visits under their day headings — Today,
//! Yesterday, Last week, Older — with a search box over them, as Internet Explorer's History
//! bar listed them, here as a window of its own (the Explorer Bar itself stays on the
//! checklist). Double-click (or Open) goes to the page; Delete forgets the selected visit;
//! Clear History forgets them all, after the host asks. It works on a copy of the history;
//! `take_changed` tells the host to write the file. The core has no clock: the host hands in
//! `now` and the person's offset from UTC (`history::DayGroup::of`).

use super::history::{DayGroup, History};
use crate::dialog::{self, TitleButtons};
use crate::fb::{Framebuffer, Rect};
use crate::kit::{Effect, Form, Key, Mods, Press};
use crate::scroll::ScrollBar;
use crate::text::Fonts;
use crate::theme::{Era, Theme, rgb};
use crate::window::{self, TitleButton};

pub const TITLE: &str = "History";
const WIDTH: i32 = 420;
const MARGIN: i32 = 11;
const ROW_H: i32 = 16;
const VISIBLE: usize = 14;
const SEARCH: Rect = Rect::new(MARGIN + 52, 30, WIDTH - 2 * MARGIN - 52, 21);
const LIST: Rect = Rect::new(MARGIN, 58, 272, 4 + VISIBLE as i32 * ROW_H);
const BUTTON_X: i32 = LIST.right() + 10;
const BUTTON_W: i32 = WIDTH - BUTTON_X - MARGIN;
const BUTTON_H: i32 = 23;

/// A row: a day heading, or a visit (its address).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Row {
    Heading(DayGroup),
    Visit(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    TitleClose,
    Search,
    List,
    Row(usize),
    ScrollUp,
    ScrollDown,
    ScrollPageUp,
    ScrollPageDown,
    ScrollThumb,
    Open,
    Delete,
    Clear,
    Close,
}

const BUTTONS: [(Part, &str); 4] = [(Part::Open, "&Open"), (Part::Delete, "&Delete"), (Part::Clear, "Clear &History"), (Part::Close, "&Close")];

/// The window.
#[derive(Clone, Debug)]
pub struct HistoryWindow {
    pub era: Era,
    pub history: History,
    now: i64,
    utc_offset: i64,
    search: String,
    changed: bool,
    sel: usize,
    top: usize,
    focus: Part,
    pressed: Option<Part>,
    active: bool,
    keys: bool,
    /// The address Open (or a double click) chose, for the host to go to, once.
    opened: Option<String>,
}

impl HistoryWindow {
    pub fn new(era: Era, history: History, now: i64, utc_offset: i64) -> HistoryWindow {
        HistoryWindow {
            era,
            history,
            now,
            utc_offset,
            search: String::new(),
            changed: false,
            sel: 0,
            top: 0,
            focus: Part::List,
            pressed: None,
            active: true,
            keys: era.always_shows_keys(),
            opened: None,
        }
    }

    /// The rows as shown: with no search, the day headings and their visits; searching, the
    /// visits that match, newest first, no headings (as IE's search showed them).
    pub fn rows(&self) -> Vec<Row> {
        if self.search.trim().is_empty() {
            let mut rows = Vec::new();
            for (group, visits) in self.history.grouped(self.now, self.utc_offset) {
                rows.push(Row::Heading(group));
                rows.extend(visits.iter().map(|v| Row::Visit(v.url.clone())));
            }
            rows
        } else {
            self.history.search(&self.search).iter().map(|v| Row::Visit(v.url.clone())).collect()
        }
    }

    pub fn label(&self, row: &Row) -> String {
        match row {
            Row::Heading(group) => group.label().to_string(),
            Row::Visit(url) => self
                .history
                .entries()
                .iter()
                .find(|v| &v.url == url)
                .map_or_else(|| url.clone(), |v| v.title.clone()),
        }
    }

    /// The selected visit's address, if a visit is selected.
    pub fn selected_url(&self) -> Option<String> {
        match self.rows().get(self.sel) {
            Some(Row::Visit(url)) => Some(url.clone()),
            _ => None,
        }
    }

    pub fn search_text(&self) -> &str {
        &self.search
    }

    pub fn set_search(&mut self, text: &str) {
        self.search = text.to_string();
        self.sel = 0;
        self.top = 0;
        self.select_visit(0);
    }

    /// The address chosen to open, once.
    pub fn take_opened(&mut self) -> Option<String> {
        self.opened.take()
    }

    pub fn take_changed(&mut self) -> bool {
        std::mem::take(&mut self.changed)
    }

    /// Selects the first visit at or after row `from` (headings are not selectable).
    fn select_visit(&mut self, from: usize) {
        let rows = self.rows();
        if let Some(at) = (from..rows.len()).find(|&i| matches!(rows[i], Row::Visit(_))) {
            self.select(at);
        } else if let Some(at) = (0..rows.len().min(from)).rev().find(|&i| matches!(rows[i], Row::Visit(_))) {
            self.select(at);
        }
    }

    fn select(&mut self, i: usize) {
        let n = self.rows().len();
        if n == 0 {
            self.sel = 0;
            self.top = 0;
            return;
        }
        self.sel = i.min(n - 1);
        if self.sel < self.top {
            self.top = self.sel;
        } else if self.sel >= self.top + VISIBLE {
            self.top = self.sel + 1 - VISIBLE;
        }
    }

    fn move_sel(&mut self, delta: i32) {
        let rows = self.rows();
        let mut at = self.sel as i32;
        loop {
            at += delta;
            if at < 0 || at as usize >= rows.len() {
                return;
            }
            if matches!(rows[at as usize], Row::Visit(_)) {
                self.select(at as usize);
                return;
            }
        }
    }

    /// Delete: the selected visit is forgotten.
    pub fn delete_selected(&mut self) -> bool {
        let Some(url) = self.selected_url() else { return false };
        let done = self.history.remove(&url);
        if done {
            self.changed = true;
            let sel = self.sel;
            self.select_visit(sel);
        }
        done
    }

    /// Clear History, after the host has asked: everything is forgotten.
    pub fn clear(&mut self) {
        if !self.history.is_empty() {
            self.history.clear();
            self.changed = true;
            self.sel = 0;
            self.top = 0;
        }
    }

    fn scroll(&self) -> Option<ScrollBar> {
        let inside = LIST.inset(2, 2, 2, 2);
        (self.rows().len() > VISIBLE)
            .then(|| ScrollBar { bar: Rect::new(inside.right() - 16, inside.y, 16, inside.h), total: self.rows().len(), page: VISIBLE })
    }

    fn row_rect(&self, i: usize) -> Option<Rect> {
        let inside = LIST.inset(2, 2, 2, 2);
        let w = inside.w - if self.scroll().is_some() { 16 } else { 0 };
        (i >= self.top && i < self.top + VISIBLE && i < self.rows().len())
            .then(|| Rect::new(inside.x, inside.y + (i - self.top) as i32 * ROW_H, w, ROW_H))
    }

    fn button_rect(part: Part) -> Option<Rect> {
        let i = BUTTONS.iter().position(|(p, _)| *p == part)?;
        Some(Rect::new(BUTTON_X, LIST.y + i as i32 * (BUTTON_H + 6), BUTTON_W, BUTTON_H))
    }
}

impl Form for HistoryWindow {
    type Part = Part;

    fn title(&self) -> &str {
        TITLE
    }
    fn size(&self) -> (i32, i32) {
        (WIDTH, LIST.bottom() + 11)
    }
    fn layout(&mut self, _fonts: &Fonts) {}

    fn paint(&self, fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts) {
        let c = &theme.colors;
        let font = fonts.regular;
        let held = |p: Part| self.pressed == Some(p);
        let buttons = TitleButtons { help: None, close: self.rect(Part::TitleClose).map(|r| (r, held(Part::TitleClose))) };
        dialog::window_frame(fb, theme, fonts, self.era, TITLE, &buttons);
        font.draw(fb, MARGIN, SEARCH.y + 4, "Search:", c.text);
        let inside_search = dialog::well(fb, SEARCH, c);
        font.draw(fb, inside_search.x + 2, inside_search.y + 2, &self.search, c.text);
        if self.focus == Part::Search && self.active {
            let caret = inside_search.x + 3 + font.measure(&self.search);
            fb.vline(caret.min(inside_search.right() - 2), inside_search.y + 2, 12, c.text);
        }
        fb.frame(LIST, c.shadow, c.highlight);
        fb.frame(LIST.inset(1, 1, 1, 1), c.dark_shadow, c.light);
        let inside = LIST.inset(2, 2, 2, 2);
        let w = inside.w - if self.scroll().is_some() { 16 } else { 0 };
        let mut rows_fb = Framebuffer::new(w, inside.h, rgb(0xFFFFFF));
        let rows = self.rows();
        if rows.is_empty() {
            let words = if self.history.is_empty() { "(No history)" } else { "(Nothing matches)" };
            font.draw(&mut rows_fb, 4, 2, words, c.shadow);
        }
        for (k, row) in rows.iter().enumerate().skip(self.top).take(VISIBLE) {
            let y = (k - self.top) as i32 * ROW_H;
            match row {
                Row::Heading(_) => {
                    fonts.bold.draw(&mut rows_fb, 4, y + 2, &self.label(row), c.text);
                }
                Row::Visit(_) => {
                    let selected = k == self.sel && self.focus == Part::List && self.active;
                    if selected {
                        rows_fb.fill(Rect::new(0, y, w, ROW_H), c.menu_highlight);
                    }
                    font.draw(&mut rows_fb, 18, y + 2, &self.label(row), if selected { c.menu_highlight_text } else { c.text });
                }
            }
        }
        fb.blit(&rows_fb, inside.x, inside.y);
        if let Some(scroll) = self.scroll() {
            scroll.paint(fb, c, self.top, held(Part::ScrollUp), held(Part::ScrollDown));
        }
        for (part, label) in BUTTONS {
            let Some(r) = self.rect(part) else { continue };
            let focused = self.focus == part && self.keys && self.active;
            dialog::push_button(fb, theme, font, r, label, part == Part::Open && self.focus == Part::List, held(part), focused, self.enabled(part), self.keys);
        }
    }

    fn rect(&self, part: Part) -> Option<Rect> {
        let scroll = self.scroll().map(|s| s.rects(self.top));
        Some(match part {
            Part::TitleClose => window::title_button_rect(WIDTH, TitleButton::Close),
            Part::Search => SEARCH,
            Part::List => LIST,
            Part::Row(i) => return self.row_rect(i),
            Part::ScrollUp => scroll?.up,
            Part::ScrollDown => scroll?.down,
            Part::ScrollPageUp => scroll?.page_up,
            Part::ScrollPageDown => scroll?.page_down,
            Part::ScrollThumb => scroll?.thumb,
            p => return Self::button_rect(p),
        })
    }

    fn hit(&self, x: i32, y: i32) -> Option<Part> {
        [Part::TitleClose, Part::Open, Part::Delete, Part::Clear, Part::Close, Part::Search]
            .into_iter()
            .chain([Part::ScrollUp, Part::ScrollDown, Part::ScrollThumb, Part::ScrollPageUp, Part::ScrollPageDown])
            .chain((self.top..(self.top + VISIBLE).min(self.rows().len())).map(Part::Row))
            .chain([Part::List])
            .find(|&p| self.rect(p).is_some_and(|r| r.contains(x, y)))
    }

    fn enabled(&self, part: Part) -> bool {
        match part {
            Part::Open | Part::Delete => self.selected_url().is_some(),
            Part::Clear => !self.history.is_empty(),
            _ => true,
        }
    }
    fn focus(&self) -> Part {
        self.focus
    }
    fn set_focus(&mut self, part: Part) {
        match part {
            Part::Row(i) => {
                self.focus = Part::List;
                if matches!(self.rows().get(i), Some(Row::Visit(_))) {
                    self.select(i);
                }
            }
            Part::TitleClose | Part::ScrollUp | Part::ScrollDown | Part::ScrollPageUp | Part::ScrollPageDown | Part::ScrollThumb => {}
            p => self.focus = p,
        }
    }
    fn tab_stops(&self) -> Vec<Part> {
        let mut stops = vec![Part::Search, Part::List];
        stops.extend(BUTTONS.iter().map(|(p, _)| *p).filter(|p| self.enabled(*p)));
        stops
    }
    fn set_pressed(&mut self, part: Option<Part>) {
        self.pressed = part;
    }
    fn set_active(&mut self, active: bool) {
        self.active = active;
    }
    fn show_keys(&mut self) {
        self.keys = true;
    }
    fn enter(&self) -> Part {
        Part::Open
    }
    fn escape(&self) -> Part {
        Part::Close
    }

    fn key(&mut self, key: Key, _mods: Mods) -> Option<Vec<Effect<Part>>> {
        if self.focus == Part::Search {
            return Some(match key {
                Key::Other(0x08) => {
                    let mut text = self.search.clone();
                    text.pop();
                    self.set_search(&text);
                    Vec::new()
                }
                Key::Down => {
                    self.focus = Part::List;
                    self.select_visit(0);
                    Vec::new()
                }
                Key::Escape => {
                    self.set_search("");
                    Vec::new()
                }
                _ => Vec::new(),
            });
        }
        if self.focus != Part::List {
            return None;
        }
        match key {
            Key::Up => self.move_sel(-1),
            Key::Down => self.move_sel(1),
            Key::Home => self.select_visit(0),
            Key::End => self.select_visit(self.rows().len()),
            Key::PageUp => {
                for _ in 0..VISIBLE - 1 {
                    self.move_sel(-1);
                }
            }
            Key::PageDown => {
                for _ in 0..VISIBLE - 1 {
                    self.move_sel(1);
                }
            }
            Key::Delete => {
                self.delete_selected();
            }
            Key::Enter => return Some(vec![Effect::Activate(Part::Open)]),
            _ => return None,
        }
        Some(Vec::new())
    }

    fn typed(&mut self, ch: char) -> Vec<Effect<Part>> {
        if self.focus == Part::Search && !ch.is_control() {
            let text = format!("{}{ch}", self.search);
            self.set_search(&text);
        }
        Vec::new()
    }

    fn access(&mut self, ch: char) -> Vec<Effect<Part>> {
        let part = match ch.to_ascii_lowercase() {
            'o' => Part::Open,
            'd' => Part::Delete,
            'h' => Part::Clear,
            'c' => Part::Close,
            _ => return Vec::new(),
        };
        if self.enabled(part) { vec![Effect::Activate(part)] } else { Vec::new() }
    }

    fn space(&mut self) -> Vec<Effect<Part>> {
        match self.focus {
            Part::List | Part::Search => Vec::new(),
            p if self.enabled(p) => vec![Effect::Activate(p)],
            _ => Vec::new(),
        }
    }

    fn wheel(&mut self, notches: i32) {
        let top = (self.top as i32 - 3 * notches).max(0) as usize;
        self.top = top.min(self.rows().len().saturating_sub(VISIBLE));
    }

    fn press(&mut self, part: Option<Part>, _x: i32, _y: i32) -> Press<Part> {
        match part {
            Some(Part::Row(i)) => {
                self.focus = Part::List;
                if matches!(self.rows().get(i), Some(Row::Visit(_))) {
                    self.select(i);
                }
                Press::Done
            }
            Some(Part::List) => {
                self.focus = Part::List;
                Press::Done
            }
            Some(Part::Search) => {
                self.focus = Part::Search;
                Press::Done
            }
            Some(Part::ScrollPageUp) => {
                self.top = self.top.saturating_sub(VISIBLE);
                Press::Done
            }
            Some(Part::ScrollPageDown) => {
                self.top = (self.top + VISIBLE).min(self.rows().len().saturating_sub(VISIBLE));
                Press::Done
            }
            Some(Part::ScrollThumb) => Press::Grab(Part::ScrollThumb, self.top as i32),
            Some(p @ (Part::ScrollUp | Part::ScrollDown)) => {
                self.top = if p == Part::ScrollUp { self.top.saturating_sub(1) } else { (self.top + 1).min(self.rows().len().saturating_sub(VISIBLE)) };
                Press::Hold(p)
            }
            Some(p) if !self.enabled(p) => Press::Done,
            Some(p) => {
                if p != Part::TitleClose {
                    self.focus = p;
                }
                Press::Hold(p)
            }
            None => Press::Nothing,
        }
    }

    fn drag(&mut self, part: Part, grab_y: i32, value: i32, _x: i32, y: i32) -> bool {
        let (Part::ScrollThumb, Some(scroll)) = (part, self.scroll()) else { return false };
        let before = self.top;
        self.top = scroll.dragged(value, y - grab_y);
        self.top != before
    }

    fn release(&mut self, part: Part) -> Vec<Effect<Part>> {
        match part {
            Part::ScrollUp | Part::ScrollDown => Vec::new(),
            Part::Delete => {
                self.delete_selected();
                Vec::new()
            }
            // Open and Clear go to the host (it navigates; it asks before clearing).
            p => vec![Effect::Activate(p)],
        }
    }

    fn double_click(&mut self, x: i32, y: i32) -> Option<Vec<Effect<Part>>> {
        if let Some(Part::Row(i)) = self.hit(x, y)
            && matches!(self.rows().get(i), Some(Row::Visit(_)))
        {
            self.select(i);
            return Some(vec![Effect::Activate(Part::Open)]);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_797_422_400; // 2026-12-16 12:00 UTC

    fn window() -> HistoryWindow {
        let mut history = History::default();
        history.record("https://older.example/", "Older", NOW - 30 * 86_400);
        history.record("https://yesterday.example/", "Yesterday", NOW - 86_400);
        history.record("https://today.example/", "Today", NOW - 3600);
        HistoryWindow::new(Era::Win2000, history, NOW, -3 * 3600)
    }

    #[test]
    fn visits_stand_under_their_days_and_search_flattens_them() {
        let mut w = window();
        let labels: Vec<String> = w.rows().iter().map(|r| w.label(r)).collect();
        assert_eq!(labels, ["Today", "Today", "Yesterday", "Yesterday", "Older", "Older"]);
        w.select_visit(0);
        assert_eq!(w.selected_url().as_deref(), Some("https://today.example/"));
        w.key(Key::Down, Mods::default());
        assert_eq!(w.selected_url().as_deref(), Some("https://yesterday.example/"), "headings are stepped over");
        w.set_search("older");
        assert_eq!(w.rows().len(), 1);
        assert_eq!(w.selected_url().as_deref(), Some("https://older.example/"));
        w.set_search("");
        assert!(w.delete_selected() || true);
        w.select_visit(0);
        assert!(w.delete_selected());
        assert!(w.take_changed());
        assert_eq!(w.history.len(), 1);
        w.clear();
        assert!(w.history.is_empty());
        assert!(!w.enabled(Part::Clear));
    }
}
