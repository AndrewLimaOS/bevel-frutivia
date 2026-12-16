//! Organize Favorites' window (lot 4, 2026-12-16): the favorites in a list — the menu's own
//! first, then each folder and its pages under it — with Create Folder, Rename, Delete and
//! Move Up/Down beside it, as Internet Explorer's window had them. It works on a copy of the
//! favorites (`favorites`); every change sets `changed`, and the host writes the file and
//! refreshes the menus when the window closes (or at once: `take_changed`). Nothing here
//! touches Windows' own Favorites folder.

use super::favorites::Favorites;
use crate::dialog::{self, TitleButtons};
use crate::fb::{Framebuffer, Rect};
use crate::kit::{Effect, Form, Key, Mods, Press};
use crate::scroll::ScrollBar;
use crate::text::Fonts;
use crate::theme::{Era, Theme, rgb};
use crate::window::{self, TitleButton};

pub const TITLE: &str = "Organize Favorites";
const WIDTH: i32 = 420;
const MARGIN: i32 = 11;
const ROW_H: i32 = 16;
const VISIBLE: usize = 14;
const LIST: Rect = Rect::new(MARGIN, 34, 272, 4 + VISIBLE as i32 * ROW_H);
const BUTTON_X: i32 = LIST.right() + 10;
const BUTTON_W: i32 = WIDTH - BUTTON_X - MARGIN;
const BUTTON_H: i32 = 23;

/// A row of the list: a folder, or a favorite (its folder's place, `None` the menu's own, and
/// its place in that list).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    Folder(usize),
    Item(Option<usize>, usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    TitleClose,
    List,
    Row(usize),
    ScrollUp,
    ScrollDown,
    ScrollPageUp,
    ScrollPageDown,
    ScrollThumb,
    CreateFolder,
    Rename,
    Delete,
    MoveUp,
    MoveDown,
    Close,
}

const BUTTONS: [(Part, &str); 6] = [
    (Part::CreateFolder, "Create &Folder"),
    (Part::Rename, "&Rename"),
    (Part::Delete, "&Delete"),
    (Part::MoveUp, "Move &Up"),
    (Part::MoveDown, "Move &Down"),
    (Part::Close, "&Close"),
];

/// The window.
#[derive(Clone, Debug)]
pub struct OrganizeWindow {
    pub era: Era,
    pub favorites: Favorites,
    changed: bool,
    sel: usize,
    top: usize,
    focus: Part,
    pressed: Option<Part>,
    active: bool,
    keys: bool,
    /// Renaming or naming a new folder: the words being typed (`None`: not editing).
    editing: Option<String>,
    creating: bool,
}

impl OrganizeWindow {
    pub fn new(era: Era, favorites: Favorites) -> OrganizeWindow {
        OrganizeWindow {
            era,
            favorites,
            changed: false,
            sel: 0,
            top: 0,
            focus: Part::List,
            pressed: None,
            active: true,
            keys: era.always_shows_keys(),
            editing: None,
            creating: false,
        }
    }

    /// The rows in the list's order.
    pub fn rows(&self) -> Vec<Row> {
        let mut rows: Vec<Row> = (0..self.favorites.items.len()).map(|i| Row::Item(None, i)).collect();
        for (f, folder) in self.favorites.folders.iter().enumerate() {
            rows.push(Row::Folder(f));
            rows.extend((0..folder.items.len()).map(|i| Row::Item(Some(f), i)));
        }
        rows
    }

    pub fn label(&self, row: Row) -> String {
        match row {
            Row::Folder(f) => self.favorites.folders.get(f).map_or_else(String::new, |folder| folder.name.clone()),
            Row::Item(None, i) => self.favorites.items.get(i).map_or_else(String::new, |item| item.title.clone()),
            Row::Item(Some(f), i) => self
                .favorites
                .folders
                .get(f)
                .and_then(|folder| folder.items.get(i))
                .map_or_else(String::new, |item| item.title.clone()),
        }
    }

    pub fn selected(&self) -> Option<Row> {
        self.rows().get(self.sel).copied()
    }

    /// Whether anything changed since the host last took it.
    pub fn take_changed(&mut self) -> bool {
        std::mem::take(&mut self.changed)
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

    /// Create Folder / Rename: typing begins (the new folder is made when the name is given).
    pub fn begin_edit(&mut self, creating: bool) {
        self.creating = creating;
        self.editing = Some(if creating {
            "New Folder".to_string()
        } else {
            self.selected().map_or_else(String::new, |row| self.label(row))
        });
        self.focus = Part::List;
    }

    pub fn editing(&self) -> Option<&str> {
        self.editing.as_deref()
    }

    /// Enter while editing: the name is taken (an empty or taken folder name changes nothing).
    pub fn commit_edit(&mut self) -> bool {
        let Some(name) = self.editing.take() else { return false };
        let done = if self.creating {
            if self.favorites.add_folder(&name) {
                let rows = self.rows();
                if let Some(at) = rows.iter().rposition(|r| matches!(r, Row::Folder(_))) {
                    self.select(at);
                }
                true
            } else {
                false
            }
        } else {
            match self.selected() {
                Some(Row::Folder(f)) => {
                    let old = self.favorites.folders[f].name.clone();
                    self.favorites.rename_folder(&old, &name)
                }
                Some(Row::Item(folder, i)) => {
                    let (folder_name, url) = match folder {
                        None => (None, self.favorites.items[i].url.clone()),
                        Some(f) => (Some(self.favorites.folders[f].name.clone()), self.favorites.folders[f].items[i].url.clone()),
                    };
                    self.favorites.rename(folder_name.as_deref(), &url, &name)
                }
                None => false,
            }
        };
        self.changed |= done;
        done
    }

    /// Delete: the selected favorite, or the selected folder with its favorites.
    pub fn delete_selected(&mut self) -> bool {
        let done = match self.selected() {
            Some(Row::Folder(f)) => {
                let name = self.favorites.folders[f].name.clone();
                self.favorites.remove_folder(&name)
            }
            Some(Row::Item(None, i)) => {
                let url = self.favorites.items[i].url.clone();
                self.favorites.remove(None, &url)
            }
            Some(Row::Item(Some(f), i)) => {
                let (name, url) = (self.favorites.folders[f].name.clone(), self.favorites.folders[f].items[i].url.clone());
                self.favorites.remove(Some(&name), &url)
            }
            None => false,
        };
        if done {
            self.changed = true;
            let sel = self.sel;
            self.select(sel);
        }
        done
    }

    /// Move Up/Down: the selected favorite among its own list, a folder among the folders.
    pub fn move_selected(&mut self, down: bool) -> bool {
        let delta: i32 = if down { 1 } else { -1 };
        let done = match self.selected() {
            Some(Row::Folder(f)) => {
                let to = f as i32 + delta;
                if to < 0 || to as usize >= self.favorites.folders.len() {
                    false
                } else {
                    self.favorites.folders.swap(f, to as usize);
                    true
                }
            }
            Some(Row::Item(folder, i)) => {
                let items = match folder {
                    None => &mut self.favorites.items,
                    Some(f) => &mut self.favorites.folders[f].items,
                };
                let to = i as i32 + delta;
                if to < 0 || to as usize >= items.len() {
                    false
                } else {
                    items.swap(i, to as usize);
                    true
                }
            }
            None => false,
        };
        if done {
            self.changed = true;
            let sel = self.sel as i32 + delta;
            self.select(sel.max(0) as usize);
        }
        done
    }

    fn can_move(&self, down: bool) -> bool {
        match self.selected() {
            Some(Row::Folder(f)) => {
                if down { f + 1 < self.favorites.folders.len() } else { f > 0 }
            }
            Some(Row::Item(folder, i)) => {
                let n = match folder {
                    None => self.favorites.items.len(),
                    Some(f) => self.favorites.folders[f].items.len(),
                };
                if down { i + 1 < n } else { i > 0 }
            }
            None => false,
        }
    }
}

impl Form for OrganizeWindow {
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
        fb.frame(LIST, c.shadow, c.highlight);
        fb.frame(LIST.inset(1, 1, 1, 1), c.dark_shadow, c.light);
        let inside = LIST.inset(2, 2, 2, 2);
        let w = inside.w - if self.scroll().is_some() { 16 } else { 0 };
        let mut rows_fb = Framebuffer::new(w, inside.h, rgb(0xFFFFFF));
        let rows = self.rows();
        if rows.is_empty() {
            font.draw(&mut rows_fb, 4, 2, "(No favorites)", c.shadow);
        }
        for (k, &row) in rows.iter().enumerate().skip(self.top).take(VISIBLE) {
            let y = (k - self.top) as i32 * ROW_H;
            let selected = k == self.sel && self.focus == Part::List && self.active;
            if selected {
                rows_fb.fill(Rect::new(0, y, w, ROW_H), c.menu_highlight);
            }
            let depth = match row {
                Row::Item(Some(_), _) => 18,
                _ => 4,
            };
            // A folder's mark, drawn by code: a small folder shape.
            if matches!(row, Row::Folder(_)) {
                rows_fb.fill(Rect::new(depth, y + 5, 13, 8), rgb(0xF2D06B));
                rows_fb.fill(Rect::new(depth, y + 3, 6, 3), rgb(0xF2D06B));
                rows_fb.frame(Rect::new(depth, y + 3, 13, 10), rgb(0x8A6D1F), rgb(0x8A6D1F));
            }
            let text_x = depth + if matches!(row, Row::Folder(_)) { 17 } else { 0 };
            let label = if k == self.sel {
                self.editing.clone().unwrap_or_else(|| self.label(row))
            } else {
                self.label(row)
            };
            font.draw(&mut rows_fb, text_x, y + 2, &label, if selected { c.menu_highlight_text } else { c.text });
            if k == self.sel && self.editing.is_some() {
                let caret = text_x + font.measure(&label) + 1;
                rows_fb.vline(caret.min(w - 2), y + 2, 12, if selected { c.menu_highlight_text } else { c.text });
            }
        }
        fb.blit(&rows_fb, inside.x, inside.y);
        if let Some(scroll) = self.scroll() {
            scroll.paint(fb, c, self.top, held(Part::ScrollUp), held(Part::ScrollDown));
        }
        for (part, label) in BUTTONS {
            let Some(r) = self.rect(part) else { continue };
            let focused = self.focus == part && self.keys && self.active;
            dialog::push_button(fb, theme, font, r, label, part == Part::Close && self.focus == Part::List, held(part), focused, self.enabled(part), self.keys);
        }
    }

    fn rect(&self, part: Part) -> Option<Rect> {
        let scroll = self.scroll().map(|s| s.rects(self.top));
        Some(match part {
            Part::TitleClose => window::title_button_rect(WIDTH, TitleButton::Close),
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
        [Part::TitleClose, Part::CreateFolder, Part::Rename, Part::Delete, Part::MoveUp, Part::MoveDown, Part::Close]
            .into_iter()
            .chain([Part::ScrollUp, Part::ScrollDown, Part::ScrollThumb, Part::ScrollPageUp, Part::ScrollPageDown])
            .chain((self.top..(self.top + VISIBLE).min(self.rows().len())).map(Part::Row))
            .chain([Part::List])
            .find(|&p| self.rect(p).is_some_and(|r| r.contains(x, y)))
    }

    fn enabled(&self, part: Part) -> bool {
        match part {
            Part::Rename | Part::Delete => self.selected().is_some(),
            Part::MoveUp => self.can_move(false),
            Part::MoveDown => self.can_move(true),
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
                self.select(i);
            }
            Part::TitleClose | Part::ScrollUp | Part::ScrollDown | Part::ScrollPageUp | Part::ScrollPageDown | Part::ScrollThumb => {}
            p => self.focus = p,
        }
    }
    fn tab_stops(&self) -> Vec<Part> {
        let mut stops = vec![Part::List];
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
        Part::Close
    }
    fn escape(&self) -> Part {
        Part::Close
    }

    fn key(&mut self, key: Key, _mods: Mods) -> Option<Vec<Effect<Part>>> {
        if self.editing.is_some() {
            return Some(match key {
                Key::Enter => {
                    self.commit_edit();
                    Vec::new()
                }
                Key::Escape => {
                    self.editing = None;
                    Vec::new()
                }
                Key::Other(0x08) => {
                    if let Some(text) = &mut self.editing {
                        text.pop();
                    }
                    Vec::new()
                }
                _ => Vec::new(),
            });
        }
        if self.focus != Part::List {
            return None;
        }
        let last = self.rows().len().saturating_sub(1);
        match key {
            Key::Up => self.select(self.sel.saturating_sub(1)),
            Key::Down => self.select((self.sel + 1).min(last)),
            Key::Home => self.select(0),
            Key::End => self.select(last),
            Key::PageUp => self.select(self.sel.saturating_sub(VISIBLE - 1)),
            Key::PageDown => self.select((self.sel + VISIBLE - 1).min(last)),
            Key::Delete => {
                self.delete_selected();
            }
            Key::Other(0x72) => self.begin_edit(false), // F2 renames, as Explorer's did
            _ => return None,
        }
        Some(Vec::new())
    }

    fn typed(&mut self, ch: char) -> Vec<Effect<Part>> {
        if let Some(text) = &mut self.editing
            && !ch.is_control()
        {
            text.push(ch);
        }
        Vec::new()
    }

    fn access(&mut self, ch: char) -> Vec<Effect<Part>> {
        let part = match ch.to_ascii_lowercase() {
            'f' => Part::CreateFolder,
            'r' => Part::Rename,
            'd' => Part::Delete,
            'u' => Part::MoveUp,
            'w' => Part::MoveDown,
            'c' => Part::Close,
            _ => return Vec::new(),
        };
        if self.enabled(part) { vec![Effect::Activate(part)] } else { Vec::new() }
    }

    fn space(&mut self) -> Vec<Effect<Part>> {
        match self.focus {
            Part::List => Vec::new(),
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
                self.select(i);
                Press::Done
            }
            Some(Part::List) => {
                self.focus = Part::List;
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
            // The window's own buttons act here; Close and the title box go to the host.
            Part::CreateFolder => {
                self.begin_edit(true);
                Vec::new()
            }
            Part::Rename => {
                self.begin_edit(false);
                Vec::new()
            }
            Part::Delete => {
                self.delete_selected();
                Vec::new()
            }
            Part::MoveUp => {
                self.move_selected(false);
                Vec::new()
            }
            Part::MoveDown => {
                self.move_selected(true);
                Vec::new()
            }
            p => vec![Effect::Activate(p)],
        }
    }

    fn double_click(&mut self, x: i32, y: i32) -> Option<Vec<Effect<Part>>> {
        // A double click on a row renames it, as IE's Organize window let it.
        if let Some(Part::Row(i)) = self.hit(x, y) {
            self.select(i);
            self.begin_edit(false);
            return Some(Vec::new());
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn organizing_renames_deletes_moves_and_makes_folders() {
        let mut w = OrganizeWindow::new(Era::Win2000, Favorites::defaults());
        let rows = w.rows();
        assert_eq!(w.label(rows[0]), "Microsoft");
        assert!(rows.iter().any(|r| matches!(r, Row::Folder(_))), "the Links folder is a row");
        // Rename the first favorite by typing.
        w.begin_edit(false);
        assert_eq!(w.editing(), Some("Microsoft"));
        for _ in 0..9 {
            w.key(Key::Other(0x08), Mods::default());
        }
        for ch in "MS".chars() {
            w.typed(ch);
        }
        w.key(Key::Enter, Mods::default());
        assert_eq!(w.favorites.items[0].title, "MS");
        assert!(w.take_changed());
        assert!(!w.take_changed(), "taken once");
        // Move it down, then delete it.
        assert!(w.move_selected(true));
        assert_eq!(w.favorites.items[1].title, "MS");
        assert!(w.delete_selected());
        assert!(!w.favorites.items.iter().any(|i| i.title == "MS"));
        // A new folder, named; a taken name is refused.
        w.begin_edit(true);
        w.key(Key::Enter, Mods::default());
        assert!(w.favorites.folder("New Folder").is_some());
        w.begin_edit(true);
        assert!(!w.commit_edit(), "the same name again");
        // Deleting the folder takes its favorites with it.
        let links = w.rows().iter().position(|r| matches!(r, Row::Folder(_))).unwrap();
        w.select(links);
        assert!(w.delete_selected());
        assert!(w.favorites.links().is_empty() || w.favorites.folder("Links").is_none());
        // Buttons enable as the selection allows.
        let empty = OrganizeWindow::new(Era::Win98, Favorites::default());
        assert!(!empty.enabled(Part::Delete) && empty.enabled(Part::CreateFolder));
    }
}
