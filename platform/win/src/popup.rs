//! Menus as windows, painted by `bevel_core` in the classic style: the Start menu and the
//! menus that cascade from it, the bar's right-click menu (with its Theme and Size submenus),
//! the list of an app's windows, a task button's right-click menu, and the desktop's.
//!
//! Open menus form a stack: the first ("root") menu takes the focus, so Esc, the arrow keys
//! and access keys work and a click anywhere else closes everything, as Windows' own menus
//! do. Submenus open beside their entry (after a short hover, or at once on a click, the
//! Right arrow or an access key) and never take the focus themselves; keys always act on
//! the deepest menu.

use std::ptr::{null, null_mut};
use std::sync::atomic::Ordering;
use std::time::Instant;

use bevel_core::bar_menu::{self, BarCommand, BarEntry};
use bevel_core::fb::{Framebuffer, Icon, Rect};
use bevel_core::icons;
use bevel_core::layout::{place_popup, place_start_menu};
use bevel_core::paint::{self, EntryKind, Long, Menu, MenuEntry, MenuLayout, MenuStyle, Strip};
use bevel_core::start::LongKind;
use bevel_core::programs::{Entry, Folder, Item};
use bevel_core::scale::Scale;
use bevel_core::start::{self, DocumentsEntry, StartEntry};
use bevel_core::text::{escape_access_keys, split_access_key};
use bevel_core::theme::Era;
use bevel_core::volume;
use bevel_core::window_menu::{self, GroupCommand, WindowCommand};
use bevel_winkit::perf;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, CreateRectRgn, EndPaint, InvalidateRect, PAINTSTRUCT, SetWindowRgn, UpdateWindow,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::WM_MOUSELEAVE;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VK_DOWN, VK_ESCAPE, VK_LEFT, VK_RETURN, VK_RIGHT,
    VK_BACK, VK_SHIFT, VK_UP,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetForegroundWindow, IsWindow, KillTimer, MA_NOACTIVATE,
    PostMessageW, SW_SHOW, SW_SHOWNA, SetTimer, ShowWindow, WA_INACTIVE, WM_ACTIVATE, WM_CHAR,
    WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_PAINT, WM_TIMER, WS_EX_NOACTIVATE,
    WS_EX_LAYERED, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

use crate::bar::{BAR_HWND, WM_BAR_COLORS, WM_BAR_COMMAND, WM_BAR_SIZE, WM_BAR_THEME, WM_START_ACTION, with_app};
use crate::log::{log, log_win32};
use crate::util::{blit, point, rect_h, rect_w, take_focus, wide};
use crate::{start_menu, window_list};

pub const MENU_CLASS: &str = "Bevel95Menu";

/// Hovering a submenu entry this long opens it (Windows' default menu show delay is 400).
const HOVER_MS: u32 = 300;
/// XP's Start menu and its fold-outs (2026-12-09): the XP Reference PC's MenuShowDelay, 400 (read
/// there; the emulated PC took 1.1 to 1.4 s to show the first pixel of a fold-out, fading it in
/// over about 0.4 s: its slowness, PROVISIONAL).
const XP_HOVER_MS: u32 = 400;
const HOVER_TIMER: usize = 1;
/// A scrolling menu steps while the pointer rests on one of its strips (`paint::scroll_pace`).
const SCROLL_TIMER: usize = 2;
/// 7's Start menu cross-fades between the programs and All Programs (`Popup::fade`).
const FADE_TIMER: usize = 3;
/// A layered menu (XP's and 7's Start menus, brief 125) presents its picture again: posted to the
/// menu's own window by `repaint` (Windows sends a layered window no WM_PAINT), so the picture
/// shows the menu as it stands once the change being handled is complete. Private to the menu
/// window's class.
const WM_MENU_PRESENT: u32 = windows_sys::Win32::UI::WindowsAndMessaging::WM_APP + 1;
/// 7's Start menu's glass was read on the glass's thread (`seven_glass_read`). It only paints, as
/// `WM_MENU_PRESENT`. (`start_search::WM_SEARCH_FILES` is `WM_APP + 2`.)
const WM_MENU_GLASS: u32 = windows_sys::Win32::UI::WindowsAndMessaging::WM_APP + 3;

/// What a menu is for, which decides what choosing an entry does.
#[derive(Clone, Debug)]
pub enum Kind {
    /// The bar's right-click menu: entries are `bar_menu` entries (first: right-clicked on the
    /// clock, so it starts with Adjust Date/Time; second: a newer version was known when it
    /// opened, so it starts with "Updated version available!", brief 125; third: under the 7
    /// style, Windows 7's menu as it was when it opened, `bar_menu::menu_in`).
    BarMenu(bool, bool, Option<bar_menu::Seven>),
    /// Its Bevel95 submenu: entries are `bar_menu::own_entry` ones.
    BarOwn(bar_menu::Own),
    /// The Theme submenu: entry i is the look `bar_menu::theme_at(i)`.
    Theme,
    /// The Colors submenu: entry i is `bar_menu::colors_at(i)`.
    Colors,
    /// The Size submenu: entry i is size `bar_menu::size_at(i)`.
    Size,
    /// The Monitor Lines submenu (the bar's and the desktop's Bevel95 menus): entry i is
    /// `bar_menu::monitor_lines_at(i)`.
    MonitorLines,
    /// An app's windows: entry i brings window i to the front.
    Windows(Vec<u64>),
    /// A task button's right-click menu for its one window: entries are `window_menu` ones.
    WindowMenu(u64),
    /// Windows 3.1's system menu on a minimized window's icon (2026-12-10): `window_menu`'s
    /// entries, then Switch To...; with the window remembered whole (`win31::target_of`): a command
    /// for a window that is no longer the same does nothing (the review's finding 10).
    Win31System(u64, Option<bevel_core::win31::session::Target>),
    /// A task button's right-click menu for its several windows: `window_menu` group entries.
    GroupMenu(Vec<u64>),
    /// The Start menu: entry i is `start::entry_at(era, i)`.
    Start,
    /// Windows XP's Start menu (brief 112): entry i is `xp_start::item_at(menu, i)`; the pinned
    /// programs' and the often-used ones' targets, in the menu's order.
    XpStart(Vec<String>, Vec<String>),
    /// Windows 7's Start menu (brief 114): entry i is `seven_start::item_at(menu, i)`; the
    /// often-used programs' targets, in the menu's order.
    SevenStart(Vec<String>),
    /// Vista's power menu (its Start menu's arrow button): entry i is `seven_start::vista_power_at(i)`.
    VistaPower,
    /// A folder of the Programs or Favorites menus, by entry indices from that menu down.
    Folder(Tree, Vec<usize>),
    /// Your recently opened documents.
    Documents(Vec<Item>),
    /// XP's My Recent Documents (2026-12-09): entry i is document i (no "My Documents" row).
    XpDocuments(Vec<Item>),
    /// Settings, or Find (Search): entry i opens `start::fixed_target(entry, era, i)`.
    Fixed(StartEntry),
    /// The speaker's right-click menu: Open Volume Controls, Adjust Audio Properties.
    Speaker,
    /// Under the 7 style, Windows 7's own menus: the speaker's (`volume::seven_speaker_menu`),
    /// the network icon's (`status::seven_network_menu`), the Start orb's and Show desktop's
    /// (`bar_menu::seven_orb_menu`, `seven_show_desktop_menu`).
    SevenSpeaker,
    SevenNetwork,
    SevenOrb,
    SevenShowDesktop,
    /// The network icon's menu (`status::network_menu`) and the battery icon's.
    Network,
    Power,
    /// The right-click menu of Bevel95's desktop: entry i is `bevel_core::desktop::entry_at(era, i)`.
    Desktop,
    /// Its Arrange Icons, New and Bevel95 submenus.
    DesktopArrange,
    DesktopNew,
    /// The Vista/7 desktop menu's View and Sort by submenus.
    DesktopView,
    DesktopSort,
    /// The desktop's Bevel95 submenu (true: it starts with "Updated version available!").
    DesktopOwn(bool),
    /// The menu on the selected desktop icons, of these kinds: entry i is
    /// `bevel_core::desktop::desktop_item_at_offering(kinds, offer, i)`, carried out on the icons of
    /// the ticket (`desktop::targets_of`), the selection when the menu opened; the offer of Run as
    /// administrator as it was found when the menu opened (GitHub issue 51).
    DesktopItem(Vec<bevel_core::desktop::ItemKind>, u32, bevel_core::elevate::Offer),
    /// Bevel95's own icon's menu in Windows' notification area: entry i is
    /// `bevel_core::tray_icon::command_at(i)`.
    OwnIcon,
    /// The Toolbars submenu (98 and 2000): entry i is `bar_menu::toolbars_entry(i)`.
    Toolbars,
    /// The Quick Launch band's own menu: entry i is `quick_launch::band_entry(era, i)`.
    Band,
    /// The menu on a Quick Launch icon, by what the icon is (and whether it is the person's
    /// shortcut): entry i is `quick_launch::icon_entry(shortcut, i)`.
    QuickItem(crate::quick_launch::Target, bool),
    /// Windows 2000's list of the Quick Launch icons left out (its "»"): entry i starts the icon
    /// `targets[i]`, by what it is, and only while it is still on the band.
    QuickList(Vec<crate::quick_launch::Target>),
    /// A live test's long menu (`open_test_long_menu`), by its folders' indices from the top: its
    /// entries start nothing.
    Test(Vec<usize>),
    /// Windows 7's language menu (`open_language_menu`): entry i switches the window that was in
    /// front at the press to language `languages[i]` (a keyboard layout).
    Language(u64, Vec<isize>),
}

/// The folder trees that cascade from the Start menu (`App::start_tree`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tree {
    Programs,
    /// Windows 98's Favorites.
    Favorites,
}

/// An open menu (one level of the stack).
pub struct Popup {
    hwnd: HWND,
    kind: Kind,
    menu: Menu,
    style: MenuStyle,
    /// Where its entries are, at 1×.
    layout: MenuLayout,
    /// Where the window is, in screen pixels.
    rect: Rect,
    /// For a submenu: the entry of the menu below it that opened it.
    parent_entry: Option<usize>,
    /// For the root menu: the window that had the focus before (to give it back).
    previous: HWND,
    /// WM_MOUSELEAVE tracking is armed.
    tracking: bool,
    /// XP's and 7's Start menus above size 1: the program pictures drawn at their final size over
    /// the enlarged menu (1x box, true picture; `start_finals`).
    finals: Vec<(Rect, bevel_core::fb::Icon)>,
    /// XP's and 7's Start menus (brief 125): a layered window whose rounded corners let what is
    /// behind it show (`layered`), and each pixel's see-through share, made at its first showing
    /// (`present`; the corners never change while it shows).
    layered: bool,
    coverage: Vec<u8>,
    /// A layered menu's change waits to be presented (`repaint`, `WM_MENU_PRESENT`).
    pending: bool,
    /// Kept on this opening so closing before the first paint drops the measurement.
    first_frame: FirstFrame,
    /// 7's Start menu under Aero: the glass behind its window's glass part (`seven_glass`, read as
    /// it opens) and its monitor.
    aero: Option<(Framebuffer, Rect)>,
    /// 7's Start menu switching to or from All Programs: the picture it showed (and its coverage)
    /// fading into the new one since then (`seven_start::switch_fade`).
    fade: Option<(Framebuffer, Vec<u8>, std::time::Instant)>,
}

/// A layered Start menu is painted before ShowWindow. A classic one may get WM_PAINT
/// during or after ShowWindow. Count the first frame once both have completed.
#[derive(Default)]
struct FirstFrame {
    input: Option<Instant>,
    painted: bool,
    shown: bool,
}

#[derive(Clone, Copy)]
enum FrameEvent {
    Painted,
    Shown,
}

impl FirstFrame {
    fn mark(&mut self, event: FrameEvent) -> Option<Instant> {
        match event {
            FrameEvent::Painted => self.painted = true,
            FrameEvent::Shown => self.shown = true,
        }
        if self.painted && self.shown { self.input.take() } else { None }
    }
}

fn mark_first_frame(hwnd: HWND, event: FrameEvent) {
    if !perf::enabled() {
        return;
    }
    let input = with_app(|app| {
        let root = app.menus.first_mut().filter(|p| p.hwnd == hwnd)?;
        root.first_frame.mark(event)
    })
    .flatten();
    if let Some(input) = input {
        perf::record(perf::Metric::StartOpen, input.elapsed());
    }
}

impl Popup {
    pub fn is_start(&self) -> bool {
        matches!(self.kind, Kind::Start | Kind::XpStart(..) | Kind::SevenStart(..))
    }

    /// Windows 2000's Quick Launch list (its "»" is drawn pushed in while it is open).
    pub fn is_quick_list(&self) -> bool {
        matches!(self.kind, Kind::QuickList(_))
    }

    /// A menu whose opening changes how the bar looks (the Start button, the "»"): the bar is
    /// painted again when it closes.
    fn shows_on_bar(&self) -> bool {
        self.is_start() || self.is_quick_list()
    }
}

/// Where a root menu opens.
enum At {
    /// At a clicked point (flipping up/left when there is no room), like TrackPopupMenu.
    Point(i32, i32),
    /// The speaker's menu, for a click at a point: where that look's Windows opens it.
    Speaker(Era, i32, i32),
    /// A task button's list of windows, from the button's top-left corner (screen pixels): as
    /// `Point`, within the room above the bar (brief 94).
    TaskButton(i32, i32),
    /// The Start menu, on top of the Start button (screen pixels).
    StartButton(Rect),
    /// Upward from a point (Bevel95's icon on Windows' taskbar: `tray_icon::place_menu`).
    Above(i32, i32),
    /// Windows 2000's Quick Launch list, above its "»" (screen pixels: `quick_launch::place_list`).
    Chevron(Rect),
    /// Windows 7's list of a stack's windows: on the bar, centred over the slot (screen pixels;
    /// brief 120, the owner's capture at 100%).
    SevenSlot(Rect),
}

/// Opens the bar's right-click menu for a click at screen point (x, y); `clock`: the click was
/// on the clock.
pub fn open(bar: HWND, x: i32, y: i32, clock: bool) {
    let show_keys = with_app(|app| app.era.always_shows_keys()).unwrap_or(true);
    let era = with_app(|app| app.era).unwrap_or_default();
    // A newer version known (brief 125): its entry first, in bold. The menu keeps what it was
    // opened with, so a check answering meanwhile never shifts what an entry does.
    let newer = crate::update_check::newer().is_some();
    // Windows 7's own entries under Aero only (Windows 7 Basic: main's bar menu).
    let seven = with_app(|app| {
        crate::aero_only::seven_bar_menu(app.aero_glass()).then(|| {
            let windows: Vec<u64> = app.groups.iter().flat_map(|g| g.windows.iter().copied()).collect();
            bar_menu::Seven { undo: window_list::arranged(), desktop_shown: window_list::all_minimized(&windows) }
        })
    })
    .flatten();
    let menu = Menu { show_keys, ..bar_menu::menu_in(era, clock, newer, seven) };
    open_root(bar, Kind::BarMenu(clock, newer, seven), menu, MenuStyle::Popup, At::Point(x, y));
}

/// Under the 7 style: opens the Start orb's (`orb`) or Show desktop's right-click menu for a click
/// at screen point (x, y).
pub fn open_seven_menu(bar: HWND, orb: bool, x: i32, y: i32) {
    let (kind, menu) =
        if orb {
            (Kind::SevenOrb, bar_menu::seven_orb_menu())
        } else {
            let (aero, peek) = with_app(|app| (app.aero_glass(), app.seven_peek)).unwrap_or((false, false));
            (Kind::SevenShowDesktop, bar_menu::seven_show_desktop_menu(aero, peek))
        };
    open_root(bar, kind, menu, MenuStyle::Popup, At::Point(x, y));
}

/// Opens the Quick Launch band's own menu for a right-click on its grips, lines or gaps at screen
/// point (x, y).
pub fn open_band_menu(bar: HWND, x: i32, y: i32) {
    let Some(era) = with_app(|app| app.era) else {
        return;
    };
    let menu = Menu { show_keys: era.always_shows_keys(), ..bevel_core::quick_launch::band_menu(era) };
    open_root(bar, Kind::Band, menu, MenuStyle::Popup, At::Point(x, y));
}

/// Opens the menu on Quick Launch icon `index` (its place on the band) for a right-click at screen
/// point (x, y).
pub fn open_quick_item_menu(bar: HWND, index: usize, x: i32, y: i32) {
    let Some((era, target)) = with_app(|app| Some((app.era, app.ql.target(index)?))).flatten() else {
        return;
    };
    let shortcut = matches!(target, crate::quick_launch::Target::File(_));
    let menu = Menu { show_keys: era.always_shows_keys(), ..bevel_core::quick_launch::icon_menu(shortcut) };
    open_root(bar, Kind::QuickItem(target, shortcut), menu, MenuStyle::Popup, At::Point(x, y));
}

/// Opens Windows 2000's list of the Quick Launch icons left out, above the band's "»" (a press on
/// it; brief 70). `all`: every icon of the band instead (only for the leak check of
/// `bar::WM_QUICK_LAUNCH`, which opens the list also where nothing is left out; it starts nothing).
pub fn open_quick_list(bar: HWND, all: bool) {
    let Some((targets, menu, at)) = with_app(|app| {
        let band = app.quick_band()?;
        let rows: Vec<usize> = if all { (0..app.ql.items.len()).collect() } else { band.hidden.clone() };
        if rows.is_empty() {
            return None;
        }
        // Where the list opens: above the "»" (or, for the leak check without one, the band's end).
        let at = app.on_screen(band.chevron.unwrap_or(Rect::new(band.end_line, band.rect.y, 1, band.rect.h)));
        let pictures = app.ql.band(app.band_look(), false).icons;
        let name = |i: usize| app.ql.tooltip(app.band_look(), i).map(|t| t.lines().next().unwrap_or_default().to_string()).unwrap_or_default();
        // One list of (name, picture, target): a row whose icon has no target any more (the folder
        // shrank before the next paint) is left out whole, so no row can stand for another icon.
        let rows: Vec<(String, Option<Icon>, _)> =
            rows.iter().filter_map(|&i| Some((name(i), pictures.get(i).cloned().flatten(), app.ql.target(i)?))).collect();
        if rows.is_empty() {
            return None;
        }
        let (entries, targets): (Vec<_>, Vec<_>) = rows.into_iter().map(|(n, p, t)| ((n, p), t)).unzip();
        let all_names: Vec<String> = (0..app.ql.items.len()).map(name).collect();
        Some((targets, bevel_core::quick_launch::list_menu(entries, &all_names), at))
    })
    .flatten() else {
        return;
    };
    open_root(bar, Kind::QuickList(targets), menu, MenuStyle::Cascade, At::Chevron(at));
}

/// Whether Windows 2000's Quick Launch list is open.
pub fn quick_list_open() -> bool {
    with_app(|app| app.menus.first().is_some_and(Popup::is_quick_list)).unwrap_or(false)
}

/// Opens Windows 7's language menu for a press at screen point (x, y) on the language button: the
/// input languages' keyboard layouts, the one of `front` (the window in front at the press)
/// checked.
pub fn open_language_menu(bar: HWND, front: u64, x: i32, y: i32) {
    let languages = crate::language::layouts();
    let current = crate::language::current();
    let entries = languages
        .iter()
        .map(|&hkl| MenuEntry {
            mark: (hkl == current).then_some(paint::Mark::Check),
            ..MenuEntry::item(&escape_access_keys(&crate::language::menu_name(hkl, &languages)), None)
        })
        .collect();
    open_root(bar, Kind::Language(front, languages), Menu::new(entries), MenuStyle::Popup, At::Point(x, y));
}

/// Whether Windows 7's language menu is open (a press on its button then only closes it).
pub fn language_open() -> bool {
    with_app(|app| app.menus.first().is_some_and(|p| matches!(p.kind, Kind::Language(..)))).unwrap_or(false)
}

/// Opens the list of windows of task button `index`, above the button.
pub fn open_window_list(bar: HWND, index: usize) {
    let Some((windows, menu, at)) = with_app(|app| {
        let group = app.groups.get(index)?;
        let entries = group
            .windows
            .iter()
            .filter_map(|id| app.windows.iter().find(|w| w.id == *id))
            .map(|w| MenuEntry::item(&escape_access_keys(&w.title), app.window_icon(w.id)))
            .collect();
        // Under the 7 style the list stands on the bar, centred over the slot (brief 120).
        let at = match app.seven_menu_dpi().and(app.button_rect(index)) {
            Some(slot) => At::SevenSlot(slot),
            None => {
                let (x, y) = app.button_position(index)?;
                At::TaskButton(x, y)
            }
        };
        Some((group.windows.clone(), Menu::new(entries), at))
    })
    .flatten() else {
        return;
    };
    open_root(bar, Kind::Windows(windows), menu, MenuStyle::Cascade, at);
}

/// Switch To... in 3.1's system menu (after the window menu's seven and a separator).
const WIN31_SWITCH_TO: usize = 8;

/// Windows 3.1's system menu of a minimized window's icon on the desktop (capture 34): Restore,
/// Move, Size, Minimize, Maximize (grayed as Windows' own rule says for that window), Close, Switch
/// To...; opened above the icon whose picture's top left is at (x, y) (screen pixels), its first
/// entry chosen, as 3.1 opened it at a click.
pub fn open_win31_system_menu(bar: HWND, window: u64, x: i32, y: i32) {
    let mut menu = window_menu::menu(bevel_core::theme::Era::Win95, window_list::window_state(window as HWND));
    for (i, e) in menu.entries.iter_mut().enumerate() {
        e.bold = false;
        // An icon's Move and Size are grayed (capture 34): a window parked off the screen is never
        // moved or sized from here (the review's finding 12b).
        if matches!(window_menu::command_at(i), Some(window_menu::WindowCommand::Move | window_menu::WindowCommand::Size)) {
            e.disabled = true;
        }
    }
    menu.entries.push(MenuEntry::separator());
    menu.entries.push(MenuEntry::item("S&witch To...\tCtrl+Esc", None));
    menu.show_keys = true;
    menu.hover = Some(0);
    let target = crate::win31::target_of(window);
    open_root(bar, Kind::Win31System(window, target), menu, MenuStyle::Win31, At::Above(x, y));
}

/// Opens the right-click menu of task button `index` at screen point (x, y): its window's
/// own menu, or the group menu for a button with several windows.
pub fn open_task_menu(bar: HWND, index: usize, x: i32, y: i32) {
    let Some((windows, era)) = with_app(|app| Some((app.groups.get(index)?.windows.clone(), app.era))).flatten() else {
        return;
    };
    let show_keys = era.always_shows_keys();
    let (kind, menu) = match windows.as_slice() {
        [] => return,
        // Asking the window for its state talks to it, so it happens outside the app state.
        [only] => (Kind::WindowMenu(*only), window_menu::menu(era, window_list::window_state(*only as HWND))),
        _ => (Kind::GroupMenu(windows), window_menu::group_menu()),
    };
    open_root(bar, kind, Menu { show_keys, ..menu }, MenuStyle::Popup, At::Point(x, y));
}

/// Opens the speaker's right-click menu for a click at screen point (x, y).
pub fn open_speaker_menu(bar: HWND, x: i32, y: i32) {
    let Some((era, aero)) = with_app(|app| (app.era, app.aero_glass())) else {
        return;
    };
    // Windows 7's own speaker menu under Aero only (Windows 7 Basic: main's).
    if crate::aero_only::seven_speaker_and_network(aero) {
        open_root(bar, Kind::SevenSpeaker, volume::seven_speaker_menu(), MenuStyle::Popup, At::Point(x, y));
        return;
    }
    let menu = volume::speaker_menu(era.always_shows_keys());
    open_root(bar, Kind::Speaker, menu, MenuStyle::Popup, At::Speaker(era, x, y));
}

/// Opens the network icon's (`network`) or the battery icon's right-click menu for a click at
/// screen point (x, y). The battery's opens where that look's speaker menu does (the same
/// program drew both: SYSTRAY.EXE, 2000's STOBJECT.DLL); the network's at the pointer.
pub fn open_status_menu(bar: HWND, network: bool, x: i32, y: i32) {
    let Some((era, aero)) = with_app(|app| (app.era, app.aero_glass())) else {
        return;
    };
    // Windows 7's own network menu under Aero only (Windows 7 Basic: main's).
    if network && crate::aero_only::seven_speaker_and_network(aero) {
        open_root(bar, Kind::SevenNetwork, bevel_core::status::seven_network_menu(), MenuStyle::Popup, At::Point(x, y));
        return;
    }
    let keys = era.always_shows_keys();
    if network {
        open_root(bar, Kind::Network, bevel_core::status::network_menu(era, keys), MenuStyle::Popup, At::Point(x, y));
    } else {
        open_root(bar, Kind::Power, bevel_core::status::power_menu(era, keys), MenuStyle::Popup, At::Speaker(era, x, y));
    }
}

/// The desktop menu that is open holds Undo (its entries after it moved one down).
static DESKTOP_UNDO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Opens the right-click menu of Bevel95's desktop for a click at screen point (x, y).
pub fn open_desktop_menu(bar: HWND, x: i32, y: i32) {
    let Some((era, style)) = with_app(|app| (app.era, app.bar_style)) else {
        return;
    };
    let can_paste = crate::file_ops::clipboard_has_files();
    // Undo shows while there is something to take back (the list the folder windows share).
    let undo = bevel_winkit::undo::last();
    DESKTOP_UNDO.store(undo.is_some(), std::sync::atomic::Ordering::SeqCst);
    // Vista's and 7's own desktop menu under their styles (2026-12-16).
    let menu = if style.is_seven_like() {
        bevel_core::desktop::menu_later_with_undo(style, can_paste, undo.as_ref())
    } else {
        Menu { show_keys: era.always_shows_keys(), ..bevel_core::desktop::menu_with_undo(era, can_paste, undo.as_ref()) }
    };
    open_root(bar, Kind::Desktop, menu, MenuStyle::Popup, At::Point(x, y));
}

/// Opens the menu on the selected desktop icons (`desktop::targets_of(ticket)`) for a click at
/// screen point (x, y).
pub fn open_desktop_item_menu(bar: HWND, x: i32, y: i32, ticket: u32) {
    let Some((era, style)) = with_app(|app| (app.era, app.bar_style)) else {
        return;
    };
    let targets = crate::desktop::targets_of(ticket);
    let kinds: Vec<_> = targets.iter().map(|t| t.kind).collect();
    if kinds.is_empty() {
        return;
    }
    // Today's Windows' Run as administrator (and with Shift Run as different user) on one program
    // file or a shortcut to one (GitHub issue 51; a shortcut read within `elevate::MENU_PATIENCE`).
    let chosen: Vec<(String, bevel_core::desktop::ItemKind)> = targets.into_iter().map(|t| (t.id, t.kind)).collect();
    let offer = bevel_winkit::elevate::offer_for(&chosen);
    let menu = if style.is_seven_like() {
        bevel_core::desktop::later_item_menu_offering(&kinds, crate::desktop::recycle_full(), offer)
    } else {
        Menu { show_keys: era.always_shows_keys(), ..bevel_core::desktop::desktop_item_menu_offering(era, &kinds, crate::desktop::recycle_full(), offer) }
    };
    open_root(bar, Kind::DesktopItem(kinds, ticket, offer), menu, MenuStyle::Popup, At::Point(x, y));
}

/// Opens the menu of Bevel95's own icon in Windows' notification area for a right click at
/// screen point (x, y), upward from it.
pub fn open_own_icon_menu(bar: HWND, x: i32, y: i32) {
    let Some(era) = with_app(|app| app.era) else {
        return;
    };
    let menu = Menu { show_keys: era.always_shows_keys(), ..bevel_core::tray_icon::menu() };
    open_root(bar, Kind::OwnIcon, menu, MenuStyle::Popup, At::Above(x, y));
}

/// Whether the Start menu is open (the Start button is then drawn pressed).
pub fn start_open() -> bool {
    with_app(|app| app.menus.first().is_some_and(Popup::is_start)).unwrap_or(false)
}

/// The windows of the task button whose list is open, if one is.
pub fn window_list_open() -> Option<Vec<u64>> {
    with_app(|app| match app.menus.first().map(|p| &p.kind) {
        Some(Kind::Windows(windows)) => Some(windows.clone()),
        _ => None,
    })
    .flatten()
}

/// Opens the Start menu above the Start button. Opened from the keyboard, Windows 2000 also
/// underlines the access keys (Windows 95 and 98 always do).
pub fn open_start(bar: HWND, by_keyboard: bool) {
    // The keyboard hook posts a separate command. Keep the click distribution mouse-only.
    let input = if by_keyboard { None } else { perf::input_start() };
    let Some((era, opts, small, button, shown, seven)) = with_app(|app| {
        Some((
            app.era,
            app.start_options,
            app.options.small_icons,
            app.start_button_on_screen()?,
            app.programs_shown,
            app.bar_style == bevel_core::theme::BarStyle::Seven,
        ))
    })
    .flatten() else {
        return;
    };
    // The folder trees are read afresh each time, so new shortcuts show up. Windows' list of
    // apps is shown as last read and read again meanwhile, for the next time. What of it all
    // the Programs menu shows is the owner's choice (Bevel95 Settings, Programs page).
    let programs = start_menu::programs(shown);
    // Under the 7 style its own Windows Media Player row, in 7's place and name, in place of
    // Windows' "Windows Media Player Legacy" (2026-12-03), when the PC has the player.
    let programs = if seven { bevel_core::programs::with_seven_media_player(programs, bevel_winkit::shell::media_player().as_deref()) } else { programs };
    crate::apps::refresh();
    let favorites = if start::entries(era, opts).contains(&Some(StartEntry::Favorites)) {
        start_menu::favorites()
    } else {
        Folder::default()
    };
    with_app(|app| {
        app.start_programs = programs;
        app.start_favorites = favorites;
        // The scroll places of folders that are gone go with them (the list never grows without
        // end: brief 92).
        let mut places = std::mem::take(&mut app.menu_scroll);
        places.retain(|key, _| place_still_there(app, key));
        app.menu_scroll = places;
    });
    // The room above the Start button, in the look's pixels (the later Windows' menus shorten to
    // it: the review of brief 112, finding 3).
    let room = with_app(|app| app.scale.old_fit(button.y - app.monitor.top)).unwrap_or(bevel_core::xp_start::HEIGHT);
    // Vista's own Start menu (2026-12-09): laid out at 100% in the look's pixels, enlarged whole
    // with the bar above size 1.
    if with_app(|app| app.vista()).unwrap_or(false) {
        let (kind, mut menu) = vista_start_menu(room);
        menu.show_keys = by_keyboard;
        open_root_from(bar, kind, menu, MenuStyle::SevenStart, At::StartButton(button), input);
        return;
    }
    if let Some(dpi) = with_app(|app| app.seven_menu_dpi()).flatten() {
        // Windows 7's menu is laid out and drawn at the scale, in the screen's own pixels (brief
        // 119): its room is the screen's rows above the button.
        // Above 2 (2026-12-08) in the measured size's rows: the menu is enlarged by the factor.
        let room = with_app(|app| app.seven_factor().old_fit(button.y - app.monitor.top)).unwrap_or(room);
        let (kind, mut menu) = seven_start_menu(room, dpi);
        menu.show_keys = by_keyboard;
        open_root_from(bar, kind, menu, MenuStyle::SevenStart, At::StartButton(button), input);
        return;
    }
    if with_app(|app| app.xp()).unwrap_or(false) {
        let (kind, mut menu) = xp_start_menu(room);
        menu.show_keys = by_keyboard;
        open_root_from(bar, kind, menu, MenuStyle::XpStart, At::StartButton(button), input);
        return;
    }
    let (style, mut menu) = start_menu_shown(era, opts, small);
    menu.show_keys = era.always_shows_keys() || by_keyboard;
    open_root_from(bar, Kind::Start, menu, style, At::StartButton(button), input);
}

/// Windows XP's Start menu (brief 112): the Windows user's name, the shortcuts of Quick Launch as
/// the pinned programs, the programs started most often through Bevel95's Start menu and Quick
/// Search (`often::top`). The pictures: the shell's 16×16 ones doubled (PROVISIONAL: XP drew its
/// own 32×32 ones).
fn xp_start_menu(room: i32) -> (Kind, Menu) {
    use bevel_core::xp_start;
    let era = Era::Win2000;
    // Quick Launch's folder as last read, whatever its band shows (its band is off as XP shipped,
    // and only its paint took the readings in: the review of brief 112, finding 2).
    let pinned: Vec<(String, String)> = with_app(|app| {
        let look = app.band_look();
        app.ql.refresh(look);
        app.ql.shortcuts.iter().map(|s| (bevel_core::quick_launch::shortcut_tooltip(&s.name).to_string(), s.path.display().to_string())).collect()
    })
    .unwrap_or_default();
    let often: Vec<(String, String)> = crate::often::top(6);
    // Only those that fit get their pictures read (the review's doubt 14).
    let (p, o, ..) = xp_start::fit(pinned.len(), often.len(), room);
    let (pinned, often): (Vec<_>, Vec<_>) = (pinned.into_iter().take(p).collect(), often.into_iter().take(o).collect());
    // A program with no picture the shell gives shows XP's own default program picture (brief
    // 123: never a blank row).
    let picture = |path: &str| Some(start_menu::file_icon(era, path).map_or_else(xp_start::default_program_icon, |i| doubled(&i)));
    let with_pictures = |list: &[(String, String)]| list.iter().map(|(name, path)| (name.clone(), picture(path))).collect::<Vec<_>>();
    let mut menu = xp_start::menu_in(&start_menu::user_name(), &with_pictures(&pinned), &with_pictures(&often), room);
    menu.user_picture = crate::account_picture::get();
    let kind = Kind::XpStart(pinned.into_iter().map(|(_, t)| t).collect(), often.into_iter().map(|(_, t)| t).collect());
    (kind, menu)
}

/// Windows 7's Start menu (brief 114): the Windows user's name, the programs started most often
/// (their shell's 32×32 pictures; the true ones of the scale's size come as `finals`), for a room
/// `room` rows high at `dpi` (brief 119).
fn seven_start_menu(room: i32, dpi: bevel_core::seven::Dpi) -> (Kind, Menu) {
    use bevel_core::seven_start;
    let often: Vec<(String, String)> = crate::often::top(12);
    let (_, p) = seven_start::fit(dpi, often.len(), room);
    let often: Vec<(String, String)> = often.into_iter().take(p).collect();
    // The pictures as far as the store has read them (never read here, on the bar's thread: the
    // review of brief 114, finding 2); the ones wanted now are there at the next opening.
    // A row whose own picture is not read yet, or has none (brief 123), shows the default
    // program's: never a blank.
    let files: Vec<String> = often.iter().map(|(_, t)| t.clone()).chain([crate::seven_store::DEFAULT_PROGRAM.to_string()]).collect();
    crate::seven_store::want(crate::seven_store::Asker::Menu, &files);
    let rows: Vec<(String, Option<bevel_core::fb::Icon>)> = often
        .iter()
        .map(|(n, t)| {
            // 7's own Windows Media Player (2026-12-03): its picture, not today's file's.
            let own = is_media_player(t).then(|| bevel_core::style_pictures::seven_media_player(32));
            (n.clone(), own.or_else(|| crate::seven_store::picture_or_default(t)))
        })
        .collect();
    let mut menu = seven_start::menu(&start_menu::user_name(), &rows, room, dpi);
    menu.user_picture = crate::account_picture::get();
    // Bevel95's own "Thicker lines at larger sizes" (brief 120, step 4).
    let (thick, aero) = with_app(|app| (app.seven_thick_lines, app.aero_glass())).unwrap_or_default();
    if let Some(shape) = &mut menu.seven {
        shape.thick = thick;
        // Under Aero the tile stands above the menu, in its window: it goes when the room has no
        // rows for it.
        shape.aero = aero;
        if aero && shape.height + bevel_core::seven::menu::Geo::of(dpi).tile_above() > room {
            shape.tile = false;
        }
    }
    (Kind::SevenStart(often.into_iter().map(|(_, t)| t).collect()), menu)
}

/// Windows Vista's Start menu (2026-12-09): the 7 menu's often-used programs and pictures (Vista's
/// pinned Internet and E-mail not built), Vista's entries without Games (as the 7 style leaves it
/// out: today's Windows has no such place), for a room `room` rows high at 100%.
fn vista_start_menu(room: i32) -> (Kind, Menu) {
    use bevel_core::seven_start;
    let often: Vec<(String, String)> = crate::often::top(12);
    let (_, p) = seven_start::vista_fit(often.len(), room, false);
    let often: Vec<(String, String)> = often.into_iter().take(p).collect();
    let files: Vec<String> = often.iter().map(|(_, t)| t.clone()).chain([crate::seven_store::DEFAULT_PROGRAM.to_string()]).collect();
    crate::seven_store::want(crate::seven_store::Asker::Menu, &files);
    let rows: Vec<(String, Option<bevel_core::fb::Icon>)> = often
        .iter()
        .map(|(n, t)| {
            let own = is_media_player(t).then(|| bevel_core::style_pictures::seven_media_player(32));
            (n.clone(), own.or_else(|| crate::seven_store::picture_or_default(t)))
        })
        .collect();
    let menu = seven_start::vista_menu(&start_menu::user_name(), &rows, room, false);
    (Kind::SevenStart(often.into_iter().map(|(_, t)| t).collect()), menu)
}

/// A picture with every pixel doubled (the shell's 16×16 as XP's 32×32 places).
fn doubled(icon: &bevel_core::fb::Icon) -> bevel_core::fb::Icon {
    let (w, h) = (icon.width * 2, icon.height * 2);
    let pixels = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).map(|(x, y)| icon.pixels[((y / 2) * icon.width + x / 2) as usize]).collect();
    bevel_core::fb::Icon { width: w, height: h, pixels }
}

/// The Start menu as the bar shows it: the person's user name in Log Off, each entry's picture;
/// "Show small icons in Start menu": 16×16 icons and no banner. Shared by `open_start` and the live
/// test's menu, so that the test menu stands where the real Programs menu would (brief 94).
fn start_menu_shown(era: Era, opts: bevel_core::config::StartOptions, small: bool) -> (MenuStyle, Menu) {
    let user = start_menu::user_name();
    if small {
        (MenuStyle::StartSmall, start::menu(era, opts, &user, |e| icons::start_icon_small(era, e)))
    } else {
        (MenuStyle::Start, start::menu(era, opts, &user, |e| icons::start_icon(era, e)))
    }
}

/// The scale a menu's window is enlarged by: none for Windows 7's Start menu (brief 119: laid out
/// and drawn at the scale in the screen's own pixels), the size in force for every other menu (its
/// cascades, the bar's menus: their look is enlarged as before).
/// Under 7 above 2 (2026-12-08) Windows 7's menus are laid out at the measured size and enlarged by
/// its factor (`App::seven_factor`; 1 up to 2).
fn popup_scale(app: &crate::bar::App, style: MenuStyle) -> Scale {
    // (Vista's, 2026-12-09: their 100% picture enlarged whole, as its bar)
    if is_seven(style) && !app.vista() { app.seven_factor() } else { app.scale }
}

fn is_seven(style: MenuStyle) -> bool {
    matches!(style, MenuStyle::SevenStart | MenuStyle::SevenPopup | MenuStyle::SevenList)
}

/// The scale a menu's live program pictures are drawn at: its window's (`popup_scale`), except
/// Windows 7's menus above 2, whose pictures are drawn at the measured size and enlarged with the
/// menu (2026-12-08), so 1.
fn finals_scale(app: &crate::bar::App, style: MenuStyle) -> Scale {
    if is_seven(style) && !app.vista() { Scale::ONE } else { popup_scale(app, style) }
}

/// Under the 7 style (brief 120): Windows' own popup menus in Windows 7's look, and a stack's list
/// of windows as Windows 7 Basic's dark list, both at the scale in the screen's own pixels. Every
/// other menu, and every menu under the other styles, keeps its style.
fn seven_look(kind: &Kind, style: MenuStyle, menu: &mut Menu) -> MenuStyle {
    // Under the Vista style (2026-12-09) the same menus at 100% in Vista's pictures.
    let vista = with_app(|app| app.vista()).unwrap_or(false);
    let Some(dpi) = with_app(|app| app.seven_menu_dpi()).flatten().or(vista.then_some(bevel_core::seven::Dpi::P100)) else {
        return style;
    };
    menu.vista = vista;
    let seven = match (kind, style) {
        (Kind::Windows(_), _) => MenuStyle::SevenList,
        (_, MenuStyle::Popup) => MenuStyle::SevenPopup,
        _ => return style,
    };
    menu.seven_dpi = Some(dpi);
    seven
}

fn open_root(bar: HWND, kind: Kind, menu: Menu, style: MenuStyle, at: At) {
    open_root_from(bar, kind, menu, style, at, None);
}

fn open_root_from(bar: HWND, kind: Kind, menu: Menu, style: MenuStyle, at: At, input: Option<Instant>) {
    close(false);
    let mut menu = menu;
    let style = seven_look(&kind, style, &mut menu);
    // SAFETY: a plain query.
    let previous = unsafe { GetForegroundWindow() };
    let (long, offset) = long_of(&kind);
    // The look's rule for a long menu, columns wider than the whole screen scrolling instead
    // (`start::layout_root`, the same code the tests draw with). The menus of the Start menu's
    // family that open from the bar get the room above it, never the bar's rows (brief 94): the
    // Start menu (`start::place_start`), a task button's list and 2000's Quick Launch list.
    let Some((layout, scale, screen, room)) = with_app(|app| {
        // Windows 7's Start menu is laid out in the screen's own pixels: its window is not enlarged.
        let scale = popup_scale(app, style);
        let m = app.monitor;
        let screen = Rect::new(m.left, m.top, rect_w(&m), rect_h(&m));
        let room = match at {
            At::StartButton(button) => start::room_above(screen, button.y),
            At::TaskButton(_, y) => start::room_above(screen, y),
            At::Chevron(chevron) => start::room_above(screen, chevron.y),
            _ => screen,
        };
        let layout = match at {
            At::StartButton(button) => {
                start::place_start(app.theme, &app.fonts(), app.era, &menu, style, long, offset, scale, screen, button).0
            }
            _ => start::layout_root(app.theme, &app.fonts(), app.era, &menu, style, long, offset, scale, room),
        };
        (layout, scale, screen, room)
    }) else {
        return;
    };
    if style != MenuStyle::Popup && layout.scroll.is_some() && !matches!(long, Long::Scroll { .. }) {
        log(&format!("a menu of {} entries did not fit the screen in columns: it scrolls", menu.entries.len()));
    }
    let (w, h) = (scale.len(layout.width), scale.len(layout.height));
    let (left, top) = match at {
        At::Point(x, y) => place_popup(x, y, w, h, screen),
        At::TaskButton(x, y) => place_popup(x, y, w, h, room),
        At::Speaker(era, x, y) => volume::place_menu(era, x, y, w, h, screen),
        At::StartButton(button) => place_start_menu(button, w, h, room),
        At::Above(x, y) => bevel_core::tray_icon::place_menu(x, y, w, h, screen),
        At::Chevron(chevron) => bevel_core::quick_launch::place_list(chevron, w, h, room),
        At::SevenSlot(slot) => {
            let x = (slot.x + (slot.w - w) / 2).clamp(screen.x, (screen.right() - w).max(screen.x));
            (x, room.bottom() - h)
        }
    };
    show_root(bar, kind, menu, style, (layout, Rect::new(left, top, w, h)), previous, input);
}

/// XP's and 7's Start menus at every size (the owner, 2026-11-25; at size 1 too: the shell's own
/// small pictures come at the screen's scale and were shrunk crudely): each program row's picture
/// at its final size (`Scale::rect` of its 1x box), averaged from the large one, as far as the
/// store has read it (never read here, on the bar's thread); those found are taken out of `menu`,
/// so the 1x painting leaves their boxes empty. The ones not read yet keep their 1x picture this
/// time; the next opening has them. The classic menus and the submenus never get here.
fn start_finals(kind: &Kind, menu: &mut Menu, layout: &MenuLayout, scale: Scale) -> Vec<(Rect, bevel_core::fb::Icon)> {
    use crate::seven_store::{self, Asker};
    // (`scale`: the menu's own, `popup_scale`, passed in: this is also called with the app
    // borrowed, where looking it up found nothing and every final picture was lost: brief 125)
    let boxes: Vec<(usize, Rect, String)> = match kind {
        Kind::XpStart(pinned, often) => bevel_core::xp_start::live_icon_boxes(menu, layout)
            .into_iter()
            .filter_map(|(i, r)| {
                let target = match bevel_core::xp_start::item_at(menu, i)? {
                    bevel_core::xp_start::Item::Pinned(j) => pinned.get(j)?,
                    bevel_core::xp_start::Item::Often(j) => often.get(j)?,
                    _ => return None,
                };
                Some((i, r, target.clone()))
            })
            .collect(),
        Kind::SevenStart(often) => bevel_core::seven_start::live_icon_boxes(menu)
            .into_iter()
            .filter_map(|(i, r)| Some((i, r, often.get(i)?.clone())))
            .collect(),
        _ => return Vec::new(),
    };
    let mut wanted = Vec::new();
    let mut finals = Vec::new();
    for (i, r, target) in boxes {
        let side = scale.rect(r).w;
        // Under 7 the default program's picture while the row has none of its own (brief 123);
        // XP's rows keep XP's own default at 1x.
        let seven = matches!(kind, Kind::SevenStart(_));
        if seven && wanted.is_empty() {
            wanted.push((seven_store::DEFAULT_PROGRAM.to_string(), side));
        }
        let found = if seven { seven_store::picture_at_or_default(&target, side) } else { seven_store::picture_at(&target, side) };
        if let Some(icon) = found {
            if let Some(entry) = menu.entries.get_mut(i) {
                entry.icon = None;
            }
            finals.push((r, icon));
        }
        wanted.push((target, side));
    }
    seven_store::want_sized(Asker::MenuSized, &wanted);
    finals
}

/// Shows a root menu laid out and placed (screen pixels), taking the focus.
fn show_root(bar: HWND, kind: Kind, menu: Menu, style: MenuStyle, (layout, rect): (MenuLayout, Rect), previous: HWND, input: Option<Instant>) {
    // XP's and 7's Start menus only: their rounded corners see-through (brief 125). Every other
    // menu, the classic looks' all, keeps its plain window.
    let layered = matches!(style, MenuStyle::XpStart | MenuStyle::SevenStart);
    let Some(hwnd) = create(bar, rect, false, layered) else {
        return;
    };
    let start = matches!(kind, Kind::Start | Kind::XpStart(..) | Kind::SevenStart(..) | Kind::QuickList(_));
    let mut menu = menu;
    let scale = with_app(|app| finals_scale(app, style)).unwrap_or_default();
    let finals = start_finals(&kind, &mut menu, &layout, scale);
    let aero = menu_colors().and_then(|c| seven_glass(bar, hwnd, &menu, rect, c)).map(|(a, _)| a);
    let first_frame = FirstFrame { input, ..Default::default() };
    let popup = Popup { hwnd, kind, menu, style, layout, rect, parent_entry: None, previous, tracking: false, finals, layered, coverage: Vec::new(), pending: false, first_frame, aero, fade: None };
    with_app(|app| app.menus.push(popup));
    if layered {
        // A layered window shows nothing until it is given its picture.
        present(hwnd);
    }
    // SAFETY: our own windows.
    unsafe {
        ShowWindow(hwnd, SW_SHOW);
        if input.is_some() {
            mark_first_frame(hwnd, FrameEvent::Shown);
        }
        take_focus(hwnd);
        if start {
            InvalidateRect(bar, null(), 0); // the Start button (or the "»") is drawn pressed now
        }
    }
    // Vista: the orb's rows above the bar stand over the Start menu's foot, as on Vista.
    if start {
        crate::orb_cap::raise();
        crate::monitor_lines::raise();
    }
}

/// The live test's long menu (`bar::WM_TEST_LONG_MENU`, brief 92): two folders ("Long Folder",
/// 60 items; "Test Folder", 5 items), then `n` entries "Entry 000" and on, all made up. Laid out and
/// placed by the look's own rule as the Programs menu beside the Start menu would be (the Start menu
/// itself is not shown: it holds the person's own words). Its entries start nothing.
pub fn open_test_long_menu(bar: HWND, n: usize) {
    close(false);
    // SAFETY: a plain query.
    let previous = unsafe { GetForegroundWindow() };
    let Some((era, small, button, opts)) =
        with_app(|app| Some((app.era, app.options.small_icons, app.start_button_on_screen()?, app.start_options))).flatten()
    else {
        return;
    };
    let menu = test_menu(era, &[], n);
    let long = start::long_rule(era, LongKind::Programs, opts.scroll_programs);
    // The Start menu the bar would show (the person's name read, never logged), laid out and placed
    // by the same code as `open_root`'s (brief 94); it is not shown.
    let (style, start_menu) = start_menu_shown(era, opts, small);
    let (start_long, start_offset) = long_of(&Kind::Start);
    let Some((layout, rect)) = with_app(|app| {
        let m = app.monitor;
        let screen = Rect::new(m.left, m.top, rect_w(&m), rect_h(&m));
        let s = app.scale;
        // Where the Start menu would stand, and its Programs entry where it shows.
        let (start_layout, x, y) =
            start::place_start(app.theme, &app.fonts(), era, &start_menu, style, start_long, start_offset, s, screen, button);
        let (w, h) = (s.len(start_layout.width), s.len(start_layout.height));
        let parent = Rect::new(x, y, w, h);
        let programs = start::entries(era, opts).iter().position(|e| *e == Some(StartEntry::Programs))?;
        let r = s.rect(start_layout.shown_rect(programs)?);
        let entry = Rect::new(x + r.x, y + r.y, r.w, r.h);
        let (layout, left, top) = start::place_cascade(app.theme, &app.fonts(), era, &menu, MenuStyle::Cascade, long, 0, s, screen, parent, entry, false);
        let rect = Rect::new(left, top, s.len(layout.width), s.len(layout.height));
        Some((layout, rect))
    })
    .flatten() else {
        return;
    };
    log(&format!("test long menu: opened with {n} entries ({} columns{})", layout.columns.len(), if layout.scroll.is_some() { ", scrolling" } else { "" }));
    show_root(bar, Kind::Test(Vec::new()), menu, MenuStyle::Cascade, (layout, rect), previous, None);
}

/// The live test's made-up menus (`open_test_long_menu`): at the top, two folders and `n` entries;
/// in "Long Folder" 60 items, in "Test Folder" 5.
fn test_menu(era: Era, path: &[usize], n: usize) -> Menu {
    let group = icons::program_group(era);
    let entries: Vec<MenuEntry> = match path {
        [] => {
            let mut e = vec![MenuEntry::submenu("Long Folder", Some(group.clone())), MenuEntry::submenu("Test Folder", Some(group))];
            e.extend((0..n).map(|i| MenuEntry::item(&format!("Entry {i:03}"), None)));
            e
        }
        [0] => (0..60).map(|i| MenuEntry::item(&format!("Item {i:02}"), None)).collect(),
        _ => (0..5).map(|i| MenuEntry::item(&format!("Test {i}"), None)).collect(),
    };
    Menu { show_keys: true, ..Menu::new(entries) }
}

/// The submenu that entry `index` of the menu at `level` opens: what it is, its entries and
/// its style. Reading icons talks to the shell, so it happens outside the app state.
fn submenu_of(level: usize, index: usize) -> Option<(Kind, Menu, MenuStyle)> {
    // (one short-lived value while a submenu opens: its size does not matter)
    #[allow(clippy::large_enum_variant)]
    enum Want {
        Ready(Kind, Menu, MenuStyle),
        Folder(Tree, Vec<usize>, Folder),
        Documents,
        Fixed(StartEntry),
    }
    let (want, era, show_keys, xp, xp_cascade) = with_app(|app| {
        let parent = app.menus.get(level)?;
        if parent.menu.entries.get(index)?.kind != EntryKind::Submenu {
            return None;
        }
        // XP's Start menu fold-outs (2026-12-09): All Programs, its folders and My Recent Documents
        // in XP's own look, every level.
        let xp_cascade = matches!(parent.kind, Kind::XpStart(..)) || parent.style == MenuStyle::XpCascade;
        let want = match &parent.kind {
            Kind::BarMenu(clock, newer, seven) if bar_menu::entry_in(app.era, *clock, *newer, *seven, index) == Some(BarEntry::Bevel95) => {
                let own = bar_menu::Own { desktop: app.desktop, desktop_key: crate::bar::desktop_key(), find_key: app.windows_key == bevel_core::config::WindowsKey::Find };
                Want::Ready(Kind::BarOwn(own), bar_menu::own_menu_in(own, app.bar_style), MenuStyle::Popup)
            }
            Kind::BarMenu(clock, newer, seven) if bar_menu::entry_in(app.era, *clock, *newer, *seven, index) == Some(BarEntry::Toolbars) => {
                Want::Ready(Kind::Toolbars, bar_menu::toolbars_menu_in(app.quick_launch_on(), app.bar_style), MenuStyle::Popup)
            }
            Kind::Band if bevel_core::quick_launch::band_entry(app.era, index) == Some(bevel_core::quick_launch::BandEntry::Toolbars) => {
                Want::Ready(Kind::Toolbars, bar_menu::toolbars_menu(app.quick_launch_on()), MenuStyle::Popup)
            }
            Kind::BarOwn(own) if bar_menu::own_entry(*own, index) == Some(BarEntry::Theme) => {
                Want::Ready(Kind::Theme, bar_menu::theme_menu(app.era, app.bar_style), MenuStyle::Popup)
            }
            Kind::BarOwn(own) if bar_menu::own_entry(*own, index) == Some(BarEntry::Colors) => {
                Want::Ready(Kind::Colors, bar_menu::colors_menu(app.colors), MenuStyle::Popup)
            }
            Kind::BarOwn(own) if bar_menu::own_entry(*own, index) == Some(BarEntry::Size) => {
                Want::Ready(Kind::Size, bar_menu::size_menu(app.scale), MenuStyle::Popup)
            }
            Kind::BarOwn(own) if bar_menu::own_entry(*own, index) == Some(BarEntry::MonitorLines) => {
                Want::Ready(Kind::MonitorLines, bar_menu::monitor_lines_menu(app.monitor_lines, app.scale), MenuStyle::Popup)
            }
            Kind::DesktopOwn(newer) if bevel_core::desktop::own_entry_for(index, *newer) == Some(bevel_core::desktop::OwnEntry::MonitorLines) => {
                Want::Ready(Kind::MonitorLines, bar_menu::monitor_lines_menu(app.monitor_lines, app.scale), MenuStyle::Popup)
            }
            Kind::Desktop if app.bar_style.is_seven_like() => match bevel_core::desktop::entry_at_later(app.bar_style, DESKTOP_UNDO.load(std::sync::atomic::Ordering::SeqCst), index)? {
                bevel_core::desktop::LaterEntry::View => {
                    let view = crate::desktop::later_view().unwrap_or(bevel_core::desktop::LaterView {
                        icon_px: 48,
                        auto_arrange: false,
                        align_grid: true,
                        show_icons: true,
                    });
                    Want::Ready(Kind::DesktopView, bevel_core::desktop::view_menu_later(app.bar_style, view), MenuStyle::Popup)
                }
                bevel_core::desktop::LaterEntry::SortBy => {
                    Want::Ready(Kind::DesktopSort, bevel_core::desktop::sort_menu_later(app.bar_style), MenuStyle::Popup)
                }
                bevel_core::desktop::LaterEntry::New => Want::Ready(Kind::DesktopNew, bevel_core::desktop::new_menu(), MenuStyle::Popup),
                bevel_core::desktop::LaterEntry::Bevel95 => {
                    let newer = crate::update_check::newer().is_some();
                    Want::Ready(Kind::DesktopOwn(newer), bevel_core::desktop::own_menu_with(crate::bar::desktop_key(), app.windows_key == bevel_core::config::WindowsKey::Find, newer), MenuStyle::Popup)
                }
                bevel_core::desktop::LaterEntry::Command(_) => return None,
            },
            Kind::Desktop => match bevel_core::desktop::entry_at_with_undo(app.era, DESKTOP_UNDO.load(std::sync::atomic::Ordering::SeqCst), index)? {
                bevel_core::desktop::Entry::ArrangeIcons => {
                    Want::Ready(Kind::DesktopArrange, bevel_core::desktop::arrange_menu(crate::desktop::auto_arrange()), MenuStyle::Popup)
                }
                bevel_core::desktop::Entry::New => Want::Ready(Kind::DesktopNew, bevel_core::desktop::new_menu(), MenuStyle::Popup),
                bevel_core::desktop::Entry::Bevel95 => {
                    {
                    let newer = crate::update_check::newer().is_some();
                    Want::Ready(Kind::DesktopOwn(newer), bevel_core::desktop::own_menu_with(crate::bar::desktop_key(), app.windows_key == bevel_core::config::WindowsKey::Find, newer), MenuStyle::Popup)
                }
                },
                bevel_core::desktop::Entry::Command(_) => return None,
            },
            Kind::Start => match start::entry_at(app.era, app.start_options, index)? {
                StartEntry::Programs => Want::Folder(Tree::Programs, Vec::new(), app.start_programs.clone()),
                StartEntry::Favorites => Want::Folder(Tree::Favorites, Vec::new(), app.start_favorites.clone()),
                StartEntry::Documents => Want::Documents,
                e @ (StartEntry::Settings | StartEntry::Find) => Want::Fixed(e),
                _ => return None,
            },
            // XP's All Programs and My Recent Documents (in XP's look since 2026-12-09).
            Kind::XpStart(..) => match bevel_core::xp_start::item_at(&parent.menu, index)? {
                bevel_core::xp_start::Item::AllPrograms => Want::Folder(Tree::Programs, Vec::new(), app.start_programs.clone()),
                bevel_core::xp_start::Item::Right(bevel_core::xp_start::Right::MyRecentDocuments) => Want::Documents,
                _ => return None,
            },
            // 7's All Programs: the classic Programs cascade beside it (PROVISIONAL).
            Kind::SevenStart(..) => match bevel_core::seven_start::item_at(&parent.menu, index)? {
                bevel_core::seven_start::Item::AllPrograms => Want::Folder(Tree::Programs, Vec::new(), app.start_programs.clone()),
                // Vista's arrow button: its power menu, in Vista's popup look (`seven_look`).
                bevel_core::seven_start::Item::PowerMenu => Want::Ready(Kind::VistaPower, bevel_core::seven_start::vista_power_menu(), MenuStyle::Popup),
                _ => return None,
            },
            Kind::Test(path) => {
                let mut path = path.clone();
                path.push(index);
                Want::Ready(Kind::Test(path.clone()), test_menu(app.era, &path, 0), MenuStyle::Cascade)
            }
            Kind::Folder(tree, path) => {
                let mut path = path.clone();
                path.push(index);
                let folder = app.start_tree(*tree).folder_at(&path)?.clone();
                Want::Folder(*tree, path, folder)
            }
            _ => return None,
        };
        Some((want, app.era, parent.menu.show_keys, app.bar_style == bevel_core::theme::BarStyle::Xp, xp_cascade))
    })
    .flatten()?;
    let started = std::time::Instant::now();
    let (kind, mut menu, style) = match want {
        Want::Ready(kind, menu, style) => (kind, menu, style),
        Want::Folder(tree, path, folder) => {
            let folder_icon = match tree {
                // Under XP's style All Programs' folders show XP's own (shell32 20, 2026-12-03).
                Tree::Programs if xp => bevel_core::style_pictures::xp_programs_folder(),
                Tree::Programs => icons::program_group(era),
                Tree::Favorites => icons::favorites_folder(),
            };
            let menu = folder.menu(Some(&folder_icon), |item| start_menu::file_icon(era, &item.target));
            (Kind::Folder(tree, path), menu, if xp_cascade { MenuStyle::XpCascade } else { MenuStyle::Cascade })
        }
        // XP's My Recent Documents: the documents only, by name; "(Empty)" with none.
        Want::Documents if xp_cascade => {
            let documents = start_menu::recent_documents(era);
            let menu = bevel_core::xp_cascade::documents_menu(&documents, |item| start_menu::file_icon(era, &item.target));
            (Kind::XpDocuments(documents), menu, MenuStyle::XpCascade)
        }
        Want::Documents => {
            let documents = start_menu::recent_documents(era);
            let my_documents = if xp {
                Some(bevel_core::xp_icons::icon(bevel_core::xp_icons::XpIcon::MyDocuments, 16))
            } else {
                icons::my_documents(era)
            };
            let menu =
                start::documents_menu(era, &documents, my_documents, |item| start_menu::file_icon(era, &item.target));
            (Kind::Documents(documents), menu, MenuStyle::Cascade)
        }
        Want::Fixed(entry) => (Kind::Fixed(entry), start::fixed_menu(entry, era), MenuStyle::Cascade),
    };
    let took = started.elapsed().as_millis();
    if took > 250 {
        log(&format!("a submenu of {} entries took {took} ms to read (icons from the shell)", menu.entries.len()));
    }
    menu.show_keys = show_keys;
    Some((kind, menu, style))
}

/// Whether `target` is the PC's own Windows Media Player, as the 7 style's row starts it.
fn is_media_player(target: &str) -> bool {
    bevel_winkit::shell::media_player().is_some_and(|p| p.eq_ignore_ascii_case(target))
}

/// Windows 7's All Programs' rows (brief 120) for the open folders `open`: each program's picture
/// of the scale's small size `side` as far as the store has read it (else the shell's 16×16 one,
/// centred), every folder's the shell's own folder picture; the store is asked for the ones wanted.
fn seven_list_rows(tree: &Folder, open: &[Vec<usize>], era: Era, side: i32) -> Vec<bevel_core::seven::menu::ListRow> {
    use crate::seven_store::{self, Asker};
    let mut wanted: Vec<(String, i32)> = Vec::new();
    let mut picture = |file: &str| {
        // 7's own Windows Media Player row (2026-12-03): 7's picture, not today's file's.
        if is_media_player(file) {
            return Some(bevel_core::style_pictures::seven_media_player(side));
        }
        wanted.push((file.to_string(), side));
        seven_store::picture_at(file, side).or_else(|| start_menu::file_icon(era, file))
    };
    let folder = start_menu::programs_folder().and_then(|dir| picture(&dir.display().to_string()));
    let rows = bevel_core::seven_start::list_rows(tree, open, &mut |item| picture(&item.target), &folder);
    seven_store::want_sized(Asker::MenuSized, &wanted);
    rows
}

/// Changes Windows 7's Start menu at `level` by `change` (All Programs opened, a folder opened or
/// closed, the rows scrolled, Back) and lays it out and paints it anew; its window keeps its size.
fn seven_change(level: usize, change: impl FnOnce(&mut Menu)) {
    let hwnd = with_app(|app| {
        let popup = app.menus.get_mut(level).filter(|p| matches!(p.kind, Kind::SevenStart(..)))?;
        change(&mut popup.menu);
        popup.layout = bevel_core::seven_start::layout(&popup.menu);
        Some(popup.hwnd)
    })
    .flatten();
    if let Some(hwnd) = hwnd {
        repaint(hwnd);
    }
}

/// All Programs opened in place of the programs (Windows 7, brief 120): the program pictures drawn
/// at their final size go with the programs (`finals`), Back stands in All Programs' row.
fn seven_open_all(level: usize, highlight_first: bool) {
    close_from(level + 1);
    let Some((tree, era, side)) = with_app(|app| {
        let popup = app.menus.get(level)?;
        let q = popup.menu.seven.map_or(4, |s| s.quarters);
        Some((app.start_programs.clone(), app.era, 4 * q))
    })
    .flatten() else {
        return;
    };
    let rows = seven_list_rows(&tree, &[], era, side);
    start_fade(level);
    seven_change(level, |menu| {
        bevel_core::seven_start::open_list(menu, bevel_core::seven::menu::List { rows, top: 0, open: Vec::new() });
        if highlight_first {
            let empty = menu.seven_list.as_ref().is_none_or(|l| l.rows.is_empty());
            menu.hover = (!empty).then_some(0);
        }
    });
    with_app(|app| {
        if let Some(popup) = app.menus.get_mut(level) {
            popup.finals.clear();
        }
    });
}

/// Back (Windows 7, brief 120): the programs again, their pictures at their final size.
fn seven_back(level: usize) {
    start_fade(level);
    seven_change(level, bevel_core::seven_start::close_list);
    with_app(|app| {
        let scale = app.menus.get(level).map(|p| finals_scale(app, p.style))?;
        let Popup { kind, menu, layout, finals, .. } = app.menus.get_mut(level)?;
        *finals = start_finals(kind, menu, layout, scale);
        Some(())
    });
    if let Some(hwnd) = with_app(|app| app.menus.get(level).map(|p| p.hwnd)).flatten() {
        repaint(hwnd);
    }
}

/// The picture store read pictures (brief 125): an open XP or 7 Start menu shows those of its
/// program rows that arrived, at their final size, painted again at once, without closing (before,
/// it kept its enlarged stand-ins until it was opened again). Not while 7's All Programs is open in
/// place (its rows have no final pictures).
pub fn pictures_arrived() {
    let hwnd = with_app(|app| {
        let scale = app.menus.first().map(|p| popup_scale(app, p.style))?;
        let popup = app.menus.first_mut()?;
        if !matches!(popup.kind, Kind::XpStart(..) | Kind::SevenStart(..)) || popup.menu.seven_list.is_some() {
            return None;
        }
        let Popup { kind, menu, layout, finals, hwnd, .. } = popup;
        let now = start_finals(kind, menu, layout, scale);
        let changed = *finals != now;
        *finals = now;
        changed.then_some(*hwnd)
    })
    .flatten();
    if let Some(hwnd) = hwnd {
        repaint(hwnd);
    }
}

/// The large pictures the XP or 7 Start menu's program rows will want, asked for before the menu
/// first opens (brief 125: when the bar starts in those styles and when often.txt changes): the
/// pinned programs and the programs started most often, at the size the menu draws them. Only
/// lookups and a wish here (the store reads on its own thread); `targets` as `xp_start_menu` and
/// `seven_start_menu` take them.
pub fn ask_start_pictures(pinned: &[String], often: &[String]) {
    use crate::seven_store::{self, Asker};
    let Some((xp, scale, dpi)) = with_app(|app| (app.xp(), popup_scale(app, MenuStyle::XpStart), app.seven_menu_dpi())) else {
        return;
    };
    let wanted: Vec<(String, i32)> = if let Some(dpi) = dpi {
        // 7: the program rows' pictures at the menu's scale, and the default program's.
        let side = dpi.icon();
        std::iter::once(seven_store::DEFAULT_PROGRAM.to_string()).chain(often.iter().take(12).cloned()).map(|t| (t, side)).collect()
    } else if xp {
        // XP: the left column's 32-pixel boxes at the size in force.
        let side = scale.rect(Rect::new(0, 0, 32, 32)).w;
        pinned.iter().chain(often.iter().take(6)).cloned().map(|t| (t, side)).collect()
    } else {
        return;
    };
    seven_store::want_sized(Asker::MenuSized, &wanted);
}

/// A folder row of All Programs opened or closed (Windows 7, brief 120): opened, the rows scroll
/// to show as many of its rows as fit with the folder still in view.
fn seven_toggle(level: usize, row: usize, open: Option<bool>) {
    let Some((tree, era, side, list, page)) = with_app(|app| {
        let popup = app.menus.get(level)?;
        let (list, page, _) = bevel_core::seven_start::list_scroll(&popup.menu)?;
        let q = popup.menu.seven.map_or(4, |s| s.quarters);
        Some((app.start_programs.clone(), app.era, 4 * q, list, page))
    })
    .flatten() else {
        return;
    };
    let Some(r) = list.rows.get(row).filter(|r| r.folder) else {
        return;
    };
    let is_open = list.open.contains(&r.path);
    let want = open.unwrap_or(!is_open);
    if want == is_open {
        return;
    }
    let mut open_folders = list.open.clone();
    if want {
        open_folders.push(r.path.clone());
    } else {
        // Closing a folder closes those inside it too.
        open_folders.retain(|p| !p.starts_with(&r.path));
    }
    let rows = seven_list_rows(&tree, &open_folders, era, side);
    let mut next = bevel_core::seven::menu::List { rows, top: list.top, open: open_folders };
    if want {
        next.top = bevel_core::seven::menu::top_after_opening(&next, row, page);
    } else {
        next.top = bevel_core::seven::menu::clamp_top(next.top, next.rows.len(), page);
    }
    seven_change(level, |menu| {
        bevel_core::seven_start::set_list(menu, next);
        menu.hover = Some(row);
    });
}

/// All Programs' rows scrolled to `top` (Windows 7, brief 120).
fn seven_scroll_to(level: usize, top: impl FnOnce(usize, usize, usize) -> usize) {
    seven_change(level, |menu| {
        let Some((mut list, page, _)) = bevel_core::seven_start::list_scroll(menu) else {
            return;
        };
        list.top = bevel_core::seven::menu::clamp_top(top(list.top, list.rows.len(), page), list.rows.len(), page);
        bevel_core::seven_start::set_list(menu, list);
    });
}

/// The row chosen by a key shows whole (Windows 7's All Programs, brief 120).
fn seven_reveal(level: usize) {
    let Some(i) = with_app(|app| {
        let popup = app.menus.get(level)?;
        popup.menu.seven_list.as_ref()?;
        popup.menu.hover.filter(|&h| h < popup.menu.seven_list.as_ref().map_or(0, |l| l.rows.len()))
    })
    .flatten() else {
        return;
    };
    seven_scroll_to(level, |top, _, page| bevel_core::seven::menu::top_showing(top, i, page));
}

/// Opens the submenu of entry `index` of the menu at `level` (closing deeper ones). An entry that
/// a scrolling menu shows not, or not whole (a key chose it, or the strips scrolled it away
/// after the pointer did), is first brought into view, and the place remembered (brief 92).
fn open_child(level: usize, index: usize, highlight_first: bool) {
    // Windows 7's All Programs opens in place (brief 120).
    let seven_all = with_app(|app| {
        let popup = app.menus.get(level)?;
        matches!(popup.kind, Kind::SevenStart(..)).then(|| bevel_core::seven_start::item_at(&popup.menu, index)).flatten()
    })
    .flatten();
    if seven_all == Some(bevel_core::seven_start::Item::AllPrograms) {
        seven_open_all(level, highlight_first);
        return;
    }
    close_from(level + 1);
    let Some((kind, mut menu, style)) = submenu_of(level, index) else {
        return;
    };
    let style = seven_look(&kind, style, &mut menu);
    let moved =with_app(|app| {
        let parent = app.menus.get_mut(level)?;
        if !parent.layout.reveal(index) {
            return None;
        }
        let offset = parent.layout.scroll.map_or(0, |s| s.offset);
        let hwnd = parent.hwnd;
        remember(app, level, offset);
        Some(hwnd)
    })
    .flatten();
    if let Some(hwnd) = moved {
        repaint(hwnd);
    }
    let Some((parent_rect, entry_rect, in_columns, bar, xp_from)) = with_app(|app| {
        let parent = app.menus.get(level)?;
        let e = parent.layout.shown_rect(index)?;
        // Beside the entry's own column only in a menu of the Start menu's family (Windows' own
        // popup menus keep their old placement: brief 92).
        let in_columns = parent.layout.columns.len() > 1 && parent.style != MenuStyle::Popup;
        let s = popup_scale(app, parent.style);
        let r = s.rect(e);
        let entry = Rect::new(parent.rect.x + r.x, parent.rect.y + r.y, r.w, r.h);
        // XP's fold-outs (2026-12-09) open beside the entry's own box (`xp_start::cascade_box`,
        // `xp_cascade::row_box`), All Programs upward from it.
        let xp_box = match parent.style {
            MenuStyle::XpStart => bevel_core::xp_start::cascade_box(&parent.menu, &parent.layout, index),
            MenuStyle::XpCascade => bevel_core::xp_cascade::row_box(&parent.layout, index).map(|b| (b, false)),
            _ => None,
        };
        let xp_from = xp_box.map(|(b, up)| {
            let b = s.rect(b);
            (Rect::new(parent.rect.x + b.x, parent.rect.y + b.y, b.w, b.h), up)
        });
        Some((parent.rect, entry, in_columns, BAR_HWND.load(Ordering::SeqCst) as HWND, xp_from))
    })
    .flatten() else {
        return;
    };
    if highlight_first {
        menu.hover = first_entry(&menu, style, true);
    }
    let (long, offset) = long_of(&kind);
    // Laid out and placed by `start::place_cascade`, the same code the golden pictures draw with;
    // XP's fold-outs by `xp_cascade::place`.
    let Some((layout, left, top, scale)) = with_app(|app| {
        let m = app.monitor;
        let screen = Rect::new(m.left, m.top, rect_w(&m), rect_h(&m));
        let scale = popup_scale(app, style);
        if let (MenuStyle::XpCascade, Some((from, up))) = (style, xp_from) {
            let layout = paint::layout_menu(app.theme, &app.fonts(), &menu, style, scale.old_fit(screen.h));
            let (w, h) = bevel_core::xp_cascade::menu_size(&layout);
            let (x, y) = bevel_core::xp_cascade::place(scale.len(w), scale.len(h), from, up, screen, scale.len(1));
            return (layout, x, y, scale);
        }
        let (layout, x, y) =
            start::place_cascade(app.theme, &app.fonts(), app.era, &menu, style, long, offset, scale, screen, parent_rect, entry_rect, in_columns);
        (layout, x, y, scale)
    }) else {
        return;
    };
    if layout.scroll.is_some() && !matches!(long, Long::Scroll { .. }) {
        log(&format!("a menu of {} entries did not fit the screen in columns: it scrolls", menu.entries.len()));
    }
    let (w, h) = (scale.len(layout.width), scale.len(layout.height));
    let rect = Rect::new(left, top, w, h);
    // XP's fold-outs: layered, so that Windows' drop shadow (inside the window) lets what is behind
    // show through (2026-12-09).
    let layered = style == MenuStyle::XpCascade;
    let Some(hwnd) = create(bar, rect, true, layered) else {
        return;
    };
    let popup = Popup {
        hwnd,
        kind,
        menu,
        style,
        layout,
        rect,
        parent_entry: Some(index),
        previous: null_mut(),
        tracking: false,
        finals: Vec::new(),
        layered,
        coverage: Vec::new(),
        pending: false,
        first_frame: FirstFrame::default(),
        fade: None,
        aero: None,
    };
    // The menu below knows which of its entries is open (XP's Start menu fills All Programs then).
    let parent = with_app(|app| {
        app.menus.push(popup);
        let parent = app.menus.get_mut(level)?;
        parent.menu.open_child = Some(index);
        Some(parent.hwnd)
    })
    .flatten();
    if let Some(parent) = parent {
        repaint(parent);
    }
    if layered {
        // A layered window shows nothing until it is given its picture.
        present(hwnd);
    }
    // Opened by a key on its first entry: a scrolling menu shows it.
    if highlight_first {
        reveal_hover(level + 1);
    }
    // SAFETY: our own window, shown without taking the focus from the root menu.
    unsafe { ShowWindow(hwnd, SW_SHOWNA) };
    // Under the Monitor Lines at once (brief 102).
    crate::monitor_lines::raise();
}

/// Which of the Start menu's long menus `kind` is (`start::long_rule`).
fn long_kind(kind: &Kind) -> LongKind {
    match kind {
        Kind::Folder(Tree::Programs, _) => LongKind::Programs,
        Kind::Folder(Tree::Favorites, _) => LongKind::Favorites,
        Kind::Test(_) => LongKind::Programs,
        _ => LongKind::Other,
    }
}

/// How `kind` goes on when it is longer than the screen in the bar's look, and where it was last
/// scrolled to (Windows 98 reopened a menu where it was left: survey part 1, 3).
fn long_of(kind: &Kind) -> (Long, i32) {
    with_app(|app| {
        let long = start::long_rule(app.era, long_kind(kind), app.start_options.scroll_programs);
        let offset = scroll_key(app, kind).and_then(|key| app.menu_scroll.get(&key).copied()).unwrap_or(0);
        (long, offset)
    })
    .unwrap_or((Long::Columns { own_widths: true }, 0))
}

/// Between the names of a folder's path in a scroll place's key (no file name holds it).
const KEY_SEP: char = '\u{1F}';

/// The name under which a menu's scroll place is remembered while the bar runs: by what the menu
/// is, never by where it stands (brief 92): a folder by the names of its path in its tree, the
/// Start menu, Documents, Settings and Find by what they are. The lists of a task button or of
/// Quick Launch are not remembered. Never shown or logged.
fn scroll_key(app: &crate::bar::App, kind: &Kind) -> Option<String> {
    match kind {
        Kind::Folder(tree, path) => {
            let (root, name) = match tree {
                Tree::Programs => (&app.start_programs, "Programs"),
                Tree::Favorites => (&app.start_favorites, "Favorites"),
            };
            let mut key = name.to_string();
            for k in 1..=path.len() {
                key.push(KEY_SEP);
                key.push_str(&root.folder_at(&path[..k])?.name);
            }
            Some(key)
        }
        Kind::Start => Some("Start".to_string()),
        Kind::Documents(_) => Some("Documents".to_string()),
        Kind::Fixed(entry) => Some(format!("{entry:?}")),
        _ => None,
    }
}

/// Remembers where the menu at `level` is scrolled to (`scroll_key`).
fn remember(app: &mut crate::bar::App, level: usize, offset: i32) {
    if let Some(key) = app.menus.get(level).and_then(|p| scroll_key(app, &p.kind)) {
        app.menu_scroll.insert(key, offset);
    }
}

/// Whether the menu a scroll place's key names is still there (its folders read anew), by the exact
/// names the key was stored under (`scroll_key`), so a folder renamed only in case drops its place
/// (brief 94).
fn place_still_there(app: &crate::bar::App, key: &str) -> bool {
    let mut names = key.split(KEY_SEP);
    let root = match names.next() {
        Some("Programs") => &app.start_programs,
        Some("Favorites") => &app.start_favorites,
        _ => return true,
    };
    let mut folder = root;
    for name in names {
        match folder.folders.iter().find(|f| f.name == name) {
            Some(next) => folder = next,
            None => return false,
        }
    }
    true
}
/// A menu's window at `rect`; `layered`: one whose picture carries see-through pixels (brief 125:
/// a wholly see-through pixel lets the pointer through to what is behind, as Windows does).
fn create(owner: HWND, rect: Rect, submenu: bool, layered: bool) -> Option<HWND> {
    let class = wide(MENU_CLASS);
    let ex = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | if submenu { WS_EX_NOACTIVATE } else { 0 } | if layered { WS_EX_LAYERED } else { 0 };
    // SAFETY: a registered class; the bar owns the menus so they stay above it.
    let hwnd = unsafe {
        CreateWindowExW(
            ex,
            class.as_ptr(),
            null(),
            WS_POPUP,
            rect.x,
            rect.y,
            rect.w,
            rect.h,
            owner,
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        )
    };
    if hwnd.is_null() {
        log_win32("CreateWindowExW(menu)");
        return None;
    }
    // DWM's glass shows no window above it: the bar's glass reads leave every menu out (the bar's
    // menu, over its top rows, stood blurred in it as a glow round the menu, 2026-12-09).
    crate::glass::leave_out(hwnd);
    Some(hwnd)
}

/// Under Aero, 7's Start menu's glass: the screen behind its window's glass part (blurred and
/// tinted; the window left out of the screen's reads while it shows: `glass::leave_out`), and its
/// monitor; the plain colour when the screen cannot be read. Never waited for: read on the glass's
/// thread (`glass::glass_over`), the menu's window `hwnd` hears when it is (`WM_MENU_GLASS`) and the
/// plain colour stands in until then; the second element says whether it is the glass read.
/// shortcut: read once as the menu opens (Windows' follows what changes behind it), read again on
/// a change behind it if that shows.
/// Above size 2 the menu is drawn at its 1x pixels and enlarged (`popup_scale`): its glass is read
/// for its body on the screen, at those 1x pixels (`glass::glass_enlarged`), and laid under it
/// there (`new_picture`).
fn seven_glass(bar: HWND, hwnd: HWND, menu: &Menu, rect: Rect, colors: MenuColors) -> Option<((Framebuffer, Rect), bool)> {
    let (monitor, color, clear, factor) = colors;
    let body = factor.rect(bevel_core::seven_start::glass_rect(menu)?);
    let r = Rect::new(rect.x + body.x, rect.y + body.y, body.w, body.h);
    let (glass, ready) = crate::glass::glass_over(bar, hwnd, WM_MENU_GLASS, r, &monitor, color, clear, factor)
        .or_else(|| crate::glass::glass_over(bar, hwnd, WM_MENU_GLASS, r, &monitor, color, false, factor))?;
    let m = Rect::new(monitor.left, monitor.top, monitor.right - monitor.left, monitor.bottom - monitor.top);
    Some(((glass, m), ready))
}

/// The bar's monitor, Aero's colour and transparency, and the factor 7's Start menu is enlarged by
/// (1 up to size 2), as the menu's glass is read with them.
type MenuColors = (windows_sys::Win32::Foundation::RECT, bevel_core::seven::glass::Colorization, bool, Scale);

fn menu_colors() -> Option<MenuColors> {
    with_app(|app| (app.monitor, app.seven_color, app.seven_transparency, popup_scale(app, MenuStyle::SevenStart)))
}

/// The glass's thread read 7's Start menu's glass (`WM_MENU_GLASS`): laid under the menu, which
/// is presented again.
fn seven_glass_read(hwnd: HWND) {
    let Some(colors) = menu_colors() else { return };
    let bar = BAR_HWND.load(Ordering::SeqCst) as HWND;
    let Some((menu, rect)) = with_app(|app| app.menus.iter().find(|p| p.hwnd == hwnd && p.aero.is_some()).map(|p| (p.menu.clone(), p.rect))).flatten() else {
        return;
    };
    let Some((aero, true)) = seven_glass(bar, hwnd, &menu, rect, colors) else { return };
    with_app(|app| {
        if let Some(p) = app.menus.iter_mut().find(|p| p.hwnd == hwnd) {
            p.aero = Some(aero);
        }
    });
    repaint(hwnd);
}

/// Takes a menu's window off the windows the glass reads leave out, before it goes (`create`).
fn let_in(popup: &Popup) {
    crate::glass::let_in(popup.hwnd);
}

/// Closes every open menu. With `give_back_focus`, the window that had the focus before
/// gets it back (after Esc or a bar command; not when the user clicked another window or
/// started a program, which should keep the focus).
pub fn close(give_back_focus: bool) {
    let menus = with_app(|app| std::mem::take(&mut app.menus)).unwrap_or_default();
    let Some(root) = menus.first() else {
        return;
    };
    // SAFETY: plain Win32 calls; `previous` is checked to still exist.
    unsafe {
        for popup in menus.iter().rev() {
            let_in(popup);
            DestroyWindow(popup.hwnd);
        }
        // The focus goes back only once the menus are gone: destroying the active menu hands the
        // activation to its owner, the bar, which took it from the window given the focus before
        // (found by brief 94's live try: the bar stayed in front). Brought forward the way the
        // menu came forward (`util::bring_forward`: direct, else with the input joined).
        if give_back_focus && !root.previous.is_null() && IsWindow(root.previous) != 0 {
            crate::util::bring_forward(root.previous);
        }
        if root.shows_on_bar() {
            InvalidateRect(BAR_HWND.load(Ordering::SeqCst) as HWND, null(), 0); // Start (or the "»") pops back up
        }
    }
}

/// Takes every open menu off the screen at once, as Windows does at a click, and pops the Start
/// button back up, without giving up the focus: the windows stay, with nothing left of their
/// shape, until `destroy`. So a program started in between may still come to the front, and
/// the menu no longer waits on the screen while the program starts.
fn vanish() -> Vec<Popup> {
    let menus = with_app(|app| std::mem::take(&mut app.menus)).unwrap_or_default();
    for popup in &menus {
        if popup.layered {
            // (XP's and 7's Start menus: wholly see-through, the pointer passing them by)
            crate::layered::vanish(popup.hwnd);
            continue;
        }
        // SAFETY: our own windows; the system owns the region from here on.
        unsafe { SetWindowRgn(popup.hwnd, CreateRectRgn(0, 0, 0, 0), 1) };
    }
    if menus.first().is_some_and(Popup::shows_on_bar) {
        let bar = BAR_HWND.load(Ordering::SeqCst) as HWND;
        // SAFETY: our own window, painted now (the program may take a moment to start).
        unsafe {
            InvalidateRect(bar, null(), 0);
            UpdateWindow(bar);
        }
    }
    menus
}

/// Closes menus that `vanish` took off the screen (the focus is not given back).
fn destroy(menus: Vec<Popup>) {
    for popup in menus.iter().rev() {
        let_in(popup);
        // SAFETY: our own windows.
        unsafe { DestroyWindow(popup.hwnd) };
    }
}

/// Closes the menus at `level` and deeper (keeps the ones below).
fn close_from(level: usize) {
    let (closing, parent) = with_app(|app| {
        let closing = app.menus.split_off(level.min(app.menus.len()));
        // The menu below has no entry open now (XP's Start menu: All Programs unfilled).
        let parent = level.checked_sub(1).and_then(|l| app.menus.get_mut(l)).filter(|p| !closing.is_empty() && p.menu.open_child.is_some()).map(|p| {
            p.menu.open_child = None;
            p.hwnd
        });
        (closing, parent)
    })
    .unwrap_or_default();
    for popup in closing.iter().rev() {
        let_in(popup);
        // SAFETY: our own windows.
        unsafe { DestroyWindow(popup.hwnd) };
    }
    if let Some(parent) = parent {
        repaint(parent);
    }
}

/// Which level of the stack `hwnd` is.
fn level_of(hwnd: HWND) -> Option<usize> {
    with_app(|app| app.menus.iter().position(|p| p.hwnd == hwnd)).flatten()
}

/// The deepest open menu (where the keys act).
fn deepest() -> Option<usize> {
    with_app(|app| app.menus.len().checked_sub(1)).flatten()
}

/// What choosing an entry of a menu does, beyond opening a submenu.
enum Action {
    /// A command of the bar's menu; true if Shift was held.
    BarCommand(BarCommand, bool),
    /// The Theme menu's entry (`bevel_core::theme::LOOKS`).
    Theme(usize),
    Colors(usize),
    Size(Scale),
    /// The Monitor Lines submenu's entry, by its index.
    MonitorLines(usize),
    Window(u64),
    WindowCommand(u64, WindowCommand),
    GroupCommand(Vec<u64>, GroupCommand),
    Open(String),
    /// A Start menu entry without a submenu (Run, Shut Down, ...), by its index.
    Start(usize),
    Target(start::Target),
    /// An entry of the speaker's menu, by its index.
    Speaker(usize),
    /// An entry of Windows 7's speaker menu.
    SevenSpeaker(volume::SevenSpeaker),
    /// A desktop command, and the ticket of the icons it acts on (0: none).
    Desktop(bevel_core::desktop::DesktopCommand, u32),
    /// An entry of the menu on a Quick Launch icon, and the icon.
    QuickItem(crate::quick_launch::Target, bevel_core::quick_launch::IconEntry),
    /// A language of Windows 7's language menu, for the window that was in front.
    Language(u64, isize),
}

/// Runs entry `index` of the menu at `level`.
fn choose(level: usize, index: usize) {
    let Some((kind, entry_kind, era, opts, xp_item, seven_item)) = with_app(|app| {
        let popup = app.menus.get(level)?;
        let entry = popup.menu.entries.get(index).filter(|e| e.choosable())?;
        let xp_item = matches!(popup.kind, Kind::XpStart(..)).then(|| bevel_core::xp_start::item_at(&popup.menu, index)).flatten();
        let seven_item = matches!(popup.kind, Kind::SevenStart(..)).then(|| bevel_core::seven_start::item_at(&popup.menu, index)).flatten();
        Some((popup.kind.clone(), entry.kind, app.era, app.start_options, xp_item, seven_item))
    })
    .flatten() else {
        return; // a separator or a grayed-out entry: nothing happens
    };
    if entry_kind == EntryKind::Submenu {
        open_child(level, index, false);
        return;
    }
    // The live test's menu: its entries start nothing, and the window that was in front gets the
    // focus back, as after Esc (brief 94).
    if let Kind::Test(path) = &kind {
        close(true);
        log(&format!("test long menu: entry {index} of level {} chosen (it starts nothing)", path.len()));
        return;
    }
    let action = match kind {
        Kind::BarMenu(..) | Kind::BarOwn(_) => {
            let entry = match kind {
                Kind::BarMenu(clock, newer, seven) => bar_menu::entry_in(era, clock, newer, seven, index),
                Kind::BarOwn(own) => bar_menu::own_entry(own, index),
                _ => None,
            };
            let Some(BarEntry::Command(command)) = entry else {
                return;
            };
            // SAFETY: a plain query.
            let shift = unsafe { GetKeyState(i32::from(VK_SHIFT)) } < 0;
            Action::BarCommand(command, shift)
        }
        Kind::Theme => match bar_menu::theme_at(index) {
            Some(_) => Action::Theme(index),
            None => return,
        },
        Kind::Colors => match bar_menu::colors_at(index) {
            Some(_) => Action::Colors(index),
            None => return,
        },
        Kind::Size => match bar_menu::size_at(index) {
            Some(scale) => Action::Size(scale),
            None => return,
        },
        Kind::MonitorLines => match bar_menu::monitor_lines_at(index) {
            Some(_) => Action::MonitorLines(index),
            None => return,
        },
        Kind::Windows(windows) => match windows.get(index) {
            Some(&id) => Action::Window(id),
            None => return,
        },
        Kind::WindowMenu(id) => match window_menu::command_at(index) {
            Some(command) => Action::WindowCommand(id, command),
            None => return,
        },
        // Windows 3.1's system menu on a minimized window's icon: the window menu's seven, then
        // Switch To... (the Task List).
        Kind::Win31System(_, target) if !crate::win31::still(target) => {
            close(false);
            return;
        }
        Kind::Win31System(id, _) => match window_menu::command_at(index) {
            Some(command) => Action::WindowCommand(id, command),
            None if index == WIN31_SWITCH_TO => {
                close(false);
                crate::task_list::open(None);
                return;
            }
            None => return,
        },
        Kind::GroupMenu(windows) => match window_menu::group_command_at(index) {
            Some(command) => Action::GroupCommand(windows, command),
            None => return,
        },
        Kind::Start if start::entry_at(era, opts, index).is_some() => Action::Start(index),
        Kind::Start => return,
        // XP's Start menu (brief 112): a program is started (and counted), the rest goes where the
        // classic Start menu's matching entry goes (`bar::xp_start_action`).
        Kind::XpStart(pinned, often) => match xp_item {
            Some(bevel_core::xp_start::Item::Pinned(i)) => match pinned.get(i) {
                Some(target) => Action::Open(target.clone()),
                None => return,
            },
            Some(bevel_core::xp_start::Item::Often(i)) => match often.get(i) {
                Some(target) => {
                    let name = with_app(|app| app.menus.get(level).and_then(|p| p.menu.entries.get(index)).map(|e| e.label.clone())).flatten().unwrap_or_default();
                    crate::often::count(&name, target);
                    Action::Open(target.clone())
                }
                None => return,
            },
            Some(item) => match crate::bar::xp_start_place(item) {
                // XP folder windows: My Computer and the folders in Bevel95's own XP window.
                Some(place) if let Some(folder) = crate::bar::xp_own_folder(item) => {
                    close(false);
                    if !crate::desktop::open_in_folder_window(&folder) {
                        window_list::launch(&place);
                    }
                    return;
                }
                // A folder or Windows' own window: as the classic entries open theirs.
                Some(place) => Action::Open(place),
                None => {
                    close(false);
                    crate::bar::xp_start_action(item);
                    return;
                }
            },
            None => return,
        },
        // 7's Start menu (brief 114): a program is started (and counted); a place opens as the
        // classic entries' do; the search box, Shut down and its arrow as `bar::seven_start_action`.
        Kind::SevenStart(often) => match seven_item {
            Some(bevel_core::seven_start::Item::Program(i)) => match often.get(i) {
                Some(target) => {
                    let name = with_app(|app| app.menus.get(level).and_then(|p| p.menu.entries.get(index)).map(|e| e.label.clone())).flatten().unwrap_or_default();
                    crate::often::count(&name, target);
                    Action::Open(target.clone())
                }
                None => return,
            },
            // All Programs opened in place (brief 120): a folder opens or closes in the list, a
            // program starts (and is counted); Back shows the programs again.
            Some(bevel_core::seven_start::Item::Row(i)) => {
                let row = with_app(|app| app.menus.get(level)?.menu.seven_list.as_ref()?.rows.get(i).cloned()).flatten();
                match row {
                    Some(r) if r.folder => {
                        seven_toggle(level, i, None);
                        return;
                    }
                    Some(r) => {
                        let target = with_app(|app| {
                            let item = app.start_programs.folder_at(&r.path)?.items.get(r.item?)?;
                            Some((item.name.clone(), item.target.clone()))
                        })
                        .flatten();
                        match target {
                            Some((name, target)) => {
                                crate::often::count(&name, &target);
                                Action::Open(target)
                            }
                            None => return,
                        }
                    }
                    None => return,
                }
            }
            Some(bevel_core::seven_start::Item::Back) => {
                seven_back(level);
                return;
            }
            // The search (2026-12-10): a result, a header or "See more results"; a click in the
            // box only puts the caret there (Windows 7), so nothing happens.
            Some(bevel_core::seven_start::Item::Result(i)) => {
                seven_search_choose(level, i);
                return;
            }
            Some(bevel_core::seven_start::Item::Search) if seven_root(level) => return,
            Some(item) => match crate::bar::seven_start_place(item) {
                // Vista/7 places open in our own Explorer, never Windows 11's.
                Some(place) if let Some(folder) = crate::bar::seven_own_folder(item) => {
                    close(false);
                    if !crate::desktop::open_in_folder_window(&folder) {
                        window_list::launch(&place);
                    }
                    return;
                }
                Some(place) => Action::Open(place),
                None => {
                    close(false);
                    crate::bar::seven_start_action(item);
                    return;
                }
            },
            None => return,
        },
        // Vista's power menu: Lock, Switch User and Sleep at once; Restart, Shut Down and Log Off
        // through their question (`dialogs::vista_power`).
        Kind::VistaPower => {
            let Some(choice) = bevel_core::seven_start::vista_power_at(index) else {
                return;
            };
            close(false);
            crate::dialogs::vista_power(choice);
            return;
        }
        Kind::Folder(tree, path) => {
            let target = with_app(|app| match app.start_tree(tree).folder_at(&path)?.entry(index)? {
                Entry::Item(item) => Some((item.name.clone(), item.target.clone())),
                Entry::Folder(_) => None,
            });
            match target.flatten() {
                Some((name, target)) => {
                    // A program of the Programs menu: counted for XP's Start menu (brief 112).
                    if tree == Tree::Programs {
                        crate::often::count(&name, &target);
                    }
                    Action::Open(target)
                }
                None => return,
            }
        }
        Kind::Documents(documents) => match start::documents_entry(era, documents.len(), index) {
            Some(DocumentsEntry::MyDocuments) => match start_menu::documents_folder() {
                Some(dir) => Action::Open(dir.display().to_string()),
                None => return,
            },
            Some(DocumentsEntry::Document(i)) => Action::Open(documents[i].target.clone()),
            None => return,
        },
        Kind::XpDocuments(documents) => match documents.get(index) {
            Some(document) => Action::Open(document.target.clone()),
            None => return,
        },
        Kind::Fixed(entry) => match start::fixed_target(entry, era, index) {
            Some(target) => Action::Target(target),
            None => return,
        },
        Kind::Speaker => Action::Speaker(index),
        Kind::SevenSpeaker => match volume::seven_speaker_entry(index) {
            Some(entry) => Action::SevenSpeaker(entry),
            None => return,
        },
        Kind::SevenNetwork => match bevel_core::status::seven_network_command(index) {
            Some(bevel_core::status::NetworkCommand::Troubleshoot) => Action::Open(crate::status::TROUBLESHOOT.to_string()),
            Some(_) => Action::Open(crate::status::SHARING_CENTER.to_string()),
            None => return,
        },
        Kind::SevenOrb => match bar_menu::seven_orb_entry(index) {
            Some(command) => Action::BarCommand(command, false),
            None => return,
        },
        Kind::SevenShowDesktop => match bar_menu::seven_show_desktop_entry(index) {
            Some(command) => Action::BarCommand(command, false),
            None => return,
        },
        Kind::Network => match bevel_core::status::network_command(era, index) {
            Some(bevel_core::status::NetworkCommand::Status) => Action::Open(crate::status::NETWORK_STATUS.to_string()),
            Some(bevel_core::status::NetworkCommand::Connections) => Action::Open(crate::status::connections()),
            _ => return,
        },
        Kind::Power => {
            Action::Open(if index == 0 { crate::status::power_options() } else { crate::status::POWER_METER.to_string() })
        }
        Kind::Desktop => match with_app(|app| {
            if app.bar_style.is_seven_like() {
                match bevel_core::desktop::entry_at_later(app.bar_style, DESKTOP_UNDO.load(std::sync::atomic::Ordering::SeqCst), index) {
                    Some(bevel_core::desktop::LaterEntry::Command(command)) => Some(command),
                    _ => None,
                }
            } else {
                match bevel_core::desktop::entry_at_with_undo(app.era, DESKTOP_UNDO.load(std::sync::atomic::Ordering::SeqCst), index) {
                    Some(bevel_core::desktop::Entry::Command(command)) => Some(command),
                    _ => None,
                }
            }
        })
        .flatten()
        {
            Some(command) => Action::Desktop(command, 0),
            _ => return,
        },
        Kind::DesktopView => match bevel_core::desktop::view_at_later(index) {
            Some(command) => Action::Desktop(command, 0),
            None => return,
        },
        Kind::DesktopSort => match bevel_core::desktop::sort_at_later(index) {
            Some(command) => Action::Desktop(command, 0),
            None => return,
        },
        Kind::DesktopArrange => match bevel_core::desktop::arrange_at(index) {
            Some(command) => Action::Desktop(command, 0),
            None => return,
        },
        Kind::DesktopNew => match bevel_core::desktop::new_at(index) {
            Some(command) => Action::Desktop(command, 0),
            None => return,
        },
        Kind::DesktopOwn(newer) => match bevel_core::desktop::own_at_for(index, newer) {
            Some(command) => Action::Desktop(command, 0),
            None => return,
        },
        Kind::DesktopItem(kinds, ticket, offer) => match if with_app(|app| app.bar_style.is_seven_like()).unwrap_or(false) {
            bevel_core::desktop::later_item_at_offering(&kinds, offer, index)
        } else {
            bevel_core::desktop::desktop_item_at_offering(&kinds, offer, index)
        } {
            Some(command) => Action::Desktop(command, ticket),
            None => return,
        },
        Kind::OwnIcon => match bevel_core::tray_icon::command_at(index) {
            Some(command) => Action::BarCommand(command, false),
            None => return,
        },
        Kind::Toolbars => match bar_menu::toolbars_entry(index) {
            Some(command) => Action::BarCommand(command, false),
            None => return,
        },
        Kind::Band => {
            use bevel_core::quick_launch::BandEntry;
            let command = match bevel_core::quick_launch::band_entry(era, index) {
                Some(BandEntry::Refresh) => BarCommand::QuickLaunchRefresh,
                Some(BandEntry::Open) => BarCommand::QuickLaunchOpen,
                Some(BandEntry::Close) => BarCommand::QuickLaunchClose,
                Some(BandEntry::AdjustDateTime) => BarCommand::AdjustDateTime,
                Some(BandEntry::Properties) => BarCommand::Properties,
                _ => return,
            };
            Action::BarCommand(command, false)
        }
        Kind::QuickItem(target, shortcut) => match bevel_core::quick_launch::icon_entry(shortcut, index) {
            Some(entry) => Action::QuickItem(target, entry),
            None => return,
        },
        // A row of the list starts the icon it was made for, as the icon's Open does (only while
        // that icon is still on the band: `bar::quick_item_command`).
        Kind::QuickList(targets) => match bevel_core::quick_launch::list_choice(&targets, index, |_| true) {
            Some(target) => Action::QuickItem(target, bevel_core::quick_launch::IconEntry::Open),
            None => return,
        },
        // Handled above (it starts nothing).
        Kind::Test(_) => return,
        Kind::Language(front, languages) => match languages.get(index) {
            Some(&hkl) => Action::Language(front, hkl),
            None => return,
        },
    };
    let bar = BAR_HWND.load(Ordering::SeqCst) as HWND;
    match action {
        // A bar command: close (focus back where it was), then let the bar carry it out.
        Action::BarCommand(command, shift) => {
            close(true);
            // SAFETY: posting to our own bar window.
            unsafe { PostMessageW(bar, WM_BAR_COMMAND.id(), command.code(), LPARAM::from(shift)) };
        }
        // The desktop's commands, the same way.
        Action::Desktop(command, ticket) => {
            close(true);
            // SAFETY: posting to our own bar window.
            unsafe { PostMessageW(bar, crate::bar::wm_desktop_command(), command.code(), crate::desktop::command_param(ticket, false)) };
        }
        Action::Theme(index) => {
            close(true);
            // SAFETY: posting to our own bar window.
            // (the look by its code, `theme::look_code`: the menu's places change when Vista is offered)
            let code = bar_menu::theme_at(index).map_or(0, |(era, style)| bevel_core::theme::look_code(era, style));
            unsafe { PostMessageW(bar, WM_BAR_THEME.id(), code, 0) };
        }
        Action::Colors(index) => {
            close(true);
            // SAFETY: posting to our own bar window.
            unsafe { PostMessageW(bar, WM_BAR_COLORS.id(), index, 0) };
        }
        Action::MonitorLines(index) => {
            close(true);
            // SAFETY: posting to our own bar window.
            unsafe { PostMessageW(bar, crate::bar::WM_BAR_MONITOR_LINES.id(), index, 0) };
        }
        Action::Size(scale) => {
            close(true);
            let (wparam, lparam) = crate::bar::size_message(scale);
            // SAFETY: posting to our own bar window.
            unsafe { PostMessageW(bar, WM_BAR_SIZE.id(), wparam, lparam) };
        }
        // A window from an app's list: close, and bring that window to the front.
        Action::Window(id) => {
            close(false);
            // (A window in the list is always brought forward, minimized or not: the list has
            // no "minimize the one in front".)
            window_list::activate(id as HWND);
            with_app(|app| app.activated = Some((id, std::time::Instant::now())));
        }
        // While our (vanished) menu still has the focus, so the window may take it.
        Action::WindowCommand(id, command) => {
            let menus = vanish();
            window_list::window_command(id as HWND, command);
            destroy(menus);
        }
        Action::GroupCommand(windows, command) => {
            close(command == GroupCommand::Minimize);
            let windows: Vec<HWND> = windows.iter().map(|&id| id as HWND).collect();
            window_list::group_command(&windows, command);
        }
        // The menus go at the click, as in Windows; the program or document starts while our
        // vanished menu still has the focus (so it may come to the front), then the menus close
        // without taking the focus back.
        Action::Open(target) => open_entry(target, false),
        Action::Target(target) => {
            let menus = vanish();
            start_menu::open_target(target);
            destroy(menus);
        }
        // Windows' volume mixer or Sound settings, the same way.
        Action::Speaker(index) => {
            let menus = vanish();
            if index == 0 {
                crate::volume_popup::open_mixer();
            } else {
                crate::volume_popup::open_sound_settings();
            }
            destroy(menus);
        }
        Action::SevenSpeaker(entry) => {
            let menus = vanish();
            match entry {
                volume::SevenSpeaker::Mixer => crate::volume_popup::open_mixer(),
                volume::SevenSpeaker::Sound(page) => crate::volume_popup::open_sound_page(page),
            }
            destroy(menus);
        }
        // The focus goes back to the window that was in front, then that window switches.
        Action::Language(front, hkl) => {
            close(true);
            crate::language::switch(front as HWND, hkl);
        }
        // An icon's Open starts it while the vanished menu still has the focus (so the program may
        // come to the front); Delete and Properties after the menu has closed.
        Action::QuickItem(target, entry) => {
            let menus = vanish();
            crate::bar::quick_item_command(&target, entry);
            destroy(menus);
        }
        // Run, Shut Down and the like: the bar carries them out once the menu is gone.
        Action::Start(index) => {
            close(false);
            // SAFETY: posting to our own bar window.
            unsafe { PostMessageW(bar, WM_START_ACTION.id(), index, 0) };
        }
    }
}

/// The first (or last) entry that can be highlighted.
fn first_entry(menu: &Menu, style: MenuStyle, from_top: bool) -> Option<usize> {
    let selectable = |&i: &usize| menu.selectable(i, style);
    if from_top { (0..menu.entries.len()).find(selectable) } else { (0..menu.entries.len()).rev().find(selectable) }
}

/// The menu entry under a point in a menu window (screen pixels from its corner).
fn entry_at(hwnd: HWND, x: i32, y: i32) -> Option<usize> {
    with_app(|app| {
        let popup = app.menus.iter().find(|p| p.hwnd == hwnd)?;
        let (s, l) = (popup_scale(app, popup.style), &popup.layout);
        l.hit(&popup.menu, popup.style, s.old_in(x, l.width), s.old_in(y, l.height))
    })
    .flatten()
}

/// Whether a point of the menu at `hwnd` (its window's pixels) is on 7's Start menu's user picture
/// (not Vista's: its tile keeps no click).
fn on_account_picture(hwnd: HWND, x: i32, y: i32) -> bool {
    with_app(|app| {
        let popup = app.menus.iter().find(|p| p.hwnd == hwnd)?;
        let (s, l) = (popup_scale(app, popup.style), &popup.layout);
        let (x, y) = (s.old_in(x, l.width), s.old_in(y, l.height));
        let seven = matches!(popup.kind, Kind::SevenStart(..)) && !popup.menu.seven.is_some_and(|s| s.vista);
        Some(seven && bevel_core::seven_start::on_picture(&popup.menu, x, y))
    })
    .flatten()
    .unwrap_or(false)
}

/// Highlights `entry` (or nothing) in the menu at `level`. Returns true if that changed it.
fn set_hover(level: usize, entry: Option<usize>) -> bool {
    let changed = with_app(|app| match app.menus.get_mut(level) {
        Some(popup) if popup.menu.hover != entry => {
            popup.menu.hover = entry;
            Some(popup.hwnd)
        }
        _ => None,
    })
    .flatten();
    if let Some(hwnd) = changed {
        repaint(hwnd);
    }
    changed.is_some()
}

fn mouse_move(hwnd: HWND, x: i32, y: i32) {
    let Some(level) = level_of(hwnd) else {
        return;
    };
    let arm = with_app(|app| match app.menus.get_mut(level) {
        Some(popup) if !popup.tracking => {
            popup.tracking = true;
            true
        }
        _ => false,
    })
    .unwrap_or(false);
    if arm {
        let mut track = TRACKMOUSEEVENT {
            cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
            dwFlags: TME_LEAVE,
            hwndTrack: hwnd,
            dwHoverTime: 0,
        };
        // SAFETY: a correctly sized struct for our own window.
        unsafe { TrackMouseEvent(&mut track) };
    }
    // A scrolling menu's strip under the pointer: it steps after a moment, and on while the
    // pointer rests there (98 draws the strip sunken meanwhile).
    let strip = strip_at(hwnd, x, y);
    if set_strip(level, strip) {
        match strip {
            Some(_) => {
                let first = with_app(|app| app.menus[level].layout.scroll.map(|s| paint::scroll_pace(s.flat).0)).flatten();
                // SAFETY: a timer on our own window.
                unsafe { SetTimer(hwnd, SCROLL_TIMER, first.unwrap_or(150), None) };
            }
            // SAFETY: our own window's timer.
            None => unsafe {
                KillTimer(hwnd, SCROLL_TIMER);
            },
        }
    }
    if set_hover(level, entry_at(hwnd, x, y)) {
        seven_search_pointer(level);
        // Hovering decides after a moment whether a submenu opens or closes (XP's Start menu and
        // its fold-outs: XP's menu delay, `XP_HOVER_MS`; Aero's All Programs after its own longer
        // moment).
        let (xp, all) = with_app(|app| {
            let Some(popup) = app.menus.get(level) else {
                return (false, false);
            };
            let xp = matches!(popup.style, MenuStyle::XpStart | MenuStyle::XpCascade);
            // (under Aero only: Basic and Vista keep the usual delay)
            let all = matches!(popup.kind, Kind::SevenStart(..))
                && popup.menu.seven.is_some_and(|s| s.aero && !s.vista)
                && popup.menu.hover.and_then(|i| bevel_core::seven_start::item_at(&popup.menu, i)) == Some(bevel_core::seven_start::Item::AllPrograms);
            (xp, all)
        })
        .unwrap_or((false, false));
        let ms = if all {
            bevel_core::seven_start::ALL_PROGRAMS_HOVER_MS
        } else if xp {
            XP_HOVER_MS
        } else {
            HOVER_MS
        };
        // SAFETY: a timer on our own window.
        unsafe { SetTimer(hwnd, HOVER_TIMER, ms, None) };
    }
}

/// The strip of a scrolling menu under a point in its window (screen pixels from its corner).
fn strip_at(hwnd: HWND, x: i32, y: i32) -> Option<Strip> {
    with_app(|app| {
        let popup = app.menus.iter().find(|p| p.hwnd == hwnd)?;
        let (s, l) = (popup_scale(app, popup.style), &popup.layout);
        l.strip_at(s.old_in(x, l.width), s.old_in(y, l.height))
    })
    .flatten()
}

/// Marks `strip` (or none) as the one under the pointer in the menu at `level`. True if that
/// changed it. The window is painted again only where that shows (98's sunken strip; Windows
/// 2000's flat strips look the same: brief 92).
fn set_strip(level: usize, strip: Option<Strip>) -> bool {
    let changed = with_app(|app| {
        let popup = app.menus.get_mut(level)?;
        let scroll = popup.layout.scroll.as_mut()?;
        (scroll.hot != strip).then(|| {
            scroll.hot = strip;
            (popup.hwnd, !scroll.flat)
        })
    })
    .flatten();
    if let Some((hwnd, true)) = changed {
        repaint(hwnd);
    }
    changed.is_some()
}

/// The pointer has rested on a strip for a step: the menu scrolls one step toward it (a submenu it
/// had open closes); at the end the strip goes, and so does the timer. The place is remembered
/// while the bar runs, so the menu reopens where it was left (98, measured).
fn scroll_step(hwnd: HWND) {
    let Some(level) = level_of(hwnd) else {
        // SAFETY: our own window's timer.
        unsafe { KillTimer(hwnd, SCROLL_TIMER) };
        return;
    };
    let stepped = with_app(|app| {
        let popup = app.menus.get_mut(level)?;
        let scroll = popup.layout.scroll.as_mut()?;
        let strip = scroll.hot?;
        let moved = scroll.step(strip, paint::scroll_step(scroll));
        if !scroll.shows(strip) {
            scroll.hot = None;
        }
        let (offset, repeat, going) = (scroll.offset, paint::scroll_pace(scroll.flat).1, scroll.hot.is_some());
        remember(app, level, offset);
        Some((moved, repeat, going))
    })
    .flatten();
    let Some((moved, repeat, going)) = stepped else {
        // SAFETY: our own window's timer.
        unsafe { KillTimer(hwnd, SCROLL_TIMER) };
        return;
    };
    if moved {
        close_from(level + 1);
        repaint(hwnd);
    }
    // SAFETY: our own window's timer (set anew: the pace after the first step).
    unsafe {
        if going {
            SetTimer(hwnd, SCROLL_TIMER, repeat, None);
        } else {
            KillTimer(hwnd, SCROLL_TIMER);
        }
    }
}

/// The highlighted entry of the menu at `level` is brought into view (a key chose it), and the
/// place remembered.
fn reveal_hover(level: usize) {
    let hwnd = with_app(|app| {
        let popup = app.menus.get_mut(level)?;
        let i = popup.menu.hover?;
        if !popup.layout.reveal(i) {
            return None;
        }
        let offset = popup.layout.scroll.map_or(0, |s| s.offset);
        remember(app, level, offset);
        Some(app.menus[level].hwnd)
    })
    .flatten();
    if let Some(hwnd) = hwnd {
        close_from(level + 1);
        repaint(hwnd);
    }
}

/// The hover moment passed: open the hovered entry's submenu, or close one whose entry is
/// no longer hovered.
fn hover_settled(hwnd: HWND) {
    // SAFETY: our own window's timer.
    unsafe { KillTimer(hwnd, HOVER_TIMER) };
    let Some(level) = level_of(hwnd) else {
        return;
    };
    let Some((hover, is_submenu, open_for)) = with_app(|app| {
        let popup = app.menus.get(level)?;
        let hover = popup.menu.hover;
        let is_submenu = hover.is_some_and(|i| popup.menu.entries[i].kind == EntryKind::Submenu);
        Some((hover, is_submenu, app.menus.get(level + 1).and_then(|c| c.parent_entry)))
    })
    .flatten() else {
        return;
    };
    match hover {
        Some(i) if is_submenu && open_for != Some(i) => open_child(level, i, false),
        Some(i) if !is_submenu && open_for.is_some() && open_for != Some(i) => close_from(level + 1),
        _ => {}
    }
}

/// Once the keyboard is used, Windows 2000 shows the access keys too (95 and 98 always do).
fn show_keys() {
    let windows = with_app(|app| {
        app.menus
            .iter_mut()
            .filter(|p| !p.menu.show_keys)
            .map(|p| {
                p.menu.show_keys = true;
                p.hwnd
            })
            .collect::<Vec<_>>()
    })
    .unwrap_or_default();
    for hwnd in windows {
        repaint(hwnd);
    }
}

/// Vista's Start menu is open with nothing opened from it.
fn vista_root_deepest() -> bool {
    with_app(|app| app.menus.len() == 1 && matches!(app.menus[0].kind, Kind::SevenStart(..)) && app.menus[0].menu.seven.is_some_and(|s| s.vista)).unwrap_or(false)
}

/// Vista's Start menu (2026-12-09): Right from the left column goes to the right column's first
/// entry (the user's name), Left from the right column back to the left column's first entry (a
/// program, else All Programs). `None`: the key does what it does in every menu.
fn vista_column_key(vk: u16, hover: Option<usize>) -> Option<usize> {
    use bevel_core::seven_start::Item;
    if !vista_root_deepest() {
        return None;
    }
    with_app(|app| {
        let menu = &app.menus[0].menu;
        let item = hover.and_then(|i| bevel_core::seven_start::item_at(menu, i));
        let index_of = |want: Item| (0..menu.entries.len()).find(|&i| bevel_core::seven_start::item_at(menu, i) == Some(want));
        let left = matches!(item, None | Some(Item::Program(_) | Item::Row(_) | Item::Search | Item::Back));
        match vk {
            VK_RIGHT if left && menu.seven_list.is_none() => index_of(Item::User),
            VK_LEFT if !left && !matches!(item, Some(Item::AllPrograms)) => index_of(Item::Program(0)).or_else(|| index_of(Item::AllPrograms)),
            _ => None,
        }
    })
    .flatten()
}

// ---- Windows 7's Start menu search (`bevel_core::seven::search`, measured 2026-12-10) ----

/// The longest text the 7 Start menu's box takes (PROVISIONAL: MAX_PATH's characters).
const SEARCH_MOST_CHARS: usize = 259;

/// Whether `level` is the open 7 Start menu (the root).
fn seven_root(level: usize) -> bool {
    level == 0 && with_app(|app| app.menus.first().is_some_and(|p| matches!(p.kind, Kind::SevenStart(..)) && !p.menu.seven.is_some_and(|s| s.vista))).unwrap_or(false)
}

/// The text the 7 Start menu at `level` searches for (`None`: it is not searching).
fn seven_search_text(level: usize) -> Option<String> {
    with_app(|app| app.menus.get(level)?.menu.seven_search.as_ref().map(|s| s.text.clone())).flatten()
}

/// A character typed while the 7 Start menu is open goes into its search box (Windows 7: whatever
/// has the keys in the menu). False when no 7 Start menu has the keys.
fn seven_search_char(ch: char) -> bool {
    let Some(level) = deepest().filter(|&l| seven_root(l)) else {
        return false;
    };
    let mut text = seven_search_text(level).unwrap_or_default();
    // A search's text no longer than a path (the box shows its end).
    if text.chars().count() < SEARCH_MOST_CHARS {
        text.push(ch);
        seven_search_set(level, text);
    }
    true
}

/// The search's text becomes `text`. The first character makes the menu search (the whole menu
/// cross-fades, as Windows 7's does; the right column and the user tile go); empty, the menu is
/// itself again (fading back). Programs and Control Panel are found at once, files a moment later.
fn seven_search_set(level: usize, text: String) {
    let searching = seven_search_text(level).is_some();
    if text.is_empty() {
        crate::start_search::cancel();
        if searching {
            start_fade(level);
            seven_change(level, |menu| bevel_core::seven_start::set_search(menu, None));
            with_app(|app| {
                let scale = app.menus.get(level).map(|p| finals_scale(app, p.style))?;
                let Popup { kind, menu, layout, finals, .. } = app.menus.get_mut(level)?;
                *finals = start_finals(kind, menu, layout, scale);
                Some(())
            });
            if let Some(hwnd) = with_app(|app| app.menus.get(level).map(|p| p.hwnd)).flatten() {
                repaint(hwnd);
            }
        }
        return;
    }
    if !searching {
        close_from(level + 1);
        start_fade(level);
        with_app(|app| app.menus.get_mut(level).map(|p| p.finals.clear()));
    }
    let Some((tree, often, era, side, hwnd)) = with_app(|app| {
        let popup = app.menus.get(level)?;
        let Kind::SevenStart(often) = &popup.kind else {
            return None;
        };
        let q = popup.menu.seven.map_or(4, |s| s.quarters);
        Some((app.start_programs.clone(), often.clone(), app.era, 4 * q, popup.hwnd))
    })
    .flatten() else {
        return;
    };
    // Bevel95's own Quick Search commands are found too, as in Quick Search.
    let programs = bevel_core::find::with_commands(bevel_core::find::listed(bevel_core::find::programs(&tree), false));
    let mut wanted = Vec::new();
    let mut picture = |file: &str| {
        wanted.push((file.to_string(), side));
        crate::seven_store::picture_at(file, side).or_else(|| start_menu::file_icon(era, file))
    };
    let found = crate::start_search::programs(&programs, &text, &often, &mut picture);
    crate::seven_store::want_sized(crate::seven_store::Asker::MenuSized, &wanted);
    let panel = crate::start_search::control_panel(&text, start_menu::file_icon(era, &bevel_winkit::shell::system_program("control.exe")));
    seven_change(level, |menu| {
        use bevel_core::seven::search::Kind as K;
        let mut search = menu.seven_search.as_deref().cloned().unwrap_or_default();
        search.text = text.clone();
        // (the files found for the text before go: theirs come a moment later)
        search.groups.clear();
        search.put(&[K::Programs, K::ControlPanel], vec![found, panel]);
        bevel_core::seven_start::set_search(menu, Some(search));
    });
    crate::start_search::files(hwnd, &text, era);
}

/// Windows Search's files came for search `asked`: their groups join the results, if the menu at
/// `hwnd` still searches for the same text.
fn seven_search_files(hwnd: HWND, asked: u64) {
    let Some((text, groups)) = crate::start_search::take(asked) else {
        return;
    };
    let Some(level) = with_app(|app| app.menus.iter().position(|p| p.hwnd == hwnd)).flatten() else {
        return;
    };
    if seven_search_text(level).as_deref() != Some(text.as_str()) {
        return;
    }
    seven_change(level, |menu| {
        use bevel_core::seven::search::Kind as K;
        let Some(mut search) = menu.seven_search.as_deref().cloned() else {
            return;
        };
        search.put(&[K::Documents, K::Music, K::Pictures, K::Videos, K::Files], groups);
        bevel_core::seven_start::set_search(menu, Some(search));
    });
}

/// The keys while the 7 Start menu searches (Windows 7 on the VM): Backspace takes a character
/// back (the last one: the menu is itself again), Esc clears the text (a second Esc closes the
/// menu, as ever), Up and Down go through the headers, results and "See more results" and back to
/// the box, Enter opens the one chosen (else the first result), Left and Right stay in the box.
/// True if the key was the search's.
fn seven_search_key(level: usize, vk: u16) -> bool {
    use bevel_core::seven::search;
    if !seven_root(level) {
        return false;
    }
    let Some(text) = seven_search_text(level) else {
        return vk == VK_BACK;
    };
    match vk {
        VK_BACK => {
            let mut text = text;
            text.pop();
            seven_search_set(level, text);
        }
        VK_ESCAPE => seven_search_set(level, String::new()),
        VK_UP | VK_DOWN => {
            show_keys();
            seven_change(level, |menu| {
                if let Some(l) = bevel_core::seven_start::search_layout(menu) {
                    menu.hover = search::step(&l, menu.hover, vk == VK_DOWN);
                }
                if let Some(s) = menu.seven_search.as_mut() {
                    s.pointer = false;
                }
            });
        }
        VK_RETURN => {
            let at = with_app(|app| {
                let menu = &app.menus.get(level)?.menu;
                let l = bevel_core::seven_start::search_layout(menu)?;
                menu.hover.or_else(|| search::first(&l)).or(l.spots.len().checked_sub(1))
            })
            .flatten();
            if let Some(i) = at {
                seven_search_choose(level, i);
            }
        }
        VK_LEFT | VK_RIGHT => {}
        _ => return false,
    }
    true
}

/// The pointer chose a part of the results: it shows lit as under the pointer (603), not as
/// chosen by the keys (601).
fn seven_search_pointer(level: usize) {
    with_app(|app| {
        if let Some(s) = app.menus.get_mut(level).and_then(|p| p.menu.seven_search.as_mut()) {
            s.pointer = true;
        }
    });
}

/// A click on the search box's clear button (the X): the text goes. True if it was there.
fn seven_search_clear(hwnd: HWND, x: i32, y: i32) -> bool {
    let at = with_app(|app| {
        let level = app.menus.iter().position(|p| p.hwnd == hwnd)?;
        let popup = &app.menus[level];
        let (s, l) = (popup_scale(app, popup.style), &popup.layout);
        let search = bevel_core::seven_start::search_layout(&popup.menu)?;
        search.clear.contains(s.old_in(x, l.width), s.old_in(y, l.height)).then_some(level)
    })
    .flatten();
    if let Some(level) = at {
        seven_search_set(level, String::new());
    }
    at.is_some()
}

/// The search's spot `i` chosen: a result opens (a program counted among those started most
/// often, one of Bevel95's commands carried out as Quick Search does), a header opens Explorer's
/// search window for its group, "See more results" Explorer's search window over the indexed
/// locations; the menu goes. Everything opens as a menu entry does (`open_entry`: Ctrl+Shift asks
/// for an administrator), a file off the bar's thread.
fn seven_search_choose(level: usize, i: usize) {
    use bevel_core::seven::search::{Kind as K, Spot};
    let Some((spot, search)) = with_app(|app| {
        let menu = &app.menus.get(level)?.menu;
        let l = bevel_core::seven_start::search_layout(menu)?;
        Some((l.spots.get(i)?.0, menu.seven_search.as_deref().cloned()?))
    })
    .flatten() else {
        return;
    };
    crate::start_search::cancel();
    let target = match spot {
        Spot::More => crate::start_search::search_window(&search.text, None),
        Spot::Header(g) => crate::start_search::search_window(&search.text, Some(search.groups[g].kind)),
        Spot::Row(g, j) => {
            let (kind, hit) = (search.groups[g].kind, &search.groups[g].hits[j]);
            match kind {
                K::Programs => {
                    if let Some(command) = bevel_core::find::with_commands(Vec::new()).into_iter().find(|p| p.target == hit.target).and_then(|p| p.command) {
                        close(false);
                        crate::find_window::run_command(command);
                        return;
                    }
                    crate::often::count(&hit.name, &hit.target);
                    hit.target.clone()
                }
                K::ControlPanel if hit.target.starts_with("Microsoft.") => {
                    let menus = vanish();
                    window_list::launch_with(&bevel_winkit::shell::system_program("control.exe"), &format!("/name {}", hit.target));
                    destroy(menus);
                    return;
                }
                _ => hit.target.clone(),
            }
        }
    };
    open_entry(target, true);
}

/// Keys always act on the deepest open menu: Up/Down move (wrapping), Right/Enter open a
/// submenu, Left/Esc go back one level (Esc on the root closes), Enter chooses.
fn key(vk: u16) {
    let Some(level) = deepest() else {
        return;
    };
    if seven_search_key(level, vk) {
        return;
    }
    if matches!(vk, VK_UP | VK_DOWN | VK_LEFT | VK_RIGHT | VK_RETURN) {
        show_keys();
    }
    let hover = with_app(|app| app.menus[level].menu.hover).flatten();
    let is_submenu =
        |i: usize| with_app(|app| app.menus[level].menu.entries[i].kind == EntryKind::Submenu).unwrap_or(false);
    // Windows 95's columns: Left and Right go to the same row of the column beside (survey part
    // 1, 3); Right on a folder still opens it, Left in the first column goes back.
    let beside = |toward: i32| {
        with_app(|app| {
            let popup = &app.menus[level];
            // (XP's fold-outs in columns the same way, PROVISIONAL: not captured)
            let sideways = (app.era == Era::Win95 && popup.style != MenuStyle::Popup) || popup.style == MenuStyle::XpCascade;
            let era_95 = sideways && popup.layout.columns.len() > 1;
            era_95.then(|| hover.and_then(|i| popup.layout.beside(&popup.menu, popup.style, i, toward))).flatten()
        })
        .flatten()
    };
    // Windows 7's All Programs opened in place (brief 120): Right opens the folder chosen, Left
    // closes it, or goes to the folder a row is in.
    let seven_row = with_app(|app| {
        let popup = &app.menus[level];
        let list = popup.menu.seven_list.as_ref().filter(|_| matches!(popup.kind, Kind::SevenStart(..)))?;
        let i = hover.filter(|&h| h < list.rows.len())?;
        let r = &list.rows[i];
        let parent = (0..i).rev().find(|&k| list.rows[k].depth < r.depth);
        Some((i, r.folder, r.folder && list.open.contains(&r.path), parent))
    })
    .flatten();
    match (vk, seven_row) {
        (VK_RIGHT, Some((i, true, false, _))) => return seven_toggle(level, i, Some(true)),
        (VK_LEFT, Some((i, true, true, _))) => return seven_toggle(level, i, Some(false)),
        (VK_LEFT, Some((_, _, _, Some(parent)))) => {
            set_hover(level, Some(parent));
            return seven_reveal(level);
        }
        _ => {}
    }
    if let Some(next) = vista_column_key(vk, hover) {
        set_hover(level, Some(next));
        return;
    }
    match vk {
        VK_ESCAPE if level == 0 => close(true),
        VK_LEFT if beside(-1).is_some() => {
            set_hover(level, beside(-1));
        }
        VK_ESCAPE | VK_LEFT if level > 0 => close_from(level),
        VK_RIGHT => {
            if let Some(i) = hover.filter(|&i| is_submenu(i)) {
                open_child(level, i, true);
            } else if let Some(next) = beside(1) {
                set_hover(level, Some(next));
            }
        }
        VK_RETURN => {
            if let Some(i) = hover {
                if is_submenu(i) {
                    open_child(level, i, true);
                } else {
                    choose(level, i);
                }
            }
        }
        VK_UP | VK_DOWN => {
            let next = with_app(|app| {
                let (menu, style) = (&app.menus[level].menu, app.menus[level].style);
                let Some(current) = menu.hover else {
                    return first_entry(menu, style, vk == VK_DOWN);
                };
                let n = menu.entries.len();
                let step = if vk == VK_DOWN { 1 } else { n - 1 };
                (1..=n).map(|k| (current + k * step) % n).find(|&i| menu.selectable(i, style))
            })
            .flatten();
            if next.is_some() {
                set_hover(level, next);
                // A scrolling menu brings the entry into view (98: just above the bottom strip;
                // wrapping round jumps to the other end).
                reveal_hover(level);
                seven_reveal(level);
            }
        }
        _ => {}
    }
}

/// A typed character: the entries whose access key it is (the "&" letter, or else the first
/// letter, as in Windows' Start menu). One entry: it is chosen (or its submenu opened);
/// several: the highlight moves on to the next of them.
fn access_key(ch: char) {
    let Some(level) = deepest() else {
        return;
    };
    let lower = |c: char| c.to_lowercase().next().unwrap_or(c);
    let Some((matches, hover)) = with_app(|app| {
        let menu = &app.menus[level].menu;
        let key_of = |label: &str| {
            let (text, key) = split_access_key(label);
            text.chars().nth(key.unwrap_or(0)).map(lower)
        };
        let matches: Vec<usize> = (0..menu.entries.len())
            .filter(|&i| menu.entries[i].choosable() && key_of(&menu.entries[i].label) == Some(lower(ch)))
            .collect();
        (matches, menu.hover)
    }) else {
        return;
    };
    // XP's Start menu (the PC, 2026-12-09): a letter of an entry that opens a fold-out only chooses
    // it (P: All Programs filled, not open); in a fold-out it opens it with its first row chosen (G:
    // Games open, FreeCell chosen).
    let (xp_root, xp_fold) = with_app(|app| {
        let popup = &app.menus[level];
        let submenu = |i: usize| popup.menu.entries.get(i).is_some_and(|e| e.kind == EntryKind::Submenu);
        let only = matches.first().copied().filter(|&i| matches.len() == 1 && submenu(i));
        (only.is_some() && popup.style == MenuStyle::XpStart, only.is_some() && popup.style == MenuStyle::XpCascade)
    })
    .unwrap_or_default();
    match matches.as_slice() {
        [] => {}
        [only] if xp_root => {
            show_keys();
            set_hover(level, Some(*only));
        }
        [only] if xp_fold => {
            show_keys();
            set_hover(level, Some(*only));
            open_child(level, *only, true);
        }
        [only] => {
            show_keys();
            set_hover(level, Some(*only));
            choose(level, *only);
        }
        _ => {
            let next = matches.iter().find(|&&i| hover.is_some_and(|h| i > h)).unwrap_or(&matches[0]);
            set_hover(level, Some(*next));
            reveal_hover(level);
            seven_reveal(level);
        }
    }
}

thread_local! {
    /// Windows 7's All Programs: its scroll bar's thumb held by the pointer (the menu's window and
    /// the pointer's distance from the thumb's top).
    static SEVEN_DRAG: std::cell::Cell<Option<(HWND, i32)>> = const { std::cell::Cell::new(None) };
}

/// The scroll bar of Windows 7's All Programs (brief 120) in the window `hwnd`, when it shows.
fn seven_scroll_bar(hwnd: HWND) -> Option<(usize, bevel_core::seven::menu::ListScroll)> {
    with_app(|app| {
        let level = app.menus.iter().position(|p| p.hwnd == hwnd)?;
        let (_, _, scroll) = bevel_core::seven_start::list_scroll(&app.menus[level].menu)?;
        Some((level, scroll?))
    })
    .flatten()
}

/// A press in Windows 7's All Programs' scroll bar (brief 120): an arrow steps one row, the track
/// a page, the thumb is held (dragged until the button comes up). True if it was in the bar.
fn seven_scroll_press(hwnd: HWND, x: i32, y: i32) -> bool {
    let Some((level, s)) = seven_scroll_bar(hwnd) else {
        return false;
    };
    let (x, y) = in_layout(hwnd, x, y);
    if !on_bar(s.bar, (x, y)) {
        return false;
    }
    let page = s.page;
    if s.up.contains(x, y) {
        seven_scroll_to(level, |top, _, _| top.saturating_sub(1));
    } else if s.down.contains(x, y) {
        seven_scroll_to(level, |top, _, _| top + 1);
    } else if y < s.thumb.y {
        seven_scroll_to(level, |top, _, _| top.saturating_sub(page));
    } else if y >= s.thumb.bottom() {
        seven_scroll_to(level, |top, _, _| top + page);
    } else {
        SEVEN_DRAG.with(|d| d.set(Some((hwnd, y - s.thumb.y))));
        // SAFETY: our own window takes the pointer until the button comes up.
        unsafe { SetCapture(hwnd) };
    }
    true
}

/// The held thumb follows the pointer (Windows 7's All Programs). True while it is held.
fn seven_drag(hwnd: HWND, y: i32) -> bool {
    let Some((held, grab)) = SEVEN_DRAG.with(|d| d.get()) else {
        return false;
    };
    if held != hwnd {
        return false;
    }
    if let Some((level, s)) = seven_scroll_bar(hwnd) {
        let (_, y) = in_layout(hwnd, 0, y);
        let top = s.top_for(y - grab);
        seven_scroll_to(level, |_, _, _| top);
    }
    true
}

/// A point of the menu window `hwnd` (pixels from its corner) in its layout's pixels (Windows 7's
/// menus above 2 are enlarged: 2026-12-08; else the same point). A point outside stays outside.
fn in_layout(hwnd: HWND, x: i32, y: i32) -> (i32, i32) {
    with_app(|app| {
        let popup = app.menus.iter().find(|p| p.hwnd == hwnd)?;
        Some(layout_point(popup_scale(app, popup.style), x, y))
    })
    .flatten()
    .unwrap_or((x, y))
}

/// A point of a menu window enlarged by `s`, in its layout's pixels.
fn layout_point(s: Scale, x: i32, y: i32) -> (i32, i32) {
    (s.old(x), s.old(y))
}

/// Whether a point in the layout's pixels is on 7's All Programs scroll bar `bar` (the press and
/// the release ask alike).
fn on_bar(bar: Rect, (x, y): (i32, i32)) -> bool {
    bar.contains(x, y)
}

/// The thumb let go. True if it was held.
fn seven_release(hwnd: HWND) -> bool {
    let held = SEVEN_DRAG.with(|d| d.take()).is_some_and(|(h, _)| h == hwnd);
    if held {
        // SAFETY: gives back the pointer our window took.
        unsafe { ReleaseCapture() };
    }
    held
}

/// The wheel over Windows 7's Start menu with All Programs open: three rows a notch (Windows'
/// default).
fn seven_wheel(hwnd: HWND, delta: i16) {
    let Some(level) = level_of(hwnd) else {
        return;
    };
    let rows = -(i32::from(delta) * 3 / 120);
    seven_scroll_to(level, |top, _, _| (top as i32 + rows).max(0) as usize);
}

/// The menu's picture at its window's size, painted over `back` (what its see-through pixels show:
/// none but XP's and 7's Start menus have any).
fn render(app: &crate::bar::App, popup: &Popup, back: u32) -> Framebuffer {
    let under = Framebuffer::new(popup.layout.width, popup.layout.height, back);
    let mut fb = under.clone();
    let scale = popup_scale(app, popup.style);
    // XP's Start menu above size 1 upscaled (brief 121): its parts with masters drawn again.
    let upscaled = popup.style == MenuStyle::XpStart && app.xp_upscaled && scale.quarters() > 4;
    let ((), ops) = bevel_core::xp4::record(|| paint::paint_menu(&mut fb, app.theme, &app.fonts(), &popup.menu, popup.style, &popup.layout));
    // Windows 7's menus: the pictures at the measured size, enlarged with the menu (2026-12-08;
    // up to 2 the factor is 1, so nothing changes there).
    let finals_scale = finals_scale(app, popup.style);
    if finals_scale != scale {
        for (r, icon) in &popup.finals {
            paint::draw_final_icon(&mut fb, finals_scale, *r, icon);
        }
    }
    let mut big = if upscaled { bevel_core::xp4::upscale_on(&fb, &under, &ops, scale) } else { scale.enlarge(&fb) };
    // XP's and 7's program pictures at their final size (the owner, 2026-11-25).
    if finals_scale == scale {
        for (r, icon) in &popup.finals {
            paint::draw_final_icon(&mut big, scale, *r, icon);
        }
    }
    big
}

fn paint_menu(hwnd: HWND) {
    let mut ps = PAINTSTRUCT::default();
    // SAFETY: paired BeginPaint/EndPaint on our own window.
    let hdc = unsafe { BeginPaint(hwnd, &mut ps) };
    let layered = with_app(|app| {
        let popup = app.menus.iter().find(|p| p.hwnd == hwnd)?;
        if popup.layered {
            return Some(true);
        }
        let big = render(app, popup, 0);
        blit(hdc, &big, big.width);
        Some(false)
    })
    .flatten();
    // SAFETY: see above.
    let ended = unsafe { EndPaint(hwnd, &ps) };
    if layered == Some(true) {
        present(hwnd);
    } else if layered == Some(false) && !hdc.is_null() && ended != 0 && rect_w(&ps.rcPaint) > 0 && rect_h(&ps.rcPaint) > 0 {
        mark_first_frame(hwnd, FrameEvent::Painted);
    }
}

/// The menu at `hwnd` shows its change: a plain window is painted again (WM_PAINT); a layered one
/// (XP's and 7's Start menus, brief 125) gets no WM_PAINT and presents its picture itself, once
/// the change being handled is complete (`WM_MENU_PRESENT`, posted once however many changes come
/// meanwhile).
fn repaint(hwnd: HWND) {
    let post = with_app(|app| {
        let popup = app.menus.iter_mut().find(|p| p.hwnd == hwnd)?;
        if !popup.layered {
            return Some(false);
        }
        let first = !popup.pending;
        popup.pending = true;
        first.then_some(true)
    })
    .flatten();
    match post {
        // SAFETY: our own window.
        Some(true) => {
            if unsafe { PostMessageW(hwnd, WM_MENU_PRESENT, 0, 0) } == 0 {
                log_win32("PostMessageW(menu present)");
                present(hwnd);
            }
        }
        // SAFETY: our own window.
        Some(false) => unsafe {
            InvalidateRect(hwnd, null(), 0);
        },
        None => {}
    }
}

/// Gives the layered menu at `hwnd` its picture (brief 125): painted over black, each pixel's
/// see-through share found once from a second painting over white (`fb::coverage`), so a corner
/// shows what is behind the menu, with its soft edge, at every size and in both of XP's ways. Its
/// window stays where it is (`Popup::rect`), so what it opens still stands against it.
fn present(hwnd: HWND) {
    let picture = with_app(|app| shown_picture(app, hwnd)).flatten();
    if let Some((rect, picture, coverage)) = picture
        && crate::layered::present(hwnd, rect, &picture, &coverage)
    {
        mark_first_frame(hwnd, FrameEvent::Painted);
    }
}

/// The picture a layered menu shows now (`present`), mid-way through its cross-fade if one runs.
fn shown_picture(app: &mut crate::bar::App, hwnd: HWND) -> Option<(Rect, Framebuffer, Vec<u8>)> {
    let (rect, mut picture, mut coverage) = new_picture(app, hwnd)?;
    let popup = app.menus.iter_mut().find(|p| p.hwnd == hwnd)?;
    if let Some((old, old_cov, since)) = &popup.fade {
        let ms = since.elapsed().as_millis().min(u32::MAX as u128) as u32;
        if ms < bevel_core::seven_start::SWITCH_FADE_MS {
            bevel_core::seven_start::cross_fade(old, old_cov, &mut picture, &mut coverage, bevel_core::seven_start::switch_fade(ms));
        } else {
            popup.fade = None;
            crate::frame::stop(hwnd, FADE_TIMER);
        }
    }
    Some((rect, picture, coverage))
}

/// The cross-fade of 7's Start menu at `level` starts from what it shows now (before a switch).
fn start_fade(level: usize) {
    let hwnd = with_app(|app| {
        // (Aero's only: Vista's and Windows 7 Basic's switch shows at once, as before)
        let hwnd = app.menus.get(level).filter(|p| p.layered && p.menu.seven.is_some_and(|s| s.aero && !s.vista))?.hwnd;
        let (_, old, cov) = shown_picture(app, hwnd)?;
        app.menus[level].fade = Some((old, cov, std::time::Instant::now()));
        Some(hwnd)
    })
    .flatten();
    if let Some(hwnd) = hwnd {
        crate::frame::start(hwnd, FADE_TIMER);
    }
}

/// A layered menu's picture as it stands, with no fade.
fn new_picture(app: &mut crate::bar::App, hwnd: HWND) -> Option<(Rect, Framebuffer, Vec<u8>)> {
    let i = app.menus.iter().position(|p| p.hwnd == hwnd)?;
    app.menus[i].pending = false;
    let scale = popup_scale(app, app.menus[i].style);
    if app.menus[i].aero.is_some() && scale.quarters() != 4 {
        return enlarged_on_glass(app, i, scale);
    }
    let black = render(app, &app.menus[i], 0xFF00_0000);
    // (under Aero what the glass shows through changes with the part under the pointer)
    if app.menus[i].coverage.is_empty() || app.menus[i].aero.is_some() {
        let white = render(app, &app.menus[i], 0xFFFF_FFFF);
        app.menus[i].coverage = bevel_core::fb::coverage(&black, &white);
    }
    let popup = &app.menus[i];
    // (the picture at the window's own size: `layered::present` takes nothing else)
    if (black.width, black.height) == (popup.rect.w, popup.rect.h) {
        if let Some((glass, m)) = &popup.aero {
            let (at, screen) = ((popup.rect.x - m.x, popup.rect.y - m.y), (m.w, m.h));
            let (picture, coverage) = bevel_core::seven_start::on_glass(&popup.menu, &black, &popup.coverage, glass, at, screen);
            return Some((popup.rect, picture, coverage));
        }
        return Some((popup.rect, black, popup.coverage.clone()));
    }
    let mut exact = Framebuffer::new(popup.rect.w, popup.rect.h, 0xFF00_0000);
    exact.blit(&black, 0, 0);
    Some((popup.rect, exact, Vec::new()))
}

/// 7's Start menu on glass above size 2 (2026-12-12): drawn at its 1x pixels (its pictures at the
/// measured size, as `render` draws them before enlarging), laid on its glass there as at 100%
/// (`seven_start::on_glass`, the glass read at those pixels: `seven_glass`), then the picture and
/// its see-through shares enlarged by `scale` together.
fn enlarged_on_glass(app: &mut crate::bar::App, i: usize, scale: Scale) -> Option<(Rect, Framebuffer, Vec<u8>)> {
    let small = |app: &crate::bar::App, back: u32| {
        let popup = &app.menus[i];
        let mut fb = Framebuffer::new(popup.layout.width, popup.layout.height, back);
        paint::paint_menu(&mut fb, app.theme, &app.fonts(), &popup.menu, popup.style, &popup.layout);
        for (r, icon) in &popup.finals {
            paint::draw_final_icon(&mut fb, Scale::ONE, *r, icon);
        }
        fb
    };
    let (black, white) = (small(app, 0xFF00_0000), small(app, 0xFFFF_FFFF));
    let coverage = bevel_core::fb::coverage(&black, &white);
    let popup = &app.menus[i];
    let (glass, m) = popup.aero.as_ref()?;
    let at = (scale.old(popup.rect.x - m.x), scale.old(popup.rect.y - m.y));
    let screen = (scale.old_cover(m.w), scale.old_cover(m.h));
    let (picture, shares) = bevel_core::seven_start::on_glass(&popup.menu, &black, &coverage, glass, at, screen);
    let (picture, shares) = crate::layered::enlarged(scale, &picture, &shares);
    let rect = popup.rect;
    app.menus[i].coverage = crate::layered::enlarged(scale, &black, &coverage).1;
    if (picture.width, picture.height) == (rect.w, rect.h) {
        return Some((rect, picture, shares));
    }
    // (the window's own size, as `layered::present` takes nothing else)
    let mut exact = Framebuffer::new(rect.w, rect.h, 0xFF00_0000);
    exact.blit(&picture, 0, 0);
    let fit = (0..rect.h).flat_map(|y| (0..rect.w).map(move |x| (x, y))).map(|(x, y)| {
        if x < picture.width && y < picture.height { shares[(y * picture.width + x) as usize] } else { 0 }
    });
    Some((rect, exact, fit.collect()))
}

/// Opens a menu entry's `target` (`Action::Open`, the 7 Start menu's search results): the menus go
/// at the click, as in Windows; the program or document starts while our vanished menu still has
/// the focus (so it may come to the front), then the menus close without taking the focus back.
/// `off_bar`: a file found by the search, started on a thread of its own (a network path must not
/// hold the bar).
fn open_entry(target: String, off_bar: bool) {
    // Ctrl+Shift held at the click or Enter: a program as administrator (GitHub issue 51),
    // decided off this thread; anything that cannot be started so starts as usual.
    let asked = bevel_winkit::elevate::asked_by_keys();
    let menus = vanish();
    let started = std::time::Instant::now();
    if asked != bevel_core::elevate::Verb::Default {
        crate::desktop::start_asked(target, asked);
    // A shortcut to a folder opens Bevel95's folder window (GitHub issue 18; read off
    // this thread); anything else starts here as always.
    } else if !crate::desktop::start_shortcut(&target) {
        if off_bar {
            let started = bevel_winkit::worker::spawn("start menu result", move || {
                bevel_winkit::com::init();
                window_list::launch(&target);
            });
            if started.is_err() {
                log("start menu search: the thread to open a result could not be started");
            }
        } else {
            window_list::launch(&target);
        }
    }
    let took = started.elapsed().as_millis();
    if took > 250 {
        log(&format!("starting a menu entry took {took} ms (its menu was already gone)"));
    }
    destroy(menus);
}

pub unsafe extern "system" fn menu_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_ERASEBKGND => return 1,
        WM_PAINT => {
            paint_menu(hwnd);
            return 0;
        }
        WM_MENU_PRESENT => {
            present(hwnd);
            return 0;
        }
        // 7's user picture: the pointing hand (Windows 7 on the VM).
        windows_sys::Win32::UI::WindowsAndMessaging::WM_SETCURSOR if (lparam as u32 & 0xffff) == windows_sys::Win32::UI::WindowsAndMessaging::HTCLIENT => {
            let mut at = windows_sys::Win32::Foundation::POINT { x: 0, y: 0 };
            // SAFETY: our own window; a valid point to fill.
            let on = unsafe {
                windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut at) != 0
                    && windows_sys::Win32::Graphics::Gdi::ScreenToClient(hwnd, &mut at) != 0
            } && on_account_picture(hwnd, at.x, at.y);
            if on && bevel_winkit::pointer::show(bevel_core::kit::Pointer::Hand) {
                return 1;
            }
        }
        // Clicking a submenu must not take the focus from the root menu.
        WM_MOUSEACTIVATE if level_of(hwnd).is_some_and(|l| l > 0) => return MA_NOACTIVATE as LRESULT,
        WM_MOUSEMOVE => {
            let (x, y) = point(lparam);
            if seven_drag(hwnd, y) {
                return 0;
            }
            mouse_move(hwnd, x, y);
            return 0;
        }
        // Windows 7's All Programs (brief 120): its scroll bar and the wheel.
        WM_LBUTTONDOWN => {
            let (x, y) = point(lparam);
            seven_scroll_press(hwnd, x, y);
            return 0;
        }
        WM_MOUSEWHEEL => {
            seven_wheel(hwnd, (wparam >> 16) as u16 as i16);
            return 0;
        }
        WM_MOUSELEAVE => {
            let Some(level) = level_of(hwnd) else {
                return 0;
            };
            // Keep an entry highlighted while its submenu is open (the pointer went there).
            let keep = with_app(|app| {
                app.menus[level].tracking = false;
                app.menus.get(level + 1).and_then(|child| child.parent_entry)
            })
            .flatten();
            set_hover(level, keep);
            // The pointer left a strip: the scrolling stops.
            if set_strip(level, None) {
                // SAFETY: our own window's timer.
                unsafe { KillTimer(hwnd, SCROLL_TIMER) };
            }
            return 0;
        }
        WM_TIMER if wparam == HOVER_TIMER => {
            hover_settled(hwnd);
            return 0;
        }
        WM_TIMER if wparam == FADE_TIMER => {
            repaint(hwnd);
            return 0;
        }
        WM_TIMER if wparam == SCROLL_TIMER => {
            scroll_step(hwnd);
            return 0;
        }
        WM_LBUTTONUP => {
            let (x, y) = point(lparam);
            // The bar is in the layout's pixels, as the press finds it (an outside review of
            // 2026-12-12, finding 35: the window's pixels were compared above size 2, and a click
            // on a program row was taken for the scroll bar).
            if seven_release(hwnd) || seven_scroll_bar(hwnd).is_some_and(|(_, s)| on_bar(s.bar, in_layout(hwnd, x, y))) {
                return 0;
            }
            // 7's user picture (no look under the pointer, no tip: Windows 7 on the VM) opens User
            // Accounts, the menu gone as for any entry.
            if on_account_picture(hwnd, x, y) {
                let menus = vanish();
                window_list::launch_with(&bevel_winkit::shell::system_program("control.exe"), "/name Microsoft.UserAccounts");
                destroy(menus);
                return 0;
            }
            if seven_search_clear(hwnd, x, y) {
                return 0;
            }
            if let (Some(level), Some(index)) = (level_of(hwnd), entry_at(hwnd, x, y)) {
                choose(level, index);
            }
            return 0;
        }
        crate::start_search::WM_SEARCH_FILES => {
            seven_search_files(hwnd, wparam as u64);
            return 0;
        }
        WM_MENU_GLASS => {
            seven_glass_read(hwnd);
            return 0;
        }
        WM_KEYDOWN => {
            key(wparam as u16);
            return 0;
        }
        WM_CHAR => {
            if let Some(ch) = char::from_u32(wparam as u32).filter(|c| !c.is_control()) {
                // Vista's Start menu: typing goes to its search box (Quick Search); 7's searches
                // in the menu itself.
                if vista_root_deepest() {
                    crate::bar::open_find_typed(ch);
                } else if !seven_search_char(ch) {
                    access_key(ch);
                }
            }
            return 0;
        }
        // Another window got the focus (a click elsewhere): close everything, without
        // taking the focus back.
        WM_ACTIVATE if (wparam & 0xFFFF) as u32 == WA_INACTIVE && level_of(hwnd) == Some(0) => {
            close(false);
            return 0;
        }
        _ => {}
    }
    // SAFETY: default handling for everything else.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_open_needs_both_paint_and_show_in_either_order_and_counts_once() {
        use FrameEvent::{Painted, Shown};
        let input = Instant::now();
        for (first, second) in [(Painted, Shown), (Shown, Painted)] {
            let mut frame = FirstFrame { input: Some(input), ..Default::default() };
            assert_eq!(frame.mark(first), None);
            assert_eq!(frame.mark(first), None);
            assert_eq!(frame.mark(second), Some(input));
            assert_eq!(frame.mark(Painted), None);
            let mut unmeasured = FirstFrame::default();
            assert_eq!(unmeasured.mark(first), None);
            assert_eq!(unmeasured.mark(second), None);
        }
    }

    /// An outside review of 2026-12-12, finding 35: Windows 7's enlarged Start menu (its layout
    /// drawn twice its size here), a long All Programs list whose scroll bar stands at x 490 to 507
    /// of the layout. A release at the window's (500, 64) is on a program row (the layout's
    /// (250, 32)), never on the bar, though the window's pixels fall inside the bar's layout
    /// rectangle (the old compare); the real bar, at the window's (996, 200), is the bar. The press
    /// and the release ask alike (`on_bar` after `layout_point`; read in the source).
    #[test]
    fn the_enlarged_seven_menu_tells_its_scroll_bar_in_the_layouts_pixels() {
        let bar = Rect::new(490, 0, 17, 400);
        let twice = Scale::whole(2);
        assert_eq!(layout_point(twice, 500, 64), (250, 32));
        assert!(!on_bar(bar, layout_point(twice, 500, 64)), "a program row");
        assert!(bar.contains(500, 64), "the old compare took it for the bar");
        assert!(on_bar(bar, layout_point(twice, 996, 200)), "the bar itself");
        let source = include_str!("popup.rs");
        let release = source.split("WM_LBUTTONUP => {").nth(1).unwrap();
        let first = release.lines().take(8).collect::<Vec<_>>().join("\n");
        assert!(first.contains("on_bar(s.bar, in_layout(hwnd, x, y))"), "the release converts as the press does");
    }
}
