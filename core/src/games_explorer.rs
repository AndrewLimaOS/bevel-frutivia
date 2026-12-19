//! Games Explorer, Vista's and 7's (lot 10, 2026-12-17, Athrio's order:
//! the ISOs make everything faithful, "from the clock and Wi-Fi button of
//! every era to the Windows 7 games interface"). The window as those
//! Windows wore it: Aero frame (composed by the host), breadcrumb and
//! search band, the games in a grid with their box/icon pictures, a
//! details pane under the selection, categories down the side.
//!
//! The pictures are the era's own from the person's asset pack
//! (`icons/game-<id>`, extracted from their ISO's gameux/shell32); in the
//! no-pack mode a neutral tile drawn by code stands, never called
//! faithful. The list is the recreated games plus any the host detected
//! already installed (`win7games` detection); opening one is the host's
//! (`Effect::Activate(Part::Open)` with `selected_game`).

use crate::era_icons::PackIcons;
use crate::fb::{Framebuffer, Icon, Rect};
use crate::kit::{Effect, Form, Key, Mods, Press};
use crate::text::Fonts;
use crate::theme::{Theme, rgb};
use crate::window::{self, ButtonLook, Frame, TitleButton};
use crate::theme::Era;
use crate::win7games::{CATALOG, CatalogEntry, GameId, NativeState};

/// Which Games Explorer: Vista's (Games folder with details pane) or 7's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GamesLook {
    Vista,
    Seven,
}

impl GamesLook {
    pub const fn title(self) -> &'static str {
        "Games"
    }
    /// The frame record's era: Vista/7's Aero frame is composed by the
    /// host over this record, as the Control Panel's is.
    pub const fn era(self) -> Era {
        Era::Win2000
    }
}

/// One row the host hands over: a catalog game, and whether a copy the
/// person already has was detected on their machine.
/// The program's own icon without a pack: a white pawn on the Vista/7
/// glass blue, drawn by code (the pack's own Games icon replaces it in
/// the window title when present).
pub fn program_icon(size: i32) -> Icon {
    let mut pixels = vec![0xFF2E7CC4u32; (size * size) as usize];
    let u = |v: f64| (v * size as f64 / 32.0) as i32;
    for y in 0..size {
        for x in 0..size {
            let (fx, fy) = (x as f64 * 32.0 / size as f64, y as f64 * 32.0 / size as f64);
            let head = (fx - 16.0).powi(2) + (fy - 9.0).powi(2) <= 20.0;
            let collar = (10.0..22.0).contains(&fx) && (15.0..18.0).contains(&fy);
            let body = fy >= 18.0 && fy < 26.0 && (fx - 16.0).abs() < 3.0 + (fy - 18.0) * 0.45;
            let base = (8.0..24.0).contains(&fx) && (26.0..29.0).contains(&fy);
            if head || collar || body || base {
                pixels[(y * size + x) as usize] = 0xFFFFFFFF;
            }
        }
    }
    let _ = u;
    Icon { width: size, height: size, pixels }
}

#[derive(Clone, Copy, Debug)]
pub struct GameRow {
    pub id: GameId,
    pub detected: bool,
}

/// The games as Games Explorer listed them, recreated first in catalog
/// order, detected originals marked.
pub fn default_rows(detected: impl Fn(&CatalogEntry) -> bool) -> Vec<GameRow> {
    default_rows_for(GamesLook::Seven, detected)
}

/// The rows one look lists: InkBall is Vista's alone (7 dropped it),
/// the Internet games are 7's (Vista's media had none, measured
/// 2026-12-19).
pub fn default_rows_for(look: GamesLook, detected: impl Fn(&CatalogEntry) -> bool) -> Vec<GameRow> {
    CATALOG
        .iter()
        .filter(|e| e.id != GameId::ClassicPaint)
        .filter(|e| match e.id {
            GameId::InkBall => look == GamesLook::Vista,
            GameId::InternetSpades | GameId::InternetCheckers | GameId::InternetBackgammon => {
                look == GamesLook::Seven
            }
            _ => true,
        })
        .map(|e| GameRow { id: e.id, detected: detected(e) })
        .collect()
}

/// The recreated sibling program for a game, beside Games Explorer.
pub fn sibling_exe(id: GameId) -> Option<&'static str> {
    Some(match id {
        GameId::Solitaire => "solitaire.exe",
        GameId::SpiderSolitaire => "spider.exe",
        GameId::Minesweeper => "minefield.exe",
        GameId::FreeCell => "freecell.exe",
        GameId::Hearts => "hearts.exe",
        GameId::ChessTitans => "chess.exe",
        GameId::MahjongTitans => "mahjong.exe",
        GameId::PurblePlace => "purble.exe",
        GameId::InkBall => "inkball.exe",
        GameId::ClassicPaint => "paint.exe",
        GameId::InternetSpades | GameId::InternetCheckers | GameId::InternetBackgammon => return None,
    })
}

/// Where a detected classic install would stand, best first.
pub fn detect_paths(entry: &CatalogEntry) -> Vec<String> {
    entry
        .exe_candidates
        .iter()
        .map(|exe| format!("{}\\{}\\{exe}", crate::win7games::TYPICAL_INSTALL_ROOT, entry.folder))
        .collect()
}

/// A game's pack-icon slug (`icons/game-<slug>`).
pub fn game_slug(id: GameId) -> &'static str {
    match id {
        GameId::Solitaire => "solitaire",
        GameId::SpiderSolitaire => "spider-solitaire",
        GameId::Minesweeper => "minesweeper",
        GameId::FreeCell => "freecell",
        GameId::Hearts => "hearts",
        GameId::ChessTitans => "chess-titans",
        GameId::MahjongTitans => "mahjong-titans",
        GameId::PurblePlace => "purble-place",
        GameId::InkBall => "inkball",
        GameId::InternetSpades => "internet-spades",
        GameId::InternetCheckers => "internet-checkers",
        GameId::InternetBackgammon => "internet-backgammon",
        GameId::ClassicPaint => "classic-paint",
    }
}

/// The category a game sat in, as Games Explorer grouped them.
pub fn game_category(id: GameId) -> &'static str {
    match id {
        GameId::Solitaire | GameId::SpiderSolitaire | GameId::FreeCell | GameId::Hearts => "Card Games",
        GameId::ChessTitans | GameId::MahjongTitans | GameId::PurblePlace | GameId::Minesweeper | GameId::InkBall => "Puzzle and Board",
        GameId::InternetSpades | GameId::InternetCheckers | GameId::InternetBackgammon => "Internet Games",
        GameId::ClassicPaint => "Accessories",
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Icon,
    Minimize,
    Maximize,
    Close,
    Search,
    Item(usize),
    Open,
}

const CELL: (i32, i32) = (148, 104);
const HEADER_H: i32 = 64;
const DETAILS_H: i32 = 64;
const SIDE_W: i32 = 148;

pub struct GamesExplorerWindow {
    look: GamesLook,
    rows: Vec<GameRow>,
    selected: usize,
    query: String,
    focus: Part,
    hover: Option<Part>,
    pressed: Option<Part>,
    active: bool,
    pack_icons: PackIcons,
}

impl GamesExplorerWindow {
    pub fn new(look: GamesLook, rows: Vec<GameRow>) -> GamesExplorerWindow {
        GamesExplorerWindow {
            look,
            rows,
            selected: 0,
            query: String::new(),
            focus: Part::Item(0),
            hover: None,
            pressed: None,
            active: true,
            pack_icons: PackIcons::new(),
        }
    }

    pub fn look(&self) -> GamesLook {
        self.look
    }
    pub fn set_look(&mut self, look: GamesLook) {
        self.look = look;
    }
    pub fn set_rows(&mut self, rows: Vec<GameRow>) {
        self.rows = rows;
        self.selected = self.selected.min(self.item_count().saturating_sub(1));
    }
    pub fn set_pack_icons(&mut self, icons: PackIcons) {
        self.pack_icons = icons;
    }

    pub fn has_pack_icons(&self) -> bool {
        !self.pack_icons.is_empty()
    }

    fn shown(&self) -> Vec<GameRow> {
        let needle = self.query.to_lowercase();
        self.rows
            .iter()
            .copied()
            .filter(|r| needle.is_empty() || crate::win7games::entry(r.id).name.to_lowercase().contains(&needle))
            .collect()
    }

    pub fn item_count(&self) -> usize {
        self.shown().len()
    }

    pub fn selected_game(&self) -> Option<&'static CatalogEntry> {
        self.shown().get(self.selected).map(|row| crate::win7games::entry(row.id))
    }
    fn selected_row(&self) -> Option<GameRow> {
        self.shown().get(self.selected).copied()
    }

    pub fn select(&mut self, i: usize) {
        if i < self.item_count() {
            self.selected = i;
            self.focus = Part::Item(i);
        }
    }

    fn content(&self) -> Rect {
        let (w, h) = self.size();
        let top = window::CLIENT_Y + HEADER_H + 6;
        Rect::new(8, top, w - 16, h - top - DETAILS_H - 12)
    }

    fn columns(&self) -> usize {
        (((self.content().w - SIDE_W) / CELL.0).max(1)) as usize
    }

    pub fn item_rect(&self, i: usize) -> Rect {
        let area = self.content();
        let cols = self.columns().max(1);
        let (col, row) = ((i % cols) as i32, (i / cols) as i32);
        Rect::new(area.x + SIDE_W + col * CELL.0, area.y + row * CELL.1, CELL.0, CELL.1)
    }

    fn search_rect(&self) -> Rect {
        let (w, _) = self.size();
        Rect::new(w - 196, window::CLIENT_Y + 8, 184, 22)
    }

    fn details_text(&self) -> String {
        match self.selected_row() {
            Some(row) => {
                let entry = crate::win7games::entry(row.id);
                let state = match (row.detected, entry.native) {
                    (true, _) => "Installed on this computer",
                    (false, NativeState::Recreated) => "Recreated in Bevel Frutivia",
                    (false, NativeState::ClassicExists) => "Classic edition in Bevel Frutivia",
                    (false, NativeState::Missing | NativeState::LogicInProgress | NativeState::LogicStarted) => "Not recreated yet",
                };
                format!("{} — {} · {}", entry.name, game_category(row.id), state)
            }
            None => "No games match the search.".to_string(),
        }
    }
}

impl Form for GamesExplorerWindow {
    type Part = Part;

    fn title(&self) -> &str {
        self.look.title()
    }

    fn size(&self) -> (i32, i32) {
        (760, 560)
    }

    fn layout(&mut self, _fonts: &Fonts) {}

    fn paint(&self, fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts) {
        let (w, h) = self.size();
        let icon = crate::era_icons::sized(&self.pack_icons, "icons/games-explorer", 16)
            .unwrap_or_else(|| program_icon(16));
        let buttons = [TitleButton::Minimize, TitleButton::Maximize, TitleButton::Close].map(|button| ButtonLook {
            button,
            rect: window::title_button_rect(w, button),
            pressed: self.pressed == Some(match button {
                TitleButton::Minimize => Part::Minimize,
                TitleButton::Maximize => Part::Maximize,
                _ => Part::Close,
            }),
            enabled: button != TitleButton::Maximize,
        });
        let frame = Frame { era: self.look.era(), title: self.title(), active: self.active, icon: Some(&icon), buttons: &buttons };
        window::paint_frame(fb, theme, fonts, &frame);
        // Header band: breadcrumb + search, as Vista/7 Explorer wore it.
        let band = Rect::new(8, window::CLIENT_Y + 4, w - 16, HEADER_H - 4);
        fb.fill(band, rgb(0xEAF2FB));
        fb.frame(band, rgb(0xB8CCE4), rgb(0xB8CCE4));
        let crumb = Rect::new(16, window::CLIENT_Y + 10, w - 228, 20);
        fb.fill(crumb, rgb(0xFFFFFF));
        fb.frame(crumb, rgb(0x8FB0D8), rgb(0x8FB0D8));
        fonts.regular.draw(fb, crumb.x + 7, crumb.y + 3, "Games", rgb(0x1F3864));
        let search = self.search_rect();
        fb.fill(search, rgb(0xFFFFFF));
        fb.frame(search, if self.focus == Part::Search { rgb(0x3399FF) } else { rgb(0x8FB0D8) }, rgb(0x8FB0D8));
        let (shown, color) = if self.query.is_empty() {
            ("Search".to_string(), rgb(0x808080))
        } else {
            (self.query.clone(), theme.colors.text)
        };
        fonts.regular.draw(fb, search.x + 7, search.y + 4, &fonts.regular.elide(&shown, search.w - 16), color);
        fonts.regular.draw(fb, 16, window::CLIENT_Y + 40, "Games Explorer", rgb(0x1F3864));
        // Side categories.
        let content = self.content();
        fb.fill(content, rgb(0xFFFFFF));
        fb.frame(content, rgb(0xB8CCE4), rgb(0xB8CCE4));
        let side = Rect::new(content.x, content.y, SIDE_W, content.h);
        fb.fill(side, rgb(0xF2F7FC));
        fb.vline(side.right() - 1, side.y, side.h, rgb(0xB8CCE4));
        let mut y = side.y + 12;
        for category in ["All Games", "Card Games", "Puzzle and Board", "Internet Games"] {
            fonts.regular.draw(fb, side.x + 14, y, category, rgb(0x0066CC));
            y += 20;
        }
        // The games grid: pack box/icon where present, neutral tile else.
        for (i, row) in self.shown().iter().enumerate() {
            let rect = self.item_rect(i);
            if rect.bottom() > content.bottom() {
                continue;
            }
            if i == self.selected {
                fb.fill(rect.inset(3, 3, 3, 3), rgb(0xDCEBFC));
                fb.frame(rect.inset(3, 3, 3, 3), rgb(0x99C2E8), rgb(0x99C2E8));
            }
            let name = crate::era_icons::game_name(game_slug(row.id));
            match crate::era_icons::sized(&self.pack_icons, &name, 48) {
                Some(picture) => fb.draw_icon(&picture, rect.x + (rect.w - 48) / 2, rect.y + 10),
                None => {
                    let tile = Rect::new(rect.x + (rect.w - 48) / 2, rect.y + 10, 48, 48);
                    fb.fill(tile, rgb(0xDCE9F5));
                    fb.frame(tile, rgb(0x8FB0D8), rgb(0x8FB0D8));
                }
            }
            let label = crate::win7games::entry(row.id).name;
            let shown_label = fonts.regular.elide(label, rect.w - 12);
            let tw = fonts.regular.measure(&shown_label);
            fonts.regular.draw(fb, rect.x + (rect.w - tw) / 2, rect.y + 64, &shown_label, rgb(0x0066CC));
            if row.detected {
                let mark = "Installed";
                let mw = fonts.regular.measure(mark);
                fonts.regular.draw(fb, rect.x + (rect.w - mw) / 2, rect.y + 80, mark, rgb(0x3C7A1E));
            }
        }
        // Details pane.
        let details = Rect::new(8, h - DETAILS_H - 6, w - 16, DETAILS_H);
        fb.fill(details, rgb(0xEAF2FB));
        fb.frame(details, rgb(0xB8CCE4), rgb(0xB8CCE4));
        if let Some(row) = self.selected_row() {
            let name = crate::era_icons::game_name(game_slug(row.id));
            if let Some(picture) = crate::era_icons::sized(&self.pack_icons, &name, 32) {
                fb.draw_icon(&picture, details.x + 12, details.y + 14);
            }
        }
        let text = fonts.regular.elide(&self.details_text(), details.w - 64);
        fonts.regular.draw(fb, details.x + 56, details.y + 14, &text, rgb(0x1F3864));
        fonts.regular.draw(fb, details.x + 56, details.y + 32, "Double-click to play.", rgb(0x595959));
    }

    fn hit(&self, x: i32, y: i32) -> Option<Part> {
        let (w, _) = self.size();
        for (button, part) in [(TitleButton::Minimize, Part::Minimize), (TitleButton::Maximize, Part::Maximize), (TitleButton::Close, Part::Close)] {
            if window::title_button_rect(w, button).contains(x, y) {
                return Some(part);
            }
        }
        if Rect::new(5, 4, 16, 16).contains(x, y) {
            return Some(Part::Icon);
        }
        if self.search_rect().contains(x, y) {
            return Some(Part::Search);
        }
        for i in 0..self.item_count() {
            if self.item_rect(i).contains(x, y) {
                return Some(Part::Item(i));
            }
        }
        None
    }

    fn rect(&self, part: Part) -> Option<Rect> {
        let (w, _) = self.size();
        match part {
            Part::Icon => Some(Rect::new(5, 4, 16, 16)),
            Part::Minimize => Some(window::title_button_rect(w, TitleButton::Minimize)),
            Part::Maximize => Some(window::title_button_rect(w, TitleButton::Maximize)),
            Part::Close => Some(window::title_button_rect(w, TitleButton::Close)),
            Part::Search => Some(self.search_rect()),
            Part::Item(i) => Some(self.item_rect(i)),
            Part::Open => None,
        }
    }

    fn enabled(&self, part: Part) -> bool {
        part != Part::Maximize
    }

    fn focus(&self) -> Part {
        self.focus
    }

    fn set_focus(&mut self, part: Part) {
        self.focus = part;
        if let Part::Item(i) = part {
            self.select(i);
        }
    }

    fn tab_stops(&self) -> Vec<Part> {
        vec![Part::Item(self.selected), Part::Search]
    }

    fn set_pressed(&mut self, part: Option<Part>) {
        self.pressed = part;
    }

    fn set_active(&mut self, active: bool) {
        self.active = active;
    }

    fn show_keys(&mut self) {}

    fn enter(&self) -> Part {
        Part::Open
    }

    fn escape(&self) -> Part {
        Part::Close
    }

    fn key(&mut self, key: Key, _mods: Mods) -> Option<Vec<Effect<Part>>> {
        if self.focus == Part::Search {
            match key {
                Key::Other(0x08) => {
                    self.query.pop();
                    self.selected = 0;
                    return Some(Vec::new());
                }
                Key::Escape => {
                    self.query.clear();
                    self.selected = 0;
                    self.focus = Part::Item(0);
                    return Some(Vec::new());
                }
                Key::Down => {
                    self.focus = Part::Item(self.selected);
                    return Some(Vec::new());
                }
                _ => {}
            }
        }
        match key {
            Key::Left => self.selected = self.selected.saturating_sub(1),
            Key::Right => self.selected = (self.selected + 1).min(self.item_count().saturating_sub(1)),
            Key::Up => self.selected = self.selected.saturating_sub(self.columns().max(1)),
            Key::Down => self.selected = (self.selected + self.columns().max(1)).min(self.item_count().saturating_sub(1)),
            Key::Enter | Key::Space => {
                return Some(if self.selected_game().is_some() { vec![Effect::Activate(Part::Open)] } else { Vec::new() });
            }
            _ => return None,
        }
        self.focus = Part::Item(self.selected);
        Some(Vec::new())
    }

    fn typed(&mut self, ch: char) -> Vec<Effect<Part>> {
        if self.focus == Part::Search && !ch.is_control() && self.query.chars().count() < 48 {
            self.query.push(ch);
            self.selected = 0;
        }
        Vec::new()
    }

    fn access(&mut self, _ch: char) -> Vec<Effect<Part>> {
        Vec::new()
    }

    fn space(&mut self) -> Vec<Effect<Part>> {
        self.key(Key::Space, Mods::default()).unwrap_or_default()
    }

    fn press(&mut self, part: Option<Part>, _x: i32, _y: i32) -> Press<Part> {
        match part {
            Some(Part::Minimize | Part::Close) => Press::Hold(part.unwrap()),
            Some(Part::Icon) => Press::Act(Part::Icon),
            Some(Part::Search) => {
                self.focus = Part::Search;
                Press::Done
            }
            Some(Part::Item(i)) => {
                self.select(i);
                Press::Done
            }
            _ => Press::Nothing,
        }
    }

    fn double_click(&mut self, x: i32, y: i32) -> Option<Vec<Effect<Part>>> {
        match self.hit(x, y) {
            Some(Part::Item(i)) => {
                self.select(i);
                Some(vec![Effect::Activate(Part::Open)])
            }
            _ => None,
        }
    }

    fn hover(&mut self, x: i32, y: i32) -> bool {
        let hover = self.hit(x, y);
        let changed = hover != self.hover;
        self.hover = hover;
        changed
    }

    fn pointer_left(&mut self) -> bool {
        let changed = self.hover.is_some();
        self.hover = None;
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn games_list_search_and_categories() {
        let mut window = GamesExplorerWindow::new(GamesLook::Seven, default_rows(|_| false));
        assert_eq!(window.item_count(), 11);
        assert_eq!(window.selected_game().map(|r| r.id), Some(GameId::Solitaire));
        window.focus = Part::Search;
        for c in "spider".chars() {
            window.typed(c);
        }
        assert_eq!(window.item_count(), 1);
        assert_eq!(window.selected_game().map(|r| r.id), Some(GameId::SpiderSolitaire));
        assert_eq!(game_category(GameId::ChessTitans), "Puzzle and Board");
        assert_eq!(crate::era_icons::game_name(game_slug(GameId::PurblePlace)), "icons/game-purble-place");
    }
}
