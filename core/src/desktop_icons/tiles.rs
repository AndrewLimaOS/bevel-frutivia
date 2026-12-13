//! Windows XP's Tiles view (XP folder windows, step 1 of the third round), measured on the owner's
//! XP (`private/probes/xp-folders/notes.md`, section 6; `m-layout.txt`; `whole/folder-mycomputer`,
//! `folder-test-tiles*`):
//!
//! - Tiles 218 pixels apart across and 56 down, row by row; the 48-pixel picture 5 in and 6 down
//!   from its tile's corner (a plain folder's first at the file area's 5, 6).
//! - The label 53 right of the picture's left edge: the name in black (wrapped within 160 pixels,
//!   at most two lines), then for a file its type and its size in 808080, three lines at most;
//!   folders, drives and My Computer's places show the name alone. The lines are 13 rows apart, the
//!   block centred on the picture.
//! - Selected: a 316AC5 box behind the whole block, every line white, the picture tinted as XP's
//!   desktop tinted it (its see-through edges plain); a window without the keyboard: an ECE9D8 box,
//!   every line black, the picture plain.
//! - My Computer is shown in groups ("Show in Groups", on there by default): each group's title in
//!   Tahoma 8 bold black 14 in, a one-pixel line 13 rows under the title's letters fading from
//!   3D95FF to white over 300 pixels, the tiles 17 rows under it (11 further in than a plain folder's),
//!   the next title 13 rows after the last row of tiles. Groups: Files Stored on This Computer (the
//!   shared and the person's documents), Hard Disk Drives, Devices with Removable Storage, Network
//!   Drives (PROVISIONAL: XP's own group for them, not on the survey's PC), Other.

use super::{Desktop, Item, Picture, ViewMode, focus_frame, intersects, shift};
use crate::desktop_art::Art;
use crate::fb::{Framebuffer, Icon, Rect};
use crate::folder::art::DriveKind;
use crate::text::{Font, Fonts};
use crate::theme::Theme;

/// A tile's size.
pub const TILE_W: i32 = 218;
pub const TILE_H: i32 = 56;
/// The tile's picture.
pub const TILE_ICON: i32 = 48;
/// The picture's place in its tile.
const ICON_X: i32 = 5;
const ICON_Y: i32 = 6;
/// The label's left edge from the picture's.
const LABEL_X: i32 = 53;
/// A name wraps within this width.
const WRAP: i32 = 160;
const LINE: i32 = 13;
/// The type's and size's lines.
const GREY: u32 = 0xFF80_8080;
/// A group's tiles stand this much further in than a plain folder's (the picture at 16).
const GROUP_INSET: i32 = 11;
/// A group's title: its pen 14 in; its line 15 rows below the pen (13 below the letters); the
/// pictures 32 below the pen (17 under the line); the next title's pen 11 rows after the last row
/// of tiles; the first title's pen 3 rows down (`m-layout.txt`: the titles' letters 99 rows apart
/// over one row of tiles).
const HEAD_X: i32 = 14;
const HEAD_TOP: i32 = 3;
const HEAD_LINE: i32 = 15;
const HEAD_TILES: i32 = 32;
const HEAD_AFTER: i32 = 11;
/// The line's length and its first colour (it fades to white).
const LINE_W: i32 = 300;
const LINE_FROM: u32 = 0x3D95FF;

/// My Computer's groups in XP's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Group {
    Files,
    HardDisks,
    Removable,
    Network,
    Other,
}

impl Group {
    pub fn title(self) -> &'static str {
        match self {
            Group::Files => "Files Stored on This Computer",
            Group::HardDisks => "Hard Disk Drives",
            Group::Removable => "Devices with Removable Storage",
            Group::Network => "Network Drives",
            Group::Other => "Other",
        }
    }

    /// The group an item of My Computer goes in.
    pub fn of(item: &Item) -> Group {
        match &item.picture {
            Picture::Art(Art::Drive(DriveKind::Fixed | DriveKind::RamDisk)) => Group::HardDisks,
            Picture::Art(Art::Drive(DriveKind::Network)) => Group::Network,
            Picture::Art(Art::Drive(_)) => Group::Removable,
            Picture::Folder
            | Picture::Art(Art::Folder | Art::MyDocuments)
            | Picture::System(super::System::MyDocuments) => Group::Files,
            _ => Group::Other,
        }
    }
}

/// Every item's tile (from the area's corner) and the groups' titles' pens with their groups.
pub(super) type TileLayout = (Vec<(i32, i32)>, Vec<(i32, Group)>);

/// A name's lines within `width`: words as they fit, a word too long for a line cut with "...".
fn wrap_within(font: &Font, text: &str, width: i32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    // Chinese and Japanese names break between characters (`text::pieces`).
    for (first, word) in text.split(' ').flat_map(|w| crate::text::pieces(w).into_iter().enumerate().map(|(k, p)| (k == 0, p))) {
        let candidate = if line.is_empty() { word.to_string() } else if first { format!("{line} {word}") } else { format!("{line}{word}") };
        if font.measure(&candidate) <= width {
            line = candidate;
            continue;
        }
        if !line.is_empty() {
            lines.push(std::mem::take(&mut line));
        }
        line = if font.measure(word) > width { font.elide(word, width) } else { word.to_string() };
    }
    lines.push(line);
    lines
}

impl Desktop {
    /// My Computer in XP's window, shown in groups.
    pub(super) fn grouped(&self) -> bool {
        self.xp_window && self.details == super::Columns::MyComputer
    }

    fn plain_tile_columns(&self) -> usize {
        (self.area.w / TILE_W).max(1) as usize
    }

    /// Every item's tile (from the area's corner) and the groups' titles' pens (rows from the area's
    /// top), in item order.
    pub(super) fn tile_layout(&self) -> TileLayout {
        let n = self.items.len();
        if !self.grouped() {
            let cols = self.plain_tile_columns();
            return ((0..n).map(|i| ((i % cols) as i32 * TILE_W, (i / cols) as i32 * TILE_H)).collect(), Vec::new());
        }
        let cols = ((self.area.w - GROUP_INSET) / TILE_W).max(1) as usize;
        let mut cells = vec![(0, 0); n];
        let mut heads = Vec::new();
        let mut order: Vec<usize> = (0..n).collect();
        order.sort_by_key(|&i| Group::of(&self.items[i]));
        let mut y = HEAD_TOP;
        let mut k = 0;
        while k < order.len() {
            let group = Group::of(&self.items[order[k]]);
            let members: Vec<usize> =
                order[k..].iter().copied().take_while(|&i| Group::of(&self.items[i]) == group).collect();
            heads.push((y, group));
            let top = y + HEAD_TILES - ICON_Y;
            for (m, &i) in members.iter().enumerate() {
                cells[i] = (GROUP_INSET + (m % cols) as i32 * TILE_W, top + (m / cols) as i32 * TILE_H);
            }
            let rows = members.len().div_ceil(cols) as i32;
            y += HEAD_TILES + rows * TILE_H + HEAD_AFTER;
            k += members.len();
        }
        (cells, heads)
    }

    /// Both the picture and the wrapped label fit inside their tile. Only that item needs
    /// its text measured. Group headings break the grid, so use the actual cells there.
    pub(super) fn tile_hit(&self, font: &Font, x: i32, y: i32) -> Option<usize> {
        let i = if self.tile_heads.is_empty() {
            let dx = x.checked_sub(self.area.x)?;
            let dy = y.checked_sub(self.area.y)?;
            let cols = self.plain_tile_columns();
            let col = (dx / TILE_W) as usize;
            if dx < 0 || dy < 0 || col >= cols {
                return None;
            }
            let index = (dy / TILE_H) as usize * cols + col;
            (index < self.items.len()).then_some(index)?
        } else {
            (0..self.items.len()).find(|&i| self.cell(i).contains(x, y))?
        };
        self.on(font, i, x, y).then_some(i)
    }

    /// The rows touching the clip, for painting and for prioritising pictures.
    /// Groups break row order, so their cells are checked individually.
    pub(super) fn tile_rows(&self, region: Rect) -> std::ops::Range<usize> {
        let n = self.items.len();
        if self.tile_heads.is_empty() {
            let cols = self.plain_tile_columns();
            let first = ((region.y - self.area.y).max(0) / TILE_H) as usize;
            let end = ((region.bottom() - self.area.y).max(0) as usize).div_ceil(TILE_H as usize);
            (first * cols).min(n)..(end * cols).min(n)
        } else {
            0..n
        }
    }

    fn tile_paint_order(&self, region: Rect) -> impl Iterator<Item = usize> {
        let rows = self.tile_rows(region);
        let focus = self.focus.filter(|i| rows.contains(i));
        rows.filter(move |&i| Some(i) != focus).chain(focus)
    }

    /// The picture's place in a tile.
    pub(super) fn tile_icon_rect(cell: Rect) -> Rect {
        Rect::new(cell.x + ICON_X, cell.y + ICON_Y, TILE_ICON, TILE_ICON)
    }

    /// Item `i`'s lines in its tile and how many of them are its name.
    pub(super) fn tile_lines(&self, font: &Font, i: usize) -> (Vec<String>, usize) {
        crate::perf::label();
        let item = &self.items[i];
        let mut lines = wrap_within(font, &item.name, WRAP);
        if lines.len() > 2 {
            let rest = lines[1..].join(" ");
            lines = vec![lines[0].clone(), font.elide(&rest, WRAP)];
        }
        let names = lines.len();
        if item.folder || self.details == super::Columns::MyComputer {
            return (lines, names);
        }
        for extra in [item.type_name.clone(), super::views::kb_text(crate::theme::Era::Win2000, item.size)] {
            if lines.len() < 3 && !extra.is_empty() {
                lines.push(font.elide(&extra, WRAP));
            }
        }
        (lines, names)
    }

    /// Item `i`'s label box in its tile: as wide as its widest line, as high as its lines,
    /// centred on the picture.
    pub(super) fn tile_label(&self, font: &Font, i: usize, cell: Rect) -> (Vec<String>, Rect) {
        let (lines, _) = self.tile_lines(font, i);
        let label = Self::tile_label_rect(cell, Self::tile_size(font, &lines));
        (lines, label)
    }

    fn tile_size(font: &Font, lines: &[String]) -> (i32, i32) {
        (lines.iter().map(|l| font.measure(l)).max().unwrap_or(0), lines.len() as i32)
    }

    fn tile_label_rect(cell: Rect, (w, n): (i32, i32)) -> Rect {
        let icon = Self::tile_icon_rect(cell);
        let y = icon.y + (TILE_ICON - (n * LINE + 2)) / 2;
        Rect::new(icon.x + LABEL_X, y, w, n * LINE)
    }

    /// The wrap width is fixed even when a narrower list sends a tile to another row.
    /// Retain just the width and line count, positioning the box from the current cell.
    pub(super) fn tile_label_box(&self, font: &Font, i: usize, cell: Rect) -> Rect {
        let cached = self.label_sizes.borrow().get(i).and_then(|s| s[0]);
        let size = cached.unwrap_or_else(|| {
            let (lines, _) = self.tile_lines(font, i);
            let size = Self::tile_size(font, &lines);
            let mut sizes = self.label_sizes.borrow_mut();
            if sizes.len() < self.items.len() {
                sizes.resize(self.items.len(), [None, None]);
            }
            sizes[i][0] = Some(size);
            size
        });
        Self::tile_label_rect(cell, size)
    }

    pub(crate) fn clear_label_sizes(&mut self) {
        self.label_sizes.get_mut().clear();
    }

    /// The person's own picture `n` square for a tile (`n` 48: the shell's 48×48; larger: its
    /// largest averaged to the box), with XP's shortcut arrow over a shortcut's; `None` until read.
    fn own_tile(&self, i: usize, n: i32) -> Option<Icon> {
        let Picture::Shell(p) = &self.items[i].picture else { return None };
        let mut icon = if n == TILE_ICON { p.tile.clone()? } else { p.tile_big.clone().filter(|b| b.width == n && b.height == n)? };
        if self.items[i].shortcut {
            let arrow = crate::xp_icons::icon(crate::xp_icons::XpIcon::ShortcutArrow, n);
            for (q, a) in icon.pixels.iter_mut().zip(&arrow.pixels) {
                if a >> 24 != 0 {
                    *q = *a;
                }
            }
        }
        Some(icon)
    }

    /// The tile's picture at 48: XP's own where it has one, else the person's own 48×48 (read under
    /// XP's style), else the 32-pixel picture made larger smoothly (a stand-in until it is read).
    pub(super) fn tile_picture(&self, theme: &Theme, i: usize, selected: bool) -> Option<Icon> {
        if self.xp_window
            && !self.items[i].shortcut
            && let Some(icon) = self.xp_picture(i, TILE_ICON)
        {
            return Some(if selected { tinted(&icon, theme.colors.menu_highlight) } else { icon });
        }
        if self.xp_window
            && let Some(icon) = self.own_tile(i, TILE_ICON)
        {
            return Some(if selected { tinted(&icon, theme.colors.menu_highlight) } else { icon });
        }
        let icon = self.picture(theme, i, selected)?;
        Some(if icon.width == TILE_ICON { icon } else { crate::xp4::resample(&icon, TILE_ICON, TILE_ICON) })
    }

    /// Paints the groups' titles and the tiles that reach into `region` (its pixels are `tmp`'s).
    pub(super) fn paint_tiles(
        &self,
        tmp: &mut Framebuffer,
        theme: &Theme,
        fonts: &Fonts,
        region: Rect,
        origin: (i32, i32),
        active: bool,
    ) {
        let c = &theme.colors;
        let font = fonts.regular;
        for &(y, group) in &self.tile_heads {
            let top = self.area.y + y;
            let head = Rect::new(self.area.x, top, self.area.w.max(LINE_W), HEAD_LINE + 1);
            if !intersects(head, region) {
                continue;
            }
            fonts.bold.draw(tmp, self.area.x + HEAD_X - region.x, top - region.y, group.title(), 0xFF00_0000);
            for x in 0..LINE_W {
                tmp.set(self.area.x + x - region.x, top + HEAD_LINE - region.y, fade(x));
            }
        }
        let renaming = self.renaming();
        for i in self.tile_paint_order(region) {
            let cell = self.cell(i);
            if !intersects(cell, region) {
                continue;
            }
            let hover = self.drop_hover == Some(i);
            let selected = (self.is_selected(i) || hover) && renaming != Some(i);
            let lit = active || hover;
            let r = Self::tile_icon_rect(cell);
            let faded = self.is_faded(i);
            if let Some(icon) = self.tile_picture(theme, i, selected && lit) {
                let icon = if faded { super::cut_picture(self.era, &icon, super::WINDOW) } else { icon };
                crate::luna::draw_xp_icon(tmp, (region.x, region.y), &icon, r.x - region.x, r.y - region.y, |n| {
                    let big = match self.xp_big(theme, i, n, false, faded, super::WINDOW) {
                        Some(b) => b,
                        // The person's own picture: Windows' largest averaged to the box (read
                        // with the other pictures; until then the 1x one stays enlarged).
                        None => {
                            let own = self.own_tile(i, n)?;
                            if faded { super::cut_picture(self.era, &own, super::WINDOW) } else { own }
                        }
                    };
                    Some(if selected && lit { tinted(&big, theme.colors.menu_highlight) } else { big })
                });
            }
            if renaming == Some(i) {
                continue;
            }
            let (lines, names) = self.tile_lines(font, i);
            let label = Self::tile_label_rect(cell, Self::tile_size(font, &lines));
            let at = shift(label, (-region.x, -region.y));
            if selected {
                tmp.fill(at, if lit { c.menu_highlight } else { c.face });
            }
            for (k, line) in lines.iter().enumerate() {
                let ink = if selected && lit {
                    c.menu_highlight_text
                } else if k < names || selected {
                    super::WINDOW_TEXT
                } else {
                    GREY
                };
                font.draw(tmp, at.x, at.y + k as i32 * LINE, line, ink);
            }
            if active && self.focus == Some(i) && self.keys_used {
                focus_frame(tmp, focus_rect(at), origin, theme);
            }
        }
    }
}

/// The dotted focus frame around a tile's label box `label` (GitHub issue 15). XP's selected box
/// starts at the text's pen (`folder-mycomputer-drive-selected`: the L of "Local Disk" in the
/// box's first column; 0 pixels differ), so a frame on the box's edge ran through the first column
/// of the letters. The frame stands one pixel further left: one free column on each side (the
/// measured width already ends one column after the last letter). PROVISIONAL: the captures show
/// no focused tile, selected or not; the selected box itself keeps XP's measured place.
pub(super) fn focus_rect(label: Rect) -> Rect {
    Rect::new(label.x - 1, label.y, label.w + 1, label.h)
}

/// A selected tile's picture as XP's folder window drew it: each wholly opaque pixel the average
/// of its colour and the selection colour, the see-through edges and shadow as they are
/// (`folder-test-tiles-file-selected`: the shadow stays grey; the desktop's rule tints every pixel).
pub(crate) fn tinted(icon: &Icon, highlight: u32) -> Icon {
    let half = |a: u32, b: u32, shift: u32| ((((a >> shift) & 0xFF) + ((b >> shift) & 0xFF)) / 2) << shift;
    let pixels = icon
        .pixels
        .iter()
        .map(|&p| {
            if p >> 24 != 0xFF {
                p
            } else {
                0xFF00_0000 | half(p, highlight, 16) | half(p, highlight, 8) | half(p, highlight, 0)
            }
        })
        .collect();
    Icon { width: icon.width, height: icon.height, pixels }
}

/// The group line's colour `x` pixels from its start: 3D95FF fading to white over 300 pixels.
fn fade(x: i32) -> u32 {
    let ch = |s: u32| {
        let a = (LINE_FROM >> s) & 0xFF;
        let v = a as i32 + ((255 - a as i32) * x + LINE_W / 2) / LINE_W;
        (v.clamp(0, 255) as u32) << s
    };
    0xFF00_0000 | ch(16) | ch(8) | ch(0)
}

impl ViewMode {
    /// XP's views in its View menu's order (Thumbnails left out: not built).
    pub const XP: [ViewMode; 4] = [ViewMode::Tiles, ViewMode::Large, ViewMode::List, ViewMode::Details];
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::desktop_icons::{Columns, WINDOW};
    use crate::perf::count_labels;
    use crate::theme::{Era, WINXP};

    fn tiles(grouped: bool) -> Desktop {
        let mut view = Desktop::in_window(Era::Win2000, Rect::new(-19, -72, 2 * TILE_W + 23, 150));
        view.set_xp_window(true);
        view.keep_order(true);
        if grouped {
            view.set_details(Columns::MyComputer);
        }
        view.set_mode(ViewMode::Tiles);
        let items = (0..13)
            .map(|i| Item {
                id: i.to_string(),
                name: format!("Quarterly report with a long title {i}"),
                picture: if i % 2 == 0 { Picture::Folder } else { Picture::Own(None) },
                shortcut: false,
                folder: i % 2 == 0,
                type_name: "Text Document".into(),
                size: 2048,
                modified: 0,
            })
            .collect();
        view.set_files(items);
        view
    }

    #[test]
    fn hits_land_on_the_same_picture_or_label_in_scrolled_and_grouped_views() {
        let font = crate::text::stored("Tahoma", 11, false).unwrap();
        for grouped in [false, true] {
            let view = tiles(grouped);
            for i in 0..view.items.len() {
                let cell = view.cell(i);
                let icon = view.icon_rect(i);
                let label = view.tile_label(&font, i, cell).1;
                for (x, y) in [(icon.x, icon.y), (label.x, label.y), (label.right() - 1, label.bottom() - 1)] {
                    let (hit, labels) = count_labels(|| view.hit(&font, x, y));
                    assert_eq!(hit, Some(i));
                    assert!(labels <= 1);
                }
                assert_eq!(view.hit(&font, icon.right(), icon.y), None);
                assert_eq!(view.hit(&font, label.right(), label.y), None);
                assert_eq!(view.hit(&font, cell.x, cell.y), None);
            }
            assert_eq!(view.hit(&font, view.area.x + HEAD_X, view.area.y + HEAD_TOP), None);
            assert_eq!(view.hit(&font, view.area.x + 2 * TILE_W + ICON_X, view.area.y + ICON_Y), None);
        }
    }

    #[test]
    fn a_reflow_moves_cached_labels_and_a_rename_measures_again() {
        let mut view = tiles(false);
        let font = crate::text::stored("Tahoma", 11, false).unwrap();
        let measure = |v: &Desktop| count_labels(|| v.tile_label_box(&font, 1, v.cell(1)));
        let (before, count) = measure(&view);
        assert_eq!(count, 1);
        view.set_area(Rect::new(-19, -72, TILE_W - 5, 150));
        let (after, count) = measure(&view);
        assert_eq!(count, 0);
        assert_eq!(after, shift(before, (-TILE_W, TILE_H)));
        view.renamed("1", "short", "a");
        let (renamed, count) = measure(&view);
        assert_eq!(count, 1);
        assert_eq!(renamed, view.tile_label(&font, 1, view.cell(1)).1);
        assert_ne!(renamed, after);
    }

    #[test]
    fn paint_visits_only_clipped_rows_in_focus_order_and_wraps_once_per_tile() {
        let mut view = tiles(false);
        let font = crate::text::stored("Tahoma", 11, false).unwrap();
        let fonts = Fonts { regular: &font, bold: &font };
        let region = Rect::new(view.area.x, view.area.y + TILE_H, 2 * TILE_W, TILE_H);
        view.focus = Some(2);
        assert_eq!(view.tile_paint_order(region).collect::<Vec<_>>(), [3, 2]);
        let mut fb = Framebuffer::new(region.w, region.h, WINDOW);
        let (_, count) = count_labels(|| view.paint_tiles(&mut fb, &WINXP, &fonts, region, (0, 0), true));
        assert_eq!(count, 2);
        view.focus = Some(0);
        let partial = Rect::new(region.x, region.y + 1, region.w, region.h);
        assert_eq!(view.tile_paint_order(partial).collect::<Vec<_>>(), [2, 3, 4, 5]);
    }

    #[test]
    fn the_group_line_fades_as_xps() {
        assert_eq!(fade(0) & 0xFF_FFFF, 0x3D95FF);
        assert_eq!(fade(300) & 0xFF_FFFF, 0xFFFFFF);
        // m-layout.txt: 9DC9FF at 150 (within a level).
        let mid = fade(150);
        assert!((((mid >> 16) & 0xFF) as i32 - 0x9D).abs() <= 1 && (((mid >> 8) & 0xFF) as i32 - 0xC9).abs() <= 1);
    }

    #[test]
    fn names_wrap_within_the_tile() {
        let font = crate::text::stored("Tahoma", 11, false).unwrap();
        let lines = wrap_within(&font, "A file with a rather long name for wrapping", WRAP);
        assert_eq!(lines, ["A file with a rather long name for", "wrapping"]);
    }
}
