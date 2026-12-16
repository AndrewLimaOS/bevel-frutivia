//! Classic Alt-Tab (lot 3, 2026-12-16): the switcher each look's Windows showed, as a
//! testable model with no Windows types — the most-recently-used order, the cycle while
//! Alt is held, the box's layout and painting in the framebuffer. The platform layer
//! (`platform/win/src/alt_tab.rs`) feeds it the real windows, their icons and (Vista/7)
//! DWM thumbnails, and carries out its outcomes; the keyboard hook (`keys.rs`) asks
//! `decide_key` what to do with each key and touches nothing else.
//!
//! What each look showed, and what is drawn here:
//! - Windows 95/98/2000: a raised box of 32×32 icons in rows, the chosen one in a sunken
//!   cell, its title centred under the rows.
//! - Windows XP: the same idea in Luna's dress — larger cells, the chosen cell filled
//!   with the selection colour, the title under the rows.
//! - Windows Vista/7: a dark glass box of live thumbnails in a grid, each with its small
//!   icon and title under it, the chosen cell lit. (Win+Tab Flip 3D is *not* recreated:
//!   it needs a real 3D scene to be itself, and a flat cascade would be a different
//!   thing wearing its name; Win+Tab stays the host Windows'.)
//! - Windows 3.1 has no Alt-Tab box: it has the Task List (`win31::task_list`), so
//!   `Look::of` gives nothing there and the hook leaves Alt-Tab alone.
//!
//! The sizes below are PROVISIONAL: from memory of the real boxes and the proportions
//! in published screenshots, not measured on a VM yet. They are one table (`Metrics`)
//! so a measurement pass can correct them in one place.

use crate::fb::{Framebuffer, Icon, Rect};
use crate::text::Fonts;
use crate::theme::{BarStyle, Colors, Era, Theme, rgb};

/// A window as the platform layer names it (its handle there; the core never sees one).
pub type WindowId = u64;

/// One window the switcher can choose: who it is and the title it shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub id: WindowId,
    pub title: String,
}

/// Which look's switcher to draw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    /// Windows 95, 98 or 2000 (the era's own colours tell them apart).
    Classic(Era),
    Xp,
    Vista,
    Seven,
}

impl Look {
    /// The switcher of a look, or `None` where there is none (Windows 3.1: the Task List).
    pub fn of(era: Era, style: BarStyle) -> Option<Look> {
        match style {
            BarStyle::Classic => Some(Look::Classic(era)),
            BarStyle::Xp => Some(Look::Xp),
            BarStyle::Vista => Some(Look::Vista),
            BarStyle::Seven => Some(Look::Seven),
            BarStyle::Win31 => None,
        }
    }

    /// Whether the box shows live window pictures (DWM thumbnails) instead of icons.
    pub fn thumbnails(self) -> bool {
        matches!(self, Look::Vista | Look::Seven)
    }
}

/// The most-recently-used order of windows, most recent first. Touching a window moves
/// it to the front; closing removes it; windows never touched keep the order they were
/// first seen in (the platform layer reports them front-to-back, so a fresh start's
/// order is the z-order, which is the best guess at recency Windows itself starts from).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Mru {
    order: Vec<WindowId>,
}

impl Mru {
    pub fn new() -> Mru {
        Mru::default()
    }

    /// The order, most recent first.
    pub fn order(&self) -> &[WindowId] {
        &self.order
    }

    pub fn contains(&self, id: WindowId) -> bool {
        self.order.contains(&id)
    }

    /// `id` was used (brought to the front): it becomes the most recent. The relative
    /// order of the others does not change.
    pub fn touch(&mut self, id: WindowId) {
        if let Some(at) = self.order.iter().position(|&w| w == id) {
            if at == 0 {
                return;
            }
            self.order.remove(at);
        }
        self.order.insert(0, id);
    }

    /// `id` closed: it leaves the order. Whether it was there.
    pub fn remove(&mut self, id: WindowId) -> bool {
        match self.order.iter().position(|&w| w == id) {
            Some(at) => {
                self.order.remove(at);
                true
            }
            None => false,
        }
    }

    /// The windows that exist now, front-to-back (`alive`): the dead leave the order,
    /// the new join at the end in the order given, and the known keep their places.
    /// A window listed twice counts once.
    pub fn reconcile(&mut self, alive: &[WindowId]) {
        self.order.retain(|id| alive.contains(id));
        for &id in alive {
            if !self.order.contains(&id) {
                self.order.push(id);
            }
        }
    }
}

/// What the switcher asks the platform layer to do after an event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Nothing changed.
    None,
    /// The box opened or its choice moved: show it (again) as it now stands.
    Show,
    /// Alt was let go (or Enter, or a click): bring this window forward and take the
    /// box away. It is already the most recent in the order.
    Activate(WindowId),
    /// Esc (or the safety timeout): take the box away, bring nothing forward.
    Cancel,
}

/// An arrow key's direction, for the grid looks (Vista/7 move the choice with them
/// while Alt is held; the classic box takes them too, harmlessly).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Left,
    Right,
    Up,
    Down,
}

/// How long after opening the box may stand with Alt no longer held before it is taken
/// away unchosen: the Alt release was missed (the secure desktop, an elevated window),
/// and activating a window the person may no longer be looking at would be worse than
/// cancelling. While Alt *is* held there is no limit: reading the titles takes as long
/// as it takes, as in every Windows this imitates.
pub const MISSED_RELEASE_MS: u64 = 250;

/// The switcher: the MRU order plus, while the box is open, the snapshot it shows and
/// the choice in it. The snapshot does not change while open (a window opening or
/// closing meanwhile is met at the next opening, as in the classic box).
#[derive(Clone, Debug, Default)]
pub struct Switcher {
    mru: Mru,
    entries: Vec<Entry>,
    selected: usize,
    open: bool,
    opened_at_ms: u64,
}

impl Switcher {
    pub fn new() -> Switcher {
        Switcher::default()
    }

    pub fn mru(&self) -> &Mru {
        &self.mru
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// The snapshot the open box shows, most recent first (empty while closed).
    pub fn entries(&self) -> &[Entry] {
        if self.open { &self.entries } else { &[] }
    }

    /// The chosen entry's place in `entries`, while open.
    pub fn selected(&self) -> Option<usize> {
        self.open.then_some(self.selected)
    }

    /// The chosen window, while open.
    pub fn chosen(&self) -> Option<WindowId> {
        self.entries.get(self.selected).filter(|_| self.open).map(|e| e.id)
    }

    /// A window came to the front outside the switcher (a click on its task button, the
    /// program itself): it is the most recent now.
    pub fn note_foreground(&mut self, id: WindowId) {
        self.mru.touch(id);
    }

    /// A window closed.
    pub fn note_closed(&mut self, id: WindowId) {
        self.mru.remove(id);
    }

    /// The windows that exist now, front-to-back: the order is reconciled with them
    /// (`Mru::reconcile`), so a fresh start and windows opened behind our back are met.
    pub fn reconcile(&mut self, alive_front_to_back: &[WindowId]) {
        self.mru.reconcile(alive_front_to_back);
    }

    /// Alt+Tab (or Shift+Alt+Tab) was pressed: the box opens over `snapshot` (every
    /// window it may choose, in any order — they are put in MRU order here), with the
    /// choice on the window after `current` (the one in front), or before it with
    /// Shift; with nothing in front, on the most recent (the last with Shift). One
    /// window: the box shows it chosen. None: nothing opens.
    pub fn begin(&mut self, snapshot: Vec<Entry>, current: Option<WindowId>, shift: bool, now_ms: u64) -> Outcome {
        if snapshot.is_empty() {
            self.open = false;
            return Outcome::None;
        }
        let alive: Vec<WindowId> = snapshot.iter().map(|e| e.id).collect();
        self.mru.reconcile(&alive);
        if let Some(current) = current.filter(|c| alive.contains(c)) {
            self.mru.touch(current);
        }
        let mut entries = snapshot;
        entries.sort_by_key(|e| self.mru.order().iter().position(|&id| id == e.id).unwrap_or(usize::MAX));
        let n = entries.len();
        let at_current = current.and_then(|c| entries.iter().position(|e| e.id == c));
        self.selected = match (at_current, shift) {
            (Some(at), false) => (at + 1) % n,
            (Some(at), true) => (at + n - 1) % n,
            (None, false) => 0,
            (None, true) => n - 1,
        };
        self.entries = entries;
        self.open = true;
        self.opened_at_ms = now_ms;
        Outcome::Show
    }

    /// Tab again while Alt is held (its auto-repeat too: holding Tab walks the row, as
    /// in Windows): the choice steps, wrapping at both ends.
    pub fn tab(&mut self, shift: bool) -> Outcome {
        if !self.open || self.entries.is_empty() {
            return Outcome::None;
        }
        let n = self.entries.len();
        self.selected = if shift { (self.selected + n - 1) % n } else { (self.selected + 1) % n };
        Outcome::Show
    }

    /// An arrow key while open: the choice moves in the grid of `columns` columns,
    /// wrapping within the row (Left/Right) and the column (Up/Down). A short last row
    /// is met by landing on its last entry.
    pub fn arrow(&mut self, dir: Dir, columns: usize) -> Outcome {
        if !self.open || self.entries.is_empty() {
            return Outcome::None;
        }
        let n = self.entries.len();
        let cols = columns.clamp(1, n);
        let (row, col) = (self.selected / cols, self.selected % cols);
        let rows = n.div_ceil(cols);
        let in_row = |r: usize| (n - r * cols).min(cols); // entries in row r
        let (r, c) = match dir {
            Dir::Right => (row, (col + 1) % in_row(row)),
            Dir::Left => (row, (col + in_row(row) - 1) % in_row(row)),
            Dir::Down => {
                let r = (row + 1) % rows;
                (r, col.min(in_row(r) - 1))
            }
            Dir::Up => {
                let r = (row + rows - 1) % rows;
                (r, col.min(in_row(r) - 1))
            }
        };
        self.selected = r * cols + c;
        Outcome::Show
    }

    /// The pointer rests on entry `at`: it becomes the choice (the platform layer calls
    /// this only when the pointer actually moved, so a still pointer never overrules
    /// the keyboard).
    pub fn hover(&mut self, at: usize) -> Outcome {
        if !self.open || at >= self.entries.len() || at == self.selected {
            return Outcome::None;
        }
        self.selected = at;
        Outcome::Show
    }

    /// Entry `at` was clicked: it is chosen and brought forward at once, Alt or no Alt.
    pub fn click(&mut self, at: usize) -> Outcome {
        if !self.open || at >= self.entries.len() {
            return Outcome::None;
        }
        self.selected = at;
        self.activate()
    }

    /// Alt was let go (or Enter pressed): the chosen window comes forward. A quick tap
    /// of Alt+Tab is this with no step in between: straight to the previous window.
    pub fn release(&mut self) -> Outcome {
        if self.open { self.activate() } else { Outcome::None }
    }

    /// Esc: the box goes, nothing comes forward, the order is as it was.
    pub fn escape(&mut self) -> Outcome {
        if !self.open {
            return Outcome::None;
        }
        self.open = false;
        Outcome::Cancel
    }

    /// The platform layer's safety poll while open: Alt still held, the box stands for
    /// as long as it is held; Alt gone and the release evidently missed
    /// (`MISSED_RELEASE_MS` after opening), the box is cancelled unchosen.
    pub fn tick(&mut self, now_ms: u64, alt_held: bool) -> Outcome {
        if self.open && !alt_held && now_ms.saturating_sub(self.opened_at_ms) >= MISSED_RELEASE_MS {
            self.open = false;
            return Outcome::Cancel;
        }
        Outcome::None
    }

    /// The box is taken away by the platform layer itself (the bar hid, the setting was
    /// switched off, the look changed): nothing is activated.
    pub fn close(&mut self) {
        self.open = false;
    }

    fn activate(&mut self) -> Outcome {
        self.open = false;
        match self.entries.get(self.selected) {
            Some(entry) => {
                self.mru.touch(entry.id);
                Outcome::Activate(entry.id)
            }
            None => Outcome::Cancel,
        }
    }
}

/// A key the hook is asked about, in the switcher's own words. Everything else is
/// `Other` and is never the switcher's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Tab,
    Escape,
    Enter,
    Left,
    Right,
    Up,
    Down,
    Alt,
    Other,
}

/// One key event as the hook sees it, for `decide_key`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Press {
    /// The setting allows the classic switcher (`alt_tab = classic`) and the look has
    /// one (not Windows 3.1).
    pub enabled: bool,
    /// Our bar is showing (otherwise every key is the host Windows').
    pub active: bool,
    /// The box is open now.
    pub open: bool,
    /// Sent by a program, not typed: never taken (an accessibility tool's Alt-Tab, or
    /// another switcher's, reaches Windows as it was sent).
    pub injected: bool,
    /// The key's release.
    pub up: bool,
    pub key: Key,
    /// The modifiers really held now (the state from before this event).
    pub alt: bool,
    pub shift: bool,
    pub ctrl: bool,
    pub win: bool,
    /// This key's press was taken by the switcher and its release has not come yet:
    /// the release (and a repeat) is swallowed with it.
    pub taken: bool,
}

impl Default for Key {
    fn default() -> Key {
        Key::Other
    }
}

/// What the hook does with a key event. Only Alt+Tab (and, while the box stands, the
/// keys that work it: Tab, Shift+Tab, Esc, Enter, the arrows, and Alt's own release)
/// are ever taken; every other key, and Alt itself going down, passes untouched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyDecision {
    /// Windows and the program in front get it untouched.
    Pass,
    /// Alt+Tab: open the box (Shift: stepping backwards). Swallowed.
    Open { shift: bool },
    /// Tab again while open: step the choice. Swallowed.
    Step { shift: bool },
    /// Esc while open: cancel. Swallowed.
    Cancel,
    /// Enter while open: activate the choice. Swallowed.
    Activate,
    /// An arrow while open: move the choice. Swallowed.
    Arrow(Dir),
    /// Alt let go while open: activate the choice. Swallowed, so the program in front
    /// never sees a lone Alt release and does not open its menu bar.
    ReleaseAlt,
    /// The repeat or release of a taken press: swallowed, nothing else.
    Swallow,
}

/// The hook's whole rule for the switcher, pure so it is tested headless. Ctrl+Alt+Tab
/// and Win+Alt+Tab are not ours (Ctrl+Alt is AltGr on many layouts; Win+Tab is the host
/// Windows' own, Flip 3D not being recreated), nor is a Tab typed without Alt, nor
/// anything while the setting is off, the bar is hidden, or the key was injected.
pub fn decide_key(p: Press) -> KeyDecision {
    if p.injected || !p.active {
        return KeyDecision::Pass;
    }
    // The release of a press already taken is swallowed whatever has changed since,
    // so no program is left with a key half-seen; so is a repeat of Esc or Enter
    // (the box is gone or going, and the key is still down). A repeat of Tab or an
    // arrow is the person walking the row by holding the key: it decides afresh
    // below. Alt's release is the switcher's signal, handled below.
    if p.taken && p.key != Key::Alt && (p.up || matches!(p.key, Key::Escape | Key::Enter)) {
        return KeyDecision::Swallow;
    }
    match p.key {
        Key::Tab if !p.up && p.enabled && p.alt && !p.ctrl && !p.win => {
            if p.open { KeyDecision::Step { shift: p.shift } } else { KeyDecision::Open { shift: p.shift } }
        }
        Key::Escape if !p.up && p.open => KeyDecision::Cancel,
        Key::Enter if !p.up && p.open => KeyDecision::Activate,
        Key::Left if !p.up && p.open => KeyDecision::Arrow(Dir::Left),
        Key::Right if !p.up && p.open => KeyDecision::Arrow(Dir::Right),
        Key::Up if !p.up && p.open => KeyDecision::Arrow(Dir::Up),
        Key::Down if !p.up && p.open => KeyDecision::Arrow(Dir::Down),
        // Alt let go while the box stands. (Both Alts: the hook reports the release of
        // either; if the other is still held the platform layer's poll keeps the box,
        // because it asks again before activating — see the host.)
        Key::Alt if p.up && p.open => KeyDecision::ReleaseAlt,
        _ => KeyDecision::Pass,
    }
}

/// One look's box sizes, in 1× pixels. PROVISIONAL (see the module note).
#[derive(Clone, Copy, Debug)]
struct Metrics {
    pad: i32,
    gap: i32,
    cell_w: i32,
    cell_h: i32,
    /// The icon's square in a cell (classic/XP), or the label's small icon (Vista/7).
    icon: i32,
    /// The thumbnail's size (Vista/7; 0 elsewhere).
    thumb_w: i32,
    thumb_h: i32,
    /// The title strip under the rows (classic/XP; 0 where each cell is labelled).
    title_h: i32,
    max_cols: usize,
    min_w: i32,
}

fn metrics(look: Look) -> Metrics {
    match look {
        Look::Classic(_) => Metrics {
            pad: 10,
            gap: 0,
            cell_w: 48,
            cell_h: 48,
            icon: 32,
            thumb_w: 0,
            thumb_h: 0,
            title_h: 20,
            max_cols: 7,
            min_w: 220,
        },
        Look::Xp => Metrics {
            pad: 12,
            gap: 2,
            cell_w: 56,
            cell_h: 56,
            icon: 32,
            thumb_w: 0,
            thumb_h: 0,
            title_h: 22,
            max_cols: 7,
            min_w: 264,
        },
        Look::Vista | Look::Seven => Metrics {
            pad: 14,
            gap: 6,
            cell_w: 140,
            cell_h: 124,
            icon: 16,
            thumb_w: 124,
            thumb_h: 78,
            title_h: 0,
            max_cols: 7,
            min_w: 168,
        },
    }
}

/// One entry's place in the box. Rectangles are in the box's own 1× pixels (its top-left
/// is 0,0), ready to paint into a framebuffer of the box's size; `Layout::window` says
/// where the box stands on the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    /// The entry's place in the snapshot.
    pub entry: usize,
    pub cell: Rect,
    /// Where the icon goes: centred in the cell (classic/XP), or the label's small
    /// icon (Vista/7).
    pub icon: Rect,
    /// Where the live thumbnail goes (Vista/7), in the box's pixels; the platform layer
    /// scales it to the screen for DWM.
    pub thumb: Option<Rect>,
    /// The entry's own label strip (Vista/7; empty in the classic box, whose one title
    /// strip is `Layout::title`).
    pub label: Rect,
}

/// The box laid out: where it stands and where every entry is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layout {
    pub look: Look,
    /// The box on the screen, in 1× pixels (centred in the screen given to `layout`).
    pub window: Rect,
    pub columns: usize,
    pub rows: usize,
    pub cells: Vec<Cell>,
    /// The chosen title's strip under the rows (classic/XP), in the box's pixels.
    pub title: Rect,
}

/// Lays the box out for `count` entries, centred in `screen` (1× pixels: the platform
/// layer divides the monitor by the size in force, so the box grows with the bar).
/// Columns wrap at the look's most, and fewer where the screen is narrow, so the box
/// never stands wider than the screen; a very long list makes a tall box (the classic
/// Windows scrolled theirs; here every entry stays reachable by keyboard and pointer —
/// a documented difference, met only with dozens of windows).
pub fn layout(look: Look, count: usize, screen: Rect) -> Layout {
    let m = metrics(look);
    let count = count.max(1);
    let fits = ((screen.w - 16 - 2 * m.pad + m.gap) / (m.cell_w + m.gap)).max(1) as usize;
    let columns = count.min(m.max_cols).min(fits);
    let rows = count.div_ceil(columns);
    let grid_w = columns as i32 * m.cell_w + (columns as i32 - 1) * m.gap;
    let grid_h = rows as i32 * m.cell_h + (rows as i32 - 1) * m.gap;
    let w = (grid_w + 2 * m.pad).max(m.min_w).min(screen.w.max(1));
    let h = grid_h + 2 * m.pad + m.title_h;
    let window = Rect::new(screen.x + (screen.w - w) / 2, screen.y + (screen.h - h) / 2, w, h);
    // The grid centred in the box (a short list in a box kept wide for its title).
    let x0 = (w - grid_w) / 2;
    let mut cells = Vec::with_capacity(count);
    for entry in 0..count {
        let (row, col) = ((entry / columns) as i32, (entry % columns) as i32);
        let cell = Rect::new(x0 + col * (m.cell_w + m.gap), m.pad + row * (m.cell_h + m.gap), m.cell_w, m.cell_h);
        let (icon, thumb, label) = if look.thumbnails() {
            let thumb = Rect::new(cell.x + (m.cell_w - m.thumb_w) / 2, cell.y + 6, m.thumb_w, m.thumb_h);
            let label = Rect::new(cell.x + 4, thumb.bottom() + 6, m.cell_w - 8, m.icon + 4);
            let icon = Rect::new(label.x, label.y + 2, m.icon, m.icon);
            (icon, Some(thumb), label)
        } else {
            let icon = Rect::new(cell.x + (m.cell_w - m.icon) / 2, cell.y + (m.cell_h - m.icon) / 2, m.icon, m.icon);
            (icon, None, Rect::new(cell.x, cell.bottom(), 0, 0))
        };
        cells.push(Cell { entry, cell, icon, thumb, label });
    }
    let title = if m.title_h > 0 {
        Rect::new(m.pad, m.pad + grid_h + 2, w - 2 * m.pad, m.title_h - 2)
    } else {
        Rect::new(0, 0, 0, 0)
    };
    Layout { look, window, columns, rows, cells, title }
}

impl Layout {
    /// The entry at a point in the box's own pixels, if a cell is there.
    pub fn hit(&self, x: i32, y: i32) -> Option<usize> {
        self.cells.iter().find(|c| c.cell.contains(x, y)).map(|c| c.entry)
    }

    /// The entry at a screen point (1× pixels, as `window` is).
    pub fn hit_screen(&self, x: i32, y: i32) -> Option<usize> {
        self.hit(x - self.window.x, y - self.window.y)
    }
}

/// One entry as it is painted: its title, its real icon (the platform layer read it;
/// `None` draws our own plain window picture), and whether a live thumbnail will be
/// laid over its place by DWM (Vista/7; without one the icon stands large there).
pub struct Shown<'a> {
    pub title: &'a str,
    pub icon: Option<&'a Icon>,
    pub thumbnail: bool,
}

/// Paints the box into `fb`, whose size is the layout's window size. The chosen entry
/// is `selected`. Text is cut with an ellipsis where it does not fit, as Windows cut it.
pub fn paint(fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts, layout: &Layout, shown: &[Shown], selected: usize) {
    match layout.look {
        Look::Classic(_) | Look::Xp => paint_classic(fb, theme, fonts, layout, shown, selected),
        Look::Vista | Look::Seven => paint_glass(fb, layout, shown, selected),
    }
}

/// A raised 2px bevel, as the bar's buttons wear (`paint::raised`, kept local so this
/// module stands alone).
fn raised(fb: &mut Framebuffer, r: Rect, c: &Colors) {
    fb.frame(r, c.highlight, c.dark_shadow);
    fb.frame(r.inset(1, 1, 1, 1), c.light, c.shadow);
}

/// A sunken 2px bevel (the chosen classic cell).
fn sunken(fb: &mut Framebuffer, r: Rect, c: &Colors) {
    fb.frame(r, c.dark_shadow, c.highlight);
    fb.frame(r.inset(1, 1, 1, 1), c.shadow, c.light);
}

/// Our own plain window picture where a program gave no icon and the user's era
/// asset pack has no default picture either (`era_assets::ALT_TAB_ICON`, which the
/// platform layer asks first): a little window with a title bar, in the look's
/// colours, drawn by code. Never a Microsoft asset, never a generic AI image.
fn plain_window(fb: &mut Framebuffer, r: Rect, c: &Colors) {
    let w = Rect::new(r.x + 2, r.y + 4, r.w - 4, r.h - 8);
    fb.fill(w, rgb(0xFFFFFF));
    fb.frame(w, c.dark_shadow, c.dark_shadow);
    fb.fill(Rect::new(w.x + 1, w.y + 1, w.w - 2, 6), c.menu_highlight);
}

/// An icon drawn in `r`, fitted to the square: a larger one averaged down, a smaller
/// one enlarged evenly (the classic pictures are 16×16 and the classic box shows 32:
/// doubled, as the classic Windows doubled them). The platform layer asks Windows for
/// the right size first, so this is the fallback, not the rule.
fn draw_fitted(fb: &mut Framebuffer, icon: &Icon, r: Rect, c: &Colors) {
    if icon.width <= 0 || icon.height <= 0 {
        plain_window(fb, r, c);
        return;
    }
    if icon.width == r.w && icon.height == r.h {
        fb.draw_icon(icon, r.x, r.y);
    } else {
        let fitted = icon.square(r.w.min(r.h));
        fb.draw_icon(&fitted, r.x + (r.w - fitted.width) / 2, r.y + (r.h - fitted.height) / 2);
    }
}

fn paint_classic(
    fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts, layout: &Layout, shown: &[Shown], selected: usize,
) {
    let c = &theme.colors;
    let whole = Rect::new(0, 0, fb.width, fb.height);
    fb.fill(whole, c.face);
    if layout.look == Look::Xp {
        // Luna's frame: a blue edge round the face (PROVISIONAL colour).
        fb.frame(whole, rgb(0x0055E5), rgb(0x003399));
        fb.frame(whole.inset(1, 1, 1, 1), rgb(0x3C81F0), rgb(0x0055E5));
    } else {
        raised(fb, whole, c);
    }
    for cell in &layout.cells {
        let Some(entry) = shown.get(cell.entry) else { continue };
        if cell.entry == selected {
            if layout.look == Look::Xp {
                fb.fill(cell.cell.inset(1, 1, 1, 1), c.menu_highlight);
                fb.frame(cell.cell.inset(1, 1, 1, 1), rgb(0xFFFFFF), rgb(0xFFFFFF));
            } else {
                sunken(fb, cell.cell.inset(2, 2, 2, 2), c);
            }
        }
        match entry.icon {
            Some(icon) => draw_fitted(fb, icon, cell.icon, c),
            None => plain_window(fb, cell.icon, c),
        }
    }
    if let Some(entry) = shown.get(selected) {
        let font = if layout.look == Look::Xp { fonts.bold } else { fonts.regular };
        let text = font.elide(entry.title, layout.title.w);
        let x = layout.title.x + (layout.title.w - font.measure(&text)) / 2;
        let y = layout.title.y + (layout.title.h - font.height) / 2;
        font.draw(fb, x, y, &text, c.text);
    }
}

/// Vista/7's glass box. The colours are PROVISIONAL (the real box is translucent over
/// whatever is behind it; ours is opaque, as the bar's Basic look is, until a glass
/// read behind it is wired like the previews'). The thumbnail places are left dark:
/// DWM lays the live picture over each, or the icon stands there large.
fn paint_glass(fb: &mut Framebuffer, layout: &Layout, shown: &[Shown], selected: usize) {
    let (back, edge, lit, lit_edge) = match layout.look {
        Look::Vista => (rgb(0x232E3A), rgb(0x6E8296), rgb(0x3D5A78), rgb(0xB9D2EA)),
        _ => (rgb(0x33424F), rgb(0x9DB3C8), rgb(0x4E7396), rgb(0xD6E6F5)),
    };
    let whole = Rect::new(0, 0, fb.width, fb.height);
    fb.fill(whole, back);
    fb.frame(whole, edge, edge);
    fb.frame(whole.inset(1, 1, 1, 1), rgb(0x141C24), rgb(0x141C24));
    let font = crate::text::segoe(12, false);
    let plain = Colors {
        face: back,
        light: edge,
        highlight: rgb(0xFFFFFF),
        inner_highlight: rgb(0xFFFFFF),
        shadow: rgb(0x141C24),
        dark_shadow: rgb(0x000000),
        text: rgb(0xFFFFFF),
        flash_face: lit,
        flash_text: rgb(0xFFFFFF),
        clock_text: rgb(0xFFFFFF),
        menu_highlight: lit,
        menu_highlight_text: rgb(0xFFFFFF),
        tip_face: back,
        tip_text: rgb(0xFFFFFF),
        tip_border: edge,
        etch: back,
        desktop: back,
        luna: false,
        aero: true,
    };
    for cell in &layout.cells {
        let Some(entry) = shown.get(cell.entry) else { continue };
        if cell.entry == selected {
            fb.fill(cell.cell, lit);
            fb.frame(cell.cell, lit_edge, lit_edge);
        }
        if let Some(thumb) = cell.thumb {
            fb.fill(thumb, rgb(0x101418));
            fb.frame(thumb, rgb(0x0A0E12), rgb(0x5A6B7A));
            if !entry.thumbnail {
                // No live picture (DWM refused, or a minimized window it will not
                // show): the program's icon large in its place.
                let big = Rect::new(thumb.x + (thumb.w - 48) / 2, thumb.y + (thumb.h - 48) / 2, 48, 48);
                match entry.icon {
                    Some(icon) => draw_fitted(fb, icon, big, &plain),
                    None => plain_window(fb, big, &plain),
                }
            }
        }
        // The label: small icon and title, centred as one group under the thumbnail.
        let text = font.elide(entry.title, cell.label.w - 20);
        let group_w = 20 + font.measure(&text);
        let x = cell.label.x + (cell.label.w - group_w).max(0) / 2;
        let icon_at = Rect::new(x, cell.icon.y, cell.icon.w, cell.icon.h);
        match entry.icon {
            Some(icon) => draw_fitted(fb, icon, icon_at, &plain),
            None => plain_window(fb, icon_at, &plain),
        }
        font.draw(fb, x + 20, cell.label.y + (cell.label.h - font.height) / 2, &text, rgb(0xFFFFFF));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entries(ids: &[WindowId]) -> Vec<Entry> {
        ids.iter().map(|&id| Entry { id, title: format!("window {id}") }).collect()
    }

    /// Touching moves to the front and keeps the rest in order; closing removes;
    /// reconciling drops the dead, appends the new in the order given, and is stable
    /// when nothing changed.
    #[test]
    fn mru_touch_close_and_reconcile() {
        let mut mru = Mru::new();
        mru.reconcile(&[1, 2, 3, 4]);
        assert_eq!(mru.order(), [1, 2, 3, 4], "a fresh start: the z-order as given");
        mru.touch(3);
        assert_eq!(mru.order(), [3, 1, 2, 4]);
        mru.touch(3);
        assert_eq!(mru.order(), [3, 1, 2, 4], "touching the front changes nothing");
        mru.touch(9);
        assert_eq!(mru.order(), [9, 3, 1, 2, 4], "a window never seen joins at the front when used");
        assert!(mru.remove(1));
        assert!(!mru.remove(1));
        assert_eq!(mru.order(), [9, 3, 2, 4]);
        // 2 and 4 closed, 5 and 6 opened (front-to-back 6, 5): known keep their places.
        mru.reconcile(&[6, 9, 5, 3]);
        assert_eq!(mru.order(), [9, 3, 6, 5]);
        mru.reconcile(&[6, 9, 5, 3]);
        assert_eq!(mru.order(), [9, 3, 6, 5], "reconciling again is stable");
        mru.reconcile(&[9, 9, 3]);
        assert_eq!(mru.order(), [9, 3], "a window listed twice counts once");
    }

    /// Opening chooses the previous window, Tab walks and wraps both ways, letting Alt
    /// go activates and makes the choice most recent; the next opening then offers the
    /// window just left.
    #[test]
    fn the_cycle_steps_wraps_and_activates() {
        let mut sw = Switcher::new();
        sw.reconcile(&[1, 2, 3]);
        assert_eq!(sw.begin(entries(&[3, 1, 2]), Some(1), false, 0), Outcome::Show);
        assert_eq!(sw.entries().iter().map(|e| e.id).collect::<Vec<_>>(), [1, 2, 3], "the snapshot in MRU order");
        assert_eq!(sw.chosen(), Some(2), "the previous window first");
        assert_eq!(sw.tab(false), Outcome::Show);
        assert_eq!(sw.chosen(), Some(3));
        assert_eq!(sw.tab(false), Outcome::Show);
        assert_eq!(sw.chosen(), Some(1), "wrapping past the end");
        assert_eq!(sw.tab(true), Outcome::Show);
        assert_eq!(sw.chosen(), Some(3), "Shift+Tab steps back");
        assert_eq!(sw.release(), Outcome::Activate(3));
        assert!(!sw.is_open());
        assert_eq!(sw.mru().order(), [3, 1, 2], "the activated window is most recent");
        // A quick tap now goes straight back to 1.
        assert_eq!(sw.begin(entries(&[1, 2, 3]), Some(3), false, 100), Outcome::Show);
        assert_eq!(sw.release(), Outcome::Activate(1));
        assert_eq!(sw.mru().order(), [1, 3, 2]);
    }

    /// Shift+Alt+Tab opens on the last window; with nothing in front, Alt+Tab opens on
    /// the most recent and Shift+Alt+Tab on the last.
    #[test]
    fn opening_backwards_and_from_the_desktop() {
        let mut sw = Switcher::new();
        sw.reconcile(&[1, 2, 3]);
        sw.begin(entries(&[1, 2, 3]), Some(1), true, 0);
        assert_eq!(sw.chosen(), Some(3));
        sw.escape();
        sw.begin(entries(&[1, 2, 3]), None, false, 0);
        assert_eq!(sw.chosen(), Some(1));
        sw.escape();
        sw.begin(entries(&[1, 2, 3]), None, true, 0);
        assert_eq!(sw.chosen(), Some(3));
    }

    /// Esc cancels without activating and without disturbing the order; a click chooses
    /// and activates; hovering only moves the choice; one window and none.
    #[test]
    fn escape_click_hover_and_the_edges() {
        let mut sw = Switcher::new();
        assert_eq!(sw.begin(vec![], None, false, 0), Outcome::None);
        assert!(!sw.is_open());
        assert_eq!(sw.release(), Outcome::None);
        sw.reconcile(&[1, 2, 3]);
        sw.begin(entries(&[1, 2, 3]), Some(1), false, 0);
        sw.tab(false);
        assert_eq!(sw.escape(), Outcome::Cancel);
        assert_eq!(sw.mru().order(), [1, 2, 3], "Esc leaves the order as it was");
        sw.begin(entries(&[1, 2, 3]), Some(1), false, 0);
        assert_eq!(sw.hover(2), Outcome::Show);
        assert_eq!(sw.chosen(), Some(3));
        assert_eq!(sw.hover(2), Outcome::None, "resting where the choice already is");
        assert_eq!(sw.hover(9), Outcome::None);
        assert_eq!(sw.click(1), Outcome::Activate(2));
        assert_eq!(sw.mru().order(), [2, 1, 3]);
        // One window: the box shows it, letting go activates it.
        let mut one = Switcher::new();
        assert_eq!(one.begin(entries(&[7]), Some(7), false, 0), Outcome::Show);
        assert_eq!(one.chosen(), Some(7));
        assert_eq!(one.tab(false), Outcome::Show);
        assert_eq!(one.chosen(), Some(7));
        assert_eq!(one.release(), Outcome::Activate(7));
    }

    /// Holding Alt keeps the box as long as it is held; a missed Alt release cancels
    /// it unchosen after the grace, never activates it.
    #[test]
    fn holding_alt_and_the_missed_release() {
        let mut sw = Switcher::new();
        sw.reconcile(&[1, 2]);
        sw.begin(entries(&[1, 2]), Some(1), false, 1_000);
        assert_eq!(sw.tick(61_000, true), Outcome::None, "a minute of reading titles: still open");
        assert!(sw.is_open());
        assert_eq!(sw.tick(61_100, false), Outcome::Cancel, "Alt gone, its release missed");
        assert!(!sw.is_open());
        assert_eq!(sw.mru().order(), [1, 2], "nothing was activated");
        // Within the grace the real release still arrives and activates.
        sw.begin(entries(&[1, 2]), Some(1), false, 2_000);
        assert_eq!(sw.tick(2_100, false), Outcome::None);
        assert_eq!(sw.release(), Outcome::Activate(2));
    }

    /// The arrows move in the grid, wrapping in row and column, over a short last row.
    #[test]
    fn arrows_walk_the_grid() {
        let mut sw = Switcher::new();
        sw.reconcile(&[1, 2, 3, 4, 5]);
        sw.begin(entries(&[1, 2, 3, 4, 5]), None, false, 0); // chosen: 1, 3 columns
        sw.arrow(Dir::Right, 3);
        assert_eq!(sw.chosen(), Some(2));
        sw.arrow(Dir::Down, 3);
        assert_eq!(sw.chosen(), Some(5));
        sw.arrow(Dir::Down, 3);
        assert_eq!(sw.chosen(), Some(2), "wrapping to the top of the column");
        sw.arrow(Dir::Left, 3);
        assert_eq!(sw.chosen(), Some(1));
        sw.arrow(Dir::Left, 3);
        assert_eq!(sw.chosen(), Some(3), "wrapping within the row");
        sw.arrow(Dir::Down, 3);
        assert_eq!(sw.chosen(), Some(5), "the short last row: its last entry");
        sw.arrow(Dir::Right, 3);
        assert_eq!(sw.chosen(), Some(4), "wrapping within the short row");
        sw.arrow(Dir::Up, 3);
        assert_eq!(sw.chosen(), Some(1));
    }

    /// The hook's rule: only Alt+Tab (and the box's own keys while it stands) is taken.
    #[test]
    fn only_alt_tab_and_the_open_boxs_keys_are_taken() {
        let base = Press { enabled: true, active: true, alt: true, key: Key::Tab, ..Press::default() };
        assert_eq!(decide_key(base), KeyDecision::Open { shift: false });
        assert_eq!(decide_key(Press { shift: true, ..base }), KeyDecision::Open { shift: true });
        assert_eq!(decide_key(Press { open: true, ..base }), KeyDecision::Step { shift: false });
        assert_eq!(decide_key(Press { open: true, shift: true, ..base }), KeyDecision::Step { shift: true });
        // Not ours: Ctrl+Alt+Tab (AltGr), Win+Alt+Tab, Tab without Alt, the setting
        // off, the bar hidden, an injected key, a Tab release nobody took.
        for p in [
            Press { ctrl: true, ..base },
            Press { win: true, ..base },
            Press { alt: false, ..base },
            Press { enabled: false, ..base },
            Press { active: false, ..base },
            Press { injected: true, ..base },
            Press { up: true, ..base },
        ] {
            assert_eq!(decide_key(p), KeyDecision::Pass, "{p:?}");
        }
        // A taken Tab's release is swallowed; its repeat (holding Tab) steps again.
        assert_eq!(decide_key(Press { up: true, taken: true, ..base }), KeyDecision::Swallow);
        assert_eq!(decide_key(Press { open: true, taken: true, ..base }), KeyDecision::Step { shift: false });
        // While the box stands: Esc, Enter, the arrows and Alt's release are its;
        // without the box they are everybody else's.
        for (key, want) in [
            (Key::Escape, KeyDecision::Cancel),
            (Key::Enter, KeyDecision::Activate),
            (Key::Left, KeyDecision::Arrow(Dir::Left)),
            (Key::Right, KeyDecision::Arrow(Dir::Right)),
            (Key::Up, KeyDecision::Arrow(Dir::Up)),
            (Key::Down, KeyDecision::Arrow(Dir::Down)),
        ] {
            let p = Press { key, open: true, ..base };
            assert_eq!(decide_key(p), want, "{key:?} while open");
            assert_eq!(decide_key(Press { open: false, ..p }), KeyDecision::Pass, "{key:?} while closed");
            assert_eq!(decide_key(Press { up: true, taken: true, ..p }), KeyDecision::Swallow, "{key:?} release");
        }
        let alt_up = Press { key: Key::Alt, up: true, open: true, ..base };
        assert_eq!(decide_key(alt_up), KeyDecision::ReleaseAlt);
        assert_eq!(decide_key(Press { open: false, ..alt_up }), KeyDecision::Pass);
        let alt_down = Press { key: Key::Alt, up: false, open: true, ..base };
        assert_eq!(decide_key(alt_down), KeyDecision::Pass, "Alt going down is never taken");
        // Other keys always pass, open or not.
        assert_eq!(decide_key(Press { key: Key::Other, open: true, ..base }), KeyDecision::Pass);
    }

    /// Layout per look: centred, wrapping at the look's columns, hit-testing the cells,
    /// the title strip only where the look has one, thumbnails only on Vista/7.
    #[test]
    fn layout_per_look_and_hit_testing() {
        let screen = Rect::new(0, 0, 960, 540);
        let classic = layout(Look::Classic(Era::Win95), 3, screen);
        assert_eq!((classic.columns, classic.rows), (3, 1));
        assert_eq!(classic.window.x + classic.window.w / 2, 480, "centred");
        assert!(classic.title.h > 0);
        assert!(classic.cells.iter().all(|c| c.thumb.is_none() && c.icon.w == 32));
        let c = classic.cells[1];
        assert_eq!(classic.hit(c.cell.x + 1, c.cell.y + 1), Some(1));
        assert_eq!(classic.hit(1, 1), None, "the frame is no cell");
        assert_eq!(classic.hit_screen(classic.window.x + c.cell.x + 1, classic.window.y + c.cell.y + 1), Some(1));

        let many = layout(Look::Classic(Era::Win2000), 15, screen);
        assert_eq!((many.columns, many.rows), (7, 3), "wrapping at seven");
        assert_eq!(many.cells.len(), 15);
        assert!(many.window.w <= screen.w);

        let xp = layout(Look::Xp, 2, screen);
        assert!(xp.title.h > 0 && xp.cells[0].cell.w > classic.cells[0].cell.w);

        for look in [Look::Vista, Look::Seven] {
            let glass = layout(look, 9, screen);
            assert!(glass.title.h == 0, "each cell is labelled instead");
            assert!(glass.cells.iter().all(|c| c.thumb.is_some() && c.label.w > 0));
            assert!(glass.window.w <= screen.w, "the box fits the screen: {:?}", glass.window);
            let t = glass.cells[8].thumb.unwrap();
            assert_eq!(glass.hit(t.x + 2, t.y + 2), Some(8));
        }
        // A narrow screen: fewer columns, still inside it.
        let narrow = layout(Look::Seven, 6, Rect::new(100, 0, 320, 540));
        assert!(narrow.columns < 6 && narrow.window.w <= 320 && narrow.window.x >= 100);
        // One window, and the look of each style (3.1: none).
        assert_eq!(layout(Look::Classic(Era::Win98), 1, screen).cells.len(), 1);
        assert_eq!(Look::of(Era::Win95, BarStyle::Classic), Some(Look::Classic(Era::Win95)));
        assert_eq!(Look::of(Era::Win2000, BarStyle::Xp), Some(Look::Xp));
        assert_eq!(Look::of(Era::Win2000, BarStyle::Vista), Some(Look::Vista));
        assert_eq!(Look::of(Era::Win2000, BarStyle::Seven), Some(Look::Seven));
        assert_eq!(Look::of(Era::Win95, BarStyle::Win31), None);
    }

    /// Painting each look does not panic, fills the box, and marks the chosen cell
    /// differently from the others (with and without icons and thumbnails).
    #[test]
    fn painting_each_look_marks_the_choice() {
        let screen = Rect::new(0, 0, 960, 540);
        let icon = Icon { width: 32, height: 32, pixels: vec![0xFF20_60C0; 32 * 32] };
        for look in [Look::Classic(Era::Win95), Look::Classic(Era::Win2000), Look::Xp, Look::Vista, Look::Seven] {
            let l = layout(look, 3, screen);
            let theme = crate::theme::bar_theme(Era::Win2000, crate::theme::Depth::TrueColor, match look {
                Look::Classic(era) => {
                    let _ = era;
                    BarStyle::Classic
                }
                Look::Xp => BarStyle::Xp,
                Look::Vista => BarStyle::Vista,
                Look::Seven => BarStyle::Seven,
            });
            let theme = if look == Look::Classic(Era::Win95) { crate::theme::theme(Era::Win95) } else { theme };
            let regular = crate::text::stored(theme.font_face, theme.font_px, false)
                .unwrap_or_else(|| crate::text::segoe(12, false).clone());
            let bold = crate::text::stored(theme.font_face, theme.font_px, true).unwrap_or_else(|| regular.clone());
            let fonts = Fonts { regular: &regular, bold: &bold };
            let shown = [
                Shown { title: "First window", icon: Some(&icon), thumbnail: true },
                Shown { title: "Second window with a rather long title that must be cut", icon: None, thumbnail: false },
                Shown { title: "Third", icon: Some(&icon), thumbnail: false },
            ];
            let mut fb = Framebuffer::new(l.window.w, l.window.h, 0);
            paint(&mut fb, theme, &fonts, &l, &shown, 1);
            assert!(fb.pixels.iter().all(|&p| p != 0), "{look:?}: the box is painted whole");
            // The chosen cell's corner differs from an unchosen one's.
            let (a, b) = (l.cells[0].cell, l.cells[1].cell);
            assert_ne!(fb.get(a.x + 2, a.y + 2), fb.get(b.x + 2, b.y + 2), "{look:?}: the choice is marked");
        }
    }
}
