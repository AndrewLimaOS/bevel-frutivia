//! Program Manager in Windows 3.1's look (2026-12-10; decisions.md, "Windows 3.1 look"): the shell
//! of the 3.1 style. Its groups and their items, where the groups are inside its window (MDI: open,
//! as icons along the bottom, or one maximized), and how all of it is painted, measured on the 3.1
//! Reference PC's captures (01 to 22, 30b, S12; docs/theme-spec.md, "Windows 3.1").
//!
//! - The main window: 3.1's sizable frame, the caption "Program Manager" (with a group maximized
//!   inside: "Program Manager - [Main]", the group's system box at the menu bar's left and its
//!   restore button at the right), the menu bar File / Options / Window / Help, and the MDI client,
//!   white (AppWorkspace).
//! - A group window: the same frame with the child's short system-menu bar, minimize and maximize,
//!   white inside, scroll bars when its items reach past its inside.
//! - Items: 32 x 32 pictures on a grid 75 wide and 72 high (Desktop > Icons Spacing 75), the picture
//!   23 in from the cell's left and 2 below its top, the label in MS Sans Serif 8 wrapped as the
//!   desktop's (`win31::desktop::wrap`), the chosen item's label in a navy box one row taller above
//!   and below its letters and 3 wider on each side.
//! - A group as an icon: 3.1's group picture on the desktop's grid, counted from the client's
//!   bottom-left (`win31::desktop::picture_at` with the client's size).
//!
//! Version 1 is read-only (Bevel95's choice): File's New, Move, Copy, Delete and Properties are
//! shown grayed; items keep the places their group was arranged in (dragging an item is not built).

pub mod menus;
pub mod notify;
pub mod source;
pub mod state;
pub mod window;

use crate::fb::{Framebuffer, Icon, Rect};
use crate::text::Font;
use crate::win31::controls::{self, SCROLL_W};
use crate::win31::frame::{self, Buttons, Frame, Kind};
use crate::win31::{self, BLACK, DEFAULT, Scheme};

/// The main window's title.
pub const TITLE: &str = "Program Manager";
/// The item grid: Desktop > Icons Spacing 75, rows 72 apart (captures 02, 19).
pub const CELL: (i32, i32) = (75, 72);
/// An item's picture in its cell: 23 from the left, 2 from the top (capture 02: File Manager's
/// picture at 99,115 in Main's inside at 76,113).
pub const ICON_X: i32 = 23;
pub const ICON_Y: i32 = 2;
/// From the picture's top to its label's letters (the navy box starts a row higher).
pub const LABEL_Y: i32 = 34;
/// The step of Window > Cascade: a group's caption and frame (capture 17: 22 right and down).
pub const CASCADE_STEP: i32 = 22;
/// Program Manager's window at first start on a 640 x 480 screen (capture 02).
pub const FIRST_PLACE: Rect = Rect::new(68, 48, 512, 336);
/// Main's window at first start, in the client (capture 02).
pub const FIRST_MAIN: Rect = Rect::new(0, 0, 416, 202);

/// One item of a group: its name, what it starts, and its picture (32 x 32 in 3.1's 16 colors;
/// `None`: 3.1's picture of a program without one).
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub name: String,
    pub target: String,
    pub picture: Option<Icon>,
}

impl Item {
    pub fn new(name: &str, target: &str, picture: Option<Icon>) -> Item {
        Item { name: name.to_string(), target: target.to_string(), picture }
    }
}

/// One group window.
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub name: String,
    pub items: Vec<Item>,
    /// Its window, restored, in the MDI client's coordinates.
    pub rect: Rect,
    /// Shown as an icon at the bottom of the client.
    pub minimized: bool,
    /// The chosen item.
    pub selected: usize,
    /// How far its inside is scrolled (right, down).
    pub scroll: (i32, i32),
    /// The columns its items are arranged in (Arrange Icons, Auto Arrange: as many as fit).
    pub cols: usize,
}

impl Group {
    pub fn new(name: &str, items: Vec<Item>, rect: Rect, minimized: bool) -> Group {
        let mut g = Group { name: name.to_string(), items, rect, minimized, selected: 0, scroll: (0, 0), cols: 1 };
        g.arrange();
        g
    }

    /// The items arranged in as many columns as fit the group's inside (3.1's Arrange Icons).
    pub fn arrange(&mut self) {
        let inside = group_frame(self.rect, false, false).client;
        self.cols = (inside.w / CELL.0).max(1) as usize;
        self.scroll = (0, 0);
    }

    /// Item `i`'s cell in the group's inside, unscrolled.
    pub fn cell(&self, i: usize) -> Rect {
        let cols = self.cols.max(1);
        Rect::new((i % cols) as i32 * CELL.0, (i / cols) as i32 * CELL.1, CELL.0, CELL.1)
    }

    /// How far the items reach (right, down), unscrolled.
    pub fn extent(&self) -> (i32, i32) {
        if self.items.is_empty() {
            return (0, 0);
        }
        let cols = self.cols.max(1).min(self.items.len());
        let rows = self.items.len().div_ceil(self.cols.max(1));
        (cols as i32 * CELL.0, rows as i32 * CELL.1)
    }
}

/// Options' three check items.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
    pub auto_arrange: bool,
    pub minimize_on_use: bool,
    /// 3.1's default was on (capture 04).
    pub save_on_exit: bool,
}

impl Default for Options {
    fn default() -> Options {
        Options { auto_arrange: false, minimize_on_use: false, save_on_exit: true }
    }
}

/// The groups inside Program Manager, where they are and which is in front.
#[derive(Clone, Debug, PartialEq)]
pub struct Desk {
    /// In the Window menu's order.
    pub groups: Vec<usize>,
    pub all: Vec<Group>,
    /// Every group, the one in front (the active one) first.
    pub z: Vec<usize>,
    /// The minimized groups in the order of their places along the bottom.
    pub icons: Vec<usize>,
    /// The open groups are maximized inside the client (only the active one shows).
    pub maximized: bool,
    pub options: Options,
    /// Program Manager is the shell: the bar's style is Windows 3.1's (outside it Exit Windows is
    /// grayed and closing asks nothing: `menus::close_asks`).
    pub shell: bool,
}

impl Desk {
    /// The groups in the Window menu's order: the icons first, then the open ones (capture 05:
    /// 1 Accessories, 2 Games, 3 StartUp, 4 Main), the first open one in front.
    pub fn new(all: Vec<Group>) -> Desk {
        let mut groups: Vec<usize> = (0..all.len()).filter(|&i| all[i].minimized).collect();
        groups.extend((0..all.len()).filter(|&i| !all[i].minimized));
        let icons: Vec<usize> = (0..all.len()).filter(|&i| all[i].minimized).collect();
        let mut z: Vec<usize> = (0..all.len()).filter(|&i| !all[i].minimized).collect();
        z.extend(icons.iter().copied());
        Desk { groups, all, z, icons, maximized: false, options: Options::default(), shell: true }
    }

    /// The active group (in front), if there is any group.
    pub fn active(&self) -> Option<usize> {
        self.z.first().copied()
    }

    /// The group by its name (case ignored).
    pub fn by_name(&self, name: &str) -> Option<usize> {
        self.all.iter().position(|g| g.name.eq_ignore_ascii_case(name))
    }

    /// Makes group `g` the active one (in front). With the groups maximized, an open one shows
    /// maximized in its turn.
    pub fn activate(&mut self, g: usize) {
        if g >= self.all.len() {
            return;
        }
        self.z.retain(|&i| i != g);
        self.z.insert(0, g);
    }

    /// The next group in the Window menu's order (Ctrl+F6, Ctrl+Tab), or the one before.
    pub fn next(&mut self, back: bool) {
        let Some(active) = self.active() else { return };
        // 3.1 goes round the windows in their order behind the one in front: the next is the
        // last of the others with Shift, else the one right behind it.
        if self.z.len() < 2 {
            return;
        }
        let to = if back { self.z[self.z.len() - 1] } else { self.z[1] };
        if !back {
            // The one in front goes to the back.
            self.z.retain(|&i| i != active);
            self.z.push(active);
        }
        self.activate(to);
    }

    /// Minimizes group `g` to an icon (Ctrl+F4 and its minimize button: 3.1's groups closed to
    /// icons); the next group comes forward.
    pub fn minimize(&mut self, g: usize) {
        let Some(group) = self.all.get_mut(g) else { return };
        if group.minimized {
            return;
        }
        group.minimized = true;
        self.icons.push(g);
        // In front stays the icon (3.1 kept an iconified child active).
        self.activate(g);
        if self.open().is_empty() {
            self.maximized = false;
        }
    }

    /// Restores group `g` from its icon (a double-click, Restore, Enter on the icon) and brings it
    /// forward. An icon's place goes to the next (the icons stay lined up: Bevel95's choice).
    pub fn restore(&mut self, g: usize) {
        let Some(group) = self.all.get_mut(g) else { return };
        group.minimized = false;
        self.icons.retain(|&i| i != g);
        self.activate(g);
    }

    /// Maximizes group `g` inside the client (restoring it first if it is an icon).
    pub fn maximize(&mut self, g: usize) {
        self.restore(g);
        self.maximized = true;
    }

    /// The groups that are open (not icons), front first.
    pub fn open(&self) -> Vec<usize> {
        self.z.iter().copied().filter(|&g| !self.all[g].minimized).collect()
    }

    /// The group shown maximized, if the groups are maximized and one is open.
    pub fn maximized_group(&self) -> Option<usize> {
        if !self.maximized {
            return None;
        }
        self.open().first().copied()
    }

    /// The space the open windows are arranged in: the client, less the icons' row at its bottom
    /// while there are icons (3.1 kept it free).
    fn arranging_area(&self, client: (i32, i32)) -> Rect {
        let row = if self.icons.is_empty() { 0 } else { CELL.1 };
        Rect::new(0, 0, client.0, (client.1 - row).max(CELL.1))
    }

    /// Window > Cascade (Shift+F5): the open groups one behind the other, each 22 right of and
    /// below the one behind it, the one in front last; each the client less 22 for every window
    /// (capture 17: four groups 416 x 202 in a client of 504 x 290).
    pub fn cascade(&mut self, client: (i32, i32)) {
        self.maximized = false;
        let open = self.open();
        let area = self.arranging_area(client);
        let n = open.len() as i32;
        let (w, h) = ((area.w - n * CASCADE_STEP).max(120), (area.h - n * CASCADE_STEP).max(60));
        for (k, &g) in open.iter().rev().enumerate() {
            let at = k as i32 * CASCADE_STEP;
            self.all[g].rect = Rect::new(at, at, w, h);
            self.after_resize(g);
        }
    }

    /// Window > Tile (Shift+F4): the open groups side by side in columns (Windows' MDI tiling:
    /// as many columns as the square root of their number, each column filled from the top, the
    /// first column the one in front; capture 16: four groups in two columns of 252 x 145).
    pub fn tile(&mut self, client: (i32, i32)) {
        self.maximized = false;
        let open = self.open();
        let n = open.len();
        if n == 0 {
            return;
        }
        let area = self.arranging_area(client);
        let cols = (1..=n).take_while(|c| c * c <= n).last().unwrap_or(1);
        let rows_in = |col: usize| n / cols + usize::from(col >= cols - n % cols);
        let mut k = 0;
        for col in 0..cols {
            let rows = rows_in(col);
            let x0 = area.w * col as i32 / cols as i32;
            let x1 = area.w * (col as i32 + 1) / cols as i32;
            for row in 0..rows {
                let y0 = area.h * row as i32 / rows as i32;
                let y1 = area.h * (row as i32 + 1) / rows as i32;
                if let Some(&g) = open.get(k) {
                    self.all[g].rect = Rect::new(x0, y0, x1 - x0, y1 - y0);
                    self.after_resize(g);
                }
                k += 1;
            }
        }
    }

    /// Window > Arrange Icons: the group icons lined up (always so: Bevel95 keeps them in line),
    /// and the active open group's items arranged to its width.
    pub fn arrange_icons(&mut self) {
        if let Some(g) = self.open().first().copied() {
            self.all[g].arrange();
        }
    }

    /// A group's window got a new size: with Auto Arrange its items are arranged to it.
    pub fn after_resize(&mut self, g: usize) {
        if self.options.auto_arrange {
            self.all[g].arrange();
        }
        self.clamp_scroll(g);
    }

    /// Keeps a group's scrolling within what its items need.
    pub fn clamp_scroll(&mut self, g: usize) {
        let geometry = self.inside_of(g, None);
        let group = &mut self.all[g];
        let (ew, eh) = group.extent();
        group.scroll.0 = group.scroll.0.clamp(0, (ew - geometry.view.w).max(0));
        group.scroll.1 = group.scroll.1.clamp(0, (eh - geometry.view.h).max(0));
    }

    /// The inside of group `g` and its scroll bars, in the client's coordinates (the whole client
    /// when it is shown maximized, `client` given).
    pub fn inside_of(&self, g: usize, client: Option<(i32, i32)>) -> Inside {
        let group = &self.all[g];
        let full = match client {
            Some((w, h)) if self.maximized_group() == Some(g) => Rect::new(0, 0, w, h),
            _ => group_frame(group.rect, false, false).client,
        };
        inside(full, group.extent())
    }
}

/// A group's inside: where its items show and its scroll bars.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Inside {
    pub view: Rect,
    pub vbar: Option<Rect>,
    pub hbar: Option<Rect>,
}

/// The items' view in `full` with the scroll bars they need (a bar takes room from the other, as
/// Windows' scroll bars do). 3.1 laid a bar's black edges over the lines round the inside (capture
/// 16, Main tiled: the vertical bar 556..572 x 257..360 over the frame's inner line at 572 and the
/// caption's line at 257, the horizontal one 327..556 x 360..376): each takes 16 from the view.
pub fn inside(full: Rect, extent: (i32, i32)) -> Inside {
    let take = SCROLL_W - 1;
    let mut v = extent.1 > full.h;
    let mut h = extent.0 > full.w;
    if v && !h {
        h = extent.0 > full.w - take;
    }
    if h && !v {
        v = extent.1 > full.h - take;
    }
    let view = Rect::new(full.x, full.y, full.w - if v { take } else { 0 }, full.h - if h { take } else { 0 });
    let vbar = v.then(|| Rect::new(full.right() - take, full.y - 1, SCROLL_W, view.h + 2));
    let hbar = h.then(|| Rect::new(full.x - 1, full.bottom() - take, view.w + 2, SCROLL_W));
    Inside { view, vbar, hbar }
}

/// A group window's frame (3.1's child frame with minimize and maximize).
pub fn group_frame(r: Rect, active: bool, _menu: bool) -> frame::Layout {
    let _ = active;
    frame::layout(Kind::Child, r, Buttons { minimize: true, maximize: true, ..Default::default() }, false)
}

/// An item's label: its lines with their places from the text's left, the text's left, and the
/// navy box (capture 02, File Manager: the letters from 85, the box 83..147 x 148..162: 2 wider
/// each side, its letters at its top, 2 rows under them), for a picture at (x, y). As the desktop's
/// labels (`win31::desktop::label_lines_shown`): a word wider than the line is broken, an unchosen
/// label shows at most three lines (3.1 let a long word run over its neighbours: capture L05), the
/// chosen one whole.
pub fn item_label(font: &Font, name: &str, x: i32, y: i32, chosen: bool) -> (Vec<(String, i32)>, i32, Rect) {
    let (lines, w) = win31::desktop::label_lines_shown(font, name, chosen);
    let left = x + 16 - w / 2;
    let n = lines.len() as i32;
    (lines, left, Rect::new(left - 2, y + LABEL_Y - 1, w + 4, font.height * n + 2))
}

/// Paints one item (picture and label) with its picture at (x, y); `chosen`: its label navy.
pub fn paint_item(fb: &mut Framebuffer, item: &Item, x: i32, y: i32, chosen: bool, s: &Scheme, font: &Font) {
    match &item.picture {
        Some(p) => fb.draw_icon(p, x, y),
        None => {
            if let Some(p) = win31::program_picture("program/window") {
                fb.draw_icon(&p, x, y);
            }
        }
    }
    let (lines, left, b) = item_label(font, &item.name, x, y, chosen);
    if chosen {
        fb.fill(b, s.highlight);
    }
    let color = if chosen { s.highlight_text } else { s.window_text };
    for (k, (line, dx)) in lines.iter().enumerate() {
        font.draw(fb, left + dx, b.y + k as i32 * font.height, line, color);
    }
}

/// What Program Manager's window shows besides its groups.
#[derive(Clone, Copy, Debug, Default)]
pub struct Chrome {
    pub active: bool,
    /// The menu title chosen (open, or chosen by the keyboard).
    pub menu: Option<usize>,
    /// A caption button held down.
    pub pressed: Option<frame::Button>,
    /// The main window is maximized on the screen.
    pub zoomed: bool,
}

/// Where the main window's parts are (window coordinates) for a window `size` big.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MainLayout {
    pub frame: frame::Layout,
    pub titles: Vec<Rect>,
    /// With a group maximized: its system box and restore button in the menu bar.
    pub child_box: Option<Rect>,
    pub child_restore: Option<Rect>,
    /// The MDI client.
    pub client: Rect,
}

/// The main window's layout. A maximized window has its frame outside the screen, as Windows put
/// it; the layout is the same.
pub fn main_layout(size: (i32, i32), desk: &Desk) -> MainLayout {
    let r = Rect::new(0, 0, size.0, size.1);
    let frame = frame::layout(Kind::Sizable, r, Buttons { minimize: true, maximize: true, ..Default::default() }, true);
    let bar = frame.menu_bar.unwrap_or(frame.caption);
    let child = desk.maximized_group().is_some();
    let child_box = child.then(|| Rect::new(bar.x, bar.y, 18, frame::MENU_H));
    let child_restore = child.then(|| Rect::new(bar.right() - frame::BUTTON_W, bar.y, frame::BUTTON_W, frame::MENU_H));
    let titles_from = if child { Rect::new(bar.x + 19, bar.y, bar.w - 19, bar.h) } else { bar };
    let titles = frame::menu_titles(win31::system(), titles_from, &menus::TITLES);
    MainLayout { frame, titles, child_box, child_restore, client: frame.client }
}

/// The caption: "Program Manager", or with a group maximized "Program Manager - [Main]".
pub fn caption(desk: &Desk) -> String {
    match desk.maximized_group() {
        Some(g) => format!("{TITLE} - [{}]", desk.all[g].name),
        None => TITLE.to_string(),
    }
}

/// Paints Program Manager's whole window into `fb` (its size).
pub fn paint(fb: &mut Framebuffer, desk: &Desk, chrome: &Chrome, s: &Scheme) {
    let size = (fb.width, fb.height);
    let l = main_layout(size, desk);
    let title = caption(desk);
    let buttons = Buttons { minimize: true, maximize: true, maximized: chrome.zoomed, pressed: chrome.pressed };
    frame::paint(fb, Rect::new(0, 0, size.0, size.1), &Frame { kind: Kind::Sizable, title: &title, active: chrome.active, buttons, menu: true }, s, win31::system());
    frame::paint_menu_titles(fb, s, win31::system(), &menus::TITLES, &l.titles, chrome.menu);
    if let (Some(b), Some(rr)) = (l.child_box, l.child_restore) {
        // The maximized group's system box (the child's short bar) and its restore button.
        win31::draw_rows_part(fb, win31::art!("win31/close"), Rect::new(18, 0, 18, frame::CAPTION_H), b.x, b.y);
        fb.vline(b.right(), b.y, b.h, BLACK);
        win31::draw_rows(fb, win31::art!("win31/restore"), rr.x, rr.y);
    }
    let mut client = Framebuffer::new(l.client.w.max(1), l.client.h.max(1), s.app_workspace);
    paint_client(&mut client, desk, chrome.active, s);
    fb.blit(&client, l.client.x, l.client.y);
}

/// Paints the MDI client (its size): the group icons, then the open groups from back to front; a
/// maximized group covers it all.
pub fn paint_client(fb: &mut Framebuffer, desk: &Desk, frame_active: bool, s: &Scheme) {
    let (cw, ch) = (fb.width, fb.height);
    let small = win31::small();
    if let Some(g) = desk.maximized_group() {
        let geometry = desk.inside_of(g, Some((cw, ch)));
        paint_inside(fb, &desk.all[g], geometry, desk.active() == Some(g), s, small);
        return;
    }
    // The icons, under the windows (capture 31: "icons stay under windows").
    let group_picture = win31::program_picture("program/group");
    // The chosen icon last: its whole label over the others.
    let chosen_at = desk.icons.iter().position(|&g| desk.active() == Some(g));
    let order = (0..desk.icons.len()).filter(|&k| Some(k) != chosen_at).chain(chosen_at);
    for k in order {
        let g = desk.icons[k];
        let (x, y) = win31::desktop::picture_at(k, cw, ch);
        let chosen = Some(k) == chosen_at;
        if let Some(p) = &group_picture {
            win31::desktop::paint_icon(fb, x, y, p, &desk.all[g].name, chosen, s, small);
        }
    }
    let open = desk.open();
    for &g in open.iter().rev() {
        let group = &desk.all[g];
        let active = frame_active && desk.active() == Some(g);
        paint_group(fb, desk, g, active, s);
        let _ = group;
    }
}

/// Paints group `g`'s window (not maximized) into the client `fb`.
fn paint_group(fb: &mut Framebuffer, desk: &Desk, g: usize, active: bool, s: &Scheme) {
    let group = &desk.all[g];
    let r = group.rect;
    if r.w <= 0 || r.h <= 0 {
        return;
    }
    let mut own = Framebuffer::new(r.w, r.h, s.window);
    let local = Rect::new(0, 0, r.w, r.h);
    let buttons = Buttons { minimize: true, maximize: true, ..Default::default() };
    frame::paint(&mut own, local, &Frame { kind: Kind::Child, title: &group.name, active, buttons, menu: false }, s, win31::system());
    let full = group_frame(local, active, false).client;
    let geometry = inside(full, group.extent());
    own.fill(full, s.window);
    paint_inside(&mut own, group, geometry, desk.active() == Some(g), s, win31::small());
    fb.blit(&own, r.x, r.y);
}

/// Paints a group's items into `geometry.view` (clipped to it) and its scroll bars.
fn paint_inside(fb: &mut Framebuffer, group: &Group, geometry: Inside, active: bool, s: &Scheme, font: &Font) {
    let view = geometry.view;
    let mut items = Framebuffer::new(view.w.max(1), view.h.max(1), s.window);
    // The chosen item last: its whole label over the others (3.1 drew it on top: capture L06).
    let chosen = (active && group.selected < group.items.len()).then_some(group.selected);
    let order = (0..group.items.len()).filter(|&i| Some(i) != chosen).chain(chosen);
    for i in order {
        let item = &group.items[i];
        let cell = group.cell(i);
        let (x, y) = (cell.x + ICON_X - group.scroll.0, cell.y + ICON_Y - group.scroll.1);
        if y > view.h || y + CELL.1 < 0 || x > view.w + CELL.0 || x + CELL.0 < -CELL.0 {
            continue;
        }
        paint_item(&mut items, item, x, y, Some(i) == chosen, s, font);
    }
    fb.blit(&items, view.x, view.y);
    let (ew, eh) = group.extent();
    if let Some(bar) = geometry.vbar {
        let thumb = thumb_at(group.scroll.1, eh - view.h, bar.h);
        controls::vscroll(fb, bar, Some(thumb), None, s);
    }
    if let Some(bar) = geometry.hbar {
        let thumb = thumb_at(group.scroll.0, ew - view.w, bar.w);
        controls::hscroll(fb, bar, Some(thumb), s);
    }
    if let (Some(v), Some(h)) = (geometry.vbar, geometry.hbar) {
        // The corner between the two bars: silver in a black line (capture 16).
        let corner = Rect::new(v.x, h.y, v.w, h.h);
        fb.fill(corner, DEFAULT.button_face);
        win31::outline(fb, corner, BLACK);
    }
}

/// Where a thumb stands for `at` of `range` in a bar `length` long.
fn thumb_at(at: i32, range: i32, length: i32) -> i32 {
    let travel = controls::thumb_travel(length);
    if range <= 0 { 0 } else { at.clamp(0, range) * travel / range }
}

/// What a point of the client hits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClientHit {
    /// A group's icon.
    Icon(usize),
    /// A group's caption (not its buttons).
    Caption(usize),
    SystemBox(usize),
    Minimize(usize),
    Maximize(usize),
    /// A group's sizing border, with the edges it moves (left, top, right, bottom).
    Border(usize, [bool; 4]),
    /// A group's item.
    Item(usize, usize),
    /// A group's scroll bars: vertical or not, and the part (0 back, 1 forward, 2 page back,
    /// 3 page forward, 4 the thumb).
    Scroll(usize, bool, u8),
    /// A group's inside, not on an item.
    Inside(usize),
}

/// What (x, y) of a client `client` big hits, the windows in front first.
pub fn client_hit(desk: &Desk, client: (i32, i32), x: i32, y: i32) -> Option<ClientHit> {
    let small = win31::small();
    if let Some(g) = desk.maximized_group() {
        return inside_hit(desk, g, desk.inside_of(g, Some(client)), x, y);
    }
    for &g in &desk.open() {
        let r = desk.all[g].rect;
        if !r.contains(x, y) {
            continue;
        }
        let l = group_frame(r, false, false);
        if l.system_box.contains(x, y) {
            return Some(ClientHit::SystemBox(g));
        }
        if l.minimize.is_some_and(|m| m.contains(x, y)) {
            return Some(ClientHit::Minimize(g));
        }
        if l.maximize.is_some_and(|m| m.contains(x, y)) {
            return Some(ClientHit::Maximize(g));
        }
        let border = frame::SIZABLE;
        let edges = [x < r.x + border, y < r.y + border, x >= r.right() - border, y >= r.bottom() - border];
        if edges.contains(&true) {
            // Within 22 of a corner the corner's two edges (3.1's corner sections).
            let near = |a: i32, lo: i32, hi: i32| (a < lo + 22, a >= hi - 22);
            let (nl, nr) = near(x, r.x, r.right());
            let (nt, nb) = near(y, r.y, r.bottom());
            let e = [edges[0] || ((edges[1] || edges[3]) && nl), edges[1] || ((edges[0] || edges[2]) && nt), edges[2] || ((edges[1] || edges[3]) && nr), edges[3] || ((edges[0] || edges[2]) && nb)];
            return Some(ClientHit::Border(g, e));
        }
        if l.caption.contains(x, y) || (y >= l.caption.y && y <= l.caption.bottom()) {
            return Some(ClientHit::Caption(g));
        }
        return inside_hit(desk, g, desk.inside_of(g, None), x, y).or(Some(ClientHit::Inside(g)));
    }
    // The chosen icon first: its whole label lies over the others.
    let chosen_at = desk.icons.iter().position(|&g| desk.active() == Some(g));
    for k in chosen_at.into_iter().chain((0..desk.icons.len()).filter(|&k| Some(k) != chosen_at)) {
        let g = desk.icons[k];
        let (px, py) = win31::desktop::picture_at(k, client.0, client.1);
        let (_, b) = win31::desktop::label_box_shown(small, &desk.all[g].name, px, py, Some(k) == chosen_at, None);
        if Rect::new(px, py, 32, 32).contains(x, y) || b.contains(x, y) {
            return Some(ClientHit::Icon(g));
        }
    }
    None
}

fn inside_hit(desk: &Desk, g: usize, geometry: Inside, x: i32, y: i32) -> Option<ClientHit> {
    let group = &desk.all[g];
    let (ew, eh) = group.extent();
    for (vertical, bar, range, at) in [(true, geometry.vbar, eh - geometry.view.h, group.scroll.1), (false, geometry.hbar, ew - geometry.view.w, group.scroll.0)] {
        let Some(bar) = bar else { continue };
        if !bar.contains(x, y) {
            continue;
        }
        let (pos, start, length) = if vertical { (y, bar.y, bar.h) } else { (x, bar.x, bar.w) };
        let along = pos - start;
        let part = if along < SCROLL_W {
            0
        } else if along >= length - SCROLL_W {
            1
        } else {
            let thumb = SCROLL_W - 1 + thumb_at(at, range, length);
            if along < thumb {
                2
            } else if along < thumb + SCROLL_W {
                4
            } else {
                3
            }
        };
        return Some(ClientHit::Scroll(g, vertical, part));
    }
    if !geometry.view.contains(x, y) {
        return None;
    }
    let small = win31::small();
    let (lx, ly) = (x - geometry.view.x + group.scroll.0, y - geometry.view.y + group.scroll.1);
    // The chosen item first: its whole label lies over the others.
    let chosen = (desk.active() == Some(g) && group.selected < group.items.len()).then_some(group.selected);
    for i in chosen.into_iter().chain((0..group.items.len()).filter(|&i| Some(i) != chosen)) {
        let cell = group.cell(i);
        let (px, py) = (cell.x + ICON_X, cell.y + ICON_Y);
        let (_, _, b) = item_label(small, &group.items[i].name, px, py, Some(i) == chosen);
        if Rect::new(px, py, 32, 32).contains(lx, ly) || b.contains(lx, ly) {
            return Some(ClientHit::Item(g, i));
        }
    }
    Some(ClientHit::Inside(g))
}

/// The groups as Bevel95 makes them the first time (no progman.txt): Main open where 3.1's Setup
/// left it, the rest as icons (capture 02).
pub fn first_desk(groups: Vec<(String, Vec<Item>)>) -> Desk {
    let all: Vec<Group> = groups
        .into_iter()
        .enumerate()
        .map(|(k, (name, items))| {
            let main = name.eq_ignore_ascii_case(MAIN);
            let at = if main { 0 } else { (k as i32 % 6) * CASCADE_STEP };
            let rect = Rect::new(FIRST_MAIN.x + at, FIRST_MAIN.y + at, FIRST_MAIN.w, FIRST_MAIN.h);
            Group::new(&name, items, rect, !main)
        })
        .collect();
    Desk::new(all)
}

/// The names of 3.1's own groups.
pub const MAIN: &str = "Main";
pub const ACCESSORIES: &str = "Accessories";
pub const GAMES: &str = "Games";
pub const STARTUP: &str = "StartUp";
/// Programs that stood loose in the Programs menu (3.1's Setup named its group so).
pub const APPLICATIONS: &str = "Applications";

#[cfg(test)]
mod tests {
    use super::*;

    fn items(n: usize) -> Vec<Item> {
        (0..n).map(|i| Item::new(&format!("Item {i}"), "x", None)).collect()
    }

    fn four() -> Desk {
        first_desk(vec![
            (MAIN.to_string(), items(7)),
            (ACCESSORIES.to_string(), items(13)),
            (GAMES.to_string(), items(2)),
            (STARTUP.to_string(), Vec::new()),
        ])
    }

    #[test]
    fn the_first_start_is_the_captures() {
        let d = four();
        // Capture 05's Window menu: 1 Accessories, 2 Games, 3 StartUp, 4 Main.
        let names: Vec<&str> = d.groups.iter().map(|&g| d.all[g].name.as_str()).collect();
        assert_eq!(names, ["Accessories", "Games", "StartUp", "Main"]);
        assert_eq!(d.active(), d.by_name(MAIN));
        // Main shows five items a row (capture 02).
        assert_eq!(d.all[d.by_name(MAIN).unwrap()].cols, 5);
        let l = main_layout((FIRST_PLACE.w, FIRST_PLACE.h), &d);
        assert_eq!(l.client, Rect::new(4, 42, 504, 290), "the client 72..575 x 90..379 of capture 02");
    }

    #[test]
    fn cascade_and_tile_are_the_captures() {
        let mut d = four();
        for g in [d.by_name(ACCESSORIES).unwrap(), d.by_name(GAMES).unwrap(), d.by_name(STARTUP).unwrap()] {
            d.restore(g);
        }
        // Capture 17: StartUp in front, Main at the back.
        d.cascade((504, 290));
        let s = d.by_name(STARTUP).unwrap();
        assert_eq!(d.all[s].rect, Rect::new(66, 66, 416, 202));
        assert_eq!(d.all[d.by_name(MAIN).unwrap()].rect, Rect::new(0, 0, 416, 202));
        // Capture 16: two columns, StartUp top left, Games below it, Accessories top right.
        d.z = vec![s, d.by_name(GAMES).unwrap(), d.by_name(ACCESSORIES).unwrap(), d.by_name(MAIN).unwrap()];
        d.tile((504, 290));
        assert_eq!(d.all[s].rect, Rect::new(0, 0, 252, 145));
        assert_eq!(d.all[d.by_name(GAMES).unwrap()].rect, Rect::new(0, 145, 252, 145));
        assert_eq!(d.all[d.by_name(ACCESSORIES).unwrap()].rect, Rect::new(252, 0, 252, 145));
        assert_eq!(d.all[d.by_name(MAIN).unwrap()].rect, Rect::new(252, 145, 252, 145));
    }

    #[test]
    fn groups_minimize_restore_and_take_turns() {
        let mut d = four();
        let main = d.by_name(MAIN).unwrap();
        let games = d.by_name(GAMES).unwrap();
        d.restore(games);
        assert_eq!(d.active(), Some(games));
        d.next(false);
        assert_eq!(d.active(), Some(main), "Ctrl+F6: the one behind comes forward");
        d.minimize(main);
        assert!(d.all[main].minimized && d.icons.ends_with(&[main]));
        d.maximize(games);
        assert_eq!(d.maximized_group(), Some(games));
        assert_eq!(caption(&d), "Program Manager - [Games]");
    }

    #[test]
    fn a_click_finds_the_item_and_the_icons() {
        let d = four();
        let main = d.by_name(MAIN).unwrap();
        // Main's inside starts at 4,23 in the client; its first picture at 23,2 in there.
        assert_eq!(client_hit(&d, (504, 290), 4 + 23 + 5, 23 + 2 + 5), Some(ClientHit::Item(main, 0)));
        assert_eq!(client_hit(&d, (504, 290), 10, 10), Some(ClientHit::SystemBox(main)));
        // The first icon at 23,220 (capture 02: Accessories' picture at 95,310 on the screen).
        assert_eq!(win31::desktop::picture_at(0, 504, 290), (23, 220));
        assert_eq!(client_hit(&d, (504, 290), 30, 230), Some(ClientHit::Icon(d.icons[0])));
    }

    #[test]
    fn scroll_bars_come_when_the_items_do_not_fit() {
        let full = Rect::new(0, 0, 200, 100);
        assert_eq!(inside(full, (150, 90)).vbar, None);
        let i = inside(full, (150, 216));
        assert!(i.vbar.is_some() && i.hbar.is_none());
        assert_eq!(i.view.w, 200 - (SCROLL_W - 1));
        assert_eq!(i.vbar, Some(Rect::new(184, -1, SCROLL_W, 102)));
        let both = inside(full, (375, 216));
        assert!(both.vbar.is_some() && both.hbar.is_some());
    }
}
