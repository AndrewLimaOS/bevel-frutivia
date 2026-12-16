//! Bevel95's desktop: the desktop in the color each Windows first showed (the theme's
//! `Colors::desktop`), which the platform layer shows over Windows' own desktop, with its icons
//! (`desktop_icons`). This module holds its right-click menu.
//!
//! Each look's own desktop menu (the Reference PCs, `private/reference/refs/vm/<era>-truecolor-desk-menu-*`),
//! limited to what works: Arrange Icons (by Name, Type, Size, Date, and Auto Arrange, ticked
//! while it is on), Line up Icons, Refresh (98, 2000), New (Folder, Shortcut, Text Document) and
//! Properties, and Paste and Paste Shortcut (grayed while the clipboard holds no files, as in
//! Windows). Windows' entries that do nothing here are left out, not grayed: Active Desktop. Undo (after Paste Shortcut) shows only while there is something to take back.
//! After a separator, Bevel95's one entry, "Bevel95", whose submenu holds its own (`own_menu`).
//!
//! And the menu on an icon (`item_menu`), each look's own (the Reference PCs,
//! `private/reference/refs/vm/<era>-truecolor-item-menu-*`), limited to what works here: Open (bold, the
//! default), Explore for folders and the look's own icons, Empty Recycle Bin, Cut, Copy, Create
//! Shortcut, Delete, Rename, Properties. Left out, not grayed: Print, Open With, Quick View, Find
//! (Search), Manage, Map Network Drive, Sharing, Send To, Remove from Desktop, entries other
//! programs add. The look's own icons are never cut, copied, deleted or renamed.

use crate::desktop_art::Art;
use crate::desktop_icons::{Arrange, Item, Picture, System};
use crate::paint::{Mark, Menu, MenuEntry};
use crate::theme::{BarStyle, Era};

/// The Vista/7 desktop's painting, wallpaper and own pictures (its model is
/// `desktop_icons::Desktop::new_later`).
pub mod vista7;

/// What an entry of the desktop's menus does. The platform layer carries it out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DesktopCommand {
    /// Order the owner's icons again.
    Arrange(Arrange),
    /// Auto Arrange on or off.
    AutoArrange,
    /// Every icon onto the nearest cell of the grid.
    LineUp,
    /// Read the desktop's items again (98, 2000).
    Refresh,
    /// Make a new item in the owner's Desktop folder, with Windows' own default name.
    NewFolder,
    /// Windows' Create Shortcut wizard, making the shortcut in the Desktop folder.
    NewShortcut,
    NewTextDocument,
    /// Windows' own Display settings (`ms-settings:display`), where Windows 95 to XP had their
    /// Display Properties. Bevel95 Settings' Desktop page is the Bevel95 entry's `Settings`.
    Properties,
    /// Take Bevel95's desktop away, so that Windows' own shows again. It stays away until
    /// Bevel95 Settings brings it back.
    SwitchToWindowsDesktop,
    /// Open Bevel95 Settings on its Desktop page.
    Settings,
    /// The clipboard's files into the owner's Desktop folder (copied, or moved after Cut).
    Paste,
    /// A shortcut on the desktop to each file on the clipboard.
    PasteShortcut,
    // The menu on an icon: each acts on every selected icon.
    /// The default command, as a double-click.
    Open,
    /// A folder (or the look's own icon) in Explorer's two-pane window.
    Explore,
    /// Onto the clipboard, to be moved by the next Paste.
    Cut,
    Copy,
    /// "Shortcut to <name>" on the desktop.
    CreateShortcut,
    /// To the Recycle Bin, after the look's own question.
    Delete,
    /// The label becomes a box to type the new name in.
    Rename,
    /// Windows' own Properties window of the item.
    ItemProperties,
    /// Every item in the Recycle Bin deleted for good, after the look's own question.
    EmptyRecycleBin,
    /// The last move, copy, rename or delete taken back (shown only while there is one).
    Undo,
    /// Open Quick Search (the Bevel95 submenu).
    QuickSearch,
    /// Windows' own unlock window for a drive locked by BitLocker (`bitlocker`).
    UnlockDrive,
    /// Bevel95's Patreon page in the person's own browser (the Bevel95 submenu; brief 125).
    Support,
    /// The latest release's page in the person's own browser ("Updated version available!", the
    /// Bevel95 submenu's first entry while a newer version is known; brief 125).
    UpdatePage,
    /// Today's Windows' "Run as administrator" on a program file or a shortcut to one (GitHub issue
    /// 51, `crate::elevate`): Windows' "runas" verb, its own elevation prompt.
    RunAsAdmin,
    /// Today's Windows' "Run as different user" (Shift held as the menu opened; a program file only):
    /// Windows' "runasuser" verb, its own box asking for the account.
    RunAsOtherUser,
    /// The Vista/7 desktop's Personalize: Bevel95's own Control Panel (the platform opens
    /// it; the host's only when ours is not there).
    Personalize,
    /// The Windows 7 desktop's Screen resolution: Windows' own display settings page.
    ScreenResolution,
    /// The Vista/7 View menu's icon sizes (Large 96, Medium 48, Small/Classic 32).
    IconLarge,
    IconMedium,
    IconSmall,
    /// The Vista/7 View menu's Align icons to grid, on or off.
    AlignToGrid,
    /// The Vista/7 View menu's Show desktop icons, on or off.
    ShowDesktopIcons,
}

impl DesktopCommand {
    const ALL: [DesktopCommand; 38] = [
        DesktopCommand::Arrange(Arrange::Name),
        DesktopCommand::Arrange(Arrange::Type),
        DesktopCommand::Arrange(Arrange::Size),
        DesktopCommand::Arrange(Arrange::Date),
        DesktopCommand::AutoArrange,
        DesktopCommand::LineUp,
        DesktopCommand::Refresh,
        DesktopCommand::NewFolder,
        DesktopCommand::NewShortcut,
        DesktopCommand::NewTextDocument,
        DesktopCommand::Properties,
        DesktopCommand::SwitchToWindowsDesktop,
        DesktopCommand::Settings,
        DesktopCommand::Paste,
        DesktopCommand::PasteShortcut,
        DesktopCommand::Open,
        DesktopCommand::Explore,
        DesktopCommand::Cut,
        DesktopCommand::Copy,
        DesktopCommand::CreateShortcut,
        DesktopCommand::Delete,
        DesktopCommand::Rename,
        DesktopCommand::ItemProperties,
        DesktopCommand::EmptyRecycleBin,
        DesktopCommand::Undo,
        DesktopCommand::QuickSearch,
        DesktopCommand::UnlockDrive,
        DesktopCommand::Support,
        DesktopCommand::UpdatePage,
        DesktopCommand::RunAsAdmin,
        DesktopCommand::RunAsOtherUser,
        DesktopCommand::Personalize,
        DesktopCommand::ScreenResolution,
        DesktopCommand::IconLarge,
        DesktopCommand::IconMedium,
        DesktopCommand::IconSmall,
        DesktopCommand::AlignToGrid,
        DesktopCommand::ShowDesktopIcons,
    ];

    /// A number standing for the command in a window message (`from_code` reads it back).
    pub fn code(self) -> usize {
        DesktopCommand::ALL.iter().position(|&c| c == self).unwrap_or(0)
    }

    pub fn from_code(code: usize) -> Option<DesktopCommand> {
        DesktopCommand::ALL.get(code).copied()
    }
}

/// An entry of the desktop's own menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entry {
    /// Opens the Arrange Icons submenu.
    ArrangeIcons,
    /// Opens the New submenu.
    New,
    /// Opens the Bevel95 submenu (`own_menu`).
    Bevel95,
    Command(DesktopCommand),
}

/// `None` is a separator.
fn entries(era: Era) -> Vec<Option<(&'static str, Entry)>> {
    use DesktopCommand::*;
    let arrange = Some(("Arrange &Icons", Entry::ArrangeIcons));
    let refresh = Some(("Re&fresh", Entry::Command(Refresh)));
    let properties = Some(("P&roperties", Entry::Command(Properties)));
    // Windows 95 wrote "Line up Icons" with its key on the e (the Reference PC's menu).
    let line_up = Some((if era == Era::Win95 { "Lin&e up Icons" } else { "Line &Up Icons" }, Entry::Command(LineUp)));
    let paste = Some(("&Paste", Entry::Command(Paste)));
    let paste_shortcut = Some(("Paste &Shortcut", Entry::Command(PasteShortcut)));
    let mut out = match era {
        // Windows 95 had no Refresh; its New has its access key on the w.
        Era::Win95 => vec![arrange, line_up, None, paste, paste_shortcut, None, Some(("Ne&w", Entry::New)), None, properties],
        // Windows 98: Arrange Icons and Line Up Icons, then Refresh after a separator; Windows
        // 2000 the three together.
        Era::Win98 => {
            vec![arrange, line_up, None, refresh, None, paste, paste_shortcut, None, Some(("&New", Entry::New)), None, properties]
        }
        Era::Win2000 => vec![arrange, line_up, refresh, None, paste, paste_shortcut, None, Some(("Ne&w", Entry::New)), None, properties],
    };
    out.extend([None, Some(("Bevel95", Entry::Bevel95))]);
    out
}

/// An entry of the desktop's Bevel95 submenu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OwnEntry {
    Command(DesktopCommand),
    /// Opens the Monitor Lines submenu (`bar_menu::monitor_lines_menu`, the bar's own: brief 102).
    MonitorLines,
}

/// The Bevel95 submenu (`None` a separator), in the bar's Bevel95 submenu's order (PROVISIONAL:
/// the order and the wording).
const OWN: [Option<(&str, OwnEntry)>; 7] = [
    Some(("Bevel95 Settings", OwnEntry::Command(DesktopCommand::Settings))),
    Some(("Monitor Lines", OwnEntry::MonitorLines)),
    Some(("Quick Search", OwnEntry::Command(DesktopCommand::QuickSearch))),
    None,
    Some(("Switch to Windows desktop", OwnEntry::Command(DesktopCommand::SwitchToWindowsDesktop))),
    // Brief 125: last, where the bar's submenu has it beside About.
    None,
    Some((crate::about::SUPPORT_ENTRY, OwnEntry::Command(DesktopCommand::Support))),
];

/// While a newer version is known (brief 125): the submenu's first entries, "Updated version
/// available!" (bold) and a separator, as the bar's menu has them.
const UPDATE: [Option<(&str, OwnEntry)>; 2] = [Some((crate::update::ENTRY, OwnEntry::Command(DesktopCommand::UpdatePage))), None];

/// The submenu's entries (`newer`: a newer version is known).
fn own_list(newer: bool) -> impl Iterator<Item = &'static Option<(&'static str, OwnEntry)>> {
    let update: &'static [Option<(&'static str, OwnEntry)>] = if newer { &UPDATE } else { &[] };
    update.iter().chain(OWN.iter())
}

/// The desktop menu's Bevel95 submenu, nothing highlighted; `desktop_key`: the bar registered
/// `bar_menu::DESKTOP_KEY`, which then shows beside Switch to Windows desktop.
pub fn own_menu(desktop_key: bool) -> Menu {
    own_menu_for(desktop_key, false)
}

/// The same with `newer`: a newer version is known (its entry first, bold).
pub fn own_menu_for(desktop_key: bool, newer: bool) -> Menu {
    own_menu_with(desktop_key, false, newer)
}

/// The same with `find_key`: the Windows key opens Quick Search (`windows_key = find`), which then
/// shows beside its entry (GitHub issue 12), as the bar's Bevel95 submenu shows it.
pub fn own_menu_with(desktop_key: bool, find_key: bool, newer: bool) -> Menu {
    Menu::new(
        own_list(newer)
            .map(|e| match e {
                Some((label, OwnEntry::Command(DesktopCommand::QuickSearch))) if find_key => {
                    MenuEntry::item(&format!("{label}\t{}", crate::bar_menu::FIND_KEY), None)
                }
                Some((label, OwnEntry::Command(DesktopCommand::SwitchToWindowsDesktop))) if desktop_key => {
                    MenuEntry::item(&format!("{label}\t{}", crate::bar_menu::DESKTOP_KEY), None)
                }
                Some((label, OwnEntry::Command(DesktopCommand::UpdatePage))) => MenuEntry { bold: true, ..MenuEntry::item(label, None) },
                Some((label, OwnEntry::MonitorLines)) => MenuEntry::submenu(label, None),
                Some((label, _)) => MenuEntry::item(label, None),
                None => MenuEntry::separator(),
            })
            .collect(),
    )
}

/// What entry `index` of `own_menu` does (a command; the Monitor Lines submenu is `own_entry`'s).
pub fn own_at(index: usize) -> Option<DesktopCommand> {
    own_at_for(index, false)
}

/// What entry `index` of `own_menu_for(_, newer)` does.
pub fn own_at_for(index: usize, newer: bool) -> Option<DesktopCommand> {
    match own_entry_for(index, newer)? {
        OwnEntry::Command(c) => Some(c),
        OwnEntry::MonitorLines => None,
    }
}

/// Entry `index` of `own_menu` (`None` for a separator).
pub fn own_entry(index: usize) -> Option<OwnEntry> {
    own_entry_for(index, false)
}

/// Entry `index` of `own_menu_for(_, newer)`.
pub fn own_entry_for(index: usize, newer: bool) -> Option<OwnEntry> {
    own_list(newer).nth(index).copied().flatten().map(|(_, e)| e)
}

/// The desktop's right-click menu in `era`, nothing highlighted. Paste and Paste Shortcut are
/// grayed unless `can_paste` (the clipboard holds files).
pub fn menu(era: Era, can_paste: bool) -> Menu {
    let entries = entries(era)
        .into_iter()
        .map(|e| match e {
            Some((label, Entry::ArrangeIcons | Entry::New | Entry::Bevel95)) => MenuEntry::submenu(label, None),
            Some((label, Entry::Command(c))) => {
                let mut entry = MenuEntry::item(label, None);
                entry.disabled = matches!(c, DesktopCommand::Paste | DesktopCommand::PasteShortcut) && !can_paste;
                entry
            }
            None => MenuEntry::separator(),
        })
        .collect();
    Menu::new(entries)
}

/// What kind of icon a menu is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemKind {
    System(System),
    Folder,
    /// A file or a shortcut (their menus were the same here: Print, Open With and Quick View,
    /// which shortcuts showed for their targets, are left out).
    File,
    /// A drive in My Computer's window (Find and Format are left out).
    Drive,
    /// A drive locked by BitLocker (`crate::bitlocker`): a drive's entries and Unlock Drive...
    /// `of` never gives it (an item does not say it is locked); the folder windows do, from what
    /// the drive's last reading found.
    LockedDrive,
    /// Control Panel or Printers in My Computer's window.
    Place,
}

impl ItemKind {
    pub fn of(item: &Item) -> ItemKind {
        match item.picture {
            Picture::System(s) => ItemKind::System(s),
            Picture::Art(Art::Drive(_)) => ItemKind::Drive,
            Picture::Art(_) => ItemKind::Place,
            _ if item.folder => ItemKind::Folder,
            _ => ItemKind::File,
        }
    }

    /// The commands its menu holds (in any order; `item_menu` puts them in Windows' order).
    pub fn commands(self) -> &'static [DesktopCommand] {
        use DesktopCommand::*;
        match self {
            ItemKind::System(System::RecycleBin) => &[Open, Explore, EmptyRecycleBin, CreateShortcut, ItemProperties],
            // Bevel95's own browser (brief 125): only what does something (the originals' Open
            // Home Page, Create Shortcut, Delete, Rename and Internet Properties are left out).
            ItemKind::System(System::InternetExplorer) => &[Open],
            ItemKind::System(System::OutlookExpress) => &[Open],
            // Windows Explorer (2026-11-29): a shortcut to explorer.exe had no Explore entry, and its
            // Cut, Copy, Create Shortcut, Delete, Rename and Properties would do nothing here.
            ItemKind::System(System::WindowsExplorer) => &[Open],
            ItemKind::System(_) => &[Open, Explore, CreateShortcut, ItemProperties],
            ItemKind::Folder => &[Open, Explore, Cut, Copy, CreateShortcut, Delete, Rename, ItemProperties],
            ItemKind::File => &[Open, Cut, Copy, CreateShortcut, Delete, Rename, ItemProperties],
            ItemKind::Drive => &[Open, Explore, CreateShortcut, ItemProperties],
            ItemKind::LockedDrive => &[Open, Explore, UnlockDrive, CreateShortcut, ItemProperties],
            ItemKind::Place => &[Open, Explore, CreateShortcut],
        }
    }
}

/// Windows' order of an icon's entries, in groups between separators (the Reference PCs): Open,
/// Explore and Empty Recycle Bin; Cut and Copy; Create Shortcut, Delete and Rename; Properties.
/// Unlock Drive... (none of the three Windows had BitLocker) goes where today's Windows lists its
/// registered drive entries: in the first group, after Open and Explore (PROVISIONAL: not seen on
/// a locked drive, this PC has none).
const ITEM_GROUPS: [&[DesktopCommand]; 4] = [
    &[DesktopCommand::Open, DesktopCommand::Explore, DesktopCommand::UnlockDrive, DesktopCommand::EmptyRecycleBin],
    &[DesktopCommand::Cut, DesktopCommand::Copy],
    &[DesktopCommand::CreateShortcut, DesktopCommand::Delete, DesktopCommand::Rename],
    &[DesktopCommand::ItemProperties],
];

/// An entry's label in `era`, as the Reference PCs showed it (Windows 2000 moved Explore's
/// access key to the x).
fn item_label(era: Era, command: DesktopCommand) -> &'static str {
    use DesktopCommand::*;
    match command {
        Open => "&Open",
        Explore if era == Era::Win2000 => "E&xplore",
        Explore => "&Explore",
        EmptyRecycleBin => "Empty Recycle &Bin",
        UnlockDrive => crate::bitlocker::UNLOCK_LABEL,
        Cut => "Cu&t",
        Copy => "&Copy",
        CreateShortcut => "Create &Shortcut",
        Delete => "&Delete",
        Rename => "Rena&me",
        RunAsAdmin => crate::elevate::RUN_AS_ADMIN,
        RunAsOtherUser => crate::elevate::RUN_AS_OTHER_USER,
        _ => "P&roperties",
    }
}

/// `entries` with today's Windows' Run as administrator (and Run as different user) right below Open
/// as `offer` says (`crate::elevate::offer`), for one file only: a deliberate addition in every look
/// (GitHub issue 51; none of the three Windows had it in this menu).
fn with_offer(mut entries: Vec<Option<DesktopCommand>>, kinds: &[ItemKind], offer: crate::elevate::Offer) -> Vec<Option<DesktopCommand>> {
    if kinds != [ItemKind::File] {
        return entries;
    }
    let Some(open) = entries.iter().position(|e| *e == Some(DesktopCommand::Open)) else { return entries };
    let added = [offer.admin.then_some(DesktopCommand::RunAsAdmin), offer.other_user.then_some(DesktopCommand::RunAsOtherUser)];
    for (k, c) in added.into_iter().flatten().enumerate() {
        entries.insert(open + 1 + k, Some(c));
    }
    entries
}

/// `item_entries` with `offer`'s entries (the folder windows' menu on an item).
pub fn item_entries_offering(kinds: &[ItemKind], offer: crate::elevate::Offer) -> Vec<Option<DesktopCommand>> {
    with_offer(item_entries(kinds), kinds, offer)
}

/// `item_menu` with `offer`'s entries.
pub fn item_menu_offering(era: Era, kinds: &[ItemKind], recycle_full: bool, offer: crate::elevate::Offer) -> Menu {
    menu_of(era, item_entries_offering(kinds, offer), recycle_full)
}

/// What entry `index` of `item_menu_offering` does.
pub fn item_at_offering(kinds: &[ItemKind], offer: crate::elevate::Offer, index: usize) -> Option<DesktopCommand> {
    item_entries_offering(kinds, offer).get(index).copied().flatten()
}

/// `desktop_item_entries` with `offer`'s entries (the classic and XP desktop's menu on an icon).
pub fn desktop_item_entries_offering(kinds: &[ItemKind], offer: crate::elevate::Offer) -> Vec<Option<DesktopCommand>> {
    with_offer(desktop_item_entries(kinds), kinds, offer)
}

/// `desktop_item_menu` with `offer`'s entries.
pub fn desktop_item_menu_offering(era: Era, kinds: &[ItemKind], recycle_full: bool, offer: crate::elevate::Offer) -> Menu {
    menu_of(era, desktop_item_entries_offering(kinds, offer), recycle_full)
}

/// What entry `index` of `desktop_item_menu_offering` does.
pub fn desktop_item_at_offering(kinds: &[ItemKind], offer: crate::elevate::Offer, index: usize) -> Option<DesktopCommand> {
    desktop_item_entries_offering(kinds, offer).get(index).copied().flatten()
}

/// The commands of the menu on the selected icons, `None` for a separator: the entries every
/// selected icon has (Windows showed only what applies to all of them), without Rename when
/// several are selected.
pub fn item_entries(kinds: &[ItemKind]) -> Vec<Option<DesktopCommand>> {
    entries_with(kinds, |k, c| k.commands().contains(&c))
}

/// The menu on the classic or XP desktop's selected icons: `item_entries`, and Delete on
/// Bevel95's own icons, which takes them off the desktop (nothing is deleted; Bevel95 Settings >
/// Desktop > Desktop Icons puts them back): the owner's choice of 2026-12-02 (GitHub issue 18), a
/// departure from the originals, whose My Computer and Recycle Bin had no Delete. Delete shows
/// for own icons alone or files alone, not for a mix of both (the two Deletes do different
/// things). The comparisons with the Reference PCs' menus keep `item_menu`.
pub fn desktop_item_entries(kinds: &[ItemKind]) -> Vec<Option<DesktopCommand>> {
    let own = kinds.iter().filter(|k| matches!(k, ItemKind::System(_))).count();
    let mixed = own > 0 && own < kinds.len();
    entries_with(kinds, |k, c| {
        if c == DesktopCommand::Delete {
            return !mixed && (matches!(k, ItemKind::System(_)) || k.commands().contains(&c));
        }
        k.commands().contains(&c)
    })
}

/// `desktop_item_entries` as a menu in `era` (as `item_menu`).
pub fn desktop_item_menu(era: Era, kinds: &[ItemKind], recycle_full: bool) -> Menu {
    menu_of(era, desktop_item_entries(kinds), recycle_full)
}

/// What entry `index` of `desktop_item_menu` does.
pub fn desktop_item_at(kinds: &[ItemKind], index: usize) -> Option<DesktopCommand> {
    desktop_item_entries(kinds).get(index).copied().flatten()
}

/// The entries every selected icon has by `has` (Windows showed only what applies to all of
/// them), without Rename when several are selected, in Windows' groups.
fn entries_with(kinds: &[ItemKind], holds: impl Fn(ItemKind, DesktopCommand) -> bool) -> Vec<Option<DesktopCommand>> {
    let has = |c: DesktopCommand| {
        // Rename, and Unlock Drive (Windows registers it `MultiSelectModel = Single`), for one icon.
        let one_only = matches!(c, DesktopCommand::Rename | DesktopCommand::UnlockDrive);
        !kinds.is_empty() && kinds.iter().all(|&k| holds(k, c)) && !(one_only && kinds.len() > 1)
    };
    let mut out: Vec<Option<DesktopCommand>> = Vec::new();
    for group in ITEM_GROUPS {
        let present: Vec<DesktopCommand> = group.iter().copied().filter(|&c| has(c)).collect();
        if present.is_empty() {
            continue;
        }
        if !out.is_empty() {
            out.push(None);
        }
        out.extend(present.into_iter().map(Some));
    }
    out
}

/// The menu on the selected icons (`item_entries`) in `era`: Open in bold, Empty Recycle Bin
/// grayed while the Recycle Bin is empty.
pub fn item_menu(era: Era, kinds: &[ItemKind], recycle_full: bool) -> Menu {
    menu_of(era, item_entries(kinds), recycle_full)
}

fn menu_of(era: Era, commands: Vec<Option<DesktopCommand>>, recycle_full: bool) -> Menu {
    let entries = commands
        .into_iter()
        .map(|e| match e {
            Some(c) => {
                let mut entry = MenuEntry::item(item_label(era, c), None);
                entry.bold = c == DesktopCommand::Open;
                entry.disabled = c == DesktopCommand::EmptyRecycleBin && !recycle_full;
                entry
            }
            None => MenuEntry::separator(),
        })
        .collect();
    // Windows 2000 underlined a grayed entry's access key with every other pixel (Empty Recycle Bin).
    Menu { explorer_bold: true, dotted_disabled_keys: era == Era::Win2000, ..Menu::new(entries) }
}

/// What entry `index` of `item_menu` does.
pub fn item_at(kinds: &[ItemKind], index: usize) -> Option<DesktopCommand> {
    item_entries(kinds).get(index).copied().flatten()
}

/// A key the desktop knows besides moving the selection (`desktop_icons::Key`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShortcutKey {
    Delete,
    F2,
    F10,
    /// The menu key (VK_APPS).
    Menu,
    Enter,
    Letter(char),
}

/// What a key does on the desktop, as on Windows' own desktop: Del deletes, F2 renames, Ctrl+X,
/// Ctrl+C and Ctrl+V cut, copy and paste, Alt+Enter shows the Properties, Shift+F10 and the menu
/// key open the menu (`Some(None)`). Shift+Del deleted for good in Windows; here it goes to the
/// Recycle Bin like Del (Bevel95 never deletes the owner's files for good).
pub fn shortcut(key: ShortcutKey, ctrl: bool, shift: bool, alt: bool) -> Option<Option<DesktopCommand>> {
    use DesktopCommand::*;
    match (key, ctrl, shift, alt) {
        (ShortcutKey::Delete, false, _, false) => Some(Some(Delete)),
        (ShortcutKey::F2, false, false, false) => Some(Some(Rename)),
        (ShortcutKey::Letter('X'), true, false, false) => Some(Some(Cut)),
        (ShortcutKey::Letter('C'), true, false, false) => Some(Some(Copy)),
        (ShortcutKey::Letter('V'), true, false, false) => Some(Some(Paste)),
        (ShortcutKey::Letter('Z'), true, false, false) => Some(Some(Undo)),
        (ShortcutKey::Enter, false, false, true) => Some(Some(ItemProperties)),
        (ShortcutKey::F10, false, true, false) | (ShortcutKey::Menu, false, false, false) => Some(None),
        _ => None,
    }
}

/// What entry `index` of `menu(era)` is (`None` for a separator).
pub fn entry_at(era: Era, index: usize) -> Option<Entry> {
    entries(era).get(index).copied().flatten().map(|(_, e)| e)
}

/// Where Undo goes in the desktop's menu: right after Paste Shortcut (the Reference PCs,
/// `<era>-truecolor-drag-desktop-menu-undo`: "Undo Delete" above New's line).
fn undo_index(era: Era) -> usize {
    entries(era).iter().position(|e| matches!(e, Some((_, Entry::Command(DesktopCommand::PasteShortcut))))).map_or(0, |i| i + 1)
}

/// The desktop's menu with Undo for `undo` (what it would take back) when there is one.
pub fn menu_with_undo(era: Era, can_paste: bool, undo: Option<&crate::drag::Step>) -> Menu {
    let mut m = menu(era, can_paste);
    if let Some(step) = undo {
        m.entries.insert(undo_index(era), MenuEntry::item(&step.label(era), None));
    }
    m
}

/// What entry `index` of `menu_with_undo` is (`undo`: it held Undo).
pub fn entry_at_with_undo(era: Era, undo: bool, index: usize) -> Option<Entry> {
    let at = undo_index(era);
    match index {
        i if undo && i == at => Some(Entry::Command(DesktopCommand::Undo)),
        i if undo && i > at => entry_at(era, i - 1),
        i => entry_at(era, i),
    }
}

/// The Arrange Icons submenu (Windows 98's access keys; Windows 95's and 2000's are the same
/// letters as far as the captures show), then a separator and Auto Arrange.
const ARRANGE: [(&str, Arrange); 4] =
    [("by &Name", Arrange::Name), ("by &Type", Arrange::Type), ("by Si&ze", Arrange::Size), ("by &Date", Arrange::Date)];

/// The Arrange Icons submenu; Auto Arrange has a tick while it is on (all three Windows drew a
/// check mark there: `*-truecolor-move-menu-auto-on`).
pub fn arrange_menu(auto_arrange: bool) -> Menu {
    let mut entries: Vec<MenuEntry> = ARRANGE.iter().map(|(label, _)| MenuEntry::item(label, None)).collect();
    entries.push(MenuEntry::separator());
    let mut auto = MenuEntry::item("&Auto Arrange", None);
    auto.mark = auto_arrange.then_some(Mark::Check);
    entries.push(auto);
    Menu::new(entries)
}

pub fn arrange_at(index: usize) -> Option<DesktopCommand> {
    match index {
        4 => None,
        5 => Some(DesktopCommand::AutoArrange),
        _ => ARRANGE.get(index).map(|&(_, by)| DesktopCommand::Arrange(by)),
    }
}

/// The New submenu: Folder and Shortcut, a separator, then the kinds of file Windows offers
/// (here only Text Document, which has no access key).
const NEW: [Option<(&str, DesktopCommand)>; 4] = [
    Some(("&Folder", DesktopCommand::NewFolder)),
    Some(("&Shortcut", DesktopCommand::NewShortcut)),
    None,
    Some(("Text Document", DesktopCommand::NewTextDocument)),
];

pub fn new_menu() -> Menu {
    Menu::new(
        NEW.iter()
            .map(|e| match e {
                Some((label, _)) => MenuEntry::item(label, None),
                None => MenuEntry::separator(),
            })
            .collect(),
    )
}

pub fn new_at(index: usize) -> Option<DesktopCommand> {
    NEW.get(index).copied().flatten().map(|(_, c)| c)
}

/// Windows' own name for a new item in a folder that already holds `taken` (Windows 11's,
/// since the item is made on today's desktop: "New folder", then "New folder (2)" and so on).
pub fn new_name(base: &str, extension: &str, taken: impl Fn(&str) -> bool) -> String {
    let mut name = format!("{base}{extension}");
    let mut n = 2;
    while taken(&name) {
        name = format!("{base} ({n}){extension}");
        n += 1;
    }
    name
}


/// The Vista/7 desktop's View choices, as its menu ticks them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LaterView {
    pub icon_px: i32,
    pub auto_arrange: bool,
    pub align_grid: bool,
    pub show_icons: bool,
}

/// An entry of the Vista/7 desktop's right-click menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaterEntry {
    /// Opens the View submenu (`view_menu_later`).
    View,
    /// Opens the Sort by submenu (`sort_menu_later`).
    SortBy,
    /// Opens the New submenu (`new_menu`).
    New,
    /// Opens the Bevel95 submenu (`own_menu`).
    Bevel95,
    Command(DesktopCommand),
}

/// The Vista/7 desktop menu's entries (`None` a separator), limited to what works here:
/// Vista's and 7's own (View, Sort by, Refresh, Paste, Paste shortcut, New, Personalize;
/// 7 adds Screen resolution), then Bevel95's one entry. Left out, not grayed: Gadgets
/// (the gadgets front's), and entries other programs add.
fn later_entries(style: BarStyle) -> Vec<Option<(&'static str, LaterEntry)>> {
    use DesktopCommand::*;
    let mut out = vec![
        Some(("View", LaterEntry::View)),
        Some((if style == BarStyle::Vista { "Sort By" } else { "Sort by" }, LaterEntry::SortBy)),
        Some(("Refresh", LaterEntry::Command(Refresh))),
        None,
        Some(("Paste", LaterEntry::Command(Paste))),
        Some((if style == BarStyle::Vista { "Paste Shortcut" } else { "Paste shortcut" }, LaterEntry::Command(PasteShortcut))),
        None,
        Some(("New", LaterEntry::New)),
        None,
    ];
    if style == BarStyle::Seven {
        out.push(Some(("Screen resolution", LaterEntry::Command(ScreenResolution))));
    }
    out.push(Some(("Personalize", LaterEntry::Command(Personalize))));
    out.extend([None, Some(("Bevel95", LaterEntry::Bevel95))]);
    out
}

/// The Vista/7 desktop's right-click menu; Paste and Paste shortcut are grayed unless
/// `can_paste`. Undo, while there is one, stands right after Paste shortcut, as Vista/7
/// put Undo Delete there.
pub fn menu_later_with_undo(style: BarStyle, can_paste: bool, undo: Option<&crate::drag::Step>) -> Menu {
    let mut entries: Vec<MenuEntry> = later_entries(style)
        .into_iter()
        .map(|e| match e {
            Some((label, LaterEntry::View | LaterEntry::SortBy | LaterEntry::New | LaterEntry::Bevel95)) => MenuEntry::submenu(label, None),
            Some((label, LaterEntry::Command(c))) => {
                let mut entry = MenuEntry::item(label, None);
                entry.disabled = matches!(c, DesktopCommand::Paste | DesktopCommand::PasteShortcut) && !can_paste;
                entry
            }
            None => MenuEntry::separator(),
        })
        .collect();
    if let Some(step) = undo {
        let at = later_entries(style)
            .iter()
            .position(|e| matches!(e, Some((_, LaterEntry::Command(DesktopCommand::PasteShortcut)))))
            .map_or(entries.len(), |i| i + 1);
        entries.insert(at, MenuEntry::item(&step.label(Era::Win2000), None));
    }
    Menu::new(entries)
}

/// What entry `index` of `menu_later_with_undo` is (`undo`: it held Undo; `None` for a
/// separator).
pub fn entry_at_later(style: BarStyle, undo: bool, index: usize) -> Option<LaterEntry> {
    let entries = later_entries(style);
    let at = entries
        .iter()
        .position(|e| matches!(e, Some((_, LaterEntry::Command(DesktopCommand::PasteShortcut)))))
        .map_or(usize::MAX, |i| i + 1);
    match index {
        i if undo && i == at => Some(LaterEntry::Command(DesktopCommand::Undo)),
        i if undo && i > at => entries.get(i - 1).copied().flatten().map(|(_, e)| e),
        i => entries.get(i).copied().flatten().map(|(_, e)| e),
    }
}

/// The Vista/7 View submenu: the icon sizes (Vista's smallest is Classic Icons), then
/// Auto arrange icons, Align icons to grid and Show desktop icons, ticked as they stand.
pub fn view_menu_later(style: BarStyle, view: LaterView) -> Menu {
    use DesktopCommand::*;
    let small = if style == BarStyle::Vista { "Classic Icons" } else { "Small icons" };
    let sizes = [("Large icons", IconLarge, 96), ("Medium icons", IconMedium, 48), (small, IconSmall, 32)];
    let mut entries: Vec<MenuEntry> = sizes
        .into_iter()
        .map(|(label, _, px)| {
            let mut entry = MenuEntry::item(label, None);
            entry.mark = (view.icon_px == px).then_some(Mark::Bullet);
            entry
        })
        .collect();
    entries.push(MenuEntry::separator());
    for (label, on) in [
        ("Auto arrange icons", view.auto_arrange),
        ("Align icons to grid", view.align_grid),
        ("Show desktop icons", view.show_icons),
    ] {
        let mut entry = MenuEntry::item(label, None);
        entry.mark = on.then_some(Mark::Check);
        entries.push(entry);
    }
    Menu::new(entries)
}

/// What entry `index` of `view_menu_later` does.
pub fn view_at_later(index: usize) -> Option<DesktopCommand> {
    use DesktopCommand::*;
    match index {
        0 => Some(IconLarge),
        1 => Some(IconMedium),
        2 => Some(IconSmall),
        4 => Some(AutoArrange),
        5 => Some(AlignToGrid),
        6 => Some(ShowDesktopIcons),
        _ => None,
    }
}

/// The Vista/7 Sort by submenu, in each one's words and order.
pub fn sort_menu_later(style: BarStyle) -> Menu {
    let labels: [&str; 4] = if style == BarStyle::Vista {
        ["Name", "Size", "Type", "Date Modified"]
    } else {
        ["Name", "Size", "Item type", "Date modified"]
    };
    Menu::new(labels.into_iter().map(|label| MenuEntry::item(label, None)).collect())
}

/// What entry `index` of `sort_menu_later` does.
pub fn sort_at_later(index: usize) -> Option<DesktopCommand> {
    [Arrange::Name, Arrange::Size, Arrange::Type, Arrange::Date].get(index).map(|&by| DesktopCommand::Arrange(by))
}

/// The commands the Vista/7 menu on an icon holds, limited to what works here (no
/// Explore, Manage, Map network drive, Sharing or entries other programs add; the own
/// icons are never cut, copied or renamed — Vista/7 renamed Computer and the Recycle
/// Bin themselves, which is not ours to do).
fn later_commands(kind: ItemKind) -> &'static [DesktopCommand] {
    use DesktopCommand::*;
    match kind {
        ItemKind::System(System::RecycleBin) => &[Open, EmptyRecycleBin, CreateShortcut, ItemProperties],
        ItemKind::System(System::ControlPanel) => &[Open, CreateShortcut],
        ItemKind::System(_) => &[Open, CreateShortcut, ItemProperties],
        ItemKind::Folder => &[Open, Cut, Copy, CreateShortcut, Delete, Rename, ItemProperties],
        ItemKind::File => &[Open, Cut, Copy, CreateShortcut, Delete, Rename, ItemProperties],
        ItemKind::Drive | ItemKind::LockedDrive | ItemKind::Place => &[Open, CreateShortcut, ItemProperties],
    }
}

/// The Vista/7 menu on the selected icons: the entries every selected icon has, and
/// Delete on Bevel95's own icons alone (it takes them off the desktop, as on the
/// classic desktop; Personalize > Change desktop icons puts them back).
pub fn later_item_entries(kinds: &[ItemKind]) -> Vec<Option<DesktopCommand>> {
    let own = kinds.iter().filter(|k| matches!(k, ItemKind::System(_))).count();
    let mixed = own > 0 && own < kinds.len();
    entries_with(kinds, |k, c| {
        if c == DesktopCommand::Delete {
            return !mixed && (matches!(k, ItemKind::System(_)) || later_commands(k).contains(&c));
        }
        later_commands(k).contains(&c)
    })
}

/// `later_item_entries` with today's Run as administrator offer, as the classic menu.
pub fn later_item_entries_offering(kinds: &[ItemKind], offer: crate::elevate::Offer) -> Vec<Option<DesktopCommand>> {
    with_offer(later_item_entries(kinds), kinds, offer)
}

/// `later_item_entries_offering` as a menu: Open in bold, Empty Recycle Bin grayed
/// while the Recycle Bin is empty.
pub fn later_item_menu_offering(kinds: &[ItemKind], recycle_full: bool, offer: crate::elevate::Offer) -> Menu {
    menu_of(Era::Win2000, later_item_entries_offering(kinds, offer), recycle_full)
}

/// What entry `index` of `later_item_menu_offering` does.
pub fn later_item_at_offering(kinds: &[ItemKind], offer: crate::elevate::Offer, index: usize) -> Option<DesktopCommand> {
    later_item_entries_offering(kinds, offer).get(index).copied().flatten()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paint::EntryKind;

    #[test]
    fn entries_and_commands_line_up() {
        for era in Era::ALL {
            let m = menu(era, false);
            let n = m.entries.len();
            for (i, e) in m.entries.iter().enumerate() {
                assert_eq!(e.kind == EntryKind::Separator, entry_at(era, i).is_none(), "{era:?} entry {i}");
                let submenu = matches!(entry_at(era, i), Some(Entry::ArrangeIcons | Entry::New | Entry::Bevel95));
                assert_eq!(e.kind == EntryKind::Submenu, submenu, "{era:?} entry {i}");
            }
            assert_eq!(m.entries[0].label, "Arrange &Icons");
            // The look's own entries end with Properties; then Bevel95's one entry.
            assert_eq!(entry_at(era, n - 3), Some(Entry::Command(DesktopCommand::Properties)));
            assert_eq!(m.entries[n - 2].kind, EntryKind::Separator);
            assert_eq!((m.entries[n - 1].label.as_str(), entry_at(era, n - 1)), ("Bevel95", Some(Entry::Bevel95)));
            let ours = [DesktopCommand::SwitchToWindowsDesktop, DesktopCommand::Settings, DesktopCommand::QuickSearch];
            assert!((0..n).all(|i| !matches!(entry_at(era, i), Some(Entry::Command(c)) if ours.contains(&c))));
            let refresh = m.entries.iter().any(|e| e.label == "Re&fresh");
            assert_eq!(refresh, era != Era::Win95, "Refresh came with Windows 98");
            assert_eq!(entry_at(era, 99), None);
        }
        assert_eq!(arrange_menu(false).entries.len(), 6);
        assert_eq!(arrange_menu(false).entries[5].mark, None);
        assert_eq!(arrange_menu(true).entries[5].mark, Some(Mark::Check));
        assert_eq!(arrange_at(2), Some(DesktopCommand::Arrange(Arrange::Size)));
        assert_eq!(arrange_at(4), None);
        assert_eq!(arrange_at(5), Some(DesktopCommand::AutoArrange));
        for era in Era::ALL {
            let line_up = (0..12).find(|&i| entry_at(era, i) == Some(Entry::Command(DesktopCommand::LineUp)));
            assert_eq!(line_up, Some(1), "{era:?}: right below Arrange Icons");
        }
        assert_eq!(menu(Era::Win95, false).entries[1].label, "Lin&e up Icons");
        assert_eq!(new_at(2), None);
        assert_eq!(new_at(3), Some(DesktopCommand::NewTextDocument));
    }

    #[test]
    fn the_bevel95_submenu_holds_our_own() {
        let m = own_menu(false);
        let labels: Vec<&str> = m.entries.iter().map(|e| e.label.as_str()).collect();
        assert_eq!(labels, ["Bevel95 Settings", "Monitor Lines", "Quick Search", "", "Switch to Windows desktop", "", "Support Bevel95..."]);
        assert_eq!(own_at(6), Some(DesktopCommand::Support), "brief 125");
        // A newer version known: its entry first, bold, then a separator, the rest as before.
        let n = own_menu_for(false, true);
        assert_eq!((n.entries[0].label.as_str(), n.entries[0].bold), ("Updated version available!", true));
        assert_eq!(n.entries[1].kind, EntryKind::Separator);
        assert_eq!(n.entries.len(), m.entries.len() + 2);
        assert_eq!(own_at_for(0, true), Some(DesktopCommand::UpdatePage));
        assert_eq!(own_entry_for(3, true), Some(OwnEntry::MonitorLines));
        assert_eq!(own_at_for(8, true), Some(DesktopCommand::Support));
        assert!(m.entries.iter().all(|e| !e.bold));
        // With the bar's key registered, it shows beside the entry, as in the bar's submenu.
        assert_eq!(own_menu(true).entries[4].label, "Switch to Windows desktop\tCtrl+Win+W");
        assert_eq!(m.entries[3].kind, EntryKind::Separator);
        // Monitor Lines opens the bar's own submenu (brief 102).
        assert_eq!(m.entries[1].kind, EntryKind::Submenu);
        assert_eq!(own_entry(1), Some(OwnEntry::MonitorLines));
        assert_eq!(own_at(0), Some(DesktopCommand::Settings));
        assert_eq!(own_at(1), None);
        assert_eq!(own_at(2), Some(DesktopCommand::QuickSearch));
        assert_eq!(own_at(3), None);
        assert_eq!(own_at(4), Some(DesktopCommand::SwitchToWindowsDesktop));
        assert_eq!(own_at(5), None);
        // With Undo in the menu, Bevel95's entry is still the last.
        for era in Era::ALL {
            let n = menu(era, false).entries.len() + 1;
            assert_eq!(entry_at_with_undo(era, true, n - 1), Some(Entry::Bevel95));
        }
        // Codes the bar reads back stay what they were; Quick Search's is new at the end.
        assert_eq!(DesktopCommand::Undo.code(), 24);
        assert_eq!(DesktopCommand::from_code(25), Some(DesktopCommand::QuickSearch));
    }

    #[test]
    fn paste_is_grayed_until_the_clipboard_holds_files() {
        for era in Era::ALL {
            for can in [false, true] {
                let m = menu(era, can);
                let paste: Vec<usize> = (0..m.entries.len())
                    .filter(|&i| matches!(entry_at(era, i), Some(Entry::Command(DesktopCommand::Paste | DesktopCommand::PasteShortcut))))
                    .collect();
                assert_eq!(paste.len(), 2, "{era:?}");
                assert_eq!(paste[1], paste[0] + 1, "Paste Shortcut right below Paste");
                for i in paste {
                    assert_eq!(m.entries[i].disabled, !can);
                }
                // Between separators, right above New (the Reference PCs' menus).
                let new = (0..m.entries.len()).find(|&i| entry_at(era, i) == Some(Entry::New)).unwrap();
                assert_eq!(entry_at(era, new - 1), None);
                assert!(matches!(entry_at(era, new - 2), Some(Entry::Command(DesktopCommand::PasteShortcut))));
            }
        }
    }

    fn labels(era: Era, kinds: &[ItemKind]) -> Vec<String> {
        item_menu(era, kinds, true).entries.iter().map(|e| if e.label.is_empty() { "-".to_string() } else { e.label.clone() }).collect()
    }

    #[test]
    fn each_kind_of_icon_has_windows_entries_that_work_here() {
        let file = labels(Era::Win98, &[ItemKind::File]);
        assert_eq!(file, ["&Open", "-", "Cu&t", "&Copy", "-", "Create &Shortcut", "&Delete", "Rena&me", "-", "P&roperties"]);
        let folder = labels(Era::Win98, &[ItemKind::Folder]);
        assert_eq!(folder, ["&Open", "&Explore", "-", "Cu&t", "&Copy", "-", "Create &Shortcut", "&Delete", "Rena&me", "-", "P&roperties"]);
        assert_eq!(labels(Era::Win2000, &[ItemKind::Folder])[1], "E&xplore");
        // The look's own icons: never cut, copied, deleted or renamed.
        for era in Era::ALL {
            for s in [System::MyComputer, System::MyDocuments] {
                assert_eq!(labels(era, &[ItemKind::System(s)]).len(), 6);
                assert_eq!(item_entries(&[ItemKind::System(s)]), [
                    Some(DesktopCommand::Open),
                    Some(DesktopCommand::Explore),
                    None,
                    Some(DesktopCommand::CreateShortcut),
                    None,
                    Some(DesktopCommand::ItemProperties)
                ]);
            }
        }
        let bin = [ItemKind::System(System::RecycleBin)];
        assert_eq!(labels(Era::Win95, &bin), ["&Open", "&Explore", "Empty Recycle &Bin", "-", "Create &Shortcut", "-", "P&roperties"]);
        assert!(item_menu(Era::Win95, &bin, false).entries[2].disabled, "grayed while the Recycle Bin is empty");
        assert!(!item_menu(Era::Win95, &bin, true).entries[2].disabled);
        assert!(item_menu(Era::Win2000, &bin, false).entries[0].bold, "Open is the default");
        assert_eq!(item_at(&bin, 2), Some(DesktopCommand::EmptyRecycleBin));
        assert_eq!(item_at(&bin, 3), None);
    }

    /// Run as administrator below Open on one program (issue 51), Run as different user below it with
    /// Shift; nothing for anything else, and the menus without an offer stay as they were.
    #[test]
    fn run_as_administrator_comes_below_open_on_one_program() {
        use crate::elevate::Offer;
        let both = Offer { admin: true, other_user: true };
        let admin = Offer { admin: true, other_user: false };
        for era in Era::ALL {
            let labels_of = |m: Menu| m.entries.iter().map(|e| if e.label.is_empty() { "-".to_string() } else { e.label.clone() }).collect::<Vec<_>>();
            let m = labels_of(item_menu_offering(era, &[ItemKind::File], true, admin));
            assert_eq!(m[..3], ["&Open", "Run as &administrator", "-"], "{era:?}");
            let m = labels_of(item_menu_offering(era, &[ItemKind::File], true, both));
            assert_eq!(m[..4], ["&Open", "Run as &administrator", "Run as di&fferent user", "-"], "{era:?}");
            let m = item_menu_offering(era, &[ItemKind::File], true, both);
            assert!(m.entries[0].bold && !m.entries[1].bold, "Open stays the default");
            let d = labels_of(desktop_item_menu_offering(era, &[ItemKind::File], true, admin));
            assert_eq!(d[..3], ["&Open", "Run as &administrator", "-"], "{era:?}");
        }
        assert_eq!(item_at_offering(&[ItemKind::File], both, 1), Some(DesktopCommand::RunAsAdmin));
        assert_eq!(item_at_offering(&[ItemKind::File], both, 2), Some(DesktopCommand::RunAsOtherUser));
        assert_eq!(item_at_offering(&[ItemKind::File], admin, 2), None, "the line");
        assert_eq!(desktop_item_at_offering(&[ItemKind::File], admin, 1), Some(DesktopCommand::RunAsAdmin));
        // Without an offer, and for anything but one file, the menus are as before.
        assert_eq!(item_entries_offering(&[ItemKind::File], Offer::default()), item_entries(&[ItemKind::File]));
        for kinds in [vec![ItemKind::Folder], vec![ItemKind::File, ItemKind::File], vec![ItemKind::Drive], vec![ItemKind::System(System::MyComputer)]] {
            assert_eq!(item_entries_offering(&kinds, both), item_entries(&kinds), "{kinds:?}");
            assert_eq!(desktop_item_entries_offering(&kinds, both), desktop_item_entries(&kinds), "{kinds:?}");
        }
        for c in [DesktopCommand::RunAsAdmin, DesktopCommand::RunAsOtherUser] {
            assert_eq!(DesktopCommand::from_code(c.code()), Some(c));
        }
    }

    #[test]
    fn a_locked_drive_has_unlock_drive_after_open_and_explore() {
        for era in Era::ALL {
            let explore = if era == Era::Win2000 { "E&xplore" } else { "&Explore" };
            assert_eq!(labels(era, &[ItemKind::Drive]), ["&Open", explore, "-", "Create &Shortcut", "-", "P&roperties"], "{era:?}");
            assert_eq!(
                labels(era, &[ItemKind::LockedDrive]),
                ["&Open", explore, "&Unlock Drive...", "-", "Create &Shortcut", "-", "P&roperties"],
                "{era:?}"
            );
            assert_eq!(item_at(&[ItemKind::LockedDrive], 2), Some(DesktopCommand::UnlockDrive));
            assert!(item_menu(era, &[ItemKind::LockedDrive], false).entries[0].bold, "Open stays the default");
        }
        // Only a locked drive has it, also among several selected.
        for kind in [ItemKind::Drive, ItemKind::Folder, ItemKind::File, ItemKind::Place, ItemKind::System(System::MyComputer)] {
            assert!(!kind.commands().contains(&DesktopCommand::UnlockDrive), "{kind:?}");
        }
        assert!(!item_entries(&[ItemKind::LockedDrive, ItemKind::Drive]).contains(&Some(DesktopCommand::UnlockDrive)));
        assert!(
            !item_entries(&[ItemKind::LockedDrive, ItemKind::LockedDrive]).contains(&Some(DesktopCommand::UnlockDrive)),
            "one drive at a time (MultiSelectModel = Single)"
        );
        assert_eq!(DesktopCommand::from_code(DesktopCommand::UnlockDrive.code()), Some(DesktopCommand::UnlockDrive));
    }

    #[test]
    fn several_icons_get_the_entries_they_all_have() {
        let two_files = item_entries(&[ItemKind::File, ItemKind::File]);
        assert!(!two_files.contains(&Some(DesktopCommand::Rename)), "Windows renames one icon at a time");
        assert!(two_files.contains(&Some(DesktopCommand::Delete)));
        let mixed = item_entries(&[ItemKind::File, ItemKind::System(System::MyComputer)]);
        assert_eq!(mixed, [Some(DesktopCommand::Open), None, Some(DesktopCommand::CreateShortcut), None, Some(DesktopCommand::ItemProperties)]);
        assert!(item_entries(&[]).is_empty());
    }

    #[test]
    fn keys_do_what_they_did_on_the_desktop() {
        use DesktopCommand::*;
        assert_eq!(shortcut(ShortcutKey::Delete, false, false, false), Some(Some(Delete)));
        assert_eq!(shortcut(ShortcutKey::Delete, false, true, false), Some(Some(Delete)), "Shift+Del still to the Recycle Bin");
        assert_eq!(shortcut(ShortcutKey::F2, false, false, false), Some(Some(Rename)));
        assert_eq!(shortcut(ShortcutKey::Letter('X'), true, false, false), Some(Some(Cut)));
        assert_eq!(shortcut(ShortcutKey::Letter('C'), true, false, false), Some(Some(Copy)));
        assert_eq!(shortcut(ShortcutKey::Letter('V'), true, false, false), Some(Some(Paste)));
        assert_eq!(shortcut(ShortcutKey::Enter, false, false, true), Some(Some(ItemProperties)));
        assert_eq!(shortcut(ShortcutKey::F10, false, true, false), Some(None));
        assert_eq!(shortcut(ShortcutKey::Menu, false, false, false), Some(None));
        assert_eq!(shortcut(ShortcutKey::Letter('X'), false, false, false), None, "a plain letter goes to an icon's name");
        assert_eq!(shortcut(ShortcutKey::Enter, false, false, false), None, "Enter opens (desktop_icons)");
        // Brief 97: with Alt down (AltGr types letters) no Ctrl shortcut acts on the files, both
        // as the desktop passes Ctrl (`kit::shortcut_ctrl`) and if Ctrl came through raw.
        for k in ['X', 'C', 'V', 'Z'] {
            assert_eq!(shortcut(ShortcutKey::Letter(k), true, false, true), None, "AltGr+{k}");
            assert_eq!(shortcut(ShortcutKey::Letter(k), crate::kit::shortcut_ctrl(true, true), false, true), None);
        }
    }

    #[test]
    fn commands_survive_a_window_message() {
        for c in DesktopCommand::ALL {
            assert_eq!(DesktopCommand::from_code(c.code()), Some(c));
        }
        assert_eq!(DesktopCommand::from_code(99), None);
    }

    #[test]
    fn new_items_get_windows_own_names() {
        let taken = ["New folder", "New folder (2)", "New Text Document.txt"];
        let is_taken = |n: &str| taken.contains(&n);
        assert_eq!(new_name("New folder", "", is_taken), "New folder (3)");
        assert_eq!(new_name("New Text Document", ".txt", is_taken), "New Text Document (2).txt");
        assert_eq!(new_name("New Text Document", ".txt", |_| false), "New Text Document.txt");
    }

    #[test]
    fn the_later_menu_is_vistas_and_7s() {
        for style in [BarStyle::Vista, BarStyle::Seven] {
            let m = menu_later_with_undo(style, false, None);
            let labels: Vec<&str> = m.entries.iter().map(|e| e.label.as_str()).collect();
            let seven = style == BarStyle::Seven;
            assert_eq!(labels[0], "View");
            assert_eq!(labels[1], if seven { "Sort by" } else { "Sort By" });
            assert_eq!(labels[2], "Refresh");
            assert!(m.entries[4].disabled && m.entries[5].disabled, "Paste grayed with an empty clipboard");
            assert_eq!(labels[5], if seven { "Paste shortcut" } else { "Paste Shortcut" });
            assert_eq!(labels.contains(&"Screen resolution"), seven);
            assert_eq!(labels[labels.len() - 3], "Personalize");
            assert_eq!(labels[labels.len() - 1], "Bevel95");
            for (i, e) in m.entries.iter().enumerate() {
                assert_eq!(e.kind == EntryKind::Separator, entry_at_later(style, false, i).is_none(), "{style:?} {i}");
            }
            assert_eq!(entry_at_later(style, false, 0), Some(LaterEntry::View));
            assert_eq!(entry_at_later(style, true, 6), Some(LaterEntry::Command(DesktopCommand::Undo)));
            assert_eq!(entry_at_later(style, true, 7), None, "the separator after Undo");
            let can = menu_later_with_undo(style, true, None);
            assert!(!can.entries[4].disabled);
        }
        // The new commands sit after every old code.
        assert_eq!(DesktopCommand::Personalize.code(), 31);
        assert_eq!(DesktopCommand::from_code(37), Some(DesktopCommand::ShowDesktopIcons));
        assert_eq!(DesktopCommand::ALL.len(), 38);
    }

    #[test]
    fn the_later_view_and_sort_menus_tick_as_they_stand() {
        let view = LaterView { icon_px: 48, auto_arrange: false, align_grid: true, show_icons: true };
        let m = view_menu_later(BarStyle::Seven, view);
        let labels: Vec<&str> = m.entries.iter().map(|e| e.label.as_str()).collect();
        assert_eq!(labels, ["Large icons", "Medium icons", "Small icons", "", "Auto arrange icons", "Align icons to grid", "Show desktop icons"]);
        assert_eq!(m.entries[1].mark, Some(Mark::Bullet));
        assert_eq!(m.entries[4].mark, None);
        assert_eq!(m.entries[5].mark, Some(Mark::Check));
        assert_eq!(view_menu_later(BarStyle::Vista, view).entries[2].label, "Classic Icons");
        assert_eq!(view_at_later(0), Some(DesktopCommand::IconLarge));
        assert_eq!(view_at_later(3), None);
        assert_eq!(view_at_later(6), Some(DesktopCommand::ShowDesktopIcons));
        assert_eq!(sort_menu_later(BarStyle::Vista).entries[2].label, "Type");
        assert_eq!(sort_menu_later(BarStyle::Seven).entries[2].label, "Item type");
        assert_eq!(sort_at_later(3), Some(DesktopCommand::Arrange(Arrange::Date)));
        assert_eq!(sort_at_later(4), None);
    }

    #[test]
    fn the_later_item_menu_holds_what_works() {
        use DesktopCommand::*;
        let bin = [ItemKind::System(System::RecycleBin)];
        assert_eq!(later_item_entries(&bin), [Some(Open), Some(EmptyRecycleBin), None, Some(CreateShortcut), Some(Delete), None, Some(ItemProperties)]);
        let panel = [ItemKind::System(System::ControlPanel)];
        assert_eq!(later_item_entries(&panel), [Some(Open), None, Some(CreateShortcut), Some(Delete)]);
        let file = [ItemKind::File];
        assert_eq!(later_item_entries(&file), [Some(Open), None, Some(Cut), Some(Copy), None, Some(CreateShortcut), Some(Delete), Some(Rename), None, Some(ItemProperties)]);
        // Own icons mixed with files: no Delete (it would take the own ones off).
        let mixed = [ItemKind::System(System::Computer), ItemKind::File];
        assert!(!later_item_entries(&mixed).contains(&Some(Delete)));
    }
}
