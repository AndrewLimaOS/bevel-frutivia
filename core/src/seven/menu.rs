//! Windows 7's Start menu, Basic's and Aero's: its layout and its painting at every scale Bevel95
//! offers, by Windows 7's own rule (brief 119; `private/probes/win7-pc/scales.md`, "The general rule"): laid
//! out anew at the scale, the letters drawn at their size, Windows' own picture where one exists for
//! the scale (the largest not above it, drawn at its size: the user tile's frame, the arrows and the
//! Shut down glyph), every other part ONE 100% theme picture as a nine-grid (its sizing margins
//! copied 1:1, its middle stretched nearest neighbour), so every line stays one pixel wide.
//!
//! The assembly, found on the owner's Windows 7 at 100, 125, 150, 175 and 200% and at the two
//! heights seen at 100% (476 and a published screenshot's 485 rows):
//!
//! - the left part (x 0 .. `left_w`: the frame, the white pane, the two columns between the panes)
//!   is the theme's 781 down to the line above All Programs (its last row is that line's row), 771
//!   for All Programs' rows below it, and 783 for the search band at the bottom;
//! - the right part (`left_w` .. the menu's width: the right column and the right edge) is 777 down
//!   to the search band's top and 769 beside the band;
//! - over them: the line (766, at its size), the right column's separators (762, at its size), the
//!   user tile (explorer.exe's frame for the scale over the stock user picture), a program row under
//!   the pointer (795), All Programs under the pointer (756), a right-column entry under the pointer
//!   (803), the Shut down button (787) and its arrow part (767) with the glyph for the scale, the
//!   search box (the theme's SearchBox picture 864 with its light ring, since brief 120 step 5;
//!   before, cuts per scale) with its magnifier (a cut per DPI).
//!
//! Columns are taken from the source column under each one's centre, rows by Windows' own rounding
//! for rows (`(k * sn + (sn - 1) / 2) / dn`; found on the hover pictures, which shrink).
//!
//! PROVISIONAL: the letters (plain Tahoma standing in for Segoe UI 9 pt with ClearType; the search
//! hint upright, as the core has no italic), their colours; past 200% every measured length goes on
//! by its last step; the user's picture shrunk by GDI+ (about 95% of its pixels as Windows's).

use super::Dpi;
use crate::art::Look;
use crate::fb::{Framebuffer, Icon, Rect};
use crate::text::Font;

/// The menu's width and its height on the owner's PC at 100% (ten programs, no Games line).
pub const W: i32 = 411;
pub const MEASURED_H: i32 = 476;
/// The left pane starts here at every scale (the frame's 9 columns).
pub const PANE_X: i32 = 9;
/// The first program row's top and the right column's first entry's when the user tile does not
/// show (at every scale).
pub const FIRST_ROW: i32 = 11;
/// A program row's picture: 2 in from its row's left and top.
pub const ROW_ICON_IN: i32 = 2;
/// Colors: the bottom border, the letters (PROVISIONAL: Windows smooths them; these are the plain
/// colors they are drawn in).
pub const BORDER: u32 = 0xFF3A_434D;
/// The program names' ink (the theme's StartPanelPriv part 6: 282828, as the captures show),
/// All Programs' (part 2: black).
pub const PANE_TEXT: u32 = 0xFF28_2828;
pub const ALL_TEXT: u32 = 0xFF00_0000;
pub const RIGHT_TEXT: u32 = 0xFFFF_FFFF;
pub const HINT_TEXT: u32 = 0xFF6D_6D6D;
pub const SHUT_TEXT: u32 = 0xFFFF_FFFF;

/// A value measured at 100..200% (`table[q - 4]`), carried on past 200% by its last step.
const fn measured(q: i32, table: [i32; 5]) -> i32 {
    if q <= 8 { table[(q - 4) as usize] } else { table[4] + (table[4] - table[3]) * (q - 8) }
}

/// Every length of the menu at a scale, in the screen's own pixels. Formulas where the five
/// measured scales show one (marked), tables for what follows Segoe UI's own widths.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Geo {
    pub dpi: Dpi,
    /// The left part (frame, pane, the two columns between the panes): 261 at 100% (formula:
    /// 261 × the scale, rounded down: 326, 391, 456, 522 measured).
    pub left_w: i32,
    /// The right part (the right column and its 2-column edge): 150 × the scale, rounded down.
    pub right_w: i32,
    pub width: i32,
    /// The white pane's width (the left part less the frame's 9 and the 2 between the panes).
    pub pane_w: i32,
    /// A program's picture (Windows' large icon: 8 per quarter) and the left rows' pitch (+6).
    pub icon: i32,
    pub pitch: i32,
    /// The right column's entries' pitch (8 per quarter + 3).
    pub entry_pitch: i32,
    /// All Programs' rows below the line (30 + 7.5 per quarter, rounded down: 37, 45, 52, 60).
    pub all_h: i32,
    /// The search box and the Shut down button (22 + 13.5 per quarter, rounded down: 35, 49, 62, 76);
    /// the search band is it and 32 (12 above, 20 below).
    pub box_h: i32,
    pub band_h: i32,
    /// All Programs opened in place (brief 120): a row's picture (Windows' small icon: 4 per
    /// quarter), the rows' pitch (measured: 19, 24, 29, 34, 36), how far a folder's rows stand
    /// further in (the tree view's rule: the picture and 3; 19 at 100% measured), and
    /// the scroll bar's width (Windows' 17 at the scale, rounded: 21, 26, 30, 34).
    pub small: i32,
    pub list_pitch: i32,
    pub indent: i32,
    pub scroll_w: i32,
    /// How wide the theme pictures' one-pixel margin lines are drawn (`seven::thick_lines`: 1 as
    /// Windows 7; Bevel95's own option draws them 2 or 3 wide).
    pub thick: i32,
    /// Aero's pictures, to be laid over DWM's glass (`SevenMenu::aero`).
    pub aero: bool,
    /// The menu's first row in its window: 0, or under Aero with the tile `tile_above` (the tile
    /// stands above the menu, in the window).
    pub top: i32,
}

impl Geo {
    pub const fn of(dpi: Dpi) -> Geo {
        let q = dpi.quarters();
        let left_w = 261 * q / 4;
        let right_w = 150 * q / 4;
        let box_h = 22 + 27 * (q - 4) / 2;
        Geo {
            dpi,
            left_w,
            right_w,
            width: left_w + right_w,
            pane_w: left_w - 11,
            icon: dpi.icon(),
            pitch: dpi.icon() + 6,
            entry_pitch: dpi.icon() + 3,
            all_h: 30 + 15 * (q - 4) / 2,
            box_h,
            band_h: box_h + 32,
            small: 4 * q,
            // (past 200% the picture and 4, as at 200%: PROVISIONAL)
            list_pitch: if q <= 8 { measured(q, [19, 24, 29, 34, 36]) } else { 4 * q + 4 },
            indent: 4 * q + 3,
            scroll_w: (17 * q + 2) / 4,
            thick: 1,
            aero: false,
            top: 0,
        }
    }

    /// Where a row's picture stands below the row's top: centred in the row (the upper row of an
    /// odd remainder; the owner's captures at 100..200%).
    pub const fn list_icon_down(&self) -> i32 {
        (self.list_pitch - self.small) / 2
    }

    /// The pane's last column.
    pub const fn pane_last(&self) -> i32 {
        PANE_X + self.pane_w - 1
    }

    /// The menu's own height: Windows' room for ten programs (476 at 100%).
    pub const fn natural_height(&self) -> i32 {
        FIRST_ROW + 10 * self.pitch + 1 + self.all_h + self.band_h
    }

    /// The user tile's frame side: explorer.exe's 64, 80, 96, 128, the largest not above the scale.
    pub const fn tile(&self) -> i32 {
        match self.dpi.quarters() {
            8.. => 128,
            6 | 7 => 96,
            5 => 80,
            _ => 64,
        }
    }

    /// The right column's first entry's top while the tile shows (75 at 100%, 93 and 112 at 125
    /// and 150% measured; 18.5 per quarter, rounded down, PROVISIONAL past 150%: Windows at 175
    /// and 200% had no room for the tile on the owner's screen).
    pub const fn first_entry(&self) -> i32 {
        75 + 37 * (self.dpi.quarters() - 4) / 2
    }

    /// Under Aero the tile stands this far above the menu (28 at 100%, 56 at 200%: Windows' own
    /// window for it, measured 2026-12-09 on Windows 7 Ultimate at 96 and 192 DPI) and the right
    /// column's first entry starts at `aero_first_entry` (44 and 88; PROVISIONAL between).
    pub const fn tile_above(&self) -> i32 {
        7 * self.dpi.quarters()
    }

    pub const fn aero_first_entry(&self) -> i32 {
        11 * self.dpi.quarters()
    }

    /// The Shut down button's width with its frame (787) and its arrow part's (767): measured
    /// (Windows fits the button to "Shut down" in Segoe UI at the scale).
    pub const fn shut_widths(&self) -> (i32, i32) {
        let q = self.dpi.quarters();
        (measured(q, [73, 87, 105, 120, 138]), measured(q, [23, 29, 35, 40, 46]))
    }
}

/// A program row of the left pane.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProgramRow {
    pub name: String,
    /// Its picture (the scale's size; a smaller one is centred).
    pub icon: Option<Icon>,
    /// It has a submenu (its recent files: the arrow at the right).
    pub submenu: bool,
}

/// An entry of the right column, below the user's name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RightEntry {
    Item(String),
    Separator,
}

/// A row of All Programs opened in place (brief 120): a program or a folder, `depth` steps in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListRow {
    pub name: String,
    /// Its picture (the scale's small size; a smaller one is centred).
    pub icon: Option<Icon>,
    pub depth: i32,
    pub folder: bool,
    /// Where it is in the Programs tree: the folders' indices down to its folder, and for a
    /// program its index there (the platform's; the painting does not use it).
    pub path: Vec<usize>,
    pub item: Option<usize>,
}

/// All Programs opened in place: every row of its tree as far as its folders are open, the first
/// row shown, and the open folders (by their paths).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct List {
    pub rows: Vec<ListRow>,
    pub top: usize,
    pub open: Vec<Vec<usize>>,
}

/// The part under the pointer or chosen by keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hot {
    Program(usize),
    /// All Programs, or Back while All Programs is open.
    AllPrograms,
    /// A row of All Programs opened in place, by its index in `List::rows`.
    ListRow(usize),
    Search,
    /// The user's name is entry 0; the right column's entries follow, separators counted.
    Right(usize),
    /// Shut down (under the Vista style: the power button), its arrow (Vista's arrow button).
    ShutDown,
    ShutDownArrow,
    /// Vista's lock button (the Vista style's Start menu only).
    Lock,
    /// While the menu searches: a result's spot, by its index in `search::Layout::spots`.
    Result(usize),
}

/// What the menu holds: everything the platform fills.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SevenMenu {
    pub programs: Vec<ProgramRow>,
    pub all_programs: String,
    /// All Programs opened in the left pane, in place of the programs (brief 120), with "Back"
    /// (`back`) in All Programs' row.
    pub list: Option<List>,
    pub back: String,
    pub search_hint: String,
    pub user: String,
    /// The account's own picture for the user tile (`None`: the stock one).
    pub user_picture: Option<std::sync::Arc<Icon>>,
    pub right: Vec<RightEntry>,
    pub shut_down: String,
    pub hot: Option<Hot>,
    /// The part under the pointer is held down.
    pub pressed: bool,
    /// The menu's height in rows (the contributor's at 100%: [`MEASURED_H`]); under Aero its window is
    /// `Geo::top` rows taller, the tile standing above it.
    pub height: i32,
    /// The scale it is drawn for.
    pub dpi: Dpi,
    /// The user tile shows above the right column (Windows leaves it out when the column has no
    /// room for it: the owner's 175% and 200%).
    pub tile: bool,
    /// Bevel95's own "Thicker lines at larger sizes" (brief 120, step 4; Windows 7 never did this).
    pub thick: bool,
    /// Windows Vista's Start menu instead (2026-12-09): the same entries' model, laid out and painted
    /// by `vista_start` (at 100% only); `false` for Windows 7's.
    pub vista: bool,
    /// Vista: the right column's entry (counted as `Hot::Right`) that shows a fold-out arrow.
    pub arrow_entry: Option<usize>,
    /// Under Aero: the theme's composited pictures (`StartPanelComposited`), whose glass parts let
    /// through what the menu is painted on (the caller lays the painting over DWM's glass:
    /// `glass::on_glass`), and the right column's letters as Windows draws letters on glass.
    pub aero: bool,
    /// The menu searching (`super::search`): the results in one pane across the menu, the text in
    /// the box; the right column and the user tile gone.
    pub search: Option<super::search::Search>,
}

impl Default for SevenMenu {
    fn default() -> SevenMenu {
        SevenMenu {
            programs: Vec::new(),
            all_programs: "All Programs".into(),
            list: None,
            back: "Back".into(),
            search_hint: "Search programs and files".into(),
            user: String::new(),
            user_picture: None,
            right: Vec::new(),
            shut_down: "Shut down".into(),
            hot: None,
            pressed: false,
            height: MEASURED_H,
            dpi: Dpi::P100,
            tile: true,
            thick: false,
            vista: false,
            arrow_entry: None,
            aero: false,
            search: None,
        }
    }
}

/// Where the menu and its parts are. Parts are in the menu's own coordinates; `place` is the
/// menu on the screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuLayout {
    pub place: Rect,
    pub geo: Geo,
    /// Each program row: its picture, and its row (the part for pointing and its frame under the
    /// pointer: 2 in from the pane's sides, its pitch less 2 high).
    pub program_icons: Vec<Rect>,
    pub program_rows: Vec<Rect>,
    /// The line above All Programs (its row), All Programs' rows (771), the search band's top.
    pub line_row: i32,
    pub all_rows: Rect,
    pub band_top: i32,
    /// All Programs for pointing and its frame under the pointer.
    pub all_programs: Rect,
    /// The search box (its 1-pixel border; a light ring round it).
    pub search_box: Rect,
    /// The user's name and each entry: its row (for pointing and its frame under the pointer).
    pub entry_rows: Vec<Rect>,
    /// Each separator's first row.
    pub separators: Vec<i32>,
    /// The user tile's frame (empty when it does not show).
    pub tile: Rect,
    /// The Shut down button's picture (787: the button with a ring round it) and its arrow part's
    /// (767), as tall as the search box and its ring.
    pub shut_down: Rect,
    pub shut_down_arrow: Rect,
    /// Vista's lock button (empty in Windows 7's menu).
    pub lock: Rect,
    /// All Programs opened in place: the rows' area (the pane above the line), each row shown (its
    /// index in `List::rows` and its row, cut to the area), its picture's box, and the scroll bar
    /// when the rows do not all fit.
    pub list_area: Rect,
    pub list_rows: Vec<(usize, Rect)>,
    pub list_icons: Vec<Rect>,
    pub scroll: Option<ListScroll>,
}

/// The scroll bar of All Programs opened in place: the whole bar, its two arrow buttons, its
/// thumb; how many rows show whole and how many there are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ListScroll {
    pub bar: Rect,
    pub up: Rect,
    pub down: Rect,
    pub thumb: Rect,
    pub page: usize,
    pub total: usize,
}

impl ListScroll {
    /// The first row shown for the thumb's top at `y` (dragging it).
    pub fn top_for(&self, y: i32) -> usize {
        let range = (self.down.y - self.up.bottom() - self.thumb.h).max(1);
        let rows = self.total.saturating_sub(self.page) as i32;
        let k = (y - self.up.bottom()).clamp(0, range);
        ((k * rows + range / 2) / range) as usize
    }
}

/// How many rows of All Programs show whole in a menu `h` rows high at scale `g`.
pub fn list_page(g: &Geo, h: i32) -> usize {
    let line_row = h - g.band_h - g.all_h - 1;
    ((line_row - FIRST_ROW) / g.list_pitch).max(1) as usize
}

/// `top` kept so that a page of rows never runs past the last row.
pub fn clamp_top(top: usize, total: usize, page: usize) -> usize {
    top.min(total.saturating_sub(page))
}

/// The first row shown so that row `i` shows whole, moving as little as needed.
pub fn top_showing(top: usize, i: usize, page: usize) -> usize {
    if i < top {
        i
    } else if i >= top + page {
        i + 1 - page
    } else {
        top
    }
}

/// The first row shown after folder `i` opened: as far down as needed to show its last row, but
/// never past the folder itself (Windows' tree view, as the owner's capture of Accessories shows).
pub fn top_after_opening(list: &List, i: usize, page: usize) -> usize {
    let depth = list.rows.get(i).map_or(0, |r| r.depth);
    let last = (i + 1..list.rows.len()).take_while(|&k| list.rows[k].depth > depth).last().unwrap_or(i);
    let top = if last >= list.top + page { (last + 1 - page).min(i) } else { list.top };
    clamp_top(top, list.rows.len(), page)
}

/// All Programs' rows' area, each row shown (its index and its row), its pictures' boxes and its
/// scroll bar.
pub(crate) type ListParts = (Rect, Vec<(usize, Rect)>, Vec<Rect>, Option<ListScroll>);

/// The rows of All Programs opened in place, its pictures' boxes and its scroll bar, for `list`
/// in a menu whose line above Back is `line_row`.
pub(crate) fn list_layout(g: &Geo, list: &List, line_row: i32) -> ListParts {
    let area = Rect::new(PANE_X, g.top + FIRST_ROW, g.pane_w, line_row - g.top - FIRST_ROW);
    let page = ((area.h / g.list_pitch).max(1)) as usize;
    let total = list.rows.len();
    let top = clamp_top(list.top, total, page);
    let scroll = (total > page).then(|| {
        let bar = Rect::new(area.right() - g.scroll_w, area.y, g.scroll_w, area.h);
        let button = g.scroll_w;
        let up = Rect::new(bar.x, bar.y, bar.w, button);
        let down = Rect::new(bar.x, bar.bottom() - button, bar.w, button);
        let track = (down.y - up.bottom()).max(0);
        // Windows' rule for the thumb (its MulDiv rounding to the nearest): the track's share of a
        // page (at least 8 per quarter: PROVISIONAL), its place the rows above it.
        let mul_div = |a: i32, b: i32, c: i32| ((2 * a as i64 * b as i64 + c as i64) / (2 * c as i64)) as i32;
        let len = mul_div(track, page as i32, total as i32).max(2 * g.dpi.quarters()).min(track);
        let rows = (total - page) as i32;
        let at = up.bottom() + mul_div(track - len, top as i32, rows);
        ListScroll { bar, up, down, thumb: Rect::new(bar.x, at, bar.w, len), page, total }
    });
    let w = area.w - scroll.map_or(0, |s| s.bar.w);
    let mut rows = Vec::new();
    let mut icons = Vec::new();
    for (k, i) in (top..total).enumerate() {
        let y = area.y + k as i32 * g.list_pitch;
        if y >= area.bottom() {
            break;
        }
        let r = Rect::new(area.x, y, w, g.list_pitch.min(area.bottom() - y));
        let depth = list.rows[i].depth;
        icons.push(Rect::new(area.x + 3 + depth * g.indent, y + g.list_icon_down(), g.small, g.small));
        rows.push((i, r));
    }
    (area, rows, icons, scroll)
}

/// The rows an entry list of the right column takes: each entry's row and each separator's first
/// row, from `first`.
pub(crate) fn entries_from(g: &Geo, right: &[RightEntry], first: i32) -> (Vec<Rect>, Vec<i32>) {
    let x = g.left_w + 7;
    let (w, h) = (g.right_w - 13, g.entry_pitch - 2);
    let mut rows = vec![Rect::new(x, first, w, h)];
    let mut separators = Vec::new();
    let mut next = first + g.entry_pitch;
    for e in right {
        match e {
            RightEntry::Item(_) => {
                rows.push(Rect::new(x, next, w, h));
                next += g.entry_pitch;
            }
            RightEntry::Separator => {
                separators.push(next);
                next += 3;
            }
        }
    }
    (rows, separators)
}

/// The layout of `menu` standing on a taskbar whose top row is `bar_top`.
pub fn layout(menu: &SevenMenu, bar_top: i32) -> MenuLayout {
    if menu.vista {
        return crate::vista_start::layout(menu, bar_top);
    }
    let mut g = Geo::of(menu.dpi);
    g.thick = super::thick_lines(menu.dpi, menu.thick);
    g.aero = menu.aero;
    g.top = if menu.aero && menu.tile { g.tile_above() } else { 0 };
    let h = menu.height + g.top;
    let band_top = h - g.band_h;
    let line_row = band_top - g.all_h - 1;
    let program_rows: Vec<Rect> = (0..menu.programs.len() as i32)
        .map(|k| Rect::new(PANE_X + 2, g.top + FIRST_ROW + g.pitch * k, g.pane_w - 4, g.pitch - 2))
        .collect();
    let program_icons = program_rows.iter().map(|r| Rect::new(r.x + ROW_ICON_IN, r.y + ROW_ICON_IN, g.icon, g.icon)).collect();
    let first = match (menu.tile, menu.aero) {
        (true, true) => g.top + g.aero_first_entry(),
        (true, false) => g.first_entry(),
        _ => FIRST_ROW,
    };
    let (entry_rows, separators) = entries_from(&g, &menu.right, first);
    let t = g.tile();
    let tile_y = if menu.aero { 0 } else { (70 * menu.dpi.quarters() / 4 - t) / 2 };
    let tile = if menu.tile { Rect::new(g.left_w + (g.right_w - t) / 2, tile_y, t, t) } else { Rect::default() };
    let (shut_w, arrow_w) = g.shut_widths();
    let shut_x = g.left_w + 5;
    let (list_area, list_rows, list_icons, scroll) = match &menu.list {
        Some(list) => list_layout(&g, list, line_row),
        None => (Rect::default(), Vec::new(), Vec::new(), None),
    };
    MenuLayout {
        list_area,
        list_rows,
        list_icons,
        scroll,
        place: Rect::new(0, bar_top - h, g.width, h),
        geo: g,
        program_icons,
        program_rows,
        line_row,
        all_rows: Rect::new(0, line_row + 1, g.left_w, g.all_h),
        band_top,
        all_programs: Rect::new(PANE_X + 2, line_row + 4, g.pane_w - 4, g.all_h - 7),
        search_box: Rect::new(21, band_top + 12, g.pane_w - 28, g.box_h),
        entry_rows,
        separators,
        tile,
        shut_down: Rect::new(shut_x, band_top + 11, shut_w, g.box_h + 2),
        shut_down_arrow: Rect::new(shut_x + shut_w, band_top + 11, arrow_w, g.box_h + 2),
        lock: Rect::default(),
    }
}

/// The menu's height and how many programs and right-column lines it keeps, and whether the user
/// tile shows, for `programs` and the right column `right` in a room `max_h` rows high: its own
/// height ([`Geo::natural_height`]) while that fits; shorter, the programs that do not fit go
/// (Windows 7's own way on the owner's screen at 175 and 200%); the user tile goes when the right
/// column does not fit with it (Windows' way too: its entries then start at the top), then the
/// right column's lines from its bottom (Bevel95's rule: never off the screen). All Programs, the
/// search box and Shut down always stay.
pub fn fit(dpi: Dpi, programs: usize, right: &[RightEntry], max_h: i32) -> (i32, usize, usize, bool) {
    let g = Geo::of(dpi);
    let least = FIRST_ROW + g.entry_pitch + 1 + g.all_h + g.band_h;
    let h = max_h.clamp(least, g.natural_height());
    let line = h - g.band_h - g.all_h - 1;
    let p = programs.min(((line - FIRST_ROW).max(0) / g.pitch) as usize);
    let band_top = h - g.band_h;
    let fits = |first: i32, r: usize| {
        let list = trimmed(right, r);
        let (rows, _) = entries_from(&g, &list, first);
        rows.last().is_none_or(|e| e.bottom() <= band_top)
    };
    if fits(g.first_entry(), right.len()) {
        return (h, p, right.len(), true);
    }
    let mut r = right.len();
    while r > 0 && !fits(FIRST_ROW, r) {
        r -= 1;
    }
    (h, p, r, false)
}

/// The first `r` entries of `right`, without separators left at the end.
pub fn trimmed(right: &[RightEntry], r: usize) -> Vec<RightEntry> {
    let mut list: Vec<RightEntry> = right.iter().take(r).cloned().collect();
    while list.last() == Some(&RightEntry::Separator) {
        list.pop();
    }
    list
}

// ---- the pictures ----

/// A picture as stored in bevel-art: its width, one state's height and its bytes (premultiplied
/// for the theme's and explorer.exe's, straight and opaque for the cuts).
#[derive(Clone, Copy)]
pub(super) struct Pic {
    pub(super) w: i32,
    pub(super) h: i32,
    bytes: crate::art::Pic,
}

impl Pic {
    pub(super) const fn new(w: i32, h: i32, bytes: crate::art::Pic) -> Pic {
        Pic { w, h, bytes }
    }

    pub(super) fn px(&self, x: i32, y: i32) -> u32 {
        px(&self.bytes, self.w, x, y)
    }
}

const LEFT: Pic = Pic::new(20, 342, crate::art::pic_exactly::<{ 20 * 342 * 4 }>("seven/menu-left-pm", Look::Win7));
const RIGHT: Pic = Pic::new(9, 373, crate::art::pic_exactly::<{ 9 * 373 * 4 }>("seven/menu-right-pm", Look::Win7));
const ALL: Pic = Pic::new(12, 31, crate::art::pic_exactly::<{ 12 * 31 * 4 }>("seven/menu-all-programs-771-pm", Look::Win7));
pub(super) const BAND: Pic = Pic::new(44, 54, crate::art::pic_exactly::<{ 44 * 54 * 4 }>("seven/menu-band-783-pm", Look::Win7));
const BAND_RIGHT: Pic = Pic::new(3, 54, crate::art::pic_exactly::<{ 3 * 54 * 4 }>("seven/menu-band-right-769-pm", Look::Win7));
const LINE: Pic = Pic::new(232, 1, crate::art::pic_exactly::<{ 232 * 4 }>("seven/menu-line-766-pm", Look::Win7));
const SEPARATOR: Pic = Pic::new(133, 2, crate::art::pic_exactly::<{ 133 * 2 * 4 }>("seven/menu-separator-762-pm", Look::Win7));
// Aero's: the same parts (StartPanelComposited::StartPanelPriv), see-through where the glass shows.
const AERO_LEFT: Pic = Pic::new(20, 342, crate::art::pic_exactly::<{ 20 * 342 * 4 }>("seven/menu-left-811-pm", Look::Win7));
const AERO_RIGHT: Pic = Pic::new(9, 373, crate::art::pic_exactly::<{ 9 * 373 * 4 }>("seven/menu-right-808-pm", Look::Win7));
const AERO_ALL: Pic = Pic::new(12, 31, crate::art::pic_exactly::<{ 12 * 31 * 4 }>("seven/menu-all-programs-806-pm", Look::Win7));
pub(super) const AERO_BAND: Pic = Pic::new(44, 54, crate::art::pic_exactly::<{ 44 * 54 * 4 }>("seven/menu-band-813-pm", Look::Win7));
const AERO_BAND_RIGHT: Pic = Pic::new(3, 54, crate::art::pic_exactly::<{ 3 * 54 * 4 }>("seven/menu-band-right-804-pm", Look::Win7));
const AERO_LINE: Pic = Pic::new(232, 1, crate::art::pic_exactly::<{ 232 * 4 }>("seven/menu-line-816-pm", Look::Win7));
const AERO_SEPARATOR: Pic = Pic::new(133, 2, crate::art::pic_exactly::<{ 133 * 2 * 4 }>("seven/menu-separator-810-pm", Look::Win7));
const ROW_HOT: Pic = Pic::new(7, 74, crate::art::pic_exactly::<{ 7 * 296 * 4 }>("seven/menu-row-hot-795-pm", Look::Win7));
const ALL_HOT: Pic = Pic::new(5, 23, crate::art::pic_exactly::<{ 5 * 115 * 4 }>("seven/menu-all-programs-hot-756-pm", Look::Win7));
const RIGHT_HOT: Pic = Pic::new(73, 30, crate::art::pic_exactly::<{ 73 * 30 * 4 }>("seven/menu-right-hot-pm", Look::Win7));
pub(super) const SHUT: Pic = Pic::new(24, 24, crate::art::pic_exactly::<{ 24 * 72 * 4 }>("seven/menu-shutdown-787-pm", Look::Win7));
const SHUT_ARROW: Pic = Pic::new(23, 24, crate::art::pic_exactly::<{ 23 * 72 * 4 }>("seven/menu-shutdown-arrow-767-pm", Look::Win7));
const GLYPHS: [Pic; 3] = [
    Pic::new(6, 9, crate::art::pic_exactly::<{ 6 * 27 * 4 }>("seven/menu-shutdown-glyph-96-pm", Look::Win7)),
    Pic::new(7, 11, crate::art::pic_exactly::<{ 7 * 33 * 4 }>("seven/menu-shutdown-glyph-120-pm", Look::Win7)),
    Pic::new(8, 13, crate::art::pic_exactly::<{ 8 * 39 * 4 }>("seven/menu-shutdown-glyph-144-pm", Look::Win7)),
];
const ALL_ARROWS: [Pic; 3] = [
    Pic::new(18, 18, crate::art::pic_exactly::<{ 18 * 18 * 4 }>("seven/menu-all-programs-arrow-96-pm", Look::Win7)),
    Pic::new(23, 23, crate::art::pic_exactly::<{ 23 * 23 * 4 }>("seven/menu-all-programs-arrow-120-pm", Look::Win7)),
    Pic::new(29, 29, crate::art::pic_exactly::<{ 29 * 29 * 4 }>("seven/menu-all-programs-arrow-144-pm", Look::Win7)),
];
const SUBMENU_ARROWS: [Pic; 2] = [
    Pic::new(4, 7, crate::art::pic_exactly::<{ 4 * 7 * 4 }>("seven/menu-submenu-arrow-96-pm", Look::Win7)),
    Pic::new(5, 9, crate::art::pic_exactly::<{ 5 * 9 * 4 }>("seven/menu-submenu-arrow-120-pm", Look::Win7)),
];
const TILES: [Pic; 4] = [
    Pic::new(64, 64, crate::art::pic_exactly::<{ 64 * 64 * 4 }>("seven/menu-tile-64-pm", Look::Win7)),
    Pic::new(80, 80, crate::art::pic_exactly::<{ 80 * 80 * 4 }>("seven/menu-tile-80-pm", Look::Win7)),
    Pic::new(96, 96, crate::art::pic_exactly::<{ 96 * 96 * 4 }>("seven/menu-tile-96-pm", Look::Win7)),
    Pic::new(128, 128, crate::art::pic_exactly::<{ 128 * 128 * 4 }>("seven/menu-tile-128-pm", Look::Win7)),
];
const USER_PICTURES: [Pic; 4] = [
    Pic::new(48, 48, crate::art::pic_exactly::<{ 48 * 48 * 4 }>("seven/menu-user-picture-48", Look::Win7)),
    Pic::new(60, 60, crate::art::pic_exactly::<{ 60 * 60 * 4 }>("seven/menu-user-picture-60", Look::Win7)),
    Pic::new(72, 72, crate::art::pic_exactly::<{ 72 * 72 * 4 }>("seven/menu-user-picture-72", Look::Win7)),
    Pic::new(96, 96, crate::art::pic_exactly::<{ 96 * 96 * 4 }>("seven/menu-user-picture-96", Look::Win7)),
];
/// The search box with its light ring (SearchBox part 1, 864: 4 states of 23; brief 120, step 5).
const SEARCH_BOX: Pic = Pic::new(9, 23, crate::art::pic_exactly::<{ 9 * 92 * 4 }>("seven/menu-search-box-864-pm", Look::Win7));
// All Programs opened in place (brief 120).
const BACK_ARROWS: [Pic; 3] = [
    Pic::new(18, 18, crate::art::pic_exactly::<{ 18 * 18 * 4 }>("seven/menu-back-arrow-96-pm", Look::Win7)),
    Pic::new(23, 23, crate::art::pic_exactly::<{ 23 * 23 * 4 }>("seven/menu-back-arrow-120-pm", Look::Win7)),
    Pic::new(29, 29, crate::art::pic_exactly::<{ 29 * 29 * 4 }>("seven/menu-back-arrow-144-pm", Look::Win7)),
];
pub(super) const LIST_HOT: Pic = Pic::new(7, 74, crate::art::pic_exactly::<{ 7 * 74 * 4 }>("seven/menu-list-hot-603-pm", Look::Win7));
const SCROLL_TRACK: Pic = Pic::new(14, 1, crate::art::pic_exactly::<{ 14 * 5 * 4 }>("seven/scroll-track-728-pm", Look::Win7));
const SCROLL_BUTTON: Pic = Pic::new(17, 17, crate::art::pic_exactly::<{ 17 * 340 * 4 }>("seven/scroll-button-717-pm", Look::Win7));
const SCROLL_THUMB: Pic = Pic::new(17, 22, crate::art::pic_exactly::<{ 17 * 110 * 4 }>("seven/scroll-thumb-733-pm", Look::Win7));
/// The arrow glyphs (13, 16, 20 square; 20 states: up 0..3, down 4..7), chosen by the button's
/// side (Windows' least sizes 17, 21, 26).
const SCROLL_GLYPHS: [(i32, Pic); 3] = [
    (17, Pic::new(13, 13, crate::art::pic_exactly::<{ 13 * 260 * 4 }>("seven/scroll-glyph-13-pm", Look::Win7))),
    (21, Pic::new(16, 16, crate::art::pic_exactly::<{ 16 * 320 * 4 }>("seven/scroll-glyph-16-pm", Look::Win7))),
    (26, Pic::new(20, 20, crate::art::pic_exactly::<{ 20 * 400 * 4 }>("seven/scroll-glyph-20-pm", Look::Win7))),
];
const GRIPPERS: [Pic; 3] = [
    Pic::new(9, 10, crate::art::pic_exactly::<{ 9 * 50 * 4 }>("seven/scroll-gripper-96-pm", Look::Win7)),
    Pic::new(11, 12, crate::art::pic_exactly::<{ 11 * 60 * 4 }>("seven/scroll-gripper-120-pm", Look::Win7)),
    Pic::new(14, 16, crate::art::pic_exactly::<{ 14 * 80 * 4 }>("seven/scroll-gripper-144-pm", Look::Win7)),
];
/// The rows' letters (the tree's: the window text, black).
pub const LIST_TEXT: u32 = 0xFF00_0000;

const GLASSES: [Pic; 3] = [
    Pic::new(15, 15, crate::art::pic_exactly::<{ 15 * 15 * 4 }>("seven/menu-search-glass-4", Look::Win7)),
    Pic::new(18, 18, crate::art::pic_exactly::<{ 18 * 18 * 4 }>("seven/menu-search-glass-5", Look::Win7)),
    Pic::new(21, 21, crate::art::pic_exactly::<{ 21 * 21 * 4 }>("seven/menu-search-glass-6", Look::Win7)),
];

/// Windows' own picture for the scale among those made for 96, 120 and 144 DPI (the largest not
/// above it).
fn by_dpi<T: Copy>(dpi: Dpi, pics: &[T]) -> T {
    pics[((dpi.quarters() - 4) as usize).min(pics.len() - 1)]
}

fn px(rgba: &[u8], w: i32, x: i32, y: i32) -> u32 {
    let i = ((y * w + x) * 4) as usize;
    u32::from_be_bytes([rgba[i + 3], rgba[i], rgba[i + 1], rgba[i + 2]])
}

/// A premultiplied pixel over an opaque one, rounded as Windows does.
fn over(dst: u32, src: u32) -> u32 {
    let a = src >> 24;
    let ch = |s: u32| (((src >> s) & 0xFF) + (((dst >> s) & 0xFF) * (255 - a) + 127) / 255).min(255);
    0xFF00_0000 | (ch(16) << 16) | (ch(8) << 8) | ch(0)
}

/// The source column of a nine-grid (margins `a` and `b` kept) for destination column `d` of `dn`:
/// the source column under its centre (Windows' columns; equal to its rows' rule for every stretch
/// the menu makes wider).
pub fn col_of(d: i32, dn: i32, sn: i32, a: i32, b: i32) -> i32 {
    super::stretch_index(d, dn, sn, a, b)
}

/// The source row of a nine-grid (margins `a` and `b` kept) for destination row `d` of `dn`:
/// `(k * sm + (sm - 1) / 2) / dm` in the middle (Windows' rounding for rows: found on the hover
/// pictures, which shrink, at 100% and on every scale's).
pub fn row_of(d: i32, dn: i32, sn: i32, a: i32, b: i32) -> i32 {
    if d < a {
        d
    } else if d >= dn - b {
        sn - (dn - d)
    } else {
        let (sm, dm, k) = (i64::from(sn - a - b), i64::from((dn - a - b).max(1)), i64::from(d - a));
        a + ((k * sm + (sm - 1) / 2) / dm).clamp(0, sm - 1) as i32
    }
}

/// `col_of` with the margins drawn `t` times as wide (Bevel95's "Thicker lines at larger sizes").
pub fn col_t(d: i32, dn: i32, sn: i32, a: i32, b: i32, t: i32) -> i32 {
    super::stretch_thick(d, dn, sn, a, b, t)
}

/// `row_of` with the margins drawn `t` times as tall (each of their rows repeated `t` times).
pub fn row_t(d: i32, dn: i32, sn: i32, a: i32, b: i32, t: i32) -> i32 {
    if t <= 1 {
        return row_of(d, dn, sn, a, b);
    }
    let (a2, b2) = (a * t, b * t);
    if d < a2 {
        (d / t).min(sn - 1)
    } else if d >= dn - b2 {
        (sn - b + (d - (dn - b2)) / t).clamp(0, sn - 1)
    } else {
        let (sm, dm, k) = (i64::from(sn - a - b), i64::from((dn - a2 - b2).max(1)), i64::from(d - a2));
        a + ((k * sm + (sm - 1) / 2) / dm).clamp(0, sm - 1) as i32
    }
}

/// Lays `pic` (one state) at its own width with each of its rows `t` times (a line drawn thicker).
fn at_size_thick(fb: &mut Framebuffer, pic: Pic, x: i32, y: i32, t: i32) {
    for dy in 0..pic.h * t {
        for sx in 0..pic.w {
            fb.over_premultiplied(x + sx, y + dy, pic.px(sx, dy / t));
        }
    }
}

/// Lays state `state` of `pic` as a nine-grid (margins left, right, top, bottom, drawn `t` times
/// as wide) over `r` of `fb`.
pub(super) fn nine(fb: &mut Framebuffer, pic: Pic, state: i32, r: Rect, m: (i32, i32, i32, i32), t: i32) {
    for y in 0..r.h {
        let sy = state * pic.h + row_t(y, r.h, pic.h, m.2, m.3, t);
        for x in 0..r.w {
            let sx = col_t(x, r.w, pic.w, m.0, m.1, t);
            fb.over_premultiplied(r.x + x, r.y + y, pic.px(sx, sy));
        }
    }
}

/// A program row under the pointer (795, state 2) over `r`: a Jump List's entry has it too.
pub(super) fn hot_row(fb: &mut Framebuffer, r: Rect) {
    nine(fb, ROW_HOT, 2, r, (3, 3, 3, 3), 1);
}

/// A box lit as a program row (795, state `state`) over `r`, from its column `from`: a Jump List's
/// place lights its name and its pin in two boxes that share a column.
pub(super) fn hot_box(fb: &mut Framebuffer, r: Rect, state: i32, from: i32) {
    for y in 0..r.h {
        let sy = state * ROW_HOT.h + row_t(y, r.h, ROW_HOT.h, 3, 3, 1);
        for x in from..r.w {
            fb.over_premultiplied(r.x + x, r.y + y, ROW_HOT.px(col_t(x, r.w, ROW_HOT.w, 3, 3, 1), sy));
        }
    }
}

/// Lays state `state` of `pic` at its own size with its top left at (x, y).
pub(super) fn at_size(fb: &mut Framebuffer, pic: Pic, state: i32, x: i32, y: i32) {
    for sy in 0..pic.h {
        for sx in 0..pic.w {
            fb.over_premultiplied(x + sx, y + sy, pic.px(sx, state * pic.h + sy));
        }
    }
}

/// The menu behind its letters and pictures at (x, y) of a menu `h` rows high at scale `g`, laid
/// over the border colour (`part_at` over `BORDER`).
pub fn background(g: &Geo, x: i32, y: i32, h: i32) -> u32 {
    over(BORDER, part_at(g, x, y, h))
}

/// Aero's menu laid on DWM's glass, as Windows 7 shows it: `over_black` the window's painting over
/// black and `coverage` how much of each pixel it covers (`fb::coverage`), `glass` the bare glass
/// behind the menu's rows (from `l.geo.top` down: the tile's rows above stand on the desktop), `at`
/// the window's top-left on its screen of `screen` pixels. Under the menu, wherever the painting
/// covers anything, DWM's glass and its window reflection (`glass::window_reflection`, at 0.75)
/// show through the rest of the pixel (the theme's premultiplied pictures over it) and the pixel is
/// wholly the window's; where it covers nothing the window is see-through. The picture over black
/// and its coverage, as a layered window takes them (measured 2026-12-09 on Windows 7 Ultimate at 96
/// and 192 DPI, on 1920x1080 and 3024x1644 screens: within 1 outside the letters and pictures).
pub fn on_glass(l: &MenuLayout, over_black: &Framebuffer, coverage: &[u8], glass: &Framebuffer, at: (i32, i32), screen: (i32, i32)) -> (Framebuffer, Vec<u8>) {
    let g = &l.geo;
    // DWM's window for the menu is 20 columns a quarter wider than its picture (Windows' own: 491
    // for 411 at 96 DPI); the reflection follows that window's middle.
    let centre = at.0 as f32 + (g.width + 20 * g.dpi.quarters()) as f32 / 2.0;
    let reflection = super::glass::window_reflection(centre, 0.75, screen.0, screen.1);
    let mut out = over_black.clone();
    let mut shares = coverage.to_vec();
    for y in g.top.max(0)..out.height {
        for x in 0..out.width {
            let i = (y * out.width + x) as usize;
            let a = coverage.get(i).copied().unwrap_or(0);
            if a == 0 {
                continue;
            }
            let (grey, alpha) = reflection(at.0 + x, at.1 + y);
            let (p, gl) = (over_black.get(x, y), glass.get(x, y - g.top));
            let ch = |s: u32| {
                let lit = ((gl >> s) & 255) as f32 * (1.0 - alpha) + grey;
                ((((p >> s) & 255) as f32 + lit * f32::from(255 - a) / 255.0 + 0.5) as u32).min(255)
            };
            out.set(x, y, 0xFF00_0000 | ch(16) << 16 | ch(8) << 8 | ch(0));
            shares[i] = 255;
        }
    }
    (out, shares)
}

/// The theme's picture at (x, y) of a window `h` rows high (the menu from `g.top` down) at scale
/// `g`, premultiplied as stored: the left part 781 / 771 / 783, the right part 777 / 769 (Aero's
/// 811 / 806 / 813 and 808 / 804; see the module's notes). The rounded
/// top corners' pixels are see-through there (alpha 0, and a soft edge): `paint` lays them over
/// what the menu is painted on, and the bar's menu window lets what is behind it through
/// (brief 125).
pub fn part_at(g: &Geo, x: i32, y: i32, h: i32) -> u32 {
    let band_top = h - g.band_h;
    let all_top = band_top - g.all_h;
    let a = g.aero;
    let (pic, m, x0, w, y0, ph) = if x < g.left_w {
        if y >= band_top {
            (if a { AERO_BAND } else { BAND }, (24, 19, 23, 29), 0, g.left_w, band_top, g.band_h)
        } else if y >= all_top {
            (if a { AERO_ALL } else { ALL }, (9, 2, 30, 0), 0, g.left_w, all_top, g.all_h)
        } else if a {
            (AERO_LEFT, (13, 6, 11, 0), 0, g.left_w, g.top, all_top - g.top)
        } else {
            (LEFT, (12, 6, 11, 0), 0, g.left_w, 0, all_top)
        }
    } else if y >= band_top {
        if a {
            (AERO_BAND_RIGHT, (0, 2, 10, 43), g.left_w, g.right_w, band_top, g.band_h)
        } else {
            (BAND_RIGHT, (0, 2, 0, 2), g.left_w, g.right_w, band_top, g.band_h)
        }
    } else {
        (if a { AERO_RIGHT } else { RIGHT }, (0, 8, 8, 0), g.left_w, g.right_w, g.top, band_top - g.top)
    };
    if y < g.top {
        return 0;
    }
    let sx = col_t(x - x0, w, pic.w, m.0, m.1, g.thick);
    let sy = row_t(y - y0, ph, pic.h, m.2, m.3, g.thick);
    // Basic: the window's shape is cut by the pictures' alpha: the one pixel of them neither
    // opaque nor see-through (781's (2, 1), alpha 2) shows the desktop unchanged in every capture
    // of the contributor's at 100..200% (brief 125), as a shape cut where a picture is not wholly opaque
    // would. Aero: the glass shows through them (the shape is where they are wholly see-through).
    let p = pic.px(sx, sy);
    if !a && p >> 24 < 255 { 0 } else { p }
}

/// The row in a font's cell where capital letters start, and how tall they are.
pub(super) fn capitals(font: &Font) -> (i32, i32) {
    let g = font.glyph('H');
    let rows: Vec<i32> = (0..font.height).filter(|&row| (0..g.ink_w).any(|c| g.ink[(row * g.ink_w + c) as usize])).collect();
    (rows.first().copied().unwrap_or(0), rows.len() as i32)
}

/// Paints `text` with its capitals centred in the rows of `r` (the odd row below), from column `x`
/// (at 100% the rows measured on the owner's PC).
pub(crate) fn text_in(fb: &mut Framebuffer, font: &Font, x: i32, r: Rect, s: &str, color: u32) {
    let (top, cap) = capitals(font);
    font.draw(fb, x, r.y + (r.h - cap - 1) / 2 - top, s, color);
}

/// Where Windows 7 put each line of letters relative to `text_in`'s place, measured on the owner's
/// captures at 100..200% (brief 120; past 200% the 200% shift, PROVISIONAL): (right, down).
#[derive(Clone, Copy)]
enum Line {
    Program,
    AllPrograms,
    Hint,
    Entry,
    ShutDown,
    /// All Programs opened in place: a row's name and Back (brief 120).
    List,
    Back,
}

fn shift(line: Line, q: i32) -> (i32, i32) {
    let at = |t: [i32; 5]| t[((q - 4).clamp(0, 4)) as usize];
    match line {
        Line::List => (0, at([1, 1, 2, 2, 2])),
        Line::Back => (0, at([1, 1, 1, 2, 2])),
        Line::Program => (0, at([0, 1, 1, 2, 2])),
        Line::AllPrograms => (0, at([1, 1, 1, 2, 2])),
        Line::Hint => (at([0, 1, 2, 3, 4]), at([0, 1, 2, 2, 2])),
        Line::Entry => (0, at([1, 1, 2, 2, 2])),
        Line::ShutDown => (at([0, 0, 1, 2, 3]), at([0, 0, 0, 1, 1])),
    }
}

/// `text_in` at Windows 7's place for `line` at scale `q`.
#[allow(clippy::too_many_arguments)]
fn line_in(fb: &mut Framebuffer, font: &Font, line: Line, q: i32, x: i32, r: Rect, s: &str, color: u32) {
    let (dx, dy) = shift(line, q);
    text_in(fb, font, x + dx, Rect { y: r.y + dy, ..r }, s, color);
}

/// `line_in` on Aero's glass: the letters as Windows draws them there (one share a pixel,
/// `Font::draw_composited`), at the same place.
#[allow(clippy::too_many_arguments)]
fn line_on_glass(fb: &mut Framebuffer, font: &Font, line: Line, q: i32, x: i32, r: Rect, s: &str, color: u32) {
    let (dx, dy) = shift(line, q);
    let (top, cap) = capitals(font);
    font.draw_composited(fb, x + dx, r.y + dy + (r.h - cap - 1) / 2 - top, s, color);
}

/// The search box at the scale: the theme's SearchBox picture (864) in `state` as a nine-grid over
/// the box with its light ring (margins 3, 5, 5, 5; exact at 100..200% on the owner's captures,
/// brief 120 step 5); then its magnifier at Windows' place for it (measured: 20, 24, 29 columns in from the ring's right edge,
/// 5, 9, 14, 20, 27 rows below its top).
fn paint_search_box(fb: &mut Framebuffer, g: &Geo, r: Rect, state: i32) {
    let q = g.dpi.quarters();
    let (x0, y0, w, h) = (r.x - 1, r.y - 1, r.w + 2, r.h + 2);
    nine(fb, SEARCH_BOX, state, Rect::new(x0, y0, w, h), (3, 5, 5, 5), g.thick);
    let glass = by_dpi(g.dpi, &GLASSES);
    let right = measured(q, [20, 24, 29, 29, 29]);
    let down = measured(q, [5, 9, 14, 20, 27]);
    for y in 0..glass.h {
        for x in 0..glass.w {
            fb.set(x0 + w - 1 - right + x, y0 + down + y, glass.px(x, y));
        }
    }
}

/// All Programs opened in place (brief 120): its rows (a row under the pointer: the tree's own
/// hot picture, PROVISIONAL across the row), their pictures and names, and the scroll bar (the
/// theme's track, thumb with its gripper, and arrow glyphs; the arrow buttons' faces show only
/// under the pointer, which this version does not draw: PROVISIONAL). Drawn inside the rows' area
/// only (a row cut by the area's foot shows its top).
pub(crate) fn paint_list(fb: &mut Framebuffer, menu: &SevenMenu, list: &List, l: &MenuLayout) {
    let g = &l.geo;
    let a = l.list_area;
    if a.w <= 0 || a.h <= 0 {
        return;
    }
    // The tree is a window of its own: white over the whole area (the pane's rounded top corners
    // too, as the owner's captures show).
    let mut sub = Framebuffer::new(a.w, a.h, 0xFFFF_FFFF);
    let at = |r: Rect| Rect::new(r.x - a.x, r.y - a.y, r.w, r.h);
    let font = menu.dpi.letters(false);
    let q = g.dpi.quarters();
    for ((i, r), icon_box) in l.list_rows.iter().zip(&l.list_icons) {
        let row = &list.rows[*i];
        if menu.hot == Some(Hot::ListRow(*i)) {
            let full = Rect::new(r.x + 2, r.y, r.w - 4, g.list_pitch);
            if menu.vista {
                crate::vista_start::paint_hot(&mut sub, at(full));
            } else {
                nine(&mut sub, LIST_HOT, 0, at(full), (3, 3, 3, 3), g.thick);
            }
        }
        let b = at(*icon_box);
        if let Some(icon) = &row.icon {
            sub.draw_icon(icon, b.x + (b.w - icon.width) / 2, b.y + (b.h - icon.height) / 2);
        }
        // (5 columns after the picture at every measured scale)
        let name_x = b.right() + 5;
        if menu.vista {
            // (Vista: the cell's top 2 below the row's, measured)
            font.draw(&mut sub, name_x, r.y - a.y + 2, &row.name, LIST_TEXT);
        } else {
            line_in(&mut sub, font, Line::List, q, name_x, at(Rect::new(r.x, r.y, r.w, g.list_pitch)), &row.name, LIST_TEXT);
        }
    }
    if let Some(s) = l.scroll {
        nine(&mut sub, SCROLL_TRACK, 0, at(s.bar), (10, 3, 0, 0), g.thick);
        let t = at(s.thumb);
        nine(&mut sub, SCROLL_THUMB, 0, t, (8, 8, 5, 5), g.thick);
        let grip = by_dpi(g.dpi, &GRIPPERS);
        if t.h >= grip.h + 10 {
            at_size(&mut sub, grip, 0, t.x + (t.w - grip.w) / 2, t.y + (t.h - grip.h) / 2);
        }
        let glyph = SCROLL_GLYPHS.iter().rev().find(|(least, _)| s.up.w >= *least).map_or(SCROLL_GLYPHS[0].1, |(_, p)| *p);
        for (button, state) in [(s.up, 0), (s.down, 4)] {
            let b = at(button);
            nine(&mut sub, SCROLL_BUTTON, state, b, (8, 8, 8, 8), g.thick);
            at_size(&mut sub, glyph, state, b.x + (b.w - glyph.w) / 2, b.y + (b.h - glyph.h) / 2);
        }
    }
    for y in 0..a.h {
        for x in 0..a.w {
            fb.set(a.x + x, a.y + y, sub.get(x, y));
        }
    }
}

/// Paints the menu into `fb` (at least the layout's width x `menu.height`) with its top left at
/// (0, 0), its letters Windows 7's own at the menu's scale (`Dpi::letters`). The rounded corners
/// show what `fb` held there (brief 125).
pub fn paint(fb: &mut Framebuffer, menu: &SevenMenu, l: &MenuLayout) {
    if menu.vista {
        return crate::vista_start::paint(fb, menu, l);
    }
    let (font, italic) = (menu.dpi.letters(false), menu.dpi.letters(true));
    let g = &l.geo;
    let h = menu.height + g.top;
    if let Some(search) = &menu.search {
        return paint_searching(fb, menu, search, l);
    }
    for y in 0..h {
        for x in 0..g.width {
            fb.over_premultiplied(x, y, part_at(g, x, y, h));
        }
    }
    if let Some(list) = &menu.list {
        paint_list(fb, menu, list, l);
    }
    let (line, separator) = if g.aero { (AERO_LINE, AERO_SEPARATOR) } else { (LINE, SEPARATOR) };
    at_size_thick(fb, line, PANE_X + 2 + (g.pane_w - LINE.w) / 2, l.line_row, g.thick);
    for &row in &l.separators {
        at_size_thick(fb, separator, g.left_w + (g.right_w - 128) / 2, row, g.thick);
    }
    // The user tile: the account's picture (else the stock one) under the frame's glass (3/4 of
    // the frame, an eighth in).
    if l.tile.w > 0 {
        let t = l.tile;
        let k = TILES.iter().position(|p| p.w == t.w).unwrap_or(0);
        let inner = USER_PICTURES[k];
        match &menu.user_picture {
            Some(own) => fb.draw_icon(&own.square(inner.w), t.x + t.w / 8, t.y + t.w / 8),
            None => at_size(fb, inner, 0, t.x + t.w / 8, t.y + t.w / 8),
        }
        at_size(fb, TILES[k], 0, t.x, t.y);
    }
    // The part under the pointer (from the owner's PC): a program row (795, hot), All Programs'
    // row (756, hot), a right-column entry (803).
    match menu.hot {
        Some(Hot::Program(i)) if i < l.program_rows.len() => nine(fb, ROW_HOT, 2, l.program_rows[i], (3, 3, 3, 3), g.thick),
        Some(Hot::AllPrograms) => nine(fb, ALL_HOT, 1, l.all_programs, (2, 2, 11, 6), g.thick),
        Some(Hot::Right(k)) => {
            // Entry k counts the user's name as 0 and the separators; its row is the
            // `entry_rows` of the items before it.
            let items_before = std::iter::once(true)
                .chain(menu.right.iter().map(|e| matches!(e, RightEntry::Item(_))))
                .take(k + 1)
                .filter(|&item| item)
                .count();
            if let Some(&r) = items_before.checked_sub(1).and_then(|i| l.entry_rows.get(i)) {
                nine(fb, RIGHT_HOT, 0, r, (3, 3, 3, 3), g.thick);
            }
        }
        _ => {}
    }
    let name_x = PANE_X + 2 + ROW_ICON_IN + g.icon + 6;
    let submenu = by_dpi(g.dpi, &SUBMENU_ARROWS);
    let q = g.dpi.quarters();
    for (row, r) in menu.programs.iter().zip(&l.program_rows) {
        if let Some(icon) = &row.icon {
            let (ix, iy) = (r.x + ROW_ICON_IN + (g.icon - icon.width) / 2, r.y + ROW_ICON_IN + (g.icon - icon.height) / 2);
            fb.draw_icon(icon, ix, iy);
        }
        line_in(fb, font, Line::Program, q, name_x, *r, &row.name, PANE_TEXT);
        if row.submenu {
            let x = g.pane_last() - (16 + (7 * (q - 4) + 1) / 2);
            at_size(fb, submenu, 0, x, r.y + (r.h - submenu.h) / 2);
        }
    }
    let (arrows, line, label) = match menu.list {
        Some(_) => (&BACK_ARROWS, Line::Back, &menu.back),
        None => (&ALL_ARROWS, Line::AllPrograms, &menu.all_programs),
    };
    let arrow = by_dpi(g.dpi, arrows);
    at_size(fb, arrow, 0, 13, l.all_rows.y + (g.all_h - arrow.h - 1) / 2);
    line_in(fb, font, line, q, name_x - 2, Rect::new(0, l.all_rows.y, 0, g.all_h - 1), label, ALL_TEXT);
    // (its fourth state, the caret in it, as the menu opens; while a button is held down the box
    // has lost the focus: its first state, as the owner's capture of Shut down pressed shows)
    paint_search_box(fb, g, l.search_box, if menu.pressed { 0 } else { 3 });
    line_in(fb, italic, Line::Hint, q, l.search_box.x + 9, l.search_box, &menu.search_hint, HINT_TEXT);
    let names = std::iter::once(menu.user.as_str()).chain(menu.right.iter().filter_map(|e| match e {
        RightEntry::Item(s) => Some(s.as_str()),
        RightEntry::Separator => None,
    }));
    let on_right = if g.aero { line_on_glass } else { line_in };
    for (name, r) in names.zip(&l.entry_rows) {
        on_right(fb, font, Line::Entry, q, g.left_w + 15, *r, name, RIGHT_TEXT);
    }
    paint_shut_down(fb, menu, l);
}

/// The menu searching (`super::search`, measured 2026-12-10 on the Windows 7 VM): the one pane and
/// the band across the menu, the results, the search box with the text, its caret and the clear
/// button, and Shut down.
fn paint_searching(fb: &mut Framebuffer, menu: &SevenMenu, search: &super::search::Search, l: &MenuLayout) {
    use super::search as ss;
    let g = &l.geo;
    let h = menu.height + g.top;
    for y in 0..h {
        for x in 0..g.width {
            fb.over_premultiplied(x, y, ss::part_at(g, x, y, h));
        }
    }
    let results = ss::layout(g, h, search);
    let hot = match menu.hot {
        Some(Hot::Result(i)) => Some(i),
        _ => None,
    };
    ss::paint(fb, g, search, &results, hot);
    paint_search_box(fb, g, l.search_box, if menu.pressed { 0 } else { 3 });
    // The text's capitals on the hint's row (`line_in`, Line::Hint).
    let (font, italic) = (menu.dpi.letters(false), menu.dpi.letters(true));
    let (_, dy) = shift(Line::Hint, g.dpi.quarters());
    let ((it_top, it_cap), (top, _)) = (capitals(italic), capitals(font));
    let r = l.search_box;
    let base_y = r.y + dy + (r.h - it_cap - 1) / 2 - it_top + it_top - top;
    ss::paint_box(fb, g, r, base_y, &search.text, &results);
    paint_shut_down(fb, menu, l);
}

/// The Shut down button in its state: normal, under the pointer (also while its arrow is),
/// pressed; its arrow part likewise; its glyph and its name.
fn paint_shut_down(fb: &mut Framebuffer, menu: &SevenMenu, l: &MenuLayout) {
    let g = &l.geo;
    let font = menu.dpi.letters(false);
    let q = g.dpi.quarters();
    let on_right = if g.aero { line_on_glass } else { line_in };
    let (button, arrow_state) = match menu.hot {
        Some(Hot::ShutDown) if menu.pressed => (2, 2),
        Some(Hot::ShutDown) => (1, 1),
        Some(Hot::ShutDownArrow) if menu.pressed => (1, 2),
        Some(Hot::ShutDownArrow) => (1, 1),
        _ => (0, 0),
    };
    nine(fb, SHUT, button, l.shut_down, (4, 3, 4, 4), g.thick);
    nine(fb, SHUT_ARROW, arrow_state, l.shut_down_arrow, (1, 4, 4, 4), g.thick);
    let glyph = by_dpi(g.dpi, &GLYPHS);
    let a = l.shut_down_arrow;
    at_size(fb, glyph, 0, a.x + (a.w - 3 - glyph.w) / 2, a.y + (a.h - glyph.h) / 2);
    // Its name: in the face below the ring and the button's own top line (at 100% the row measured).
    let face = l.shut_down.inset(1, 2, 1, 1);
    on_right(fb, font, Line::ShutDown, q, l.shut_down.x + 8, face, &menu.shut_down, SHUT_TEXT);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screenshot_menu() -> SevenMenu {
        let item = |s: &str| RightEntry::Item(s.into());
        SevenMenu {
            programs: (0..9).map(|k| ProgramRow { name: format!("P{k}"), icon: None, submenu: k == 0 }).collect(),
            user: "User".into(),
            right: vec![
                item("Documents"),
                item("Pictures"),
                item("Music"),
                RightEntry::Separator,
                item("Games"),
                item("Computer"),
                RightEntry::Separator,
                item("Control Panel"),
                item("Devices and Printers"),
                item("Default Programs"),
                item("Help and Support"),
            ],
            ..Default::default()
        }
    }

    /// The measures of the owner's PC at 100, 125, 150, 175 and 200% (scales.md): widths, panes,
    /// columns, row pitches, the search box's and Shut down's height, the menu's own height.
    #[test]
    fn every_measure_follows_the_owners_pc() {
        let want = [
            (411, 250, 148, 38, 35, 22, 476),
            (513, 315, 185, 46, 43, 35, 576),
            (616, 380, 223, 54, 51, 49, 678),
            (718, 445, 260, 62, 59, 62, 778),
            (822, 511, 298, 70, 67, 76, 880),
        ];
        for (q, w) in (4..=8).zip(want) {
            let g = Geo::of(Dpi::from_quarters(q).unwrap());
            assert_eq!((g.width, g.pane_w, g.right_w - 2, g.pitch, g.entry_pitch, g.box_h, g.natural_height()), w, "{q}");
        }
    }

    #[test]
    fn program_rows_are_38_apart_at_100() {
        let l = layout(&screenshot_menu(), 860);
        let tops: Vec<i32> = l.program_icons.iter().map(|r| r.y).collect();
        assert_eq!(tops, [13, 51, 89, 127, 165, 203, 241, 279, 317]);
        assert!(l.program_icons.iter().all(|r| (r.x, r.w, r.h) == (13, 32, 32)));
    }

    #[test]
    fn right_entries_and_separators_follow_the_screenshot() {
        let l = layout(&screenshot_menu(), 860);
        let tops: Vec<i32> = l.entry_rows.iter().map(|r| r.y + 12).collect();
        assert_eq!(tops, [87, 122, 157, 192, 230, 265, 303, 338, 373, 408]);
        assert_eq!(l.separators, [215, 288]);
        assert_eq!(l.entry_rows[1], Rect::new(268, 110, 137, 33), "Documents under the pointer on the owner's PC");
    }

    #[test]
    fn the_bottom_parts_hang_from_the_bottom() {
        let mut m = screenshot_menu();
        m.height = 485;
        let l = layout(&m, 860);
        assert_eq!(l.line_row, 400);
        assert_eq!(l.search_box, Rect::new(21, 443, 222, 22));
        assert_eq!(l.shut_down, Rect::new(266, 442, 73, 24));
        assert_eq!(l.shut_down_arrow, Rect::new(339, 442, 23, 24));
        m.height = 520;
        let t = layout(&m, 860);
        assert_eq!((t.shut_down.y, t.line_row), (442 + 35, 435));
    }

    #[test]
    fn the_menu_stands_on_the_bar_at_the_left() {
        let m = screenshot_menu();
        assert_eq!(layout(&m, 728).place, Rect::new(0, 252, 411, 476)); // the owner's PC, 1024x768
        let big = SevenMenu { dpi: Dpi::P150, height: 678, ..m };
        assert_eq!(layout(&big, 712).place, Rect::new(0, 34, 616, 678));
    }

    /// The menu at any height is Windows' own assembly: the bottoms hang from the bottom, the top
    /// rows are the same at every height, the gradients between stretch; at a larger scale the
    /// one-pixel lines stay one pixel (the frame's columns, the bottom border).
    #[test]
    fn the_gradients_stretch_with_the_height_and_the_lines_stay() {
        let g = Geo::of(Dpi::P100);
        for h in [300, 400, 476, 485, 520, 700] {
            assert_eq!(background(&g, 5, h - 1, h), background(&g, 5, 475, 476), "the bottom border at {h}");
            assert_eq!(background(&g, 300, h - 20, h), background(&g, 300, 456, 476), "the right column's bottom at {h}");
            for y in [0, 5, 7] {
                assert_eq!(background(&g, 4, y, h), background(&g, 4, y, 476), "the top rows at {h}");
                assert_eq!(background(&g, 380, y, h), background(&g, 380, y, 476), "the right column's top at {h}");
            }
        }
        assert_ne!(background(&g, 4, 300, 476), background(&g, 4, 300, 700));
        // At 200% the frame is still 1 + 1 + 5 + 1 + 1 columns: its border, the five equal gradient
        // columns, the dark line at 8; the bottom border one row.
        let big = Geo::of(Dpi::P200);
        assert_eq!(background(&big, 0, 300, 880), BORDER);
        assert!((3..7).all(|x| background(&big, x, 300, 880) == background(&big, 2, 300, 880)));
        assert_ne!(background(&big, 8, 300, 880), background(&big, 9, 300, 880));
        assert_eq!(background(&big, 100, 879, 880), BORDER);
        assert_ne!(background(&big, 100, 878, 880), BORDER);
    }

    /// A short screen: the programs that do not fit go, then the tile, then the right column's lines
    /// from its bottom; Windows' own counts on the owner's screen at 175% (8 programs, every line)
    /// and 200% (7 programs).
    #[test]
    fn the_menu_shortens_to_a_short_screen() {
        let right = screenshot_menu().right;
        assert_eq!(fit(Dpi::P100, 10, &right[..10], 900), (476, 10, 10, true));
        assert_eq!(fit(Dpi::P150, 10, &right[..10], 712 - 34 + 34), (678, 10, 10, true));
        let (h, p, r, tile) = fit(Dpi::P175, 10, &right[..10], 704);
        assert_eq!((h, p, r, tile), (704, 8, 10, false));
        let (h, p, _, tile) = fit(Dpi::P200, 10, &right[..10], 696);
        assert_eq!((h, p, tile), (696, 7, false));
    }

    /// Under Aero (Windows 7 Ultimate at 96 and 192 DPI): the tile stands 28 and 56 rows above the
    /// menu in its window, the right column's entries start 44 and 88 rows down the menu, the
    /// programs where Basic's are.
    #[test]
    fn aeros_tile_stands_above_the_menu() {
        for (dpi, above, first) in [(Dpi::P100, 28, 44), (Dpi::P200, 56, 88)] {
            let basic = SevenMenu { dpi, ..screenshot_menu() };
            let aero = SevenMenu { aero: true, ..basic.clone() };
            let (b, a) = (layout(&basic, 1000), layout(&aero, 1000));
            assert_eq!((a.geo.top, a.tile.y, a.tile.x), (above, 0, b.tile.x), "{dpi:?}");
            assert_eq!(a.entry_rows[0].y, above + first);
            assert_eq!(a.program_rows[0].y, b.program_rows[0].y + above);
            assert_eq!((a.band_top, a.place.h), (b.band_top + above, b.place.h + above));
            // Without the tile nothing stands above.
            let bare = layout(&SevenMenu { tile: false, ..aero }, 1000);
            assert_eq!((bare.geo.top, bare.entry_rows[0].y), (0, FIRST_ROW));
        }
    }

    /// The glass shows through Aero's pictures and nowhere else: not where the menu covers
    /// nothing (the rounded corners) nor above it (the tile's rows stand on the desktop).
    #[test]
    fn the_glass_shows_only_under_the_menu() {
        let m = SevenMenu { aero: true, ..screenshot_menu() };
        let l = layout(&m, m.height);
        let (w, h) = (l.geo.width, m.height + l.geo.top);
        let mut black = Framebuffer::new(w, h, 0xFF00_0000);
        let mut white = Framebuffer::new(w, h, 0xFFFF_FFFF);
        paint(&mut black, &m, &l);
        paint(&mut white, &m, &l);
        let coverage = crate::fb::coverage(&black, &white);
        let glass = Framebuffer::new(w, m.height, 0xFF00_2761);
        let (out, shares) = on_glass(&l, &black, &coverage, &glass, (0, 600), (1920, 1080));
        let at = |x: i32, y: i32| (y * w + x) as usize;
        // A corner pixel of the menu's top row: see-through, as painted.
        assert_eq!((coverage[at(0, l.geo.top)], shares[at(0, l.geo.top)]), (0, 0));
        // Above the menu beside the tile: nothing.
        assert_eq!(shares[at(5, 5)], 0);
        // The right column's glass: the window's wholly, lighter than its picture over black.
        let (x, y) = (l.geo.left_w + 20, l.geo.top + 150);
        assert!(coverage[at(x, y)] > 0 && coverage[at(x, y)] < 255);
        assert_eq!(shares[at(x, y)], 255);
        assert!(out.get(x, y) & 255 > black.get(x, y) & 255);
        // The white pane: opaque, the glass hidden.
        let (x, y) = (PANE_X + 100, l.geo.top + 200);
        assert_eq!((coverage[at(x, y)], out.get(x, y)), (255, black.get(x, y)));
    }
}
