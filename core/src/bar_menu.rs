//! The bar's right-click menu: what it says and what each entry does.
//!
//! The menu reads as the original Windows' plus one entry: everything of Bevel95's own sits in
//! the "Bevel95" submenu (`own_menu`, the owner's request of 2026-11-16), with the Theme and Size
//! submenus inside it.

use crate::config::MENU_SCALES;
use crate::monitor_lines::Strength;
use crate::paint::{Mark, Menu, MenuEntry};
use crate::scale::Scale;
use crate::theme::{Depth, Era};

/// What a bar menu entry does. The platform layer carries it out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarCommand {
    /// Hide this bar and bring back the Windows taskbar (same as Ctrl+Win+T).
    SwitchToWindowsTaskbar,
    /// Open the Taskbar Properties window.
    Properties,
    Restart,
    /// Exit; with Shift held, restart instead.
    Exit,
    /// Open Date/Time Properties (the clock's menu only).
    AdjustDateTime,
    /// Open the Bevel95 Settings window (everything that is Bevel95's own).
    Settings,
    /// Open Quick Search (also the Windows key, the Start menu's Find submenu, scripts).
    Find,
    // No menu entry: things Quick Search does (`quick`).
    /// The Run dialog, as Start > Run... opens it.
    Run,
    /// The Shut Down dialog, as Start > Shut Down... opens it.
    ShutDown,
    /// Bevel95's Windows Explorer (the folder windows' two panes).
    Explorer,
    /// Bevel95's My Computer window, as its desktop icon opens it.
    MyComputer,
    /// Bevel95's classic desktop on (Bevel95 Settings' Desktop page has the same switch).
    DesktopOn,
    /// And off, as the desktop menu's Switch to Windows desktop.
    DesktopOff,
    /// The About Bevel95 window (the Bevel95 submenu's last entry; Quick Search).
    About,
    /// Back from Windows' taskbar to Bevel95's bar (the first entry of Bevel95's notification
    /// icon's menu, `tray_icon`); nothing while Bevel95's bar shows.
    SwitchToBevel95,
    /// Quick Launch on if it is off, off if it is on (Toolbars > Quick Launch).
    QuickLaunch,
    /// The Quick Launch folder in a folder window (the band's Open).
    QuickLaunchOpen,
    /// Quick Launch off (the band's Close).
    QuickLaunchClose,
    /// The Quick Launch folder read again (the band's Refresh).
    QuickLaunchRefresh,
    /// The latest release page in the person's browser (`about::UPDATES_URL`; About Bevel95's
    /// Check for updates, Quick Search; the first entry of the bar's menu when a newer version
    /// is known: brief 125).
    CheckForUpdates,
    /// Bevel95's Patreon page in the person's own browser (`about::SUPPORT_URL`; brief 125).
    Support,
    /// The person's My Documents in a folder window (Quick Search under XP's style: the owner,
    /// 2026-11-30, "I still can't launch it from quick search in XP").
    MyDocuments,
    /// Bevel95's Add/Remove Programs window in the look (`appwiz`; Quick Search, the folder
    /// windows' links that led to Windows' Programs and Features).
    AddRemovePrograms,
    /// Windows 3.1's Task List (Program Manager's system menu's Switch To...; under the 3.1 style
    /// only: nothing under the others).
    TaskList,
    /// Windows 7's bar menu (`seven_menu`): its windows arranged (`Arrange`), and the last
    /// arrangement put back (Undo).
    Cascade,
    ShowStacked,
    ShowSideBySide,
    UndoArrange,
    /// Every window away, and back at the next one: Windows' own Show desktop (Win+D).
    ShowDesktop,
    /// Windows' own Task Manager.
    TaskManager,
    /// Customize notification icons (the clock's 7 menu): as the 7 box's "Customize..." line.
    CustomizeIcons,
    /// The Start orb's 7 menu (`seven_orb_menu`): Windows' own Explorer on its Libraries, and
    /// Taskbar Properties on its Start menu page.
    OpenWindowsExplorer,
    StartMenuProperties,
    /// Show desktop's 7 menu: Peek at desktop switched (`config::Config::seven_peek`).
    PeekAtDesktop,
    /// Open the ISO request at any time (Athrio, 2026-12-21): add or replace an era's
    /// ISO and build its pack locally, even after the first-run request was answered.
    /// The generic flavors only; the Frutivia flavor never asks for ISOs.
    AddIsos,
}

impl BarCommand {
    /// In the order of their codes: new commands join the end, so the codes that scripts and
    /// tests send to the bar stay what they were.
    const ALL: [BarCommand; 35] = [
        BarCommand::SwitchToWindowsTaskbar,
        BarCommand::Properties,
        BarCommand::Restart,
        BarCommand::Exit,
        BarCommand::AdjustDateTime,
        BarCommand::Settings,
        BarCommand::Find,
        BarCommand::Run,
        BarCommand::ShutDown,
        BarCommand::Explorer,
        BarCommand::MyComputer,
        BarCommand::DesktopOn,
        BarCommand::DesktopOff,
        BarCommand::About,
        BarCommand::SwitchToBevel95,
        BarCommand::QuickLaunch,
        BarCommand::QuickLaunchOpen,
        BarCommand::QuickLaunchClose,
        BarCommand::QuickLaunchRefresh,
        BarCommand::CheckForUpdates,
        BarCommand::Support,
        BarCommand::MyDocuments,
        BarCommand::AddRemovePrograms,
        BarCommand::TaskList,
        BarCommand::Cascade,
        BarCommand::ShowStacked,
        BarCommand::ShowSideBySide,
        BarCommand::UndoArrange,
        BarCommand::ShowDesktop,
        BarCommand::TaskManager,
        BarCommand::CustomizeIcons,
        BarCommand::OpenWindowsExplorer,
        BarCommand::StartMenuProperties,
        BarCommand::PeekAtDesktop,
        BarCommand::AddIsos,
    ];

    /// A number standing for the command in a window message (`from_code` reads it back).
    pub fn code(self) -> usize {
        self as usize
    }

    pub fn from_code(code: usize) -> Option<BarCommand> {
        BarCommand::ALL.get(code).copied()
    }

    /// What the command switches, when it switches something that shows nothing under `style`
    /// (XP's or 7's) but would change what a classic look gets (the bar then refuses it, whichever
    /// menu or Quick Search entry asked: the review of brief 114, finding 5). The desktop shows
    /// under XP since the XP desktop (2026-11-29) and under Vista/7 since their own desktop
    /// (2026-12-16), and Quick Launch under XP since its own band (decisions.md, "Quick Launch",
    /// XP) and under Vista; under 7 Quick Launch alone still shows nothing.
    pub fn shows_nothing_under(self, style: crate::theme::BarStyle) -> Option<&'static str> {
        if style != crate::theme::BarStyle::Seven {
            return None;
        }
        match self {
            BarCommand::QuickLaunch => Some("Toolbars > Quick Launch"),
            BarCommand::QuickLaunchClose => Some("Quick Launch's Close"),
            _ => None,
        }
    }
}

/// What choosing a top-level entry does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarEntry {
    Command(BarCommand),
    /// Opens the Theme submenu (`theme_menu`).
    Theme,
    /// Opens the Colors submenu (`colors_menu`).
    Colors,
    /// Opens the Size submenu (`size_menu`).
    Size,
    /// Opens the Monitor Lines submenu (`monitor_lines_menu`).
    MonitorLines,
    /// Opens the Bevel95 submenu (`own_menu`).
    Bevel95,
    /// Opens the Toolbars submenu (`toolbars_menu`; 98 and 2000).
    Toolbars,
    /// Windows 7's Lock the taskbar: ticked and grayed, as Bevel95's bar is always locked.
    LockTaskbar,
}

type Entry = Option<(&'static str, BarEntry)>;

/// `None` is a separator. Bevel95's one entry stands where its settings stood, right above
/// Windows' own Properties, which stays the last entry, as it was in Windows' taskbar menu.
const ENTRIES: [Entry; 2] = [Some(("Bevel95", BarEntry::Bevel95)), Some(("Properties", BarEntry::Command(BarCommand::Properties)))];

/// The key that switches Bevel95's classic desktop on and off, as Ctrl+Win+T switches the bar
/// (the bar registers it; `DESKTOP_KEY_LETTER` is its letter). Chosen 2026-11-17 among the
/// Ctrl+Win+letters that Windows 11 left free: W, as T is for the taskbar.
pub const DESKTOP_KEY: &str = "Ctrl+Win+W";
pub const DESKTOP_KEY_LETTER: u8 = b'W';

/// The key that opens Quick Search while `windows_key = find` (the keyboard hook's lone press of
/// the Windows key), as it shows beside Quick Search's entry (GitHub issue 12).
pub const FIND_KEY: &str = "Win";

/// What the Bevel95 submenu shows that changes: whether the classic desktop is on (its entry
/// then switches it off), whether `DESKTOP_KEY` could be registered (then it shows beside
/// the entry, as Ctrl+Win+T does), and whether the Windows key opens Quick Search (`find_key`:
/// then `FIND_KEY` shows beside its entry; never a key that does not open it).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Own {
    pub desktop: bool,
    pub desktop_key: bool,
    pub find_key: bool,
}

/// The desktop's entry, right under Switch back to Windows: what it switches to.
fn desktop_entry(own: Own) -> Entry {
    let label = match (own.desktop, own.desktop_key) {
        (true, true) => "Switch to Windows desktop\tCtrl+Win+W",
        (true, false) => "Switch to Windows desktop",
        (false, true) => "Switch to classic desktop\tCtrl+Win+W",
        (false, false) => "Switch to classic desktop",
    };
    let command = if own.desktop { BarCommand::DesktopOff } else { BarCommand::DesktopOn };
    Some((label, BarEntry::Command(command)))
}

/// The Bevel95 submenu: everything of Bevel95's own that the menu held before it, nothing lost
/// (PROVISIONAL: the order and the wording).
fn own_entries(own: Own) -> [Entry; 16] {
    [
        Some(("Bevel95 Settings", BarEntry::Command(BarCommand::Settings))),
        // Athrio, 2026-12-21: the ISOs can be brought at any time, not only at first run.
        Some((crate::iso_request::ADD_ISOS_LABEL, BarEntry::Command(BarCommand::AddIsos))),
        Some(("Theme", BarEntry::Theme)),
        Some(("Colors", BarEntry::Colors)),
        Some(("Size", BarEntry::Size)),
        // Brief 102 (PROVISIONAL: the name).
        Some(("Monitor Lines", BarEntry::MonitorLines)),
        Some((if own.find_key { "Quick Search\tWin" } else { "Quick Search" }, BarEntry::Command(BarCommand::Find))),
        None,
        Some(("Switch back to Windows\tCtrl+Win+T", BarEntry::Command(BarCommand::SwitchToWindowsTaskbar))),
        desktop_entry(own),
        None,
        Some(("Restart", BarEntry::Command(BarCommand::Restart))),
        Some(("Exit", BarEntry::Command(BarCommand::Exit))),
        None,
        // Brief 125: near About.
        Some((crate::about::SUPPORT_ENTRY, BarEntry::Command(BarCommand::Support))),
        Some((concat!("About ", crate::product_name!()), BarEntry::Command(BarCommand::About))),
    ]
}

/// Menu entries for `entries`, a submenu arrow on those that open one.
fn menu_of<'a>(entries: impl Iterator<Item = &'a Entry>) -> Menu {
    let entries = entries
        .map(|e| match e {
            Some((
                label,
                BarEntry::Theme | BarEntry::Colors | BarEntry::Size | BarEntry::MonitorLines | BarEntry::Bevel95 | BarEntry::Toolbars,
            )) => {
                MenuEntry::submenu(label, None)
            }
            Some((label, _)) => MenuEntry::item(label, None),
            None => MenuEntry::separator(),
        })
        .collect();
    Menu::new(entries)
}

/// The Bevel95 submenu, nothing highlighted.
pub fn own_menu(own: Own) -> Menu {
    menu_of(own_entries(own).iter())
}

/// The Bevel95 submenu under a bar style: under XP and 7 Colors is greyed, under 7 the desktop's
/// entry too, as they show nothing there (the review of brief 112, finding 4, which asked for
/// them greyed; the review of brief 114; XP has its desktop since 2026-11-29). The entries stay
/// where they are.
pub fn own_menu_in(own: Own, style: crate::theme::BarStyle) -> Menu {
    let mut m = own_menu(own);
    if style.is_later() {
        for (entry, e) in own_entries(own).iter().zip(m.entries.iter_mut()) {
            let greyed = match entry {
                Some((_, BarEntry::Colors)) => true,
                Some((_, BarEntry::Command(c))) => c.shows_nothing_under(style).is_some(),
                _ => false,
            };
            e.disabled |= greyed;
        }
    }
    m
}

/// The Toolbars submenu under a bar style: under 7 Windows 7's own (`seven_toolbars_menu`: 7 has
/// no Quick Launch band; its pinned programs are Quick Launch's shortcuts); under XP it switches
/// XP's own band.
pub fn toolbars_menu_in(quick_launch: bool, style: crate::theme::BarStyle) -> Menu {
    if style == crate::theme::BarStyle::Seven {
        return seven_toolbars_menu();
    }
    toolbars_menu(quick_launch)
}

/// What entry `index` of `own_menu(own)` does (`None` for a separator).
pub fn own_entry(own: Own, index: usize) -> Option<BarEntry> {
    own_entries(own).get(index).copied().flatten().map(|(_, entry)| entry)
}

/// Where `entry` is in `own_menu(own)`.
pub fn own_index_of(own: Own, entry: BarEntry) -> Option<usize> {
    own_entries(own).iter().position(|e| e.is_some_and(|(_, e)| e == entry))
}

/// Right-clicked on the clock, Windows 95, 98 and 2000 put this first, then a separator.
const CLOCK_ENTRIES: [Entry; 2] = [Some(("Adjust Date/Time", BarEntry::Command(BarCommand::AdjustDateTime))), None];

/// Windows 98's and 2000's menus begin with Toolbars and a line (the Reference PCs, mouse and
/// keyboard alike); a right-click on the clock puts Adjust Date/Time after them. Windows 95 had no
/// toolbars on its bar.
const TOOLBARS_ENTRIES: [Entry; 2] = [Some(("&Toolbars", BarEntry::Toolbars)), None];

/// While a newer version is known (brief 125): the menu's FIRST entry, "Updated version
/// available!" (bold), which opens the latest release's page in the person's own browser, then a
/// separator.
const UPDATE_ENTRIES: [Entry; 2] = [Some((crate::update::ENTRY, BarEntry::Command(BarCommand::CheckForUpdates))), None];

/// The entries of `era`'s menu, for a right-click on the clock (`clock`) or elsewhere on the bar;
/// `newer`: a newer version is known.
fn entries(era: Era, clock: bool, newer: bool) -> impl Iterator<Item = &'static Entry> {
    let update: &'static [Entry] = if newer { &UPDATE_ENTRIES } else { &[] };
    let toolbars: &'static [Entry] = if era == Era::Win95 { &[] } else { &TOOLBARS_ENTRIES };
    let first: &'static [Entry] = if clock { &CLOCK_ENTRIES } else { &[] };
    update.iter().chain(toolbars.iter()).chain(first.iter()).chain(ENTRIES.iter())
}

/// The right-click menu of the bar in `era` (`clock`: right-clicked on the clock), nothing
/// highlighted.
pub fn menu(era: Era, clock: bool) -> Menu {
    menu_for(era, clock, false)
}

/// The same with `newer`: a newer version is known, its entry first and bold (the looks drew a
/// menu's default entry bold; the XP and 7 styles draw the bar's menu as the classic ones do).
pub fn menu_for(era: Era, clock: bool, newer: bool) -> Menu {
    let mut m = menu_of(entries(era, clock, newer));
    if newer {
        m.entries[0].bold = true;
    }
    m
}

/// Windows 7's arrangements of the bar's windows (its menu's Cascade windows, Show windows stacked,
/// Show windows side by side), which its Undo names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arrange {
    Cascade,
    Stacked,
    SideBySide,
}

/// What Windows 7's bar menu shows that changes, as it was when the menu opened.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Seven {
    /// The last arrangement, which Undo (after Show the desktop) puts back.
    pub undo: Option<Arrange>,
    /// Every window on the bar is minimized: Show the desktop reads Show open windows.
    pub desktop_shown: bool,
}

/// The entries of Windows 7's bar menu (its explorer.exe.mui, menu 205, the Toolbars submenu
/// before it and the clock's two entries only on the clock or the notification area, as Windows 7
/// shows them), Bevel95's entry right above Properties.
fn seven_entries(clock: bool, newer: bool, seven: Seven) -> Vec<Entry> {
    use BarCommand::*;
    let command = |label, c| Some((label, BarEntry::Command(c)));
    let mut e = Vec::new();
    if newer {
        e.extend(UPDATE_ENTRIES);
    }
    e.extend(TOOLBARS_ENTRIES);
    if clock {
        e.extend([command("&Adjust date/time", AdjustDateTime), command("&Customize notification icons", CustomizeIcons), None]);
    }
    e.extend([
        command("Casca&de windows", Cascade),
        command("Show windows s&tacked", ShowStacked),
        command("Show windows s&ide by side", ShowSideBySide),
        command(if seven.desktop_shown { "&Show open windows" } else { "&Show the desktop" }, ShowDesktop),
    ]);
    // ("&Undo %s", 534, with 535, 538 and 536)
    if let Some(arranged) = seven.undo {
        let label = match arranged {
            Arrange::Cascade => "&Undo Cascade",
            Arrange::Stacked => "&Undo Show stacked",
            Arrange::SideBySide => "&Undo Show side by side",
        };
        e.push(command(label, UndoArrange));
    }
    e.extend([
        None,
        command("Start Tas&k Manager", TaskManager),
        None,
        Some(("&Lock the taskbar", BarEntry::LockTaskbar)),
        Some(("Bevel95", BarEntry::Bevel95)),
        command("P&roperties", Properties),
    ]);
    e
}

/// The bar's menu: `menu_for`'s under the classic looks and XP (`seven` None), Windows 7's under
/// its style, as it was when the menu opened.
pub fn menu_in(era: Era, clock: bool, newer: bool, seven: Option<Seven>) -> Menu {
    let Some(seven) = seven else {
        return menu_for(era, clock, newer);
    };
    let entries = seven_entries(clock, newer, seven);
    let mut m = menu_of(entries.iter());
    for (entry, e) in entries.iter().zip(m.entries.iter_mut()) {
        if matches!(entry, Some((_, BarEntry::LockTaskbar))) {
            e.mark = Some(Mark::Check);
            e.disabled = true;
        }
    }
    if newer {
        m.entries[0].bold = true;
    }
    m
}

/// What entry `index` of `menu_in(era, clock, newer, seven)` does.
pub fn entry_in(era: Era, clock: bool, newer: bool, seven: Option<Seven>, index: usize) -> Option<BarEntry> {
    match seven {
        Some(seven) => seven_entries(clock, newer, seven).get(index).copied().flatten().map(|(_, entry)| entry),
        None => entry_for(era, clock, newer, index),
    }
}

/// Windows 7's Toolbars submenu (explorerframe.dll.mui, menu 268, with the bands of Windows 7
/// Ultimate's own capture: Address, Links, Tablet PC Input Panel, Desktop): none is built, so all
/// grayed.
pub fn seven_toolbars_menu() -> Menu {
    let gray = |label: &str| MenuEntry { disabled: true, ..MenuEntry::item(label, None) };
    Menu::new(vec![gray("&Address"), gray("&Links"), gray("Tablet PC Input Panel"), gray("&Desktop"), MenuEntry::separator(), gray("&New toolbar...")])
}

/// The Start orb's right-click menu under Windows 7's style (explorer.exe.mui, menu 211, whose
/// hidden Exit Explorer Bevel95 has no use for, and string 719).
pub fn seven_orb_menu() -> Menu {
    Menu::new(vec![MenuEntry::item("P&roperties", None), MenuEntry::item("O&pen Windows Explorer", None)])
}

/// What entry `index` of `seven_orb_menu` does.
pub fn seven_orb_entry(index: usize) -> Option<BarCommand> {
    [BarCommand::StartMenuProperties, BarCommand::OpenWindowsExplorer].get(index).copied()
}

/// Windows 7's Show desktop button's right-click menu (explorer.exe.mui, menu 213): Show desktop,
/// its default, in bold; Peek at desktop ticked while `peek` is on, grayed without Aero.
pub fn seven_show_desktop_menu(aero: bool, peek: bool) -> Menu {
    let mut show = MenuEntry::item("&Show desktop", None);
    show.bold = true;
    let mut peek_entry = MenuEntry::item("&Peek at desktop", None);
    peek_entry.disabled = !aero;
    peek_entry.mark = peek.then_some(crate::paint::Mark::Check);
    Menu::new(vec![show, peek_entry])
}

/// What entry `index` of `seven_show_desktop_menu` does.
pub fn seven_show_desktop_entry(index: usize) -> Option<BarCommand> {
    [BarCommand::ShowDesktop, BarCommand::PeekAtDesktop].get(index).copied()
}

/// What entry `index` of `menu(era, clock)` does (`None` for a separator).
pub fn entry(era: Era, clock: bool, index: usize) -> Option<BarEntry> {
    entry_for(era, clock, false, index)
}

/// What entry `index` of `menu_for(era, clock, newer)` does.
pub fn entry_for(era: Era, clock: bool, newer: bool, index: usize) -> Option<BarEntry> {
    entries(era, clock, newer).nth(index).copied().flatten().map(|(_, entry)| entry)
}

/// Where `entry` is in `menu(era, clock)`.
pub fn index_of(era: Era, clock: bool, entry: BarEntry) -> Option<usize> {
    entries(era, clock, false).position(|e| e.is_some_and(|(_, e)| e == entry))
}

/// The Toolbars submenu (the Reference PCs' 98 and 2000 alike): Address, Links, Desktop, Quick
/// Launch with its check mark while it shows, a line, New Toolbar... Only Quick Launch is built:
/// the others are grayed.
pub fn toolbars_menu(quick_launch: bool) -> Menu {
    let gray = |label: &str| MenuEntry { disabled: true, ..MenuEntry::item(label, None) };
    let mut ql = MenuEntry::item("&Quick Launch", None);
    if quick_launch {
        ql.mark = Some(Mark::Check);
    }
    Menu::new(vec![gray("&Address"), gray("&Links"), gray("&Desktop"), ql, MenuEntry::separator(), gray("&New Toolbar...")])
}

/// What entry `index` of `toolbars_menu` does: only Quick Launch does anything.
pub fn toolbars_entry(index: usize) -> Option<BarCommand> {
    (index == TOOLBARS_QUICK_LAUNCH).then_some(BarCommand::QuickLaunch)
}

/// Where Quick Launch is in `toolbars_menu`.
pub const TOOLBARS_QUICK_LAUNCH: usize = 3;

/// A submenu of options with a bullet on the one in use.
fn choices(labels: impl Iterator<Item = (String, bool)>) -> Menu {
    let entries = labels
        .map(|(label, current)| {
            let mut entry = MenuEntry::item(&label, None);
            if current {
                entry.mark = Some(Mark::Bullet);
            }
            entry
        })
        .collect();
    Menu::new(entries)
}

/// The Theme submenu: "Windows 95", "Windows 98", "Windows 2000", then "Windows XP" and
/// "Windows 7" (briefs 112, 114: their taskbar and Start menu over the 2000 look; hidden in 0.1.7,
/// always offered since 0.1.8), a bullet on the look in use. Windows 3.1 first (offered since
/// 2026-12-10). Entry `i` is `LOOKS[i]`. The look in use is compared as the bar runs it
/// (`theme::era_under`: a later style over 2000, 3.1 over 95).
pub fn theme_menu(current: Era, style: crate::theme::BarStyle) -> Menu {
    let current = crate::theme::era_under(current, style);
    choices(crate::theme::LOOKS.iter().map(|&(era, s)| (crate::theme::look_title(era, s).to_string(), (era, s) == (current, style))))
}

/// The look chosen by entry `index` of `theme_menu`.
pub fn theme_at(index: usize) -> Option<(Era, crate::theme::BarStyle)> {
    crate::theme::LOOKS.get(index).copied()
}

/// The Colors submenu: "16 Colors", "True Color" (the order of Windows' own Display Properties
/// list), a bullet on the colors in use.
pub fn colors_menu(current: Depth) -> Menu {
    choices(Depth::ALL.iter().map(|&d| (d.title().to_string(), d == current)))
}

/// The colors chosen by entry `index` of `colors_menu`.
pub fn colors_at(index: usize) -> Option<Depth> {
    Depth::ALL.get(index).copied()
}

/// The Monitor Lines submenu (brief 102, PROVISIONAL wording): Off, Light, Medium, Strong, a bullet
/// on the setting. At a size where the lines cannot show (1×, and every size between whole
/// numbers: `monitor_lines::possible`) Light, Medium and Strong are grey, the bullet still on the
/// setting, which is kept for when the size is whole again; Off can be chosen at every size
/// (brief 104). The bar's and the desktop's Bevel95 menus share it.
pub fn monitor_lines_menu(current: Strength, scale: Scale) -> Menu {
    let mut menu = choices(Strength::ALL.iter().map(|&s| (s.title().to_string(), s == current)));
    let possible = crate::monitor_lines::possible(scale);
    for (entry, s) in menu.entries.iter_mut().zip(Strength::ALL) {
        entry.disabled = !possible && s != Strength::Off;
    }
    menu
}

/// The strength chosen by entry `index` of `monitor_lines_menu`.
pub fn monitor_lines_at(index: usize) -> Option<Strength> {
    Strength::ALL.get(index).copied()
}

/// The Size submenu: "1×" to "4×", with a bullet on the size in use; the whole sizes in bold
/// (the menu's own bold, a default entry's), the sizes between them plain.
pub fn size_menu(current: Scale) -> Menu {
    let mut menu = choices(MENU_SCALES.iter().map(|&s| (format!("{s}\u{d7}"), s.quarters() == current.quarters())));
    for (entry, s) in menu.entries.iter_mut().zip(MENU_SCALES) {
        entry.bold = s.is_whole();
    }
    menu
}

/// The Size menu's and Quick Search's sizes between whole numbers: put on at once, saved only
/// after Yes to the look's question (the owner, 2026-11-21). The bar keeps one of these; its
/// size setting (None: automatic) goes through it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SizeAsking {
    /// The open question: its ticket, the size it asks about and the setting before the first
    /// of these questions.
    open: Option<(usize, Scale, Option<Scale>)>,
    tickets: usize,
}

/// What a size chosen in the Size menu or Quick Search does (`SizeAsking::choose`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SizeChosen {
    /// A whole size: on and saved at once, no question (an open one is closed: `forget`).
    Save(Scale),
    /// A size between whole numbers: on at once, not saved; the question asks, its answer naming
    /// this ticket.
    Ask(Scale, usize),
}

/// What the question's answer does (`SizeAsking::answer`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SizeAnswer {
    /// Yes: this size is saved.
    Keep(Scale),
    /// Anything else: back to this setting (None: automatic); nothing saved.
    Back(Option<Scale>),
}

/// Whether `scale` is faithful under bar style `style`, so chosen without the warning: the whole
/// sizes under the classic looks and XP; under Windows 7 every size (brief 118: Windows 7 had
/// custom scalings and Bevel95 draws each by its rule, `seven::Dpi`).
pub fn faithful(style: crate::theme::BarStyle, scale: Scale) -> bool {
    match style {
        crate::theme::BarStyle::Seven => crate::seven::Dpi::from_quarters(scale.quarters()).is_some(),
        _ => scale.is_whole(),
    }
}

impl SizeAsking {
    /// `scale` chosen while the size setting is `setting` (a whole size is faithful: the classic
    /// looks' and XP's rule; `choose_as` for another).
    pub fn choose(&mut self, setting: Option<Scale>, scale: Scale) -> SizeChosen {
        self.choose_as(setting, scale, Scale::from_quarters(scale.quarters()).is_whole())
    }

    /// `choose`, `faithful` saying whether the size is saved at once (`faithful`) or asks.
    pub fn choose_as(&mut self, setting: Option<Scale>, scale: Scale, faithful: bool) -> SizeChosen {
        let scale = Scale::from_quarters(scale.quarters());
        if faithful {
            self.forget();
            return SizeChosen::Save(scale);
        }
        // A question already open: the setting before is still the one before it.
        let before = self.open.map_or(setting, |(_, _, before)| before);
        self.tickets += 1;
        self.open = Some((self.tickets, scale, before));
        SizeChosen::Ask(scale, self.tickets)
    }

    /// The answer of question `ticket`: `keep` for Yes. None for an older question's answer, or
    /// once forgotten.
    pub fn answer(&mut self, ticket: usize, keep: bool) -> Option<SizeAnswer> {
        let (_, asked, before) = self.open.filter(|&(t, _, _)| t == ticket)?;
        self.open = None;
        Some(if keep { SizeAnswer::Keep(asked) } else { SizeAnswer::Back(before) })
    }

    /// A size set and saved another way (Bevel95 Settings): the open question means nothing now.
    /// True if one was open.
    pub fn forget(&mut self) -> bool {
        self.open.take().is_some()
    }
}

/// The scale chosen by entry `index` of `size_menu`.
pub fn size_at(index: usize) -> Option<Scale> {
    MENU_SCALES.get(index).copied()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paint::EntryKind;

    fn labels(m: &Menu) -> Vec<String> {
        m.entries
            .iter()
            .map(|e| match e.kind {
                EntryKind::Separator => "-".to_string(),
                EntryKind::Submenu => format!("{}>", e.label),
                _ => e.label.clone(),
            })
            .collect()
    }

    #[test]
    fn the_menu_is_windows_own_plus_one_entry() {
        // Windows 95, 98 and 2000 each had Properties last (the entries they had that Bevel95
        // does not do are left out), and Bevel95's one entry; 98 and 2000 begin with Toolbars.
        assert_eq!(labels(&menu(Era::Win95, false)), ["Bevel95>", "Properties"]);
        assert_eq!(labels(&menu(Era::Win95, true)), ["Adjust Date/Time", "-", "Bevel95>", "Properties"]);
        for era in [Era::Win98, Era::Win2000] {
            assert_eq!(labels(&menu(era, false)), ["&Toolbars>", "-", "Bevel95>", "Properties"]);
            assert_eq!(labels(&menu(era, true)), ["&Toolbars>", "-", "Adjust Date/Time", "-", "Bevel95>", "Properties"]);
            assert_eq!(entry(era, false, 0), Some(BarEntry::Toolbars));
        }
        for era in Era::ALL {
            for clock in [false, true] {
                let m = menu(era, clock);
                for (i, e) in m.entries.iter().enumerate() {
                    assert_eq!(e.kind == EntryKind::Separator, entry(era, clock, i).is_none(), "entry {i}");
                }
                let own = index_of(era, clock, BarEntry::Bevel95).unwrap();
                assert_eq!(entry(era, clock, own), Some(BarEntry::Bevel95));
                assert_eq!(own + 1, index_of(era, clock, BarEntry::Command(BarCommand::Properties)).unwrap());
                assert_eq!(entry(era, clock, 99), None);
                assert!(m.entries.iter().all(|e| e.mark.is_none()));
                // Bevel95's own entries are only in its submenu.
                for own in [BarEntry::Theme, BarEntry::Colors, BarEntry::Size, BarEntry::Command(BarCommand::Settings), BarEntry::Command(BarCommand::Exit)] {
                    assert_eq!(index_of(era, clock, own), None);
                }
            }
            assert_eq!(index_of(era, false, BarEntry::Command(BarCommand::AdjustDateTime)), None);
        }
        assert_eq!(entry(Era::Win95, true, 0), Some(BarEntry::Command(BarCommand::AdjustDateTime)));
        assert_eq!(entry(Era::Win95, true, 1), None, "then a separator");
        assert_eq!(index_of(Era::Win95, false, BarEntry::Toolbars), None, "95's bar had no toolbars");
    }

    #[test]
    fn the_toolbars_submenu_has_quick_launch_working() {
        let on = toolbars_menu(true);
        assert_eq!(labels(&on), ["&Address", "&Links", "&Desktop", "&Quick Launch", "-", "&New Toolbar..."]);
        let working: Vec<bool> = on.entries.iter().map(|e| e.choosable()).collect();
        assert_eq!(working, [false, false, false, true, false, false]);
        assert_eq!(on.entries[TOOLBARS_QUICK_LAUNCH].mark, Some(Mark::Check));
        assert_eq!(toolbars_menu(false).entries[TOOLBARS_QUICK_LAUNCH].mark, None);
        assert_eq!(toolbars_entry(TOOLBARS_QUICK_LAUNCH), Some(BarCommand::QuickLaunch));
        assert_eq!(toolbars_entry(0), None);
    }

    #[test]
    fn a_newer_version_is_the_first_entry_in_bold() {
        // Brief 125, in each look, on the bar and on the clock.
        for era in Era::ALL {
            for clock in [false, true] {
                let plain = menu_for(era, clock, false);
                assert_eq!(labels(&plain), labels(&menu(era, clock)));
                assert!(!labels(&plain).contains(&"Updated version available!".to_string()));
                let m = menu_for(era, clock, true);
                assert_eq!(m.entries[0].label, "Updated version available!", "{era:?}");
                assert!(m.entries[0].bold && m.entries[0].choosable());
                assert_eq!(m.entries[1].kind, EntryKind::Separator);
                assert_eq!(labels(&m)[2..], labels(&plain)[..], "the rest as without it");
                assert!(m.entries[2..].iter().all(|e| !e.bold));
                assert_eq!(entry_for(era, clock, true, 0), Some(BarEntry::Command(BarCommand::CheckForUpdates)));
                assert_eq!(entry_for(era, clock, true, 1), None);
                for i in 0..plain.entries.len() {
                    assert_eq!(entry_for(era, clock, true, i + 2), entry(era, clock, i), "{era:?} {i}");
                }
            }
        }
    }

    #[test]
    fn the_bevel95_submenu_holds_everything_of_ours() {
        let on = Own { desktop: true, desktop_key: true, find_key: false };
        let m = own_menu(on);
        assert_eq!(
            labels(&m),
            [
                "Bevel95 Settings",
                "Add ISOs / Adicionar ISOs...",
                "Theme>",
                "Colors>",
                "Size>",
                "Monitor Lines>",
                "Quick Search",
                "-",
                "Switch back to Windows\tCtrl+Win+T",
                "Switch to Windows desktop\tCtrl+Win+W",
                "-",
                "Restart",
                "Exit",
                "-",
                "Support Bevel95...",
                "About Bevel95"
            ]
        );
        assert_eq!(own_entry(on, 14), Some(BarEntry::Command(BarCommand::Support)), "brief 125: beside About");
        assert_eq!(own_entry(on, 1), Some(BarEntry::Command(BarCommand::AddIsos)), "the ISOs at any time, beside Settings");
        assert_eq!(BarCommand::AddIsos.code(), 34, "a new command joins the end");
        assert_eq!(BarCommand::Support.code(), 20, "a new command joins the end");
        for (i, e) in m.entries.iter().enumerate() {
            assert_eq!(e.kind == EntryKind::Separator, own_entry(on, i).is_none(), "entry {i}");
        }
        for submenu in [BarEntry::Theme, BarEntry::Colors, BarEntry::Size, BarEntry::MonitorLines] {
            let i = own_index_of(on, submenu).unwrap();
            assert_eq!(m.entries[i].kind, EntryKind::Submenu);
            assert_eq!(own_entry(on, i), Some(submenu));
        }
        // Every command the menu held before, and Quick Search.
        use BarCommand::*;
        for c in [Settings, AddIsos, Find, SwitchToWindowsTaskbar, Restart, Exit, About] {
            assert!(own_index_of(on, BarEntry::Command(c)).is_some(), "{c:?}");
        }
        assert_eq!(own_index_of(on, BarEntry::Command(Properties)), None, "Windows' own stays in the menu");
        assert_eq!(own_entry(on, 99), None);
    }

    #[test]
    fn the_desktop_entry_says_what_it_switches_to() {
        // Right after Switch back to Windows (the taskbar); the key only when the bar
        // could register it.
        let taskbar = own_index_of(Own::default(), BarEntry::Command(BarCommand::SwitchToWindowsTaskbar)).unwrap();
        for (own, label, command) in [
            (Own { desktop: true, desktop_key: true, find_key: false }, "Switch to Windows desktop\tCtrl+Win+W", BarCommand::DesktopOff),
            (Own { desktop: true, desktop_key: false, find_key: false }, "Switch to Windows desktop", BarCommand::DesktopOff),
            (Own { desktop: false, desktop_key: true, find_key: false }, "Switch to classic desktop\tCtrl+Win+W", BarCommand::DesktopOn),
            (Own { desktop: false, desktop_key: false, find_key: false }, "Switch to classic desktop", BarCommand::DesktopOn),
        ] {
            let m = own_menu(own);
            assert_eq!(m.entries[taskbar + 1].label, label);
            assert_eq!(own_entry(own, taskbar + 1), Some(BarEntry::Command(command)));
            assert_eq!(own_index_of(own, BarEntry::Command(command)), Some(taskbar + 1));
            assert_eq!(m.entries.len(), own_menu(Own::default()).entries.len(), "the entries stay where they are");
        }
        assert!(format!("\t{DESKTOP_KEY}").ends_with(&format!("+{}", DESKTOP_KEY_LETTER as char)));
        assert!(own_menu(Own { desktop: true, desktop_key: true, find_key: false }).entries.iter().any(|e| e.label.ends_with(DESKTOP_KEY)));
    }

    /// GitHub issue 12: Quick Search's entry shows the Windows key beside it, but only while the
    /// key opens Quick Search (`windows_key = find`), in the bar's and the desktop's submenus and
    /// under every bar style; the entry stays where it is and does the same.
    #[test]
    fn quick_search_shows_its_key_only_while_the_key_opens_it() {
        let find = own_index_of(Own::default(), BarEntry::Command(BarCommand::Find)).expect("there");
        for style in [crate::theme::BarStyle::Classic, crate::theme::BarStyle::Xp, crate::theme::BarStyle::Seven] {
            let on = own_menu_in(Own { find_key: true, ..Own::default() }, style);
            let off = own_menu_in(Own::default(), style);
            assert_eq!(on.entries[find].label, format!("Quick Search\t{FIND_KEY}"));
            assert_eq!(off.entries[find].label, "Quick Search");
            assert_eq!(on.entries.len(), off.entries.len());
            assert_eq!(own_entry(Own { find_key: true, ..Own::default() }, find), Some(BarEntry::Command(BarCommand::Find)));
        }
        let label = |find_key: bool| -> Vec<String> {
            crate::desktop::own_menu_with(false, find_key, false).entries.iter().filter(|e| e.label.starts_with("Quick Search")).map(|e| e.label.clone()).collect()
        };
        assert_eq!(label(true), [format!("Quick Search\t{FIND_KEY}")]);
        assert_eq!(label(false), ["Quick Search"]);
    }

    #[test]
    fn commands_survive_a_window_message() {
        for c in BarCommand::ALL {
            assert_eq!(BarCommand::from_code(c.code()), Some(c));
        }
        assert_eq!(BarCommand::from_code(99), None);
        // The codes scripts send (tools/dev/dialogcaps.ps1) stay what they were.
        assert_eq!((BarCommand::AdjustDateTime.code(), BarCommand::Settings.code()), (4, 5));
        assert_eq!(BarCommand::Find.code(), 6);
        assert_eq!((BarCommand::About.code(), BarCommand::SwitchToBevel95.code()), (13, 14));
    }

    #[test]
    fn size_menu_marks_the_current_size() {
        let m = size_menu(Scale::whole(2).with_way(crate::scale::Way::Nearest));
        let labels: Vec<&str> = m.entries.iter().map(|e| e.label.as_str()).collect();
        assert_eq!(
            labels,
            ["1", "1.25", "1.5", "1.75", "2", "2.25", "2.5", "2.75", "3", "3.25", "3.5", "3.75", "4"].map(|s| format!("{s}\u{d7}"))
        );
        let marked: Vec<usize> = (0..m.entries.len()).filter(|&i| m.entries[i].mark.is_some()).collect();
        assert_eq!(marked, [4]);
        assert_eq!(size_at(12), Some(Scale::whole(4)));
        assert_eq!(size_at(3), Some(Scale::from_quarters(7)));
        assert_eq!(size_at(13), None);
        // A quarter size in use has its bullet too.
        let m = size_menu(Scale::from_quarters(7));
        assert_eq!((0..m.entries.len()).filter(|&i| m.entries[i].mark.is_some()).collect::<Vec<_>>(), [3]);
        // The whole sizes in bold, the quarter sizes plain.
        let bold: Vec<usize> = (0..m.entries.len()).filter(|&i| m.entries[i].bold).collect();
        assert_eq!(bold, [0, 4, 8, 12]);
    }

    #[test]
    fn a_quarter_size_from_the_menu_is_kept_only_after_yes() {
        let (two, q7, q9) = (Scale::whole(2), Scale::from_quarters(7), Scale::from_quarters(9));
        // A whole size: saved at once, no question.
        let mut a = SizeAsking::default();
        assert_eq!(a.choose(Some(two), Scale::whole(3)), SizeChosen::Save(Scale::whole(3)));
        // Yes keeps it (and only then is it saved).
        let SizeChosen::Ask(s, t) = a.choose(Some(two), q7) else { panic!("a quarter size asks") };
        assert_eq!(s, q7);
        assert_eq!(a.answer(t, true), Some(SizeAnswer::Keep(q7)));
        assert_eq!(a.answer(t, false), None, "answered once");
        // No (or a closed question, which answers the same) goes back; nothing to save.
        let SizeChosen::Ask(_, t) = a.choose(Some(two), q7) else { panic!() };
        assert_eq!(a.answer(t, false), Some(SizeAnswer::Back(Some(two))));
        // From the automatic size: back to automatic.
        let SizeChosen::Ask(_, t) = a.choose(None, q7) else { panic!() };
        assert_eq!(a.answer(t, false), Some(SizeAnswer::Back(None)));
        // Asked again from another quarter size while open: the size before stays the first one,
        // and the first question's late answer does nothing.
        let SizeChosen::Ask(_, first) = a.choose(Some(two), q7) else { panic!() };
        let SizeChosen::Ask(s, second) = a.choose(Some(q7), q9) else { panic!("it asks every time") };
        assert_eq!(s, q9);
        assert_eq!(a.answer(first, false), None);
        assert_eq!(a.answer(second, false), Some(SizeAnswer::Back(Some(two))));
        // A kept quarter size, then another: asks again, back goes to the kept one.
        let SizeChosen::Ask(_, t) = a.choose(Some(q7), q9) else { panic!() };
        assert_eq!(a.answer(t, false), Some(SizeAnswer::Back(Some(q7))));
        // A size set another way while open (Bevel95 Settings, a whole size): the question is moot.
        let SizeChosen::Ask(_, t) = a.choose(Some(two), q7) else { panic!() };
        assert!(a.forget());
        assert_eq!(a.answer(t, true), None);
        let SizeChosen::Ask(_, t) = a.choose(Some(two), q7) else { panic!() };
        assert_eq!(a.choose(Some(q7), Scale::whole(1)), SizeChosen::Save(Scale::ONE));
        assert_eq!(a.answer(t, false), None);
        // Where the warning shows: the classic looks and XP at every size between whole numbers;
        // under 7 nowhere (brief 118: every size drawn by Windows 7's rule).
        use crate::theme::BarStyle;
        for q in crate::scale::MIN_QUARTERS..=crate::scale::MAX_QUARTERS {
            let s = Scale::from_quarters(q);
            assert_eq!(faithful(BarStyle::Classic, s), s.is_whole(), "{q}");
            assert_eq!(faithful(BarStyle::Xp, s), s.is_whole(), "{q}");
            assert!(faithful(BarStyle::Seven, s), "{q}");
        }
        let mut b = SizeAsking::default();
        let q7 = Scale::from_quarters(7);
        assert_eq!(b.choose_as(Some(two), q7, faithful(BarStyle::Seven, q7)), SizeChosen::Save(q7), "1.75 under 7 saved at once");
    }

    #[test]
    fn colors_menu_marks_the_colors_in_use() {
        let m = colors_menu(Depth::TwoFiftySix);
        let labels: Vec<&str> = m.entries.iter().map(|e| e.label.as_str()).collect();
        assert_eq!(labels, ["16 Colors", "256 Colors", "True Color"]);
        let marked: Vec<bool> = m.entries.iter().map(|e| e.mark.is_some()).collect();
        assert_eq!(marked, [false, true, false]);
        assert_eq!(colors_at(0), Some(Depth::Sixteen));
        assert_eq!(colors_at(1), Some(Depth::TwoFiftySix));
        assert_eq!(colors_at(2), Some(Depth::TrueColor));
        assert_eq!(colors_at(3), None);
    }

    /// Brief 102: a bullet on the setting; Light, Medium and Strong grey at 1× and between whole
    /// sizes (1.75), where the lines cannot show, the bullet kept; Off always (brief 104).
    #[test]
    fn the_monitor_lines_menu_marks_the_setting_and_greys_where_it_cannot_show() {
        for strength in Strength::ALL {
            for (scale, open) in [
                (Scale::whole(2), true),
                (Scale::whole(3), true),
                (Scale::whole(4), true),
                (Scale::whole(1), false),
                (Scale::from_quarters(7), false),
                (Scale::from_quarters(9), false),
            ] {
                let m = monitor_lines_menu(strength, scale);
                let labels: Vec<&str> = m.entries.iter().map(|e| e.label.as_str()).collect();
                assert_eq!(labels, ["Off", "Light", "Medium", "Strong"]);
                let marked: Vec<bool> = m.entries.iter().map(|e| e.mark == Some(Mark::Bullet)).collect();
                assert_eq!(marked, Strength::ALL.map(|s| s == strength), "{strength:?} at {scale}");
                let choosable: Vec<bool> = m.entries.iter().map(|e| e.choosable()).collect();
                assert_eq!(choosable, [true, open, open, open], "{strength:?} at {scale}: Off always");
            }
        }
        assert_eq!(monitor_lines_at(0), Some(Strength::Off));
        assert_eq!(monitor_lines_at(2), Some(Strength::Medium));
        assert_eq!(monitor_lines_at(4), None);
        // The submenu's entry stands under Size in the Bevel95 menu, open at every size.
        let own = Own::default();
        let size = own_index_of(own, BarEntry::Size).unwrap();
        assert_eq!(own_entry(own, size + 1), Some(BarEntry::MonitorLines));
        assert!(own_menu(own).entries[size + 1].choosable());
    }

    #[test]
    fn theme_menu_marks_the_current_look() {
        use crate::theme::BarStyle;
        let labels = |m: &Menu| m.entries.iter().map(|e| e.label.clone()).collect::<Vec<_>>();
        // Since 0.1.8 all the looks are always offered (hidden in 0.1.7 behind `later_looks`);
        // Vista since 2026-12-09 (`theme::VISTA_OFFERED`), between XP and 7; Windows 3.1 since
        // 2026-12-10 (`theme::WIN31_OFFERED`), first, before 95.
        const { assert!(crate::theme::VISTA_OFFERED, "without Vista this menu has fewer entries: update this test and its golden pictures") };
        const { assert!(crate::theme::WIN31_OFFERED, "without Windows 3.1 this menu has six entries: update this test and its golden pictures") };
        assert_eq!(labels(&theme_menu(Era::Win2000, BarStyle::Xp)).len(), 7);
        assert_eq!(labels(&theme_menu(Era::Win2000, BarStyle::Seven)).len(), 7);
        let m = theme_menu(Era::Win98, BarStyle::Classic);
        assert_eq!(labels(&m), ["Windows 3.1", "Windows 95", "Windows 98", "Windows 2000", "Windows XP", "Windows Vista", "Windows 7"]);
        let marked: Vec<bool> = m.entries.iter().map(|e| e.mark.is_some()).collect();
        assert_eq!(marked, [false, false, true, false, false, false, false]);
        assert_eq!(theme_at(0), Some((Era::Win95, BarStyle::Win31)));
        assert_eq!(theme_at(1), Some((Era::Win95, BarStyle::Classic)));
        assert_eq!(theme_at(3), Some((Era::Win2000, BarStyle::Classic)));
        // Brief 112: Windows XP is the 2000 look with XP's bar; marked only under the XP style.
        assert_eq!(theme_at(4), Some((Era::Win2000, BarStyle::Xp)));
        // Vista between XP and 7, as they came.
        assert_eq!(theme_at(5), Some((Era::Win2000, BarStyle::Vista)));
        // Brief 114: Windows 7 after it.
        assert_eq!(theme_at(6), Some((Era::Win2000, BarStyle::Seven)));
        assert_eq!(theme_at(7), None);
        let xp = theme_menu(Era::Win2000, BarStyle::Xp);
        assert_eq!(xp.entries.iter().map(|e| e.mark.is_some()).collect::<Vec<_>>(), [false, false, false, false, true, false, false]);
        let vista = theme_menu(Era::Win2000, BarStyle::Vista);
        assert_eq!(vista.entries.iter().map(|e| e.mark.is_some()).collect::<Vec<_>>(), [false, false, false, false, false, true, false]);
        let seven = theme_menu(Era::Win2000, BarStyle::Seven);
        assert_eq!(seven.entries.iter().map(|e| e.mark.is_some()).collect::<Vec<_>>(), [false, false, false, false, false, false, true]);
        // Under 3.1 its entry is marked, whatever era settings.txt has beside it (the style runs over 95).
        for era in Era::ALL {
            let w31 = theme_menu(era, BarStyle::Win31);
            assert_eq!(w31.entries.iter().map(|e| e.mark.is_some()).collect::<Vec<_>>(), [true, false, false, false, false, false, false], "{era:?}");
        }
        // Every look has a code a message names it by, the five old places kept, Vista after them.
        for (code, look) in [(0, (Era::Win95, BarStyle::Classic)), (3, (Era::Win2000, BarStyle::Xp)), (4, (Era::Win2000, BarStyle::Seven)), (5, (Era::Win2000, BarStyle::Vista))] {
            assert_eq!(crate::theme::look_code(look.0, look.1), code);
            assert_eq!(crate::theme::look_of_code(code), Some(look));
        }
        assert_eq!(crate::theme::look_code(Era::Win95, BarStyle::Vista), 5, "a later style counts over 2000");
        // Windows 3.1 (2026-12-10) after Vista, over 95 whatever the era says.
        assert_eq!(crate::theme::look_of_code(6), Some((Era::Win95, BarStyle::Win31)));
        assert_eq!(crate::theme::look_code(Era::Win2000, BarStyle::Win31), 6);
        assert_eq!(crate::theme::look_of_code(7), None);
    }

    /// The review of brief 114, finding 5: every route to the classic desktop and to Quick
    /// Launch's switches is refused under 7, Quick Search's entries among them; the desktop's are
    /// live under XP since its desktop (2026-11-29), Quick Launch's since XP's own band.
    #[test]
    fn switches_that_show_nothing_under_xp_and_7() {
        use crate::theme::BarStyle;
        let refused = |style| -> Vec<BarCommand> { BarCommand::ALL.iter().copied().filter(|c| c.shows_nothing_under(style).is_some()).collect() };
        assert_eq!(refused(BarStyle::Seven), [BarCommand::QuickLaunch, BarCommand::QuickLaunchClose]);
        assert!(refused(BarStyle::Vista).is_empty(), "Vista has its desktop and its Quick Launch");
        assert!(refused(BarStyle::Xp).is_empty(), "XP has its desktop and its Quick Launch");
        assert!(refused(BarStyle::Classic).is_empty());
        let quick_refused: Vec<BarCommand> = crate::quick::commands()
            .iter()
            .filter_map(|e| match e.action {
                crate::quick::Action::Bar(c) if c.shows_nothing_under(BarStyle::Seven).is_some() => Some(c),
                _ => None,
            })
            .collect();
        assert!(!quick_refused.contains(&BarCommand::DesktopOn), "7 has its desktop now: {quick_refused:?}");
        // And greyed in the menus: Colors under XP and 7, the desktop's entry under 7 only.
        for desktop in [false, true] {
            let own = Own { desktop, desktop_key: true, find_key: false };
            let greyed = |style: BarStyle| -> Vec<String> {
                own_menu_in(own, style).entries.iter().filter(|e| e.disabled).map(|e| e.label.clone()).collect()
            };
            assert!(greyed(BarStyle::Classic).is_empty());
            let under = greyed(BarStyle::Seven);
            assert_eq!(under, ["Colors"], "the desktop's entry is live under 7 since its desktop");
            assert_eq!(greyed(BarStyle::Xp), ["Colors"]);
        }
        assert!(!toolbars_menu_in(true, BarStyle::Classic).entries[TOOLBARS_QUICK_LAUNCH].disabled);
        assert!(!toolbars_menu_in(false, BarStyle::Xp).entries[TOOLBARS_QUICK_LAUNCH].disabled, "XP switches its own band");
        assert!(toolbars_menu_in(true, BarStyle::Seven).entries.iter().all(|e| !e.choosable()), "7's own list, none built");
    }

    /// Windows 7's own menus (its explorer.exe.mui, menus 205, 211 and 213; the captures of
    /// 2026-12-08 on Windows 7 Ultimate SP1): the bar's, the clock's with its two entries, Undo
    /// after an arrangement, Show open windows while every window is minimized, Lock the taskbar
    /// ticked and grayed, Bevel95's entry above Properties.
    #[test]
    fn windows_7s_menus_are_its_own() {
        let bar = menu_in(Era::Win2000, false, false, Some(Seven::default()));
        assert_eq!(
            labels(&bar),
            [
                "&Toolbars>", "-", "Casca&de windows", "Show windows s&tacked", "Show windows s&ide by side", "&Show the desktop", "-",
                "Start Tas&k Manager", "-", "&Lock the taskbar", "Bevel95>", "P&roperties"
            ]
        );
        let lock = &bar.entries[9];
        assert!(lock.mark == Some(Mark::Check) && lock.disabled);
        assert_eq!(bar.entries.iter().filter(|e| e.disabled).count(), 1);
        let seven = Some(Seven { undo: Some(Arrange::Stacked), desktop_shown: true });
        let clock = menu_in(Era::Win2000, true, false, seven);
        assert_eq!(labels(&clock)[2..5], ["&Adjust date/time", "&Customize notification icons", "-"]);
        assert_eq!(labels(&clock)[8..10], ["&Show open windows", "&Undo Show stacked"]);
        let command = |clock, seven, i| entry_in(Era::Win2000, clock, false, seven, i);
        assert_eq!(command(true, seven, 3), Some(BarEntry::Command(BarCommand::CustomizeIcons)));
        assert_eq!(command(true, seven, 9), Some(BarEntry::Command(BarCommand::UndoArrange)));
        assert_eq!(command(false, Some(Seven::default()), 0), Some(BarEntry::Toolbars));
        assert_eq!(command(false, Some(Seven::default()), 10), Some(BarEntry::Bevel95));
        assert_eq!(command(false, Some(Seven::default()), 11), Some(BarEntry::Command(BarCommand::Properties)));
        assert_eq!(command(false, None, 0), entry(Era::Win2000, false, 0), "the classic menu without it");
        let newer = menu_in(Era::Win2000, false, true, Some(Seven::default()));
        assert!(newer.entries[0].bold && labels(&newer)[2..] == labels(&bar)[..]);
        assert_eq!(labels(&seven_orb_menu()), ["P&roperties", "O&pen Windows Explorer"]);
        assert_eq!(seven_orb_entry(1), Some(BarCommand::OpenWindowsExplorer));
        let show = seven_show_desktop_menu(true, true);
        assert!(show.entries[0].bold && !show.entries[1].disabled && show.entries[1].mark.is_some());
        assert!(seven_show_desktop_menu(false, true).entries[1].disabled && seven_show_desktop_menu(true, false).entries[1].mark.is_none());
        assert_eq!(seven_show_desktop_entry(0), Some(BarCommand::ShowDesktop));
        assert_eq!(seven_show_desktop_entry(1), Some(BarCommand::PeekAtDesktop));
        assert_eq!(seven_show_desktop_entry(2), None);
        for c in BarCommand::ALL {
            assert_eq!(BarCommand::from_code(c.code()), Some(c));
        }
    }
}
