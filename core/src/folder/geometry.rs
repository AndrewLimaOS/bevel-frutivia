//! The list's geometry in logical pixels. The scrolling offset is deliberately separate.
//! Tiles have fixed cells and their labels never expand with focus. In the free icon
//! views focus and dragging can change the extent without a new set of items.
use super::{BAR, FolderWindow, ROW_H, Rect, ViewMode};
use crate::desktop_icons::Columns;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Geometry {
    pub content: (i32, i32),
    pub shown: Rect,
    pub rows: Rect,
    pub bars: (Option<Rect>, Option<Rect>),
    pub limit: (i32, i32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct TileKey {
    items: u64,
    columns: Columns,
    xp: bool,
    width: i32,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Tiles {
    key: TileKey,
    inside: Rect,
    covered: bool,
    geometry: Geometry,
}

impl FolderWindow {
    pub(super) fn geometry(&self) -> Geometry {
        let inside = self.inside();
        let covered = self.font.is_none() || self.barricaded();
        if self.view.mode() != ViewMode::Tiles || self.font.is_none() {
            return self.measure_list(inside, covered, self.content());
        }

        // The width used to place the cells can differ from the available width while fitting
        // a scrollbar. Only cell positions and labels matter for the extent.
        let key = TileKey {
            items: self.view.items_revision(),
            columns: self.view.details,
            xp: self.view.xp_window,
            width: self.view.area().w,
        };
        let content = if let Some(tiles) = self.tiles.get().filter(|t| t.key == key) {
            if (inside, covered) == (tiles.inside, tiles.covered) {
                return tiles.geometry;
            }
            tiles.geometry.content
        } else {
            self.content()
        };
        let geometry = self.measure_list(inside, covered, content);
        self.tiles.set(Some(Tiles { key, inside, covered, geometry }));
        geometry
    }

    fn measure_list(&self, inside: Rect, covered: bool, content: (i32, i32)) -> Geometry {
        let (cw, ch) = content;
        let n = self.view.items.len() as i32;
        let mode = self.view.mode();
        let (v, h) = if covered {
            (false, false)
        } else if mode == ViewMode::List {
            // List fills each column from the top. The horizontal bar itself may cost a row.
            let rows = (inside.h / ROW_H).max(1);
            (false, (n + rows - 1) / rows * self.view.list_width() > inside.w)
        } else {
            let mut v = ch > inside.h;
            let mut h = cw > inside.w - if v { BAR } else { 0 };
            v = ch > inside.h - if h { BAR } else { 0 };
            h = cw > inside.w - if v { BAR } else { 0 };
            (v, h)
        };
        let (x, y) = (inside.x, inside.y);
        let w = (inside.w - if v { BAR } else { 0 }).max(0);
        let hgt = (inside.h - if h { BAR } else { 0 }).max(0);
        let shown = Rect::new(x, y, w, hgt);
        let bars = (v.then(|| Rect::new(shown.right(), y, BAR, hgt)), h.then(|| Rect::new(x, shown.bottom(), w, BAR)));
        let header = if mode == ViewMode::Details { self.header_space() } else { 0 };
        let rows = Rect::new(x, y + header, w, (hgt - header).max(0));
        // Details scrolls by whole rows, List by whole columns.
        let across = (cw - w).max(0);
        let limit = match mode {
            ViewMode::Details => (across, (n - rows.h / ROW_H).max(0) * ROW_H),
            ViewMode::List => {
                let col = self.view.list_width().max(1);
                ((across + col - 1) / col * col, 0)
            }
            _ => (across, (ch - hgt).max(0)),
        };
        Geometry { content, shown, rows, bars, limit }
    }
}
