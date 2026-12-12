//! Windows 7 Basic's Start menu in the bar (brief 114): an ordinary `Menu` of the bar's menu
//! machinery (`MenuStyle::SevenStart`), its entries in a fixed order (`menu`), laid out from
//! `seven::menu::layout` and painted by `seven::menu::paint`, so the pointer, the keys and the
//! cascades work as the classic Start menu's do. Since brief 119 it is laid out and drawn at the
//! scale in force, in the screen's own pixels (`seven::Dpi`): the platform shows its window
//! unenlarged.
//!
//! The entries, in order: the programs started most often (often.txt), a separator, All Programs
//! (the Programs cascade, 2000's look: PROVISIONAL), the search box (a click opens Quick Search:
//! PROVISIONAL), the user's name (their profile folder), Documents, Pictures, Music, a separator,
//! Computer, a separator, Control Panel, Devices and Printers, Default Programs, Help and Support,
//! Shut down and its arrow (both the classic Shut Down window: PROVISIONAL). "Games" is left out:
//! today's Windows has no such place. A separator stands where it belongs also after an empty
//! list: `item_at` counts on it.
//!
//! The search box chosen by the keys: no picture exists; a one-pixel frame in `HOT_FRAME`
//! (PROVISIONAL, Bevel95's choice) marks it so the menu can be used with the keys.

use crate::fb::{Framebuffer, Icon, Rect};
use crate::paint::{EntryKind, Menu, MenuEntry, MenuLayout};
use crate::seven::Dpi;
use crate::programs::{Folder, Item as ProgramItem};
use crate::seven::menu::{self as sm, List, ListRow, ProgramRow, RightEntry, SevenMenu};
use crate::text::Fonts;

/// The right column's entries below the user's name, top to bottom (`None`: a separator).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Right {
    Documents,
    Pictures,
    Music,
    Computer,
    ControlPanel,
    Devices,
    DefaultPrograms,
    Help,
    /// Windows Vista's menu only (2026-12-09).
    Games,
    Search,
    RecentItems,
    Network,
    ConnectTo,
}

/// Windows Vista's right column below the user's name (2026-12-09), Games only when asked for.
fn vista_right(games: bool) -> Vec<Option<(Right, &'static str)>> {
    let mut list = vec![Some((Right::Documents, "Documents")), Some((Right::Pictures, "Pictures")), Some((Right::Music, "Music"))];
    if games {
        list.push(Some((Right::Games, "Games")));
    }
    list.extend([
        None,
        Some((Right::Search, "Search")),
        Some((Right::RecentItems, "Recent Items")),
        Some((Right::Computer, "Computer")),
        Some((Right::Network, "Network")),
        Some((Right::ConnectTo, "Connect To")),
        None,
        Some((Right::ControlPanel, "Control Panel")),
        Some((Right::DefaultPrograms, "Default Programs")),
        Some((Right::Help, "Help and Support")),
    ]);
    list
}

fn as_entries(list: &[Option<(Right, &str)>]) -> Vec<RightEntry> {
    list.iter().map(|e| e.map_or(RightEntry::Separator, |(_, l)| RightEntry::Item(l.into()))).collect()
}

const RIGHT: [Option<(Right, &str)>; 10] = [
    Some((Right::Documents, "Documents")),
    Some((Right::Pictures, "Pictures")),
    Some((Right::Music, "Music")),
    None,
    Some((Right::Computer, "Computer")),
    None,
    Some((Right::ControlPanel, "Control Panel")),
    Some((Right::Devices, "Devices and Printers")),
    Some((Right::DefaultPrograms, "Default Programs")),
    Some((Right::Help, "Help and Support")),
];

/// What an entry of the 7 Start menu is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    Program(usize),
    AllPrograms,
    /// All Programs opened in place: a row (its index in `Menu::seven_list`), and Back.
    Row(usize),
    Back,
    Search,
    User,
    Right(Right),
    /// Shut down and its arrow (7); Vista's power button.
    ShutDown,
    /// Vista's lock button and its arrow button (the power menu).
    Lock,
    PowerMenu,
}

/// The mark of the search box chosen by the keys (PROVISIONAL: no picture exists).
pub const HOT_FRAME: u32 = 0xFF7D_A2CE;

/// A 7 Start menu's shape (`Menu::seven`): the scale in quarters, its height, how many of the
/// right column's lines it keeps, and whether the user tile shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shape {
    pub quarters: i32,
    pub height: i32,
    pub right: usize,
    pub tile: bool,
    /// Bevel95's own "Thicker lines at larger sizes" (brief 120, step 4).
    pub thick: bool,
    /// Windows Vista's menu (`vista_menu`), with or without Games.
    pub vista: bool,
    pub games: bool,
}

impl Shape {
    fn dpi(self) -> Dpi {
        Dpi::from_quarters(self.quarters).unwrap_or_default()
    }
}

fn right_list() -> Vec<RightEntry> {
    RIGHT.iter().map(|e| e.map_or(RightEntry::Separator, |(_, l)| RightEntry::Item(l.into()))).collect()
}

/// The menu's shape and how many programs it keeps in a room `max_h` rows high (the screen above
/// the bar, in the screen's own pixels) at `dpi`: Windows' own height (room for ten programs) while
/// it fits; shorter, the programs go first, then the user tile, then the right column's lines from
/// its bottom (`seven::menu::fit`); All Programs, the search box and Shut down always stay.
pub fn fit(dpi: Dpi, programs: usize, max_h: i32) -> (Shape, usize) {
    let (height, p, right, tile) = sm::fit(dpi, programs, &right_list(), max_h);
    (Shape { quarters: dpi.quarters(), height, right, tile, thick: false, vista: false, games: false }, p)
}

/// Windows Vista's menu's shape and how many programs it keeps in a room `max_h` rows high (at
/// 100%: the Vista style enlarges it whole), with or without Games (`vista_start::fit`).
pub fn vista_fit(programs: usize, max_h: i32, games: bool) -> (Shape, usize) {
    let (height, p, right, tile) = crate::vista_start::fit(programs, &as_entries(&vista_right(games)), max_h);
    (Shape { quarters: 4, height, right, tile, thick: false, vista: true, games }, p)
}

/// Windows Vista's Start menu (2026-12-09) for the Windows user `user` and the programs started
/// most often (names, 32x32 pictures), in a room `max_h` rows high: the 7 menu's model and
/// behaviour with Vista's entries (the right column's Search, Recent Items, Network and Connect To;
/// Games when `games`), its power and lock buttons and the arrow button with its menu
/// (`PowerMenu`, a submenu), laid out and painted by `vista_start`. Vista's pinned Internet and
/// E-mail are not built: the often-used programs stand from the top.
pub fn vista_menu(user: &str, programs: &[(String, Option<Icon>)], max_h: i32, games: bool) -> Menu {
    let (shape, p) = vista_fit(programs.len(), max_h, games);
    let mut entries: Vec<MenuEntry> = programs[..p].iter().map(|(n, i)| MenuEntry::item(n, i.clone())).collect();
    entries.push(MenuEntry::separator());
    entries.push(MenuEntry::submenu("All Programs", None));
    entries.push(MenuEntry::item("Start Search", None));
    entries.push(MenuEntry::item(user, None));
    for e in sm::trimmed(&as_entries(&vista_right(games)), shape.right) {
        entries.push(match e {
            RightEntry::Item(label) => MenuEntry::item(&label, None),
            RightEntry::Separator => MenuEntry::separator(),
        });
    }
    entries.push(MenuEntry::item("Shut Down", None));
    entries.push(MenuEntry::item("Lock this computer", None));
    entries.push(MenuEntry::submenu("Shut Down options", None));
    Menu { entries, user: user.to_string(), seven: Some(shape), ..Menu::default() }
}

/// The entries of Vista's power menu (the arrow button's) that Bevel95 carries out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VistaPower {
    SwitchUser,
    LogOff,
    Lock,
    Restart,
    Sleep,
    ShutDown,
}

/// Vista's power menu (the capture `vista-sm-arrow-menu`: Switch User, Log Off, Lock | Restart |
/// Sleep, Hibernate, Shut Down), without Hibernate, which Bevel95 has no command for.
const VISTA_POWER: [Option<(VistaPower, &str)>; 8] = [
    Some((VistaPower::SwitchUser, "Switch &User")),
    Some((VistaPower::LogOff, "&Log Off")),
    Some((VistaPower::Lock, "L&ock")),
    None,
    Some((VistaPower::Restart, "&Restart")),
    None,
    Some((VistaPower::Sleep, "&Sleep")),
    Some((VistaPower::ShutDown, "Shut &Down")),
];

/// The arrow button's menu (a Vista popup menu).
pub fn vista_power_menu() -> Menu {
    Menu::new(VISTA_POWER.iter().map(|e| e.map_or_else(MenuEntry::separator, |(_, l)| MenuEntry::item(l, None))).collect())
}

/// What entry `index` of `vista_power_menu` does.
pub fn vista_power_at(index: usize) -> Option<VistaPower> {
    VISTA_POWER.get(index).copied().flatten().map(|(p, _)| p)
}

/// The right column of a menu made by `menu` or `vista_menu`, as made (before trimming).
fn right_of(s: Shape) -> Vec<Option<(Right, &'static str)>> {
    if s.vista { vista_right(s.games) } else { RIGHT.to_vec() }
}

/// The 7 Start menu for the Windows user `user` and the programs started most often (names,
/// pictures of the scale's size), for a room `max_h` rows high at `dpi`.
pub fn menu(user: &str, programs: &[(String, Option<Icon>)], max_h: i32, dpi: Dpi) -> Menu {
    let (shape, p) = fit(dpi, programs.len(), max_h);
    let mut entries: Vec<MenuEntry> = programs[..p].iter().map(|(n, i)| MenuEntry::item(n, i.clone())).collect();
    entries.push(MenuEntry::separator());
    entries.push(MenuEntry::submenu("All Programs", None));
    entries.push(MenuEntry::item("Search programs and files", None));
    entries.push(MenuEntry::item(user, None));
    for e in sm::trimmed(&right_list(), shape.right) {
        entries.push(match e {
            RightEntry::Item(label) => MenuEntry::item(&label, None),
            RightEntry::Separator => MenuEntry::separator(),
        });
    }
    entries.push(MenuEntry::item("Shut down", None));
    entries.push(MenuEntry::item("Shut down options", None));
    Menu { entries, user: user.to_string(), seven: Some(shape), ..Menu::default() }
}

fn shape(menu: &Menu) -> Shape {
    menu.seven.unwrap_or(Shape { quarters: 4, height: sm::MEASURED_H, right: RIGHT.len(), tile: true, thick: false, vista: false, games: false })
}

fn programs_of(menu: &Menu) -> usize {
    menu.entries.iter().position(|e| e.kind == EntryKind::Separator).unwrap_or(0)
}

/// What entry `index` of a menu made by `menu` is (`None`: a separator).
pub fn item_at(menu: &Menu, index: usize) -> Option<Item> {
    let p = programs_of(menu);
    let open = menu.seven_list.is_some();
    if index < p {
        return Some(if open { Item::Row(index) } else { Item::Program(index) });
    }
    let all = if open { Item::Back } else { Item::AllPrograms };
    let mut tail: Vec<Option<Item>> = vec![None, Some(all), Some(Item::Search), Some(Item::User)];
    // The right column's entries are the list's first ones, in its order (only trailing lines left out).
    let s = shape(menu);
    let list = right_of(s);
    let shown = sm::trimmed(&as_entries(&list), s.right).len();
    tail.extend(list.iter().take(shown).map(|e| e.map(|(r, _)| Item::Right(r))));
    if s.vista {
        tail.extend([Some(Item::ShutDown), Some(Item::Lock), Some(Item::PowerMenu)]);
    } else {
        tail.extend([Some(Item::ShutDown), Some(Item::ShutDown)]);
    }
    tail.get(index - p).copied().flatten()
}

/// The `SevenMenu` the core paints for `menu`.
fn seven_of(menu: &Menu) -> SevenMenu {
    let s = shape(menu);
    let p = programs_of(menu);
    let list = menu.seven_list.clone();
    let programs = match list {
        Some(_) => Vec::new(),
        None => menu.entries[..p].iter().map(|e| ProgramRow { name: e.label.clone(), icon: e.icon.clone(), submenu: false }).collect(),
    };
    let n = menu.entries.len();
    // The entry under the pointer or chosen by keys, as Windows 7 draws it (brief 116); under the
    // Vista style the last three are the power, lock and arrow buttons.
    let vista = s.vista;
    let hot = menu.hover.and_then(|i| match i {
        i if i < p && list.is_some() => Some(sm::Hot::ListRow(i)),
        i if i < p => Some(sm::Hot::Program(i)),
        i if i == p + 1 => Some(sm::Hot::AllPrograms),
        i if i == p + 2 => Some(sm::Hot::Search),
        i if vista && i + 3 == n => Some(sm::Hot::ShutDown),
        i if vista && i + 2 == n => Some(sm::Hot::Lock),
        i if !vista && i + 2 == n => Some(sm::Hot::ShutDown),
        i if i + 1 == n => Some(sm::Hot::ShutDownArrow),
        i if i >= p + 3 => Some(sm::Hot::Right(i - (p + 3))),
        _ => None,
    });
    let right = sm::trimmed(&as_entries(&right_of(s)), s.right);
    // Vista's Recent Items shows its fold-out arrow (the user's name is entry 0).
    let arrow_entry = right_of(s).iter().take(right.len()).position(|e| matches!(e, Some((Right::RecentItems, _)))).map(|k| k + 1).filter(|_| vista);
    SevenMenu {
        programs,
        user: menu.user.clone(),
        user_picture: menu.user_picture.clone(),
        right,
        height: s.height,
        hot,
        dpi: s.dpi(),
        tile: s.tile,
        thick: s.thick,
        list,
        vista,
        arrow_entry,
        search_hint: if vista { "Start Search".into() } else { SevenMenu::default().search_hint },
        ..SevenMenu::default()
    }
}

/// All Programs' rows for the Programs tree `tree` (Windows 7's order: a folder's programs, then
/// its folders, each open folder's rows after it, one step further in), with the open folders
/// `open` (by their paths), each program's picture from `picture` and every folder's `folder`.
pub fn list_rows(tree: &Folder, open: &[Vec<usize>], picture: &mut impl FnMut(&ProgramItem) -> Option<Icon>, folder: &Option<Icon>) -> Vec<ListRow> {
    fn add(rows: &mut Vec<ListRow>, f: &Folder, path: &mut Vec<usize>, open: &[Vec<usize>], picture: &mut impl FnMut(&ProgramItem) -> Option<Icon>, folder: &Option<Icon>) {
        let depth = path.len() as i32;
        for (i, item) in f.items.iter().enumerate() {
            rows.push(ListRow { name: item.name.clone(), icon: picture(item), depth, folder: false, path: path.clone(), item: Some(i) });
        }
        for (j, inner) in f.folders.iter().enumerate() {
            path.push(j);
            rows.push(ListRow { name: inner.name.clone(), icon: folder.clone(), depth, folder: true, path: path.clone(), item: None });
            if open.contains(path) {
                add(rows, inner, path, open, picture, folder);
            }
            path.pop();
        }
    }
    let mut rows = Vec::new();
    add(&mut rows, tree, &mut Vec::new(), open, picture, folder);
    rows
}

/// Opens All Programs in place of the programs (brief 120): the rows of `list` stand where the
/// programs stood (kept for Back), All Programs' row becomes Back (under the pointer if All
/// Programs was).
pub fn open_list(menu: &mut Menu, list: List) {
    if menu.seven_list.is_some() {
        return set_list(menu, list);
    }
    let p = programs_of(menu);
    let was_hot = menu.hover == Some(p + 1);
    menu.seven_saved = menu.entries.drain(..p).collect();
    let rows: Vec<MenuEntry> = list.rows.iter().map(|r| MenuEntry::item(&r.name, None)).collect();
    let n = rows.len();
    menu.entries.splice(0..0, rows);
    menu.entries[n + 1] = MenuEntry::item("Back", None);
    menu.seven_list = Some(list);
    menu.hover = was_hot.then_some(n + 1);
}

/// All Programs' rows anew (a folder opened or closed, the rows scrolled): the entries follow.
pub fn set_list(menu: &mut Menu, list: List) {
    let Some(old) = &menu.seven_list else {
        return;
    };
    let p = old.rows.len();
    let hover_tail = menu.hover.filter(|&h| h >= p).map(|h| h - p);
    let rows: Vec<MenuEntry> = list.rows.iter().map(|r| MenuEntry::item(&r.name, None)).collect();
    let n = rows.len();
    menu.entries.splice(0..p, rows);
    menu.hover = match hover_tail {
        Some(t) => Some(n + t),
        None => menu.hover.map(|h| h.min(n.saturating_sub(1))).filter(|_| n > 0),
    };
    menu.seven_list = Some(list);
}

/// Back: the programs stand again where All Programs' rows stood; Back is All Programs again.
pub fn close_list(menu: &mut Menu) {
    let Some(list) = menu.seven_list.take() else {
        return;
    };
    let p = list.rows.len();
    let was_back = menu.hover == Some(p + 1);
    let saved = std::mem::take(&mut menu.seven_saved);
    let k = saved.len();
    menu.entries.splice(0..p, saved);
    menu.entries[k + 1] = MenuEntry::submenu("All Programs", None);
    menu.hover = was_back.then_some(k + 1);
}

/// All Programs' list of a menu with it open, and its layout's row page and scroll bar.
pub fn list_scroll(menu: &Menu) -> Option<(List, usize, Option<sm::ListScroll>)> {
    let list = menu.seven_list.clone()?;
    let seven = seven_of(menu);
    let l = sm::layout(&seven, seven.height);
    let page = if seven.vista { (l.list_area.h / l.geo.list_pitch).max(1) as usize } else { sm::list_page(&l.geo, seven.height) };
    Some((list, page, l.scroll))
}

/// The row of All Programs (opened in place) whose picture `index` is: its box, for the caller's
/// true pictures of the scale's small size.
pub fn list_icon_boxes(menu: &Menu) -> Vec<(usize, Rect)> {
    let seven = seven_of(menu);
    let l = sm::layout(&seven, seven.height);
    l.list_rows.iter().map(|(i, _)| *i).zip(l.list_icons).collect()
}

/// Where each entry goes (one rectangle per entry, the part for pointing; a separator's empty), in
/// the screen's own pixels at the menu's scale.
pub fn layout(menu: &Menu) -> MenuLayout {
    let seven = seven_of(menu);
    let l = sm::layout(&seven, seven.height);
    let p = seven.programs.len();
    let none = Rect::new(0, 0, 0, 0);
    let mut rects: Vec<Rect> = match &seven.list {
        // All Programs opened in place: the rows shown (cut to the rows' area), the others none.
        Some(list) => {
            let mut rects = vec![none; list.rows.len()];
            for (i, r) in &l.list_rows {
                rects[*i] = Rect::new(r.x + 2, r.y, r.w - 4, r.h);
            }
            rects
        }
        None => l.program_rows.clone(),
    };
    rects.extend([none, l.all_programs, l.search_box]);
    let mut rows = l.entry_rows.iter();
    rects.push(rows.next().copied().unwrap_or(none));
    for e in &seven.right {
        rects.push(match e {
            RightEntry::Item(_) => rows.next().copied().unwrap_or(none),
            RightEntry::Separator => none,
        });
    }
    if seven.vista {
        // Vista's three buttons, whole.
        rects.extend([l.shut_down, l.lock, l.shut_down_arrow]);
    } else {
        // For pointing: the button's and the arrow's faces inside their light rings.
        rects.extend([l.shut_down.inset(1, 1, 0, 1), l.shut_down_arrow.inset(0, 1, 1, 1)]);
    }
    debug_assert_eq!(rects.len(), menu.entries.len(), "{p} programs");
    let w = l.geo.width;
    MenuLayout { width: w, height: seven.height, rects, shortcut_x: 0, frame: 0, columns: vec![(0, w)], lines: Vec::new(), scroll: None }
}

/// The boxes of the program rows' pictures (the scale's icon size), by entry index: the caller
/// draws a true picture of that size there (the owner, 2026-11-25).
pub fn live_icon_boxes(menu: &Menu) -> Vec<(usize, Rect)> {
    let seven = seven_of(menu);
    sm::layout(&seven, seven.height).program_icons.into_iter().enumerate().collect()
}

/// Paints the 7 Start menu (`fb` as `layout` makes it).
pub fn paint(fb: &mut Framebuffer, fonts: &Fonts, menu: &Menu, layout: &MenuLayout) {
    let seven = seven_of(menu);
    let l = sm::layout(&seven, seven.height);
    let _ = fonts;
    sm::paint(fb, &seven, &l);
    // The search box chosen by keys has no picture of its own in the captures: the old frame.
    if seven.hot == Some(sm::Hot::Search)
        && let Some(r) = menu.hover.and_then(|i| layout.rects.get(i)).copied().filter(|r| r.w > 0)
    {
        fb.frame(r, HOT_FRAME, HOT_FRAME);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(n: usize) -> Vec<(String, Option<Icon>)> {
        (0..n).map(|i| (format!("Program {i}"), None)).collect()
    }

    /// Every entry by its place, with and without programs, at every measured scale; the layout
    /// gives each a place inside the menu, found again by the pointer; separators are none.
    #[test]
    fn every_entry_is_known_and_found() {
        use crate::paint::MenuStyle;
        for q in 4..=8 {
            let dpi = Dpi::from_quarters(q).unwrap();
            for n in [0, 3, 9] {
                let m = menu("User", &names(n), 2000, dpi);
                let l = layout(&m);
                assert_eq!(l.rects.len(), m.entries.len());
                let kinds: Vec<Option<Item>> = (0..m.entries.len()).map(|i| item_at(&m, i)).collect();
                assert!(kinds.contains(&Some(Item::AllPrograms)) && kinds.contains(&Some(Item::Search)) && kinds.contains(&Some(Item::User)));
                assert!(kinds.contains(&Some(Item::Right(Right::Help))) && kinds.contains(&Some(Item::ShutDown)));
                for (i, e) in m.entries.iter().enumerate() {
                    if m.selectable(i, MenuStyle::SevenStart) {
                        let r = l.rects[i];
                        assert!(r.w > 0 && r.bottom() <= l.height && r.right() <= l.width, "{q} {n} {i} {:?}", e.label);
                        assert_eq!(l.hit(&m, MenuStyle::SevenStart, r.x + 3, r.y + 3), Some(i), "{q} {n} {i}");
                    }
                }
            }
        }
        let m = menu("User", &names(2), 485, Dpi::P100);
        assert_eq!(item_at(&m, 0), Some(Item::Program(0)));
        assert_eq!(item_at(&m, 2), None);
        assert_eq!(item_at(&m, 6), Some(Item::Right(Right::Documents)));
        assert_eq!(item_at(&m, 9), None, "the separator after Music");
        assert_eq!(item_at(&m, 10), Some(Item::Right(Right::Computer)));
    }

    /// All Programs opened in place (brief 120): its rows stand where the programs stood, a folder's
    /// rows follow it when open, Back stands in All Programs' row; Back puts the programs back. Every
    /// row shown is found by the pointer; rows scrolled away are not.
    #[test]
    fn all_programs_opens_in_place_and_back_returns() {
        use crate::paint::MenuStyle;
        use crate::programs::{Folder, Item as P};
        let item = |n: &str| P { name: n.into(), target: format!("{n}.lnk") };
        let inner = Folder { name: "Accessories".into(), folders: Vec::new(), items: (0..30).map(|i| item(&format!("Tool {i}"))).collect() };
        let tree = Folder { name: String::new(), folders: vec![inner], items: vec![item("Alpha"), item("Beta")] };
        let mut m = menu("User", &names(3), 2000, Dpi::P100);
        let n = m.entries.len();
        m.hover = Some(4);
        let rows = list_rows(&tree, &[], &mut |_| None, &None);
        assert_eq!(rows.iter().map(|r| (r.name.as_str(), r.folder)).collect::<Vec<_>>(), [("Alpha", false), ("Beta", false), ("Accessories", true)]);
        open_list(&mut m, sm::List { rows, ..Default::default() });
        assert_eq!(item_at(&m, 0), Some(Item::Row(0)));
        assert_eq!(item_at(&m, 4), Some(Item::Back));
        assert_eq!(m.hover, Some(4), "Back under the pointer where All Programs was");
        assert_eq!(m.entries.len(), n);
        // Accessories opened: its 30 rows follow it; the list scrolls.
        let open = vec![vec![0]];
        let rows = list_rows(&tree, &open, &mut |_| None, &None);
        assert_eq!(rows.len(), 33);
        assert_eq!((rows[3].depth, rows[3].path.clone(), rows[3].item), (1, vec![0], Some(0)));
        let list = sm::List { rows, top: 0, open };
        let page = list_scroll(&m).unwrap().1;
        let top = sm::top_after_opening(&list, 2, page);
        assert_eq!(top, 2, "the folder at the top, as many of its rows as fit below it");
        set_list(&mut m, sm::List { top, ..list });
        assert_eq!(m.entries.len(), n + 30);
        assert_eq!(item_at(&m, 34), Some(Item::Back));
        let l = layout(&m);
        assert!(l.rects[0].w == 0 && l.rects[2].w > 0, "row 0 scrolled away, the folder at the top");
        assert!(list_scroll(&m).unwrap().2.is_some(), "a scroll bar");
        let r = l.rects[5];
        assert_eq!(l.hit(&m, MenuStyle::SevenStart, r.x + 3, r.y + 3), Some(5));
        close_list(&mut m);
        assert_eq!(m.entries.len(), n);
        assert_eq!(item_at(&m, 0), Some(Item::Program(0)));
        assert_eq!(item_at(&m, 4), Some(Item::AllPrograms));
        assert_eq!(m.entries[4].kind, EntryKind::Submenu);
    }

    /// A short screen: the menu shortens to its room, programs first, then the tile, then the right
    /// column's lines from its bottom; All Programs, the search box and Shut down stay.
    #[test]
    fn the_menu_shortens_to_a_short_screen() {
        // The owner's PC: 476 rows at 100% (room for Windows' ten programs; brief 116).
        let (s, p) = fit(Dpi::P100, 10, 900);
        assert_eq!((s.height, p, s.right, s.tile), (476, 10, 10, true));
        for dpi in [Dpi::P100, Dpi::P150, Dpi::P200, Dpi::from_quarters(12).unwrap()] {
            let mut last = (usize::MAX, usize::MAX);
            for room in [1400, 900, 700, 476, 420, 354, 300, 250] {
                let (s, p) = fit(dpi, 9, room);
                assert!(p <= last.0 && s.right <= last.1, "{dpi:?} {room}");
                last = (p, s.right);
                let m = menu("User", &names(9), room, dpi);
                let l = layout(&m);
                assert!(l.height <= room.max(l.height.min(room + 400)), "{dpi:?} {room}");
                let kinds: Vec<Option<Item>> = (0..m.entries.len()).map(|i| item_at(&m, i)).collect();
                assert!(kinds.contains(&Some(Item::AllPrograms)) && kinds.contains(&Some(Item::ShutDown)), "{room}");
            }
        }
    }
}
