//! Notepad's window: 98's frame and menu bar, the edit area (a client edge around white, the text one
//! pixel in), its scroll bars (with Word Wrap off both always shown, grey and without a thumb while
//! everything fits; with Word Wrap on only the vertical one), the text in Fixedsys, the caret (2
//! pixels wide, a cell tall, inverted), the selection (navy behind white letters, whole cells, a line
//! break inside it not painted), and every key and click of the edit box.
//!
//! Partial repaints (the shared host's `take_dirty`/`paint_part`, which Paint brought): after a key
//! or a click only the rows that changed, the caret's old and new rows, and the scroll bars when
//! they moved are painted again; a scroll paints the text area.

use crate::fb::{Framebuffer, Icon, Rect};
use crate::kit::{self, Button, Effect, Form, Key, Mods, Pointer, Press};
use crate::paint::{Menu, MenuEntry};
use crate::text::Fonts;
use crate::theme::{Era, Theme};
use crate::window::{self, TitleButton, TitleLook};

use super::encoding::{self, Format, Unfaithful};
use super::find::Search;
use super::menus::{self, Command};
use super::text::{self, History, Kind, Pos, Text, Widths, end_of};
use super::{CELL_H, CELL_W, Edition};

/// Rectangles meeting and holding each other.
trait Meet {
    fn intersect(&self, o: Rect) -> Rect;
    fn contains_rect(&self, o: Rect) -> bool;
}

impl Meet for Rect {
    fn intersect(&self, o: Rect) -> Rect {
        let (x, y) = (self.x.max(o.x), self.y.max(o.y));
        let (r, b) = (self.right().min(o.right()), self.bottom().min(o.bottom()));
        Rect::new(x, y, (r - x).max(0), (b - y).max(0))
    }
    fn contains_rect(&self, o: Rect) -> bool {
        o.x >= self.x && o.y >= self.y && o.right() <= self.right() && o.bottom() <= self.bottom()
    }
}

/// 98's first window (Windows' default size on an 800 x 600 screen).
pub const FIRST_WINDOW: (i32, i32) = (600, 411);
/// The smallest window Windows lets one drag it to (PROVISIONAL).
pub const MIN_SIZE: (i32, i32) = (120, 100);
/// A scroll bar's width.
const BAR: i32 = 16;
/// XP's themed scroll bars are 17 wide (`winxp-truecolor-notepad-first-start-window`).
const XP_BAR: i32 = 17;
/// The rows the wheel scrolls per notch (Windows' default).
const WHEEL_ROWS: i64 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    H,
    V,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrollPart {
    Back,
    Forward,
    PageBack,
    PageForward,
    Thumb,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Icon,
    Minimize,
    Maximize,
    Close,
    Menu(usize),
    TitleMenu,
    KeyMenu,
    /// A command for the Windows side (files, Find, About, Time/Date) or the window itself.
    Ask(Command),
    Text,
    Scroll(Axis, ScrollPart),
}

/// Where the window's parts are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Layout {
    /// The edit area with its client edge.
    pub edit: Rect,
    /// Where text shows (white, inside the edge, beside the bars).
    pub area: Rect,
    pub vbar: Rect,
    pub hbar: Option<Rect>,
    pub corner: Option<Rect>,
    /// A width unit's pixels and a row's height: Fixedsys' cell (8 x 15), or 1 and the letters'
    /// height in an embedded editor of proportional letters.
    pub cell: (i32, i32),
    /// The scroll bars' width.
    pub bar: i32,
}

impl Layout {
    pub fn new(size: (i32, i32), maximized: bool, wrap: bool) -> Layout {
        Layout::with_status(size, maximized, wrap, 0, BAR)
    }

    /// `new` with a status bar `status` rows high under the edit box (XP's View > Status Bar).
    /// `bar`: the scroll bars' width (16; XP's themed ones 17).
    pub fn with_status(size: (i32, i32), maximized: bool, wrap: bool, status: i32, bar: i32) -> Layout {
        let f = window::sizable_border(maximized);
        let top = f + window::CLIENT_Y_WITH_MENU - window::FRAME;
        let edit = Rect::new(f, top, (size.0 - 2 * f).max(4), (size.1 - f - top - status).max(4));
        Layout::in_box_with(edit, wrap, bar)
    }

    /// The edit box `edit` (its client edge included) laid out: what an embedding form gives.
    pub fn in_box(edit: Rect, wrap: bool) -> Layout {
        Layout::in_box_with(edit, wrap, BAR)
    }

    /// `in_box` with scroll bars `bar` wide.
    pub fn in_box_with(edit: Rect, wrap: bool, bar: i32) -> Layout {
        let inner = edit.inset(2, 2, 2, 2);
        let low = if wrap { 0 } else { bar };
        let vbar = Rect::new(inner.right() - bar, inner.y, bar, (inner.h - low).max(0));
        let hbar = (!wrap).then(|| Rect::new(inner.x, inner.bottom() - bar, (inner.w - bar).max(0), bar));
        let corner = (!wrap).then(|| Rect::new(inner.right() - bar, inner.bottom() - bar, bar, bar));
        let area = Rect::new(inner.x, inner.y, (inner.w - bar).max(0), (inner.h - low).max(0));
        Layout { edit, area, vbar, hbar, corner, cell: (CELL_W, CELL_H), bar }
    }

    /// A page of rows: the edit box's count of whole lines in its text rectangle, a pixel in at the
    /// top and the bottom (22 in 98's first window, 23 with Word Wrap: the scroll thumbs of
    /// `size-49152` and `many-lines-wrap-on-2`). Only these rows show; the place below stays white.
    pub fn page_rows(&self) -> usize {
        ((self.area.h - 2) / self.cell.1.max(1)).max(1) as usize
    }

    /// Cells across (Word Wrap's width).
    pub fn cells(&self) -> usize {
        ((self.area.w - 1) / self.cell.0.max(1)).max(1) as usize
    }

    /// The first cell's top left corner.
    pub fn origin(&self) -> (i32, i32) {
        (self.area.x + 1, self.area.y + 1)
    }
}

/// A scroll bar's thumb (Windows' rule, as Paint's: track x page / total, rounded, at least 8).
fn thumb(track: Rect, axis: Axis, total: i64, page: i64, pos: i64) -> Rect {
    let len_track = i64::from(if axis == Axis::H { track.w } else { track.h });
    let len = ((len_track * page + total / 2) / total.max(1)).max(8).min(len_track);
    let range = (total - page).max(1);
    let at = ((len_track - len) * pos.min(range) + range / 2) / range;
    match axis {
        Axis::H => Rect::new(track.x + at as i32, track.y, len as i32, track.h),
        Axis::V => Rect::new(track.x, track.y + at as i32, track.w, len as i32),
    }
}

#[derive(Clone, Debug, Default)]
struct Titles {
    rects: Vec<Rect>,
    hot: Option<usize>,
    chosen: Option<usize>,
    open: bool,
    keyboard: bool,
    keys: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Drag {
    /// Selecting with the mouse; the pointer's last place (for the scroll beyond the edge).
    Select(i32, i32),
    /// A scroll thumb: where it was grabbed and the scroll then.
    Thumb(Axis, i32, i64),
}

/// The time for Time/Date (F5), from the Windows side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Now {
    pub hour: u32,
    pub minute: u32,
    pub day: u32,
    pub month: u32,
    pub year: u32,
}

/// 98's Time/Date: "8:27 PM 12/1/26" (its short time, a space, its short date: `time-date`).
pub fn time_date(now: Now) -> String {
    time_date_in(Edition::Win98, now)
}

/// Time/Date as `edition` wrote it: 95 and 98 "8:27 PM 12/1/26", 2000 and XP with the whole year,
/// "8:39 PM 12/1/2026" (2000's `time-date`; XP's not captured, its short date the same as 2000's).
pub fn time_date_in(edition: Edition, now: Now) -> String {
    let h12 = match now.hour % 12 {
        0 => 12,
        h => h,
    };
    let ampm = if now.hour < 12 { "AM" } else { "PM" };
    if edition.lucida() {
        format!("{h12}:{:02} {ampm} {}/{}/{}", now.minute, now.month, now.day, now.year)
    } else {
        format!("{h12}:{:02} {ampm} {}/{}/{:02}", now.minute, now.month, now.day, now.year % 100)
    }
}

/// XP's status bar's height under the edit box (`status-bar`).
pub const STATUS_H: i32 = 23;

/// The plain message a command shown but not built opens (Page Setup, Print, Help Topics, Font).
pub fn not_yet(c: Command, edition: Edition) -> String {
    let name: String = c.label(edition).split('\t').next().unwrap_or("").replace("...", "").replace('&', "");
    format!("{name} is not available in Bevel95's Notepad yet.")
}

pub struct NotepadWindow {
    pub era: Era,
    /// Which Windows' Notepad this is (the look; XP's under the XP style: `set_look`).
    pub edition: Edition,
    /// XP's View > Status Bar (shown only while Word Wrap is off, as XP's).
    pub status_bar: bool,
    /// Whether the clipboard holds text (the Windows side tells it before a menu opens).
    pub clipboard_has_text: bool,
    pub text: Text,
    pub format: Format,
    /// Why the file is read-only (its bytes would not come back exactly), if it is.
    pub read_only: Option<Unfaithful>,
    /// The file's whole path, when the text has one.
    pub path: Option<String>,
    pub history: History,
    saved_at: u64,
    caret: Pos,
    anchor: Pos,
    /// The caret stands at the end of a wrapped row, not at the start of the next (the same place).
    at_row_end: bool,
    /// The cell Up and Down keep to.
    goal: Option<usize>,
    /// The first row shown: a line and which of its rows.
    top: (usize, u32),
    /// Cells scrolled to the left (Word Wrap off).
    left: usize,
    pub wrap: bool,
    size: (i32, i32),
    maximized: bool,
    active: bool,
    layout: Layout,
    titles: Titles,
    icon: Icon,
    title: String,
    pressed: Option<Part>,
    caret_on: bool,
    shift_click: bool,
    drag: Option<Drag>,
    /// The parts to paint again after this event (`None`: the whole window).
    dirty: Option<Vec<Rect>>,
    copy: Option<String>,
    pub last_search: Search,
    /// A file is being read: nothing can be typed meanwhile.
    pub reading: bool,
    /// Hosted in another form (Outlook Express's New Message window): the edit box's place there.
    /// Then only the edit box is laid out, painted and hit, Word Wrap is always on, and only the
    /// edit box's own commands are carried out (`embed`).
    embedded: Option<Rect>,
    /// The text cannot be changed (`lock`).
    locked: bool,
}

impl NotepadWindow {
    pub fn new(era: Era, icon: Icon) -> NotepadWindow {
        let mut w = NotepadWindow {
            era,
            edition: Edition::of(era, false),
            status_bar: false,
            clipboard_has_text: true,
            text: Text::default(),
            format: Format::NEW,
            read_only: None,
            path: None,
            history: History::default(),
            saved_at: 0,
            caret: Pos::default(),
            anchor: Pos::default(),
            at_row_end: false,
            goal: None,
            top: (0, 0),
            left: 0,
            wrap: false,
            size: FIRST_WINDOW,
            maximized: false,
            active: true,
            layout: Layout::default(),
            titles: Titles::default(),
            icon,
            title: String::new(),
            pressed: None,
            caret_on: true,
            shift_click: false,
            drag: None,
            dirty: None,
            copy: None,
            last_search: Search { down: true, ..Search::default() },
            reading: false,
            embedded: None,
            locked: false,
        };
        w.retitle();
        w.relayout();
        w
    }

    pub fn set_size(&mut self, size: (i32, i32), maximized: bool) {
        self.size = (size.0.max(MIN_SIZE.0), size.1.max(MIN_SIZE.1));
        self.maximized = maximized;
        self.relayout();
    }

    pub fn set_era(&mut self, era: Era) {
        self.set_look(era, false);
    }

    /// The look `era`, `xp` under XP's style: which Windows' Notepad shows (its menus, letters and
    /// rows).
    pub fn set_look(&mut self, era: Era, xp: bool) {
        self.era = era;
        let edition = Edition::of(era, xp);
        if edition != self.edition {
            if self.embedded.is_none() {
                self.icon = super::window_icon_in(era, 16);
            }
            self.edition = edition;
            self.leave_menus();
            self.relayout();
        }
    }

    /// Whether XP's status bar shows (View > Status Bar ticked, Word Wrap off: XP's rule).
    pub fn status_shown(&self) -> bool {
        self.edition == Edition::WinXp && self.status_bar && !self.wrap && self.embedded.is_none()
    }

    /// The status bar's place (XP), if it shows.
    pub fn status_rect(&self) -> Option<Rect> {
        self.status_shown().then(|| {
            let f = window::sizable_border(self.maximized);
            Rect::new(f, self.layout.edit.bottom(), self.size.0 - 2 * f, STATUS_H)
        })
    }

    /// XP's status bar's words: "   Ln 3, Col 11  " (its string 37), the caret's line and column (one
    /// from the start of the line, a tab counting as one: XP's, PROVISIONAL).
    pub fn status_words(&self) -> String {
        let line = self.caret.line + 1;
        let col = self.text.line(self.caret.line)[..self.caret.byte].chars().count() + 1;
        format!("   Ln {line}, Col {col}  ")
    }

    pub fn layout_now(&self) -> Layout {
        self.layout
    }

    /// Notepad's edit box as a part of another form: in `edit` (its client edge included), its
    /// widths counted in `unit` (`Widths::Letters`: the look's letters), wrapped at its width.
    pub fn embed(&mut self, edit: Rect, unit: Widths) {
        let new_unit = match (&unit, self.text.unit()) {
            (Widths::Cells, Widths::Cells) => false,
            (Widths::Letters(a), Widths::Letters(b)) => a != b,
            _ => true,
        };
        if new_unit {
            self.text.set_unit(unit);
        }
        self.embedded = Some(edit);
        self.wrap = true;
        self.left = 0;
        self.relayout();
        self.show_caret();
    }

    /// The edit box's own place and parts.
    pub fn editor_rects(&self) -> Layout {
        self.layout
    }

    /// The whole text, its lines joined by "\n".
    pub fn whole_text(&self) -> String {
        self.text.lines().collect::<Vec<_>>().join("\n")
    }

    /// Puts `s` in place of the whole text as a new document (nothing to Undo), the caret at `caret`.
    pub fn set_whole_text(&mut self, s: &str, caret_at_end: bool) {
        let lines = encoding::lines_of(s);
        let mut t = Text::new(lines);
        t.set_unit(self.text.unit().clone());
        self.replace_document(t, Format::NEW, None, None);
        if caret_at_end {
            let e = self.text.end();
            self.select(e, e);
        }
        self.saved_at = self.history.changes;
    }

    /// The text is as it is to be kept (a draft was saved): `modified` is false until it changes.
    pub fn mark_saved(&mut self) {
        self.saved_at = self.history.changes;
        self.history.close();
    }

    /// A width unit's pixels and a row's height (Fixedsys' cell, or 1 and the letters' height).
    fn unit_px(&self) -> (i32, i32) {
        match self.text.unit() {
            Widths::Cells => (CELL_W, self.edition.cell_h()),
            Widths::Letters(f) => (1, f.height),
        }
    }

    fn relayout(&mut self) {
        self.layout = match self.embedded {
            Some(edit) => Layout::in_box(edit, true),
            None => Layout::with_status(self.size, self.maximized, self.wrap, if self.status_shown() { STATUS_H } else { 0 }, if self.edition == Edition::WinXp { XP_BAR } else { BAR }),
        };
        self.layout.cell = self.unit_px();
        self.text.set_wrap(self.wrap.then(|| self.layout.cells()));
        self.text.measure_shown(self.top.0, self.layout.page_rows());
        self.fix_top();
        self.fix_left();
        self.dirty = None;
    }

    // The text's name and state.

    /// The name the title shows: the file's name without its extension, or "Untitled" (98's).
    pub fn name(&self) -> String {
        match &self.path {
            None => "Untitled".into(),
            Some(p) => {
                let file = p.rsplit(['\\', '/']).next().unwrap_or(p);
                match file.rfind('.') {
                    Some(dot) if dot > 0 => file[..dot].to_string(),
                    _ => file.to_string(),
                }
            }
        }
    }

    fn retitle(&mut self) {
        self.title = if self.reading { format!("{} - Notepad (reading...)", self.name()) } else { format!("{} - Notepad", self.name()) };
    }

    /// Whether the text changed since it was new, opened or saved.
    pub fn modified(&self) -> bool {
        self.history.changes != self.saved_at
    }

    /// 98's question: "The text in the Untitled file has changed." (a named file by its whole path).
    pub fn save_question(&self) -> String {
        let name = self.path.clone().unwrap_or_else(|| "Untitled".into());
        format!("The text in the {name} file has changed.\n\nDo you want to save the changes?")
    }

    /// A new, empty text (File > New).
    pub fn new_text(&mut self) {
        self.replace_document(Text::default(), Format::NEW, None, None);
    }

    /// A file read (its lines, format and whether it is read-only) is now the text.
    pub fn opened(&mut self, decoded: encoding::Decoded, path: &str) {
        let read_only = decoded.unfaithful;
        self.replace_document(Text::new(decoded.lines), decoded.format, read_only, Some(path.to_string()));
    }

    fn replace_document(&mut self, text: Text, format: Format, read_only: Option<Unfaithful>, path: Option<String>) {
        self.text = text;
        self.format = format;
        self.read_only = read_only;
        self.path = path;
        self.history.clear();
        self.saved_at = self.history.changes;
        self.caret = Pos::default();
        self.anchor = Pos::default();
        self.at_row_end = false;
        self.goal = None;
        self.top = (0, 0);
        self.left = 0;
        self.reading = false;
        self.retitle();
        self.relayout();
    }

    /// The text was saved to `path` in `format`.
    pub fn saved_as(&mut self, path: &str, format: Format) {
        self.saved_revision_as(path, format, self.history.changes);
    }

    /// The text's revision now (every change, undone and redone, counts): taken with the bytes a
    /// save writes (`saved_revision_as`).
    pub fn revision(&self) -> u64 {
        self.history.changes
    }

    /// The text as it was at `revision` was saved to `path` in `format`: only that revision counts
    /// as saved; a change made while the save ran keeps the text marked changed (an outside review
    /// of 2026-12-12, finding 11: the Replace window changed the text during a save, and the save
    /// marked the newer text saved).
    pub fn saved_revision_as(&mut self, path: &str, format: Format, revision: u64) {
        self.path = Some(path.to_string());
        self.format = format;
        self.read_only = None;
        self.saved_at = revision;
        self.history.close();
        self.retitle();
        self.dirty = None;
    }

    pub fn set_reading(&mut self, reading: bool) {
        self.reading = reading;
        self.retitle();
        self.dirty = None;
    }

    /// Whether the text may be changed (not while reading, not a read-only file).
    pub fn editable(&self) -> bool {
        !self.reading && self.read_only.is_none() && !self.locked
    }

    /// Shows its text without letting it change (an embedding form's received message): selecting,
    /// copying and scrolling stay.
    pub fn lock(&mut self) {
        self.locked = true;
    }

    // Selection.

    pub fn caret(&self) -> Pos {
        self.caret
    }

    pub fn selection(&self) -> (Pos, Pos) {
        if self.caret < self.anchor { (self.caret, self.anchor) } else { (self.anchor, self.caret) }
    }

    pub fn has_selection(&self) -> bool {
        self.caret != self.anchor
    }

    pub fn selected_text(&self) -> String {
        let (a, b) = self.selection();
        self.text.slice_text(a, b)
    }

    pub fn select(&mut self, a: Pos, b: Pos) {
        self.anchor = self.text.clamp(a);
        self.caret = self.text.clamp(b);
        self.at_row_end = false;
        self.goal = None;
        self.history.close();
        self.show_caret();
    }

    pub fn select_all(&mut self) {
        let end = self.text.end();
        self.select(Pos::default(), end);
    }

    // Changing the text.

    /// Replaces the selection by `lines` (one step of Undo of `kind`).
    fn put(&mut self, lines: Vec<String>, kind: Kind) -> bool {
        if !self.editable() {
            return false;
        }
        let (a, b) = self.selection();
        if a == b && lines == [""] {
            return false;
        }
        let removed = self.text.slice(a, b);
        let end = self.text.replace(a, b, &lines);
        self.history.record(a, removed, lines, kind);
        self.caret = end;
        self.anchor = end;
        self.at_row_end = false;
        self.goal = None;
        self.show_caret();
        true
    }

    /// Typed or pasted text (any line breaks).
    pub fn insert_text(&mut self, s: &str) -> bool {
        self.put(encoding::lines_of(s), Kind::Other)
    }

    /// A typed character: letters, Enter (a line break) and Tab.
    pub fn type_char(&mut self, ch: char) -> bool {
        let lines = match ch {
            '\r' | '\n' => vec![String::new(), String::new()],
            '\t' => vec!["\t".to_string()],
            c if c.is_control() => return false,
            c => vec![c.to_string()],
        };
        self.put(lines, Kind::Typing)
    }

    fn before(&self, p: Pos) -> Pos {
        if p.byte > 0 {
            let s = self.text.line(p.line);
            let c = s[..p.byte].chars().next_back().map_or(1, char::len_utf8);
            Pos::new(p.line, p.byte - c)
        } else if p.line > 0 {
            Pos::new(p.line - 1, self.text.line(p.line - 1).len())
        } else {
            p
        }
    }

    fn after(&self, p: Pos) -> Pos {
        let s = self.text.line(p.line);
        if p.byte < s.len() {
            let c = s[p.byte..].chars().next().map_or(1, char::len_utf8);
            Pos::new(p.line, p.byte + c)
        } else if p.line + 1 < self.text.line_count() {
            Pos::new(p.line + 1, 0)
        } else {
            p
        }
    }

    pub fn backspace(&mut self) -> bool {
        if !self.has_selection() {
            self.anchor = self.before(self.caret);
            return self.put(vec![String::new()], Kind::Backspace);
        }
        self.put(vec![String::new()], Kind::Other)
    }

    pub fn delete(&mut self) -> bool {
        if !self.has_selection() {
            self.anchor = self.after(self.caret);
            let done = self.put(vec![String::new()], Kind::Delete);
            if !done {
                self.anchor = self.caret;
            }
            return done;
        }
        self.put(vec![String::new()], Kind::Other)
    }

    pub fn undo(&mut self) -> bool {
        if !self.editable() {
            return false;
        }
        let Some(s) = self.history.take_undo() else { return false };
        let end = self.text.replace(s.at, end_of(s.at, &s.inserted), &s.removed);
        // What came back is selected (98's Undo selected the text it brought back).
        self.anchor = s.at;
        self.caret = end;
        self.at_row_end = false;
        self.show_caret();
        true
    }

    pub fn redo(&mut self) -> bool {
        if !self.editable() {
            return false;
        }
        let Some(s) = self.history.take_redo() else { return false };
        let end = self.text.replace(s.at, end_of(s.at, &s.removed), &s.inserted);
        self.anchor = s.at;
        self.caret = end;
        self.at_row_end = false;
        self.show_caret();
        true
    }

    /// Cut or Copy: the selection for the clipboard. Cut takes it away only once the clipboard holds
    /// it (an outside audit of 2026-12-03): it writes through the host's writer first
    /// (`edit::write_clipboard`); not written, nothing is taken away and nothing is said (the
    /// original Notepad's behaviour then is not known). Without a writer (the tests) the text is
    /// handed over as before (`Effect::Copy`).
    fn selection_to_clipboard(&mut self, cut: bool) -> Vec<Effect<Part>> {
        if !self.has_selection() || (cut && !self.editable()) {
            return Vec::new();
        }
        let text = self.selected_text();
        if cut {
            match crate::edit::write_clipboard(&text) {
                Some(true) => {
                    self.put(vec![String::new()], Kind::Other);
                    return Vec::new();
                }
                Some(false) => return Vec::new(),
                None => {}
            }
        }
        self.copy = Some(text);
        if cut {
            self.put(vec![String::new()], Kind::Other);
        }
        vec![Effect::Copy]
    }

    // Rows, cells, the caret's place.

    /// The row of `p` in its line (the last start at or before it; at a wrapped row's end, the row
    /// before when `end` says so) and that row's starts.
    fn row_in_line(&self, p: Pos, end: bool) -> (usize, Vec<usize>) {
        let starts = self.text.row_starts(p.line);
        let mut k = starts.iter().rposition(|&s| s <= p.byte).unwrap_or(0);
        if end && k > 0 && starts[k] == p.byte {
            k -= 1;
        }
        (k, starts)
    }

    fn row_end(&self, line: usize, starts: &[usize], k: usize) -> usize {
        starts.get(k + 1).copied().unwrap_or(self.text.line(line).len())
    }

    /// The caret's row from the text's top and its cell.
    fn caret_place(&self) -> (u64, usize) {
        let (k, starts) = self.row_in_line(self.caret, self.at_row_end);
        let row = self.text.rows_before(self.caret.line) + k as u64;
        let s = self.text.line(self.caret.line);
        (row, self.text.unit().width(&s[starts[k]..self.caret.byte]))
    }

    fn top_row(&self) -> u64 {
        self.text.rows_before(self.top.0) + u64::from(self.top.1)
    }

    fn max_top(&self) -> u64 {
        self.text.total_rows().saturating_sub(self.layout.page_rows() as u64)
    }

    fn set_top_row(&mut self, row: u64) {
        let row = row.min(self.max_top());
        let (line, sub) = self.text.line_at_row(row);
        self.top = (line, sub);
        self.text.measure_shown(line, self.layout.page_rows());
    }

    fn fix_top(&mut self) {
        let line = self.top.0.min(self.text.line_count() - 1);
        let sub = self.top.1.min(self.text.rows_of(line).saturating_sub(1));
        self.top = (line, sub);
        let row = self.top_row();
        if row > self.max_top() {
            self.set_top_row(self.max_top());
        }
    }

    /// The horizontal bar's whole: the widest line in cells (`long-line`'s thumb).
    fn content_cells(&self) -> usize {
        self.text.max_width().max(1)
    }

    fn max_left(&self) -> usize {
        if self.wrap { 0 } else { self.content_cells().saturating_sub(self.layout.cells()) }
    }

    fn fix_left(&mut self) {
        self.left = self.left.min(self.max_left());
    }

    /// Scrolls so the caret shows: by rows as little as needed; across, a third of the width past
    /// the edge (Windows' edit box).
    pub fn show_caret(&mut self) {
        let (row, cell) = self.caret_place();
        let page = self.layout.page_rows() as u64;
        let top = self.top_row();
        if row < top {
            self.set_top_row(row);
        } else if row >= top + page {
            self.set_top_row(row + 1 - page);
        }
        if !self.wrap {
            let w = self.layout.cells();
            if cell < self.left {
                self.left = cell.saturating_sub(w / 3);
            } else if cell > self.left + w {
                self.left = cell + w / 3 - w;
            }
            self.left = self.left.min(cell.max(self.max_left()));
        }
        self.text.measure_shown(self.top.0, self.layout.page_rows());
    }

    /// The place of the pointer at (x, y) (outside the area: the nearest row and cell).
    fn pos_at(&self, x: i32, y: i32) -> (Pos, bool) {
        let (ox, oy) = self.layout.origin();
        let (cw, rh) = self.unit_px();
        let dy = (y - oy).div_euclid(rh);
        let row = (self.top_row() as i64 + i64::from(dy)).clamp(0, self.text.total_rows().saturating_sub(1) as i64) as u64;
        let (line, k) = self.text.line_at_row(row);
        let starts = self.text.row_starts(line);
        let k = (k as usize).min(starts.len() - 1);
        let s = self.text.line(line);
        let (rs, re) = (starts[k], self.row_end(line, &starts, k));
        let px = (x - ox).max(0) + self.left as i32 * cw;
        let mut cell = 0usize;
        for (i, c) in s[rs..re].char_indices() {
            let next = self.text.unit().step(cell, c);
            if px < (cell + next) as i32 * cw / 2 {
                return (Pos::new(line, rs + i), false);
            }
            cell = next;
        }
        // Past the row's end: a wrapped row ends where the next begins.
        (Pos::new(line, re), k + 1 < starts.len())
    }

    // Moving the caret.

    fn go(&mut self, to: Pos, extend: bool, row_end: bool) {
        self.caret = to;
        if !extend {
            self.anchor = to;
        }
        self.at_row_end = row_end;
        self.history.close();
        self.show_caret();
    }

    fn word_left(&self, p: Pos) -> Pos {
        if p.byte == 0 {
            return self.before(p);
        }
        let s = self.text.line(p.line);
        let chars: Vec<(usize, char)> = s[..p.byte].char_indices().collect();
        let mut i = chars.len();
        while i > 0 && chars[i - 1].1.is_whitespace() {
            i -= 1;
        }
        while i > 0 && !chars[i - 1].1.is_whitespace() {
            i -= 1;
        }
        Pos::new(p.line, chars.get(i).map_or(0, |c| c.0))
    }

    fn word_right(&self, p: Pos) -> Pos {
        let s = self.text.line(p.line);
        if p.byte >= s.len() {
            return self.after(p);
        }
        let mut it = s[p.byte..].char_indices().peekable();
        let mut at = s.len() - p.byte;
        while let Some(&(_, c)) = it.peek() {
            if c.is_whitespace() {
                break;
            }
            it.next();
        }
        while let Some(&(i, c)) = it.peek() {
            if !c.is_whitespace() {
                at = i;
                break;
            }
            it.next();
        }
        if it.peek().is_none() {
            at = s.len() - p.byte;
        }
        Pos::new(p.line, p.byte + at)
    }

    /// The word at `p` (a run without spaces, or the run of spaces there).
    fn word_at(&self, p: Pos) -> (Pos, Pos) {
        let s = self.text.line(p.line);
        if s.is_empty() {
            return (p, p);
        }
        let at = if p.byte >= s.len() { self.before(p).byte } else { p.byte };
        let space = s[at..].chars().next().is_some_and(char::is_whitespace);
        let mut a = at;
        for (i, c) in s[..at].char_indices().rev() {
            if c.is_whitespace() != space {
                break;
            }
            a = i;
        }
        let mut b = s.len();
        for (i, c) in s[at..].char_indices() {
            if c.is_whitespace() != space {
                b = at + i;
                break;
            }
        }
        (Pos::new(p.line, a), Pos::new(p.line, b))
    }

    /// Up or Down `n` rows, keeping the goal cell.
    fn vertical(&mut self, n: i64, extend: bool) {
        let (row, cell) = self.caret_place();
        let goal = *self.goal.get_or_insert(cell);
        let total = self.text.total_rows() as i64;
        let to = (row as i64 + n).clamp(0, total - 1) as u64;
        let (line, k) = self.text.line_at_row(to);
        let starts = self.text.row_starts(line);
        let k = (k as usize).min(starts.len() - 1);
        let s = self.text.line(line);
        let (rs, re) = (starts[k], self.row_end(line, &starts, k));
        let mut byte = re;
        let mut c = 0;
        for (i, ch) in s[rs..re].char_indices() {
            let next = self.text.unit().step(c, ch);
            if goal < next && goal.abs_diff(c) <= goal.abs_diff(next) {
                byte = rs + i;
                break;
            }
            if next > goal {
                byte = rs + i + ch.len_utf8();
                break;
            }
            c = next;
        }
        // A goal past a wrapped row's letters stops at the row's end as End does: after its
        // hanging space, at the byte where the next row starts, kept on this row by `at_row_end`
        // (the edit control's soft break; `up_and_down_stop_at_a_hanging_spaces_row_end`).
        let row_end = byte == re && k + 1 < starts.len();
        self.caret = Pos::new(line, byte);
        if !extend {
            self.anchor = self.caret;
        }
        self.at_row_end = row_end;
        self.history.close();
        self.goal = Some(goal);
        self.show_caret();
    }

    /// A key of the edit box. True: it was one.
    fn edit_key(&mut self, key: Key, mods: Mods) -> Option<Vec<Effect<Part>>> {
        let ext = mods.shift;
        let keep_goal = matches!(key, Key::Up | Key::Down | Key::PageUp | Key::PageDown);
        if !keep_goal {
            self.goal = None;
        }
        match key {
            Key::Left if mods.ctrl => {
                let to = self.word_left(self.caret);
                self.go(to, ext, false);
            }
            Key::Right if mods.ctrl => {
                let to = self.word_right(self.caret);
                self.go(to, ext, false);
            }
            Key::Left => {
                let (a, _) = self.selection();
                let to = if self.has_selection() && !ext { a } else { self.before(self.caret) };
                self.go(to, ext, false);
            }
            Key::Right => {
                let (_, b) = self.selection();
                let to = if self.has_selection() && !ext { b } else { self.after(self.caret) };
                self.go(to, ext, false);
            }
            Key::Up => self.vertical(-1, ext),
            Key::Down => self.vertical(1, ext),
            Key::PageUp | Key::PageDown => {
                let page = self.layout.page_rows() as i64;
                let n = if key == Key::PageUp { -page } else { page };
                let top = self.top_row() as i64;
                self.set_top_row((top + n).max(0) as u64);
                self.vertical(n, ext);
            }
            Key::Home if mods.ctrl => self.go(Pos::default(), ext, false),
            Key::End if mods.ctrl => {
                let e = self.text.end();
                self.go(e, ext, false);
            }
            Key::Home => {
                let (k, starts) = self.row_in_line(self.caret, self.at_row_end);
                self.go(Pos::new(self.caret.line, starts[k]), ext, false);
            }
            Key::End => {
                let (k, starts) = self.row_in_line(self.caret, self.at_row_end);
                let e = self.row_end(self.caret.line, &starts, k);
                self.go(Pos::new(self.caret.line, e), ext, k + 1 < starts.len());
            }
            Key::Delete if mods.shift => return Some(self.selection_to_clipboard(true)),
            Key::Delete if !mods.ctrl => {
                self.delete();
            }
            Key::Other(0x08) if !mods.ctrl => {
                self.backspace();
            }
            // Ctrl+Insert copies, Shift+Insert pastes (the old pairs).
            Key::Other(0x2D) if mods.ctrl && !mods.shift => return Some(self.selection_to_clipboard(false)),
            Key::Other(0x2D) if mods.shift && !mods.ctrl => return Some(self.paste_effect()),
            // Enter and Tab come as characters (`typed`); the dialog rules of the kit must not take them.
            Key::Enter | Key::Tab => {}
            _ => return None,
        }
        Some(Vec::new())
    }

    fn paste_effect(&self) -> Vec<Effect<Part>> {
        if self.editable() { vec![Effect::Paste] } else { Vec::new() }
    }

    // Commands.

    pub fn enabled(&self, c: Command) -> bool {
        use Command::*;
        match c {
            Undo => self.editable() && self.history.can_undo(),
            Redo => self.editable() && self.history.can_redo(),
            Cut | Delete => self.editable() && self.has_selection(),
            Copy => self.has_selection(),
            Paste | TimeDate => self.editable(),
            // XP greys Find and Find Next while the text is empty (`menu-edit-open`).
            Find | FindNext if self.edition == Edition::WinXp => !self.reading && !self.text.is_empty(),
            // Replace changes the text; Go To has no lines to go to with Word Wrap on (2000's and XP's).
            Replace => self.editable(),
            GoTo => !self.reading && !self.wrap,
            // XP's status bar is off and grey while Word Wrap is on.
            StatusBar => !self.reading && !self.wrap,
            // 95 and 98 greyed Print (`menu-file-open`: no printer on the PC, and Bevel95 prints nothing).
            Print if matches!(self.edition, Edition::Win95 | Edition::Win98) => false,
            New | Open | Save | SaveAs | Exit | SelectAll | WordWrap | Find | FindNext | About | PageSetup | Print | HelpTopics | Font => !self.reading,
        }
    }

    pub fn checked(&self, c: Command) -> bool {
        (c == Command::WordWrap && self.wrap) || (c == Command::StatusBar && self.status_bar && !self.wrap)
    }

    /// Carries out a command the window does itself (the others go to the Windows side). Returns
    /// the effects for the host (Copy, Paste).
    pub fn command(&mut self, c: Command) -> Vec<Effect<Part>> {
        if !self.enabled(c) {
            return Vec::new();
        }
        self.dirty = None;
        match c {
            Command::Undo => {
                self.undo();
            }
            Command::Redo => {
                self.redo();
            }
            Command::Cut => return self.selection_to_clipboard(true),
            Command::Copy => return self.selection_to_clipboard(false),
            Command::Paste => return self.paste_effect(),
            Command::Delete => {
                self.put(vec![String::new()], Kind::Other);
            }
            Command::SelectAll => self.select_all(),
            Command::WordWrap => self.set_wrap(!self.wrap),
            Command::StatusBar => {
                self.status_bar = !self.status_bar;
                self.relayout();
                self.show_caret();
            }
            _ => return vec![Effect::Activate(Part::Ask(c))],
        }
        Vec::new()
    }

    /// Word Wrap on or off (the caret's line stays in view).
    pub fn set_wrap(&mut self, on: bool) {
        self.wrap = on;
        self.left = 0;
        self.top = (self.top.0, 0);
        self.relayout();
        self.show_caret();
    }

    /// Search > Find Next: the next place of `search` after the selection (before it, Up), selected
    /// and shown. No wrap-around (98's). False: not found ("Cannot find").
    pub fn find_next(&mut self, search: &Search) -> bool {
        self.last_search = search.clone();
        let what: Vec<char> = if search.match_case { search.what.chars().collect() } else { crate::text::fold(&search.what).chars().collect() };
        if what.is_empty() {
            return false;
        }
        let fold = |s: &str| -> Vec<(usize, char)> {
            if search.match_case { s.char_indices().collect() } else { s.char_indices().zip(crate::text::fold(s).chars()).map(|((i, _), f)| (i, f)).collect() }
        };
        let (a, b) = self.selection();
        let n = self.text.line_count();
        let found = if search.down {
            let mut hit = None;
            for line in b.line..n {
                let chars = fold(self.text.line(line));
                let from = if line == b.line { b.byte } else { 0 };
                if let Some(k) = (0..chars.len()).filter(|&k| chars[k].0 >= from).find(|&k| chars[k..].iter().map(|c| c.1).take(what.len()).eq(what.iter().copied())) {
                    hit = Some((line, k, chars));
                    break;
                }
            }
            hit
        } else {
            let mut hit = None;
            for line in (0..=a.line).rev() {
                let chars = fold(self.text.line(line));
                let s = self.text.line(line);
                let limit = if line == a.line { a.byte } else { s.len() };
                let ok = |k: usize| {
                    let end = chars.get(k + what.len()).map_or(s.len(), |c| c.0);
                    k + what.len() <= chars.len() && end <= limit && chars[k..k + what.len()].iter().map(|c| c.1).eq(what.iter().copied())
                };
                if let Some(k) = (0..chars.len()).rev().find(|&k| ok(k)) {
                    hit = Some((line, k, chars));
                    break;
                }
            }
            hit
        };
        let Some((line, k, chars)) = found else { return false };
        let s_len = self.text.line(line).len();
        let start = chars[k].0;
        let end = chars.get(k + what.len()).map_or(s_len, |c| c.0);
        self.select(Pos::new(line, start), Pos::new(line, end));
        self.dirty = None;
        true
    }

    /// Edit > Go To... (2000's and XP's "Goto line"): the caret to the start of line `n` (from 1),
    /// shown. False: no such line (XP's "Line number out of range").
    pub fn go_to_line(&mut self, n: usize) -> bool {
        if n == 0 || n > self.text.line_count() {
            return false;
        }
        let p = Pos::new(n - 1, 0);
        self.select(p, p);
        self.dirty = None;
        true
    }

    /// Whether the selection is `search`'s text (as Find Next would find it).
    fn selection_is(&self, search: &Search) -> bool {
        let s = self.selected_text();
        if search.what.is_empty() || s.contains('\n') {
            return false;
        }
        if search.match_case { s == search.what } else { crate::text::fold(&s) == crate::text::fold(&search.what) }
    }

    /// The Replace window's Replace: the selection, when it is what is searched, becomes `with`; then
    /// the next place is found (Windows' Replace). False: nothing more found.
    pub fn replace_next(&mut self, search: &Search, with: &str) -> bool {
        if self.editable() && self.selection_is(search) {
            self.put(encoding::lines_of(with), Kind::Other);
        }
        self.find_next(&Search { down: true, ..search.clone() })
    }

    /// Replace All: every place from the top, as ONE Undo step (PROVISIONAL: 2000's own Undo of
    /// Replace All not tried). The count replaced.
    ///
    /// One pass from the top: the places (left to right, none overlapping, the replacement never
    /// searched again) are found one after another straight from the text, folded a character at
    /// a time, and the lines they are on rebuilt once, with the text and caret that replacing one
    /// place after another gave (an outside review of 2026-12-12, finding 9: each place searched the
    /// whole line again). Nothing is kept per place (its fifth round, item 9: a table of every
    /// character, every place's range, its own Undo step and copies, about 1.25 GiB for every
    /// character of a 16 MiB line, while Undo keeps 50 steps): the Undo step holds the changed
    /// lines as they were and as they are.
    pub fn replace_all(&mut self, search: &Search, with: &str) -> usize {
        if !self.editable() || search.what.is_empty() {
            return 0;
        }
        let start = Pos::default();
        self.select(start, start);
        let what: Vec<char> = if search.match_case { search.what.chars().collect() } else { search.what.chars().map(crate::text::fold_char).collect() };
        let inserted = encoding::lines_of(with);
        // The first and last lines with a place (a look without keeping anything).
        let (mut first, mut last) = (None, 0);
        for line in 0..self.text.line_count() {
            if next_place(self.text.line(line), 0, &what, search.match_case).is_some() {
                first.get_or_insert(line);
                last = line;
            }
        }
        let Some(first) = first else {
            self.last_search = search.clone();
            self.dirty = None;
            return 0;
        };
        // Those lines as they come out, the caret after the last replacement.
        let mut n = 0;
        let mut out = vec![String::new()];
        let mut caret = start;
        for line in first..=last {
            if line > first {
                out.push(String::new());
            }
            let s = self.text.line(line);
            let mut from = 0;
            while let Some((a, b)) = next_place(s, from, &what, search.match_case) {
                out.last_mut().expect("never empty").push_str(&s[from..a]);
                join_lines(&mut out, &inserted);
                caret = Pos::new(first + out.len() - 1, out.last().map_or(0, String::len));
                from = b;
                n += 1;
            }
            out.last_mut().expect("never empty").push_str(&s[from..]);
        }
        let removed: Vec<String> = (first..=last).map(|l| self.text.line(l).to_string()).collect();
        let end = Pos::new(last, removed.last().map_or(0, String::len));
        self.text.replace(Pos::new(first, 0), end, &out);
        self.history.close();
        self.history.record(Pos::new(first, 0), removed, out, Kind::Other);
        if n > 0 {
            self.caret = caret;
            self.anchor = caret;
            self.at_row_end = false;
            self.goal = None;
            self.show_caret();
        }
        self.last_search = search.clone();
        self.dirty = None;
        n
    }

    // The menus.

    /// The menu bar's titles (each Windows' own).
    pub fn titles(&self) -> &'static [&'static str] {
        menus::titles(self.edition)
    }

    pub fn menu_rows(&self, title: usize) -> &'static [menus::Row] {
        menus::rows_of(self.edition, title)
    }

    pub fn rows_menu(&self, rows: &[menus::Row]) -> Menu {
        // Paste is grey while the clipboard holds no text (every Notepad's menu; `menu-edit-open`).
        let mut m = menus::menu(self.edition, rows, &|c| self.enabled(c) && (c != Command::Paste || self.clipboard_has_text), &|c| self.checked(c));
        m.show_keys = true;
        if self.titles.keyboard {
            // Opened by the keyboard, Windows chooses the first entry, grey or not (`menu-edit-open`).
            m.hover = (0..m.entries.len()).find(|&i| m.entries[i].kind != crate::paint::EntryKind::Separator);
        }
        m
    }

    pub fn title_rect(&self, i: usize) -> Option<Rect> {
        self.titles.rects.get(i).copied()
    }

    pub fn show_menu(&mut self, title: Option<usize>) {
        match title {
            Some(i) => {
                self.titles.chosen = Some(i);
                self.titles.open = true;
            }
            None => self.leave_menus(),
        }
        self.dirty = None;
    }

    pub fn back_to_bar(&mut self, i: usize) {
        self.titles.chosen = Some(i);
        self.titles.open = false;
        self.titles.keyboard = true;
        self.titles.keys = true;
        self.dirty = None;
    }

    pub fn reached_by_keyboard(&mut self, keyboard: bool) {
        self.titles.keyboard = keyboard;
        self.titles.keys |= keyboard;
    }

    fn leave_menus(&mut self) {
        self.titles.chosen = None;
        self.titles.open = false;
        self.titles.keyboard = false;
        self.titles.keys = false;
    }

    fn title_looks(&self) -> Vec<TitleLook> {
        (0..self.titles().len())
            .map(|i| match (self.titles.chosen, self.titles.hot) {
                (Some(c), _) if c == i => TitleLook::Chosen,
                (None, Some(h)) if h == i => TitleLook::Hot,
                _ => TitleLook::Plain,
            })
            .collect()
    }

    fn open_by_key(&mut self, i: usize) -> Vec<Effect<Part>> {
        self.reached_by_keyboard(true);
        vec![Effect::Activate(Part::Menu(i))]
    }

    /// The edit box's own right-click menu (98's: Undo | Cut, Copy, Paste, Delete | Select All).
    fn context_menu(&self, clipboard_has_text: bool) -> Menu {
        let grey = |label: &str, disabled: bool| MenuEntry { disabled, ..MenuEntry::item(label, None) };
        let sel = self.has_selection();
        let ed = self.editable();
        let entries = vec![
            grey("&Undo", !(ed && self.history.can_undo())),
            MenuEntry::separator(),
            grey("Cu&t", !(ed && sel)),
            grey("&Copy", !sel),
            grey("&Paste", !(ed && clipboard_has_text)),
            grey("&Delete", !(ed && sel)),
            MenuEntry::separator(),
            grey("Select &All", self.text.is_empty()),
        ];
        Menu { show_keys: true, ..Menu::new(entries) }
    }

    // Scroll bars.

    fn bar_parts(&self, axis: Axis) -> Option<[(ScrollPart, Rect); 5]> {
        let bar = match axis {
            Axis::H => self.layout.hbar?,
            Axis::V => self.layout.vbar,
        };
        if bar.w < 2 * self.layout.bar && axis == Axis::H || bar.h < 2 * self.layout.bar && axis == Axis::V {
            return None;
        }
        let (total, page, pos) = self.bar_values(axis);
        let (back, fwd, track) = match axis {
            Axis::H => (Rect::new(bar.x, bar.y, self.layout.bar, self.layout.bar), Rect::new(bar.right() - self.layout.bar, bar.y, self.layout.bar, self.layout.bar), bar.inset(self.layout.bar, 0, self.layout.bar, 0)),
            Axis::V => (Rect::new(bar.x, bar.y, self.layout.bar, self.layout.bar), Rect::new(bar.x, bar.bottom() - self.layout.bar, self.layout.bar, self.layout.bar), bar.inset(0, self.layout.bar, 0, self.layout.bar)),
        };
        let t = if total > page { thumb(track, axis, total, page, pos) } else { Rect::new(track.x, track.y, 0, 0) };
        let (pb, pf) = if total > page {
            match axis {
                Axis::H => (Rect::new(track.x, track.y, t.x - track.x, self.layout.bar), Rect::new(t.right(), track.y, track.right() - t.right(), self.layout.bar)),
                Axis::V => (Rect::new(track.x, track.y, self.layout.bar, t.y - track.y), Rect::new(track.x, t.bottom(), self.layout.bar, track.bottom() - t.bottom())),
            }
        } else {
            (track, Rect::new(track.x, track.y, 0, 0))
        };
        Some([(ScrollPart::Back, back), (ScrollPart::Forward, fwd), (ScrollPart::Thumb, t), (ScrollPart::PageBack, pb), (ScrollPart::PageForward, pf)])
    }

    /// (total, page, position) of a bar: rows, or cells across.
    fn bar_values(&self, axis: Axis) -> (i64, i64, i64) {
        match axis {
            Axis::V => (self.text.total_rows() as i64, self.layout.page_rows() as i64, self.top_row() as i64),
            Axis::H => (self.content_cells() as i64, self.layout.cells() as i64, self.left as i64),
        }
    }

    fn bar_enabled(&self, axis: Axis) -> bool {
        let (total, page, _) = self.bar_values(axis);
        total > page
    }

    fn scroll_by(&mut self, axis: Axis, n: i64) {
        match axis {
            Axis::V => {
                let to = (self.top_row() as i64 + n).max(0) as u64;
                self.set_top_row(to);
            }
            Axis::H => {
                self.left = ((self.left as i64 + n).max(0) as usize).min(self.max_left());
            }
        }
    }

    /// The wheel or a page of the bar: rows by rows.
    pub fn scroll_rows(&mut self, n: i64) {
        self.scroll_by(Axis::V, n);
        self.dirty = Some(vec![self.layout.area, self.layout.vbar]);
    }

    /// The selection drag goes on past the edge (the Windows side calls this on a timer while the
    /// mouse is held outside the text): one row or cell further. True: it moved.
    pub fn drag_tick(&mut self) -> bool {
        let Some(Drag::Select(x, y)) = self.drag else { return false };
        let a = self.layout.area;
        if a.contains(x, y) {
            return false;
        }
        self.drag_to(x, y);
        true
    }

    /// Whether a selection drag is held outside the text (it scrolls on its own then).
    pub fn dragging_outside(&self) -> bool {
        matches!(self.drag, Some(Drag::Select(x, y)) if !self.layout.area.contains(x, y))
    }

    fn drag_to(&mut self, x: i32, y: i32) {
        let a = self.layout.area;
        if y < a.y {
            self.scroll_by(Axis::V, -1);
        } else if y >= a.bottom() {
            self.scroll_by(Axis::V, 1);
        }
        if !self.wrap {
            if x < a.x {
                self.scroll_by(Axis::H, -1);
            } else if x >= a.right() {
                self.scroll_by(Axis::H, 1);
            }
        }
        let (p, end) = self.pos_at(x.clamp(a.x, a.right() - 1), y.clamp(a.y, a.bottom() - 1));
        self.caret = p;
        self.at_row_end = end;
        self.drag = Some(Drag::Select(x, y));
    }

    // Painting.

    /// The text area's rows (and the caret, the selection) inside `clip`.
    fn paint_text(&self, fb: &mut Framebuffer, theme: &Theme, clip: Rect) {
        let c = &theme.colors;
        let area = self.layout.area;
        let clip = clip.intersect(area).intersect(Rect::new(0, 0, fb.width, fb.height));
        if clip.w <= 0 || clip.h <= 0 {
            return;
        }
        fb.fill(clip, 0xFFFF_FFFF);
        // The letters stop a pixel before the bar (`long-line`: the 72nd cell's last column white).
        // ... and only whole rows of the page show (`size-49152`: 22 rows, the 23rd place blank).
        if let Widths::Letters(letters) = self.text.unit() {
            self.paint_letters(fb, theme, clip, letters);
            return;
        }
        let cell_h = self.edition.cell_h();
        let page_h = self.layout.page_rows() as i32 * cell_h;
        let ink = clip.intersect(Rect::new(area.x, area.y, area.w - 1, page_h + 1));
        let font = self.edition.font();
        let (ox, oy) = self.layout.origin();
        let (sa, sb) = self.selection();
        let block_glyph = font.glyph('\u{0081}');
        let mut line = self.top.0;
        let mut sub = self.top.1 as usize;
        let mut y = oy;
        let mut cell_buf = Framebuffer::new(CELL_W, cell_h, 0);
        let bottom = clip.bottom().min(oy + page_h);
        while y < bottom && line < self.text.line_count() {
            let starts = self.text.row_starts(line);
            let s = self.text.line(line);
            while sub < starts.len() && y < bottom {
                if y + cell_h > clip.y {
                    let (rs, re) = (starts[sub], self.row_end(line, &starts, sub));
                    let mut cell = 0usize;
                    for (i, ch) in s[rs..re].char_indices() {
                        let next = if ch == '\t' { (cell / text::TAB + 1) * text::TAB } else { cell + 1 };
                        if next <= self.left {
                            cell = next;
                            continue;
                        }
                        let x = ox + (cell as i32 - self.left as i32) * CELL_W;
                        if x >= clip.right() {
                            break;
                        }
                        let p = Pos::new(line, rs + i);
                        let selected = p >= sa && p < sb;
                        let (bg, fg) = if selected { (c.menu_highlight, c.menu_highlight_text) } else { (0xFFFF_FFFF, c.text) };
                        let span = (next - cell) as i32 * CELL_W;
                        if selected {
                            fb.fill(Rect::new(x, y, span, cell_h).intersect(ink), bg);
                        }
                        if ch != '\t' && ch != ' ' {
                            let g = if (ch as u32) < 0x20 { block_glyph.clone() } else { font.glyph(ch) };
                            cell_buf.fill(Rect::new(0, 0, CELL_W, cell_h), bg);
                            for row in 0..cell_h {
                                for col in 0..g.ink_w {
                                    if g.ink[(row * g.ink_w + col) as usize] {
                                        cell_buf.set(g.ink_x + col, row, fg);
                                    }
                                }
                            }
                            let r = Rect::new(x, y, CELL_W, cell_h).intersect(ink);
                            if r.w > 0 && r.h > 0 {
                                fb.blit_part(&cell_buf, Rect::new(r.x - x, r.y - y, r.w, r.h), r.x, r.y);
                            }
                        }
                        cell = next;
                    }
                }
                y += cell_h;
                sub += 1;
            }
            line += 1;
            sub = 0;
        }
        self.paint_caret(fb, clip);
    }

    /// The text in proportional letters (the embedded editor): each character its glyph's advance,
    /// rows the letters' height, the selection navy behind white letters (the edit box's).
    fn paint_letters(&self, fb: &mut Framebuffer, theme: &Theme, clip: Rect, font: &crate::text::Font) {
        let c = &theme.colors;
        let area = self.layout.area;
        let rh = font.height;
        let page_h = self.layout.page_rows() as i32 * rh;
        let ink = clip.intersect(Rect::new(area.x, area.y, area.w - 1, page_h + 1));
        let (ox, oy) = self.layout.origin();
        let (sa, sb) = self.selection();
        let unit = self.text.unit();
        let mut line = self.top.0;
        let mut sub = self.top.1 as usize;
        let mut y = oy;
        let bottom = clip.bottom().min(oy + page_h);
        while y < bottom && line < self.text.line_count() {
            let starts = self.text.row_starts(line);
            let s = self.text.line(line);
            while sub < starts.len() && y < bottom {
                if y + rh > clip.y {
                    let (rs, re) = (starts[sub], self.row_end(line, &starts, sub));
                    let mut w = 0usize;
                    for (i, ch) in s[rs..re].char_indices() {
                        let next = unit.step(w, ch);
                        let x = ox + w as i32 - self.left as i32;
                        if x >= clip.right() {
                            break;
                        }
                        let p = Pos::new(line, rs + i);
                        let selected = p >= sa && p < sb;
                        let fg = if selected { c.menu_highlight_text } else { c.text };
                        if selected {
                            fb.fill(Rect::new(x, y, (next - w) as i32, rh).intersect(ink), c.menu_highlight);
                        }
                        if ch != '\t' && ch != ' ' {
                            let g = font.glyph(ch);
                            for row in 0..rh {
                                for col in 0..g.ink_w {
                                    let (px, py) = (x + g.ink_x + col, y + row);
                                    if g.ink[(row * g.ink_w + col) as usize] && ink.contains(px, py) {
                                        fb.set(px, py, fg);
                                    }
                                }
                            }
                        }
                        w = next;
                    }
                }
                y += rh;
                sub += 1;
            }
            line += 1;
            sub = 0;
        }
        self.paint_caret(fb, clip);
    }

    /// The caret: the screen inverted (while it blinks on).
    fn paint_caret(&self, fb: &mut Framebuffer, clip: Rect) {
        if self.caret_on
            && self.active
            && !self.reading
            && let Some(r) = self.caret_rect()
        {
            let r = r.intersect(clip);
            for yy in r.y..r.bottom() {
                for xx in r.x..r.right() {
                    let v = fb.get(xx, yy);
                    fb.set(xx, yy, 0xFF00_0000 | (!v & 0xFF_FFFF));
                }
            }
        }
    }

    /// Where the caret stands (whether it blinks on or not), if it shows.
    fn caret_rect(&self) -> Option<Rect> {
        let (row, cell) = self.caret_place();
        let top = self.top_row();
        if row < top || row >= top + self.layout.page_rows() as u64 || cell < self.left {
            return None;
        }
        let (ox, oy) = self.layout.origin();
        let (cw, rh) = self.unit_px();
        // Fixedsys' caret is 2 pixels wide (measured); in proportional letters Windows' edit box
        // draws it 1 pixel wide (PROVISIONAL for Outlook Express's body).
        let caret_w = if cw == 1 { 1 } else { 2 };
        let r = Rect::new(ox + (cell - self.left) as i32 * cw, oy + (row - top) as i32 * rh, caret_w, rh);
        Some(r.intersect(self.layout.area)).filter(|r| r.w > 0 && r.h > 0)
    }

    /// The text area's row rectangle of screen row `k` (from the top shown).
    fn row_rect(&self, k: i64) -> Rect {
        let (_, oy) = self.layout.origin();
        let a = self.layout.area;
        let rh = self.unit_px().1;
        Rect::new(a.x, oy + k as i32 * rh, a.w, rh).intersect(a)
    }

    fn paint_bars(&self, fb: &mut Framebuffer, theme: &Theme) {
        let c = &theme.colors;
        if c.luna {
            self.paint_luna_bars(fb);
            return;
        }
        for axis in [Axis::H, Axis::V] {
            if let Some(parts) = self.bar_parts(axis) {
                paint_bar(fb, theme, axis, &parts, self.pressed, self.bar_enabled(axis));
            }
        }
        if let Some(r) = self.layout.corner {
            fb.fill(r, c.face);
            if !self.maximized {
                // Windows' size grip in the corner of a sizable window's scroll bars.
                grip(fb, theme, r);
            }
        }
    }

    /// XP's themed scroll bars (`luna_scroll`): disabled while everything fits (no thumb, the arrows
    /// grey), an arrow pressed while held, hot under the pointer; the corner XP's face.
    fn paint_luna_bars(&self, fb: &mut Framebuffer) {
        use crate::luna_scroll::{self, Arrow, State};
        for axis in [Axis::H, Axis::V] {
            let Some(parts) = self.bar_parts(axis) else { continue };
            let bar = if axis == Axis::H { self.layout.hbar.unwrap_or_default() } else { self.layout.vbar };
            let on = self.bar_enabled(axis);
            let vertical = axis == Axis::V;
            let state = |p: ScrollPart, r: Rect| {
                if !on {
                    State::Disabled
                } else if self.pressed == Some(Part::Scroll(axis, p)) {
                    State::Pressed
                } else if crate::luna_controls::is_hot(r) {
                    State::Hot
                } else {
                    State::Normal
                }
            };
            let b = self.layout.bar;
            let track = if vertical { bar.inset(0, b, 0, b) } else { bar.inset(b, 0, b, 0) };
            // XP's edit box draws its track as usual while disabled (`first-start-window`).
            luna_scroll::track(fb, track, vertical, State::Normal);
            for &(p, r) in &parts {
                if r.w <= 0 || r.h <= 0 {
                    continue;
                }
                match p {
                    ScrollPart::Back => luna_scroll::arrow(fb, r, if vertical { Arrow::Up } else { Arrow::Left }, state(p, r)),
                    ScrollPart::Forward => luna_scroll::arrow(fb, r, if vertical { Arrow::Down } else { Arrow::Right }, state(p, r)),
                    ScrollPart::Thumb if on => luna_scroll::thumb(fb, r, vertical, state(p, r)),
                    ScrollPart::PageBack | ScrollPart::PageForward if on && self.pressed == Some(Part::Scroll(axis, p)) => {
                        luna_scroll::track(fb, r, vertical, State::Pressed);
                    }
                    _ => {}
                }
            }
        }
        if let Some(r) = self.layout.corner {
            luna_scroll::corner(fb, r);
            // (with the status bar shown, its own end has the grip: `status-bar`)
            if !self.maximized && !self.status_shown() {
                xp_grip(fb, r);
            }
        }
    }

    /// Everything the host must paint again after an event that changed only the text: the rows
    /// from `first` (screen row) to `last`, the caret's rows and the bars.
    fn rows_dirty(&mut self, before: (u64, u64, usize, Option<Rect>, i64, i64), all_rows_from: Option<i64>) {
        let (top, total, left, caret, _, _) = before;
        if self.top_row() != top || self.left != left {
            self.dirty = Some(vec![self.layout.area, self.layout.vbar, self.layout.hbar.unwrap_or_default()]);
            return;
        }
        let mut parts = Vec::new();
        if let Some(from) = all_rows_from {
            let page = self.layout.page_rows() as i64 + 1;
            if from <= page {
                let r = self.row_rect(from.max(0));
                parts.push(Rect::new(r.x, r.y, r.w, self.layout.area.bottom() - r.y).intersect(self.layout.area));
            }
        }
        parts.extend(caret);
        parts.extend(self.caret_rect());
        if self.text.total_rows() != total || self.text.max_width() + 1 != self.content_cells() {
            parts.push(self.layout.vbar);
        }
        if let Some(h) = self.layout.hbar {
            parts.push(h);
        }
        self.dirty = Some(parts.into_iter().filter(|r| r.w > 0 && r.h > 0).collect());
    }

    fn snapshot(&self) -> (u64, u64, usize, Option<Rect>, i64, i64) {
        (self.top_row(), self.text.total_rows(), self.left, self.caret_rect(), 0, 0)
    }

    /// The screen row (from the top shown) of the first row that may differ after an edit at `p`.
    fn screen_row_of(&self, p: Pos) -> i64 {
        // With Word Wrap a change may move a word to or from the row before: the line's first row.
        let p = if self.wrap { Pos::new(p.line, 0) } else { p };
        let (k, _) = self.row_in_line(p, false);
        (self.text.rows_before(p.line) + k as u64) as i64 - self.top_row() as i64
    }
}

/// A scroll bar: arrows, the dotted track and the thumb; disabled, the arrows etched grey and no thumb
/// (`first-start-window`).
fn paint_bar(fb: &mut Framebuffer, theme: &Theme, axis: Axis, parts: &[(ScrollPart, Rect); 5], pressed: Option<Part>, enabled: bool) {
    let c = &theme.colors;
    let held = |p: ScrollPart| enabled && pressed == Some(Part::Scroll(axis, p));
    for &(p, r) in parts {
        if r.w <= 0 || r.h <= 0 {
            continue;
        }
        match p {
            ScrollPart::PageBack | ScrollPart::PageForward => {
                for y in r.y..r.bottom() {
                    for x in r.x..r.right() {
                        // The dots as the edit box's bars have them (`first-start-window`).
                        let v = if held(p) { c.dark_shadow } else if (x + y) % 2 == 1 { c.highlight } else { c.face };
                        fb.set(x, y, v);
                    }
                }
            }
            ScrollPart::Thumb => {
                fb.fill(r, c.face);
                fb.frame(r, c.light, c.dark_shadow);
                fb.frame(r.inset(1, 1, 1, 1), c.highlight, c.shadow);
            }
            ScrollPart::Back | ScrollPart::Forward => {
                fb.fill(r, c.face);
                let down = held(p);
                if down {
                    fb.frame(r, c.shadow, c.shadow);
                } else {
                    fb.frame(r, c.light, c.dark_shadow);
                    fb.frame(r.inset(1, 1, 1, 1), c.highlight, c.shadow);
                }
                let s = i32::from(down);
                let back = p == ScrollPart::Back;
                let mut arrow = |dx: i32, color: u32| {
                    for k in 0..4 {
                        let len = if back { 2 * k + 1 } else { 7 - 2 * k };
                        match axis {
                            Axis::V => fb.hline(r.x + 7 - len / 2 + s + dx, r.y + 6 + k + s + dx, len, color),
                            Axis::H => fb.vline(r.x + 5 + i32::from(!back) + k + s + dx, r.y + 7 - len / 2 + s + dx, len, color),
                        }
                    }
                };
                if enabled {
                    arrow(0, c.text);
                } else {
                    arrow(1, c.highlight);
                    arrow(0, c.shadow);
                }
            }
        }
    }
}

/// XP's size grip in the bars' corner (`winxp-truecolor-notepad-first-start-window`): six dots of
/// 2 x 2, B8B4A3 with B8B4A1 and B8B5A1 at their right, a white shadow one down and right, at (13, 5),
/// (9, 9), (13, 9), (5, 13), (9, 13), (13, 13) of the 17 x 17 corner.
fn xp_grip(fb: &mut Framebuffer, r: Rect) {
    let (x0, y0) = (r.right() - 17, r.bottom() - 17);
    for (dx, dy) in [(13, 5), (9, 9), (13, 9), (5, 13), (9, 13), (13, 13)] {
        let (x, y) = (x0 + dx, y0 + dy);
        fb.set(x + 2, y + 1, 0xFFFF_FFFF);
        fb.set(x + 1, y + 2, 0xFFFF_FFFF);
        fb.set(x + 2, y + 2, 0xFFFF_FFFF);
        fb.set(x, y, 0xFFB8_B4A3);
        fb.set(x + 1, y, 0xFFB8_B4A1);
        fb.set(x, y + 1, 0xFFB8_B4A3);
        fb.set(x + 1, y + 1, 0xFFB8_B5A1);
    }
}

/// Windows' size grip in the 16 x 16 corner of the bars: the 12 diagonals nearest the corner,
/// white, grey, grey, face, three times (`first-start-window`).
/// Windows' size grip in the corner `r` (a scroll bars' corner, a status bar's end).
pub(crate) fn grip(fb: &mut Framebuffer, theme: &Theme, r: Rect) {
    let c = &theme.colors;
    let first = r.right() + r.bottom() - 2 - 11;
    for y in r.y..r.bottom() {
        for x in r.x..r.right() {
            let s = x + y - first;
            if (0..12).contains(&s) {
                match s % 4 {
                    0 => fb.set(x, y, c.highlight),
                    1 | 2 => fb.set(x, y, c.shadow),
                    _ => {}
                }
            }
        }
    }
}

fn button_for(part: Part) -> Option<TitleButton> {
    match part {
        Part::Minimize => Some(TitleButton::Minimize),
        Part::Maximize => Some(TitleButton::Maximize),
        Part::Close => Some(TitleButton::Close),
        _ => None,
    }
}

/// The window's own shortcut keys (98's accelerators; Ctrl+A as every Bevel95 field, Ctrl+Y for Redo;
/// Ctrl+S for Save, the owner's, 2026-12-02: 98's had none and its menu shows none, so the File
/// menu's Save stays without it. Embedded, `key_body` keeps Save away: the embedding form has its own).
/// 2000 and XP add the keys their menus show: Ctrl+N, O, P, F, H, G (Ctrl+S and A already given).
fn shortcut(edition: Edition, key: Key, mods: Mods) -> Option<Command> {
    let letter = |l: u8| key == Key::Other(u16::from(l));
    if edition.lucida() && mods.ctrl && !mods.shift {
        for (l, c) in [(b'N', Command::New), (b'O', Command::Open), (b'P', Command::Print), (b'F', Command::Find), (b'H', Command::Replace), (b'G', Command::GoTo)] {
            if letter(l) {
                return Some(c);
            }
        }
    }
    Some(match (mods.ctrl, mods.shift) {
        (true, false) if letter(b'S') => Command::Save,
        (true, false) if letter(b'Z') => Command::Undo,
        (true, false) if letter(b'Y') => Command::Redo,
        (true, false) if letter(b'X') => Command::Cut,
        (true, false) if letter(b'C') => Command::Copy,
        (true, false) if letter(b'V') => Command::Paste,
        (true, false) if letter(b'A') => Command::SelectAll,
        (false, false) if key == Key::Other(0x72) => Command::FindNext,
        (false, false) if key == Key::Other(0x74) => Command::TimeDate,
        _ => return None,
    })
}

impl Form for NotepadWindow {
    type Part = Part;

    fn title(&self) -> &str {
        &self.title
    }

    fn size(&self) -> (i32, i32) {
        self.size
    }

    fn layout(&mut self, fonts: &Fonts) {
        // 98's Notepad's titles are wider than Paint's (`menu-*-open`: File 32, Edit 32, Search 48,
        // Help 40 wide from x 4): the label and 6 on both sides, rounded up to whole 8 pixels.
        // 2000's and XP's are Windows' own menu bar's (the label and 6 on both sides, as Paint's).
        let d = window::sizable_border(self.maximized) - window::FRAME;
        let titles = self.titles();
        if self.edition.lucida() {
            self.titles.rects = window::menu_bar_layout(fonts, titles).into_iter().map(|r| Rect::new(r.x + d, r.y + d, r.w, r.h)).collect();
            self.relayout();
            return;
        }
        let row = window::menu_bar_layout(fonts, &titles[..1])[0];
        let mut x = row.x + d;
        self.titles.rects = titles
            .iter()
            .map(|label| {
                let w = (fonts.regular.measure_label(label) + 12 + 7) / 8 * 8;
                let r = Rect::new(x, row.y + d, w, row.h);
                x += w;
                r
            })
            .collect();
        self.relayout();
    }

    fn paint(&self, fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts) {
        if self.embedded.is_some() {
            self.paint_editor(fb, theme);
            return;
        }
        let pressed = self.pressed.and_then(button_for);
        window::paint_sizable_frame(fb, theme, fonts, self.era, &self.title, &self.icon, self.active, pressed, self.maximized);
        let keys = self.era != Era::Win2000 || self.titles.keys;
        window::paint_menu_bar(fb, theme, fonts, self.era, self.titles(), &self.titles.rects, &self.title_looks(), keys, self.active);
        self.paint_editor(fb, theme);
        self.paint_status(fb, theme, fonts);
    }

    fn take_dirty(&mut self) -> Option<Vec<Rect>> {
        let mut d = self.dirty.take();
        // XP's status bar follows the caret.
        if let (Some(parts), Some(bar)) = (d.as_mut(), self.status_rect())
            && !parts.is_empty()
        {
            parts.push(bar);
        }
        d
    }

    fn paint_part(&self, fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts, part: Rect) -> bool {
        if Some(part) == self.status_rect() {
            self.paint_status(fb, theme, fonts);
            return true;
        }
        self.paint_editor_part(fb, theme, part)
    }

    fn hit(&self, x: i32, y: i32) -> Option<Part> {
        if self.embedded.is_some() {
            return self.editor_hit(x, y);
        }
        if let Some(i) = self.titles.rects.iter().position(|r| r.contains(x, y)) {
            return Some(Part::Menu(i));
        }
        for p in [Part::Minimize, Part::Maximize, Part::Close] {
            if self.rect(p).is_some_and(|r| r.contains(x, y)) {
                return Some(p);
            }
        }
        let f = window::sizable_border(self.maximized);
        if Rect::new(f + 2, f + 1, 16, 16).contains(x, y) {
            return Some(Part::Icon);
        }
        self.editor_hit(x, y)
    }

    fn rect(&self, part: Part) -> Option<Rect> {
        if let Some(b) = button_for(part) {
            return Some(window::sizable_button_rect(self.size.0, self.maximized, b));
        }
        match part {
            Part::Menu(i) => self.title_rect(i),
            Part::Text => Some(self.layout.area),
            Part::Scroll(axis, p) => self.bar_parts(axis).and_then(|parts| parts.iter().find(|(q, _)| *q == p).map(|(_, r)| *r)),
            _ => None,
        }
    }

    fn enabled(&self, _part: Part) -> bool {
        true
    }
    fn focus(&self) -> Part {
        Part::Text
    }
    fn set_focus(&mut self, _part: Part) {}
    fn tab_stops(&self) -> Vec<Part> {
        Vec::new()
    }
    fn set_pressed(&mut self, part: Option<Part>) {
        if self.pressed != part {
            self.pressed = part;
            if self.dirty.is_some() {
                self.dirty = None;
            }
        }
    }
    fn show_keys(&mut self) {}
    fn enter(&self) -> Part {
        Part::Text
    }
    fn escape(&self) -> Part {
        Part::Text
    }

    fn key(&mut self, key: Key, mods: Mods) -> Option<Vec<Effect<Part>>> {
        if let Some(i) = self.titles.chosen.filter(|_| !self.titles.open) {
            self.dirty = None;
            let n = self.titles().len();
            match key {
                Key::Left => self.titles.chosen = Some((i + n - 1) % n),
                Key::Right => self.titles.chosen = Some((i + 1) % n),
                Key::Up | Key::Down | Key::Enter => return Some(self.open_by_key(i)),
                Key::Modifier => {}
                Key::Other(vk) if (u16::from(b'A')..=u16::from(b'Z')).contains(&vk) => {}
                _ => self.leave_menus(),
            }
            return Some(Vec::new());
        }
        if key != Key::Modifier && self.titles.keys {
            self.titles.keys = false;
            let r = self.key_body(key, mods);
            self.dirty = None;
            return r;
        }
        self.key_body(key, mods)
    }

    fn alt_key_with_mods(&mut self, key: Key, _mods: Mods) -> Option<Vec<Effect<Part>>> {
        if key == Key::Modifier {
            self.titles.keys = true;
            self.dirty = None;
        }
        // Alt+Backspace: Undo (98's accelerator).
        if key == Key::Other(0x08) {
            return Some(self.command(Command::Undo));
        }
        None
    }

    fn access(&mut self, ch: char) -> Vec<Effect<Part>> {
        self.dirty = None;
        if ch == ' ' {
            return vec![Effect::Activate(Part::KeyMenu)];
        }
        // The title whose access key (the letter after "&") is `ch`.
        let lower = ch.to_ascii_lowercase();
        let found = self.titles().iter().position(|t| t.split('&').nth(1).and_then(|s| s.chars().next()).is_some_and(|k| k.to_ascii_lowercase() == lower));
        match found {
            Some(i) => self.open_by_key(i),
            None => Vec::new(),
        }
    }

    fn typed(&mut self, ch: char) -> Vec<Effect<Part>> {
        if self.titles.chosen.is_some() && !self.titles.open && ch.is_ascii_alphabetic() {
            return self.access(ch);
        }
        let before = self.snapshot();
        let at = self.selection().0;
        let lines_before = self.text.line_count();
        let rows_before = self.text.rows_of(at.line.min(self.text.line_count() - 1));
        if self.type_char(ch) {
            let whole = self.text.line_count() != lines_before || self.text.rows_of(at.line) != rows_before;
            let from = self.screen_row_of(at);
            if whole {
                self.rows_dirty(before, Some(from));
            } else {
                let (k, _) = self.row_in_line(if self.wrap { Pos::new(at.line, 0) } else { at }, false);
                let rows = self.text.rows_of(at.line) as i64 - k as i64;
                let r0 = self.row_rect(from.max(0));
                let r = Rect::new(r0.x, r0.y, r0.w, rows as i32 * self.unit_px().1).intersect(self.layout.area);
                self.rows_dirty(before, None);
                if let Some(d) = self.dirty.as_mut() {
                    d.push(r);
                }
            }
        }
        Vec::new()
    }

    fn space(&mut self) -> Vec<Effect<Part>> {
        Vec::new()
    }

    fn menu_key(&mut self) -> Vec<Effect<Part>> {
        if self.titles.chosen.is_some() {
            self.leave_menus();
        } else {
            self.back_to_bar(0);
        }
        self.dirty = None;
        Vec::new()
    }

    fn mouse_mods(&mut self, mods: Mods) {
        self.shift_click = mods.shift;
    }

    fn press(&mut self, part: Option<Part>, x: i32, y: i32) -> Press<Part> {
        self.leave_menus();
        self.dirty = None;
        match part {
            Some(p @ (Part::Minimize | Part::Maximize | Part::Close)) => Press::Hold(p),
            Some(p @ (Part::Icon | Part::Menu(_))) => Press::Act(p),
            Some(Part::Text) => {
                let (p, end) = self.pos_at(x, y);
                self.caret = p;
                if !self.shift_click {
                    self.anchor = p;
                }
                self.at_row_end = end;
                self.goal = None;
                self.history.close();
                self.drag = Some(Drag::Select(x, y));
                Press::Grab(Part::Text, 0)
            }
            Some(Part::Scroll(axis, ScrollPart::Thumb)) => {
                let grab = if axis == Axis::H { x } else { y };
                self.drag = Some(Drag::Thumb(axis, grab, self.bar_values(axis).2));
                Press::Grab(Part::Scroll(axis, ScrollPart::Thumb), 0)
            }
            Some(Part::Scroll(axis, p)) => {
                // One step per press (PROVISIONAL: 98 repeats while held).
                let page = self.bar_values(axis).1;
                let n = match p {
                    ScrollPart::Back => -1,
                    ScrollPart::Forward => 1,
                    ScrollPart::PageBack => -page,
                    _ => page,
                };
                self.scroll_by(axis, n);
                Press::Hold(Part::Scroll(axis, p))
            }
            None => Press::Nothing,
            Some(_) => Press::Done,
        }
    }

    fn release(&mut self, part: Part) -> Vec<Effect<Part>> {
        match part {
            Part::Minimize | Part::Maximize | Part::Close => vec![Effect::Activate(part)],
            _ => Vec::new(),
        }
    }

    fn double_click(&mut self, x: i32, y: i32) -> Option<Vec<Effect<Part>>> {
        match self.hit(x, y) {
            Some(Part::Text) => {
                let (p, _) = self.pos_at(x, y);
                let (a, b) = self.word_at(p);
                self.select(a, b);
                self.dirty = None;
                Some(Vec::new())
            }
            Some(Part::Icon) => Some(vec![Effect::Close]),
            None if self.embedded.is_none() && kit::TITLE_ROWS.contains(&y) => Some(vec![Effect::Activate(Part::Maximize)]),
            _ => None,
        }
    }

    fn drag(&mut self, _part: Part, _grab_y: i32, _value: i32, x: i32, y: i32) -> bool {
        self.dirty = None;
        match self.drag {
            Some(Drag::Select(..)) => {
                let before = (self.caret, self.top, self.left);
                self.drag_to(x, y);
                before != (self.caret, self.top, self.left)
            }
            Some(Drag::Thumb(axis, grab, from)) => {
                let Some(parts) = self.bar_parts(axis) else { return false };
                let (total, page, _) = self.bar_values(axis);
                let bar = if axis == Axis::H { self.layout.hbar.unwrap_or_default() } else { self.layout.vbar };
                let t = parts[2].1;
                let track = if axis == Axis::H { bar.w - 2 * self.layout.bar - t.w } else { bar.h - 2 * self.layout.bar - t.h };
                let moved = i64::from(if axis == Axis::H { x } else { y } - grab);
                let to = from + moved * (total - page).max(0) / i64::from(track.max(1));
                let before = self.bar_values(axis).2;
                match axis {
                    Axis::V => self.set_top_row(to.max(0) as u64),
                    Axis::H => self.left = (to.max(0) as usize).min(self.max_left()),
                }
                before != self.bar_values(axis).2
            }
            None => false,
        }
    }

    fn dropped(&mut self, _part: Part, _x: i32, _y: i32) -> Vec<Effect<Part>> {
        self.drag = None;
        self.dirty = None;
        Vec::new()
    }

    fn button(&mut self, button: Button, down: bool, x: i32, y: i32) -> Vec<Effect<Part>> {
        if button == Button::Right && !down && self.layout.area.contains(x, y) {
            return vec![Effect::FieldMenu];
        }
        Vec::new()
    }

    fn hover(&mut self, x: i32, y: i32) -> bool {
        let hot = self.titles.rects.iter().position(|r| r.contains(x, y));
        if hot != self.titles.hot && self.era == Era::Win2000 {
            self.titles.hot = hot;
            self.dirty = None;
            return true;
        }
        self.titles.hot = hot;
        false
    }

    fn pointer_left(&mut self) -> bool {
        let was = self.titles.hot.take().is_some() && self.era == Era::Win2000;
        if was {
            self.dirty = None;
        }
        was
    }

    fn wheel(&mut self, notches: i32) {
        self.scroll_rows(-i64::from(notches) * WHEEL_ROWS);
    }

    fn paste(&mut self, text: &str) {
        self.dirty = None;
        self.insert_text(text);
    }

    fn take_copy(&mut self) -> Option<String> {
        self.copy.take()
    }

    fn field_menu(&self, clipboard_has_text: bool) -> Option<Menu> {
        Some(self.context_menu(clipboard_has_text))
    }

    fn field_menu_chosen(&mut self, index: usize) -> Vec<Effect<Part>> {
        let c = match index {
            0 => Command::Undo,
            2 => Command::Cut,
            3 => Command::Copy,
            4 => Command::Paste,
            5 => Command::Delete,
            7 => Command::SelectAll,
            _ => return Vec::new(),
        };
        self.command(c)
    }

    fn pointer(&self, x: i32, y: i32) -> Pointer {
        if self.layout.area.contains(x, y) { Pointer::Text } else { Pointer::Arrow }
    }

    fn has_caret(&self) -> bool {
        self.active && !self.reading
    }

    fn blink(&mut self, on: bool) {
        if self.caret_on != on {
            self.caret_on = on;
            self.dirty = self.caret_rect().map(|r| vec![r]);
        }
    }

    fn set_active(&mut self, active: bool) {
        self.active = active;
        self.dirty = None;
    }
}

/// XP's status bar: its divider 151 pixels from the right edge, the words' pen after it
/// (`winxp-truecolor-notepad-status-bar`).
const STATUS_DIVIDER: i32 = 151;
const STATUS_TEXT: (i32, i32) = (4, 6);

impl NotepadWindow {
    /// XP's status bar (View > Status Bar), when it shows.
    fn paint_status(&self, fb: &mut Framebuffer, _theme: &Theme, fonts: &Fonts) {
        if let Some(bar) = self.status_rect() {
            crate::folder::xp_files::paint_status_parts(fb, fonts.regular, bar, self.maximized, STATUS_DIVIDER, &self.status_words(), STATUS_TEXT);
        }
    }

    /// The edit box alone: its client edge, the text and the bars (Notepad's, and an embedding
    /// form's).
    pub fn paint_editor(&self, fb: &mut Framebuffer, theme: &Theme) {
        let c = &theme.colors;
        let e = self.layout.edit;
        if c.luna {
            // XP's themed edit box: a line of 7F9DB9, then white (`status-bar`).
            fb.frame(e, 0xFF7F_9DB9, 0xFF7F_9DB9);
            fb.frame(e.inset(1, 1, 1, 1), 0xFFFF_FFFF, 0xFFFF_FFFF);
            self.paint_text(fb, theme, self.layout.area);
            self.paint_bars(fb, theme);
            return;
        }
        fb.hline(e.x, e.y, e.w - 1, c.shadow);
        fb.vline(e.x, e.y, e.h - 1, c.shadow);
        fb.hline(e.x, e.bottom() - 1, e.w, c.highlight);
        fb.vline(e.right() - 1, e.y, e.h, c.highlight);
        let i = e.inset(1, 1, 1, 1);
        fb.hline(i.x, i.y, i.w - 1, c.dark_shadow);
        fb.vline(i.x, i.y, i.h - 1, c.dark_shadow);
        fb.hline(i.x, i.bottom() - 1, i.w, c.light);
        fb.vline(i.right() - 1, i.y, i.h, c.light);
        self.paint_text(fb, theme, self.layout.area);
        self.paint_bars(fb, theme);
    }

    /// Paints `part` of the edit box again (a partial repaint); false if it is not the edit box's.
    pub fn paint_editor_part(&self, fb: &mut Framebuffer, theme: &Theme, part: Rect) -> bool {
        let a = self.layout.area;
        if a.contains_rect(part) {
            self.paint_text(fb, theme, part);
            return true;
        }
        let bars = [Some(self.layout.vbar), self.layout.hbar];
        if bars.iter().flatten().any(|b| b.contains_rect(part)) {
            let mut bar = Framebuffer::new(fb.width, fb.height, 0);
            bar.pixels.copy_from_slice(&fb.pixels);
            self.paint_bars(&mut bar, theme);
            for y in part.y..part.bottom() {
                let at = (y * fb.width) as usize;
                fb.pixels[at + part.x as usize..at + part.right() as usize].copy_from_slice(&bar.pixels[at + part.x as usize..at + part.right() as usize]);
            }
            return true;
        }
        false
    }

    /// The edit box's part at (x, y): the text or a usable scroll bar's part.
    pub fn editor_hit(&self, x: i32, y: i32) -> Option<Part> {
        if self.layout.area.contains(x, y) {
            return Some(Part::Text);
        }
        for axis in [Axis::H, Axis::V] {
            if self.bar_enabled(axis)
                && let Some(parts) = self.bar_parts(axis)
                && let Some(&(p, _)) = parts.iter().find(|(_, r)| r.contains(x, y))
            {
                return Some(Part::Scroll(axis, p));
            }
        }
        None
    }

    fn key_body(&mut self, key: Key, mods: Mods) -> Option<Vec<Effect<Part>>> {
        // Embedded, only the edit box's own commands: the rest (files, Find, Time/Date) are
        // Notepad's and the embedding form has its own.
        let own = |c: Command| matches!(c, Command::Undo | Command::Cut | Command::Copy | Command::Paste | Command::Delete | Command::SelectAll);
        if let Some(c) = shortcut(self.edition, key, mods).filter(|&c| self.embedded.is_none() || own(c)) {
            self.dirty = None;
            return Some(self.command(c));
        }
        let before = self.snapshot();
        let had_selection = self.has_selection();
        let at = self.selection().0;
        let changes = self.history.changes;
        let r = self.edit_key(key, mods)?;
        if self.history.changes != changes {
            // An edit by key (Backspace, Delete): its rows from the first that changed.
            let from = self.screen_row_of(at.min(self.caret));
            self.rows_dirty(before, Some(from));
        } else if had_selection || self.has_selection() {
            // A selection grew or went: the text area.
            self.rows_dirty(before, None);
            if let Some(d) = self.dirty.as_mut() {
                d.push(self.layout.area);
            }
        } else {
            // A move: the caret's old and new places.
            self.rows_dirty(before, None);
        }
        if !r.is_empty() {
            self.dirty = None;
        }
        Some(r)
    }
}

/// The next place of `what` (already folded unless `match_case`) in the line `s` at or after byte
/// `from` (a character's boundary), as a byte range: the places come left to right and none
/// overlapping when each search goes on from the end of the place before, as Find Next does after a
/// replacement. Nothing is kept: the line's characters are read (and folded) as they are compared.
fn next_place(s: &str, from: usize, what: &[char], match_case: bool) -> Option<(usize, usize)> {
    let same = |c: char, w: char| if match_case { c == w } else { crate::text::fold_char(c) == w };
    let mut start = from;
    while !what.is_empty() && start < s.len() {
        let mut end = start;
        let mut chars = s[start..].char_indices();
        let mut matched = true;
        for &w in what {
            match chars.next() {
                Some((i, c)) if same(c, w) => end = start + i + c.len_utf8(),
                Some(_) => {
                    matched = false;
                    break;
                }
                // Fewer characters left than `what` has: no place from here on.
                None => return None,
            }
        }
        if matched {
            return Some((start, end));
        }
        start += s[start..].chars().next().map_or(1, char::len_utf8);
    }
    None
}

/// `b` joined to the end of `a` (the last line of `a` goes on with the first of `b`).
fn join_lines(a: &mut Vec<String>, b: &[String]) {
    if let Some((first, rest)) = b.split_first() {
        match a.last_mut() {
            Some(last) => last.push_str(first),
            None => a.push(first.clone()),
        }
        a.extend(rest.iter().cloned());
    }
}

#[cfg(test)]
mod tests;
