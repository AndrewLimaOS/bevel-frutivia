//! The browser's menus as each Internet Explorer had them: IE 4.01's File, Edit, View, Go,
//! Favorites, Help (Windows 98) and IE 5.01's File, Edit, View, Favorites, Tools, Help (Windows
//! 2000), their entries read off the Reference PCs' captures (`<era>-truecolor-ie-menu-*`).
//!
//! What works is enabled: File > Close, View > Status Bar, Stop and Refresh, 98's Go > Back,
//! Forward and Home Page, and Favorites > Add to Favorites with the favorites themselves below
//! it (`favorites`: the person's own, in their order; a folder's pages follow its name, flat,
//! because the menu bar's tracking opens no submenu yet: the folders as submenus wait for
//! that; Organize Favorites' window is `organize`, History's is `history_window`). Everything else shows grayed, the submenus too (2000's
//! View > Go To with them; Back, Forward and Home are on the toolbar and the keys). Left out
//! altogether: 98's File menu's list of open windows.
//! PROVISIONAL: a few access keys the captures did not show clearly (2000's menus were opened from
//! the keyboard and show theirs; 98's Edit > Page shows none).

use super::favorites::Favorites;
use super::version::IeVersion;
use crate::paint::{Mark, Menu, MenuEntry};
use crate::theme::Era;

/// What a menu entry does (the program carries it out).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Close,
    StatusBar,
    Stop,
    Refresh,
    Back,
    Forward,
    Home,
    /// Bevel95's own View > Classic Scroll Bars (`web::scroll`): on unless switched off.
    ClassicScrollBars,
    /// Favorites > Add to Favorites: the page shown joins the favorites (`favorites`).
    AddFavorite,
    /// A favorite in the Favorites menu, by its place in `Favorites::flat`.
    Favorite(usize),
    /// Favorites > Organize Favorites: its window (`organize`).
    OrganizeFavorites,
    /// View > History (Ctrl+H): its window (`history_window`).
    History,
    /// File > New Tab (Ctrl+T, IE 7/8).
    NewTab,
    /// File > Close Tab (Ctrl+W, IE 7/8).
    CloseTab,
}

/// One entry: a line, a submenu (grayed in this pass), or an entry and what it does (`None`:
/// grayed).
#[derive(Clone, Copy, Debug)]
enum Row {
    Line,
    Sub(&'static str),
    Item(&'static str, Option<Command>),
}

use Command::*;
use Row::{Item, Line, Sub};

const TITLES_98: &[&str] = &["&File", "&Edit", "&View", "&Go", "F&avorites", "&Help"];
const TITLES_2000: &[&str] = &["&File", "&Edit", "&View", "F&avorites", "&Tools", "&Help"];

/// The menu bar's titles.
pub fn titles(era: Era) -> &'static [&'static str] {
    if era == Era::Win2000 { TITLES_2000 } else { TITLES_98 }
}

const FILE_98: &[Row] = &[
    Sub("&New"),
    Item("&Open...\tCtrl+O", None),
    Item("&Save\tCtrl+S", None),
    Item("Save &As...", None),
    Line,
    Item("Page Set&up...", None),
    Item("&Print...\tCtrl+P", None),
    Line,
    Sub("S&end"),
    Item("P&roperties", None),
    Line,
    Item("&Work Offline", None),
    Item("&Close", Some(Close)),
];

const EDIT_98: &[Row] = &[
    Item("Cu&t\tCtrl+X", None),
    Item("&Copy\tCtrl+C", None),
    Item("&Paste\tCtrl+V", None),
    Line,
    Item("Select &All\tCtrl+A", None),
    Line,
    Item("Page", None),
    Line,
    Item("&Find (on this page)...\tCtrl+F", None),
];

const VIEW_98: &[Row] = &[
    Sub("&Toolbars"),
    Item("&Status Bar", Some(StatusBar)),
    Sub("&Explorer Bar"),
    Item("&History\tCtrl+H", Some(History)),
    Line,
    Sub("Fo&nts"),
    Line,
    Item("Sto&p\tEsc", Some(Stop)),
    Item("&Refresh\tF5", Some(Refresh)),
    Line,
    Item("Sour&ce", None),
    Item("&Full Screen\tF11", None),
    Line,
    Item("Internet &Options...", None),
    Line,
    Item("Classic Scroll &Bars", Some(ClassicScrollBars)),
];

const GO_98: &[Row] = &[
    Item("&Back\tAlt+Left Arrow", Some(Back)),
    Item("&Forward\tAlt+Right Arrow", Some(Forward)),
    Item("&Up One Level", None),
    Line,
    Item("&Home Page", Some(Home)),
    Item("Channel &Guide", None),
    Item("&Search the Web", None),
    Line,
    Item("&Mail", None),
    Item("&News", None),
    Item("My &Computer", None),
    Item("&Address Book", None),
    Item("&Internet Call", None),
];

const FAVORITES_98: &[Row] = &[
    Item("&Add to Favorites...", Some(AddFavorite)),
    Item("&Organize Favorites...", Some(OrganizeFavorites)),
    Line,
    Item("&Manage Subscriptions...", None),
    Item("&Update All Subscriptions", None),
];

const HELP_98: &[Row] = &[
    Item("&Contents and Index", None),
    Item("&Product Updates", None),
    Item("Web &Tutorial", None),
    Item("&Online Support", None),
    Sub("Microsoft on the &Web"),
    Line,
    Item("&About Internet Explorer", None),
];

const FILE_2000: &[Row] = &[
    Sub("&New"),
    Item("&Open...\tCtrl+O", None),
    Item("&Edit", None),
    Item("&Save\tCtrl+S", None),
    Item("Save &As...", None),
    Line,
    Item("Page Set&up...", None),
    Item("&Print...\tCtrl+P", None),
    Line,
    Sub("Sen&d"),
    Item("&Import and Export...", None),
    Line,
    Item("P&roperties", None),
    Item("&Work Offline", None),
    Item("&Close", Some(Close)),
];

const EDIT_2000: &[Row] = &[
    Item("Cu&t\tCtrl+X", None),
    Item("&Copy\tCtrl+C", None),
    Item("&Paste\tCtrl+V", None),
    Line,
    Item("Select &All\tCtrl+A", None),
    Line,
    Item("&Find (on This Page)...\tCtrl+F", None),
];

const VIEW_2000: &[Row] = &[
    Sub("&Toolbars"),
    Item("&Status Bar", Some(StatusBar)),
    Sub("&Explorer Bar"),
    Item("&History\tCtrl+H", Some(History)),
    Line,
    Sub("&Go To"),
    Item("Sto&p\tEsc", Some(Stop)),
    Item("&Refresh\tF5", Some(Refresh)),
    Line,
    Sub("Te&xt Size"),
    Sub("Enco&ding"),
    Line,
    Item("Sour&ce", None),
    Item("&Full Screen\tF11", None),
    Line,
    Item("Classic Scroll &Bars", Some(ClassicScrollBars)),
];

const FAVORITES_2000: &[Row] = &[Item("&Add to Favorites...", Some(AddFavorite)), Item("&Organize Favorites...", Some(OrganizeFavorites))];

const TOOLS_2000: &[Row] = &[
    Sub("&Mail and News"),
    Item("&Synchronize...", None),
    Item("Windows &Update", None),
    Line,
    Item("Show &Related Links", None),
    Line,
    Item("Internet &Options...", None),
];

const HELP_2000: &[Row] = &[
    Item("&Contents and Index", None),
    Item("Tip of the &Day", None),
    Item("For &Netscape Users", None),
    Item("&Tour", None),
    Item("Online &Support", None),
    Item("Send &Feedback", None),
    Line,
    Item("&About Internet Explorer", None),
];

fn rows(era: Era, title: usize) -> &'static [Row] {
    let all: [&[Row]; 6] = if era == Era::Win2000 {
        [FILE_2000, EDIT_2000, VIEW_2000, FAVORITES_2000, TOOLS_2000, HELP_2000]
    } else {
        [FILE_98, EDIT_98, VIEW_98, GO_98, FAVORITES_98, HELP_98]
    };
    all.get(title).copied().unwrap_or(&[])
}

/// Which menu is Favorites (98's Go comes before it; 2000 has no Go).
fn favorites_title(era: Era) -> usize {
    if era == Era::Win2000 { 3 } else { 4 }
}

/// The most favorites the menu lists (the rest wait for Organize Favorites' window; a menu of
/// a thousand lines helps no one).
pub const MENU_FAVORITES_MOST: usize = 64;

/// What entry `row` of menu `title` does (`None`: a line, a submenu, a grayed entry). The
/// Favorites menu's own entries come after its fixed ones and a line (`menu`).
pub fn command_at(era: Era, title: usize, row: usize, favorites: &Favorites) -> Option<Command> {
    let fixed = rows(era, title);
    if title == favorites_title(era) && row > fixed.len() {
        let place = row - fixed.len() - 1;
        return (place < favorites.count().min(MENU_FAVORITES_MOST)).then_some(Favorite(place));
    }
    match fixed.get(row)? {
        Item(_, command) => *command,
        _ => None,
    }
}

/// A favorite's title as a menu label: its `&`s are its own, not access keys (`paint` reads
/// `&&` as a plain `&`).
fn label(text: &str) -> String {
    text.replace('&', "&&")
}

/// What the menus need to know of the window to show their entries right.
#[derive(Clone, Copy, Debug, Default)]
pub struct MenuState {
    pub status_bar: bool,
    pub classic_scroll_bars: bool,
    pub can_back: bool,
    pub can_forward: bool,
    /// The page shown is one a favorite may hold (a web address or a file, not the start page).
    pub can_add_favorite: bool,
}

fn usable(command: Command, s: MenuState) -> bool {
    match command {
        Back => s.can_back,
        Forward => s.can_forward,
        AddFavorite => s.can_add_favorite,
        _ => true,
    }
}

/// Menu `title` as it shows now, the Favorites menu with the favorites themselves below its
/// fixed entries (`command_at` reads the same places).
pub fn menu(era: Era, title: usize, s: MenuState, favorites: &Favorites) -> Menu {
    let mut entries: Vec<MenuEntry> = rows(era, title)
        .iter()
        .map(|row| match *row {
            Line => MenuEntry::separator(),
            Sub(label) => MenuEntry { disabled: true, ..MenuEntry::submenu(label, None) },
            Item(label, command) => {
                let on = match command {
                    Some(StatusBar) => s.status_bar,
                    Some(ClassicScrollBars) => s.classic_scroll_bars,
                    _ => false,
                };
                let mark = on.then_some(Mark::Check);
                MenuEntry { mark, disabled: !command.is_some_and(|c| usable(c, s)), ..MenuEntry::item(label, None) }
            }
        })
        .collect();
    if title == favorites_title(era) && !favorites.is_empty() {
        entries.push(MenuEntry::separator());
        // Flat for now (the module's words): a folder's pages carry its name before theirs.
        for flat in favorites.flat().iter().take(MENU_FAVORITES_MOST) {
            let text = match flat.folder {
                Some(folder) => format!("{}\\{}", label(folder), label(&flat.favorite.title)),
                None => label(&flat.favorite.title),
            };
            entries.push(MenuEntry::item(&text, None));
        }
    }
    Menu::new(entries)
}


// ---- IE 6, 7 and 8 (lot 4) -------------------------------------------------
// Their menu bars as each version shipped them (the entries Bevel95 does not carry out yet
// stay grayed, as the classic menus' do). PROVISIONAL wording where no capture was measured:
// the standard entries of each version, to be checked on a real Windows.

const TITLES_6: &[&str] = &["&File", "&Edit", "&View", "F&avorites", "&Tools", "&Help"];

const FILE_6: &[Row] = &[
    Sub("&New"),
    Item("&Open...\tCtrl+O", None),
    Item("&Edit", None),
    Item("&Save\tCtrl+S", None),
    Item("Save &As...", None),
    Line,
    Item("Page Set&up...", None),
    Item("&Print...\tCtrl+P", None),
    Item("Print Pre&view...", None),
    Line,
    Sub("Sen&d"),
    Item("&Import and Export...", None),
    Line,
    Item("P&roperties", None),
    Item("&Work Offline", None),
    Item("&Close", Some(Close)),
];

const VIEW_6: &[Row] = &[
    Sub("&Toolbars"),
    Item("&Status Bar", Some(StatusBar)),
    Sub("&Explorer Bar"),
    Item("&History\tCtrl+H", Some(History)),
    Line,
    Sub("&Go To"),
    Item("Sto&p\tEsc", Some(Stop)),
    Item("&Refresh\tF5", Some(Refresh)),
    Line,
    Sub("Te&xt Size"),
    Sub("Enco&ding"),
    Line,
    Item("Sour&ce", None),
    Item("Privacy &Report...", None),
    Item("&Full Screen\tF11", None),
    Line,
    Item("Classic Scroll &Bars", Some(ClassicScrollBars)),
];

const TOOLS_6: &[Row] = &[
    Sub("&Mail and News"),
    Item("&Synchronize...", None),
    Item("Windows &Update", None),
    Item("Windows &Messenger", None),
    Line,
    Item("Internet &Options...", None),
];

const HELP_6: &[Row] = &[
    Item("&Contents and Index", None),
    Item("Tip of the &Day", None),
    Item("For &Netscape Users", None),
    Item("&Tour", None),
    Item("Online &Support", None),
    Item("Send &Feedback", None),
    Line,
    Item("&About Internet Explorer", None),
];

const FILE_7: &[Row] = &[
    Item("New &Tab\tCtrl+T", Some(NewTab)),
    Sub("&New Window"),
    Item("&Open...\tCtrl+O", None),
    Item("&Edit", None),
    Item("&Save\tCtrl+S", None),
    Item("Save &As...", None),
    Line,
    Item("Page Set&up...", None),
    Item("&Print...\tCtrl+P", None),
    Item("Print Pre&view...", None),
    Line,
    Sub("Sen&d"),
    Item("&Import and Export...", None),
    Line,
    Item("P&roperties", None),
    Item("&Work Offline", None),
    Item("Close &Tab\tCtrl+W", Some(CloseTab)),
    Item("&Close", Some(Close)),
];

const VIEW_7: &[Row] = &[
    Sub("&Toolbars"),
    Item("&Status Bar", Some(StatusBar)),
    Sub("&Explorer Bar"),
    Item("&History\tCtrl+H", Some(History)),
    Line,
    Sub("&Go To"),
    Item("Sto&p\tEsc", Some(Stop)),
    Item("&Refresh\tF5", Some(Refresh)),
    Line,
    Sub("Te&xt Size"),
    Sub("Enco&ding"),
    Line,
    Item("Sour&ce", None),
    Item("Privacy &Report...", None),
    Item("&Full Screen\tF11", None),
    Line,
    Item("Classic Scroll &Bars", Some(ClassicScrollBars)),
];

const FAVORITES_7: &[Row] = &[
    Item("&Add to Favorites...\tCtrl+D", Some(AddFavorite)),
    Item("&Organize Favorites...", Some(OrganizeFavorites)),
];

const TOOLS_7: &[Row] = &[
    Item("&Delete Browsing History...", None),
    Sub("&Pop-up Blocker"),
    Sub("P&hishing Filter"),
    Item("&Manage Add-ons", None),
    Line,
    Sub("&Mail and News"),
    Item("&Synchronize...", None),
    Item("Windows &Update", None),
    Line,
    Item("Internet &Options...", None),
];

const TOOLS_8: &[Row] = &[
    Item("&Delete Browsing History...", None),
    Item("&InPrivate Browsing\tCtrl+Shift+P", None),
    Item("&Reopen Last Browsing Session", None),
    Line,
    Sub("&Pop-up Blocker"),
    Sub("SmartScreen &Filter"),
    Item("&Manage Add-ons", None),
    Item("&Developer Tools\tF12", None),
    Line,
    Sub("&Mail and News"),
    Item("&Synchronize...", None),
    Item("Windows &Update", None),
    Line,
    Item("Internet &Options...", None),
];

const HELP_7: &[Row] = &[
    Item("&Contents and Index", None),
    Item("Internet Explorer &Tour", None),
    Item("Online &Support", None),
    Item("Send &Feedback", None),
    Line,
    Item("&About Internet Explorer", None),
];

fn rows_version(version: IeVersion, title: usize) -> &'static [Row] {
    let all: [&[Row]; 6] = match version {
        IeVersion::Ie4 => [FILE_98, EDIT_98, VIEW_98, GO_98, FAVORITES_98, HELP_98],
        IeVersion::Ie5 => [FILE_2000, EDIT_2000, VIEW_2000, FAVORITES_2000, TOOLS_2000, HELP_2000],
        IeVersion::Ie6 => [FILE_6, EDIT_2000, VIEW_6, FAVORITES_2000, TOOLS_6, HELP_6],
        IeVersion::Ie7 => [FILE_7, EDIT_2000, VIEW_7, FAVORITES_7, TOOLS_7, HELP_7],
        IeVersion::Ie8 => [FILE_7, EDIT_2000, VIEW_7, FAVORITES_7, TOOLS_8, HELP_7],
    };
    all.get(title).copied().unwrap_or(&[])
}

fn favorites_title_version(version: IeVersion) -> usize {
    match version {
        IeVersion::Ie4 => 4,
        _ => 3,
    }
}

/// The menu bar's titles in `version`.
pub fn titles_version(version: IeVersion) -> &'static [&'static str] {
    match version {
        IeVersion::Ie4 => TITLES_98,
        _ => TITLES_6,
    }
}

/// What entry `row` of menu `title` does in `version`.
pub fn command_at_version(version: IeVersion, title: usize, row: usize, favorites: &Favorites) -> Option<Command> {
    let fixed = rows_version(version, title);
    if title == favorites_title_version(version) && row > fixed.len() {
        let place = row - fixed.len() - 1;
        return (place < favorites.count().min(MENU_FAVORITES_MOST)).then_some(Favorite(place));
    }
    match fixed.get(row)? {
        Item(_, command) => *command,
        _ => None,
    }
}

/// Menu `title` in `version`, as `menu` for the classic versions.
pub fn menu_version(version: IeVersion, title: usize, s: MenuState, favorites: &Favorites) -> Menu {
    let mut entries: Vec<MenuEntry> = rows_version(version, title)
        .iter()
        .map(|row| match *row {
            Line => MenuEntry::separator(),
            Sub(label) => MenuEntry { disabled: true, ..MenuEntry::submenu(label, None) },
            Item(label, command) => {
                let on = match command {
                    Some(StatusBar) => s.status_bar,
                    Some(ClassicScrollBars) => s.classic_scroll_bars,
                    _ => false,
                };
                MenuEntry { mark: on.then_some(Mark::Check), disabled: !command.is_some_and(|c| usable(c, s)), ..MenuEntry::item(label, None) }
            }
        })
        .collect();
    if title == favorites_title_version(version) && !favorites.is_empty() {
        entries.push(MenuEntry::separator());
        for flat in favorites.flat().iter().take(MENU_FAVORITES_MOST) {
            let text = match flat.folder {
                Some(folder) => format!("{}\\{}", label(folder), label(&flat.favorite.title)),
                None => label(&flat.favorite.title),
            };
            entries.push(MenuEntry::item(&text, None));
        }
    }
    Menu::new(entries)
}

/// The Back/Forward list: the pages' titles, nearest first (choosing entry `i` jumps to the
/// stack place the caller paired with it).
pub fn stack_menu(labels: &[&str]) -> Menu {
    if labels.is_empty() {
        return Menu::new(vec![MenuEntry { disabled: true, ..MenuEntry::item("(Empty)", None) }]);
    }
    Menu::new(labels.iter().map(|text| MenuEntry::item(&label(text), None)).collect())
}

/// The address box's list: the typed addresses, newest first.
pub fn address_menu(addresses: &[String]) -> Menu {
    if addresses.is_empty() {
        return Menu::new(vec![MenuEntry { disabled: true, ..MenuEntry::item("(Empty)", None) }]);
    }
    Menu::new(addresses.iter().map(|text| MenuEntry::item(&label(text), None)).collect())
}

/// The Links band's list: the `Links` folder's pages, in their order, or "(Empty)" grayed
/// while there are none, as Windows showed an empty list. Choosing entry `i` goes to
/// `favorites.links()[i]`.
pub fn links_menu(favorites: &Favorites) -> Menu {
    let links = favorites.links();
    if links.is_empty() {
        return Menu::new(vec![MenuEntry { disabled: true, ..MenuEntry::item("(Empty)", None) }]);
    }
    Menu::new(links.iter().map(|favorite| MenuEntry::item(&label(&favorite.title), None)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_works_is_enabled() {
        let s = MenuState { status_bar: true, classic_scroll_bars: true, can_back: false, can_forward: true, can_add_favorite: true };
        let none = Favorites::default();
        let go = menu(Era::Win98, 3, s, &none);
        assert!(go.entries[0].disabled, "Back with nowhere to go");
        assert!(!go.entries[1].disabled, "Forward");
        assert!(!go.entries[4].disabled, "Home Page");
        assert!(go.entries[2].disabled, "Up One Level");
        assert_eq!(command_at(Era::Win98, 3, 4, &none), Some(Home));
        let view = menu(Era::Win2000, 2, s, &none);
        assert_eq!(view.entries[1].mark, Some(Mark::Check), "Status Bar ticked");
        assert!(view.entries[0].disabled, "Toolbars' submenu grayed in this pass");
        assert_eq!(command_at(Era::Win2000, 2, 3, &none), Some(History));
        assert_eq!(command_at(Era::Win2000, 2, 6, &none), Some(Stop));
        assert_eq!(command_at(Era::Win2000, 0, 14, &none), Some(Close));
        assert_eq!(command_at(Era::Win98, 0, 12, &none), Some(Close));
        assert_eq!(titles(Era::Win2000)[4], "&Tools");
        assert_eq!(command_at(Era::Win98, 9, 0, &none), None, "no such menu");
        // Bevel95's own entry at the end of View, ticked while on.
        let view = menu(Era::Win98, 2, s, &none);
        assert_eq!(view.entries.last().map(|e| (e.label.as_str(), e.mark)), Some(("Classic Scroll &Bars", Some(Mark::Check))));
        assert_eq!(command_at(Era::Win2000, 2, 15, &none), Some(ClassicScrollBars));
    }
    #[test]
    fn the_favorites_menu_lists_the_favorites_and_the_links_band_its_pages() {
        let mut favorites = Favorites::defaults();
        favorites.add("Fish & Chips", "https://example.com/");
        let s = MenuState { can_add_favorite: true, ..MenuState::default() };
        for (era, title, fixed) in [(Era::Win98, 4, 5), (Era::Win2000, 3, 2)] {
            let menu = menu(era, title, s, &favorites);
            assert!(!menu.entries[0].disabled, "Add to Favorites on a page that may be one");
            assert!(!menu.entries[1].disabled, "Organize Favorites has its window now");
            assert_eq!(command_at(era, title, 1, &favorites), Some(OrganizeFavorites));
            assert_eq!(command_at(era, title, 0, &favorites), Some(AddFavorite));
            // A line, then the favorites in their order, a folder's carrying its name.
            assert_eq!(menu.entries.len(), fixed + 1 + favorites.count());
            let labels: Vec<&str> = menu.entries[fixed + 1..].iter().map(|e| e.label.as_str()).collect();
            assert_eq!(labels[0], "Microsoft");
            assert_eq!(labels[4], "Fish && Chips", "its & is its own, not an access key");
            assert_eq!(labels[5], "Links\\Microsoft");
            assert_eq!(command_at(era, title, fixed, &favorites), None, "the line");
            assert_eq!(command_at(era, title, fixed + 1, &favorites), Some(Favorite(0)));
            assert_eq!(
                command_at(era, title, menu.entries.len() - 1, &favorites),
                Some(Favorite(favorites.count() - 1))
            );
            assert_eq!(command_at(era, title, menu.entries.len(), &favorites), None, "past the end");
            assert!(menu.entries[fixed + 1..].iter().all(|e| !e.disabled));
        }
        // The start page (or no page) cannot be added: grayed.
        let s = MenuState { can_add_favorite: false, ..MenuState::default() };
        assert!(menu(Era::Win2000, 3, s, &favorites).entries[0].disabled);
        // No favorites: no line and nothing below the fixed entries.
        assert_eq!(menu(Era::Win2000, 3, s, &Favorites::default()).entries.len(), 2);
        // The Links band's list, and its empty self.
        let links = links_menu(&favorites);
        assert_eq!(links.entries.len(), favorites.links().len());
        assert_eq!(links.entries[0].label, "Microsoft");
        assert!(links.entries.iter().all(|e| !e.disabled));
        let empty = links_menu(&Favorites::default());
        assert_eq!(empty.entries.len(), 1);
        assert_eq!(empty.entries[0].label, "(Empty)");
        assert!(empty.entries[0].disabled);
    }
}
