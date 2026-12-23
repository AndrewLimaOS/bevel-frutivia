//! The settings file: a few `name = value` lines that a person can edit in Notepad.


use crate::programs::Shown;
use crate::scale::{Scale, Way, scale_for_dpi};
use crate::theme::{Depth, Era};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Config {
    pub era: Era,
    /// True Color or 16 Colors (Bevel95 Settings, General page; the bar menu's Bevel95 >
    /// Colors). A file without the line: True Color, as everything was drawn before.
    pub colors: Depth,
    /// The size: a whole number or a quarter step between (1.25, 1.5, 1.75, ...; `scale::Scale`),
    /// or `None` for automatic: the nearest whole number to the Windows display scale (150% -> 2).
    /// A quarter size is only ever the person's own choice. Use `scale_at` for the size in force.
    pub scale: Option<Scale>,
    /// How a size between whole numbers is drawn (scaling in settings.txt; Bevel95 Settings,
    /// General page). A file without the line: even, the default.
    pub scaling: Way,
    pub options: TaskbarOptions,
    pub start: StartOptions,
    /// How many seconds Bevel95's own clock runs ahead of the PC's (behind if negative): what
    /// Date/Time Properties sets. The PC's clock is never changed.
    pub clock_offset: i64,
    /// The time zone Bevel95's clock keeps (a Windows zone name from the Time Zone page's
    /// lists), or `None` for the PC's own; and whether it follows daylight saving time.
    pub clock_zone: Option<&'static str>,
    pub clock_dst: bool,
    /// Bevel95's own desktop is shown: a plain desktop in the look's color over Windows' own
    /// (Bevel95 Settings, Desktop page; the desktop's right-click menu switches it off).
    pub desktop: bool,
    /// What the Programs menu shows (Bevel95 Settings, Programs page).
    pub programs: Shown,
    /// What a lone press of the Windows key opens (Bevel95 Settings, Taskbar page).
    pub windows_key: WindowsKey,
    /// What Windows key + E opens while Bevel95's bar shows and the look has Bevel95's own folder
    /// windows (Bevel95 Settings, Taskbar page; 2026-12-09).
    pub win_e: WinE,
    /// What Alt+Tab opens while Bevel95's bar shows (`alt_tab` in settings.txt; lot 3):
    /// the look's own classic switcher, or the host Windows' (`alt_tab::Look`; Windows
    /// 3.1 keeps its Task List either way).
    pub alt_tab: AltTab,
    /// The logon/welcome/lock screens (`logon` in settings.txt; lot 4): the look's
    /// own screens where no password is needed (welcome after the system's logon,
    /// our lock curtain from the bar/menu, the user list handing over to the
    /// system's sign-in), or always the host system's own (`logon::Look`).
    /// Bevel95 never collects a password either way.
    pub logon: LogonScreens,
    /// A program's windows share one task button (Bevel95 Settings, Taskbar page: Windows XP's
    /// "Group similar taskbar buttons"); off, one button per window, as in 95, 98 and 2000.
    pub group: bool,
    /// What Quick Search lists (Bevel95 Settings, Taskbar page).
    pub quick_search: QuickSearch,
    /// The battery's percentage stands beside its icon in the notification area (Bevel95
    /// Settings, Taskbar page; Bevel95's own: no classic Windows had it). Off unless switched
    /// on. Not among `flag_settings`: its line is written only when it is changed.
    pub battery_percent: bool,
    /// The bar checks for a new version (`update`, brief 125: one request to GitHub a little after
    /// its start and once a day; Bevel95 Settings, Taskbar page; Setup's second page). On unless
    /// switched off; its line is written only when it is changed.
    pub update_check: bool,
    /// Quick Launch shows (Bevel95 Settings, Taskbar page; the bar's Toolbars menu). `None`, a file
    /// without the line: the look decides (`quick_launch::on_by_default`: 98 and 2000 yes, 95 no).
    /// Its line is written only when the person changes it.
    pub quick_launch: Option<bool>,
    /// The look's mouse pointers over the whole screen while Bevel95 runs (`pointers = yes | no`;
    /// `core::system_pointers`). `None`, a file without the line: on, unless the person has a pointer
    /// scheme of their own (`system_pointers::decide`). Written only when the person changes it.
    pub pointers: Option<bool>,
    /// Properties on the classic desktop's menu opens Windows' own display settings instead of
    /// Bevel95's Display Properties (Bevel95 Settings, Desktop page). Off unless switched on; the
    /// name it had for a day in 2026-11-19 (the same meaning), written only when it changes.
    pub windows_display_settings: bool,
    /// Monitor Lines (the Bevel95 menu; Quick Search): the faint dark lines of an old monitor over
    /// the bar's screen, at whole sizes from 2 up (`monitor_lines`). A file without the line: off.
    /// Kept as it is at every size, also where the lines cannot show. Its line is written only
    /// when it is changed.
    pub monitor_lines: crate::monitor_lines::Strength,
    /// Tabs in folder windows (Bevel95's own, brief 110): where the row goes (`off`: no row, the
    /// folder windows as always) and where its small X goes. Written only when changed.
    pub folder_tabs: crate::folder::tabs::Place,
    pub folder_tabs_close: crate::folder::tabs::CloseAt,
    /// How the taskbar and the Start menu are drawn (brief 112): `classic` (the look's own) or
    /// `xp` (Windows XP's; the look is then 2000's for everything else). Written only when changed.
    pub bar_style: crate::theme::BarStyle,
    /// The sizes of Windows XP's and Windows 7's styles (`scale_xp`, `scale_7`; the owner,
    /// 2026-11-25: "Both XP and especially 7 are huge when they first come on"). `scale` is the
    /// classic looks' only. `None`, a file without the line: the screen's own size (`auto`), never
    /// the classic looks' size. Written only when the person chooses a size in that style.
    pub scale_xp: Option<Scale>,
    pub scale_7: Option<Scale>,
    /// The Vista style's size (`scale_vista`, 2026-12-09): its 1x picture enlarged by whole sizes.
    pub scale_vista: Option<Scale>,
    /// `seven_thick_lines = yes`: Bevel95's own "Thicker lines at larger sizes" under the 7 style
    /// (brief 120, step 4; Bevel95 Settings, General page): from 1.5 the theme pictures' one-pixel
    /// margin lines drawn 2 wide, from 3 three wide. Windows 7 never did this. Off unless switched on;
    /// written only when changed.
    pub seven_thick_lines: bool,
    /// `seven_aero = yes`: the Vista/7 styles' Aero look, bar and Start menu of glass
    /// (2026-12-08; on by default since Athrio's real-Windows test of 2026-12-19 — choosing
    /// Vista or 7 and getting Basic read as broken Aero); `no` is Windows 7 Basic. `seven_color = sky` (Window Color and Appearance's sixteen
    /// by name) and `seven_transparency = no` (its Enable transparency box cleared) are Aero's.
    /// Each written only when changed.
    pub seven_aero: bool,
    pub seven_color: crate::seven::glass::Colorization,
    pub seven_transparency: bool,
    /// `host_sounds = yes` (Athrio, 2026-12-22): the applied era's extracted
    /// sounds replace the host Windows sounds (HKCU AppEvents, reversible
    /// with an exact backup). On by default; `no` restores the host's.
    pub host_sounds: bool,
    /// OpenGlass-style glass on our own Vista/7 windows (lot 12):
    /// `glass`, `glass_blur`, `glass_reflection`, `glass_color`,
    /// `glass_intensity`, `glass_glow` (`crate::glass::Settings`).
    pub glass: crate::glass::Settings,
    /// `seven_peek = no`: under Aero the Show desktop button no longer shows the desktop while the
    /// pointer rests on it (its menu's Peek at desktop cleared; on by default, as Windows 7).
    /// Written only when changed.
    pub seven_peek: bool,
    /// `xp_drawn = exact | upscaled` (brief 121): how Windows XP's bar and Start menu are drawn above
    /// size 1: the 1x picture enlarged as ever (`exact`), or from Bevel95's own 4x masters, shrunk
    /// smoothly to the size (`upscaled`, the default since 2026-11-27: the owner, "Make upscaled
    /// default"). Written only when changed.
    pub xp_upscaled: bool,
    /// `xp_folders = own | windows` (written by nobody; default own): under XP's bar style the
    /// desktop's and the XP Start menu's folders open Bevel95's own XP folder window, or Windows' own.
    pub xp_folders_own: bool,
    /// `icon_style = classic | modern`: today's programs' icons in the old style in the 95, 98 and
    /// 2000 looks at True Color (`classic`, the default since 2026-11-29: the owner's choice of the
    /// study's recipe R5; `icon_style`), or as Windows draws them today (`modern`). No window sets
    /// it: a person adds the line by hand, and nobody writes it.
    pub icon_style: crate::icon_style::IconStyle,
}

/// The line of settings.txt that keeps the size of the bar style `style`.
pub fn scale_key(style: crate::theme::BarStyle) -> &'static str {
    match style {
        // 3.1's windows and desktop are the classic looks' size.
        crate::theme::BarStyle::Classic | crate::theme::BarStyle::Win31 => "scale",
        crate::theme::BarStyle::Xp => "scale_xp",
        crate::theme::BarStyle::Seven => "scale_7",
        crate::theme::BarStyle::Vista => "scale_vista",
    }
}

impl Config {
    /// The size in force on a main screen of `dpi` (the automatic size, a whole number, from
    /// it), with the way a quarter size is drawn: the size of the bar style settings.txt names.
    pub fn scale_at(&self, dpi: u32) -> Scale {
        scale_in_force_for(self.bar_style, self.scale_of(self.bar_style), self.scaling, dpi)
    }

    /// The size set for the bar style `style` (`None`: automatic).
    pub fn scale_of(&self, style: crate::theme::BarStyle) -> Option<Scale> {
        match style {
            crate::theme::BarStyle::Classic | crate::theme::BarStyle::Win31 => self.scale,
            crate::theme::BarStyle::Xp => self.scale_xp,
            crate::theme::BarStyle::Seven => self.scale_7,
            crate::theme::BarStyle::Vista => self.scale_vista,
        }
    }

    /// Sets the size of the bar style `style` (the others kept).
    pub fn set_scale_of(&mut self, style: crate::theme::BarStyle, scale: Option<Scale>) {
        match style {
            crate::theme::BarStyle::Classic | crate::theme::BarStyle::Win31 => self.scale = scale,
            crate::theme::BarStyle::Xp => self.scale_xp = scale,
            crate::theme::BarStyle::Seven => self.scale_7 = scale,
            crate::theme::BarStyle::Vista => self.scale_vista = scale,
        }
    }

    /// Whether Quick Launch shows in `era` (the look in use, which may differ from `self.era`
    /// once the Theme menu changed it).
    pub fn quick_launch_in(&self, era: Era) -> bool {
        self.quick_launch.unwrap_or_else(|| crate::quick_launch::on_by_default(era))
    }
}

/// The size in force: the one set (`None`: the automatic size, the whole number nearest the
/// main screen's `dpi`), drawn `way` when it lies between whole numbers.
pub fn scale_in_force(set: Option<Scale>, way: Way, dpi: u32) -> Scale {
    set.unwrap_or_else(|| Scale::whole(scale_for_dpi(dpi))).with_way(way)
}

/// `scale_in_force` for bar style `style`: the classic looks and XP as above; under Windows 7 the
/// automatic size is the screen's own scaling when Windows 7 had it (96, 120, 144, 192 DPI give
/// 1, 1.25, 1.5, 2), else the largest of those four not above it (168 DPI, 175%, gives 1.5; 288
/// gives 2; below 96, 1): never larger than the screen asks, so nothing grows past what the person
/// set in Windows (the owner, 2026-11-25: "Sure"). A size set (`scale_7`) wins.
pub fn scale_in_force_for(style: crate::theme::BarStyle, set: Option<Scale>, way: Way, dpi: u32) -> Scale {
    if style != crate::theme::BarStyle::Seven || set.is_some() {
        return scale_in_force(set, way, dpi);
    }
    Scale::from_quarters(seven_auto_quarters(dpi)).with_way(way)
}

/// Windows 7's automatic size for a screen of `dpi`, in quarters (`scale_in_force_for`).
pub fn seven_auto_quarters(dpi: u32) -> i32 {
    // A quarter step is 24 DPI (96 = 4 quarters).
    [8, 6, 5, 4].into_iter().find(|&q| q as u32 * 24 <= dpi).unwrap_or(4)
}

/// What Quick Search lists of the Programs menu's entries (`quick_search` in settings.txt; the
/// owner, 2026-11-18: "a bunch of stuff in quick search that should probably be hidden by
/// default"). Bevel95's own programs and commands are always listed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum QuickSearch {
    /// Only programs: no web pages, documents, uninstallers or About entries (`find::hidden`).
    #[default]
    Programs,
    /// Every entry, as before 2026-11-18.
    Everything,
}

impl QuickSearch {
    pub const ALL: [QuickSearch; 2] = [QuickSearch::Programs, QuickSearch::Everything];

    /// The name in settings.txt.
    pub fn setting(self) -> &'static str {
        match self {
            QuickSearch::Programs => "programs",
            QuickSearch::Everything => "everything",
        }
    }

    pub fn from_setting(value: &str) -> Option<QuickSearch> {
        QuickSearch::ALL.into_iter().find(|q| q.setting().eq_ignore_ascii_case(value.trim()))
    }
}

/// What a lone press of the Windows key opens while Bevel95's bar shows (`windows_key` in
/// settings.txt). Ctrl+Esc always opens the Start menu.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WindowsKey {
    /// Quick Search, Bevel95's own (the setting's word is still `find`, its name until 2026-11-16;
    /// the owner's choice, 2026-11-11: "default should be
    /// windows key").
    #[default]
    Find,
    /// The Start menu, as in Windows 95, 98 and 2000.
    Start,
}

impl WindowsKey {
    pub const ALL: [WindowsKey; 2] = [WindowsKey::Find, WindowsKey::Start];

    /// The name in settings.txt.
    pub fn setting(self) -> &'static str {
        match self {
            WindowsKey::Find => "find",
            WindowsKey::Start => "start",
        }
    }

    pub fn from_setting(value: &str) -> Option<WindowsKey> {
        WindowsKey::ALL.into_iter().find(|key| key.setting().eq_ignore_ascii_case(value.trim()))
    }
}

/// What Windows key + E opens (`win_e` in settings.txt, 2026-12-09): Bevel95's own Windows Explorer
/// on My Computer (classic, the default) while the bar shows and the look has Bevel95's own folder
/// windows (the classic looks; XP with its own folder windows), or always Windows' own File Explorer
/// (windows). Shift+Win+E is always Windows' own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WinE {
    #[default]
    Classic,
    Windows,
}

/// What Alt+Tab opens (`alt_tab` in settings.txt, lot 3): the look's own classic
/// switcher (classic, the default — 95/98/2000's icon box, XP's, Vista/7's thumbnail
/// grid) while the bar shows, or always the host Windows' own switcher (windows). The
/// classic one is taken by the same low-level keyboard hook as the Windows key, only
/// for Alt+Tab and the open box's own keys, and goes away with the bar; nothing outside
/// this process is changed either way.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AltTab {
    #[default]
    Classic,
    Windows,
}

impl AltTab {
    pub const ALL: [AltTab; 2] = [AltTab::Classic, AltTab::Windows];

    /// The name in settings.txt.
    pub fn setting(self) -> &'static str {
        match self {
            AltTab::Classic => "classic",
            AltTab::Windows => "windows",
        }
    }

    pub fn from_setting(value: &str) -> Option<AltTab> {
        AltTab::ALL.into_iter().find(|a| a.setting().eq_ignore_ascii_case(value.trim()))
    }
}

/// The logon screens (`logon` in settings.txt, lot 4): `own`, the default — the
/// look's welcome screen after the system's own logon/unlock, our lock curtain
/// when locking from the bar or menu (a click lifts it; its labelled button hands
/// over to the system's real lock, which asks the password), and the user list
/// whose other accounts hand over to the system's sign-in — or `windows`, the
/// host system's screens only, untouched. Replacing the real sign-in screen would
/// take a credential provider registered with the system, a system modification
/// Bevel95 does not make; no password ever passes through this program.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LogonScreens {
    #[default]
    Own,
    Windows,
}

impl LogonScreens {
    pub const ALL: [LogonScreens; 2] = [LogonScreens::Own, LogonScreens::Windows];

    /// The name in settings.txt.
    pub fn setting(self) -> &'static str {
        match self {
            LogonScreens::Own => "own",
            LogonScreens::Windows => "windows",
        }
    }

    pub fn from_setting(value: &str) -> Option<LogonScreens> {
        LogonScreens::ALL.into_iter().find(|a| a.setting().eq_ignore_ascii_case(value.trim()))
    }
}

impl WinE {
    pub const ALL: [WinE; 2] = [WinE::Classic, WinE::Windows];

    /// The name in settings.txt.
    pub fn setting(self) -> &'static str {
        match self {
            WinE::Classic => "classic",
            WinE::Windows => "windows",
        }
    }

    pub fn from_setting(value: &str) -> Option<WinE> {
        WinE::ALL.into_iter().find(|w| w.setting().eq_ignore_ascii_case(value.trim()))
    }
}

/// The two Start Menu Settings of Windows 2000 that Bevel95 carries out (its Advanced page).
/// Only the Windows 2000 look uses them: Windows 98's Start menu always has both entries,
/// Windows 95's neither.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StartOptions {
    /// "Display Favorites": a Favorites entry under Programs.
    pub favorites: bool,
    /// "Display Logoff": the "Log Off <user>..." entry.
    pub log_off: bool,
    /// "Scroll the Programs menu": a Programs menu longer than the screen scrolls instead of going
    /// on in columns (brief 91; off on a fresh installation, as measured).
    pub scroll_programs: bool,
}

impl Default for StartOptions {
    fn default() -> StartOptions {
        StartOptions { favorites: false, log_off: true, scroll_programs: false }
    }
}

/// The four check boxes of Windows' Taskbar Options page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TaskbarOptions {
    /// Other windows cannot cover the bar, and maximized windows stop above it.
    pub always_on_top: bool,
    /// The bar slides off the screen edge until the pointer touches that edge.
    pub auto_hide: bool,
    /// The Start menu with 16×16 icons and no banner.
    pub small_icons: bool,
    pub show_clock: bool,
    /// Windows XP's "Hide inactive icons" (its Taskbar Properties, ticked by default): under the
    /// XP style other programs' icons hide behind the round arrow while inactive
    /// (`tray_choice::Rule::Xp`). The classic looks and 7 have no such thing and ignore it.
    pub hide_inactive: bool,
}

impl Default for TaskbarOptions {
    fn default() -> TaskbarOptions {
        TaskbarOptions { always_on_top: true, auto_hide: false, small_icons: false, show_clock: true, hide_inactive: true }
    }
}

impl Default for Config {
    fn default() -> Config {
        Config {
            era: Era::Win95,
            colors: Depth::TrueColor,
            scale: Some(DEFAULT_SCALE),
            scaling: Way::Even,
            options: TaskbarOptions::default(),
            start: StartOptions::default(),
            clock_offset: 0,
            clock_zone: None,
            clock_dst: true,
            desktop: true,
            programs: Shown::Everything,
            windows_key: WindowsKey::Find,
            win_e: WinE::Classic,
            alt_tab: AltTab::Classic,
            logon: LogonScreens::Own,
            group: true,
            quick_search: QuickSearch::Programs,
            battery_percent: false,
            update_check: true,
            quick_launch: None,
            pointers: None,
            windows_display_settings: false,
            monitor_lines: crate::monitor_lines::Strength::Off,
            // On by default since the owner's change of 2026-11-25 (the row shows only when a
            // window has two tabs or more, so a window looks as always until then): over the file
            // list, the X on the tab in front, as the owner chose for their own use.
            folder_tabs: crate::folder::tabs::Place::OverFiles,
            folder_tabs_close: crate::folder::tabs::CloseAt::Tab,
            bar_style: crate::theme::BarStyle::Classic,
            scale_xp: None,
            scale_7: None,
            scale_vista: None,
            seven_thick_lines: false,
            seven_aero: true,
            seven_color: crate::seven::glass::Colorization::default(),
            seven_transparency: true,
            host_sounds: true,
            glass: crate::glass::Settings::default(),
            seven_peek: true,
            xp_upscaled: true,
            xp_folders_own: true,
            icon_style: crate::icon_style::IconStyle::Classic,
        }
    }
}

/// The size used unless the settings say otherwise: double, crisp on most screens.
pub const DEFAULT_SCALE: Scale = Scale::whole(2);

/// The sizes offered in the bar's Size menu, Bevel95 Settings and Quick Search: 1× to 4× in
/// quarter steps (the file accepts 1 to 8 in quarter steps, or auto).
pub const MENU_SCALES: [Scale; 13] = {
    let mut all = [Scale::ONE; 13];
    let mut i = 0;
    while i < all.len() {
        all[i] = Scale::from_quarters(4 + i as i32);
        i += 1;
    }
    all
};

/// What a new settings file contains.
pub const DEFAULT_FILE: &str = "\
# Bevel95 settings. Lines starting with # are ignored.
# Properties and Bevel95 Settings (right-click the bar) change these (except the lines written
# by hand, named below). Changes made here take effect when Bevel95 restarts (right-click the bar,
# Restart).

# Look: win95, win98 or win2000
era = win95

# The style of the taskbar and Start menu: bar_style = classic (the look above), xp (Windows XP's)
# or 7 (Windows 7's; its other windows in the Windows 2000 look). Written when you choose XP or 7.
# Each style keeps its own size: scale (the classic looks), scale_xp and scale_7.
# Under XP: xp_drawn = upscaled (above size 1 drawn from Bevel95's larger pictures, the default)
# or exact (the 1x pictures enlarged); xp_folders = own (Bevel95's XP folder windows, the default)
# or windows (Windows' own Explorer; by hand only). Under 7: seven_thick_lines = yes draws the thin
# lines thicker at larger sizes (Bevel95's own choice; no, the default, as Windows 7 did);
# seven_aero = yes draws Vista/7 Aero glass (the default; no is Windows 7 Basic), in
# seven_color = sky (twilight, sea, leaf, lime, sun, pumpkin, ruby, fuchsia, blush, violet,
# lavender, taupe, chocolate, slate or frost), seven_transparency = no makes it opaque;
# host_sounds = yes (the default): the applied era's sounds from your ISO replace
# the host Windows sounds, reversibly; no restores yours.
# seven_peek = no: resting on Show desktop no longer peeks at the desktop.
# Glass on Bevel Frutivia's own Vista/7 windows (never another program's): glass = yes/no,
# glass_blur = 0..4 extra blur, glass_reflection = 0..200 percent, glass_color = a colour name
# above or RRGGBB, glass_intensity = 0..90, glass_glow = 0..3 caption glow.

# Colors: true (True Color), 256 (256 Colors: each look as its Windows looked on a 256-color
# screen) or 16 (16 Colors: as on a 16-color screen, a PC without its display driver).
colors = true

# Size: a number from 1 to 8 in quarter steps (1 = original pixel size, 2 = double, 1.75, 2.25,
# ...), or auto (the whole number nearest your Windows display scale, e.g. 150% -> 2). Only a whole
# number is pixel-exact.
scale = 2

# How a size between whole numbers is drawn: even (area average: every pixel the same size, edges
# mixed), even-light (area average in linear light), nearest (nearest neighbor: sharp, but pixels
# of uneven sizes) or smooth (bilinear). A whole size is always drawn exactly.
scaling = even

# The Taskbar Options of Windows 95: yes or no.
always_on_top = yes
auto_hide = no
small_icons = no
show_clock = yes

# Windows 2000's Start menu: show Favorites, show Log Off, scroll a Programs menu longer than the
# screen instead of more columns (yes or no).
favorites = no
log_off = yes
scroll_programs = no

# Bevel95's own clock: seconds ahead of the PC's clock (negative: behind). Double-click the
# clock to set it; 0 shows the PC's time. The PC's own clock is never changed.
clock_offset = 0

# The time zone Bevel95's clock keeps (Date/Time Properties, Time Zone page): pc (the PC's own)
# or a Windows zone name such as Eastern Standard Time; and whether it follows daylight saving
# time (yes or no).
clock_zone = pc
clock_dst = yes

# Bevel95's own desktop: a plain desktop in the look's color, over Windows' own (yes or no).
# Your own desktop icons stay underneath, untouched. With windows_display_settings = yes the
# desktop's Properties opens Windows' own display settings instead of Display Properties.
desktop = yes

# Tabs in folder windows (Bevel95's own): folder_tabs = over_files (the default), under_address,
# under_menu, above_menu or off; folder_tabs_close = tab (an X on each tab, the default) or end
# (one X at the row's end). Bevel95 Settings, Folders page, writes them.

# What the Programs menu shows (Bevel95 Settings, Programs page): everything (every program
# found on this PC), classic (only the classic programs that come with Bevel95) or ticked
# (only the programs ticked on that page; they are listed in programs.txt).
programs = everything

# What a press of the Windows key opens: find (Bevel95's Quick Search: type a few letters, Enter
# starts the program or does the thing found) or start (the Start menu). Ctrl+Esc always opens the Start
# menu.
windows_key = find

# What Windows key + E opens while Bevel95's bar shows, in the looks with Bevel95's own folder
# windows (95, 98, 2000; XP with xp_folders = own): classic (Bevel95's Windows Explorer on My
# Computer) or windows (Windows' own File Explorer). Shift+Win+E always opens Windows' own.
win_e = classic

# What Alt+Tab opens while Bevel95's bar shows: classic (the look's own switcher: the
# 95/98/2000 icon box, XP's, or Vista/7's thumbnail grid; Esc cancels, letting Alt go
# chooses) or windows (the host Windows' own switcher, untouched). Windows 3.1 keeps
# its Task List either way, and Win+Tab is always Windows' own.
alt_tab = classic

# The logon, welcome and lock screens: own (the look's welcome screen after Windows'
# own logon, our lock curtain when you lock from the bar or menu - a click lifts it,
# and its labelled button hands over to Windows' real lock, which asks the password -
# and the user list, whose other accounts hand over to Windows' sign-in) or windows
# (Windows' screens only). Bevel95 never asks or takes a password.
logon = own

# Task buttons: yes gives a program's windows one button (as Windows XP's \"Group similar
# taskbar buttons\"), no gives every window a button of its own (as Windows 95, 98 and 2000).
group = yes

# What Quick Search lists: programs (only programs: no web pages, documents, uninstallers or
# About entries) or everything (every entry of the Programs menu).
quick_search = programs

# The battery's percentage beside its icon in the notification area (yes or no; only on a PC
# with a battery).
battery_percent = no

# Check for a new version: one request to github.com a little after the taskbar starts and once a
# day, which sends nothing about you or this PC (yes or no).
update_check = yes

# Monitor Lines: the faint dark lines of an old monitor over the screen, every second row at size
# 2 (every third at 3, ...): off, light, medium or strong. They show only at a whole size from 2 up.
monitor_lines = off

# Quick Launch, the small icons right of the Start button: quick_launch = yes or no. Without such
# a line each look decides (Windows 98 and 2000 yes, Windows 95 no).

# The look's mouse pointers over the whole screen while Bevel95 runs: pointers = yes or no. Without
# such a line they are on, unless you chose a pointer scheme of your own in Windows. Windows' larger
# or colored pointers (its accessibility settings) are always left alone.

# Today's programs' icons are drawn in the old style in the Windows 95, 98 and 2000 looks at True
# Color. To see them as Windows draws them today, add the line icon_style = modern (and
# icon_style = classic, or no line, for the old style again). It takes effect at the next start.
";

/// Where in a `Config` a yes/no setting lives.
type Flag = fn(&mut Config) -> &mut bool;

/// The settings-file names of the yes/no settings, with their field.
const FLAG_KEYS: [(&str, Flag); 9] = [
    ("always_on_top", |c| &mut c.options.always_on_top),
    ("auto_hide", |c| &mut c.options.auto_hide),
    ("small_icons", |c| &mut c.options.small_icons),
    ("show_clock", |c| &mut c.options.show_clock),
    ("favorites", |c| &mut c.start.favorites),
    ("log_off", |c| &mut c.start.log_off),
    ("desktop", |c| &mut c.desktop),
    ("group", |c| &mut c.group),
    ("scroll_programs", |c| &mut c.start.scroll_programs),
];

/// The settings-file lines of the yes/no settings in `config`, as (name, value) pairs.
pub fn flag_settings(config: &Config) -> [(&'static str, &'static str); 9] {
    let mut config = *config;
    FLAG_KEYS.map(|(key, field)| (key, if *field(&mut config) { "yes" } else { "no" }))
}

/// Reads a settings file. Lines it doesn't understand are skipped and described in the
/// returned warnings; anything not set keeps its default.
pub fn parse(text: &str) -> (Config, Vec<String>) {
    // A file saved "UTF-8 with BOM" (Notepad, PowerShell's Set-Content -Encoding utf8): the mark
    // is not part of the first setting (the safety review of 2026-11-18, suspected 4).
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut config = Config::default();
    let mut warnings = Vec::new();
    for (n, line) in text.lines().enumerate() {
        let line = line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let mut warn = |what: &str| warnings.push(format!("line {}: {what}", n + 1));
        let Some((key, value)) = line.split_once('=') else {
            warn("expected `name = value`");
            continue;
        };
        let (key, value) = (key.trim().to_ascii_lowercase(), value.trim().to_ascii_lowercase());
        if let Some((_, field)) = FLAG_KEYS.iter().find(|(k, _)| *k == key) {
            match value.as_str() {
                "yes" | "true" | "on" | "1" => *field(&mut config) = true,
                "no" | "false" | "off" | "0" => *field(&mut config) = false,
                _ => warn(&format!("{key} must be yes or no")),
            }
            continue;
        }
        if config.glass.apply_line(&key, &value) {
            continue;
        }
        match key.as_str() {
            "era" => match value.as_str() {
                "win95" | "95" => config.era = Era::Win95,
                "win98" | "98" => config.era = Era::Win98,
                "win2000" | "2000" => config.era = Era::Win2000,
                _ => warn("era must be win95, win98 or win2000"),
            },
            "colors" => match Depth::from_setting(&value) {
                Some(depth) => config.colors = depth,
                None => warn("colors must be true, 256 or 16"),
            },
            "monitor_lines" => match crate::monitor_lines::Strength::from_setting(&value) {
                Some(strength) => config.monitor_lines = strength,
                None => warn("monitor_lines must be off, light, medium or strong"),
            },
            "folder_tabs" => match crate::folder::tabs::Place::from_word(&value) {
                Some(place) => config.folder_tabs = place,
                None => warn("folder_tabs must be off, under_address, over_files, under_menu or above_menu"),
            },
            "bar_style" => match crate::theme::BarStyle::from_setting(&value) {
                Some(style) => config.bar_style = style,
                None => warn("bar_style must be classic, xp or 7"),
            },
            "folder_tabs_close" => match crate::folder::tabs::CloseAt::from_word(&value) {
                Some(at) => config.folder_tabs_close = at,
                None => warn("folder_tabs_close must be end or tab"),
            },
            "clock_offset" => match value.parse::<i64>() {
                Ok(seconds) => config.clock_offset = seconds,
                Err(_) => warn("clock_offset must be a whole number of seconds"),
            },
            "clock_zone" => match value.as_str() {
                "pc" | "" => config.clock_zone = None,
                name => match crate::timezone::known_key(name) {
                    Some(key) => config.clock_zone = Some(key),
                    None => warn("clock_zone must be pc or a zone of the Time Zone page"),
                },
            },
            "clock_dst" => match value.as_str() {
                "yes" | "true" | "on" | "1" => config.clock_dst = true,
                "no" | "false" | "off" | "0" => config.clock_dst = false,
                _ => warn("clock_dst must be yes or no"),
            },
            "battery_percent" => match value.as_str() {
                "yes" | "true" | "on" | "1" => config.battery_percent = true,
                "no" | "false" | "off" | "0" => config.battery_percent = false,
                _ => warn("battery_percent must be yes or no"),
            },
            "update_check" => match value.as_str() {
                "yes" | "true" | "on" | "1" => config.update_check = true,
                "no" | "false" | "off" | "0" => config.update_check = false,
                _ => warn("update_check must be yes or no"),
            },
            "windows_display_settings" => match value.as_str() {
                "yes" | "true" | "on" | "1" => config.windows_display_settings = true,
                "no" | "false" | "off" | "0" => config.windows_display_settings = false,
                _ => warn("windows_display_settings must be yes or no"),
            },
            "quick_launch" => match value.as_str() {
                "yes" | "true" | "on" | "1" => config.quick_launch = Some(true),
                "no" | "false" | "off" | "0" => config.quick_launch = Some(false),
                _ => warn("quick_launch must be yes or no"),
            },
            "pointers" => match value.as_str() {
                "yes" | "true" | "on" | "1" => config.pointers = Some(true),
                "no" | "false" | "off" | "0" => config.pointers = Some(false),
                _ => warn("pointers must be yes or no"),
            },
            "programs" => match Shown::from_setting(&value) {
                Some(shown) => config.programs = shown,
                None => warn("programs must be everything, classic or ticked"),
            },
            "windows_key" => match WindowsKey::from_setting(&value) {
                Some(key) => config.windows_key = key,
                None => warn("windows_key must be find or start"),
            },
            "win_e" => match WinE::from_setting(&value) {
                Some(w) => config.win_e = w,
                None => warn("win_e must be classic or windows"),
            },
            "alt_tab" => match AltTab::from_setting(&value) {
                Some(a) => config.alt_tab = a,
                None => warn("alt_tab must be classic or windows"),
            },
            "logon" => match LogonScreens::from_setting(&value) {
                Some(a) => config.logon = a,
                None => warn("logon must be own or windows"),
            },
            "quick_search" => match QuickSearch::from_setting(&value) {
                Some(q) => config.quick_search = q,
                None => warn("quick_search must be programs or everything"),
            },
            "scaling" => match Way::from_setting(&value) {
                Some(way) => config.scaling = way,
                None => warn("scaling must be even, even-light, nearest or smooth"),
            },
            // Not among the flags `flag_settings` writes: nobody writes this line.
            "xp_folders" => match value.as_str() {
                "own" => config.xp_folders_own = true,
                "windows" => config.xp_folders_own = false,
                _ => warn("xp_folders must be own or windows"),
            },
            // Not among the flags `flag_settings` writes: Bevel95 Settings' Theme page writes this line
            // by itself, only when it is changed.
            "xp_drawn" => match value.as_str() {
                "upscaled" => config.xp_upscaled = true,
                "exact" => config.xp_upscaled = false,
                _ => warn("xp_drawn must be exact or upscaled"),
            },
            // Windows XP's "Hide inactive icons" (Taskbar Properties under the XP style): not among
            // the flags `flag_settings` writes; written only when it is changed.
            "hide_inactive" => match value.as_str() {
                "yes" | "true" | "on" | "1" => config.options.hide_inactive = true,
                "no" | "false" | "off" | "0" => config.options.hide_inactive = false,
                _ => warn("hide_inactive must be yes or no"),
            },
            // By hand only: nobody writes this line.
            "icon_style" => match crate::icon_style::IconStyle::from_setting(&value) {
                Some(style) => config.icon_style = style,
                None => warn("icon_style must be classic or modern"),
            },
            "seven_thick_lines" => match value.as_str() {
                "yes" | "true" | "on" | "1" => config.seven_thick_lines = true,
                "no" | "false" | "off" | "0" => config.seven_thick_lines = false,
                _ => warn("seven_thick_lines must be yes or no"),
            },
            "seven_peek" => match value.as_str() {
                "yes" | "true" | "on" | "1" => config.seven_peek = true,
                "no" | "false" | "off" | "0" => config.seven_peek = false,
                _ => warn("seven_peek must be yes or no"),
            },
            "host_sounds" => match value.as_str() {
                "yes" | "true" | "on" | "1" => config.host_sounds = true,
                "no" | "false" | "off" | "0" => config.host_sounds = false,
                _ => warn("host_sounds must be yes or no"),
            },
            "seven_aero" => match value.as_str() {
                "yes" | "true" | "on" | "1" => config.seven_aero = true,
                "no" | "false" | "off" | "0" => config.seven_aero = false,
                _ => warn("seven_aero must be yes or no"),
            },
            "seven_color" => match crate::seven::glass::Colorization::named(&value) {
                Some(c) => config.seven_color = c,
                None => warn("seven_color must be one of Windows 7's sixteen colors, such as sky"),
            },
            "seven_transparency" => match value.as_str() {
                "yes" | "true" | "on" | "1" => config.seven_transparency = true,
                "no" | "false" | "off" | "0" => config.seven_transparency = false,
                _ => warn("seven_transparency must be yes or no"),
            },
            // 0.1.7 hid Windows XP and 7 unless a person added `later_looks = yes` by hand; since
            // 0.1.8 they are always offered, so the line means nothing now. Kept quiet on
            // purpose (no warning); the file is never rewritten for it.
            "later_looks" => {}
            // A fresh portable copy's request for the first-launch welcome (`welcome::wanted` reads
            // it; OK takes the line away).
            "welcome" => {}
            // A portable copy's note before its first start was seen (`before_note::seen` reads it;
            // written at its Continue).
            "start_note" => {}
            "scale" | "scale_xp" | "scale_7" | "scale_vista" => {
                let style = match key.as_str() {
                    "scale_xp" => crate::theme::BarStyle::Xp,
                    "scale_7" => crate::theme::BarStyle::Seven,
                    "scale_vista" => crate::theme::BarStyle::Vista,
                    _ => crate::theme::BarStyle::Classic,
                };
                match value.as_str() {
                    "auto" => config.set_scale_of(style, None),
                    number => match Scale::parse(number) {
                        Some((s, exact)) => {
                            config.set_scale_of(style, Some(s));
                            if !exact {
                                warn(&format!("{key} {number} is not a quarter step: using {}", s.label()));
                            }
                        }
                        None => warn(&format!("{key} must be auto or a number from 1 to 8 in quarter steps (1, 1.25, 1.5, ...)")),
                    },
                }
            }
            _ => warn(&format!("unknown setting `{key}`")),
        }
    }
    (config, warnings)
}

/// `text` with its `key` line set to `value` (added if missing); every other line,
/// comments included, is kept as it was. With the key on several lines, the LAST one is set: it is
/// the one `parse` goes by (an outside review of 2026-12-12, finding 40: the first was set, and the
/// setting came back at the next start).
pub fn with_setting(text: &str, key: &str, value: &str) -> String {
    let is_key = |line: &str| {
        let setting = line.split('#').next().unwrap_or("");
        setting.split_once('=').is_some_and(|(k, _)| k.trim().eq_ignore_ascii_case(key))
    };
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    match lines.iter().rposition(|line| is_key(line)) {
        Some(last) => lines[last] = format!("{key} = {value}"),
        None => lines.push(format!("{key} = {value}")),
    }
    lines.join("\n") + "\n"
}

/// `text` without its `key` lines (the setting absent again: its default decides); every other
/// line, comments included, kept as it was.
pub fn without_setting(text: &str, key: &str) -> String {
    let kept: Vec<&str> = text
        .lines()
        .filter(|line| {
            let setting = line.split('#').next().unwrap_or("");
            !setting.split_once('=').is_some_and(|(k, _)| k.trim().eq_ignore_ascii_case(key))
        })
        .collect();
    kept.join("\n") + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An outside review of 2026-12-12, finding 40: a settings.txt with a setting on two lines (the
    /// last one counts) gets the change where it counts; comments and other settings stay.
    #[test]
    fn a_setting_on_two_lines_is_changed_where_it_counts() {
        let text = "# Bevel95's settings\nera = win95\nauto_hide = no # mine\nscale = 2\nera = win98\n# the end\n";
        assert_eq!(parse(text).0.era, Era::Win98, "the last line counts");
        let changed = with_setting(text, "era", "win2000");
        assert_eq!(parse(&changed).0.era, Era::Win2000, "and is the one changed");
        assert_eq!(changed, "# Bevel95's settings\nera = win95\nauto_hide = no # mine\nscale = 2\nera = win2000\n# the end\n");
        let once = with_setting("era = win95\n", "era", "win98");
        assert_eq!(once, "era = win98\n");
        let added = with_setting("# only a comment\n", "era", "win98");
        assert_eq!(added, "# only a comment\nera = win98\n");
    }

    #[test]
    fn a_setting_can_be_made_absent_again() {
        let text = with_setting(DEFAULT_FILE, "pointers", "no");
        assert_eq!(parse(&text).0.pointers, Some(false));
        let back = without_setting(&text, "pointers");
        assert_eq!(parse(&back).0.pointers, None);
        assert_eq!(back, without_setting(DEFAULT_FILE, "pointers"), "the comment about it stays");
        assert!(back.contains("pointers = yes or no"), "comments are kept");
        assert_eq!(without_setting(&back, "pointers"), back, "nothing to take: unchanged");
    }

    /// Windows 2000's "Scroll the Programs menu" is read from settings.txt and written back (the
    /// review of brief 91, 14).
    #[test]
    fn scroll_programs_is_read_and_written_back() {
        assert!(!Config::default().start.scroll_programs, "off on a fresh installation");
        let (on, warnings) = parse(&DEFAULT_FILE.replace("scroll_programs = no", "scroll_programs = yes"));
        assert!(warnings.is_empty(), "{warnings:?}");
        assert!(on.start.scroll_programs);
        let written = flag_settings(&on).into_iter().find(|(k, _)| *k == "scroll_programs");
        assert_eq!(written, Some(("scroll_programs", "yes")));
        let text = with_setting(DEFAULT_FILE, "scroll_programs", "yes");
        assert!(parse(&text).0.start.scroll_programs, "written back, read again");
        assert!(!parse(&with_setting(&text, "scroll_programs", "no")).0.start.scroll_programs);
    }

    /// The owner's change of 2026-11-25: tabs are on by default (over the file list, the X on the
    /// tab in front); a file that says otherwise keeps what it says, `off` too.
    #[test]
    fn tabs_are_on_unless_the_file_says_otherwise() {
        use crate::folder::tabs::{CloseAt, Place};
        let fresh = parse("era = win98\n").0;
        assert_eq!((fresh.folder_tabs, fresh.folder_tabs_close), (Place::OverFiles, CloseAt::Tab));
        assert_eq!(parse(DEFAULT_FILE).0.folder_tabs, Place::OverFiles, "a new settings.txt has no line for them");
        let own = parse("folder_tabs = over_files\nfolder_tabs_close = tab\n").0;
        assert_eq!((own.folder_tabs, own.folder_tabs_close), (Place::OverFiles, CloseAt::Tab));
        let other = parse("folder_tabs = above_menu\nfolder_tabs_close = end\n").0;
        assert_eq!((other.folder_tabs, other.folder_tabs_close), (Place::AboveMenu, CloseAt::End));
        assert_eq!(parse("folder_tabs = off\n").0.folder_tabs, Place::Off);
    }

    #[test]
    fn default_file_gives_default_config() {
        assert_eq!(parse(DEFAULT_FILE), (Config::default(), vec![]));
        assert_eq!(Config::default().era, Era::Win95);
        assert_eq!(Config::default().scale, Some(Scale::whole(2)));
        let o = Config::default().options;
        assert!(o.always_on_top && o.show_clock && !o.auto_hide && !o.small_icons);
        assert!(Config::default().desktop, "the desktop is shown unless switched off");
        // A settings file from before the desktop existed has no line for it: it is shown.
        assert!(parse("era = win98\n").0.desktop);
        assert!(!parse("desktop = no\n").0.desktop);
    }

    #[test]
    fn reads_what_the_programs_menu_shows() {
        // A settings file from before the choice existed: everything, as the menu showed.
        assert_eq!(parse("era = win98\n").0.programs, Shown::Everything);
        assert_eq!(parse("programs = Classic\n").0.programs, Shown::Classic);
        assert_eq!(parse("programs = ticked  # my own list\n").0.programs, Shown::Ticked);
        let (c, w) = parse("programs = some\n");
        assert_eq!((c.programs, w.len()), (Shown::Everything, 1));
        for shown in Shown::ALL {
            assert_eq!(parse(&with_setting(DEFAULT_FILE, "programs", shown.setting())).0.programs, shown);
        }
    }

    /// `win_e` (2026-12-09): classic by default (also in a file from before it), either word in any
    /// case, a wrong word warned of and the default kept.
    #[test]
    fn reads_what_win_e_opens() {
        assert_eq!(parse("era = win98\n").0.win_e, WinE::Classic);
        assert_eq!(parse("win_e = Windows\n").0.win_e, WinE::Windows);
        let (c, w) = parse("win_e = explorer\n");
        assert_eq!((c.win_e, w.len()), (WinE::Classic, 1));
        assert_eq!(parse(DEFAULT_FILE).0.win_e, WinE::Classic);
        for w in WinE::ALL {
            assert_eq!(parse(&with_setting(DEFAULT_FILE, "win_e", w.setting())).0.win_e, w);
        }
    }

    /// `alt_tab` (lot 3): classic by default (also in a file from before it), either
    /// word in any case, a wrong word warned of and the default kept.
    #[test]
    fn reads_what_alt_tab_opens() {
        assert_eq!(parse("era = win98\n").0.alt_tab, AltTab::Classic);
        assert_eq!(parse("alt_tab = Windows\n").0.alt_tab, AltTab::Windows);
        let (c, w) = parse("alt_tab = flip\n");
        assert_eq!((c.alt_tab, w.len()), (AltTab::Classic, 1));
        assert_eq!(parse(DEFAULT_FILE).0.alt_tab, AltTab::Classic);
        for a in AltTab::ALL {
            assert_eq!(parse(&with_setting(DEFAULT_FILE, "alt_tab", a.setting())).0.alt_tab, a);
        }
    }

    /// `logon` (lot 4): own by default (also in a file from before it), either
    /// word in any case, a wrong word warned of and the default kept.
    #[test]
    fn reads_the_logon_screens_setting() {
        assert_eq!(parse("era = win98\n").0.logon, LogonScreens::Own);
        assert_eq!(parse("logon = Windows\n").0.logon, LogonScreens::Windows);
        let (c, w) = parse("logon = credential-provider\n");
        assert_eq!((c.logon, w.len()), (LogonScreens::Own, 1));
        assert_eq!(parse(DEFAULT_FILE).0.logon, LogonScreens::Own);
        for a in LogonScreens::ALL {
            assert_eq!(parse(&with_setting(DEFAULT_FILE, "logon", a.setting())).0.logon, a);
        }
    }

    #[test]
    fn reads_what_the_windows_key_opens() {
        // A settings file from before the setting existed: Find, the owner's default.
        assert_eq!(parse("era = win98\n").0.windows_key, WindowsKey::Find);
        assert_eq!(parse("windows_key = Start\n").0.windows_key, WindowsKey::Start);
        let (c, w) = parse("windows_key = menu\n");
        assert_eq!((c.windows_key, w.len()), (WindowsKey::Find, 1));
        for key in WindowsKey::ALL {
            assert_eq!(parse(&with_setting(DEFAULT_FILE, "windows_key", key.setting())).0.windows_key, key);
        }
    }

    #[test]
    fn reads_what_quick_search_lists() {
        // A settings file from before the setting existed: programs only.
        assert_eq!(parse("era = win98\n").0.quick_search, QuickSearch::Programs);
        assert_eq!(parse("quick_search = Everything\n").0.quick_search, QuickSearch::Everything);
        let (c, w) = parse("quick_search = all\n");
        assert_eq!((c.quick_search, w.len()), (QuickSearch::Programs, 1));
        for q in QuickSearch::ALL {
            assert_eq!(parse(&with_setting(DEFAULT_FILE, "quick_search", q.setting())).0.quick_search, q);
        }
    }

    #[test]
    fn reads_the_colors() {
        // A settings file from before the setting existed: True Color, as everything was drawn.
        assert_eq!(parse("era = win98\n").0.colors, Depth::TrueColor);
        // A fresh settings.txt, an empty one and the defaults: True Color (2026-12-12: the choice
        // left Bevel95 Settings for Display Properties' Settings tab; the default stays).
        assert_eq!(parse(DEFAULT_FILE).0.colors, Depth::TrueColor);
        assert_eq!((parse("").0.colors, Config::default().colors), (Depth::TrueColor, Depth::TrueColor));
        assert_eq!(parse("colors = 16\n").0.colors, Depth::Sixteen);
        assert_eq!(parse("COLORS = True  # as today\n").0.colors, Depth::TrueColor);
        assert_eq!(parse("colors = 256\n").0.colors, Depth::TwoFiftySix);
        // A value it does not know (as an older Bevel95 met `colors = 256`): True Color and a
        // warning, nothing else changed.
        let (c, w) = parse("colors = 65536\nera = win98\n");
        assert_eq!((c.colors, c.era, w.len()), (Depth::TrueColor, Era::Win98, 1));
        for depth in Depth::ALL {
            assert_eq!(parse(&with_setting(DEFAULT_FILE, "colors", depth.setting())).0.colors, depth);
        }
    }

    /// Monitor Lines (brief 102): read, written and kept through a change of size, also to a size
    /// where the lines cannot show.
    #[test]
    fn reads_the_monitor_lines() {
        use crate::monitor_lines::Strength;
        // A settings file from before the setting existed: off.
        assert_eq!(parse("era = win98\n").0.monitor_lines, Strength::Off);
        assert_eq!(Config::default().monitor_lines, Strength::Off);
        assert_eq!(parse("Monitor_Lines = Medium  # the owner's\n").0.monitor_lines, Strength::Medium);
        let (c, w) = parse("monitor_lines = 0.23\nera = win2000\n");
        assert_eq!((c.monitor_lines, c.era, w.len()), (Strength::Off, Era::Win2000, 1));
        for s in Strength::ALL {
            let text = with_setting(DEFAULT_FILE, "monitor_lines", s.setting());
            assert_eq!(parse(&text), (Config { monitor_lines: s, ..Config::default() }, vec![]));
            // A new size (1.75, 1, 3) leaves the line as it was.
            for size in ["1.75", "1", "3"] {
                let resized = with_setting(&text, "scale", size);
                assert_eq!(parse(&resized).0.monitor_lines, s, "{size}");
                assert_eq!(parse(&resized).0.scale.map(|x| x.label()), Some(size.to_string()));
            }
        }
        // Saving the yes/no settings never writes its line.
        assert!(flag_settings(&Config { monitor_lines: Strength::Strong, ..Config::default() })
            .iter()
            .all(|(key, _)| *key != "monitor_lines"));
    }

    #[test]
    fn reads_whether_buttons_are_grouped() {
        // A settings file from before the setting existed: grouped, as the bar always was.
        assert!(parse("era = win98\n").0.group);
        assert!(!parse("group = no\n").0.group);
        assert!(parse("GROUP = Yes  # one per program\n").0.group);
        let (c, w) = parse("group = sometimes\n");
        assert!(c.group && w.len() == 1);
        assert_eq!(flag_settings(&Config { group: false, ..Config::default() })[7], ("group", "no"));
    }

    #[test]
    fn reads_whether_to_check_for_a_new_version() {
        // Brief 125: on unless switched off, a file from before the setting included.
        assert!(parse("era = win98\n").0.update_check);
        assert!(Config::default().update_check && parse(DEFAULT_FILE).0.update_check);
        assert!(!parse("update_check = no\n").0.update_check);
        let (c, w) = parse("update_check = sometimes\n");
        assert!(c.update_check && w.len() == 1);
        let text = with_setting(DEFAULT_FILE, "update_check", "no");
        assert_eq!(parse(&text), (Config { update_check: false, ..Config::default() }, vec![]));
    }

    #[test]
    fn reads_the_icon_style_written_by_hand() {
        use crate::icon_style::IconStyle;
        // Classic unless a person wrote modern; the default file has no such line (a comment only).
        assert_eq!(parse(DEFAULT_FILE), (Config::default(), vec![]));
        assert_eq!(Config::default().icon_style, IconStyle::Classic);
        assert_eq!(parse("icon_style = modern\n").0.icon_style, IconStyle::Modern);
        assert_eq!(parse("icon_style = classic\n").0.icon_style, IconStyle::Classic);
        let (c, w) = parse("icon_style = shiny\n");
        assert!(c.icon_style == IconStyle::Classic && w.len() == 1);
    }

    /// Windows 7's Peek at desktop: on unless switched off.
    #[test]
    fn reads_whether_show_desktop_peeks() {
        assert!(parse("era = win98\n").0.seven_peek && Config::default().seven_peek);
        assert!(!parse("seven_peek = no\n").0.seven_peek);
        let (c, w) = parse("seven_peek = maybe\n");
        assert!(c.seven_peek && w.len() == 1);
    }

    #[test]
    fn reads_whether_the_battery_shows_its_percentage() {
        // A settings file from before the setting existed: off, as the bar always was.
        assert!(!parse("era = win98\n").0.battery_percent);
        assert!(!Config::default().battery_percent);
        assert!(parse("Battery_Percent = Yes  # beside the icon\n").0.battery_percent);
        let (c, w) = parse("battery_percent = maybe\n");
        assert!(!c.battery_percent && w.len() == 1);
        for on in [true, false] {
            let text = with_setting(DEFAULT_FILE, "battery_percent", if on { "yes" } else { "no" });
            assert_eq!(parse(&text), (Config { battery_percent: on, ..Config::default() }, vec![]));
        }
        // Saving the other yes/no settings never writes its line.
        assert!(flag_settings(&Config { battery_percent: true, ..Config::default() })
            .iter()
            .all(|(key, _)| *key != "battery_percent"));
        let saved = with_setting("era = win98\n", "group", "no");
        assert!(!saved.contains("battery_percent"));
    }

    #[test]
    fn pointers_have_three_states() {
        assert_eq!(Config::default().pointers, None);
        assert_eq!(parse(DEFAULT_FILE).0.pointers, None, "the file's comment sets nothing");
        assert_eq!(parse("pointers = yes\n").0.pointers, Some(true));
        assert_eq!(parse("Pointers = Off  # mine\n").0.pointers, Some(false));
        let (c, w) = parse("pointers = maybe\n");
        assert!(c.pointers.is_none() && w.len() == 1);
        assert!(!flag_settings(&Config { pointers: Some(true), ..Config::default() }).iter().any(|(k, _)| *k == "pointers"));
    }

    #[test]
    fn quick_launch_follows_the_look_until_it_is_set() {
        // Without the line (a new file has none): on in 98 and 2000, off in 95.
        let c = parse(DEFAULT_FILE).0;
        assert_eq!(c.quick_launch, None);
        assert_eq!(Era::ALL.map(|era| c.quick_launch_in(era)), [false, true, true]);
        let on = parse("era = win95\nquick_launch = yes\n").0;
        assert_eq!(Era::ALL.map(|era| on.quick_launch_in(era)), [true; 3]);
        let off = parse("quick_launch = off\n").0;
        assert_eq!(Era::ALL.map(|era| off.quick_launch_in(era)), [false; 3]);
        assert_eq!(parse("quick_launch = maybe\n").1.len(), 1);
        assert!(!flag_settings(&on).iter().any(|(k, _)| *k == "quick_launch"), "written only when changed");
    }

    #[test]
    fn reads_values_case_and_space_insensitively() {
        let (c, w) = parse("  ERA = Win2000  # my choice\r\nscale=auto\nAuto_Hide = Yes\nshow_clock=off\n");
        assert_eq!((c.era, c.scale), (Era::Win2000, None));
        assert!(c.options.auto_hide && !c.options.show_clock && c.options.always_on_top);
        assert!(w.is_empty(), "{w:?}");
        assert_eq!(parse("era = 98").0.era, Era::Win98);
    }

    #[test]
    fn reads_the_clock_zone() {
        let (c, w) = parse("clock_zone = Eastern Standard Time\nclock_dst = no\n");
        assert_eq!((c.clock_zone, c.clock_dst), (Some("Eastern Standard Time"), false));
        assert!(w.is_empty(), "{w:?}");
        assert_eq!(parse("clock_zone = PC").0.clock_zone, None);
        let (c, w) = parse("clock_zone = Mars Standard Time");
        assert_eq!((c.clock_zone, w.len()), (None, 1));
    }

    #[test]
    fn reads_sizes_in_quarter_steps() {
        let (c, w) = parse("scale = 1.75\n");
        assert_eq!((c.scale, w.len()), (Some(Scale::from_quarters(7)), 0));
        // A decimal comma, as many people write it.
        let (c, w) = parse("scale = 1,75\n");
        assert_eq!((c.scale, w.len()), (Some(Scale::from_quarters(7)), 0));
        // Another number goes to the nearest quarter, and the warning (which the log keeps) says so.
        let (c, w) = parse("scale = 2.2\n");
        assert_eq!(c.scale, Some(Scale::from_quarters(9)));
        assert_eq!(w, ["line 1: scale 2.2 is not a quarter step: using 2.25"]);
        for bad in ["0.75", "8.5", "big", "175%", "0", "-1", "9", "1,7,5"] {
            let (c, w) = parse(&format!("scale = {bad}\n"));
            assert_eq!((c.scale, w.len()), (Config::default().scale, 1), "{bad}");
        }
        // The automatic size is a whole number.
        let auto = parse("scale = auto\n").0;
        assert_eq!(auto.scale_at(144).quarters(), 8);
        assert_eq!(auto.scale_at(120).quarters(), 4);
        assert_eq!(parse("scale = 2.5\n").0.scale_at(96).quarters(), 10);
    }

    #[test]
    fn reads_how_a_quarter_size_is_drawn() {
        // A file from before the setting: even, the default.
        assert_eq!(parse("scale = 1.75\n").0.scale_at(96).way, Way::Even);
        for way in Way::ALL {
            let c = parse(&with_setting(DEFAULT_FILE, "scaling", way.setting())).0;
            assert_eq!((c.scaling, c.scale_at(96).way), (way, way));
        }
        assert_eq!(parse("scaling = Even-Light\n").0.scaling, Way::EvenLight);
        let (c, w) = parse("scaling = blurry\n");
        assert_eq!((c.scaling, w.len()), (Way::Even, 1));
        // The automatic size carries the way too (it only matters between whole numbers).
        assert_eq!(parse("scale = auto\nscaling = smooth\n").0.scale_at(144), Scale::whole(2).with_way(Way::Smooth));
    }

    #[test]
    fn a_byte_order_mark_is_not_part_of_the_first_setting() {
        let (c, w) = parse("\u{feff}era = 98\nscale = 3\n");
        assert_eq!((c.era, c.scale), (Era::Win98, Some(Scale::whole(3))));
        assert!(w.is_empty(), "{w:?}");
    }

    #[test]
    fn bad_lines_warn_and_keep_defaults() {
        let (c, w) = parse("era = winxp\nscale = 9\ncolor = teal\njust words\nsmall_icons = maybe\n");
        assert_eq!(c, Config::default());
        assert_eq!(w.len(), 5, "{w:?}");
        assert!(w[0].starts_with("line 1:") && w[4].starts_with("line 5:"));
    }

    #[test]
    fn the_desktops_properties_opens_bevel95s_window_unless_told_otherwise() {
        // Off by default: Properties opens Bevel95's Display Properties.
        assert!(!Config::default().windows_display_settings);
        assert!(!parse(DEFAULT_FILE).0.windows_display_settings);
        // `windows_display_settings` had this meaning for a day (2026-11-19, never in a release):
        // a file that kept the line means the same again.
        let text = "era = win2000\nwindows_display_settings = yes\ndesktop = no\n";
        let (c, w) = parse(text);
        assert_eq!((c.era, c.desktop, c.windows_display_settings), (Era::Win2000, false, true));
        assert!(w.is_empty(), "{w:?}");
        let (c, w) = parse("windows_display_settings = sometimes\n");
        assert!(!c.windows_display_settings && w.len() == 1);
        // Saving another setting leaves its line as it is; the yes/no settings never write it.
        assert_eq!(with_setting(text, "desktop", "yes"), "era = win2000\nwindows_display_settings = yes\ndesktop = yes\n");
        assert!(!flag_settings(&c).iter().any(|(k, _)| *k == "windows_display_settings"));
    }
    #[test]
    fn with_setting_changes_only_that_line() {
        let text = "# Size: scale = something in a comment\nera = win2000\nscale = auto  # mine\n";
        let changed = with_setting(text, "scale", "3");
        assert_eq!(changed, "# Size: scale = something in a comment\nera = win2000\nscale = 3\n");
        assert_eq!((parse(&changed).0.era, parse(&changed).0.scale), (Era::Win2000, Some(Scale::whole(3))));
        assert_eq!(with_setting("era = win95\n", "scale", "1"), "era = win95\nscale = 1\n");
        assert_eq!(parse(&with_setting(DEFAULT_FILE, "scale", "4")).0.scale, Some(Scale::whole(4)));
        for era in Era::ALL {
            assert_eq!(parse(&with_setting(DEFAULT_FILE, "era", era.setting())).0.era, era);
        }
    }

    #[test]
    fn hide_inactive_icons_is_ticked_unless_the_file_says_no() {
        assert!(parse(DEFAULT_FILE).0.options.hide_inactive, "XP's default: ticked");
        assert!(!parse("hide_inactive = no\n").0.options.hide_inactive);
        assert!(!flag_settings(&Config::default()).iter().any(|(k, _)| *k == "hide_inactive"), "written only when changed");
    }

    #[test]
    fn options_round_trip_through_the_file() {
        let config = Config {
            options: TaskbarOptions { always_on_top: false, auto_hide: true, small_icons: true, show_clock: false, hide_inactive: true },
            start: StartOptions { favorites: true, log_off: false, scroll_programs: false },
            desktop: false,
            ..Config::default()
        };
        let mut text = DEFAULT_FILE.to_string();
        for (key, value) in flag_settings(&config) {
            text = with_setting(&text, key, value);
        }
        assert_eq!(parse(&text), (config, vec![]));
        assert_eq!(flag_settings(&Config::default())[0], ("always_on_top", "yes"));
        assert_eq!(flag_settings(&Config::default())[5], ("log_off", "yes"));
        assert_eq!(flag_settings(&config)[6], ("desktop", "no"));
    }

    /// The owner, 2026-11-25: XP and 7 were "huge when they first come on". Each bar style keeps
    /// its own size: the classic looks `scale`, XP `scale_xp`, 7 `scale_7`; a style without its
    /// line is at the screen's own size, never the classic looks' one; each line is read back.
    /// The owner, 2026-11-25: under 7 without a `scale_7` line, the screen's own scaling when
    /// Windows 7 had it, else the largest of 100/125/150/200% not above it; the others whole.
    #[test]
    fn windows_7_starts_at_the_screens_own_scaling_when_it_had_it() {
        use crate::theme::BarStyle;
        let seven = |dpi| scale_in_force_for(BarStyle::Seven, None, Way::Even, dpi).quarters();
        assert_eq!([96, 120, 144, 168, 192, 288].map(seven), [4, 5, 6, 6, 8, 8]);
        assert_eq!(seven(72), 4, "below 100%: 1");
        let classic = |dpi| scale_in_force_for(BarStyle::Classic, None, Way::Even, dpi).quarters();
        assert_eq!([96, 120, 144, 168, 192, 288].map(classic), [96, 120, 144, 168, 192, 288].map(|d| Scale::whole(scale_for_dpi(d)).quarters()));
        let xp = |dpi| scale_in_force_for(BarStyle::Xp, None, Way::Even, dpi).quarters();
        assert_eq!(xp(120), classic(120));
        // A size set wins.
        assert_eq!(scale_in_force_for(BarStyle::Seven, Some(Scale::whole(3)), Way::Even, 120).quarters(), 12);
    }

    /// The owner, 2026-11-27: "Make upscaled default." A file that says exact keeps it.
    #[test]
    fn xp_is_drawn_upscaled_unless_the_file_says_exact() {
        assert!(parse("").0.xp_upscaled);
        assert!(parse("xp_drawn = upscaled\n").0.xp_upscaled);
        let (c, w) = parse("xp_drawn = exact\n");
        assert!(!c.xp_upscaled && w.is_empty());
        assert!(parse("xp_drawn = blurry\n").0.xp_upscaled, "a wrong word: the default");
        assert!(parse("").0.xp_folders_own && !parse("xp_folders = windows\n").0.xp_folders_own);
        assert!(parse("xp_folders = own\n").0.xp_folders_own && parse("xp_folders = maybe\n").0.xp_folders_own);
    }

    #[test]
    fn each_bar_style_keeps_its_own_size() {
        use crate::theme::BarStyle;
        let text = "scale = 3\nbar_style = 7\n";
        let (c, w) = parse(text);
        assert!(w.is_empty());
        assert_eq!((c.scale_of(BarStyle::Classic), c.scale_of(BarStyle::Xp), c.scale_of(BarStyle::Seven)), (Some(Scale::whole(3)), None, None));
        // 7 without its line: the screen's own scaling (1 at 96 DPI, 1.5 at 144: Windows 7's
        // 150%, 2026-11-25), not the classic 3.
        assert_eq!(c.scale_at(96).quarters(), 4);
        assert_eq!(c.scale_at(144).quarters(), 6);
        // Chosen under each style: its own line only.
        let text = with_setting(text, scale_key(BarStyle::Seven), "1.75");
        let text = with_setting(&text, scale_key(BarStyle::Xp), "2");
        let (c, w) = parse(&text);
        assert!(w.is_empty(), "{w:?}");
        assert_eq!(c.scale_of(BarStyle::Classic), Some(Scale::whole(3)), "the classic looks' size untouched");
        assert_eq!(c.scale_of(BarStyle::Seven), Some(Scale::from_quarters(7)));
        assert_eq!(c.scale_of(BarStyle::Xp), Some(Scale::whole(2)));
        assert_eq!(c.scale_at(96).quarters(), 7, "7 in use: its size");
        assert_eq!(parse(&with_setting(&text, "bar_style", "xp")).0.scale_at(96).quarters(), 8);
        assert_eq!(parse(&with_setting(&text, "bar_style", "classic")).0.scale_at(96).quarters(), 12);
        let (c, _) = parse("scale_xp = auto\nscale_7 = 9\n");
        assert_eq!((c.scale_xp, c.scale_7), (None, None));
        let mut c = Config::default();
        c.set_scale_of(BarStyle::Xp, Some(Scale::whole(4)));
        assert_eq!((c.scale, c.scale_xp, c.scale_7), (Some(DEFAULT_SCALE), Some(Scale::whole(4)), None));
    }
}
