//! The two property sheets. Taskbar Properties has Windows' own pages (Taskbar Options and
//! Start Menu Programs; in Windows 2000 General and Advanced), drawn as Windows drew them.
//! Bevel95 Settings is the same kind of window for everything that is Bevel95's own (the look,
//! the size, starting with Windows, its clock; on a second page the Windows key and grouping
//! the task buttons; on a third its desktop; on a fourth what the Programs menu shows), so that Windows' window holds only what Windows' had. `Sheet`
//! says which of the two a window is.
//!
//! Windows 95 (with Internet Explorer 4's taskbar), Windows 98 and Windows 2000, run in the
//! v86 emulator and read pixel for pixel, show windows of the same size and frame; 95 and 98
//! are identical, preview picture included. Every position here comes from there
//! (docs/theme-spec.md, "Taskbar Properties"); the preview is put together from five pictures
//! cut from it, as Windows put it together from its own. Since 2026-11-18 every picture is the
//! Reference PCs' own (`art/src/assets.rs`): 98's and 2000's found identical on their PCs, and the
//! 95 look has plain Windows 95's Start menus and taskbar (its PC's Taskbar Properties; the window
//! and the frame's places are the same, `vm/own-pictures`). Bevel95 Settings' page is ours, built
//! from the same parts. This module only lays out and draws; the platform layer owns the
//! windows and carries out the choices.

use crate::config::{MENU_SCALES, StartOptions, TaskbarOptions, WindowsKey};
use crate::dialog::{self, OPTION_OFF, OPTION_ON, TitleButtons};
use crate::fb::{Framebuffer, Rect};
use crate::kit::{self, Effect, Key, Mods, Press};
use crate::paint::CHECK_ART;
use crate::programs::{self, Row, RowKind, Shown, Tick};
use crate::scale::{Scale, Way};
use crate::scroll::ScrollBar;
use crate::text::{Font, Fonts, split_access_key};
use crate::monitor_lines::Strength;
use crate::theme::{BarStyle, Colors, Depth, Era, Theme, rgb};
use crate::tree::{self, TreeRow, TreeStyle, Zone};

/// Everything the two windows set (each puts only its own part into effect: `Sheet::merge`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Values {
    pub options: TaskbarOptions,
    pub start: StartOptions,
    pub era: Era,
    /// True Color, 256 Colors or 16 Colors (`colors`): no longer on Bevel95 Settings' pages since
    /// 2026-12-12 (Display Properties' Settings tab, the Bevel95 menu's Colors, Quick Search), kept
    /// here so that neither window puts back an old one (`Sheet::merge`).
    pub colors: Depth,
    /// The size, with the way a size between whole numbers is drawn.
    pub scale: Scale,
    pub start_with_windows: bool,
    /// Seconds Bevel95's clock runs ahead of the PC's (Date/Time Properties sets it; "Use the
    /// PC's Time" puts it back to 0).
    pub clock_offset: i64,
    /// Bevel95's own desktop is shown over Windows' (the desktop's own menu switches it off).
    pub desktop: bool,
    /// What the Programs menu shows (Bevel95 Settings, Programs page). The programs ticked by
    /// hand are not a value here: they are the window's list (`ProgramList`).
    pub programs: Shown,
    /// What a lone press of the Windows key opens (Bevel95 Settings, Taskbar page).
    pub windows_key: WindowsKey,
    /// Windows key + E opens Bevel95's own Windows Explorer (Bevel95 Settings, Taskbar page, in the
    /// Windows key group; `win_e = classic`, 2026-12-09); off, Windows' own File Explorer.
    pub win_e_classic: bool,
    /// A program's windows share one task button (Bevel95 Settings, Taskbar page).
    pub group: bool,
    /// Quick Search lists every entry of the Programs menu, not only its programs (Bevel95
    /// Settings, Taskbar page; `quick_search = everything`).
    pub quick_search_all: bool,
    /// The battery's percentage stands beside its icon (Bevel95 Settings, Taskbar page).
    pub battery_percent: bool,
    /// The bar checks for a new version (Bevel95 Settings, General page; brief 125).
    pub update_check: bool,
    /// Quick Launch shows (Bevel95 Settings, Taskbar page; the bar's Toolbars menu): what holds
    /// now, the look's default while settings.txt does not say.
    pub quick_launch: bool,
    /// Properties on the classic desktop's menu opens Windows' own display settings instead of
    /// Bevel95's Display Properties (Bevel95 Settings, Desktop page; `windows_display_settings`).
    pub windows_display: bool,
    /// Monitor Lines (Bevel95 Settings, Desktop page; `monitor_lines`; brief 102).
    pub monitor_lines: Strength,
    /// Tabs in folder windows (Bevel95 Settings, Folders page; `folder_tabs`,
    /// `folder_tabs_close`; brief 110).
    pub folder_tabs: crate::folder::tabs::Place,
    pub folder_tabs_close: crate::folder::tabs::CloseAt,
    /// How the taskbar and the Start menu are drawn (brief 112; `bar_style`): Windows XP's is the
    /// Look group's fourth choice, with `era` 2000.
    pub bar_style: crate::theme::BarStyle,
    /// Bevel95's own "Thicker lines at larger sizes" under the 7 style (General page, in the place
    /// of the quarter sizes' box; `seven_thick_lines`; brief 120, step 4).
    pub seven_thick: bool,
    /// The 7 style's Aero look, its colour and its Enable transparency (`seven_aero`,
    /// `seven_color`, `seven_transparency`; the Theme page's Aero list and Transparency box).
    pub seven_aero: bool,
    pub seven_color: crate::seven::glass::Colorization,
    pub seven_transparency: bool,
    /// Era sounds replace the host Windows sounds (`host_sounds`; Theme page).
    pub host_sounds: bool,
    /// Windows XP above size 1 drawn from Bevel95's own 4x masters (`xp_drawn = upscaled`; brief 121):
    /// the General page's Drawn as list's last choice under the XP style.
    pub xp_upscaled: bool,
    /// This copy is a portable one (its settings beside its program): the General page then shows
    /// its Desktop shortcuts group (brief 128). Not a setting: what the copy is.
    pub portable: bool,
    /// A portable copy's own desktop shortcuts are there (brief 128): made or taken away on OK or
    /// Apply, never a line in settings.txt (the copy's record of what it made says it).
    pub desktop_shortcuts: bool,
    /// The look's mouse pointers (General page; `pointers` in settings.txt): the setting, and what
    /// Windows' own pointer settings are (not a setting: what the box shows and whether it can be
    /// used follow from it, `system_pointers::decide`).
    pub pointers: PointerChoice,
}

/// The look's mouse pointers as the General page shows them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PointerChoice {
    /// settings.txt's `pointers`: none (the default), yes, no.
    pub setting: Option<bool>,
    /// Windows' pointer settings as read when the window opened.
    pub facts: crate::system_pointers::Facts,
    /// The bar stepped aside as the window opened (`pointer_rule::Aside`): the box stays as the
    /// person set it, the line under it says why Windows' own show.
    pub aside: Option<crate::pointer_rule::Aside>,
    /// The person clicked the box and left it ticked: at OK or Apply the bar tries afresh (the
    /// "put them back" route: untick and tick).
    pub retry: bool,
}

impl PointerChoice {
    pub fn new(setting: Option<bool>, facts: crate::system_pointers::Facts) -> PointerChoice {
        PointerChoice { setting, facts, aside: None, retry: false }
    }

    /// Whether the look's pointers show with this choice (the box's tick).
    pub fn on(self) -> bool {
        crate::system_pointers::decide(self.setting, self.facts).is_on()
    }

    /// A click on the box: its tick flips. When the new tick is what the default gives anyway on
    /// this PC (with its facts), the setting is absent again rather than an explicit yes or no (the
    /// review of 2026-12-08, 6: off and on again must not turn "on unless the person has a scheme of
    /// their own" into "always on"). Left ticked, the bar tries afresh at OK or Apply.
    pub fn flip(&mut self) {
        let want = !self.on();
        let default = crate::system_pointers::decide(None, self.facts).is_on();
        self.setting = if want == default { None } else { Some(want) };
        self.retry = want;
    }

    /// The plain lines under the box (ours, PROVISIONAL): why it is as it is.
    pub fn notes(self) -> &'static [&'static str] {
        use crate::pointer_rule::Aside;
        use crate::system_pointers::Decision;
        match crate::system_pointers::decide(self.setting, self.facts) {
            Decision::Accessibility => &["Windows' larger or colored pointers are kept."],
            Decision::OwnScheme => &["Your own pointer scheme is kept unless ticked."],
            Decision::On if !self.retry && self.aside == Some(Aside::OtherProgram) => {
                &["Another program changed the mouse pointers,", "so Bevel95 left them alone."]
            }
            Decision::On if !self.retry && self.aside == Some(Aside::Unbuildable) => {
                &["This look's pointers could not be loaded;", "Windows' own are shown."]
            }
            _ => &["Windows' own pointers return when Bevel95 ends."],
        }
    }
}

/// The check boxes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Check {
    AlwaysOnTop,
    AutoHide,
    SmallIcons,
    ShowClock,
    /// Windows 2000: menus that hide what you rarely use. Not done in Bevel95: grayed out.
    PersonalizedMenus,
    /// Bevel95 Settings: start the bar when you sign in.
    StartWithWindows,
    /// Bevel95 Settings, Desktop page: show Bevel95's own desktop.
    Desktop,
    /// Bevel95 Settings, Taskbar page: a program's windows share one button.
    Group,
    /// Bevel95 Settings, Taskbar page, in the Windows key group: Win+E opens Bevel95's own Windows
    /// Explorer (2026-12-09).
    WinE,
    /// Bevel95 Settings, Taskbar page: Quick Search lists documents and web pages too.
    QuickSearchAll,
    /// Bevel95 Settings, Taskbar page: the battery's percentage beside its icon.
    BatteryPercent,
    /// Bevel95 Settings, General page: the check for a new version (brief 125).
    UpdateCheck,
    /// Bevel95 Settings, Taskbar page: the Quick Launch band.
    QuickLaunch,
    /// Bevel95 Settings, General page: the Size list offers the sizes between whole numbers too.
    /// The page's own state (`Properties::quarters`), not a setting.
    QuarterSizes,
    /// Bevel95 Settings, Desktop page: the desktop's Properties opens Windows' own display settings.
    WindowsDisplay,
    /// Bevel95 Settings, General page, under the 7 style only: thicker lines from size 1.5.
    ThickLines,
    /// Bevel95 Settings, Theme page, under the 7 style's Aero look: Windows 7's Enable
    /// transparency.
    Transparency,
    /// Bevel95 Settings, Theme page, under the 7 style: Aero (ticked) or Basic (2026-12-12: until
    /// then the colour list's first entry, "Off (Basic)"). Unticked, the glass's colour list and
    /// Transparency are grey and keep what they hold.
    Aero,
    /// Bevel95 Settings, General page, in a portable copy only: the copy's two desktop shortcuts
    /// (brief 128).
    DesktopShortcuts,
    /// Taskbar Properties under the XP style: Windows XP's "Hide inactive icons" (GitHub issue 13),
    /// in the place of 2000's grayed Personalized Menus.
    HideInactive,
    /// Bevel95 Settings, General page: the look's mouse pointers over the whole screen
    /// (`Values::pointers`: three states, not a plain flag).
    Pointers,
    /// Bevel95 Settings, Theme page: the era's sounds replace the host's
    /// (Athrio, 2026-12-22), reversible with an exact backup.
    HostSounds,
}

/// The entries of Windows 2000's Start Menu Settings list (Advanced page).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Setting {
    AdminTools,
    Favorites,
    LogOff,
    ExpandControlPanel,
    ExpandDocuments,
    ExpandNetwork,
    ExpandPrinters,
    ScrollPrograms,
}

pub const SETTINGS: [Setting; 8] = [
    Setting::AdminTools,
    Setting::Favorites,
    Setting::LogOff,
    Setting::ExpandControlPanel,
    Setting::ExpandDocuments,
    Setting::ExpandNetwork,
    Setting::ExpandPrinters,
    Setting::ScrollPrograms,
];

impl Setting {
    pub fn label(self) -> &'static str {
        match self {
            Setting::AdminTools => "Display Administrative Tools",
            Setting::Favorites => "Display Favorites",
            Setting::LogOff => "Display Logoff",
            Setting::ExpandControlPanel => "Expand Control Panel",
            Setting::ExpandDocuments => "Expand My Documents",
            Setting::ExpandNetwork => "Expand Network and Dial-up Connections",
            Setting::ExpandPrinters => "Expand Printers",
            Setting::ScrollPrograms => "Scroll the Programs menu",
        }
    }

    /// Whether Bevel95 carries it out; the others are shown grayed out.
    pub fn supported(self) -> bool {
        matches!(self, Setting::Favorites | Setting::LogOff | Setting::ScrollPrograms)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    /// "General" in Windows 2000.
    TaskbarOptions,
    /// "Advanced" in Windows 2000.
    StartMenuPrograms,
    /// Bevel95 Settings' first page, "General": starting with Windows, the clock.
    Bevel95,
    /// Bevel95 Settings' second page, "Theme" (brief 123): the look, the colors, the size and how
    /// it is drawn, the XP and 7 styles' own options.
    Theme,
    /// Bevel95 Settings' second page, "Taskbar": what the Windows key opens, whether a
    /// program's windows share a button.
    OwnTaskbar,
    /// Bevel95 Settings' third page: Bevel95's own desktop.
    Desktop,
    /// Bevel95 Settings' fourth page: what the Programs menu shows.
    Programs,
    /// Bevel95 Settings' fifth page: the folder windows' own options (tabs, brief 110).
    Folders,
    /// Bevel95 Settings' ISOs page (Athrio, 2026-12-21): each era's pack state and the
    /// button that brings (or replaces) its ISO at any time.
    Isos,
}

/// Which of the two windows: Windows' own Taskbar Properties, or Bevel95 Settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sheet {
    Taskbar,
    Bevel95,
}

impl Sheet {
    /// The window's pages, in tab order.
    pub fn pages(self) -> &'static [Page] {
        match self {
            Sheet::Taskbar => &[Page::TaskbarOptions, Page::StartMenuPrograms],
            Sheet::Bevel95 => &[Page::Bevel95, Page::Theme, Page::OwnTaskbar, Page::Desktop, Page::Programs, Page::Folders, Page::Isos],
        }
    }

    /// What this window's OK and Apply put into effect: its own settings as it shows them
    /// (`shown`), and the other window's as they are in effect now (`in_effect`). Both windows
    /// can be open at once, so neither may put back what the other one changed meanwhile.
    pub fn merge(self, shown: Values, in_effect: Values) -> Values {
        match self {
            Sheet::Taskbar => Values { options: shown.options, start: shown.start, ..in_effect },
            // The colours are Display Properties' since 2026-12-12 (its Settings tab, as on the old
            // Windows): Bevel95 Settings never puts back the colours it opened with.
            Sheet::Bevel95 => Values { options: in_effect.options, start: in_effect.start, colors: in_effect.colors, ..shown },
        }
    }

    /// `merge`, knowing what the window showed when it opened or last applied (`opened`): a setting
    /// it offers that the person did not change goes in as it is in effect now, never as the window
    /// remembered it (an outside review of 2026-12-12): the look and the bar's style, which a 3.1
    /// fallback changes for one run only (finding 22: an unrelated Apply made the fallback's classic
    /// look the saved one), and starting with Windows, which Task Manager can switch off meanwhile
    /// (finding 23: an unrelated Apply switched it on again).
    pub fn merge_changed(self, shown: Values, opened: Values, in_effect: Values) -> Values {
        let mut v = self.merge(shown, in_effect);
        if shown.start_with_windows == opened.start_with_windows {
            v.start_with_windows = in_effect.start_with_windows;
        }
        if !self.style_chosen(shown, opened) {
            v.era = in_effect.era;
            v.bar_style = in_effect.bar_style;
        }
        v
    }

    /// Whether the look or the bar's style was chosen in this window: only Bevel95 Settings offers
    /// them, and only a change from what it showed counts.
    pub fn style_chosen(self, shown: Values, opened: Values) -> bool {
        self == Sheet::Bevel95 && (shown.era, shown.bar_style) != (opened.era, opened.bar_style)
    }
}

/// The parts of the window that the mouse and the keyboard act on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    TitleHelp,
    TitleClose,
    /// The tab of page `i`. The tabs are one stop for the keyboard (the tab control).
    Tab(usize),
    Check(Check),
    /// Bevel95 Settings, Theme page: the drop-down list of the looks (2026-12-12, the person: "put
    /// the look in a list box so it takes up little settings room"; until then a group of option
    /// buttons). One stop for the keyboard; its entries are the looks below, in `look_parts`' order.
    LookList,
    /// The looks the Look list offers (no longer controls of their own: the list's entries, and
    /// what `choose` takes to set a look): the three classic looks, then Windows XP (`LookXp`: the
    /// 2000 look with XP's taskbar and Start menu, brief 112).
    Look(Era),
    LookXp,
    /// Windows 7: the 2000 look with Windows 7's taskbar and Start menu (brief 114).
    LookSeven,
    /// Windows Vista: the 2000 look with Vista Basic's taskbar and Start menu (2026-12-09).
    LookVista,
    /// Windows 3.1: no taskbar, Program Manager and the 3.1 desktop (offered since 2026-12-10).
    LookWin31,
    /// Bevel95 Settings, General page: the drop-down list of the sizes (every size the menus
    /// offer, `MENU_SCALES`) and the one of how a size between whole numbers is drawn
    /// (`Way::ALL`; usable only at such a size); one stop each for the keyboard.
    SizeList,
    WayList,
    /// Bevel95 Settings, Theme page, under the XP style: XP above size 1 drawn exactly as it was
    /// (`false`) or upscaled from the masters (`true`; brief 123).
    XpDrawn(bool),
    /// Bevel95 Settings, Folders page: where the folder windows' tabs go, and where their X
    /// goes (brief 110).
    TabsList,
    TabsCloseList,
    /// Bevel95 Settings, Theme page, under the 7 style: the colour of Aero's glass, one of Windows
    /// 7's sixteen (2026-12-08; since 2026-12-12 Aero itself is its own box, `Check::Aero`, and this
    /// list is grey while that box is unticked, the colour kept).
    AeroList,
    /// An entry of the open drop-down list (its index in the list's choices).
    DropRow(usize),
    /// Bevel95 Settings: the option buttons of what the Windows key opens.
    WinKey(WindowsKey),
    /// Bevel95 Settings, Desktop page: the option buttons of Monitor Lines (brief 102).
    Lines(Strength),
    /// Start Menu Programs page (Advanced in Windows 2000).
    Add,
    Remove,
    Advanced,
    /// Windows 2000 only.
    ReSort,
    Clear,
    /// Windows 2000's Start Menu Settings list (one stop for the keyboard), a row of it (index
    /// into `SETTINGS`), and its scroll bar's parts.
    List,
    ListRow(usize),
    ScrollUp,
    ScrollDown,
    ScrollPageUp,
    ScrollPageDown,
    ScrollThumb,
    /// Bevel95 Settings, Programs page: the option buttons of what the menu shows, the list of
    /// programs (one stop for the keyboard) and a row of it (index into `ProgramList::rows`).
    /// The list scrolls with the scroll bar parts above: a page has one list at most.
    Shown(Shown),
    Programs,
    ProgramRow(usize),
    /// Bevel95 Settings: puts Bevel95's clock back to the PC's time.
    UsePcTime,
    /// Bevel95 Settings, Desktop page: opens the Desktop Icons window (`core::own_icons`: which of
    /// Bevel95's own desktop icons show; GitHub issue 18).
    DesktopIcons,
    /// Bevel95 Settings, Taskbar page, the Notification area group: opens the Notification Icons
    /// window (`core::notify_icons`; under the XP style XP's Customize Notifications; GitHub issue 13).
    NotifyIcons,
    /// Taskbar Properties under the XP style: XP's Customize... beside Hide inactive icons, opening
    /// XP's Customize Notifications (`core::xp_notify`).
    Customize,
    /// Bevel95 Settings, ISOs page: add or replace the ISO of era `i`
    /// (`iso_request::ERAS[i]`), opening the ISO request on that era.
    AddIso(usize),
    Ok,
    Cancel,
    Apply,
}

impl Part {
    pub fn is_push_button(self) -> bool {
        matches!(
            self,
            Part::Add
                | Part::Remove
                | Part::Advanced
                | Part::ReSort
                | Part::Clear
                | Part::UsePcTime
                | Part::DesktopIcons
                | Part::NotifyIcons
                | Part::Customize
                | Part::AddIso(_)
                | Part::Ok
                | Part::Cancel
                | Part::Apply
        )
    }

    /// An option button. One list for the click's release, Space, the access key and the arrows:
    /// the XP drawing choice, missing from three of four such lists, could be chosen only with
    /// the arrows (the person's report of 2026-12-08).
    pub fn is_option(self) -> bool {
        matches!(self, Part::XpDrawn(_) | Part::WinKey(_) | Part::Lines(_) | Part::Shown(_))
    }

    /// A check box or an option button: what a click, Space or its access key flips or chooses.
    pub fn is_choice(self) -> bool {
        matches!(self, Part::Check(_)) || self.is_option()
    }
}

/// The two designs: Internet Explorer 4's (Windows 95 with it, and 98) and Windows 2000's.
fn is_2000(era: Era) -> bool {
    era == Era::Win2000
}

/// A window's title.
pub fn title(sheet: Sheet, era: Era) -> &'static str {
    match (sheet, is_2000(era)) {
        (Sheet::Taskbar, false) => "Taskbar Properties",
        (Sheet::Taskbar, true) => "Taskbar and Start Menu Properties",
        (Sheet::Bevel95, _) => "Bevel95 Settings",
    }
}

/// A page's tab label.
pub fn page_title(era: Era, page: Page) -> &'static str {
    match (page, is_2000(era)) {
        (Page::TaskbarOptions, false) => "Taskbar Options",
        (Page::TaskbarOptions, true) => "General",
        (Page::StartMenuPrograms, false) => "Start Menu Programs",
        (Page::StartMenuPrograms, true) => "Advanced",
        (Page::Bevel95, _) => "General",
        (Page::Theme, _) => "Theme",
        (Page::OwnTaskbar, _) => "Taskbar",
        (Page::Desktop, _) => "Desktop",
        (Page::Programs, _) => "Programs",
        (Page::Folders, _) => "Folders",
        (Page::Isos, _) => "ISOs",
    }
}

fn check_label(check: Check) -> &'static str {
    match check {
        Check::AlwaysOnTop => "Always on &top",
        Check::AutoHide => "A&uto hide",
        Check::SmallIcons => "Show &small icons in Start menu",
        Check::ShowClock => "Show &clock",
        Check::PersonalizedMenus => "Use &Personalized Menus",
        Check::StartWithWindows => "&Start Bevel95 when Windows starts",
        Check::Desktop => "&Show the classic desktop",
        // Windows XP's own wording.
        Check::Group => "&Group similar taskbar buttons",
        // Ours (PROVISIONAL, 2026-12-09), beside the Windows key's two choices.
        Check::WinE => "Win+&E opens Explorer",
        // Ours (PROVISIONAL), under the group's title "Quick Search".
        Check::QuickSearchAll => "Also list &documents, web pages and uninstallers",
        // Ours (PROVISIONAL), under the group's title "Notification area" (until GitHub issue 13
        // "Battery", and the words "... beside its icon": shortened for the Customize... button).
        Check::BatteryPercent => "Show the &battery's percentage",
        // Windows XP's own words (its Taskbar Properties, Notification area).
        Check::HideInactive => "&Hide inactive icons",
        // Ours (brief 125), under the group's title "New versions".
        Check::UpdateCheck => "Check for a &new version",
        // Ours (PROVISIONAL), in the Buttons group.
        Check::QuickLaunch => "Show Quick &Launch",
        // Ours (PROVISIONAL), in the Size group: its own words are the warning.
        Check::QuarterSizes => "Allow &quarter sizes (not as sharp)",
        // Ours (PROVISIONAL), under the group's title "Properties".
        Check::WindowsDisplay => "&Open Windows' own display settings",
        // Ours (brief 120, step 4), in the quarter sizes' place under 7: its words say it is Bevel95's
        // own (2026-12-12: "(not in Windows 7)" read as if it were unavailable in the 7 look).
        Check::ThickLines => "T&hicker lines at larger sizes (Bevel95's own)",
        // Windows 7's Enable transparency (Window Color and Appearance), shortened to fit beside
        // the Aero list.
        Check::Transparency => "&Transparency",
        // Ours (2026-12-12), over the glass's colour list: Windows 7 turned Aero on and off by its
        // theme (Personalization), a window Bevel95 does not have yet.
        Check::Aero => "A&ero",
        // Ours (brief 128), under the group's title "Desktop shortcuts", in a portable copy only.
        Check::DesktopShortcuts => "Put shortcuts on the &desktop",
        // Ours (PROVISIONAL), under the group's title "Mouse pointers".
        Check::Pointers => "Classic mouse &pointers",
        Check::HostSounds => "Era sounds replace &Windows sounds",
    }
}

fn look_label(era: Era) -> &'static str {
    match era {
        Era::Win95 => "Windows &95",
        Era::Win98 => "Windows 9&8",
        Era::Win2000 => "Windows 2&000",
    }
}

/// The Windows key group's two choices (ours): Quick Search, Bevel95's own tool, has the same
/// name in every look (until 2026-11-16 "Find", "Search" in the 2000 look).
fn windows_key_label(key: WindowsKey) -> &'static str {
    match key {
        WindowsKey::Find => "Opens &Quick Search",
        WindowsKey::Start => "Opens the Start &menu",
    }
}

/// A size as its drop-down list writes it: "2×", "1.75×".
fn size_text(scale: Scale) -> String {
    format!("{scale}\u{d7}")
}

/// The labels before the two drop-down lists (ours, PROVISIONAL).
const SIZE_LIST_LABEL: &str = "Si&ze:";
const WAY_LIST_LABEL: &str = "&Drawn as:";
/// The Folders page's two lists (brief 110).
const TABS_LIST_LABEL: &str = "&Tabs:";
const TABS_CLOSE_LABEL: &str = "Close &button:";
/// The glass's colour list's label (ours; Windows 7's Window Color and Appearance had the colours
/// as a row of squares).
const AERO_LIST_LABEL: &str = "C&olor:";
/// The Look list's label (ours).
const LOOK_LIST_LABEL: &str = "&Look:";

/// Whether `part` is one of the window's drop-down lists.
pub fn is_list(part: Part) -> bool {
    matches!(part, Part::LookList | Part::SizeList | Part::WayList | Part::TabsList | Part::TabsCloseList | Part::AeroList)
}

/// What the Look list writes for look `part` (its option button's words before 2026-12-12,
/// without the access key).
fn look_text(part: Part) -> String {
    let label = label_of(Era::Win95, part).unwrap_or_default();
    split_access_key(&label).0
}

/// The sizes the Size list offers: every size the menus offer with "Allow quarter sizes" ticked
/// (`quarters`), without it only the faithful ones of the bar style `style`
/// (`bar_menu::faithful`: the whole sizes; under 7 every size, all drawn by Windows 7's rule).
fn size_choices(quarters: bool, style: BarStyle) -> Vec<Scale> {
    MENU_SCALES.into_iter().filter(|&s| quarters || crate::bar_menu::faithful(style, s)).collect()
}

/// The choices of drop-down list `list` (`Part::SizeList` or `Part::WayList`); `quarters` and
/// `style` as for `size_choices`.
fn list_choices(list: Part, quarters: bool, style: BarStyle) -> Vec<String> {
    match list {
        Part::SizeList => size_choices(quarters, style).into_iter().map(size_text).collect(),
        Part::WayList => Way::ALL.iter().map(|w| w.title().to_string()).collect(),
        Part::TabsList => crate::folder::tabs::Place::ALL.iter().map(|p| p.label().to_string()).collect(),
        Part::TabsCloseList => crate::folder::tabs::CloseAt::ALL.iter().map(|c| c.label().to_string()).collect(),
        Part::AeroList => crate::seven::glass::PRESETS.iter().map(|(n, _)| n.to_string()).collect(),
        Part::LookList => look_parts().into_iter().map(look_text).collect(),
        _ => Vec::new(),
    }
}

/// The Monitor Lines group's four choices (ours, PROVISIONAL; the menus' words). Their access keys
/// keep clear of the page's S and O.
fn lines_label(strength: Strength) -> &'static str {
    match strength {
        Strength::Off => "O&ff",
        Strength::Light => "&Light",
        Strength::Medium => "&Medium",
        Strength::Strong => "St&rong",
    }
}

/// The Programs page's three choices (ours; the last one's colon leads on to the list).
fn shown_label(shown: Shown) -> &'static str {
    match shown {
        Shown::Everything => "&Everything on this PC",
        Shown::Classic => "Only Bevel95's own &classic programs",
        Shown::Ticked => "Only the programs &ticked here:",
    }
}

fn button_label(era: Era, part: Part) -> &'static str {
    match (part, is_2000(era)) {
        (Part::Add, false) => "&Add...",
        (Part::Add, true) => "A&dd...",
        (Part::Remove, _) => "&Remove...",
        (Part::Advanced, false) => "A&dvanced...",
        (Part::Advanced, true) => "Ad&vanced...",
        (Part::ReSort, _) => "Re-&sort",
        (Part::Clear, _) => "&Clear",
        (Part::UsePcTime, _) => "&Use the PC's Time",
        (Part::DesktopIcons, _) => "Desktop &Icons...",
        (Part::NotifyIcons, _) => "&Customize...",
        // XP's "Customize..." (its C is Show clock's here, on 2000's page under XP).
        (Part::Customize, _) => "Customi&ze...",
        (Part::AddIso(_), _) => "&Add ISO...",
        (Part::Ok, _) => "OK",
        (Part::Cancel, _) => "Cancel",
        (Part::Apply, _) => "&Apply",
        _ => "",
    }
}

/// The label of `part` (with its access key marked by "&"), if it has one.
fn label_of(era: Era, part: Part) -> Option<String> {
    match part {
        Part::Check(c) => Some(check_label(c).to_string()),
        Part::Look(e) => Some(look_label(e).to_string()),
        Part::LookXp => Some("Windows &XP".to_string()),
        Part::LookSeven => Some("Windows &7".to_string()),
        Part::LookVista => Some("Windows &Vista".to_string()),
        Part::LookWin31 => Some("Windows &3.1".to_string()),
        Part::LookList => Some(LOOK_LIST_LABEL.to_string()),
        Part::WinKey(k) => Some(windows_key_label(k).to_string()),
        Part::Lines(s) => Some(lines_label(s).to_string()),
        Part::SizeList => Some(SIZE_LIST_LABEL.to_string()),
        Part::WayList => Some(WAY_LIST_LABEL.to_string()),
        Part::XpDrawn(false) => Some("&Exactly as it was, enlarged".to_string()),
        Part::XpDrawn(true) => Some("&Upscaled, smooth".to_string()),
        Part::TabsList => Some(TABS_LIST_LABEL.to_string()),
        Part::TabsCloseList => Some(TABS_CLOSE_LABEL.to_string()),
        Part::AeroList => Some(AERO_LIST_LABEL.to_string()),
        Part::Shown(s) => Some(shown_label(s).to_string()),
        Part::List => Some(LIST_LABEL.to_string()),
        p if p.is_push_button() => Some(button_label(era, p).to_string()),
        _ => None,
    }
}

const LIST_LABEL: &str = "Start Menu Se&ttings";

/// Bevel95 Settings' list of programs (Programs page): every program found on this PC as a
/// tree, the folders opening and closing as in Windows' own trees (`tree`), each row with a
/// box. What the boxes show follows the choice above the list (`programs::tick`). A box
/// flipped while another choice is made starts from what that choice shows and makes the
/// choice "Only the programs ticked here".
#[derive(Clone, Debug, Default)]
pub struct ProgramList {
    /// The rows (`programs::rows`), those in closed folders included. The window's host reads
    /// them when the page is first shown (finding every program and its picture can take a
    /// moment), not when the window opens.
    pub rows: Vec<Row>,
    pub loaded: bool,
    /// The selected row (its number in `rows`; always one that shows).
    pub sel: usize,
    /// How many of the rows that show are scrolled out above the list.
    pub top: usize,
    /// A box was flipped since the rows were read or last put into effect.
    pub edited: bool,
}

/// What one of the two windows shows right now.
#[derive(Clone, Debug)]
pub struct Properties {
    /// Which window it is.
    pub sheet: Sheet,
    /// The look the window is drawn in (the one in use, not the one chosen in Bevel95 Settings).
    pub era: Era,
    /// The page shown (index into the window's pages, `Sheet::pages`).
    pub page: usize,
    /// What the controls show (not in effect until OK or Apply).
    pub values: Values,
    /// Something was changed since the window opened or Apply was used: Apply is enabled.
    pub changed: bool,
    /// The part with the keyboard focus.
    pub focus: Part,
    /// The control held down with the mouse, drawn pushed in while the pointer is on it.
    pub pressed: Option<Part>,
    /// Underline access keys and draw focus rectangles: Windows 95 and 98 always do; Windows
    /// 2000 once the keyboard has been used.
    pub show_keys: bool,
    /// The Documents menu is empty, so Clear has nothing to do (grayed out).
    pub documents_empty: bool,
    /// Bevel95 Settings' ISOs page: which eras already have their pack built
    /// (`iso_request::ERAS` order), as the host read it when the window opened.
    pub iso_ready: [bool; 7],
    /// Windows 2000's Start Menu Settings list: the selected row and the first row shown.
    pub list_sel: usize,
    pub list_top: usize,
    /// Bevel95 Settings' list of programs.
    pub programs: ProgramList,
    /// Where the window's top-left corner is on the screen, in 1× pixels (Windows lines the
    /// dots of its focus rectangles up with the screen).
    pub screen: (i32, i32),
    /// The open drop-down list (`Part::SizeList` or `Part::WayList`) and its highlighted entry.
    pub drop: Option<(Part, usize)>,
    /// Bevel95 Settings' "Allow quarter sizes" box: the page's own state, not a setting
    /// (`follow_size` ticks it at a size between whole numbers).
    pub quarters: bool,
    /// The box is ticked because the size shown is between whole numbers (opened so, or such a
    /// size came from outside), not because the person ticked it: a whole size from outside (the
    /// keep-this-size question's No) unticks it again.
    quarters_followed: bool,
    /// Unticking the box moved the list from a size between whole numbers to a whole one: the
    /// values just after, and the size and `changed` just before (ticking the box again with
    /// nothing else changed puts them back, so that OK then saves nothing).
    quarter_before: Option<(Values, Scale, bool)>,
    /// What the window showed when it opened or last applied (or what came from outside since):
    /// a setting the person did not change from this goes in as it is in effect at OK or Apply
    /// (`Sheet::merge_changed`; an outside review of 2026-12-12, findings 22 and 23).
    pub opened: Values,
}

impl Properties {
    pub fn new(sheet: Sheet, era: Era, values: Values) -> Properties {
        Properties {
            sheet,
            era,
            page: 0,
            values,
            opened: values,
            changed: false,
            focus: first_control(era, sheet.pages()[0], &values),
            pressed: None,
            show_keys: era.always_shows_keys(),
            documents_empty: false,
            iso_ready: [false; 7],
            list_sel: 0,
            list_top: 0,
            programs: ProgramList::default(),
            screen: (0, 0),
            drop: None,
            quarters: !crate::bar_menu::faithful(values.bar_style, values.scale),
            quarters_followed: !crate::bar_menu::faithful(values.bar_style, values.scale),
            quarter_before: None,
        }
    }

    /// The host's reading of which era packs stand (`iso_request::ERAS` order), for
    /// the ISOs page.
    pub fn set_iso_ready(&mut self, ready: &[crate::era_assets::PackEra]) {
        for (i, era) in crate::iso_request::ERAS.iter().enumerate() {
            self.iso_ready[i] = ready.contains(era);
        }
    }

    /// The size shown was set from outside (opened, Apply, a size chosen on the bar, the
    /// keep-this-size question's No): "Allow quarter sizes" is ticked by itself when it is a size
    /// between whole numbers, and unticked again at a whole size if it was ticked only so (a box
    /// the person ticked stays ticked).
    pub fn follow_size(&mut self) {
        self.quarter_before = None;
        if !self.faithful(self.values.scale) {
            if !self.quarters {
                self.quarters = true;
                self.quarters_followed = true;
            }
        } else if self.quarters_followed {
            self.quarters = false;
            self.quarters_followed = false;
        }
    }

    /// Whether `scale` is faithful under the bar style shown (`bar_menu::faithful`).
    fn faithful(&self, scale: Scale) -> bool {
        crate::bar_menu::faithful(self.values.bar_style, scale)
    }

    /// Whether the 7 style is shown: every size is Windows 7's own rule there (brief 118), so the
    /// box and "Drawn as" act on nothing and are grey.
    fn xp(&self) -> bool {
        self.values.bar_style == BarStyle::Xp
    }

    fn seven(&self) -> bool {
        self.values.bar_style == BarStyle::Seven
    }

    /// Vista or 7: both had Aero, so both show its option (Athrio,
    /// 2026-12-22: "Ainda não está tendo a opção de Aero ... no
    /// Vista" -- the Aero box, colour list and Transparency stood
    /// only under the 7 style).
    fn seven_like(&self) -> bool {
        self.values.bar_style.is_seven_like()
    }

    /// The Desktop page has its "Desktop Icons..." button (GitHub issue 18) in the 95 look (which
    /// had no Effects page); in the 98 and 2000 looks the icons are taken off and put back in Display
    /// Properties > Effects, their Windows' own place (the owner, 2026-12-02), and under the XP style
    /// in XP's own Display Properties > Desktop > Customize Desktop... (Desktop Items): there the
    /// page is as it was before the button.
    pub fn has_desktop_icons_button(&self) -> bool {
        self.era == Era::Win95 && !self.xp()
    }

    /// The choices of drop-down list `list` as it offers them now.
    pub fn choices(&self, list: Part) -> Vec<String> {
        list_choices(list, self.quarters, self.values.bar_style)
    }

    /// The entry of drop-down list `list` that is chosen now, if the list has it (a size set in
    /// settings.txt that the list does not offer has none).
    pub fn list_chosen(&self, list: Part) -> Option<usize> {
        match list {
            Part::SizeList => size_choices(self.quarters, self.values.bar_style).iter().position(|s| s.quarters() == self.values.scale.quarters()),
            Part::WayList => Way::ALL.iter().position(|&w| w == self.values.scale.way),
            Part::TabsList => crate::folder::tabs::Place::ALL.iter().position(|&p| p == self.values.folder_tabs),
            Part::TabsCloseList => crate::folder::tabs::CloseAt::ALL.iter().position(|&c| c == self.values.folder_tabs_close),
            Part::AeroList => crate::seven::glass::PRESETS.iter().position(|(_, c)| *c == self.values.seven_color),
            Part::LookList => look_parts().iter().position(|&l| l == look_part(&self.values)),
            _ => None,
        }
    }

    /// The entry of drop-down list `list` nearest to what is chosen now: the chosen one, or for
    /// a size the list does not offer (4.25 to 8 in settings.txt) the nearest size it offers.
    fn list_near(&self, list: Part) -> usize {
        self.list_chosen(list).unwrap_or_else(|| match list {
            Part::SizeList => {
                let (q, sizes) = (self.values.scale.quarters(), size_choices(self.quarters, self.values.bar_style));
                (0..sizes.len()).min_by_key(|&i| (sizes[i].quarters() - q).abs()).unwrap_or(0)
            }
            _ => 0,
        })
    }

    /// What drop-down list `list` shows in its field.
    pub fn list_text(&self, list: Part) -> String {
        match list {
            Part::SizeList => size_text(self.values.scale),
            Part::WayList => self.values.scale.way.title().to_string(),
            Part::TabsList => self.values.folder_tabs.label().to_string(),
            Part::TabsCloseList => self.values.folder_tabs_close.label().to_string(),
            Part::AeroList | Part::LookList => self.list_chosen(list).and_then(|i| self.choices(list).get(i).cloned()).unwrap_or_default(),
            _ => String::new(),
        }
    }

    /// Entry `i` of drop-down list `list` is chosen. False if it does not have one.
    pub fn choose_entry(&mut self, list: Part, i: usize) -> bool {
        let sizes = size_choices(self.quarters, self.values.bar_style);
        let v = &mut self.values;
        match list {
            Part::SizeList => match sizes.get(i) {
                Some(s) => v.scale = s.with_way(v.scale.way),
                None => return false,
            },
            Part::WayList => match Way::ALL.get(i) {
                Some(&way) => v.scale = v.scale.with_way(way),
                None => return false,
            },
            Part::TabsList => match crate::folder::tabs::Place::ALL.get(i) {
                Some(&place) => v.folder_tabs = place,
                None => return false,
            },
            Part::TabsCloseList => match crate::folder::tabs::CloseAt::ALL.get(i) {
                Some(&at) => v.folder_tabs_close = at,
                None => return false,
            },
            Part::AeroList => match crate::seven::glass::PRESETS.get(i) {
                Some(&(_, color)) => v.seven_color = color,
                None => return false,
            },
            Part::LookList => match look_parts().get(i) {
                Some(&look) => set_look(v, look),
                None => return false,
            },
            _ => return false,
        }
        self.changed = true;
        true
    }

    /// Opens drop-down list `list` on its chosen entry, or closes the open one.
    pub fn toggle_list(&mut self, list: Part) {
        self.drop = match self.drop {
            Some(_) => None,
            None if self.enabled(list) => Some((list, self.list_near(list))),
            None => None,
        };
    }

    /// The Up and Down keys (Left and Right too while it is closed) in drop-down list `list`:
    /// the open list's highlight moves; a closed list's choice moves at once, as Windows' did.
    /// A size the list does not offer goes to the nearest one it offers.
    pub fn step_list(&mut self, list: Part, forward: bool) {
        let n = self.choices(list).len();
        if n == 0 {
            return;
        }
        let step = |at: usize| if forward { (at + 1).min(n - 1) } else { at.saturating_sub(1) };
        match self.drop {
            Some((open, hover)) if open == list => self.drop = Some((open, step(hover))),
            _ => {
                let next = self.list_chosen(list).map_or_else(|| self.list_near(list), step);
                self.choose_entry(list, next);
            }
        }
    }

    /// The host has read the programs: the list shows them from its first row, the folders
    /// closed but for those that show what the choice made is about (`programs::reveal`).
    pub fn set_programs(&mut self, mut rows: Vec<Row>) {
        programs::reveal(&mut rows, self.values.programs);
        self.programs = ProgramList { rows, loaded: true, ..ProgramList::default() };
    }

    /// The host has read the programs again (another look has other pictures for Bevel95's
    /// own): the programs that are still there keep the ticks they have in the window, the
    /// folders stay open or closed, and the list stays where it was.
    pub fn refresh_programs(&mut self, mut rows: Vec<Row>) {
        let list = &mut self.programs;
        let selected = list.rows.get(list.sel).map(|row| (row.kind, row.place.clone()));
        for row in rows.iter_mut().filter(|row| row.kind != RowKind::Root) {
            let same = |old: &&Row| old.kind == row.kind && old.place.eq_ignore_ascii_case(&row.place);
            if let Some(old) = list.rows.iter().find(same) {
                (row.ticked, row.open) = (old.ticked, old.open);
            }
        }
        if let Some(root) = list.rows.first() {
            rows[0].open = root.open;
        }
        // The selection stays on its row if that is still there and still shows.
        let now = selected.and_then(|(kind, place)| rows.iter().position(|row| row.kind == kind && row.place == place));
        list.rows = rows;
        list.loaded = true;
        let shows = programs::visible(&list.rows);
        list.sel = now.filter(|at| shows.contains(at)).unwrap_or(0);
        list.top = list.top.min(shows.len().saturating_sub(PROGRAM_PAGE));
    }

    /// "Remove Shortcuts/Folders" took the programs at `places` out of the menu, which shows
    /// only the ticked ones from now on: the window shows that choice, and its list, if it has
    /// been read, those programs without their ticks (so its OK or Apply does not put them back).
    pub fn programs_removed(&mut self, places: &[String]) {
        if self.programs.loaded {
            programs::hide(&mut self.programs.rows, self.values.programs, places);
        }
        self.values.programs = Shown::Ticked;
    }

    /// Add...'s Create Shortcut wizard made the programs at `places`, and the Programs menu,
    /// which shows `menu_shows` now, shows them (`programs::unhide`; the platform layer has
    /// read the list again, so their rows are in it). If the menu shows only the ticked ones
    /// (as the classic choice becomes), the window shows that choice and the new programs
    /// ticked, so its OK or Apply does not take them out again. With everything, nothing was
    /// written and the window stays as it is.
    pub fn programs_added(&mut self, places: &[String], menu_shows: Shown) {
        if menu_shows != Shown::Ticked {
            return;
        }
        if self.programs.loaded {
            programs::unhide(&mut self.programs.rows, self.values.programs, places);
        }
        self.values.programs = Shown::Ticked;
    }

    /// What the box of row `i` of the list of programs shows now.
    pub fn row_tick(&self, i: usize) -> Tick {
        programs::tick(&self.programs.rows, i, self.values.programs)
    }

    /// The rows of the list of programs that show (their numbers in `ProgramList::rows`).
    pub fn program_rows(&self) -> Vec<usize> {
        programs::visible(&self.programs.rows)
    }

    /// The list of programs as a tree with a selection, for what keys and mouse do with it
    /// (`programs::Cursor`, shared with the Remove Shortcuts/Folders window).
    fn cursor(&mut self) -> programs::Cursor<'_> {
        let list = &mut self.programs;
        programs::Cursor { rows: &mut list.rows, sel: &mut list.sel, top: &mut list.top, page: PROGRAM_PAGE }
    }

    /// Opens or closes a folder of the list of programs. The selection, if it was inside a
    /// folder that closes, goes to that folder, as in Windows' trees.
    pub fn open_program(&mut self, i: usize, open: bool) {
        self.cursor().open(i, open);
    }

    /// Scrolls the list of programs so that row `i` shows (it must be in open folders).
    fn show_program(&mut self, i: usize) {
        self.cursor().show(i);
    }

    pub fn current_page(&self) -> Page {
        let pages = self.sheet.pages();
        pages[self.page.min(pages.len() - 1)]
    }

    /// Shows page `index`, the focus on its first control (as a click on a tab or Ctrl+Tab does).
    pub fn show_page(&mut self, index: usize) {
        self.page = index.min(self.sheet.pages().len() - 1);
        self.focus = first_control(self.era, self.current_page(), &self.values);
        self.drop = None;
    }

    /// Whether `part` can be used now: Apply only after a change, Clear only while the
    /// Documents menu lists something, Use the PC's Time only while Bevel95's clock differs;
    /// Personalized Menus never.
    pub fn enabled(&self, part: Part) -> bool {
        match part {
            Part::Apply => self.changed,
            Part::Clear => !self.documents_empty,
            Part::UsePcTime => self.values.clock_offset != 0,
            // Bevel95's desktop holds the icons: usable while it is chosen (and there only in 95's
            // look and under XP: `has_desktop_icons_button`).
            Part::DesktopIcons => self.values.desktop && self.has_desktop_icons_button(),
            Part::Check(Check::PersonalizedMenus) => false,
            // XP greyed its Customize... while Hide inactive icons was unticked (GitHub issue 13).
            Part::Customize => self.xp() && self.values.options.hide_inactive,
            // How a size is drawn matters only between whole numbers, and never under 7 (every
            // size drawn by Windows 7's own rule: brief 118), nor under XP drawn upscaled (its own
            // way at every size); nor does the box under 7.
            Part::WayList => !self.seven() && !(self.xp() && self.values.xp_upscaled) && self.quarters && !self.values.scale.is_whole(),
            // The XP style's own choice, shown only under it (brief 123).
            Part::XpDrawn(_) => self.xp(),
            Part::Check(Check::QuarterSizes) if self.seven() => false,
            Part::Check(Check::ThickLines) => self.seven(),
            Part::Check(Check::Aero) => self.seven_like(),
            // Only Aero has glass: its colour and transparency are grey under Basic (the person,
            // 2026-12-12: "Yes gray out"), and keep what they hold.
            Part::AeroList | Part::Check(Check::Transparency) => self.seven_like() && self.values.seven_aero,
            // Shown only in a portable copy (brief 128).
            Part::Check(Check::DesktopShortcuts) => self.values.portable,
            // Windows' accessibility pointers are never touched: the box is grey and says why.
            Part::Check(Check::Pointers) => !self.values.pointers.facts.accessibility,
            // Where the X goes matters only while there are tabs (brief 110).
            Part::TabsCloseList => self.values.folder_tabs != crate::folder::tabs::Place::Off,
            // What does nothing under the XP or 7 style is greyed there, as Colors is (the product
            // audit of 2026-12-02, finding 6): Quick Launch is hidden under both; under 7 every
            // program's windows are grouped, the battery's percentage is not drawn and there is no
            // desktop of Bevel95's; the classic programs only and small Start menu icons are the classic Start
            // menus' (XP's and 7's ignore them). (2000's Favorites and Log Off rows are a list's
            // rows, left as they are.) PROVISIONAL since XP's own Quick Launch (decisions.md, "Quick
            // Launch", XP): its box stays greyed under XP until the golden picture
            // winxp-controls-settings-2 may be redrawn with it live (Toolbars > Quick Launch switches
            // XP's band meanwhile).
            Part::Check(Check::QuickLaunch) => !self.xp() && !self.seven(),
            Part::Check(Check::Group | Check::BatteryPercent | Check::Desktop) => !self.seven(),
            // (Under XP the desktop's Properties opens XP's Display Properties since 2026-12-02, or
            // Windows' own settings with this box ticked: live there too.)
            Part::Check(Check::WindowsDisplay) => !self.seven(),
            Part::Check(Check::SmallIcons) => !self.xp() && !self.seven(),
            Part::Shown(Shown::Classic) => !self.xp() && !self.seven(),
            _ => true,
        }
    }

    /// "Use the PC's Time": Bevel95's clock goes back to the PC's time (on OK or Apply, like
    /// everything else here). Returns false if it already shows it.
    pub fn use_pc_time(&mut self) -> bool {
        if self.values.clock_offset == 0 {
            return false;
        }
        self.values.clock_offset = 0;
        self.changed = true;
        true
    }

    /// The push button Enter presses: the focused one, else OK.
    pub fn default_button(&self) -> Part {
        if self.focus.is_push_button() && self.enabled(self.focus) { self.focus } else { Part::Ok }
    }

    /// Flips a check box, picks an option button or flips a row of a list (Start Menu Settings,
    /// the programs); returns false for any other part (or one that cannot change).
    pub fn choose(&mut self, part: Part) -> bool {
        if !self.enabled(part) {
            return false;
        }
        if part == Part::Check(Check::QuarterSizes) {
            // Unticked while a size between whole numbers is chosen: the list moves to the
            // nearest whole size it offers (in effect at OK or Apply, as everything here).
            // Ticked again with nothing else changed meanwhile: the size between whole numbers
            // comes back, and with it whether anything was to apply (the review of 2026-11-21, C5).
            self.quarters = !self.quarters;
            self.quarters_followed = false;
            self.drop = None;
            let s = self.values.scale;
            if !self.quarters && !self.faithful(s) {
                // The nearest size the list offers without the box (halfway: the larger, as the
                // whole sizes always were).
                let near = size_choices(false, self.values.bar_style)
                    .into_iter()
                    .min_by_key(|f| ((f.quarters() - s.quarters()).abs(), -f.quarters()))
                    .unwrap_or(Scale::ONE);
                self.values.scale = near.with_way(s.way);
                self.quarter_before = Some((self.values, s, self.changed));
                self.changed = true;
            } else if self.quarters
                && let Some((after, scale, changed)) = self.quarter_before.take()
                && after == self.values
            {
                self.values.scale = scale;
                // The programs ticked by hand are not part of `Values` (they are the window's
                // list): a change there meanwhile still waits for OK or Apply (the review
                // before 0.1.3, B1).
                self.changed = changed || self.programs.edited;
            }
            return true;
        }
        let v = &mut self.values;
        match part {
            // Ticked or unticked by the person: their word (`Some`) where it differs from what the
            // default gives on this PC, absent where it is the same (`PointerChoice::flip`).
            Part::Check(Check::Pointers) => v.pointers.flip(),
            Part::Check(c) => {
                let b = check_value(v, c);
                *b = !*b;
            }
            // A look, as the Look list's entry for it.
            look @ (Part::Look(_) | Part::LookXp | Part::LookSeven | Part::LookVista | Part::LookWin31) => set_look(v, look),
            Part::XpDrawn(up) => v.xp_upscaled = up,
            Part::WinKey(key) => v.windows_key = key,
            Part::Lines(strength) => v.monitor_lines = strength,
            Part::Shown(shown) => {
                v.programs = shown;
                // The list shows what the choice is about: the classic programs' folders open
                // (and no others), with the first of those programs in view.
                programs::reveal(&mut self.programs.rows, shown);
                let shows = programs::visible(&self.programs.rows);
                if !shows.contains(&self.programs.sel) {
                    self.programs.sel = 0;
                }
                self.programs.top = self.programs.top.min(shows.len().saturating_sub(PROGRAM_PAGE));
                if shown == Shown::Classic
                    && let Some(first) = self.programs.rows.iter().position(|row| row.own)
                {
                    self.show_program(first);
                }
            }
            Part::ProgramRow(i) => {
                if i >= self.programs.rows.len() {
                    return false;
                }
                // The first box flipped while another choice is made: what that choice shows
                // becomes the ticked programs (the classic ones as a base to add to), and the
                // choice becomes "Only the programs ticked here".
                if v.programs != Shown::Ticked {
                    programs::adopt(&mut self.programs.rows, v.programs);
                    v.programs = Shown::Ticked;
                }
                programs::toggle(&mut self.programs.rows, i);
                self.programs.edited = true;
            }
            Part::ListRow(i) => {
                let Some(b) = SETTINGS.get(i).and_then(|&s| setting_value(&mut v.start, s)) else { return false };
                *b = !*b;
            }
            _ => return false,
        }
        self.changed = true;
        true
    }

    /// The bar was switched to another style meanwhile (its Theme menu, the window open): the
    /// window takes the look and the style in effect, so that its next OK or Apply does not put the
    /// old style back (the review of brief 112, finding 1). True if it changed.
    pub fn follow_style(&mut self, in_effect: &Values) -> bool {
        if self.values.bar_style == in_effect.bar_style {
            return false;
        }
        self.values.era = in_effect.era;
        self.values.bar_style = in_effect.bar_style;
        // Come from outside, not chosen here.
        self.opened.era = in_effect.era;
        self.opened.bar_style = in_effect.bar_style;
        true
    }

    /// The look in effect changed from outside (the bar's Theme menu): taken, as come from outside,
    /// not chosen here, so a later Apply of something else does not count it as the person's choice
    /// in this window (a review of round 1 of the repairs after an outside review of 2026-12-12: an
    /// era changed from the bar set only `values`).
    pub fn follow_look(&mut self, in_effect: &Values) {
        self.values.era = in_effect.era;
        self.values.bar_style = in_effect.bar_style;
        self.opened.era = in_effect.era;
        self.opened.bar_style = in_effect.bar_style;
    }

    /// Whether check box `c` is ticked.
    pub fn is_checked(&self, c: Check) -> bool {
        if c == Check::QuarterSizes {
            return self.quarters;
        }
        if c == Check::Pointers {
            return self.values.pointers.on();
        }
        let mut v = self.values;
        *check_value(&mut v, c)
    }

    /// Whether a Start Menu Settings entry is ticked.
    pub fn is_on(&self, s: Setting) -> bool {
        let mut start = self.values.start;
        setting_value(&mut start, s).is_some_and(|b| *b)
    }

    /// The parts the Tab key goes through, in order: the tabs (one stop), the page's controls
    /// (a group of option buttons is one stop: its chosen button), then OK, Cancel, Apply.
    pub fn tab_stops(&self) -> Vec<Part> {
        let mut stops = vec![Part::Tab(self.page)];
        for part in controls(self.era, self.xp(), self.current_page()) {
            let stop = match part {
                Part::XpDrawn(_) => Part::XpDrawn(self.values.xp_upscaled),
                Part::WinKey(_) => Part::WinKey(self.values.windows_key),
                Part::Lines(_) => Part::Lines(self.values.monitor_lines),
                Part::Shown(_) => Part::Shown(self.values.programs),
                p => p,
            };
            if !stops.contains(&stop) && self.enabled(stop) {
                stops.push(stop);
            }
        }
        stops.extend([Part::Ok, Part::Cancel].into_iter().chain(self.enabled(Part::Apply).then_some(Part::Apply)));
        stops
    }

    /// The control of the current page whose access key is `ch` (Apply too).
    pub fn access_key(&self, ch: char) -> Option<Part> {
        let ch = ch.to_ascii_lowercase();
        let parts = controls(self.era, self.xp(), self.current_page()).into_iter().chain([Part::Apply]);
        parts.filter(|&p| self.enabled(p)).find(|&p| {
            label_of(self.era, p).is_some_and(|label| {
                let (text, key) = split_access_key(&label);
                key.and_then(|k| text.chars().nth(k)).is_some_and(|c| c.to_ascii_lowercase() == ch)
            })
        })
    }

    /// The option button an arrow key moves to from `part` (within its group), if any.
    pub fn arrow(&self, part: Part, forward: bool) -> Option<Part> {
        let group: Vec<Part> = match part {
            Part::XpDrawn(_) => vec![Part::XpDrawn(false), Part::XpDrawn(true)],
            Part::WinKey(_) => WindowsKey::ALL.iter().map(|&k| Part::WinKey(k)).collect(),
            Part::Lines(_) => Strength::ALL.iter().map(|&s| Part::Lines(s)).collect(),
            Part::Shown(_) => Shown::ALL.iter().map(|&s| Part::Shown(s)).collect(),
            _ => return None,
        };
        let at = group.iter().position(|&p| p == part)?;
        let next = if forward { (at + 1).min(group.len() - 1) } else { at.saturating_sub(1) };
        Some(group[next])
    }

    /// Moves the list's selection by `delta` rows, scrolling to keep it in view.
    pub fn move_selection(&mut self, delta: i32) {
        let last = SETTINGS.len() as i32 - 1;
        self.list_sel = (self.list_sel as i32 + delta).clamp(0, last) as usize;
        if self.list_sel < self.list_top {
            self.list_top = self.list_sel;
        } else if self.list_sel >= self.list_top + LIST_PAGE {
            self.list_top = self.list_sel + 1 - LIST_PAGE;
        }
    }

    /// Scrolls the list of the page shown by `delta` rows.
    pub fn scroll(&mut self, delta: i32) {
        let (total, page) = self.list_size();
        let max = total.saturating_sub(page) as i32;
        let top = (self.list_top() as i32 + delta).clamp(0, max) as usize;
        self.set_list_top(top);
    }

    /// The list of the page shown (a page has one at most; Windows 2000's Start Menu Settings
    /// unless it is the Programs page): how many rows it has and how many of them show.
    fn list_size(&self) -> (usize, usize) {
        match self.current_page() {
            Page::Programs => (self.program_rows().len(), PROGRAM_PAGE),
            _ => (SETTINGS.len(), LIST_PAGE),
        }
    }

    /// The first row that list shows.
    fn list_top(&self) -> usize {
        if self.current_page() == Page::Programs { self.programs.top } else { self.list_top }
    }

    fn set_list_top(&mut self, top: usize) {
        if self.current_page() == Page::Programs {
            self.programs.top = top;
        } else {
            self.list_top = top;
        }
    }

    /// That list's scroll bar, if it has one now (the list of programs has none while all of
    /// its rows show).
    fn scroll_bar(&self) -> Option<ScrollBar> {
        match self.current_page() {
            Page::Programs => programs_scroll(self),
            Page::StartMenuPrograms if is_2000(self.era) => Some(settings_scroll()),
            _ => None,
        }
    }

    /// Moves the selection in the list of programs by `delta` of the rows that show, scrolling
    /// to keep it in view.
    pub fn move_program(&mut self, delta: i32) {
        self.cursor().move_by(delta);
    }

    /// A letter typed in the list of programs: the selection goes to the next row that shows
    /// whose name starts with it, around the end of the list (as Windows' lists do). False if
    /// none does.
    pub fn find_program(&mut self, ch: char) -> bool {
        self.cursor().find(ch)
    }

    /// The Right key in the list of programs: a closed folder opens; an open one passes the
    /// selection to its first row. The Left key: an open folder closes; any other row passes
    /// the selection to the folder it is in. As in Windows' trees.
    pub fn step_program(&mut self, right: bool) {
        self.cursor().step(right);
    }

    /// The "*" key in the list of programs: the selected folder opens with every folder in it.
    pub fn open_all_programs(&mut self) {
        self.cursor().open_all();
    }
}

fn check_value(v: &mut Values, c: Check) -> &mut bool {
    match c {
        Check::AlwaysOnTop => &mut v.options.always_on_top,
        Check::AutoHide => &mut v.options.auto_hide,
        Check::SmallIcons => &mut v.options.small_icons,
        Check::ShowClock => &mut v.options.show_clock,
        // Never changes (always grayed out), or is the page's own (`Properties::quarters`, read
        // and flipped before this): this just gives it somewhere to point.
        // (Pointers likewise: three states, read and flipped before this.)
        Check::PersonalizedMenus | Check::QuarterSizes | Check::Pointers => &mut v.start_with_windows,
        Check::StartWithWindows => &mut v.start_with_windows,
        Check::Desktop => &mut v.desktop,
        Check::Group => &mut v.group,
        Check::WinE => &mut v.win_e_classic,
        Check::QuickSearchAll => &mut v.quick_search_all,
        Check::BatteryPercent => &mut v.battery_percent,
        Check::UpdateCheck => &mut v.update_check,
        Check::QuickLaunch => &mut v.quick_launch,
        Check::WindowsDisplay => &mut v.windows_display,
        Check::ThickLines => &mut v.seven_thick,
        Check::Transparency => &mut v.seven_transparency,
        Check::Aero => &mut v.seven_aero,
        Check::HostSounds => &mut v.host_sounds,
        Check::DesktopShortcuts => &mut v.desktop_shortcuts,
        Check::HideInactive => &mut v.options.hide_inactive,
    }
}

fn setting_value(start: &mut StartOptions, s: Setting) -> Option<&mut bool> {
    match s {
        Setting::Favorites => Some(&mut start.favorites),
        Setting::LogOff => Some(&mut start.log_off),
        Setting::ScrollPrograms => Some(&mut start.scroll_programs),
        _ => None,
    }
}

/// The Look list's entries: Windows 3.1 first (offered since 2026-12-10), the three classic looks,
/// then Windows XP, Vista and 7 (briefs 112, 114; hidden in 0.1.7, always offered since 0.1.8), in
/// the Theme menu's order (`theme::LOOKS`); until 2026-12-12 the Look group's option buttons, in
/// the same order with the same names.
pub fn look_parts() -> Vec<Part> {
    let first: &[Part] = if crate::theme::WIN31_OFFERED { &[Part::LookWin31] } else { &[] };
    let later: &[Part] = if crate::theme::VISTA_OFFERED { &[Part::LookXp, Part::LookVista, Part::LookSeven] } else { &[Part::LookXp, Part::LookSeven] };
    first.iter().copied().chain(Era::ALL.iter().map(|&e| Part::Look(e))).chain(later.iter().copied()).collect()
}

/// Look `look` (one of `look_parts`) chosen: its era and bar style.
fn set_look(v: &mut Values, look: Part) {
    (v.era, v.bar_style) = match look {
        Part::Look(era) => (era, BarStyle::Classic),
        Part::LookXp => (Era::Win2000, BarStyle::Xp),
        Part::LookSeven => (Era::Win2000, BarStyle::Seven),
        Part::LookVista => (Era::Win2000, BarStyle::Vista),
        // Windows 3.1 runs over the 95 look (`theme::era_under`), as its Theme entry has it.
        Part::LookWin31 => (Era::Win95, BarStyle::Win31),
        _ => (v.era, v.bar_style),
    };
}

/// The Look list's chosen entry for `values`.
fn look_part(values: &Values) -> Part {
    match values.bar_style {
        crate::theme::BarStyle::Xp => Part::LookXp,
        crate::theme::BarStyle::Seven => Part::LookSeven,
        crate::theme::BarStyle::Vista => Part::LookVista,
        crate::theme::BarStyle::Classic => Part::Look(values.era),
        // Its own button once offered (`theme::WIN31_OFFERED`), whatever era settings.txt has
        // beside it; before, 95's (its windows are the 95 look's).
        crate::theme::BarStyle::Win31 if crate::theme::WIN31_OFFERED => Part::LookWin31,
        crate::theme::BarStyle::Win31 => Part::Look(crate::theme::Era::Win95),
    }
}

/// The controls of a page, in Tab order.
fn controls(era: Era, xp: bool, page: Page) -> Vec<Part> {
    match page {
        Page::TaskbarOptions => {
            let checks = option_checks(era, xp).into_iter().map(|(c, ..)| Part::Check(c));
            checks.chain(xp.then_some(Part::Customize)).collect()
        }
        Page::StartMenuPrograms if is_2000(era) => {
            vec![Part::Add, Part::Remove, Part::Advanced, Part::ReSort, Part::Clear, Part::List]
        }
        Page::StartMenuPrograms => vec![Part::Add, Part::Remove, Part::Advanced, Part::Clear],
        Page::Bevel95 => vec![
            Part::Check(Check::StartWithWindows),
            Part::UsePcTime,
            Part::Check(Check::UpdateCheck),
            Part::Check(Check::Pointers),
            Part::Check(Check::DesktopShortcuts),
        ],
        Page::Theme => vec![
            Part::LookList,
            Part::SizeList,
            Part::WayList,
            Part::Check(Check::QuarterSizes),
            Part::XpDrawn(false),
            Part::XpDrawn(true),
            Part::Check(Check::Aero),
            Part::AeroList,
            Part::Check(Check::Transparency),
            Part::Check(Check::ThickLines),
            Part::Check(Check::HostSounds),
        ],
        Page::OwnTaskbar => {
            WindowsKey::ALL
                .iter()
                .map(|&k| Part::WinKey(k))
                .chain([
                    Part::Check(Check::WinE),
                    Part::Check(Check::Group),
                    Part::Check(Check::QuickLaunch),
                    Part::Check(Check::QuickSearchAll),
                    Part::Check(Check::BatteryPercent),
                    Part::NotifyIcons,
                ])
                .collect()
        }
        Page::Desktop => [Part::Check(Check::Desktop), Part::Check(Check::WindowsDisplay)]
            .into_iter()
            .chain(Strength::ALL.iter().map(|&s| Part::Lines(s)))
            .chain([Part::DesktopIcons])
            .collect(),
        Page::Programs => Shown::ALL.iter().map(|&s| Part::Shown(s)).chain([Part::Programs]).collect(),
        Page::Folders => vec![Part::TabsList, Part::TabsCloseList],
        Page::Isos => (0..crate::iso_request::ERAS.len()).map(Part::AddIso).collect(),
    }
}

fn first_control(era: Era, page: Page, values: &Values) -> Part {
    match page {
        Page::Theme => Part::LookList,
        Page::OwnTaskbar => Part::WinKey(values.windows_key),
        Page::Programs => Part::Shown(values.programs),
        p => controls(era, values.bar_style == BarStyle::Xp, p)[0],
    }
}

/// Where everything goes, at 1×.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PropertiesLayout {
    pub width: i32,
    pub height: i32,
    pub title: &'static str,
    /// Each page's tab where it sits when not chosen (the chosen one is drawn 2px larger).
    pub tabs: Vec<Rect>,
    /// The frame around the page.
    pub page: Rect,
    /// What takes clicks: the page's controls, OK, Cancel, Apply, the tabs, the title buttons.
    pub parts: Vec<(Part, Rect)>,
}

impl PropertiesLayout {
    pub fn rect(&self, part: Part) -> Option<Rect> {
        self.parts.iter().find(|(p, _)| *p == part).map(|&(_, r)| r)
    }

    /// The part under (x, y).
    pub fn hit(&self, x: i32, y: i32) -> Option<Part> {
        self.parts.iter().find(|(_, r)| r.contains(x, y)).map(|&(p, _)| p)
    }
}

// The window, the same in every version: 344×400, tabs from x 11 on a row 18 tall at y 31
// (a tab is its label plus 6 on each side), the page's frame from (9, 49), OK, Cancel and
// Apply 75×23 at y 367.
const SIZE: (i32, i32) = (344, 400);
const TAB_X: i32 = 11;
const TAB_Y: i32 = 31;
const TAB_H: i32 = 18;
const TAB_PAD: i32 = 6;
const PAGE: Rect = Rect::new(9, 49, 326, 312);
const BUTTONS: [(Part, i32); 3] = [(Part::Ok, 98), (Part::Cancel, 179), (Part::Apply, 260)];
const BUTTONS_Y: i32 = 367;

/// Taskbar Options: the preview's frame, and the check boxes' top-left corners.
const PREVIEW: Rect = Rect::new(34, 74, 276, 132);
fn option_checks(era: Era, xp: bool) -> Vec<(Check, i32, i32)> {
    if is_2000(era) {
        // Under the XP style (GitHub issue 13): XP's "Hide inactive icons" stands where 2000's
        // grayed Personalized Menus stood (XP's own Start menu has no such thing), and XP's
        // Customize... beside it (`CUSTOMIZE_BUTTON`), as XP had them side by side. The rest of
        // XP's Taskbar Properties is not built: the page stays 2000's.
        let last = if xp { Check::HideInactive } else { Check::PersonalizedMenus };
        vec![(Check::AlwaysOnTop, 34, 226), (Check::AutoHide, 34, 252), (Check::SmallIcons, 34, 276), (Check::ShowClock, 34, 301), (last, 34, 325)]
    } else {
        vec![(Check::AlwaysOnTop, 34, 226), (Check::AutoHide, 34, 257), (Check::SmallIcons, 34, 288), (Check::ShowClock, 34, 319)]
    }
}
/// XP's Customize... on 2000's page under the XP style: right of Hide inactive icons, its middle on
/// the box's row (Bevel95's own place, PROVISIONAL; XP's page is laid out otherwise).
const CUSTOMIZE_BUTTON: Rect = Rect::new(236, 320, 75, 23);
/// A check box's label starts this far right of the box.
const CHECK_TEXT_X: i32 = 18;

/// Start Menu Programs (95, 98): the two groups, the buttons.
const CUSTOMIZE_GROUP: Rect = Rect::new(24, 68, 296, 135);
const DOCUMENTS_GROUP: Rect = Rect::new(24, 215, 296, 101);
const PAGE_BUTTONS: [(Part, Rect); 4] = [
    (Part::Add, Rect::new(48, 166, 78, 23)),
    (Part::Remove, Rect::new(132, 166, 80, 23)),
    (Part::Advanced, Rect::new(217, 166, 78, 23)),
    (Part::Clear, Rect::new(217, 280, 78, 23)),
];

/// Advanced (2000): the group, its buttons, the list of settings (16px rows inside a sunken
/// frame, a 16px scroll bar at its right).
const ADVANCED_GROUP: Rect = Rect::new(25, 68, 296, 181);
const ADVANCED_BUTTONS: [(Part, Rect); 5] = [
    (Part::Add, Rect::new(229, 80, 80, 23)),
    (Part::Remove, Rect::new(229, 105, 80, 23)),
    (Part::Advanced, Rect::new(229, 131, 80, 23)),
    (Part::ReSort, Rect::new(229, 157, 80, 23)),
    (Part::Clear, Rect::new(229, 217, 80, 23)),
];
const LIST: Rect = Rect::new(24, 272, 297, 73);
const LIST_ROW_H: i32 = 16;
/// Rows the list shows in full (the scroll bar's page).
const LIST_PAGE: usize = 4;

fn list_inside() -> Rect {
    LIST.inset(2, 2, 2, 2)
}

fn scroll_bar_rect() -> Rect {
    let inside = list_inside();
    Rect::new(inside.right() - 16, inside.y, 16, inside.h)
}

/// A scroll bar's parts as this window's (a page has one list at most), while `top` is the
/// first row shown.
fn scroll_parts(scroll: ScrollBar, top: usize) -> [(Part, Rect); 5] {
    let r = scroll.rects(top);
    [
        (Part::ScrollUp, r.up),
        (Part::ScrollDown, r.down),
        (Part::ScrollThumb, r.thumb),
        (Part::ScrollPageUp, r.page_up),
        (Part::ScrollPageDown, r.page_down),
    ]
}

/// Start Menu Settings' scroll bar.
fn settings_scroll() -> ScrollBar {
    ScrollBar { bar: scroll_bar_rect(), total: SETTINGS.len(), page: LIST_PAGE }
}

/// Its thumb while row `top` is the first one shown.
#[cfg(test)]
fn thumb_rect(top: usize) -> Rect {
    settings_scroll().thumb(top)
}

fn list_row_rect(i: usize, top: usize) -> Rect {
    let inside = list_inside();
    Rect::new(inside.x, inside.y + (i as i32 - top as i32) * LIST_ROW_H, inside.w - 16, LIST_ROW_H)
}

/// Bevel95 Settings' pages (ours): the groups (8 apart), the option rows (top-left, as in the Shut
/// Down dialog: the button 2px down, its label 17px right), the check boxes, and the Clock group's
/// two lines of text with its button at the right (12 in from the group's edge, as on Windows
/// 2000's Advanced page).
///
/// The General page since brief 123 (the look and its drawing moved to the Theme page): the
/// Startup group and the Clock group from the page's top.
const STARTUP_GROUP: Rect = Rect::new(24, 68, 296, 47);
const STARTUP_CHECK: (i32, i32) = (36, 85);
const CLOCK_GROUP: Rect = Rect::new(24, 123, 296, 55);
const CLOCK_BUTTON_Y: i32 = 139;
/// 8 below the Clock group, the New versions group (brief 125), as high as Startup, its check box
/// as Startup's.
const UPDATES_GROUP: Rect = Rect::new(24, 186, 296, 47);
const UPDATES_CHECK: (i32, i32) = (36, 203);
/// 8 below it, in a portable copy only, the Desktop shortcuts group (brief 128), as high as
/// Startup, its check box as Startup's.
const SHORTCUTS_GROUP: Rect = Rect::new(24, 311, 296, 47);
const SHORTCUTS_CHECK: (i32, i32) = (36, 328);
/// The look's mouse pointers (2026-12-08; ours, PROVISIONAL): under New versions in every look, the
/// box and one plain line saying why it is as it is (`PointerChoice::note`), 18 below the box (the
/// page has no room for the Desktop page's 22: the portable copy's Desktop shortcuts come under it).
/// On the General page, not the Theme page: under the XP style that page is full to its bottom.
const POINTERS_GROUP: Rect = Rect::new(24, 241, 296, 62);
const POINTERS_CHECK: (i32, i32) = (36, 258);
const POINTERS_NOTE_Y: i32 = 276;

/// Where the note under the pointers' box begins: two lines (the bar stepped aside: the review of
/// 2026-12-08, 4) begin 2 rows higher, so both stay inside the group.
const fn pointers_note_y(lines: usize) -> i32 {
    if lines > 1 { POINTERS_NOTE_Y - 2 } else { POINTERS_NOTE_Y }
}

/// The Theme page (brief 123, the owner: "In general I think we need a new 'Theme' tab in
/// settings so we have more space"; ours, PROVISIONAL), since 2026-12-12 (the person: "put the look
/// in a list box so it takes up little settings room"; the colours went to Display Properties'
/// Settings tab, where the old Windows had them): the Look group with its list, laid out as the
/// Size group under it (the label at 36, the list from x 92, 14 below the group's top, the group
/// 8 below the field), a plain line under the group saying what XP, Vista and 7 are (2 below it, as
/// before); then the Size group 19 below that line (as before): "Size:" and its list, "Drawn as:"
/// and its list on a row of its own (wide enough for the ways' full names), the quarter sizes' box;
/// and under the XP or 7 style that style's own group, 8 below. Groups 296 wide and 8 apart, as on
/// the other pages.
struct ThemeForm {
    /// The Look group and its list's field.
    look_group: Rect,
    look_field: Rect,
    /// The line under the Look group (`SIX_NOTE`): its row and its left edge.
    note_y: i32,
    note_x: i32,
    note: &'static [&'static str],
    size_group: Rect,
    /// The lists (21 high, as Run's and Shut Down's fields), their labels on the fields' text
    /// line (4 below the field's top).
    size_field: Rect,
    way_field: Rect,
    quarters_check: (i32, i32),
    /// The XP or 7 style's group's top (its height its content's).
    style_y: i32,
}

/// The one form (2026-12-12): the Look group as high as its one field needs (the field 14 below
/// its top, the group 8 below the field).
const THEME_FORM: ThemeForm = ThemeForm {
    look_group: Rect::new(24, 68, 296, 43),
    look_field: Rect::new(LIST_X, 82, AERO_FIELD_W, 21),
    note_y: 113,
    note_x: 24,
    note: &[SIX_NOTE],
    size_group: Rect::new(24, 132, 296, 93),
    size_field: Rect::new(LIST_X, 146, 58, 21),
    way_field: Rect::new(LIST_X, 173, 312 - LIST_X, 21),
    quarters_check: (36, 201),
    style_y: 233,
};

/// The Theme page's form (one since 0.1.8; `p` kept so the callers read as before).
fn theme_form(_p: &Properties) -> &'static ThemeForm {
    &THEME_FORM
}

/// The XP style's group under the Size group: its two option buttons on one row, and the plain
/// line under them (the group 57 high). The 7 style's (2026-12-12): the Aero box on the first row,
/// the colour list under it with Transparency beside it (the list's row as before), Thicker lines
/// under them: the box's row as XP's option buttons' (16 below the group's top), the field 20 below
/// it, Transparency on the field's text line, Thicker lines 3 below the field and the group's
/// bottom 19 below that (both as before; the group 79 high).
const XP_GROUP_H: i32 = 57;
const SEVEN_GROUP_H: i32 = 79;
/// In the 7 style's group: the colour list (as the Size group's lists), Transparency beside it.
const AERO_FIELD_W: i32 = 108;
const TRANSPARENCY_X: i32 = 210;
const AERO_CHECK_DY: i32 = 16;
const AERO_FIELD_DY: i32 = 36;
const THICK_DY: i32 = 60;

fn aero_field(g: &ThemeForm) -> Rect {
    Rect::new(LIST_X, g.style_y + AERO_FIELD_DY, AERO_FIELD_W, 21)
}
const XP_DRAWN_X: [i32; 2] = [36, 196];

/// Under the Look group: what XP, Vista and 7 are, in one plain line.
const SIX_NOTE: &str = "XP, Vista and 7: taskbar and Start menu only, a first version.";
/// The line in the XP group: whose enlargement the upscaled pictures are (brief 121).
const XP_UPSCALED_NOTE: &str = "Upscaled: Bevel95's own enlargement, not Microsoft's.";
const SIZE_LABEL_X: i32 = 36;
/// Where the two lists start (after "Drawn as:", the longer label).
const LIST_X: i32 = 92;
/// An open list's rows (as Shut Down's in Windows 2000).
const DROP_ROW_H: i32 = 13;

/// Where drop-down list `list` opens: under its field (the Aero list over it when there is no room
/// under it), at least as wide as the field and as its widest entry, kept inside
/// the window.
fn drop_frame(font: &Font, p: &Properties, list: Part) -> Option<Rect> {
    let field = match list {
        Part::LookList => theme_form(p).look_field,
        Part::SizeList => theme_form(p).size_field,
        Part::WayList => theme_form(p).way_field,
        Part::TabsList => TABS_FIELD,
        Part::TabsCloseList => TABS_CLOSE_FIELD,
        Part::AeroList => aero_field(theme_form(p)),
        _ => return None,
    };
    let choices = p.choices(list);
    let widest = choices.iter().map(|c| font.measure(c)).max().unwrap_or(0) + 6;
    let w = field.w.max(widest);
    let x = field.x.min(SIZE.0 - 4 - w);
    let h = choices.len() as i32 * DROP_ROW_H + 2;
    // Only the Aero list, the 7 style's, opens over its field (as Windows' lists do with no room
    // under them); the classic looks' lists open downward as they always have.
    let y = if list == Part::AeroList && field.bottom() + h > SIZE.1 - 4 { field.y - h } else { field.bottom() };
    Some(Rect::new(x, y, w, h))
}

/// Bevel95 Settings' Taskbar page (ours), in the General page's manner: the Windows key group
/// (its two option rows as the looks' first two, the group as high as the Size group), then 8
/// below it the Buttons group with its check box (as Startup's) and a line of text (as Size's).
const KEY_GROUP: Rect = Rect::new(24, 68, 296, 68);
const KEY_ROWS: [(WindowsKey, i32, i32); 2] = [(WindowsKey::Find, 36, 84), (WindowsKey::Start, 36, 105)];
/// Beside the two choices (ours, PROVISIONAL, 2026-12-09): the Win+E check box on the first row and
/// a line under its label saying what Shift does.
const WIN_E_CHECK: (i32, i32) = (178, 84);
const WIN_E_TEXT: &str = "Shift: Windows' own";
/// The Buttons group holds Quick Launch's check box too, 21 below the line of text (PROVISIONAL:
/// ours), and is 21 taller for it.
const BUTTONS_GROUP: Rect = Rect::new(24, 144, 296, 90);
const GROUP_CHECK: (i32, i32) = (36, 161);
const GROUP_TEXT: &str = "Off: every window has a button of its own.";
const QUICK_LAUNCH_CHECK: (i32, i32) = (36, 204);
/// 8 below the Buttons group, the Quick Search group (as high as Startup on the General page),
/// its check box as Startup's.
const SEARCH_GROUP: Rect = Rect::new(24, 242, 296, 47);
const SEARCH_CHECK: (i32, i32) = (36, 259);
/// 8 below the Quick Search group, the Notification area group (until GitHub issue 13 "Battery"), as
/// high, its check box as Startup's, and the Customize... button right of it, its middle on the
/// box's row, 12 in from the group's right (Bevel95's own, PROVISIONAL; XP put its Customize...
/// beside Hide inactive icons so).
const BATTERY_GROUP: Rect = Rect::new(24, 297, 296, 47);
const NOTIFY_BUTTON: Rect = Rect::new(233, 309, 75, 23);
const BATTERY_CHECK: (i32, i32) = (36, 314);

/// Bevel95 Settings' Desktop page (ours): one group in the General page's manner, its check box
/// and three lines saying what the desktop is.
const DESKTOP_GROUP: Rect = Rect::new(24, 68, 296, 88);
const DESKTOP_CHECK: (i32, i32) = (36, 85);
const DESKTOP_TEXT: [&str; 3] = [
    "A plain desktop in the look's own color.",
    "Windows' own desktop stays underneath it,",
    "with your icons where you left them.",
];
/// Its second group (ours, PROVISIONAL): what the desktop's Properties opens, in the Taskbar
/// page's manner (a check box and a line saying what "off" means).
const DISPLAY_GROUP: Rect = Rect::new(24, 164, 296, 68);
const DISPLAY_CHECK: (i32, i32) = (36, 181);
const DISPLAY_TEXT: &str = "Off: Bevel95's Display Properties (wallpapers).";
/// Its third group (ours, PROVISIONAL; brief 102): Monitor Lines, its four option buttons in one
/// row (as the Programs page's rows: the button 2px down, its label 17px right) and a line saying
/// where they show, in the Properties group's manner. Every choice can be made at every size: the
/// setting is kept for when the size is whole again.
const LINES_GROUP: Rect = Rect::new(24, 240, 296, 68);
const LINES_ROW_Y: i32 = 256;
const LINES_ROWS: [(Strength, i32); 4] =
    [(Strength::Off, 36), (Strength::Light, 100), (Strength::Medium, 164), (Strength::Strong, 238)];
const LINES_TEXT: &str = "Shown at a whole size from 2\u{d7} up.";

/// Bevel95 Settings' Folders page (ours, brief 110): the group "Tabs in folder windows", its two
/// lists in the Size group's manner (labels on the fields' text line), two lines saying what it is.
const TABS_GROUP: Rect = Rect::new(24, 68, 296, 115);
const TABS_LABEL_X: i32 = 36;
const TABS_FIELD: Rect = Rect::new(124, 84, 184, 21);
const TABS_CLOSE_FIELD: Rect = Rect::new(124, 111, 184, 21);
/// The hint under the lists (the owner, 2026-11-25: the row only with two tabs or more).
const TABS_TEXT: [&str; 3] =
    ["Bevel95's own (the old Windows had none). The row", "shows only when a window has two tabs or more.", "None takes Open in New Tab and the keys away."];

/// Bevel95 Settings' ISOs page (Athrio, 2026-12-21): one group, three lines saying what
/// the ISOs are for, then one row per era (`iso_request::ERAS`): its name, whether its
/// pack stands, and its Add/Replace button at the group's right edge.
const ISOS_GROUP: Rect = Rect::new(24, 68, 296, 283);
const ISOS_TEXT: [&str; 4] = [
    "Each era is faithful with the artwork from your",
    "own Windows ISO, read only, built on this PC.",
    "Picking an era's ISO applies that era at once:",
    "bar, desktop, wallpaper, sounds and Aero.",
];
const ISO_ROW_Y: i32 = 138;
const ISO_ROW_H: i32 = 30;
fn iso_button(i: usize) -> Rect {
    Rect::new(ISOS_GROUP.right() - 12 - 104, ISO_ROW_Y + i as i32 * ISO_ROW_H, 104, 23)
}

/// Bevel95 Settings' Programs page (ours): one group down to where the General page ends, the
/// three option rows as the General page has its looks, and under them the list of programs,
/// 12 in from the group's edges: a sunken frame around a tree of 12 rows (`tree`: Windows' own
/// tree of the Programs menu, with a check box added to each row), a 16px scroll bar at its
/// right while more rows show than fit.
const PROGRAMS_GROUP: Rect = Rect::new(24, 68, 296, 283);
const SHOWN_ROWS: [(Shown, i32, i32); 3] =
    [(Shown::Everything, 36, 84), (Shown::Classic, 36, 105), (Shown::Ticked, 36, 126)];
const PROGRAMS_LIST: Rect = Rect::new(36, 147, 272, 196);
/// Rows the list of programs shows (the scroll bar's page).
const PROGRAM_PAGE: usize = 12;
/// What the list says until its rows are read.
const PROGRAMS_WAIT: &str = "Looking for programs...";

fn programs_inside() -> Rect {
    PROGRAMS_LIST.inset(2, 2, 2, 2)
}

/// The list of programs' scroll bar: none while every row that shows fits.
fn programs_scroll(p: &Properties) -> Option<ScrollBar> {
    let (inside, total) = (programs_inside(), p.program_rows().len());
    let bar = Rect::new(inside.right() - 16, inside.y, 16, inside.h);
    (total > PROGRAM_PAGE).then_some(ScrollBar { bar, total, page: PROGRAM_PAGE })
}

/// The width of the list's rows: its inside, less the scroll bar while it has one.
fn program_rows_width(p: &Properties) -> i32 {
    programs_inside().w - if programs_scroll(p).is_some() { 16 } else { 0 }
}

/// The Clock group's button: its label plus 12 on each side, at least Windows' usual 75.
fn clock_button(font: &Font, p: &Properties) -> Rect {
    let w = (font.measure_label(button_label(p.era, Part::UsePcTime)) + 24).max(75);
    Rect::new(CLOCK_GROUP.right() - 12 - w, CLOCK_BUTTON_Y, w, 23)
}

/// The Desktop page's "Desktop Icons..." button (ours, GitHub issue 18; PROVISIONAL): the page's
/// three groups fill it to y 308, so the button stands 8 below them, at their right edge, as wide
/// as the Clock group's button rule makes it.
fn desktop_icons_button(font: &Font, p: &Properties) -> Rect {
    let w = (font.measure_label(button_label(p.era, Part::DesktopIcons)) + 24).max(75);
    Rect::new(LINES_GROUP.right() - w, LINES_GROUP.bottom() + 8, w, 23)
}

/// What the Clock group says about Bevel95's clock, in two lines.
pub fn clock_lines(offset: i64) -> [String; 2] {
    if offset == 0 {
        return ["Bevel95's clock shows".to_string(), "the PC's time.".to_string()];
    }
    let way = if offset > 0 { "ahead of" } else { "behind" };
    ["Bevel95's clock runs".to_string(), format!("{} {way} the PC.", amount(offset.unsigned_abs()))]
}

/// A length of time in words, in its largest unit, rounded: "5 minutes", "about 1 hour".
fn amount(seconds: u64) -> String {
    const UNITS: [(u64, &str); 5] =
        [(365 * 86_400, "year"), (86_400, "day"), (3_600, "hour"), (60, "minute"), (1, "second")];
    let mut i = UNITS.iter().position(|&(size, _)| seconds >= size).unwrap_or(UNITS.len() - 1);
    let mut n = (seconds + UNITS[i].0 / 2) / UNITS[i].0;
    if i > 0 && n * UNITS[i].0 >= UNITS[i - 1].0 {
        // Rounded up into the next unit: 59 minutes 50 seconds is about 1 hour.
        i -= 1;
        n = 1;
    }
    let (size, name) = UNITS[i];
    let about = if n * size == seconds { "" } else { "about " };
    let plural = if n == 1 { "" } else { "s" };
    format!("{about}{n} {name}{plural}")
}

pub fn layout(p: &Properties, fonts: &Fonts) -> PropertiesLayout {
    let font = fonts.regular;
    let mut tabs = Vec::new();
    let mut x = TAB_X;
    for &page in p.sheet.pages() {
        let w = font.measure(page_title(p.era, page)) + 2 * TAB_PAD;
        tabs.push(Rect::new(x, TAB_Y, w, TAB_H));
        x += w;
    }
    let label_w = |part: Part| label_of(p.era, part).map_or(0, |l| font.measure_label(&l));
    let check = |part: Part, x: i32, y: i32| (part, Rect::new(x, y - 1, CHECK_TEXT_X + label_w(part) + 1, 16));
    let mut parts: Vec<(Part, Rect)> = Vec::new();
    match p.current_page() {
        Page::TaskbarOptions => {
            for (c, x, y) in option_checks(p.era, p.xp()) {
                parts.push(check(Part::Check(c), x, y));
            }
            if p.xp() && is_2000(p.era) {
                parts.push((Part::Customize, CUSTOMIZE_BUTTON));
            }
        }
        Page::StartMenuPrograms if is_2000(p.era) => {
            parts.extend(ADVANCED_BUTTONS);
            let inside = list_inside();
            for i in 0..SETTINGS.len() {
                let r = list_row_rect(i, p.list_top);
                let top = r.y.max(inside.y);
                let bottom = r.bottom().min(inside.bottom());
                if bottom > top {
                    parts.push((Part::ListRow(i), Rect::new(r.x, top, r.w, bottom - top)));
                }
            }
            parts.extend(scroll_parts(settings_scroll(), p.list_top));
            parts.push((Part::List, LIST));
        }
        Page::StartMenuPrograms => parts.extend(PAGE_BUTTONS),
        Page::Bevel95 => {
            parts.push(check(Part::Check(Check::StartWithWindows), STARTUP_CHECK.0, STARTUP_CHECK.1));
            parts.push((Part::UsePcTime, clock_button(font, p)));
            parts.push(check(Part::Check(Check::UpdateCheck), UPDATES_CHECK.0, UPDATES_CHECK.1));
            parts.push(check(Part::Check(Check::Pointers), POINTERS_CHECK.0, POINTERS_CHECK.1));
            if p.values.portable {
                parts.push(check(Part::Check(Check::DesktopShortcuts), SHORTCUTS_CHECK.0, SHORTCUTS_CHECK.1));
            }
        }
        Page::Theme => {
            let g = theme_form(p);
            // An open list lies over everything under it: its rows come first.
            if let Some((list, _)) = p.drop
                && let Some(frame) = drop_frame(font, p, list)
            {
                for i in 0..p.choices(list).len() {
                    let row = Rect::new(frame.x + 1, frame.y + 1 + i as i32 * DROP_ROW_H, frame.w - 2, DROP_ROW_H);
                    parts.insert(i, (Part::DropRow(i), row));
                }
            }
            parts.push((Part::LookList, g.look_field));
            parts.push((Part::SizeList, g.size_field));
            parts.push((Part::WayList, g.way_field));
            parts.push(check(Part::Check(Check::QuarterSizes), g.quarters_check.0, g.quarters_check.1));
            // The XP and 7 styles' own options, in a group of their own under the style.
            if p.xp() {
                for (up, x) in [(false, XP_DRAWN_X[0]), (true, XP_DRAWN_X[1])] {
                    let part = Part::XpDrawn(up);
                    parts.push((part, Rect::new(x, g.style_y + 16, 17 + label_w(part) + 1, 16)));
                }
            } else if p.seven_like() {
                parts.push(check(Part::Check(Check::Aero), 36, g.style_y + AERO_CHECK_DY));
                parts.push((Part::AeroList, aero_field(g)));
                parts.push(check(Part::Check(Check::Transparency), TRANSPARENCY_X, g.style_y + AERO_FIELD_DY + 4));
                if p.seven() {
                    parts.push(check(Part::Check(Check::ThickLines), 36, g.style_y + THICK_DY));
                }
            }
            parts.push(check(Part::Check(Check::HostSounds), 36, 337));
        }
        Page::OwnTaskbar => {
            for (key, x, y) in KEY_ROWS {
                let part = Part::WinKey(key);
                parts.push((part, Rect::new(x, y, 17 + label_w(part) + 1, 16)));
            }
            parts.push(check(Part::Check(Check::WinE), WIN_E_CHECK.0, WIN_E_CHECK.1));
            parts.push(check(Part::Check(Check::Group), GROUP_CHECK.0, GROUP_CHECK.1));
            parts.push(check(Part::Check(Check::QuickLaunch), QUICK_LAUNCH_CHECK.0, QUICK_LAUNCH_CHECK.1));
            parts.push(check(Part::Check(Check::QuickSearchAll), SEARCH_CHECK.0, SEARCH_CHECK.1));
            parts.push(check(Part::Check(Check::BatteryPercent), BATTERY_CHECK.0, BATTERY_CHECK.1));
            parts.push((Part::NotifyIcons, NOTIFY_BUTTON));
        }
        Page::Desktop => {
            parts.push(check(Part::Check(Check::Desktop), DESKTOP_CHECK.0, DESKTOP_CHECK.1));
            parts.push(check(Part::Check(Check::WindowsDisplay), DISPLAY_CHECK.0, DISPLAY_CHECK.1));
            for (strength, x) in LINES_ROWS {
                let part = Part::Lines(strength);
                parts.push((part, Rect::new(x, LINES_ROW_Y, 17 + label_w(part) + 1, 16)));
            }
            if p.has_desktop_icons_button() {
                parts.push((Part::DesktopIcons, desktop_icons_button(font, p)));
            }
        }
        Page::Programs => {
            for (shown, x, y) in SHOWN_ROWS {
                let part = Part::Shown(shown);
                parts.push((part, Rect::new(x, y, 17 + label_w(part) + 1, 16)));
            }
            let (inside, top, w) = (programs_inside(), p.programs.top, program_rows_width(p));
            for (at, &row) in p.program_rows().iter().enumerate().skip(top).take(PROGRAM_PAGE) {
                let y = inside.y + (at - top) as i32 * tree::ROW_H;
                parts.push((Part::ProgramRow(row), Rect::new(inside.x, y, w, tree::ROW_H)));
            }
            if let Some(scroll) = programs_scroll(p) {
                parts.extend(scroll_parts(scroll, top));
            }
            parts.push((Part::Programs, PROGRAMS_LIST));
        }
        Page::Folders => {
            if let Some((list, _)) = p.drop
                && let Some(frame) = drop_frame(font, p, list)
            {
                for i in 0..p.choices(list).len() {
                    let row = Rect::new(frame.x + 1, frame.y + 1 + i as i32 * DROP_ROW_H, frame.w - 2, DROP_ROW_H);
                    parts.insert(i, (Part::DropRow(i), row));
                }
            }
            parts.push((Part::TabsList, TABS_FIELD));
            parts.push((Part::TabsCloseList, TABS_CLOSE_FIELD));
        }
        Page::Isos => {
            for i in 0..crate::iso_request::ERAS.len() {
                parts.push((Part::AddIso(i), iso_button(i)));
            }
        }
    }
    for (part, x) in BUTTONS {
        parts.push((part, Rect::new(x, BUTTONS_Y, 75, 23)));
    }
    for (i, &t) in tabs.iter().enumerate() {
        let r = if i == p.page { Rect::new(t.x - 2, t.y - 2, t.w + 4, t.h + 2) } else { t };
        parts.push((Part::Tab(i), r));
    }
    let (help, close) = dialog::title_button_rects(SIZE.0);
    parts.extend([(Part::TitleHelp, help), (Part::TitleClose, close)]);
    PropertiesLayout { width: SIZE.0, height: SIZE.1, title: title(p.sheet, p.era), tabs, page: PAGE, parts }
}

/// A picture cut from the emulator's screen: raw RGB, row by row.
struct Picture {
    w: i32,
    h: i32,
    rgb: &'static [u8],
}

impl Picture {
    fn paint(&self, fb: &mut Framebuffer, x: i32, y: i32) {
        for j in 0..self.h {
            for i in 0..self.w {
                let k = ((j * self.w + i) * 3) as usize;
                let p = &self.rgb[k..k + 3];
                fb.set(x + i, y + j, rgb(u32::from_be_bytes([0, p[0], p[1], p[2]])));
            }
        }
    }
}

macro_rules! picture {
    ($w:expr, $h:expr, $what:literal, $look:ident) => {
        Picture { w: $w, h: $h, rgb: crate::art::bytes($what, crate::art::Look::$look) }
    };
}

/// One design's preview pieces.
struct PreviewPictures {
    window: Picture,
    start_large: Picture,
    start_small: Picture,
    taskbar: Picture,
    taskbar_no_clock: Picture,
}

/// Plain Windows 95's (its EXPLORER.EXE without Internet Explorer 4): its own Start menus and
/// taskbar; the window is the same as 98's.
static W95_PREVIEW: PreviewPictures = PreviewPictures {
    window: picture!(62, 117, "properties/preview-window", Win95),
    start_large: picture!(152, 99, "properties/preview-start-large", Win95),
    start_small: picture!(115, 99, "properties/preview-start-small", Win95),
    taskbar: picture!(269, 29, "properties/preview-taskbar", Win95),
    taskbar_no_clock: picture!(269, 29, "properties/preview-taskbar-no-clock", Win95),
};
static IE4_PREVIEW: PreviewPictures = PreviewPictures {
    window: picture!(62, 117, "properties/preview-window", Win98),
    start_large: picture!(152, 99, "properties/preview-start-large", Win98),
    start_small: picture!(115, 99, "properties/preview-start-small", Win98),
    taskbar: picture!(269, 29, "properties/preview-taskbar", Win98),
    taskbar_no_clock: picture!(269, 29, "properties/preview-taskbar-no-clock", Win98),
};
static W2K_PREVIEW: PreviewPictures = PreviewPictures {
    window: picture!(62, 117, "properties/preview-window", Win2000),
    start_large: picture!(152, 99, "properties/preview-start-large", Win2000),
    start_small: picture!(115, 99, "properties/preview-start-small", Win2000),
    taskbar: picture!(269, 29, "properties/preview-taskbar", Win2000),
    taskbar_no_clock: picture!(269, 29, "properties/preview-taskbar-no-clock", Win2000),
};
static IE4_CUSTOMIZE_ICON: Picture = picture!(32, 32, "properties/customize-start", Win98);
static IE4_DOCUMENTS_ICON: Picture = picture!(32, 32, "properties/documents", Win98);
static W2K_CUSTOMIZE_ICON: Picture = picture!(32, 32, "properties/customize-start", Win2000);
static W2K_CLEAR_ICON: Picture = picture!(32, 32, "properties/clear", Win2000);

/// The preview of the Taskbar Options page for `o`, in the frame `frame`. Windows draws the
/// desktop, the sample window and the taskbar (the taskbar last when it is always on top,
/// else the window over it), then the Start menu; a hidden taskbar becomes a 4px strip with
/// a dotted cyan outline where it would be.
fn paint_preview(fb: &mut Framebuffer, theme: &Theme, frame: Rect, o: TaskbarOptions) {
    let (era, c) = (theme.era, &theme.colors);
    let pics = match era {
        Era::Win95 => &W95_PREVIEW,
        _ if is_2000(era) => &W2K_PREVIEW,
        _ => &IE4_PREVIEW,
    };
    let inner = frame.inset(1, 1, 1, 1);
    let mut pic = Framebuffer::new(inner.w, inner.h, rgb(0x008080));
    // The pieces' places, from the inside top-left corner of the frame.
    let window = (212, 0);
    let taskbar = (2, 100);
    let start = (2, 0);
    let draw_taskbar = |pic: &mut Framebuffer| {
        if !o.auto_hide {
            let t = if o.show_clock { &pics.taskbar } else { &pics.taskbar_no_clock };
            t.paint(pic, taskbar.0, taskbar.1);
        }
    };
    if o.always_on_top {
        pics.window.paint(&mut pic, window.0, window.1);
        draw_taskbar(&mut pic);
    } else {
        draw_taskbar(&mut pic);
        pics.window.paint(&mut pic, window.0, window.1);
    }
    let menu = if o.small_icons { &pics.start_small } else { &pics.start_large };
    menu.paint(&mut pic, start.0, start.1);
    if o.auto_hide {
        let (x0, x1, y0) = (taskbar.0, taskbar.0 + 268, taskbar.1);
        let cyan = rgb(0x00FFFF);
        for x in (x0..=x1).step_by(2) {
            pic.set(x, y0, cyan);
        }
        for y in (y0 + 2..y0 + 25).step_by(2) {
            pic.set(x0, y, cyan);
            pic.set(x1, y, cyan);
        }
        // The hidden taskbar's top 4 rows: its raised edge (black even in Windows 2000), no
        // bottom.
        let y = y0 + 25;
        pic.fill(Rect::new(x0, y, 269, 4), c.face);
        pic.hline(x0, y, 268, c.highlight);
        pic.vline(x0, y + 1, 3, c.highlight);
        pic.vline(x1 - 1, y + 1, 3, c.shadow);
        pic.vline(x1, y, 4, rgb(0x000000));
    }
    // In 16 colors the pieces cut from the True Color captures take the look's rule (Windows 2000's
    // face D4D0C8 in them becomes silver, as its system color did; at 256 colors it keeps its face
    // and desktop, `colors256::area_pixel`).
    if theme.depth.reduced() {
        for p in &mut pic.pixels {
            *p = crate::colors256::area_pixel(theme, *p);
        }
    }
    fb.blit(&pic, inner.x, inner.y);
    fb.frame(frame, c.shadow, c.highlight);
}

/// A check box (13×13, Windows' sunken box with a white inside, gray while held down or
/// grayed out) at (x, y), with Windows 95's check mark.
pub(crate) fn check_box(fb: &mut Framebuffer, c: &Colors, x: i32, y: i32, checked: bool, pressed: bool, enabled: bool) {
    if c.luna {
        crate::luna_controls::check_box(fb, x, y, checked, pressed, enabled);
        return;
    }
    if c.aero {
        crate::aero_controls::check_box(fb, x, y, checked, pressed, enabled);
        return;
    }
    fb.frame(Rect::new(x, y, 13, 13), c.shadow, c.highlight);
    fb.frame(Rect::new(x + 1, y + 1, 11, 11), c.dark_shadow, c.light);
    fb.fill(Rect::new(x + 2, y + 2, 9, 9), if pressed || !enabled { c.face } else { rgb(0xFFFFFF) });
    if checked {
        let ink = if enabled { c.text } else { c.shadow };
        dialog::art(fb, CHECK_ART, x + 3, y + 3, |b| (b == b'#').then_some(ink));
    }
}


/// A group box: an etched frame with its label set into the top line (its access key, if any,
/// underlined while `keys`). Date/Time Properties' groups too.
pub(crate) fn group_box(fb: &mut Framebuffer, c: &Colors, font: &Font, r: Rect, label: &str, keys: bool) {
    if c.luna {
        crate::luna_controls::group_box(fb, font, r, label, keys);
        return;
    }
    if c.aero {
        crate::aero_controls::group_box(fb, font, r, label, keys);
        return;
    }
    fb.frame(r, c.shadow, c.highlight);
    fb.frame(r.inset(1, 1, 1, 1), c.highlight, c.shadow);
    let text_x = r.x + 9;
    fb.fill(Rect::new(text_x - 2, r.y, font.measure_label(label) + 4, 2), c.face);
    font.draw_label(fb, (text_x, r.y - 6), label, i32::MAX, c.text, keys);
}

/// A tab, drawn at `r`: raised, with Windows' cut-off top corners and no bottom edge.
pub(crate) fn tab(fb: &mut Framebuffer, c: &Colors, r: Rect) {
    if c.luna {
        // (the tab in front is the one given 2 taller than the row's: `page_frame` draws it after)
        crate::luna_controls::tab(fb, r, false);
        return;
    }
    if c.aero {
        crate::aero_controls::tab(fb, r, false, r.x <= TAB_X);
        return;
    }
    let (x, y, w, h) = (r.x, r.y, r.w, r.h);
    fb.fill(Rect::new(x + 1, y + 1, w - 2, h - 1), c.face);
    fb.hline(x + 2, y, w - 4, c.highlight);
    fb.set(x + 1, y + 1, c.highlight);
    fb.vline(x, y + 2, h - 2, c.highlight);
    fb.hline(x + 2, y + 1, w - 4, c.light);
    fb.vline(x + 1, y + 2, h - 2, c.light);
    fb.set(x + w - 2, y + 1, c.dark_shadow);
    fb.vline(x + w - 1, y + 2, h - 2, c.dark_shadow);
    fb.vline(x + w - 2, y + 2, h - 2, c.shadow);
}

/// The tab in front (given 2 taller and 2 wider each side than its place in the row): raised like
/// the others in the classic looks, XP's selected tab with its orange top under the XP style.
pub(crate) fn front_tab(fb: &mut Framebuffer, c: &Colors, r: Rect) {
    if c.luna {
        crate::luna_controls::tab(fb, r, true);
    } else if c.aero {
        crate::aero_controls::tab(fb, r, true, r.x <= TAB_X);
    } else {
        tab(fb, c, r);
    }
}

/// A property sheet's page frame over `r`: raised like a button in the classic looks; XP's tab pane
/// with its light body under the XP style (`luna_controls::page`).
pub(crate) fn page_frame(fb: &mut Framebuffer, c: &Colors, r: Rect) {
    if c.luna {
        crate::luna_controls::page(fb, r);
    } else if c.aero {
        crate::aero_controls::page(fb, r);
    } else {
        fb.frame(r, c.highlight, c.dark_shadow);
        fb.frame(r.inset(1, 1, 1, 1), c.light, c.shadow);
    }
}

/// A scroll bar button (16×16) with its 7×4 arrow, as Windows 2000's list shows it; pushed in
/// (PROVISIONAL): a flat shadow edge, the arrow 1px down-right.
pub(crate) fn scroll_arrow(fb: &mut Framebuffer, c: &Colors, r: Rect, up: bool, pressed: bool) {
    fb.fill(r, c.face);
    if pressed {
        fb.frame(r, c.shadow, c.shadow);
    } else {
        fb.frame(r, c.light, c.dark_shadow);
        fb.frame(r.inset(1, 1, 1, 1), c.highlight, c.shadow);
    }
    let s = i32::from(pressed);
    for row in 0..4 {
        let w = if up { 2 * row + 1 } else { 7 - 2 * row };
        fb.hline(r.x + 7 - w / 2 + s, r.y + 6 + row + s, w, c.text);
    }
}

/// Paints the whole window filling the framebuffer (`layout`'s size).
pub fn paint(fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts, p: &Properties, l: &PropertiesLayout) {
    let c = &theme.colors;
    let font = fonts.regular;
    let keys = p.show_keys;
    let era = p.era;
    let held = |part: Part| p.pressed == Some(part);
    let buttons = TitleButtons {
        help: l.rect(Part::TitleHelp).map(|r| (r, held(Part::TitleHelp))),
        close: l.rect(Part::TitleClose).map(|r| (r, held(Part::TitleClose))),
    };
    dialog::window_frame(fb, theme, fonts, era, l.title, &buttons);

    // The tabs not chosen, the page's frame (raised like a button), then the chosen tab over
    // the frame's top line, so that it runs into the page.
    let tab_text = |fb: &mut Framebuffer, i: usize, top: i32| {
        font.draw(fb, l.tabs[i].x + TAB_PAD, top + 3, page_title(era, p.sheet.pages()[i]), c.text);
    };
    for (i, &t) in l.tabs.iter().enumerate() {
        if i != p.page {
            tab(fb, c, t);
            tab_text(fb, i, t.y);
        }
    }
    page_frame(fb, c, l.page);
    if let Some(&t) = l.tabs.get(p.page) {
        let drawn = Rect::new(t.x - 2, t.y - 2, t.w + 4, t.h + 3);
        front_tab(fb, c, drawn);
        tab_text(fb, p.page, drawn.y);
        if p.focus == Part::Tab(p.page) && keys {
            // Windows 2000's focused tab: the dots run 1px inside its usual place.
            dialog::focus_dots(fb, t.inset(1, 1, 1, 1), (0, 0), c.text);
        }
    }

    let check = |fb: &mut Framebuffer, part: Part, x: i32, y: i32| {
        let Part::Check(ch) = part else { return };
        let enabled = p.enabled(part);
        let area = l.rect(part).filter(|_| c.aero);
        crate::aero_controls::lit_by(area, (x, y), || check_box(fb, c, x, y, p.is_checked(ch) && enabled, held(part), enabled));
        let label = check_label(ch);
        let tx = x + CHECK_TEXT_X + dialog::label_dx(c);
        if enabled {
            font.draw_label(fb, (tx, y), label, i32::MAX, c.text, keys);
        } else if c.aero {
            font.draw_label(fb, (tx, y), label, i32::MAX, crate::aero_controls::DISABLED_TEXT, keys);
        } else {
            font.draw_label(fb, (tx + 1, y + 1), label, i32::MAX, c.etch, keys);
            font.draw_label(fb, (tx, y), label, i32::MAX, c.shadow, keys);
        }
        if p.focus == part && keys {
            let w = font.measure_label(label);
            if c.aero {
                // Windows 7's: 2 taller than the letters (measured), XOR dots.
                crate::aero_controls::focus(fb, Rect::new(tx - 1, y - 1, w + 2, font.height + 2));
            } else {
                dialog::focus_dots(fb, Rect::new(tx - 1, y - 1, w + 2, font.height + 3), (x, y - 1), c.text);
            }
        }
    };
    let option = |fb: &mut Framebuffer, part: Part, on: bool, x: i32, y: i32| {
        let area = l.rect(part).filter(|_| c.aero);
        let drawn = crate::aero_controls::lit_by(area, (x, y + 2), || dialog::luna_option(fb, c, x, y + 2, on, held(part), p.enabled(part)));
        let rows: &[&str] = if drawn {
            &[]
        } else if on {
            OPTION_ON
        } else {
            OPTION_OFF
        };
        dialog::art(fb, rows, x, y + 2, |b| match b {
            b'g' => Some(c.shadow),
            b'#' => Some(c.dark_shadow),
            b'W' => Some(if held(part) { c.face } else { c.highlight }),
            b'l' => Some(c.light),
            _ => None,
        });
        let label = label_of(era, part).unwrap_or_default();
        let (tx, ty) = (x + 17 + dialog::label_dx(c), y + 2);
        if p.enabled(part) {
            font.draw_label(fb, (tx, ty), &label, i32::MAX, c.text, keys);
        } else if c.aero {
            font.draw_label(fb, (tx, ty), &label, i32::MAX, crate::aero_controls::DISABLED_TEXT, keys);
        } else {
            // Greyed (the colors under Windows XP: brief 112's review), etched as the lists' labels.
            font.draw_label(fb, (tx + 1, ty + 1), &label, i32::MAX, c.etch, keys);
            font.draw_label(fb, (tx, ty), &label, i32::MAX, c.shadow, keys);
        }
        if p.focus == part && keys {
            let w = font.measure_label(&label);
            if c.aero {
                crate::aero_controls::focus(fb, Rect::new(tx - 1, ty - 1, w + 2, font.height + 2));
            } else {
                dialog::focus_dots(fb, Rect::new(tx - 1, ty - 1, w + 2, font.height + 3), (x, y), c.text);
            }
        }
    };
    let framed = p.default_button();
    let button = |fb: &mut Framebuffer, part: Part| {
        if let Some(r) = l.rect(part) {
            let focused = p.focus == part && keys;
            let label = match part {
                Part::AddIso(i) if p.iso_ready.get(i).copied().unwrap_or(false) => "&Replace ISO...",
                _ => button_label(era, part),
            };
            dialog::push_button(fb, theme, font, r, label, framed == part, held(part), focused, p.enabled(part), keys);
        }
    };
    let lines = |fb: &mut Framebuffer, x: i32, y: i32, text: &[&str]| {
        for (i, line) in text.iter().enumerate() {
            font.draw(fb, x, y + 13 * i as i32, line, c.text);
        }
    };

    match p.current_page() {
        Page::TaskbarOptions => {
            paint_preview(fb, theme, PREVIEW, p.values.options);
            for (ch, x, y) in option_checks(era, p.xp()) {
                check(fb, Part::Check(ch), x, y);
            }
            button(fb, Part::Customize);
        }
        Page::StartMenuPrograms if is_2000(era) => {
            group_box(fb, c, font, ADVANCED_GROUP, "Customize Start menu", false);
            W2K_CUSTOMIZE_ICON.paint(fb, 42, 79);
            lines(fb, 85, 79, &["You can customize your", "Start menu by adding or", "removing items from it."]);
            W2K_CLEAR_ICON.paint(fb, 42, 186);
            lines(
                fb,
                87,
                186,
                &["To remove records of", "recently accessed", "documents, programs, and", "Web sites,  click Clear."],
            );
            for (part, _) in ADVANCED_BUTTONS {
                button(fb, part);
            }
            paint_settings_list(fb, c, font, p, keys);
        }
        Page::StartMenuPrograms => {
            group_box(fb, c, font, CUSTOMIZE_GROUP, "Customize Start menu", false);
            IE4_CUSTOMIZE_ICON.paint(fb, 43, 92);
            lines(fb, 91, 92, &["You can customize your Start menu by", "adding or removing items from it."]);
            group_box(fb, c, font, DOCUMENTS_GROUP, "Documents menu", false);
            IE4_DOCUMENTS_ICON.paint(fb, 43, 238);
            lines(
                fb,
                91,
                227,
                &[
                    "Click the Clear button to remove the",
                    "contents of the Documents menu and",
                    "other personal history lists.",
                ],
            );
            for (part, _) in PAGE_BUTTONS {
                button(fb, part);
            }
        }
        Page::Bevel95 => {
            group_box(fb, c, font, STARTUP_GROUP, "Startup", false);
            check(fb, Part::Check(Check::StartWithWindows), STARTUP_CHECK.0, STARTUP_CHECK.1);
            group_box(fb, c, font, CLOCK_GROUP, "Clock", false);
            let [first, second] = clock_lines(p.values.clock_offset);
            lines(fb, 36, CLOCK_BUTTON_Y - 1, &[&first, &second]);
            button(fb, Part::UsePcTime);
            group_box(fb, c, font, UPDATES_GROUP, "New versions", false);
            check(fb, Part::Check(Check::UpdateCheck), UPDATES_CHECK.0, UPDATES_CHECK.1);
            group_box(fb, c, font, POINTERS_GROUP, "Mouse pointers", false);
            check(fb, Part::Check(Check::Pointers), POINTERS_CHECK.0, POINTERS_CHECK.1);
            let notes = p.values.pointers.notes();
            lines(fb, 36, pointers_note_y(notes.len()), notes);
            if p.values.portable {
                group_box(fb, c, font, SHORTCUTS_GROUP, "Desktop shortcuts", false);
                check(fb, Part::Check(Check::DesktopShortcuts), SHORTCUTS_CHECK.0, SHORTCUTS_CHECK.1);
            }
        }
        Page::Theme => {
            let g = theme_form(p);
            // A list with its label before it on the field's text line, both grey while it cannot
            // be used.
            let labelled = |fb: &mut Framebuffer, list: Part, field: Rect| {
                let enabled = p.enabled(list);
                let label = label_of(era, list).unwrap_or_default();
                let at = (SIZE_LABEL_X, field.y + 4);
                if enabled {
                    font.draw_label(fb, at, &label, i32::MAX, c.text, keys);
                } else if c.aero {
                    font.draw_label(fb, at, &label, i32::MAX, crate::aero_controls::DISABLED_TEXT, keys);
                } else {
                    font.draw_label(fb, (at.0 + 1, at.1 + 1), &label, i32::MAX, c.etch, keys);
                    font.draw_label(fb, at, &label, i32::MAX, c.shadow, keys);
                }
                paint_list_field(fb, theme, font, p, list, field, enabled, keys);
            };
            group_box(fb, c, font, g.look_group, "Look", false);
            labelled(fb, Part::LookList, g.look_field);
            // Brief 112: one plain line under the looks, while XP, Vista and 7 are first versions.
            lines(fb, g.note_x, g.note_y, g.note);
            group_box(fb, c, font, g.size_group, "Size", false);
            for (list, field) in [(Part::SizeList, g.size_field), (Part::WayList, g.way_field)] {
                labelled(fb, list, field);
            }
            check(fb, Part::Check(Check::QuarterSizes), g.quarters_check.0, g.quarters_check.1);
            // The XP and 7 styles' own options (brief 123), only under the style.
            if p.xp() {
                group_box(fb, c, font, Rect::new(24, g.style_y, 296, XP_GROUP_H), "Windows XP above size 1", false);
                for (up, x) in [(false, XP_DRAWN_X[0]), (true, XP_DRAWN_X[1])] {
                    option(fb, Part::XpDrawn(up), p.values.xp_upscaled == up, x, g.style_y + 16);
                }
                lines(fb, 36, g.style_y + 37, &[XP_UPSCALED_NOTE]);
            } else if p.seven_like() {
                let name = if p.seven() { "Windows 7" } else { "Windows Vista" };
                group_box(fb, c, font, Rect::new(24, g.style_y, 296, SEVEN_GROUP_H), name, false);
                check(fb, Part::Check(Check::Aero), 36, g.style_y + AERO_CHECK_DY);
                labelled(fb, Part::AeroList, aero_field(g));
                check(fb, Part::Check(Check::Transparency), TRANSPARENCY_X, g.style_y + AERO_FIELD_DY + 4);
                if p.seven() {
                    check(fb, Part::Check(Check::ThickLines), 36, g.style_y + THICK_DY);
                }
            }
            group_box(fb, c, font, Rect::new(24, 320, 296, 40), "Sounds", false);
            check(fb, Part::Check(Check::HostSounds), 36, 337);
        }        Page::OwnTaskbar => {
            group_box(fb, c, font, KEY_GROUP, "Windows key", false);
            for (key, x, y) in KEY_ROWS {
                option(fb, Part::WinKey(key), p.values.windows_key == key, x, y);
            }
            check(fb, Part::Check(Check::WinE), WIN_E_CHECK.0, WIN_E_CHECK.1);
            lines(fb, WIN_E_CHECK.0 + 17, WIN_E_CHECK.1 + 22, &[WIN_E_TEXT]);
            group_box(fb, c, font, BUTTONS_GROUP, "Buttons", false);
            check(fb, Part::Check(Check::Group), GROUP_CHECK.0, GROUP_CHECK.1);
            lines(fb, 36, GROUP_CHECK.1 + 22, &[GROUP_TEXT]);
            check(fb, Part::Check(Check::QuickLaunch), QUICK_LAUNCH_CHECK.0, QUICK_LAUNCH_CHECK.1);
            group_box(fb, c, font, SEARCH_GROUP, "Quick Search", false);
            check(fb, Part::Check(Check::QuickSearchAll), SEARCH_CHECK.0, SEARCH_CHECK.1);
            group_box(fb, c, font, BATTERY_GROUP, "Notification area", false);
            check(fb, Part::Check(Check::BatteryPercent), BATTERY_CHECK.0, BATTERY_CHECK.1);
            button(fb, Part::NotifyIcons);
        }
        Page::Desktop => {
            group_box(fb, c, font, DESKTOP_GROUP, "Desktop", false);
            check(fb, Part::Check(Check::Desktop), DESKTOP_CHECK.0, DESKTOP_CHECK.1);
            lines(fb, 36, DESKTOP_CHECK.1 + 22, &DESKTOP_TEXT);
            group_box(fb, c, font, DISPLAY_GROUP, "Properties", false);
            check(fb, Part::Check(Check::WindowsDisplay), DISPLAY_CHECK.0, DISPLAY_CHECK.1);
            lines(fb, 36, DISPLAY_CHECK.1 + 22, &[DISPLAY_TEXT]);
            group_box(fb, c, font, LINES_GROUP, "Monitor Lines", false);
            for (strength, x) in LINES_ROWS {
                option(fb, Part::Lines(strength), p.values.monitor_lines == strength, x, LINES_ROW_Y);
            }
            lines(fb, 36, LINES_ROW_Y + 22, &[LINES_TEXT]);
            if p.has_desktop_icons_button() {
                button(fb, Part::DesktopIcons);
            }
        }
        Page::Programs => {
            group_box(fb, c, font, PROGRAMS_GROUP, "The Programs menu shows", false);
            for (shown, x, y) in SHOWN_ROWS {
                option(fb, Part::Shown(shown), p.values.programs == shown, x, y);
            }
            paint_program_list(fb, theme, font, p);
        }
        Page::Folders => {
            group_box(fb, c, font, TABS_GROUP, "Tabs in folder windows", false);
            for (list, field) in [(Part::TabsList, TABS_FIELD), (Part::TabsCloseList, TABS_CLOSE_FIELD)] {
                let enabled = p.enabled(list);
                let label = label_of(era, list).unwrap_or_default();
                let at = (TABS_LABEL_X, field.y + 4);
                if enabled {
                    font.draw_label(fb, at, &label, i32::MAX, c.text, keys);
                } else {
                    font.draw_label(fb, (at.0 + 1, at.1 + 1), &label, i32::MAX, c.etch, keys);
                    font.draw_label(fb, at, &label, i32::MAX, c.shadow, keys);
                }
                paint_list_field(fb, theme, font, p, list, field, enabled, keys);
            }
            lines(fb, 36, TABS_CLOSE_FIELD.bottom() + 9, &TABS_TEXT);
        }
        Page::Isos => {
            group_box(fb, c, font, ISOS_GROUP, crate::iso_request::ADD_ISOS_LABEL, false);
            lines(fb, 36, 84, &ISOS_TEXT);
            for (i, era) in crate::iso_request::ERAS.iter().enumerate() {
                let y = ISO_ROW_Y + i as i32 * ISO_ROW_H;
                font.draw(fb, 36, y, crate::iso_request::era_title(*era), c.text);
                let state = if p.iso_ready[i] { "pack ready — faithful" } else { "no pack yet — reduced" };
                font.draw(fb, 36, y + 13, state, c.text);
                button(fb, Part::AddIso(i));
            }
        }
    }
    for (part, _) in BUTTONS {
        button(fb, part);
    }
    // An open drop-down list, over everything (as Shut Down's in Windows 2000: a 1px frame,
    // white rows of 13px, the highlighted one in the menu's highlight).
    if matches!(p.current_page(), Page::Theme | Page::Folders)
        && let Some((list, hover)) = p.drop
        && let Some(frame) = drop_frame(font, p, list)
    {
        if c.aero {
            let choices = p.choices(list);
            crate::aero_controls::open_list(fb, font, frame, &choices.iter().map(String::as_str).collect::<Vec<&str>>(), hover);
            return;
        }
        fb.fill(frame, rgb(0xFFFFFF));
        fb.frame(frame, c.text, c.text);
        for (i, label) in p.choices(list).iter().enumerate() {
            let row = Rect::new(frame.x + 1, frame.y + 1 + DROP_ROW_H * i as i32, frame.w - 2, DROP_ROW_H);
            let color = if i == hover {
                fb.fill(row, c.menu_highlight);
                c.menu_highlight_text
            } else {
                c.text
            };
            font.draw(fb, row.x + 2, row.y, label, color);
        }
    }
}

/// A drop-down list's field (as Shut Down's in Windows 2000): the sunken field, what is chosen,
/// highlighted while it has the focus and is closed, and the button with its arrow. Not usable:
/// the face color inside and the text grayed (PROVISIONAL: not measured).
#[allow(clippy::too_many_arguments)]
fn paint_list_field(fb: &mut Framebuffer, theme: &Theme, font: &Font, p: &Properties, list: Part, r: Rect, enabled: bool, keys: bool) {
    let c = &theme.colors;
    if c.aero {
        // Windows 7's drop-down list: the read-only box, the chosen entry black (6D6D6D grayed),
        // on 3399FF while it has the focus and is closed (PROVISIONAL: as the classic field).
        let field = crate::aero_controls::drop_list(fb, r, Rect::new(r.right() - 18, r.y + 2, 16, r.h - 4), p.pressed == Some(list), enabled);
        let item = Rect::new(field.x + 1, field.y + 1, field.w - 2 - 16, field.h - 2);
        let focused = enabled && p.focus == list && p.drop.is_none();
        if focused {
            fb.fill(item, c.menu_highlight);
        }
        let color = if !enabled { crate::aero_controls::DISABLED_TEXT } else if focused { c.menu_highlight_text } else { c.text };
        font.draw(fb, item.x + 1, item.y + 1, &p.list_text(list), color);
        if focused && keys {
            dialog::invert_dots(fb, theme, item);
        }
        return;
    }
    if c.luna && !enabled {
        // XP's own grayed drop-down list (as XP's Display Properties' Position field measured): Luna's
        // field EBEBE4 inside its 7F9DB9 line, the words A1A192, the drop button's disabled picture.
        let field = crate::luna_controls::field(fb, r, false);
        let item = Rect::new(field.x + 1, field.y + 1, field.w - 2 - 16, field.h - 2);
        font.draw(fb, item.x + 1, item.y + 1, &p.list_text(list), crate::luna_controls::DISABLED_TEXT);
        crate::luna_controls::combo_button(fb, Rect::new(field.right() - 16, field.y, 16, field.h), false, false);
        return;
    }
    let field = dialog::well(fb, r, c);
    let item = Rect::new(field.x + 1, field.y + 1, field.w - 2 - 16, field.h - 2);
    let text = p.list_text(list);
    if !enabled {
        fb.fill(field, c.face);
        font.draw(fb, item.x + 2, item.y + 2, &text, c.etch);
        font.draw(fb, item.x + 1, item.y + 1, &text, c.shadow);
    } else {
        let focused = p.focus == list && p.drop.is_none();
        let color = if focused {
            fb.fill(item, c.menu_highlight);
            c.menu_highlight_text
        } else {
            c.text
        };
        font.draw(fb, item.x + 1, item.y + 1, &text, color);
        if focused && keys {
            dialog::invert_dots(fb, theme, item);
        }
    }
    dialog::drop_down(fb, Rect::new(field.right() - 16, field.y, 16, field.h), c, p.pressed == Some(list));
}

/// A list's sunken 2-pixel edge; under the 7 style Windows 7's list border (ListView's 828790) with
/// a white line inside it.
fn sunken(fb: &mut Framebuffer, c: &Colors, r: Rect) {
    if c.aero {
        fb.frame(r, rgb(0x828790), rgb(0x828790));
        fb.frame(r.inset(1, 1, 1, 1), rgb(0xFFFFFF), rgb(0xFFFFFF));
    } else {
        fb.frame(r, c.shadow, c.highlight);
        fb.frame(r.inset(1, 1, 1, 1), c.dark_shadow, c.light);
    }
}

/// Windows 2000's Start Menu Settings: the label, a sunken white list of check box rows, and
/// its scroll bar. The selected row is highlighted while the list has the focus.
fn paint_settings_list(fb: &mut Framebuffer, c: &Colors, font: &Font, p: &Properties, keys: bool) {
    font.draw_label(fb, (24, 256), LIST_LABEL, i32::MAX, c.text, keys);
    sunken(fb, c, LIST);
    let inside = list_inside();
    let mut rows = Framebuffer::new(inside.w - 16, inside.h, rgb(0xFFFFFF));
    let focused = p.focus == Part::List;
    for (i, &s) in SETTINGS.iter().enumerate() {
        let r = list_row_rect(i, p.list_top);
        let y = r.y - inside.y;
        if y + LIST_ROW_H <= 0 || y >= inside.h {
            continue;
        }
        let ink = if s.supported() { c.text } else { c.shadow };
        tree::flat_box(&mut rows, 2, y + 2, p.is_on(s), ink, rgb(0xFFFFFF));
        let text_w = font.measure(s.label());
        let mut color = ink;
        if focused && i == p.list_sel {
            // PROVISIONAL: the selection as Windows 2000's list views draw it.
            rows.fill(Rect::new(20, y, text_w + 3, LIST_ROW_H), c.menu_highlight);
            color = c.menu_highlight_text;
            if keys {
                dialog::focus_dots(&mut rows, Rect::new(20, y, text_w + 3, LIST_ROW_H), (20, y), c.menu_highlight_text);
            }
        }
        font.draw(&mut rows, 21, y + 1, s.label(), color);
    }
    fb.blit(&rows, inside.x, inside.y);
    let held = |part: Part| p.pressed == Some(part);
    settings_scroll().paint(fb, c, p.list_top, held(Part::ScrollUp), held(Part::ScrollDown));
}

/// Bevel95 Settings' list of programs: a sunken white tree (`tree::paint_row`: lines, the
/// folders' plus and minus boxes, each row's check box, picture and name) and its scroll bar.
/// The selected row's name is highlighted while the list has the focus.
fn paint_program_list(fb: &mut Framebuffer, theme: &Theme, font: &Font, p: &Properties) {
    let c = &theme.colors;
    sunken(fb, c, PROGRAMS_LIST);
    let (inside, list, w) = (programs_inside(), &p.programs, program_rows_width(p));
    let mut rows = Framebuffer::new(w, inside.h, rgb(0xFFFFFF));
    let (style, focused) = (TreeStyle::of(p.era), p.focus == Part::Programs);
    let folder = crate::icons::tree_group(p.era);
    if !list.loaded {
        font.draw(&mut rows, 4, 2, PROGRAMS_WAIT, c.shadow);
    }
    let screen = (p.screen.0 + inside.x, p.screen.1 + inside.y);
    for (at, &i) in p.program_rows().iter().enumerate().skip(list.top).take(PROGRAM_PAGE) {
        let row = &list.rows[i];
        let tree_row = TreeRow {
            depth: row.depth,
            open: (row.kind != RowKind::Item).then_some(row.open),
            last: programs::lasts(&list.rows, i),
            tick: Some(p.row_tick(i)),
            // "Programs" and its folders have the picture they have in the Start menu's
            // cascades and in Windows' own tree of them.
            icon: if row.kind == RowKind::Item { row.icon.as_ref() } else { Some(&folder) },
            label: &row.name,
            selected: focused && i == list.sel,
            focused,
        };
        tree::paint_row(&mut rows, theme, font, style, &tree_row, (at - list.top) as i32 * tree::ROW_H, w, screen);
    }
    fb.blit(&rows, inside.x, inside.y);
    if let Some(scroll) = programs_scroll(p) {
        let held = |part: Part| p.pressed == Some(part);
        scroll.paint(fb, c, list.top, held(Part::ScrollUp), held(Part::ScrollDown));
    }
}

/// Taskbar Properties or Bevel95 Settings as a window of the control kit (`kit::Form`).
#[derive(Clone, Debug)]
pub struct PropertiesWindow {
    pub props: Properties,
    pub layout: PropertiesLayout,
    /// Under the 7 style, set by the window's host with the 7 look (`theme::WIN7_DIALOGS`):
    /// Windows 7's frame goes round the sheet over this glass (`aero_controls::frame`). The
    /// classic picture's client then sits `aero_controls::OFFSET` further in; `layout` stays the
    /// classic one and points are moved in and out of it here.
    pub seven: Option<crate::aero_controls::Glass>,
    /// Under the 7 style, its controls' fades (`aero_motion`): the host starts the clock
    /// (`Motion::started`) and paints again while `animating`.
    pub motion: std::cell::RefCell<crate::aero_motion::Motion>,
    /// Windows 7's frame as last painted, and what it was painted for (its glass and the X's
    /// state): a fade paints the frame again only when one of those changed.
    frame: std::cell::RefCell<Option<(crate::aero_controls::Glass, i32, Framebuffer)>>,
    /// The host's pulse step is due: only the default button is painted again (`take_dirty`).
    pub pulse_due: bool,
}

impl PropertiesWindow {
    pub fn new(props: Properties, fonts: &Fonts) -> PropertiesWindow {
        let layout = layout(&props, fonts);
        PropertiesWindow { props, layout, seven: None, motion: Default::default(), frame: Default::default(), pulse_due: false }
    }

    /// Whether a control is fading (the host paints again a frame later).
    pub fn animating(&self) -> bool {
        self.seven.is_some() && self.motion.borrow().busy()
    }

    /// Where the default button pulses (the window in front), in the form's pixels: the host
    /// paints only that again, a few times a second (`pulse_due`).
    pub fn pulse_at(&self) -> Option<Rect> {
        let (dx, dy) = self.shift();
        self.motion.borrow().pulse_at().filter(|_| self.seven.is_some()).map(|r| Rect::new(r.x + dx, r.y + dy, r.w, r.h))
    }

    /// How far the classic picture is moved in the window.
    fn shift(&self) -> (i32, i32) {
        if self.seven.is_some() { crate::aero_controls::OFFSET } else { (0, 0) }
    }

    /// A point of the window in the classic picture.
    fn classic(&self, x: i32, y: i32) -> (i32, i32) {
        let (dx, dy) = self.shift();
        (x - dx, y - dy)
    }

    /// What of row `i` of the list of programs is at `x` (in the window). Everything right of
    /// the check box counts as the row's picture and name: a click there selects the row (in
    /// Windows' trees only a click on the name itself does; here the names are short and the
    /// rows many).
    fn program_zone(&self, i: usize, x: i32) -> Zone {
        let (Some(r), Some(row)) = (self.layout.rect(Part::ProgramRow(i)), self.props.programs.rows.get(i)) else {
            return Zone::Blank;
        };
        tree::zone(TreeStyle::of(self.props.era), row.depth, row.kind != RowKind::Item, true, r.w, x - r.x)
    }

    /// Ctrl+Tab and the like: the next or the previous page (the focus on the tabs stays there).
    fn page_step(&mut self, forward: bool) {
        let p = &mut self.props;
        let n = p.sheet.pages().len();
        let on_tabs = matches!(p.focus, Part::Tab(_));
        let next = if forward { (p.page + 1) % n } else { (p.page + n - 1) % n };
        p.show_page(next);
        if on_tabs {
            p.focus = Part::Tab(next);
        }
    }
}

impl kit::Form for PropertiesWindow {
    type Part = Part;

    fn title(&self) -> &str {
        self.layout.title
    }
    fn size(&self) -> (i32, i32) {
        let classic = (self.layout.width, self.layout.height);
        if self.seven.is_some() { crate::aero_controls::outer(classic) } else { classic }
    }
    fn title_rows(&self) -> std::ops::Range<i32> {
        if self.seven.is_some() { 0..crate::aero_controls::TOP } else { kit::TITLE_ROWS }
    }
    fn layout(&mut self, fonts: &Fonts) {
        self.layout = layout(&self.props, fonts);
    }
    fn paint(&self, fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts) {
        let Some(glass) = &self.seven else {
            paint(fb, theme, fonts, &self.props, &self.layout);
            return;
        };
        // The classic picture, the pointer moved into it, its client laid in Windows 7's frame.
        let (dx, dy) = self.shift();
        let mut classic = Framebuffer::new(self.layout.width, self.layout.height, 0);
        let hot = crate::luna_controls::hot().map(|(x, y)| (x - dx, y - dy));
        let held = |part: Part| self.props.pressed == Some(part);
        let close = crate::aero_controls::close_button_era(fb.width, glass.basic, glass.era);
        // The X's look: normal, hot, held (the frame's only part that follows the pointer).
        let x = if crate::luna_controls::is_hot(close) { 1 + i32::from(held(Part::TitleClose)) } else { 0 };
        let mut paint_all = || {
            crate::luna_controls::with_hot(hot, || paint(&mut classic, theme, fonts, &self.props, &self.layout));
            let mut kept = self.frame.borrow_mut();
            match kept.as_ref() {
                Some((g, kx, framed)) if g == glass && *kx == x && (framed.width, framed.height) == (fb.width, fb.height) => fb.blit(framed, 0, 0),
                _ => {
                    crate::aero_controls::frame(fb, glass, self.layout.title, (close, held(Part::TitleClose)));
                    crate::aero_controls::sheet_icon(fb, glass);
                    // While the X fades the frame is painted again at each frame (-1 matches no X).
                    let settled = if crate::aero_motion::is_fading("caption close") { -1 } else { x };
                    *kept = Some((glass.clone(), settled, fb.clone()));
                }
            }
        };
        {
            let mut motion = self.motion.borrow_mut();
            match motion.since.map(|t| t.elapsed().as_millis() as u64) {
                Some(now) => crate::aero_motion::with_motion(&mut motion, now, self.props.page as u64, glass.active, paint_all),
                None => paint_all(),
            }
        }
        // The client over it (the frame leaves the client as it was).
        let inside = crate::aero_controls::client(fb.width, fb.height);
        for y in inside.y..inside.bottom() {
            for x in inside.x..inside.right() {
                fb.set(x, y, classic.get(x - dx, y - dy));
            }
        }
    }
    fn set_screen(&mut self, x: i32, y: i32) {
        self.props.screen = (x, y);
    }
    fn take_dirty(&mut self) -> Option<Vec<Rect>> {
        if !std::mem::take(&mut self.pulse_due) {
            return None;
        }
        self.pulse_at().map(|r| vec![r])
    }
    /// Windows 7's Aero frame: its round corners show what is behind the window.
    fn cut_rows(&self) -> Vec<(i32, i32, i32)> {
        match &self.seven {
            Some(g) if !g.basic => {
                let (w, h) = self.size();
                crate::seven::flyout::cut_rows(crate::seven::Dpi::P100, w, h)
            }
            _ => Vec::new(),
        }
    }
    /// The second press of a double-click on a folder's picture or name in the list of
    /// programs: its rows show or are put away, as in Windows' trees. Anywhere else it is one
    /// more press.
    fn double_click(&mut self, x: i32, y: i32) -> Option<Vec<Effect<Part>>> {
        let (x, y) = self.classic(x, y);
        let Some(Part::ProgramRow(i)) = self.layout.hit(x, y) else { return None };
        if self.program_zone(i, x) != Zone::Item {
            return None;
        }
        let p = &mut self.props;
        let open = p.programs.rows.get(i).filter(|row| row.kind != RowKind::Item)?.open;
        (p.focus, p.programs.sel) = (Part::Programs, i);
        p.open_program(i, !open);
        Some(Vec::new())
    }

    fn hit(&self, x: i32, y: i32) -> Option<Part> {
        if let Some(glass) = &self.seven {
            if crate::aero_controls::close_button_era(self.size().0, glass.basic, glass.era).contains(x, y) {
                return Some(Part::TitleClose);
            }
            if glass.era == crate::aero_frame::Era::Vista
                && !glass.basic
                && crate::aero_controls::help_button(self.size().0).contains(x, y)
            {
                return Some(Part::TitleHelp);
            }
            if y < crate::aero_controls::TOP {
                return None;
            }
        }
        let (x, y) = self.classic(x, y);
        self.layout.hit(x, y)
    }
    fn rect(&self, part: Part) -> Option<Rect> {
        if let Some(glass) = &self.seven {
            match part {
                // Windows 7's sheet has no "?"; Vista's does, beside the X.
                Part::TitleHelp => {
                    return (glass.era == crate::aero_frame::Era::Vista && !glass.basic)
                        .then(|| crate::aero_controls::help_button(self.size().0));
                }
                Part::TitleClose => {
                    return Some(crate::aero_controls::close_button_era(self.size().0, glass.basic, glass.era));
                }
                _ => {}
            }
        }
        let (dx, dy) = self.shift();
        self.layout.rect(part).map(|r| Rect::new(r.x + dx, r.y + dy, r.w, r.h))
    }
    fn enabled(&self, part: Part) -> bool {
        self.props.enabled(part)
    }
    fn focus(&self) -> Part {
        self.props.focus
    }
    fn set_focus(&mut self, part: Part) {
        self.props.focus = part;
        self.props.drop = None;
    }
    fn tab_stops(&self) -> Vec<Part> {
        self.props.tab_stops()
    }
    fn set_pressed(&mut self, part: Option<Part>) {
        self.props.pressed = part;
    }
    fn show_keys(&mut self) {
        self.props.show_keys = true;
    }
    fn enter(&self) -> Part {
        self.props.default_button()
    }
    fn escape(&self) -> Part {
        Part::Cancel
    }

    fn key(&mut self, key: Key, mods: Mods) -> Option<Vec<Effect<Part>>> {
        let p = &mut self.props;
        let (list, programs) = (p.focus == Part::List, p.focus == Part::Programs);
        let options = p.focus.is_option();
        let drop_list = is_list(p.focus).then_some(p.focus);
        match key {
            // A drop-down list: Enter takes the highlighted entry and Esc leaves the choice as it
            // was (both only close the open list), F4 opens and closes it, the arrows step.
            Key::Enter if p.drop.is_some() => {
                if let Some((list, hover)) = p.drop.take() {
                    p.choose_entry(list, hover);
                }
            }
            Key::Escape if p.drop.is_some() => p.drop = None,
            Key::F4 if drop_list.is_some() => p.toggle_list(p.focus),
            Key::Up | Key::Down | Key::Left | Key::Right if drop_list.is_some() => {
                let open = p.drop.is_some();
                if !open || matches!(key, Key::Up | Key::Down) {
                    p.step_list(p.focus, matches!(key, Key::Down | Key::Right));
                }
            }
            Key::Home | Key::End if drop_list.is_some() => {
                let n = p.choices(p.focus).len();
                let at = if key == Key::End { n.saturating_sub(1) } else { 0 };
                match p.drop.as_mut() {
                    Some((_, hover)) => *hover = at,
                    None => {
                        p.choose_entry(p.focus, at);
                    }
                }
            }
            Key::Tab if mods.ctrl => self.page_step(!mods.shift),
            Key::PageUp | Key::PageDown if mods.ctrl => self.page_step(key == Key::PageDown),
            Key::Left | Key::Right if matches!(p.focus, Part::Tab(_)) => self.page_step(key == Key::Right),
            Key::Up | Key::Down | Key::Left | Key::Right if options => {
                if let Some(next) = p.arrow(p.focus, matches!(key, Key::Down | Key::Right)) {
                    p.focus = next;
                    p.choose(next);
                }
            }
            Key::Up | Key::Down if list => p.move_selection(if key == Key::Down { 1 } else { -1 }),
            Key::PageUp | Key::PageDown if list => p.move_selection(if key == Key::PageDown { 4 } else { -4 }),
            Key::Home | Key::End if list => {
                let all = SETTINGS.len() as i32;
                p.move_selection(if key == Key::End { all } else { -all });
            }
            Key::Up | Key::Down if programs => p.move_program(if key == Key::Down { 1 } else { -1 }),
            Key::Left | Key::Right if programs => p.step_program(key == Key::Right),
            Key::PageUp | Key::PageDown if programs => {
                let page = PROGRAM_PAGE as i32 - 1;
                p.move_program(if key == Key::PageDown { page } else { -page });
            }
            Key::Home | Key::End if programs => {
                let all = p.programs.rows.len() as i32;
                p.move_program(if key == Key::End { all } else { -all });
            }
            _ => return None,
        }
        Some(Vec::new())
    }
    /// No text fields here: a letter is an access key, with or without Alt. In the list of
    /// programs it goes to the next program of that letter instead, as in Windows' lists.
    fn typed(&mut self, ch: char) -> Vec<Effect<Part>> {
        let p = &mut self.props;
        if p.focus == Part::Programs {
            // "+" opens the selected folder, "-" closes it, "*" opens it with every folder in
            // it, as in Windows' trees.
            match ch {
                '+' => p.open_program(p.programs.sel, true),
                '-' => p.open_program(p.programs.sel, false),
                '*' => p.open_all_programs(),
                letter if letter.is_alphanumeric() => {
                    p.show_keys = true;
                    p.find_program(letter);
                }
                _ => {}
            }
            return Vec::new();
        }
        if !ch.is_alphanumeric() {
            return Vec::new();
        }
        p.show_keys = true;
        // In a drop-down list a letter or a digit goes to the next entry that starts with it.
        if is_list(p.focus) {
            let list = p.focus;
            let choices = p.choices(list);
            let from = p.drop.map(|(_, h)| h).or_else(|| p.list_chosen(list)).unwrap_or(0);
            let starts = |i: usize| choices[i].chars().next().is_some_and(|c| c.eq_ignore_ascii_case(&ch));
            if let Some(i) = (1..=choices.len()).map(|k| (from + k) % choices.len()).find(|&i| starts(i)) {
                match p.drop.as_mut() {
                    Some((_, hover)) => *hover = i,
                    None => {
                        p.choose_entry(list, i);
                    }
                }
                return Vec::new();
            }
        }
        self.access(ch)
    }
    fn access(&mut self, ch: char) -> Vec<Effect<Part>> {
        let p = &mut self.props;
        // An open drop-down list closes first (as it was: nothing taken from it), so that
        // what the key reaches is not hidden under it and Enter and Esc mean OK and Cancel.
        p.drop = None;
        match p.access_key(ch) {
            Some(part) if part.is_choice() => {
                p.focus = part;
                p.choose(part);
            }
            Some(part) if part == Part::List || is_list(part) => {
                p.focus = part;
            }
            Some(part) => {
                p.focus = part;
                return kit::activate(self, part);
            }
            None => {}
        }
        Vec::new()
    }
    fn space(&mut self) -> Vec<Effect<Part>> {
        let p = &mut self.props;
        match p.focus {
            Part::List => {
                p.choose(Part::ListRow(p.list_sel));
            }
            Part::Programs => {
                p.choose(Part::ProgramRow(p.programs.sel));
            }
            f if f.is_choice() => {
                p.choose(f);
            }
            f if f.is_push_button() => return kit::activate(self, f),
            _ => {}
        }
        Vec::new()
    }
    fn press(&mut self, part: Option<Part>, x: i32, _y: i32) -> Press<Part> {
        let x = x - self.shift().0;
        let zone = match part {
            Some(Part::ProgramRow(i)) => self.program_zone(i, x),
            _ => Zone::Blank,
        };
        let p = &mut self.props;
        // While a drop-down list is open a press takes its entry, or closes it (on its field
        // or anywhere else; the press does nothing more).
        if let Some((list, _)) = p.drop.take() {
            if let Some(Part::DropRow(i)) = part {
                p.choose_entry(list, i);
            }
            return Press::Done;
        }
        match part {
            Some(list) if is_list(list) && p.enabled(list) => {
                p.focus = list;
                p.toggle_list(list);
            }
            Some(Part::Tab(i)) => {
                p.show_page(i);
                p.focus = Part::Tab(i);
            }
            Some(Part::ListRow(i)) => {
                // A click on a row's check box flips it; elsewhere on the row only selects it.
                let on_box = self.layout.rect(Part::ListRow(i)).is_some_and(|r| x < r.x + 18);
                p.focus = Part::List;
                p.list_sel = i;
                if on_box {
                    p.choose(Part::ListRow(i));
                }
            }
            Some(Part::ProgramRow(i)) => {
                // As in Windows' trees: a folder's plus/minus box shows its rows or puts them
                // away, a row's check box flips, its picture or name selects it.
                p.focus = Part::Programs;
                match zone {
                    Zone::Button => {
                        let open = p.programs.rows.get(i).is_some_and(|row| row.open);
                        p.open_program(i, !open);
                    }
                    Zone::Tick => {
                        p.programs.sel = i;
                        p.choose(Part::ProgramRow(i));
                    }
                    Zone::Item => p.programs.sel = i,
                    Zone::Blank => {}
                }
            }
            Some(part @ (Part::ScrollUp | Part::ScrollDown)) => {
                p.scroll(if part == Part::ScrollUp { -1 } else { 1 });
                return Press::Hold(part);
            }
            Some(part @ (Part::ScrollPageUp | Part::ScrollPageDown)) => {
                let page = p.list_size().1 as i32;
                p.scroll(if part == Part::ScrollPageUp { -page } else { page });
            }
            Some(Part::ScrollThumb) => return Press::Grab(Part::ScrollThumb, p.list_top() as i32),
            Some(Part::List) => p.focus = Part::List,
            Some(Part::Programs) => p.focus = Part::Programs,
            Some(part) if p.enabled(part) => {
                if !matches!(part, Part::TitleHelp | Part::TitleClose) {
                    p.focus = part;
                }
                return Press::Hold(part);
            }
            Some(_) => {}
            None => return Press::Nothing,
        }
        Press::Done
    }
    fn release(&mut self, part: Part) -> Vec<Effect<Part>> {
        match part {
            p if p.is_choice() => {
                self.props.choose(p);
                Vec::new()
            }
            p if p.is_push_button() || matches!(p, Part::TitleHelp | Part::TitleClose) => vec![Effect::Activate(p)],
            _ => Vec::new(),
        }
    }
    /// Dragging the thumb: the rows follow, one row per (track - thumb) / (rows - page).
    fn drag(&mut self, _part: Part, grab_y: i32, grab_top: i32, _x: i32, y: i32) -> bool {
        let Some(scroll) = self.props.scroll_bar() else { return false };
        let top = scroll.dragged(grab_top, y - grab_y);
        let changed = top != self.props.list_top();
        self.props.set_list_top(top);
        changed
    }
    /// The wheel turns the list of the page shown: Start Menu Settings by a row for each notch,
    /// the long list of programs by three (Windows' usual).
    /// Alt+Down and Alt+Up open a drop-down list, and close it taking the highlighted entry.
    fn alt_key(&mut self, key: Key) -> bool {
        let p = &mut self.props;
        if !is_list(p.focus) || !matches!(key, Key::Up | Key::Down) {
            return false;
        }
        match p.drop.take() {
            Some((list, hover)) => {
                p.choose_entry(list, hover);
            }
            None => p.toggle_list(p.focus),
        }
        true
    }
    /// The pointer over an open drop-down list highlights the entry under it.
    fn hover(&mut self, x: i32, y: i32) -> bool {
        let Some((list, hover)) = self.props.drop else { return false };
        let (x, y) = self.classic(x, y);
        match self.layout.hit(x, y) {
            Some(Part::DropRow(i)) if i != hover => {
                self.props.drop = Some((list, i));
                true
            }
            _ => false,
        }
    }
    /// Another window came to the front: an open drop-down list closes, as it is.
    fn set_active(&mut self, active: bool) {
        if !active {
            self.props.drop = None;
        }
        if let Some(glass) = &mut self.seven {
            glass.active = active;
        }
    }
    fn wheel(&mut self, notches: i32) {
        match self.props.current_page() {
            Page::StartMenuPrograms => self.props.scroll(-notches),
            Page::Programs => self.props.scroll(-3 * notches),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Bevel95 Settings' Theme page (brief 123), the second.
    const THEME: usize = 1;

    fn values() -> Values {
        Values {
            options: TaskbarOptions::default(),
            start: StartOptions::default(),
            era: Era::Win95,
            colors: Depth::TrueColor,
            scale: Scale::whole(2),
            start_with_windows: false,
            clock_offset: 0,
            desktop: true,
            programs: Shown::Everything,
            windows_key: WindowsKey::Find,
            win_e_classic: true,
            group: true,
            quick_search_all: false,
            battery_percent: false,
            update_check: true,
            windows_display: false,
            seven_thick: false,
            seven_aero: false,
            seven_color: crate::seven::glass::Colorization::default(),
            seven_transparency: true,
            host_sounds: true,
            xp_upscaled: false,
            portable: false,
            desktop_shortcuts: false,
            pointers: PointerChoice::default(),
            quick_launch: false,
            monitor_lines: Strength::Off,
            folder_tabs: crate::folder::tabs::Place::Off,
            folder_tabs_close: crate::folder::tabs::CloseAt::End,
            bar_style: crate::theme::BarStyle::Classic,
        }
    }

    /// Brief 110: the Folders page's two lists: where the tabs go (None by default), where their
    /// X goes (greyed while there are none); a choice enables Apply.
    /// Athrio, 2026-12-21: Settings' ISOs page stands at any time, one Add/Replace
    /// button per era with its pack state, all reachable by Tab and click.
    #[test]
    fn the_isos_page_stands_at_any_time() {
        let mut p = Properties::new(Sheet::Bevel95, Era::Win98, values());
        p.set_iso_ready(&[crate::era_assets::PackEra::Xp, crate::era_assets::PackEra::Seven]);
        assert_eq!(p.iso_ready, [false, false, false, false, true, false, true]);
        let page = Sheet::Bevel95.pages().iter().position(|&pg| pg == Page::Isos).unwrap();
        p.show_page(page);
        assert_eq!(p.current_page(), Page::Isos);
        assert_eq!(page_title(Era::Win98, Page::Isos), "ISOs");
        for i in 0..7 {
            assert!(p.enabled(Part::AddIso(i)), "era {i}");
            assert!(p.tab_stops().contains(&Part::AddIso(i)), "era {i} by Tab");
        }
        let fonts = Fonts { regular: &one_glyph_font(), bold: &one_glyph_font() };
        let l = crate::properties::layout(&p, &fonts);
        for i in 0..7 {
            let r = l.rect(Part::AddIso(i)).expect("button laid out");
            assert_eq!(l.hit(r.x + 2, r.y + 2), Some(Part::AddIso(i)));
        }
        // Choosing one changes no setting: it only opens the ISO request (the host's job).
        assert!(!p.choose(Part::AddIso(6)));
        assert!(!p.changed);
    }

    #[test]
    fn the_folders_page_sets_the_tabs() {
        use crate::folder::tabs::{CloseAt, Place};
        let mut p = Properties::new(Sheet::Bevel95, Era::Win98, values());
        assert_eq!(*Sheet::Bevel95.pages().last().unwrap(), Page::Isos);
        assert_eq!(page_title(Era::Win98, Page::Folders), "Folders");
        assert_eq!(p.list_text(Part::TabsList), "None");
        assert!(!p.enabled(Part::TabsCloseList));
        assert_eq!(p.choices(Part::TabsList), ["None", "Under the address bar", "Over the file list", "Under the menu bar", "Above the menu bar"]);
        assert!(p.choose_entry(Part::TabsList, 4));
        assert_eq!(p.values.folder_tabs, Place::AboveMenu);
        assert!(p.enabled(Part::TabsCloseList) && p.enabled(Part::Apply));
        assert!(p.choose_entry(Part::TabsCloseList, 1));
        assert_eq!(p.values.folder_tabs_close, CloseAt::Tab);
        assert_eq!(p.list_chosen(Part::TabsCloseList), Some(1));
        assert!(!p.choose_entry(Part::TabsList, 5));
        // Taskbar Properties never puts them into effect.
        let shown = p.values;
        assert_eq!(Sheet::Taskbar.merge(shown, values()).folder_tabs, Place::Off);
        assert_eq!(Sheet::Bevel95.merge(shown, values()).folder_tabs, Place::AboveMenu);
    }

    #[test]
    fn use_the_pcs_time() {
        let mut p = Properties::new(Sheet::Bevel95, Era::Win95, values());
        assert!(!p.enabled(Part::UsePcTime) && !p.use_pc_time(), "nothing to undo");
        p.values.clock_offset = 3_594;
        assert_eq!(p.tab_stops()[2], Part::UsePcTime, "General: Startup, then the clock");
        assert_eq!(p.access_key('u'), Some(Part::UsePcTime));
        assert!(p.use_pc_time() && p.values.clock_offset == 0 && p.enabled(Part::Apply));
        assert!(!p.tab_stops().contains(&Part::UsePcTime), "grayed out once done");
        assert_eq!(clock_lines(0)[1], "the PC's time.");
        assert_eq!(clock_lines(3_594)[1], "about 1 hour ahead of the PC.");
        assert_eq!(clock_lines(-300)[1], "5 minutes behind the PC.");
        assert_eq!(amount(1), "1 second");
        assert_eq!(amount(287), "about 5 minutes");
        assert_eq!(amount(86_399), "about 1 day");
        assert_eq!(amount(2 * 86_400), "2 days");
        assert_eq!(amount(100 * 365 * 86_400 + 5), "about 100 years");
    }

    #[test]
    fn opens_on_taskbar_options_with_apply_off() {
        let p = Properties::new(Sheet::Taskbar, Era::Win98, values());
        assert_eq!(p.current_page(), Page::TaskbarOptions);
        assert_eq!(p.focus, Part::Check(Check::AlwaysOnTop));
        assert!(!p.enabled(Part::Apply));
        assert_eq!(p.default_button(), Part::Ok);
        assert!(p.is_checked(Check::AlwaysOnTop) && !p.is_checked(Check::AutoHide));
    }

    #[test]
    fn any_change_turns_apply_on() {
        let mut p = Properties::new(Sheet::Taskbar, Era::Win95, values());
        assert!(p.choose(Part::Check(Check::AutoHide)));
        assert!(p.values.options.auto_hide && p.enabled(Part::Apply));
        assert!(p.choose(Part::Check(Check::AutoHide)));
        assert!(!p.values.options.auto_hide && p.enabled(Part::Apply), "Windows keeps Apply on once something changed");
        assert!(!p.choose(Part::Ok));
        assert!(p.choose_entry(Part::SizeList, 3) && p.values.scale == Scale::whole(4));
        p.quarters = true;
        assert!(p.choose_entry(Part::SizeList, 12) && p.values.scale == Scale::whole(4));
    }

    #[test]
    fn tab_goes_through_the_page_then_the_buttons() {
        let p = Properties::new(Sheet::Taskbar, Era::Win95, values());
        let stops = p.tab_stops();
        assert_eq!(stops[0], Part::Tab(0));
        assert_eq!(
            stops[1..5],
            [Check::AlwaysOnTop, Check::AutoHide, Check::SmallIcons, Check::ShowClock].map(Part::Check)
        );
        assert_eq!(stops[5..], [Part::Ok, Part::Cancel], "Apply is skipped while grayed out");
        let mut p = Properties::new(Sheet::Bevel95, Era::Win95, values());
        let stops = p.tab_stops();
        assert_eq!(
            stops[..],
            [Part::Tab(0), Part::Check(Check::StartWithWindows), Part::Check(Check::UpdateCheck), Part::Check(Check::Pointers), Part::Ok, Part::Cancel],
            "General"
        );
        p.show_page(THEME);
        let stops = p.tab_stops();
        assert_eq!(stops[0], Part::Tab(THEME));
        assert_eq!(
            stops[1..],
            [Part::LookList, Part::SizeList, Part::Check(Check::QuarterSizes), Part::Check(Check::HostSounds), Part::Ok, Part::Cancel]
        );
        assert_eq!(p.focus, Part::LookList, "the Theme page opens with the focus on the Look list");
    }

    #[test]
    fn the_windows_key_group_chooses_find_or_the_start_menu() {
        let mut p = Properties::new(Sheet::Bevel95, Era::Win98, values());
        assert_eq!(p.access_key('m'), None, "it is on the Taskbar page");
        p.show_page(2);
        assert_eq!((p.current_page(), p.focus), (Page::OwnTaskbar, Part::WinKey(WindowsKey::Find)));
        assert_eq!(p.access_key('m'), Some(Part::WinKey(WindowsKey::Start)));
        assert_eq!(p.access_key('q'), Some(Part::WinKey(WindowsKey::Find)));
        assert_eq!(p.arrow(Part::WinKey(WindowsKey::Find), true), Some(Part::WinKey(WindowsKey::Start)));
        assert!(p.choose(Part::WinKey(WindowsKey::Start)));
        assert_eq!(p.values.windows_key, WindowsKey::Start);
        assert!(p.enabled(Part::Apply));
        assert!(p.tab_stops().contains(&Part::WinKey(WindowsKey::Start)), "the chosen button is the group's stop");
        // Quick Search has one name in every look.
        let mut p = Properties::new(Sheet::Bevel95, Era::Win2000, values());
        p.show_page(2);
        for era in Era::ALL {
            assert_eq!(label_of(era, Part::WinKey(WindowsKey::Find)).as_deref(), Some("Opens &Quick Search"));
        }
        assert_eq!(p.access_key('q'), Some(Part::WinKey(WindowsKey::Find)));
        // Bevel95 Settings puts it into effect; Taskbar Properties leaves it as it is.
        let now = Values { windows_key: WindowsKey::Start, ..values() };
        assert_eq!(Sheet::Bevel95.merge(now, values()).windows_key, WindowsKey::Start);
        assert_eq!(Sheet::Taskbar.merge(values(), now).windows_key, WindowsKey::Start);
    }

    #[test]
    fn the_taskbar_page_switches_grouping() {
        let mut p = Properties::new(Sheet::Bevel95, Era::Win95, values());
        p.show_page(2);
        assert_eq!(page_title(Era::Win2000, Page::OwnTaskbar), "Taskbar");
        let stops = [
            Part::Tab(2),
            Part::WinKey(WindowsKey::Find),
            Part::Check(Check::WinE),
            Part::Check(Check::Group),
            Part::Check(Check::QuickLaunch),
            Part::Check(Check::QuickSearchAll),
            Part::Check(Check::BatteryPercent),
            Part::NotifyIcons,
            Part::Ok,
            Part::Cancel,
        ];
        assert_eq!(p.tab_stops(), stops);
        assert_eq!(p.access_key('g'), Some(Part::Check(Check::Group)));
        // The Notification area group's Customize... (GitHub issue 13), laid out beside the box.
        assert_eq!(p.access_key('c'), Some(Part::NotifyIcons));
        let font = crate::text::ms_sans_serif();
        let fonts = Fonts { regular: font, bold: font };
        let l = crate::properties::layout(&p, &fonts);
        let (button, check) = (l.rect(Part::NotifyIcons).unwrap(), l.rect(Part::Check(Check::BatteryPercent)).unwrap());
        assert!(check.right() < button.x && BATTERY_GROUP.contains(button.x, button.y) && button.right() <= BATTERY_GROUP.right() - 12);
        // Quick Launch (PROVISIONAL words): shows what holds, Bevel95 Settings puts it into effect.
        assert_eq!(p.access_key('l'), Some(Part::Check(Check::QuickLaunch)));
        assert!(!p.is_checked(Check::QuickLaunch));
        let on = Values { quick_launch: true, ..values() };
        assert!(Sheet::Bevel95.merge(on, values()).quick_launch);
        assert!(!Sheet::Taskbar.merge(on, values()).quick_launch, "Taskbar Properties leaves it as in effect");
        assert!(p.is_checked(Check::Group), "grouped, as the bar always was");
        assert!(p.choose(Part::Check(Check::Group)));
        assert!(!p.values.group && p.enabled(Part::Apply));
        // Bevel95's own: Windows' window leaves it as it is in effect.
        let now = Values { group: false, ..values() };
        assert!(!Sheet::Taskbar.merge(values(), now).group);
        assert!(Sheet::Bevel95.merge(values(), now).group);
    }

    /// Win+E (2026-12-09): its box beside the Windows key's two choices, ticked by default (classic),
    /// its access key E, its line inside the group; Bevel95 Settings puts it into effect, Taskbar
    /// Properties leaves it as it is.
    #[test]
    fn the_windows_key_group_has_the_win_e_box() {
        let mut p = Properties::new(Sheet::Bevel95, Era::Win98, values());
        p.show_page(2);
        assert!(p.is_checked(Check::WinE), "classic by default");
        assert_eq!(p.access_key('e'), Some(Part::Check(Check::WinE)));
        let tahoma = Font::parse(include_str!("../tests/fixtures/tahoma-11px.font")).unwrap();
        for font in [crate::text::ms_sans_serif(), &tahoma] {
            let l = layout(&p, &Fonts { regular: font, bold: font });
            let r = l.rect(Part::Check(Check::WinE)).unwrap();
            assert!(KEY_GROUP.contains(r.x, r.y) && r.right() <= KEY_GROUP.right() - 4, "{r:?} inside the group");
            for (key, ..) in KEY_ROWS {
                assert!(l.rect(Part::WinKey(key)).unwrap().right() <= r.x, "beside the choices, not over them");
            }
            assert!(WIN_E_CHECK.0 + 17 + font.measure(WIN_E_TEXT) <= KEY_GROUP.right() - 4, "its line fits the group");
        }
        assert!(p.choose(Part::Check(Check::WinE)));
        assert!(!p.values.win_e_classic && p.enabled(Part::Apply));
        let now = Values { win_e_classic: false, ..values() };
        assert!(!Sheet::Bevel95.merge(now, values()).win_e_classic);
        assert!(!Sheet::Taskbar.merge(values(), now).win_e_classic, "Taskbar Properties leaves it as in effect");
    }

    #[test]
    fn the_taskbar_page_says_what_quick_search_lists() {
        let mut p = Properties::new(Sheet::Bevel95, Era::Win98, values());
        p.show_page(2);
        assert!(!p.is_checked(Check::QuickSearchAll), "programs only by default");
        assert_eq!(p.access_key('d'), Some(Part::Check(Check::QuickSearchAll)));
        assert!(p.choose(Part::Check(Check::QuickSearchAll)));
        assert!(p.values.quick_search_all && p.enabled(Part::Apply));
        let now = Values { quick_search_all: true, ..values() };
        assert!(Sheet::Taskbar.merge(values(), now).quick_search_all);
        assert!(!Sheet::Bevel95.merge(values(), now).quick_search_all);
    }

    #[test]
    fn the_general_page_switches_the_check_for_a_new_version() {
        // Brief 125: ticked unless switched off; Alt+N; Apply carries it, Bevel95 Settings only.
        let mut p = Properties::new(Sheet::Bevel95, Era::Win98, values());
        assert!(p.is_checked(Check::UpdateCheck), "on by default");
        assert_eq!(p.access_key('n'), Some(Part::Check(Check::UpdateCheck)));
        assert!(p.choose(Part::Check(Check::UpdateCheck)));
        assert!(!p.values.update_check && p.enabled(Part::Apply));
        let off = Values { update_check: false, ..values() };
        assert!(!Sheet::Bevel95.merge(off, values()).update_check);
        assert!(Sheet::Taskbar.merge(off, values()).update_check, "Taskbar Properties leaves it");
    }

    /// Brief 128: the Desktop shortcuts group shows on the General page of a portable copy only;
    /// its box says whether the copy's own shortcuts are there, Alt+D flips it, Apply carries it.
    #[test]
    fn a_portable_copy_offers_its_desktop_shortcuts() {
        let font = Font::parse(include_str!("../tests/fixtures/ms-sans-serif-11px.font")).unwrap();
        let fonts = Fonts { regular: &font, bold: &font };
        let installed = Properties::new(Sheet::Bevel95, Era::Win98, values());
        assert!(!installed.enabled(Part::Check(Check::DesktopShortcuts)));
        assert!(!installed.tab_stops().contains(&Part::Check(Check::DesktopShortcuts)));
        assert_eq!(installed.access_key('d'), None, "nothing to reach in an installed copy");
        assert!(layout(&installed, &fonts).rect(Part::Check(Check::DesktopShortcuts)).is_none());
        let mut p = Properties::new(Sheet::Bevel95, Era::Win98, Values { portable: true, ..values() });
        let r = layout(&p, &fonts).rect(Part::Check(Check::DesktopShortcuts)).expect("shown in a portable copy");
        let update = layout(&p, &fonts).rect(Part::Check(Check::UpdateCheck)).unwrap();
        assert_eq!((r.x, r.y - update.y), (update.x, SHORTCUTS_CHECK.1 - UPDATES_CHECK.1), "as far below New versions' box as the groups");
        assert!(p.tab_stops().contains(&Part::Check(Check::DesktopShortcuts)));
        assert!(!p.is_checked(Check::DesktopShortcuts));
        assert_eq!(p.access_key('d'), Some(Part::Check(Check::DesktopShortcuts)));
        assert!(p.choose(Part::Check(Check::DesktopShortcuts)));
        assert!(p.values.desktop_shortcuts && p.enabled(Part::Apply));
        let on = Values { portable: true, desktop_shortcuts: true, ..values() };
        assert!(Sheet::Bevel95.merge(on, values()).desktop_shortcuts);
        assert!(!Sheet::Taskbar.merge(on, values()).desktop_shortcuts, "Taskbar Properties leaves it");
    }

    #[test]
    fn the_taskbar_page_shows_the_battery_percentage() {
        for era in Era::ALL {
            let mut p = Properties::new(Sheet::Bevel95, era, values());
            p.show_page(2);
            assert!(!p.is_checked(Check::BatteryPercent), "off unless switched on");
            assert_eq!(p.access_key('b'), Some(Part::Check(Check::BatteryPercent)));
            assert!(p.choose(Part::Check(Check::BatteryPercent)));
            assert!(p.values.battery_percent && p.enabled(Part::Apply));
        }
        // Bevel95's own: Bevel95 Settings puts it into effect, Taskbar Properties leaves it.
        let now = Values { battery_percent: true, ..values() };
        assert!(Sheet::Taskbar.merge(values(), now).battery_percent);
        assert!(!Sheet::Bevel95.merge(values(), now).battery_percent);
        assert!(Sheet::Bevel95.merge(now, values()).battery_percent);
    }

    #[test]
    fn windows_2000_has_its_own_pages() {
        let mut p = Properties::new(Sheet::Taskbar, Era::Win2000, values());
        assert_eq!(title(Sheet::Taskbar, Era::Win2000), "Taskbar and Start Menu Properties");
        assert_eq!(page_title(Era::Win2000, Page::StartMenuPrograms), "Advanced");
        // Personalized Menus is shown but grayed out, so Tab skips it.
        assert!(!p.tab_stops().contains(&Part::Check(Check::PersonalizedMenus)));
        assert!(!p.choose(Part::Check(Check::PersonalizedMenus)));
        p.show_page(1);
        assert_eq!(p.focus, Part::Add);
        assert_eq!(p.access_key('d'), Some(Part::Add), "Windows 2000 says A&dd...");
        assert_eq!(p.access_key('v'), Some(Part::Advanced));
        assert_eq!(p.access_key('t'), Some(Part::List));
        assert!(p.tab_stops().contains(&Part::List));
    }

    #[test]
    fn start_menu_settings_list() {
        let mut p = Properties::new(Sheet::Taskbar, Era::Win2000, values());
        assert!(p.is_on(Setting::LogOff) && !p.is_on(Setting::Favorites));
        assert!(p.choose(Part::ListRow(1)) && p.values.start.favorites);
        assert!(!p.choose(Part::ListRow(0)), "Administrative Tools is not done");
        p.move_selection(6);
        assert_eq!((p.list_sel, p.list_top), (6, 3));
        p.scroll(-10);
        assert_eq!(p.list_top, 0);
        p.scroll(10);
        assert_eq!(p.list_top, 4);
        // The thumb: 37px of track, half of it for 4 of 8 rows (19 after rounding), at the top.
        assert_eq!(thumb_rect(0), Rect::new(303, 290, 16, 19));
        assert_eq!(thumb_rect(4).bottom(), 327);
    }

    #[test]
    fn the_size_lists_choose_every_size_and_how_it_is_drawn() {
        let font = one_glyph_font();
        let fonts = Fonts { regular: &font, bold: &font };
        let mut w = PropertiesWindow::new(Properties::new(Sheet::Bevel95, Era::Win98, values()), &fonts);
        w.props.show_page(THEME);
        // Every size the menus offer, 1 to 4 in quarter steps; the size in use chosen.
        assert_eq!(list_choices(Part::SizeList, true, BarStyle::Classic).len(), MENU_SCALES.len());
        assert_eq!(list_choices(Part::SizeList, false, BarStyle::Classic), ["1\u{d7}", "2\u{d7}", "3\u{d7}", "4\u{d7}"]);
        assert_eq!(list_choices(Part::SizeList, false, BarStyle::Xp), ["1\u{d7}", "2\u{d7}", "3\u{d7}", "4\u{d7}"]);
        // Under 7 (brief 118): every size, drawn by Windows 7's own rule; the box and "Drawn as"
        // grey (they act on nothing there).
        assert_eq!(list_choices(Part::SizeList, false, BarStyle::Seven).len(), MENU_SCALES.len());
        let seven = |scale: Scale| Properties::new(Sheet::Bevel95, Era::Win2000, Values { bar_style: BarStyle::Seven, scale, ..values() });
        for q in [5, 7, 12] {
            let s = seven(Scale::from_quarters(q));
            assert!(!s.quarters && !s.enabled(Part::Check(Check::QuarterSizes)) && !s.enabled(Part::WayList), "{q}");
        }
        // At a whole size the quarter sizes are not allowed until the box is ticked.
        assert!(!w.props.quarters && !w.props.is_checked(Check::QuarterSizes));
        assert!(w.props.choose(Part::Check(Check::QuarterSizes)));
        assert!(w.props.quarters && !w.props.changed, "the box alone changes nothing to apply");
        assert_eq!(w.props.list_chosen(Part::SizeList), MENU_SCALES.iter().position(|s| s.quarters() == 8));
        assert!(!w.props.enabled(Part::WayList), "at a whole size the way does not matter");
        // The keyboard: the arrows step the closed list at once.
        w.props.focus = Part::SizeList;
        assert!(kit::Form::key(&mut w, Key::Down, Mods::default()).is_some());
        assert_eq!(w.props.values.scale.quarters(), 9);
        assert!(w.props.changed && w.props.enabled(Part::WayList));
        // F4 opens it on the chosen entry; Down moves the highlight only; Enter takes it.
        kit::Form::key(&mut w, Key::F4, Mods::default());
        assert_eq!(w.props.drop, Some((Part::SizeList, 5)));
        kit::Form::key(&mut w, Key::Down, Mods::default());
        assert_eq!((w.props.drop, w.props.values.scale.quarters()), (Some((Part::SizeList, 6)), 9));
        kit::Form::key(&mut w, Key::Enter, Mods::default());
        assert_eq!((w.props.drop, w.props.values.scale.quarters()), (None, 10));
        // Esc closes it as it was.
        kit::Form::key(&mut w, Key::F4, Mods::default());
        kit::Form::key(&mut w, Key::Up, Mods::default());
        kit::Form::key(&mut w, Key::Escape, Mods::default());
        assert_eq!((w.props.drop, w.props.values.scale.quarters()), (None, 10));
        // The mouse: a press on the field opens it, its rows lie over what is under them, a press
        // on one takes it.
        kit::Form::layout(&mut w, &fonts);
        let field = w.layout.rect(Part::WayList).unwrap();
        kit::Form::press(&mut w, Some(Part::WayList), field.x + 4, field.y + 4);
        kit::Form::layout(&mut w, &fonts);
        assert_eq!(w.props.drop, Some((Part::WayList, 0)));
        let row = w.layout.rect(Part::DropRow(3)).unwrap();
        assert_eq!(kit::Form::hit(&w, row.x + 2, row.y + 2), Some(Part::DropRow(3)));
        kit::Form::press(&mut w, Some(Part::DropRow(3)), row.x + 2, row.y + 2);
        assert_eq!((w.props.drop, w.props.values.scale.way, w.props.values.scale.quarters()), (None, Way::Smooth, 10));
        // A digit goes to the next size that starts with it.
        w.props.focus = Part::SizeList;
        kit::Form::typed(&mut w, '3');
        assert_eq!(w.props.values.scale.quarters(), 12);
        // Back at a whole size the way stays as chosen, grayed.
        assert!(!w.props.enabled(Part::WayList) && w.props.values.scale.way == Way::Smooth);
    }

    #[test]
    fn a_key_for_another_control_closes_the_open_list_first() {
        let font = one_glyph_font();
        let fonts = Fonts { regular: &font, bold: &font };
        let mut w = PropertiesWindow::new(Properties::new(Sheet::Bevel95, Era::Win95, values()), &fonts);
        w.props.show_page(THEME);
        let size = w.props.values.scale;
        // A letter or digit no size begins with ("l" is the Look list's access key).
        w.props.focus = Part::SizeList;
        kit::Form::key(&mut w, Key::F4, Mods::default());
        assert!(w.props.drop.is_some());
        kit::Form::typed(&mut w, 'l');
        assert_eq!((w.props.drop, w.props.focus, w.props.values.scale), (None, Part::LookList, size));
        // Enter is the window's again (OK), not the list's.
        assert!(kit::Form::key(&mut w, Key::Enter, Mods::default()).is_none());
        // Alt and a letter.
        w.props.focus = Part::SizeList;
        kit::Form::key(&mut w, Key::F4, Mods::default());
        kit::Form::access(&mut w, 'l');
        assert_eq!((w.props.drop, w.props.focus, w.props.values.scale), (None, Part::LookList, size));
        assert_eq!(w.props.values.era, Era::Win95, "nothing chosen in the Look list");
        assert!(kit::Form::key(&mut w, Key::Escape, Mods::default()).is_none(), "Esc is Cancel again");
    }

    #[test]
    fn allow_quarter_sizes_gates_the_list_and_ticks_itself() {
        let font = one_glyph_font();
        let fonts = Fonts { regular: &font, bold: &font };
        // Opened at a size between whole numbers: ticked by itself, every size offered.
        let mut v = values();
        v.scale = Scale::from_quarters(7).with_way(Way::Smooth);
        let mut w = PropertiesWindow::new(Properties::new(Sheet::Bevel95, Era::Win2000, v), &fonts);
        w.props.show_page(THEME);
        assert!(w.props.is_checked(Check::QuarterSizes) && w.props.enabled(Part::WayList));
        assert_eq!(w.props.choices(Part::SizeList).len(), MENU_SCALES.len());
        // Unticked: the list moves to the nearest whole size (1.75 to 2, the way kept), offers the
        // whole sizes only, and "Drawn as" is grayed. Nothing is in effect before OK or Apply.
        assert_eq!(w.props.access_key('q'), Some(Part::Check(Check::QuarterSizes)));
        kit::Form::access(&mut w, 'q');
        assert!(!w.props.quarters && w.props.changed);
        assert_eq!(w.props.values.scale, Scale::whole(2).with_way(Way::Smooth));
        assert_eq!(w.props.choices(Part::SizeList).len(), 4);
        assert!(!w.props.enabled(Part::WayList));
        // The arrows step through the whole sizes only.
        w.props.focus = Part::SizeList;
        kit::Form::key(&mut w, Key::Down, Mods::default());
        assert_eq!(w.props.values.scale.quarters(), 12);
        // Ticked again: every size (another size was chosen meanwhile: it stays).
        assert!(w.props.choose(Part::Check(Check::QuarterSizes)));
        assert_eq!(w.props.choices(Part::SizeList).len(), MENU_SCALES.len());
        assert_eq!(w.props.values.scale.quarters(), 12);
        // A whole size from outside leaves a box the person ticked as it is.
        w.props.values.scale = Scale::whole(3);
        w.props.follow_size();
        assert!(w.props.quarters);
        // Unticked by the person, a size chosen from outside at a quarter ticks it by itself...
        assert!(w.props.choose(Part::Check(Check::QuarterSizes)));
        assert!(!w.props.quarters);
        w.props.values.scale = Scale::from_quarters(10);
        w.props.follow_size();
        assert!(w.props.quarters);
        // ...and a whole size from outside after it (the keep-this-size question's No) unticks
        // it again, as the window would have opened at that size (the review of 2026-11-21, C6).
        w.props.values.scale = Scale::whole(2);
        w.props.follow_size();
        assert!(!w.props.quarters && !w.props.is_checked(Check::QuarterSizes));
        // 1.5 and 1.25 go to 2 and 1 (half up); a size past the list's (6.5) to 4.
        for (q, want) in [(6, 2), (5, 1), (26, 4)] {
            let mut v = values();
            v.scale = Scale::from_quarters(q);
            let mut p = Properties::new(Sheet::Bevel95, Era::Win98, v);
            p.choose(Part::Check(Check::QuarterSizes));
            assert_eq!(p.values.scale, Scale::whole(want), "{q}");
        }
    }

    #[test]
    fn ticking_allow_quarter_sizes_again_brings_the_size_in_force_back() {
        // Opened at 1.75: unticked, the list goes to 2 and there is something to apply; ticked
        // again with nothing else touched, 1.75 is back and OK saves nothing (C5).
        let mut v = values();
        v.scale = Scale::from_quarters(7).with_way(Way::Smooth);
        let mut p = Properties::new(Sheet::Bevel95, Era::Win2000, v);
        assert!(p.choose(Part::Check(Check::QuarterSizes)));
        assert_eq!((p.values.scale, p.changed), (Scale::whole(2).with_way(Way::Smooth), true));
        assert!(p.choose(Part::Check(Check::QuarterSizes)));
        assert_eq!(p.values, v);
        assert!(p.quarters && !p.changed);
        // Opened at 1.75 by a quarter size still being asked about, then the question's No: the
        // bar is back at 2, the box follows it (C6), and ticked by the person stays ticked.
        let mut p = Properties::new(Sheet::Bevel95, Era::Win2000, v);
        p.values.scale = Scale::whole(2);
        p.follow_size();
        assert!(!p.quarters);
        // Something else changed meanwhile: the box gives the size back, `changed` stays.
        let mut p = Properties::new(Sheet::Bevel95, Era::Win2000, v);
        p.choose(Part::Check(Check::QuarterSizes));
        p.values.start_with_windows = !v.start_with_windows;
        p.choose(Part::Check(Check::QuarterSizes));
        assert_eq!((p.values.scale, p.changed), (Scale::whole(2).with_way(Way::Smooth), true), "another value changed: the list is left as it is");
        // A size chosen in the list meanwhile stays.
        let mut p = Properties::new(Sheet::Bevel95, Era::Win2000, v);
        p.choose(Part::Check(Check::QuarterSizes));
        p.values.scale = Scale::whole(3);
        p.choose(Part::Check(Check::QuarterSizes));
        assert_eq!((p.values.scale, p.changed), (Scale::whole(3), true));
        // Unticked, then a size from outside (Apply, the bar): ticking does not bring back the old.
        let mut p = Properties::new(Sheet::Bevel95, Era::Win2000, v);
        p.choose(Part::Check(Check::QuarterSizes));
        p.follow_size();
        p.choose(Part::Check(Check::QuarterSizes));
        assert_eq!(p.values.scale, Scale::whole(2).with_way(Way::Smooth));
    }

    #[test]
    fn ticking_allow_quarter_sizes_again_keeps_a_change_on_the_programs_page() {
        // The review before 0.1.3, B1: opened at 1.75 with "Only the programs ticked here";
        // unticked (the list goes to 2), a program unticked on the Programs page, the box
        // ticked again: 1.75 is back, and the program's change still waits for OK or Apply.
        let mut v = values();
        v.scale = Scale::from_quarters(7).with_way(Way::Smooth);
        v.programs = Shown::Ticked;
        let mut p = Properties::new(Sheet::Bevel95, Era::Win2000, v);
        p.set_programs(program_rows(3, 2));
        assert!(!p.changed);
        assert!(p.choose(Part::Check(Check::QuarterSizes)) && p.changed);
        assert!(p.choose(Part::ProgramRow(5)) && p.programs.edited);
        assert_eq!(p.values, Values { scale: Scale::whole(2).with_way(Way::Smooth), ..v }, "the programs are not in `Values`");
        assert!(p.choose(Part::Check(Check::QuarterSizes)));
        assert_eq!(p.values, v, "the size in force is back");
        assert!(p.changed, "the program unticked still waits for OK or Apply");
    }

    #[test]
    fn a_size_the_list_does_not_offer_steps_to_the_nearest_it_does() {
        let font = one_glyph_font();
        let fonts = Fonts { regular: &font, bold: &font };
        let largest = MENU_SCALES.len() - 1;
        for (forward, key) in [(true, Key::Down), (false, Key::Up)] {
            let mut v = values();
            v.scale = Scale::whole(5);
            let mut w = PropertiesWindow::new(Properties::new(Sheet::Bevel95, Era::Win98, v), &fonts);
            assert_eq!(w.props.list_chosen(Part::SizeList), None);
            w.props.focus = Part::SizeList;
            kit::Form::key(&mut w, key, Mods::default());
            assert_eq!(w.props.values.scale, MENU_SCALES[largest], "forward {forward}");
        }
        // Opened, the list shows the nearest size highlighted.
        let mut v = values();
        v.scale = Scale::from_quarters(17);
        let mut w = PropertiesWindow::new(Properties::new(Sheet::Bevel95, Era::Win98, v), &fonts);
        w.props.focus = Part::SizeList;
        kit::Form::key(&mut w, Key::F4, Mods::default());
        assert_eq!(w.props.drop, Some((Part::SizeList, largest)));
    }

    #[test]
    fn access_keys_and_arrows() {
        let mut p = Properties::new(Sheet::Taskbar, Era::Win95, values());
        assert_eq!(p.access_key('U'), Some(Part::Check(Check::AutoHide)));
        assert_eq!(p.access_key('c'), Some(Part::Check(Check::ShowClock)));
        assert_eq!(p.access_key('a'), None, "Apply is grayed out");
        p.show_page(1);
        assert_eq!(p.access_key('d'), Some(Part::Advanced));
        let mut p = Properties::new(Sheet::Bevel95, Era::Win95, values());
        p.show_page(THEME);
        assert_eq!(p.access_key('l'), Some(Part::LookList));
        assert_eq!(p.access_key('z'), Some(Part::SizeList));
        assert_eq!(p.access_key('d'), None, "how a size is drawn is grayed at a whole size");
        // The colours left the page (2026-12-12): Display Properties' Settings tab has them.
        for ch in ['c', '6', 't', '9', '8', '0'] {
            assert_eq!(p.access_key(ch), None, "{ch}");
        }
        assert!(p.arrow(Part::LookList, true).is_none(), "a list, not option buttons");
    }

    /// The Look list (2026-12-12): every look offered before, in the same order with the same
    /// names; it shows the look in use; Up, Down, Home, End, a letter, F4 and Alt+Down as in
    /// Windows' drop-down lists; a choice in it sets the look and the bar style.
    #[test]
    fn the_look_list_offers_every_look_in_order() {
        let font = one_glyph_font();
        let fonts = Fonts { regular: &font, bold: &font };
        let p = Properties::new(Sheet::Bevel95, Era::Win95, values());
        assert_eq!(
            p.choices(Part::LookList),
            ["Windows 3.1", "Windows 95", "Windows 98", "Windows 2000", "Windows XP", "Windows Vista", "Windows 7"]
        );
        assert_eq!((p.list_chosen(Part::LookList), p.list_text(Part::LookList).as_str()), (Some(1), "Windows 95"));
        let mut w = PropertiesWindow::new(Properties::new(Sheet::Bevel95, Era::Win95, values()), &fonts);
        w.props.show_page(THEME);
        assert_eq!(w.props.focus, Part::LookList);
        // A closed list: Down chooses the next at once (as Windows' did), Up the one before.
        kit::Form::key(&mut w, Key::Down, Mods::default());
        assert_eq!((w.props.values.era, w.props.values.bar_style, w.props.changed), (Era::Win98, BarStyle::Classic, true));
        kit::Form::key(&mut w, Key::End, Mods::default());
        assert_eq!((w.props.values.era, w.props.values.bar_style), (Era::Win2000, BarStyle::Seven));
        kit::Form::key(&mut w, Key::Home, Mods::default());
        assert_eq!(w.props.values.bar_style, BarStyle::Win31);
        // F4 opens it on the chosen entry; Down moves the highlight only; Enter takes it.
        kit::Form::key(&mut w, Key::F4, Mods::default());
        assert_eq!(w.props.drop, Some((Part::LookList, 0)));
        kit::Form::key(&mut w, Key::Down, Mods::default());
        kit::Form::key(&mut w, Key::Down, Mods::default());
        assert_eq!(w.props.values.bar_style, BarStyle::Win31, "nothing chosen while it is open");
        assert!(kit::Form::key(&mut w, Key::Enter, Mods::default()).is_some());
        assert_eq!((w.props.drop, w.props.values.era, w.props.values.bar_style), (None, Era::Win98, BarStyle::Classic));
        // Alt+Down opens it, Esc closes it as it was.
        assert!(kit::Form::alt_key(&mut w, Key::Down));
        assert!(w.props.drop.is_some());
        kit::Form::key(&mut w, Key::Escape, Mods::default());
        assert_eq!((w.props.drop, w.props.values.era), (None, Era::Win98));
        // A click on the field opens it; a click on an entry takes it.
        kit::Form::layout(&mut w, &fonts);
        let field = w.layout.rect(Part::LookList).unwrap();
        kit::Form::press(&mut w, Some(Part::LookList), field.x + 4, field.y + 4);
        kit::Form::layout(&mut w, &fonts);
        let row = w.layout.rect(Part::DropRow(4)).unwrap();
        assert!(row.y >= field.bottom(), "it opens under its field");
        kit::Form::press(&mut w, Some(Part::DropRow(4)), row.x + 2, row.y + 2);
        assert_eq!((w.props.values.era, w.props.values.bar_style), (Era::Win2000, BarStyle::Xp));
        // Every look is a list's entry and back.
        for (i, &look) in look_parts().iter().enumerate() {
            let mut q = Properties::new(Sheet::Bevel95, Era::Win95, values());
            assert!(q.choose_entry(Part::LookList, i));
            assert_eq!(look_part(&q.values), look, "{i}");
            assert_eq!(q.list_chosen(Part::LookList), Some(i));
        }
    }

    /// The 7 style's group (2026-12-12, the person: "Yes gray out"): the glass's colour list and
    /// Transparency are grey and cannot be changed while Aero is unticked; ticking Aero makes them
    /// usable at once; the colour is kept while Aero is off; under the other styles the group is not
    /// there.
    #[test]
    fn the_glass_colour_greys_without_aero() {
        use crate::seven::glass::PRESETS;
        let mut v = values();
        v.era = Era::Win2000;
        v.bar_style = BarStyle::Seven;
        v.seven_aero = false;
        v.seven_color = PRESETS[3].1;
        let mut p = Properties::new(Sheet::Bevel95, Era::Win2000, v);
        p.show_page(THEME);
        assert!(p.enabled(Part::Check(Check::Aero)) && !p.is_checked(Check::Aero));
        assert!(!p.enabled(Part::AeroList) && !p.enabled(Part::Check(Check::Transparency)));
        assert!(!p.tab_stops().contains(&Part::AeroList) && !p.tab_stops().contains(&Part::Check(Check::Transparency)));
        assert_eq!(p.list_text(Part::AeroList), PRESETS[3].0, "the stored colour shows, grey");
        assert_eq!(p.access_key('o'), None, "the grey list's key does nothing");
        assert!(!p.choose(Part::Check(Check::Transparency)));
        assert_eq!(p.choices(Part::AeroList), PRESETS.iter().map(|(n, _)| n.to_string()).collect::<Vec<_>>(), "the colours only");
        // Ticked: usable at once.
        assert_eq!(p.access_key('e'), Some(Part::Check(Check::Aero)));
        assert!(p.choose(Part::Check(Check::Aero)) && p.values.seven_aero && p.changed);
        assert!(p.enabled(Part::AeroList) && p.enabled(Part::Check(Check::Transparency)));
        assert_eq!(p.access_key('o'), Some(Part::AeroList));
        assert!(p.choose_entry(Part::AeroList, 5));
        assert_eq!((p.values.seven_aero, p.values.seven_color), (true, PRESETS[5].1));
        // Unticked again: the colour is kept.
        assert!(p.choose(Part::Check(Check::Aero)));
        assert_eq!((p.values.seven_aero, p.values.seven_color), (false, PRESETS[5].1));
        // Vista has Aero too (2026-12-22): its box, list and
        // Transparency are usable there; Thicker lines stays 7's.
        let vista = Properties::new(Sheet::Bevel95, Era::Win2000, Values { bar_style: BarStyle::Vista, seven_aero: true, ..v });
        for part in [Part::Check(Check::Aero), Part::AeroList, Part::Check(Check::Transparency)] {
            assert!(vista.enabled(part), "Vista {part:?}");
        }
        assert!(!vista.enabled(Part::Check(Check::ThickLines)), "Thicker lines is 7's");
        // Not an Aero style: nothing of it can be used.
        for style in [BarStyle::Classic, BarStyle::Xp] {
            let q = Properties::new(Sheet::Bevel95, Era::Win2000, Values { bar_style: style, seven_aero: true, ..v });
            for part in [Part::Check(Check::Aero), Part::AeroList, Part::Check(Check::Transparency)] {
                assert!(!q.enabled(part), "{style:?} {part:?}");
            }
        }
    }

    #[test]
    fn each_window_has_its_own_pages_and_settings() {
        assert_eq!(Sheet::Taskbar.pages(), [Page::TaskbarOptions, Page::StartMenuPrograms]);
        assert_eq!(Sheet::Bevel95.pages(), [Page::Bevel95, Page::Theme, Page::OwnTaskbar, Page::Desktop, Page::Programs, Page::Folders, Page::Isos]);
        assert_eq!(title(Sheet::Bevel95, Era::Win2000), "Bevel95 Settings");
        assert_eq!(page_title(Era::Win95, Page::Bevel95), "General");
        assert_eq!(page_title(Era::Win2000, Page::Desktop), "Desktop");
        // Windows' window was opened first; meanwhile Bevel95 Settings changed the look, the
        // size, starting with Windows and the clock. Its Apply must not put the old ones back.
        let opened = values();
        let now = Values { era: Era::Win2000, scale: Scale::whole(3), start_with_windows: true, clock_offset: 60, ..opened };
        let mut taskbar = Properties::new(Sheet::Taskbar, Era::Win95, opened);
        assert!(taskbar.choose(Part::Check(Check::AutoHide)));
        let applied = Sheet::Taskbar.merge(taskbar.values, now);
        assert!(applied.options.auto_hide, "its own choice");
        assert_eq!((applied.era, applied.scale), (Era::Win2000, Scale::whole(3)));
        assert_eq!((applied.start_with_windows, applied.clock_offset), (true, 60));
        // The other way round: Bevel95 Settings leaves the taskbar's options as they are now.
        let now = Values { options: TaskbarOptions { show_clock: false, ..opened.options }, ..opened };
        let mut settings = Properties::new(Sheet::Bevel95, Era::Win95, opened);
        assert!(settings.choose(Part::Look(Era::Win98)));
        let applied = Sheet::Bevel95.merge(settings.values, now);
        assert_eq!((applied.era, applied.options.show_clock), (Era::Win98, false));
    }

    /// An outside review of 2026-12-12, findings 22 and 23: a sheet's OK or Apply puts in only what
    /// the person changed there. During a 3.1 fallback (classic for this run, 3.1 saved) an
    /// unrelated change in either window chooses no style, so the bar writes none; starting with
    /// Windows, switched off in Task Manager while Bevel95 Settings was open, stays off unless its
    /// box was changed; a look chosen in Bevel95 Settings is a choice.
    #[test]
    fn a_sheet_puts_in_only_what_the_person_changed() {
        use crate::theme::BarStyle;
        let opened = Values { era: Era::Win98, bar_style: BarStyle::Classic, start_with_windows: true, ..values() };
        // Task Manager switched starting with Windows off since the window opened.
        let in_effect = Values { start_with_windows: false, ..opened };
        let mut taskbar = Properties::new(Sheet::Taskbar, Era::Win98, opened);
        assert!(taskbar.choose(Part::Check(Check::AutoHide)));
        assert!(!Sheet::Taskbar.style_chosen(taskbar.values, taskbar.opened), "Taskbar Properties offers no style");
        let applied = Sheet::Taskbar.merge_changed(taskbar.values, taskbar.opened, in_effect);
        assert!(applied.options.auto_hide && !applied.start_with_windows);
        // Bevel95 Settings: something else changed (the battery's percentage).
        let mut settings = Properties::new(Sheet::Bevel95, Era::Win98, opened);
        settings.values.battery_percent = !opened.battery_percent;
        assert!(!Sheet::Bevel95.style_chosen(settings.values, settings.opened), "no look chosen");
        let applied = Sheet::Bevel95.merge_changed(settings.values, settings.opened, in_effect);
        assert!(!applied.start_with_windows, "unchanged box: as in effect now (off)");
        assert_eq!((applied.era, applied.bar_style), (Era::Win98, BarStyle::Classic));
        // The box changed: the person's choice.
        settings.values.start_with_windows = false;
        let back_on = Values { start_with_windows: true, ..in_effect };
        assert!(!Sheet::Bevel95.merge_changed(settings.values, settings.opened, back_on).start_with_windows);
        // A look chosen: a choice, put in.
        let mut chosen = Properties::new(Sheet::Bevel95, Era::Win98, opened);
        assert!(chosen.choose(Part::Look(Era::Win2000)));
        assert!(Sheet::Bevel95.style_chosen(chosen.values, chosen.opened));
        assert_eq!(Sheet::Bevel95.merge_changed(chosen.values, chosen.opened, in_effect).era, Era::Win2000);
        // A look that came from outside (the bar's Theme menu) is not this window's choice.
        let mut followed = Properties::new(Sheet::Bevel95, Era::Win98, opened);
        let xp = Values { era: Era::Win2000, bar_style: BarStyle::Xp, ..opened };
        assert!(followed.follow_style(&xp));
        assert!(!Sheet::Bevel95.style_chosen(followed.values, followed.opened));
        // An era alone changed from the bar's Theme menu (98 to 2000, the style classic both
        // times): `follow_style` takes nothing, `follow_look` takes it as come from outside, and a
        // later Apply of something else keeps the look in effect (a review of round 1 of the
        // repairs after an outside review of 2026-12-12).
        let mut era_only = Properties::new(Sheet::Bevel95, Era::Win98, opened);
        let two_thousand = Values { era: Era::Win2000, ..opened };
        assert!(!era_only.follow_style(&two_thousand), "the same style: nothing to follow");
        era_only.follow_look(&two_thousand);
        assert_eq!(era_only.values.era, Era::Win2000);
        assert!(!Sheet::Bevel95.style_chosen(era_only.values, era_only.opened), "not chosen in this window");
    }

    /// The review of brief 112, finding 1: Bevel95 Settings open while the bar is switched from
    /// its Theme menu follows the style in effect, both ways, so its next OK keeps it.
    #[test]
    fn an_open_settings_window_follows_the_bar_style() {
        use crate::theme::BarStyle;
        let classic98 = Values { era: Era::Win98, ..values() };
        let xp = Values { era: Era::Win2000, bar_style: BarStyle::Xp, ..values() };
        // Open in 98; the bar becomes XP; a box changed; OK.
        let mut p = Properties::new(Sheet::Bevel95, Era::Win98, classic98);
        assert!(p.follow_style(&xp));
        assert!(p.choose(Part::Check(Check::StartWithWindows)));
        let applied = Sheet::Bevel95.merge(p.values, xp);
        assert_eq!((applied.era, applied.bar_style), (Era::Win2000, BarStyle::Xp), "XP stays");
        // Open under XP; the bar becomes 98; OK.
        let mut p = Properties::new(Sheet::Bevel95, Era::Win2000, xp);
        assert!(p.follow_style(&classic98));
        let applied = Sheet::Bevel95.merge(p.values, classic98);
        assert_eq!((applied.era, applied.bar_style), (Era::Win98, BarStyle::Classic), "98 stays");
        // Nothing switched: an unapplied choice of the window's own stays.
        let mut p = Properties::new(Sheet::Bevel95, Era::Win98, classic98);
        assert!(p.choose(Part::Look(Era::Win95)));
        assert!(!p.follow_style(&classic98));
        assert_eq!(p.values.era, Era::Win95);
    }

    /// The ways' standard names in full (brief 123: the Theme page gives Drawn as a row of its
    /// own): the field holds every way, in the three looks' letters (MS Sans Serif for 95 and 98,
    /// Tahoma for 2000), its text between the field's edge and its arrow; the field stays inside
    /// the Size group and starts after both labels.
    #[test]
    fn the_drawn_as_field_holds_every_way() {
        for face in [include_str!("../tests/fixtures/ms-sans-serif-11px.font"), include_str!("../tests/fixtures/tahoma-11px.font")] {
            let font = Font::parse(face).unwrap();
            for g in [&THEME_FORM] {
                assert!(g.way_field.right() <= g.size_group.right() - 8, "inside the group");
                for label in [WAY_LIST_LABEL, SIZE_LIST_LABEL] {
                    assert!(SIZE_LABEL_X + font.measure_label(label) + 3 <= g.way_field.x, "after {label}");
                }
                let room = g.way_field.w - 22;
                for quarters in [false, true] {
                    for choice in list_choices(Part::WayList, quarters, BarStyle::Classic) {
                        assert!(font.measure(&choice) <= room, "{choice}: {} of {room}", font.measure(&choice));
                    }
                }
            }
        }
        assert_eq!(Way::ALL.map(Way::title), ["Area average (even)", "Area average, linear light", "Nearest neighbor (sharp, uneven)", "Bilinear (smooth)"]);
    }

    /// Brief 123: the Theme page's parts all lie inside the page, the XP and 7 groups below the
    /// Size group and inside the page, their lines and labels inside their groups, in the three
    /// looks' letters; General keeps Startup and the Clock.
    #[test]
    fn the_theme_page_fits() {
        use crate::theme::BarStyle;
        for face in [include_str!("../tests/fixtures/ms-sans-serif-11px.font"), include_str!("../tests/fixtures/tahoma-11px.font")] {
            let font = Font::parse(face).unwrap();
            let fonts = Fonts { regular: &font, bold: &font };
            for style in [BarStyle::Classic, BarStyle::Xp, BarStyle::Seven] {
                let mut v = values();
                v.bar_style = style;
                if style != BarStyle::Classic {
                    v.era = Era::Win2000;
                }
                let mut p = Properties::new(Sheet::Bevel95, v.era, v);
                p.show_page(THEME);
                assert_eq!(p.current_page(), Page::Theme);
                let l = crate::properties::layout(&p, &fonts);
                let g = theme_form(&p);
                for &(part, r) in &l.parts {
                    if !matches!(part, Part::Tab(_) | Part::TitleHelp | Part::TitleClose | Part::Ok | Part::Cancel | Part::Apply) {
                        assert!(r.x >= PAGE.x + 8 && r.right() <= PAGE.right() - 8 && r.bottom() <= PAGE.bottom() - 8, "{style:?}: {part:?} {r:?}");
                    }
                }
                assert!(g.size_group.bottom() + 8 <= g.style_y, "{style:?}");
                assert!(g.style_y + XP_GROUP_H <= PAGE.bottom() - 8 && g.style_y + SEVEN_GROUP_H <= PAGE.bottom() - 8);
                assert!(36 + font.measure(XP_UPSCALED_NOTE) <= 320 - 8, "the XP line fits its group");
                assert!(l.rect(Part::XpDrawn(true)).is_some() == (style == BarStyle::Xp), "{style:?}");
                assert!(l.rect(Part::Check(Check::ThickLines)).is_some() == (style == BarStyle::Seven), "{style:?}");
                if let (Some(a), Some(b)) = (l.rect(Part::XpDrawn(false)), l.rect(Part::XpDrawn(true))) {
                    assert!(a.right() <= b.x, "the two XP choices side by side");
                }
                // The Look list and its label inside the Look group, the line under the group
                // within the page, the Size group below the line.
                let field = l.rect(Part::LookList).expect("the Look list");
                assert!(g.look_group.contains(field.x, field.y) && field.bottom() + 8 <= g.look_group.bottom(), "{style:?}");
                assert!(SIZE_LABEL_X + font.measure_label(LOOK_LIST_LABEL) + 3 <= field.x);
                assert!(g.note_x + font.measure(SIX_NOTE) <= PAGE.right() - 8, "the line fits");
                assert!(g.look_group.bottom() <= g.note_y && g.note_y + font.height <= g.size_group.y, "{style:?}");
                for choice in p.choices(Part::LookList) {
                    assert!(font.measure(&choice) <= field.w - 22, "{choice}");
                }
                // The 7 group's rows one under the other, inside the group, nothing overlapping.
                if style == BarStyle::Seven {
                    let group = Rect::new(24, g.style_y, 296, SEVEN_GROUP_H);
                    let rows: Vec<Rect> = [Part::Check(Check::Aero), Part::AeroList, Part::Check(Check::Transparency), Part::Check(Check::ThickLines)]
                        .iter()
                        .map(|&part| l.rect(part).unwrap())
                        .collect();
                    for (i, r) in rows.iter().enumerate() {
                        assert!(r.y > group.y + 8 && r.bottom() <= group.bottom() - 2 && r.right() <= group.right() - 4, "{i}: {r:?}");
                        for o in &rows[i + 1..] {
                            assert!(r.right() <= o.x || o.right() <= r.x || r.bottom() <= o.y || o.bottom() <= r.y, "{r:?} {o:?}");
                        }
                    }
                }
            }
            let p = Properties::new(Sheet::Bevel95, Era::Win98, values());
            let l = crate::properties::layout(&p, &fonts);
            assert_eq!(p.current_page(), Page::Bevel95);
            assert!(l.rect(Part::Check(Check::StartWithWindows)).is_some() && l.rect(Part::UsePcTime).is_some());
            assert!(l.rect(Part::SizeList).is_none() && l.rect(Part::LookList).is_none(), "the look is on the Theme page");
        }
        assert_eq!(Sheet::Bevel95.pages()[1], Page::Theme);
        assert_eq!(page_title(Era::Win95, Page::Theme), "Theme");
    }

    /// Brief 123: under XP the Theme page has its own choice, "Exactly as it was, enlarged" or
    /// "Upscaled, smooth" (option buttons, one Tab stop, the arrows, E and U); the Drawn as list
    /// holds the four ways only and is grey while XP is drawn upscaled; nothing of it under the
    /// classic looks or 7.
    #[test]
    fn xp_has_its_own_drawing_choice() {
        use crate::theme::BarStyle;
        let mut v = values();
        v.bar_style = BarStyle::Xp;
        v.era = Era::Win2000;
        v.scale = Scale::from_quarters(10);
        v.xp_upscaled = true;
        let mut p = Properties::new(Sheet::Bevel95, Era::Win2000, v);
        p.show_page(THEME);
        assert!(p.tab_stops().contains(&Part::XpDrawn(true)) && !p.tab_stops().contains(&Part::XpDrawn(false)));
        assert!(!p.enabled(Part::WayList), "upscaled: the ways do not apply");
        assert_eq!(p.choices(Part::WayList).len(), Way::ALL.len());
        assert_eq!(p.arrow(Part::XpDrawn(true), false), Some(Part::XpDrawn(false)));
        assert_eq!((p.access_key('e'), p.access_key('u')), (Some(Part::XpDrawn(false)), Some(Part::XpDrawn(true))));
        assert!(p.choose(Part::XpDrawn(false)));
        assert!(!p.values.xp_upscaled && p.changed);
        assert!(p.enabled(Part::WayList), "exact at a quarter size: the ways apply");
        p.values.scale = Scale::whole(2);
        assert!(!p.enabled(Part::WayList), "a whole size: no way to choose");
        assert!(p.choose(Part::XpDrawn(true)) && p.values.xp_upscaled);
        for style in [BarStyle::Classic, BarStyle::Seven] {
            let mut v = values();
            v.bar_style = style;
            let mut q = Properties::new(Sheet::Bevel95, Era::Win2000, v);
            q.show_page(THEME);
            assert!(!q.enabled(Part::XpDrawn(true)) && !q.tab_stops().iter().any(|s| matches!(s, Part::XpDrawn(_))), "{style:?}");
        }
    }

    /// Whether a check box, option button or Start Menu Settings row shows as ticked or chosen.
    fn shown_on(p: &Properties, part: Part) -> bool {
        let v = &p.values;
        match part {
            Part::Check(c) => p.is_checked(c),
            Part::ListRow(i) => p.is_on(SETTINGS[i]),
            Part::XpDrawn(up) => v.xp_upscaled == up,
            Part::WinKey(k) => v.windows_key == k,
            Part::Lines(s) => v.monitor_lines == s,
            Part::Shown(s) => v.programs == s,
            _ => unreachable!("{part:?}"),
        }
    }

    /// The look's mouse pointers on the General page (2026-12-08): ticked by default; a person's own
    /// scheme unticks it until they tick it (then `Some(true)`, theirs); Windows' accessibility
    /// pointers grey it out whatever the setting; each line fits its group in both looks' letters.
    #[test]
    fn the_pointer_box_has_three_states() {
        use crate::system_pointers::Facts;
        let own = Facts { own_scheme: true, accessibility: false };
        let access = Facts { own_scheme: false, accessibility: true };
        let with = |setting, facts| Properties::new(Sheet::Bevel95, Era::Win98, Values { pointers: PointerChoice::new(setting, facts), ..values() });
        let p = with(None, Facts::default());
        assert!(p.is_checked(Check::Pointers) && p.enabled(Part::Check(Check::Pointers)));
        let mut p = with(None, own);
        assert!(!p.is_checked(Check::Pointers), "the person's own scheme: left alone by default");
        assert!(p.choose(Part::Check(Check::Pointers)));
        assert_eq!(p.values.pointers.setting, Some(true), "ticked by the person");
        assert!(p.is_checked(Check::Pointers) && p.enabled(Part::Apply));
        assert!(p.choose(Part::Check(Check::Pointers)));
        assert_eq!(p.values.pointers.setting, None, "back to what the default gives here: absent again, not `no`");
        assert!(!p.is_checked(Check::Pointers));
        // The review of 2026-12-08, 6: off and on again on a PC where the default is on leaves the
        // setting absent (still "on unless a scheme of the person's own"), never "always on".
        let mut p = with(None, Facts::default());
        assert!(p.choose(Part::Check(Check::Pointers)));
        assert_eq!(p.values.pointers.setting, Some(false), "off differs from the default here");
        assert!(!p.values.pointers.retry);
        assert!(p.choose(Part::Check(Check::Pointers)));
        assert_eq!(p.values.pointers.setting, None);
        assert!(p.values.pointers.retry, "left ticked: the bar tries afresh (the put-them-back route)");
        let mut p = with(Some(false), Facts::default());
        assert!(p.choose(Part::Check(Check::Pointers)));
        assert_eq!(p.values.pointers.setting, None, "an explicit no ticked: absent");
        let mut p = with(Some(true), own);
        assert!(p.choose(Part::Check(Check::Pointers)));
        assert_eq!(p.values.pointers.setting, None, "unticked over the person's own scheme: the default again");
        // The truthful line while the bar stepped aside; the default line once the person ticked
        // the box again (the bar tries afresh at OK or Apply).
        use crate::pointer_rule::Aside;
        for aside in [Aside::OtherProgram, Aside::Unbuildable] {
            let p = with(None, Facts::default());
            let mut choice = p.values.pointers;
            choice.aside = Some(aside);
            assert_eq!(choice.notes().len(), 2);
            assert_ne!(choice.notes(), PointerChoice::new(None, Facts::default()).notes());
            choice.flip();
            choice.flip();
            assert_eq!(choice.notes(), PointerChoice::new(None, Facts::default()).notes());
        }
        for setting in [None, Some(true), Some(false)] {
            let mut p = with(setting, access);
            assert!(!p.is_checked(Check::Pointers) && !p.enabled(Part::Check(Check::Pointers)));
            assert!(!p.choose(Part::Check(Check::Pointers)), "grey: nothing changes");
        }
        assert_eq!(with(None, Facts::default()).access_key('p'), Some(Part::Check(Check::Pointers)));
        let sans = Font::parse(include_str!("../tests/fixtures/ms-sans-serif-11px.font")).unwrap();
        let tahoma = Font::parse(include_str!("../tests/fixtures/tahoma-11px.font")).unwrap();
        for font in [&sans, &tahoma] {
            for facts in [Facts::default(), own, access] {
                for aside in [None, Some(Aside::OtherProgram), Some(Aside::Unbuildable)] {
                    let notes = PointerChoice { aside, ..PointerChoice::new(None, facts) }.notes();
                    for line in notes {
                        assert!(36 + font.measure(line) <= POINTERS_GROUP.right() - 8, "{line}");
                    }
                    // Two lines 13 apart stay above the group's bottom edge.
                    let y = pointers_note_y(notes.len());
                    assert!(y >= POINTERS_CHECK.1 + 15, "under the box's label");
                    assert!(y + 13 * (notes.len() as i32 - 1) + font.height <= POINTERS_GROUP.bottom() - 2, "{notes:?}");
                }
            }
        }
        assert!(SHORTCUTS_GROUP.bottom() <= PAGE.bottom(), "the portable copy's group still fits under it");
        assert!(POINTERS_GROUP.bottom() + 8 == SHORTCUTS_GROUP.y);
    }

    /// Every check box, option button, Start Menu Settings row and drop-down list on every page of
    /// both windows, in each look and style (95, 98, 2000, XP, 7), at size 2 with XP drawn
    /// upscaled: a click on it through the kit's own controller (what the window host does with
    /// the mouse's press and release), Space on it and its access key each change it at once and
    /// turn Apply on. The person's report of 2026-12-08: under XP "Exactly as it was, enlarged"
    /// could not be clicked (the release, Space and the access key left `XpDrawn` out).
    #[test]
    fn every_choice_follows_a_click_space_and_its_key() {
        use crate::theme::BarStyle;
        let sans = Font::parse(include_str!("../tests/fixtures/ms-sans-serif-11px.font")).unwrap();
        let tahoma = Font::parse(include_str!("../tests/fixtures/tahoma-11px.font")).unwrap();
        let looks = [
            (Era::Win95, BarStyle::Classic),
            (Era::Win98, BarStyle::Classic),
            (Era::Win2000, BarStyle::Classic),
            (Era::Win2000, BarStyle::Xp),
            (Era::Win2000, BarStyle::Seven),
        ];
        let mut counted = [0usize; 4];
        for sheet in [Sheet::Taskbar, Sheet::Bevel95] {
            for (era, style) in looks {
                let font = if era == Era::Win2000 { &tahoma } else { &sans };
                let fonts = Fonts { regular: font, bold: font };
                let mut v = values();
                (v.era, v.bar_style, v.xp_upscaled, v.portable, v.desktop) = (era, style, true, true, true);
                for page in 0..sheet.pages().len() {
                    let mut base = Properties::new(sheet, era, v);
                    base.show_page(page);
                    let fresh = || {
                        let mut w = PropertiesWindow::new(base.clone(), &fonts);
                        kit::Form::layout(&mut w, &fonts);
                        w
                    };
                    let parts = fresh().layout.parts.clone();
                    for (part, r) in parts {
                        let what = format!("{sheet:?} {era:?} {style:?} {:?}: {part:?}", base.current_page());
                        if !base.enabled(part) {
                            continue;
                        }
                        if is_list(part) {
                            // Opened by a click, an entry taken by a click on it.
                            let mut w = fresh();
                            let mut ctl = kit::Controller::default();
                            let (x, y) = (r.x + r.w / 2, r.y + r.h / 2);
                            ctl.mouse_down(&mut w, x, y);
                            ctl.mouse_up(&mut w, x, y);
                            assert!(w.props.drop.is_some(), "{what}: the list opens");
                            kit::Form::layout(&mut w, &fonts);
                            let (i, row) = w.layout.parts.iter().filter_map(|&(p, r)| if let Part::DropRow(i) = p { Some((i, r)) } else { None }).next_back().unwrap();
                            let (i, row) = if base.list_chosen(part) == Some(i) { (0, w.layout.rect(Part::DropRow(0)).unwrap()) } else { (i, row) };
                            ctl.mouse_down(&mut w, row.x + 2, row.y + 2);
                            ctl.mouse_up(&mut w, row.x + 2, row.y + 2);
                            assert!(w.props.drop.is_none() && w.props.list_chosen(part) == Some(i) && w.props.enabled(Part::Apply), "{what}: entry {i}");
                            counted[3] += 1;
                            continue;
                        }
                        // (A heading row of Start Menu Settings has no box.)
                        if !part.is_choice() && !matches!(part, Part::ListRow(_)) || !base.clone().choose(part) {
                            continue;
                        }
                        let before = shown_on(&base, part);
                        let expect = if part.is_option() { true } else { !before };
                        // The click: a row of Start Menu Settings on its check box.
                        let mut w = fresh();
                        let (x, y) = if matches!(part, Part::ListRow(_)) { (r.x + 5, r.y + r.h / 2) } else { (r.x + r.w / 2, r.y + r.h / 2) };
                        assert_eq!(kit::Form::hit(&w, x, y), Some(part), "{what}");
                        let mut ctl = kit::Controller::default();
                        ctl.mouse_down(&mut w, x, y);
                        ctl.mouse_up(&mut w, x, y);
                        assert_eq!(shown_on(&w.props, part), expect, "{what}: a click");
                        // (Allow quarter sizes alone, at a whole size, changes nothing to apply.)
                        assert!(w.props.enabled(Part::Apply) || part == Part::Check(Check::QuarterSizes), "{what}: Apply after a click");
                        counted[0] += 1;
                        // Space on it.
                        let mut w = fresh();
                        match part {
                            Part::ListRow(i) => (w.props.focus, w.props.list_sel) = (Part::List, i),
                            _ => w.props.focus = part,
                        }
                        kit::Controller::default().key(&mut w, Key::Space, Mods::default());
                        assert_eq!(shown_on(&w.props, part), expect, "{what}: Space");
                        counted[1] += 1;
                        // Its access key (where the page has no other control with the same one).
                        let key = label_of(era, part).and_then(|label| {
                            let (text, k) = split_access_key(&label);
                            k.and_then(|k| text.chars().nth(k))
                        });
                        if let Some(ch) = key.filter(|&ch| base.access_key(ch) == Some(part)) {
                            let mut w = fresh();
                            kit::Controller::default().access(&mut w, ch);
                            assert_eq!(shown_on(&w.props, part), expect, "{what}: access key {ch}");
                            counted[2] += 1;
                        }
                    }
                }
            }
        }
        // Every kind was reached (clicks, Space, access keys, lists), the XP choice among them.
        assert!(counted.iter().all(|&n| n > 0), "{counted:?}");
    }

    /// The Folders page's hint fits its group in every look's letters (the owner's change of
    /// 2026-11-25: the row only with two tabs or more).
    #[test]
    fn the_tabs_hint_fits_its_group() {
        for face in [include_str!("../tests/fixtures/ms-sans-serif-11px.font"), include_str!("../tests/fixtures/tahoma-11px.font")] {
            let font = Font::parse(face).unwrap();
            for line in TABS_TEXT {
                assert!(36 + font.measure(line) <= TABS_GROUP.right() - 8, "{line}: {}", font.measure(line));
            }
        }
        assert!(TABS_CLOSE_FIELD.bottom() + 9 + 3 * 13 <= TABS_GROUP.bottom(), "three lines fit under the lists");
    }

    /// Brief 112: Windows XP is the looks' fourth choice (since 2026-12-12 the Look list's fifth
    /// entry, after 3.1): it sets the XP bar style with the 2000 look; a classic choice sets the
    /// classic style again; Windows 7 likewise (brief 114); the line under the Look group fits.
    #[test]
    fn windows_xp_is_the_fourth_look() {
        use crate::theme::BarStyle;
        // Always offered since 0.1.8 (hidden in 0.1.7: brief 115).
        let mut p = Properties::new(Sheet::Bevel95, Era::Win98, values());
        p.show_page(THEME);
        let xp = look_parts().iter().position(|&l| l == Part::LookXp).unwrap();
        assert_eq!(look_parts()[xp - 1], Part::Look(Era::Win2000));
        assert!(p.choose_entry(Part::LookList, xp));
        assert_eq!((p.values.era, p.values.bar_style), (Era::Win2000, BarStyle::Xp));
        assert_eq!(p.list_text(Part::LookList), "Windows XP");
        assert!(p.choose(Part::Look(Era::Win98)));
        assert_eq!((p.values.era, p.values.bar_style), (Era::Win98, BarStyle::Classic));
        assert!(p.choose(Part::LookSeven));
        assert_eq!((p.values.era, p.values.bar_style), (Era::Win2000, BarStyle::Seven));
        assert_eq!(p.list_text(Part::LookList), "Windows 7");
        assert!(p.choose(Part::Look(Era::Win95)));
        assert_eq!(p.values.bar_style, BarStyle::Classic);
        assert_eq!(BarStyle::from_setting(BarStyle::Seven.setting()), Some(BarStyle::Seven));
        assert_eq!(crate::config::parse("bar_style = 7\n").0.bar_style, BarStyle::Seven);
        let font = Font::parse(include_str!("../tests/fixtures/tahoma-11px.font")).unwrap();
        let sans = Font::parse(include_str!("../tests/fixtures/ms-sans-serif-11px.font")).unwrap();
        for f in [&font, &sans] {
            assert!(THEME_FORM.note_x + f.measure(SIX_NOTE) <= PAGE.right() - 8, "the line fits");
            assert!(36 + f.measure(XP_UPSCALED_NOTE) <= 320 - 8, "the upscaled line fits");
        }
        assert!(THEME_FORM.size_group.bottom() < PAGE.bottom(), "the groups still fit the page");
    }

    /// Release 0.1.8: Windows XP and 7 are always offered (hidden in 0.1.7 behind `later_looks`,
    /// brief 115): under every classic look the Look list offers them, Vista and 3.1 too; a
    /// `later_looks` line left in a settings.txt changes nothing and warns of nothing.
    #[test]
    fn xp_and_7_are_always_offered() {
        let font = Font::parse(include_str!("../tests/fixtures/tahoma-11px.font")).unwrap();
        let bold = Font::parse(include_str!("../tests/fixtures/tahoma-11px-bold.font")).unwrap();
        let fonts = Fonts { regular: &font, bold: &bold };
        for era in Era::ALL {
            let mut p = Properties::new(Sheet::Bevel95, era, Values { era, ..values() });
            p.show_page(THEME);
            let offered = p.choices(Part::LookList);
            for name in ["Windows XP", "Windows 7", "Windows Vista", "Windows 3.1"] {
                assert!(offered.iter().any(|o| o == name), "{era:?}: {name}");
            }
            let l = crate::properties::layout(&p, &fonts);
            assert_eq!(l.rect(Part::LookList), Some(theme_form(&p).look_field));
            assert_eq!(l.rect(Part::SizeList), Some(theme_form(&p).size_field));
        }
        for line in ["later_looks = yes\n", "later_looks = no\n", "later_looks = maybe\n"] {
            let (config, warnings) = crate::config::parse(line);
            assert!(warnings.is_empty(), "{line}: {warnings:?}");
            assert_eq!(config.bar_style, crate::config::parse("").0.bar_style);
        }
    }

    /// Windows 3.1 (offered since 2026-12-10): the Look list's first entry, in the Theme menu's
    /// order; choosing it sets the 3.1 style over the 95 look; under 3.1 the list shows it (not 95),
    /// whatever era settings.txt has beside it; another look chosen leaves it.
    #[test]
    fn windows_3_1_is_the_first_look() {
        use crate::theme::BarStyle;
        const { assert!(crate::theme::WIN31_OFFERED) };
        let order: Vec<Part> = look_parts();
        assert_eq!(order.len(), crate::theme::LOOKS.len());
        assert_eq!(order[0], Part::LookWin31);
        let mut p = Properties::new(Sheet::Bevel95, Era::Win98, values());
        p.show_page(THEME);
        assert!(p.choose_entry(Part::LookList, 0));
        assert_eq!((p.values.era, p.values.bar_style), (Era::Win95, BarStyle::Win31));
        assert_eq!((p.list_chosen(Part::LookList), p.list_text(Part::LookList).as_str()), (Some(0), "Windows 3.1"));
        assert!(p.choose(Part::Look(Era::Win98)));
        assert_eq!((p.values.era, p.values.bar_style), (Era::Win98, BarStyle::Classic));
        for era in Era::ALL {
            let v = Values { era, bar_style: BarStyle::Win31, ..values() };
            assert_eq!(look_part(&v), Part::LookWin31, "{era:?}");
        }
        // Leaving 3.1 for each other look from the Look group.
        for (part, look) in [
            (Part::Look(Era::Win95), (Era::Win95, BarStyle::Classic)),
            (Part::LookXp, (Era::Win2000, BarStyle::Xp)),
            (Part::LookVista, (Era::Win2000, BarStyle::Vista)),
            (Part::LookSeven, (Era::Win2000, BarStyle::Seven)),
        ] {
            let mut p = Properties::new(Sheet::Bevel95, Era::Win95, Values { era: Era::Win95, bar_style: BarStyle::Win31, ..values() });
            p.show_page(THEME);
            assert!(p.choose(part));
            assert_eq!((p.values.era, p.values.bar_style), look, "{part:?}");
        }
    }

    /// Brief 102: the Desktop page's Monitor Lines group, one Tab stop (the choice in force), its
    /// access keys, the arrows within it, and its value only Bevel95 Settings' to put into effect.
    /// Every choice can be made at every size (the setting is kept for a whole size).
    #[test]
    fn the_desktop_page_chooses_the_monitor_lines() {
        let mut p = Properties::new(Sheet::Bevel95, Era::Win98, values());
        p.show_page(3);
        assert_eq!([p.access_key('f'), p.access_key('l'), p.access_key('m'), p.access_key('r')], Strength::ALL.map(|s| Some(Part::Lines(s))));
        assert_eq!(p.arrow(Part::Lines(Strength::Off), true), Some(Part::Lines(Strength::Light)));
        assert_eq!(p.arrow(Part::Lines(Strength::Strong), true), Some(Part::Lines(Strength::Strong)));
        assert!(p.choose(Part::Lines(Strength::Medium)));
        assert_eq!(p.values.monitor_lines, Strength::Medium);
        assert!(p.enabled(Part::Apply));
        assert!(p.tab_stops().contains(&Part::Lines(Strength::Medium)), "the stop is the choice in force");
        assert_eq!(Sheet::Bevel95.merge(p.values, values()).monitor_lines, Strength::Medium);
        assert_eq!(Sheet::Taskbar.merge(p.values, values()).monitor_lines, Strength::Off, "Windows' window leaves it");
        // At 1.75 too: chosen and kept.
        let mut q = Properties::new(Sheet::Bevel95, Era::Win98, Values { scale: Scale::from_quarters(7), ..values() });
        q.show_page(3);
        assert!(q.choose(Part::Lines(Strength::Strong)) && q.values.monitor_lines == Strength::Strong);
        // Each option button where a click finds it.
        let font = one_glyph_font();
        let l = layout(&p, &Fonts { regular: &font, bold: &font });
        for s in Strength::ALL {
            let r = l.rect(Part::Lines(s)).expect("laid out");
            assert_eq!(l.hit(r.x + 2, r.y + 8), Some(Part::Lines(s)));
        }
    }

    #[test]
    fn the_desktop_page_switches_the_desktop() {
        let mut p = Properties::new(Sheet::Bevel95, Era::Win2000, values());
        p.show_page(3);
        assert_eq!(p.current_page(), Page::Desktop);
        assert_eq!(p.focus, Part::Check(Check::Desktop), "its first control");
        assert_eq!(
            p.tab_stops(),
            [
                Part::Tab(3),
                Part::Check(Check::Desktop),
                Part::Check(Check::WindowsDisplay),
                Part::Lines(Strength::Off),
                Part::Ok,
                Part::Cancel
            ]
        );
        assert_eq!(p.access_key('s'), Some(Part::Check(Check::Desktop)));
        // Desktop Icons... (GitHub issue 18): not in the 98 and 2000 looks (Display Properties >
        // Effects is the place there), nor under the XP style (XP's Customize Desktop is), in any
        // look beneath it; in 95's look below the groups, grayed while the desktop is off.
        let font = one_glyph_font();
        let fonts = Fonts { regular: &font, bold: &font };
        assert_eq!(p.access_key('i'), None);
        assert!(layout(&p, &fonts).rect(Part::DesktopIcons).is_none());
        let mut p98 = Properties::new(Sheet::Bevel95, Era::Win98, values());
        p98.show_page(3);
        assert!(!p98.tab_stops().contains(&Part::DesktopIcons) && layout(&p98, &fonts).rect(Part::DesktopIcons).is_none());
        for era in [Era::Win95, Era::Win2000] {
            let mut xp = Properties::new(Sheet::Bevel95, era, Values { bar_style: BarStyle::Xp, ..values() });
            xp.show_page(3);
            assert!(!xp.has_desktop_icons_button() && !xp.tab_stops().contains(&Part::DesktopIcons), "{era:?} under XP");
            assert!(layout(&xp, &fonts).rect(Part::DesktopIcons).is_none() && xp.access_key('i').is_none());
        }
        {
            let mut q = Properties::new(Sheet::Bevel95, Era::Win95, values());
            q.show_page(3);
            assert_eq!(q.current_page(), Page::Desktop);
            assert!(q.tab_stops().contains(&Part::DesktopIcons));
            assert_eq!(q.access_key('i'), Some(Part::DesktopIcons));
            let r = layout(&q, &fonts).rect(Part::DesktopIcons).expect("laid out");
            assert!(r.y >= LINES_GROUP.bottom() + 8 && r.bottom() <= 361 && r.right() == LINES_GROUP.right(), "{r:?}");
        }
        let off = Properties::new(Sheet::Bevel95, Era::Win95, Values { desktop: false, ..values() });
        assert!(!off.enabled(Part::DesktopIcons));
        // What the desktop's Properties opens: Bevel95's Display Properties unless ticked.
        assert_eq!(p.access_key('o'), Some(Part::Check(Check::WindowsDisplay)));
        assert!(!p.is_checked(Check::WindowsDisplay));
        let mut q = p.clone();
        assert!(q.choose(Part::Check(Check::WindowsDisplay)));
        assert!(q.values.windows_display && q.enabled(Part::Apply));
        assert!(Sheet::Bevel95.merge(q.values, values()).windows_display);
        assert!(!Sheet::Taskbar.merge(q.values, values()).windows_display);
        assert!(p.is_checked(Check::Desktop));
        assert!(p.choose(Part::Check(Check::Desktop)));
        assert!(!p.values.desktop && p.enabled(Part::Apply));
        // The desktop is Bevel95's own: Windows' window leaves it as it is in effect.
        let now = Values { desktop: false, ..values() };
        assert!(!Sheet::Taskbar.merge(values(), now).desktop);
        assert!(Sheet::Bevel95.merge(values(), now).desktop);
    }

    /// A list of programs: "Programs", a folder with `in_folder` programs (the first two
    /// Bevel95's own), then `beside` programs in Programs itself. Every program ticked.
    fn program_rows(in_folder: usize, beside: usize) -> Vec<Row> {
        let mut tree = crate::programs::Folder::default();
        let item = |name: String| crate::programs::Item { target: format!("C:\\{name}.lnk"), name };
        for i in 0..in_folder {
            tree.add(&["Games"], item(format!("Game {i:02}")));
        }
        for i in 0..beside {
            tree.add(&[], item(format!("{} {i:02}", if i % 2 == 0 { "Paint" } else { "Notepad" })));
        }
        tree.sort();
        programs::rows(&tree, None, |item| (matches!(item.name.as_str(), "Game 00" | "Game 01"), None))
    }

    fn ticked(p: &Properties) -> Vec<&str> {
        programs::ticked_places(&p.programs.rows).collect()
    }

    #[test]
    fn the_programs_page_chooses_what_the_menu_shows() {
        let mut p = Properties::new(Sheet::Bevel95, Era::Win98, values());
        p.show_page(4);
        assert_eq!((p.current_page(), p.focus), (Page::Programs, Part::Shown(Shown::Everything)));
        let stops = [Part::Tab(4), Part::Shown(Shown::Everything), Part::Programs, Part::Ok, Part::Cancel];
        assert_eq!(p.tab_stops(), stops);
        assert_eq!(p.access_key('c'), Some(Part::Shown(Shown::Classic)));
        assert_eq!(p.access_key('t'), Some(Part::Shown(Shown::Ticked)));
        assert_eq!(p.arrow(Part::Shown(Shown::Everything), true), Some(Part::Shown(Shown::Classic)));
        p.set_programs(program_rows(3, 2));
        // Rows: 0 Programs, 1 Games, 2 to 4 Game 00 to 02, 5 Notepad 01, 6 Paint 00. With
        // everything, every box is ticked, and the folder is closed.
        assert_eq!(p.program_rows(), [0, 1, 5, 6]);
        assert!((0..7).all(|i| p.row_tick(i) == Tick::On) && !p.changed);
        // The classic programs: Bevel95's own two, and their folder opens to show them.
        assert!(p.choose(Part::Shown(Shown::Classic)) && p.changed);
        assert_eq!(p.program_rows(), [0, 1, 2, 3, 4, 5, 6]);
        assert_eq!(
            [0, 1, 2, 3, 4, 5].map(|i| p.row_tick(i)),
            [Tick::Mixed, Tick::Mixed, Tick::On, Tick::On, Tick::Off, Tick::Off]
        );
        // A box flipped now starts from the classic programs: Notepad joins them, and the
        // choice becomes "Only the programs ticked here".
        assert!(p.choose(Part::ProgramRow(5)) && p.programs.edited);
        assert_eq!(p.values.programs, Shown::Ticked);
        assert_eq!(ticked(&p), ["Games\\Game 00", "Games\\Game 01", "Notepad 01"]);
        assert!(!p.choose(Part::ProgramRow(7)), "no such row");
        // The same from everything: all but the program whose box was flipped.
        assert!(p.choose(Part::Shown(Shown::Everything)) && p.row_tick(4) == Tick::On);
        assert_eq!(ticked(&p).len(), 3, "the ticks themselves wait until a box is flipped");
        assert!(p.choose(Part::ProgramRow(6)));
        assert_eq!((p.values.programs, ticked(&p).len()), (Shown::Ticked, 4));
        // The choice is Bevel95's own: Windows' window leaves it as it is in effect.
        let now = Values { programs: Shown::Classic, ..values() };
        assert_eq!(Sheet::Taskbar.merge(p.values, now).programs, Shown::Classic);
        assert_eq!(Sheet::Bevel95.merge(p.values, now).programs, Shown::Ticked);
    }

    #[test]
    fn a_program_removed_elsewhere_loses_its_tick_here() {
        // Bevel95 Settings is open, showing everything, while Remove Shortcuts/Folders takes a
        // program out of the menu: the window shows the ticked choice, all but that program.
        let mut p = Properties::new(Sheet::Bevel95, Era::Win98, values());
        p.show_page(4);
        p.set_programs(program_rows(3, 2));
        p.programs_removed(&["Games\\Game 01".to_string()]);
        assert_eq!(p.values.programs, Shown::Ticked);
        assert_eq!(ticked(&p), ["Games\\Game 00", "Games\\Game 02", "Notepad 01", "Paint 00"]);
        assert!(!p.changed && !p.programs.edited, "it is in effect already: nothing for Apply to do");
        // A window whose list was never read only takes the choice.
        let mut p = Properties::new(Sheet::Taskbar, Era::Win98, values());
        p.programs_removed(&["Games\\Game 01".to_string()]);
        assert!(p.values.programs == Shown::Ticked && !p.programs.loaded);
    }

    #[test]
    fn a_program_added_elsewhere_gets_its_tick_here() {
        // Bevel95 Settings is open on the classic programs while Add...'s wizard makes a
        // shortcut, and the menu switched to the classic set plus the new program.
        let mut p = Properties::new(Sheet::Bevel95, Era::Win98, Values { programs: Shown::Classic, ..values() });
        p.show_page(4);
        p.set_programs(program_rows(3, 2));
        p.programs_added(&["Paint 00".to_string()], Shown::Ticked);
        assert_eq!(p.values.programs, Shown::Ticked);
        assert_eq!(ticked(&p), ["Games\\Game 00", "Games\\Game 01", "Paint 00"]);
        assert!(!p.changed && !p.programs.edited, "it is in effect already: nothing for Apply to do");
        // A menu that shows everything shows it anyway: the window stays as it is.
        let mut p = Properties::new(Sheet::Bevel95, Era::Win98, Values { programs: Shown::Classic, ..values() });
        p.show_page(4);
        p.set_programs(program_rows(3, 2));
        p.programs_added(&["Paint 00".to_string()], Shown::Everything);
        assert_eq!(p.values.programs, Shown::Classic);
        // A window whose list was never read only takes the choice.
        let mut p = Properties::new(Sheet::Taskbar, Era::Win98, values());
        p.programs_added(&["Paint 00".to_string()], Shown::Ticked);
        assert!(p.values.programs == Shown::Ticked && !p.programs.loaded);
    }

    #[test]
    fn the_list_of_programs_scrolls_opens_and_finds() {
        let mut p = Properties::new(Sheet::Bevel95, Era::Win95, Values { programs: Shown::Ticked, ..values() });
        p.show_page(4);
        p.set_programs(program_rows(3, 2));
        assert_eq!(programs_scroll(&p), None, "four rows show: no scroll bar");
        assert_eq!(program_rows_width(&p), 268);
        p.set_programs(program_rows(20, 30));
        // 52 rows; while the folder is closed 32 show (Programs, Games, 30 programs): a scroll
        // bar of 192, its track 160, the thumb 60 (160 × 12 / 32).
        let scroll = programs_scroll(&p).unwrap();
        assert_eq!((scroll.bar, scroll.total), (Rect::new(290, 149, 16, 192), 32));
        assert_eq!(scroll.thumb(0), Rect::new(290, 165, 16, 60));
        assert_eq!(scroll.thumb(20).bottom(), 325, "at the end the thumb reaches the lower button");
        assert_eq!(scroll.dragged(0, (160 - 60) / 2), 10, "dragged halfway: the middle");
        assert_eq!((scroll.dragged(0, -50), scroll.dragged(0, 500)), (0, 20));
        assert_eq!(program_rows_width(&p), 252);
        // Opened, the folder's 20 rows show too. The selection moves and the rows follow it.
        p.open_program(1, true);
        assert_eq!(programs_scroll(&p).unwrap().total, 52);
        p.move_program(11);
        assert_eq!((p.programs.sel, p.programs.top), (11, 0));
        p.move_program(1);
        assert_eq!((p.programs.sel, p.programs.top), (12, 1));
        p.move_program(100);
        assert_eq!((p.programs.sel, p.programs.top), (51, 40));
        // The folder closes: the list is shorter, the selection (not in it) stays.
        p.open_program(1, false);
        assert_eq!((p.programs.sel, p.programs.top), (51, 20));
        // A selection inside a folder that closes goes to the folder.
        p.open_program(1, true);
        p.programs.sel = 5;
        p.open_program(1, false);
        assert_eq!(p.programs.sel, 1);
        p.open_program(5, true);
        assert!(!p.programs.rows[5].open, "a program is no folder");
        p.move_program(-100);
        assert_eq!((p.programs.sel, p.programs.top), (0, 0));
        // Scrolling leaves the selection.
        p.scroll(100);
        assert_eq!((p.programs.sel, p.programs.top), (0, 20));
        // A letter goes to the next row of that letter that shows, around the end of the list.
        assert!(p.find_program('n') && p.programs.rows[p.programs.sel].name == "Notepad 01");
        assert_eq!(p.programs.top, 2, "scrolled back up so far that it shows, as the first row");
        assert!(p.find_program('N') && p.programs.rows[p.programs.sel].name == "Notepad 03");
        assert!(p.find_program('p') && p.programs.sel == 37, "the first Paint");
        p.move_program(100);
        assert!(p.find_program('p') && p.programs.sel == 0, "around the end: Programs itself");
        assert!(!p.find_program('z'));
        assert!(p.find_program('g') && p.programs.sel == 1, "the folder; its games do not show");
        // Right opens the folder, Right again goes in; Left goes back out, Left again closes.
        p.step_program(true);
        assert!(p.programs.rows[1].open && p.programs.sel == 1);
        p.step_program(true);
        assert_eq!(p.programs.sel, 2);
        p.step_program(true);
        assert_eq!(p.programs.sel, 2, "a program has nothing to open");
        p.step_program(false);
        assert_eq!(p.programs.sel, 1);
        p.step_program(false);
        assert!(!p.programs.rows[1].open && p.programs.sel == 1);
        p.step_program(false);
        assert_eq!(p.programs.sel, 0, "from a closed folder: to Programs");
        // "*" opens a folder with all that is in it.
        p.open_program(0, false);
        assert_eq!(p.program_rows(), [0]);
        p.open_all_programs();
        assert_eq!(p.program_rows().len(), 52);
        // Read again (after a change of look) with fewer programs: the ticks made in the
        // window stay with their programs, the folders stay open, the list keeps its place.
        assert!(p.choose(Part::ProgramRow(2)) && p.row_tick(2) == Tick::Off, "Game 00 unticked");
        p.move_program(100);
        p.refresh_programs(program_rows(3, 2));
        assert_eq!((p.programs.rows.len(), p.programs.sel, p.programs.top), (7, 0, 0));
        assert_eq!([2, 3].map(|i| p.row_tick(i)), [Tick::Off, Tick::On], "Game 00 is still unticked");
        assert!(p.programs.rows[1].open && p.programs.loaded && p.programs.edited);
    }

    #[test]
    fn the_list_of_programs_takes_clicks_and_keys() {
        use crate::kit::Form;
        let font = one_glyph_font();
        let fonts = Fonts { regular: &font, bold: &font };
        let plain = Mods::default();
        let mut w = PropertiesWindow::new(Properties::new(Sheet::Bevel95, Era::Win2000, values()), &fonts);
        w.props.show_page(4);
        w.props.set_programs(program_rows(20, 30));
        w.layout(&fonts);
        // The rows that show: Programs, Games (closed), then the 30 programs. Games stands one
        // step in: its plus box is under Programs' picture (4 to 12), its check box from 19, its
        // picture and name from 35.
        let games = w.rect(Part::ProgramRow(1)).unwrap();
        assert_eq!(games, Rect::new(38, 149 + 16, 252, 16));
        assert_eq!(w.hit(games.x + 40, games.y + 5), Some(Part::ProgramRow(1)));
        w.press(Some(Part::ProgramRow(1)), games.x + 8, games.y + 8);
        assert!(w.props.programs.rows[1].open && w.props.focus == Part::Programs);
        assert_eq!((w.props.program_rows().len(), w.props.programs.sel), (52, 0));
        w.press(Some(Part::ProgramRow(1)), games.x + 8, games.y + 8);
        assert_eq!(w.props.program_rows().len(), 32, "the minus box puts them away again");
        // A click on its name selects it; a double-click there opens it.
        w.press(Some(Part::ProgramRow(1)), games.x + 60, games.y + 8);
        assert_eq!(w.props.programs.sel, 1);
        assert_eq!(w.double_click(games.x + 60, games.y + 8), Some(vec![]));
        assert!(w.props.programs.rows[1].open);
        assert_eq!(w.double_click(games.x + 25, games.y + 8), None, "on its check box: one more press");
        assert_eq!(w.double_click(5, 5), None);
        w.layout(&fonts);
        // The scroll bar: a button, the track (a page), the wheel (three rows), the thumb.
        assert_eq!(w.press(Some(Part::ScrollDown), 0, 0), Press::Hold(Part::ScrollDown));
        assert_eq!(w.props.programs.top, 1);
        w.press(Some(Part::ScrollPageDown), 0, 0);
        assert_eq!(w.props.programs.top, 13);
        w.wheel(1);
        assert_eq!(w.props.programs.top, 10);
        assert_eq!(w.press(Some(Part::ScrollThumb), 0, 0), Press::Grab(Part::ScrollThumb, 10));
        assert!(w.drag(Part::ScrollThumb, 100, 10, 0, 40) && w.props.programs.top == 0);
        w.layout(&fonts);
        // Everything shows. Game 01 stands two steps in, its check box from 38: a click on it
        // takes its tick away, starting from everything, and the choice becomes the ticked
        // programs.
        let game = w.rect(Part::ProgramRow(3)).unwrap();
        assert_eq!(game.y, 149 + 3 * 16);
        w.press(Some(Part::ProgramRow(3)), game.x + 38 + 8, game.y + 8);
        assert_eq!(w.props.values.programs, Shown::Ticked);
        assert_eq!((w.props.row_tick(3), w.props.row_tick(1), w.props.changed), (Tick::Off, Tick::Mixed, true));
        assert_eq!(w.props.programs.sel, 3);
        // Keys in the list: Left goes to the folder; Space on it ticks all of it (it was half
        // ticked), Space again unticks all of it.
        w.key(Key::Left, plain);
        assert_eq!(w.props.programs.sel, 1);
        w.space();
        assert_eq!((w.props.row_tick(1), w.props.row_tick(3)), (Tick::On, Tick::On));
        w.space();
        assert_eq!((w.props.row_tick(1), w.props.row_tick(0)), (Tick::Off, Tick::Mixed));
        // "-" closes it, "+" opens it, Right goes in; "-" on a program does nothing.
        w.typed('-');
        assert!(!w.props.programs.rows[1].open);
        w.typed('+');
        w.key(Key::Right, plain);
        assert_eq!((w.props.programs.rows[1].open, w.props.programs.sel), (true, 2));
        w.typed('-');
        assert_eq!(w.props.program_rows().len(), 52);
        // A letter, End, Page Up, Home; "*" on Programs after "-" brings everything back.
        w.typed('n');
        assert_eq!(w.props.programs.rows[w.props.programs.sel].name, "Notepad 01");
        w.key(Key::End, plain);
        assert_eq!((w.props.programs.sel, w.props.programs.top), (51, 40));
        w.key(Key::PageUp, plain);
        assert_eq!(w.props.programs.sel, 40);
        w.key(Key::Home, plain);
        w.typed('-');
        assert_eq!(w.props.program_rows(), [0]);
        w.typed('*');
        assert_eq!(w.props.program_rows().len(), 52);
    }

    /// A font with one glyph (every character is drawn as it): enough to lay a window out.
    fn one_glyph_font() -> Font {
        let glyph = crate::text::Glyph { ch: '?', advance: 6, ink_x: 0, ink_w: 0, ink: Vec::new() };
        Font::new("test".into(), false, 13, 11, vec![glyph]).unwrap()
    }

    /// Brief 120, step 4: "Thicker lines at larger sizes (Bevel95's own)" stands inside its group
    /// in every look's letters (MS Sans Serif for 95 and 98, Tahoma for 2000): since brief 123 the
    /// Windows 7 group under the Size group on the Theme page, the quarter sizes' box grey.
    #[test]
    fn the_thicker_lines_box_fits_its_group() {
        use crate::kit::Form;
        for (era, face) in [(Era::Win95, "MS Sans Serif"), (Era::Win98, "MS Sans Serif"), (Era::Win2000, "Tahoma")] {
            let font = crate::text::stored(face, 11, false).unwrap();
            let fonts = Fonts { regular: &font, bold: &font };
            let mut v = values();
            v.era = era;
            v.bar_style = BarStyle::Seven;
            let mut w = PropertiesWindow::new(Properties::new(Sheet::Bevel95, era, v), &fonts);
            w.props.show_page(THEME);
            w.layout(&fonts);
            let r = w.rect(Part::Check(Check::ThickLines)).expect("shown under 7");
            assert!(!w.props.enabled(Part::Check(Check::QuarterSizes)), "{era:?}: the quarter sizes' box grey");
            let group = Rect::new(24, theme_form(&w.props).style_y, 296, SEVEN_GROUP_H);
            assert!(group.contains(r.x, r.y) && r.bottom() <= group.bottom());
            assert!(r.right() <= group.right() - 4, "{era:?}: the label ends at {}, the group at {}", r.right(), group.right());
        }
    }

    #[test]
    fn ctrl_tab_turns_each_windows_own_pages() {
        use crate::kit::Form;
        let font = one_glyph_font();
        let fonts = Fonts { regular: &font, bold: &font };
        let ctrl = Mods { shift: false, ctrl: true };
        let mut taskbar = PropertiesWindow::new(Properties::new(Sheet::Taskbar, Era::Win95, values()), &fonts);
        assert_eq!(taskbar.layout.tabs.len(), 2, "Windows' two pages, and no tab of ours");
        taskbar.key(Key::Tab, ctrl);
        assert_eq!((taskbar.props.page, taskbar.props.focus), (1, Part::Add));
        taskbar.key(Key::Tab, ctrl);
        assert_eq!(taskbar.props.page, 0, "and round again");
        let mut settings = PropertiesWindow::new(Properties::new(Sheet::Bevel95, Era::Win95, values()), &fonts);
        assert_eq!((settings.layout.title, settings.layout.tabs.len()), ("Bevel95 Settings", 7));
        settings.key(Key::Tab, ctrl);
        assert_eq!((settings.props.current_page(), settings.props.focus), (Page::Theme, Part::LookList));
        settings.key(Key::Tab, ctrl);
        let focus = Part::WinKey(WindowsKey::Find);
        assert_eq!((settings.props.current_page(), settings.props.focus), (Page::OwnTaskbar, focus));
        // Laid out again (the window host does that after every event), the box takes clicks
        // on its label too.
        settings.layout(&fonts);
        let r = settings.rect(Part::Check(Check::Group)).unwrap();
        assert_eq!(settings.hit(r.x + 20, r.y + 5), Some(Part::Check(Check::Group)));
        settings.key(Key::Tab, ctrl);
        assert_eq!((settings.props.current_page(), settings.props.focus), (Page::Desktop, Part::Check(Check::Desktop)));
        settings.key(Key::Tab, Mods { shift: true, ctrl: true });
        settings.key(Key::Tab, Mods { shift: true, ctrl: true });
        settings.key(Key::Tab, Mods { shift: true, ctrl: true });
        assert_eq!(settings.props.current_page(), Page::Bevel95);
    }

    /// Bevel95 Settings (and Taskbar Properties) paints in every look the bar can open it
    /// under: each era, each bar style, the classic picture and Windows 7's frame over a
    /// glass picture not read yet (1x1, as the host starts it) and over one at size, with
    /// the era theme and with Windows 7's dialogs theme and letters. The bar's right-click
    /// menu opens Settings into whichever of these the look is (2026-12-19: it crashed the
    /// program on Athrio's PC).
    #[test]
    fn settings_paints_in_every_look() {
        use crate::kit::Form;
        let classic_font = one_glyph_font();
        let tahoma = crate::text::tahoma_cleartype(false).clone();
        let tahoma_bold = crate::text::tahoma_cleartype(true).clone();
        let font_sets = [
            Fonts { regular: &classic_font, bold: &classic_font },
            Fonts { regular: &tahoma, bold: &tahoma_bold },
        ];
        for sheet in [Sheet::Bevel95, Sheet::Taskbar] {
            for era in [Era::Win95, Era::Win98, Era::Win2000] {
                for style in [BarStyle::Classic, BarStyle::Xp, BarStyle::Vista, BarStyle::Seven] {
                    for fonts in &font_sets {
                        let mut v = values();
                        v.era = era;
                        v.bar_style = style;
                        let mut w = PropertiesWindow::new(Properties::new(sheet, era, v), fonts);
                        for page in 0..sheet.pages().len() {
                            w.props.show_page(page);
                            w.layout(fonts);
                            for seven in [
                                None,
                                Some(crate::aero_controls::Glass {
                                    glass: Framebuffer::new(1, 1, 0xFF00_0000),
                                    at: (0, 0),
                                    screen: (1920, 1080),
                                    basic: false,
                                    active: true,
                                    era: crate::aero_frame::Era::Seven,
                                }),
                                Some(crate::aero_controls::Glass {
                                    glass: Framebuffer::new(800, 600, 0xFF20_4060),
                                    at: (10, 10),
                                    screen: (1920, 1080),
                                    basic: true,
                                    active: false,
                                    era: crate::aero_frame::Era::Vista,
                                }),
                            ] {
                                w.seven = seven;
                                let (width, height) = w.size();
                                for theme in [crate::theme::theme(era), &crate::theme::WIN7_DIALOGS] {
                                    let mut fb = Framebuffer::new(width, height, 0);
                                    w.paint(&mut fb, theme, fonts);
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn pictures_have_the_right_sizes() {
        let mut all: Vec<&Picture> =
            vec![&IE4_CUSTOMIZE_ICON, &IE4_DOCUMENTS_ICON, &W2K_CUSTOMIZE_ICON, &W2K_CLEAR_ICON];
        for set in [&W95_PREVIEW, &IE4_PREVIEW, &W2K_PREVIEW] {
            all.extend([&set.window, &set.start_large, &set.start_small, &set.taskbar, &set.taskbar_no_clock]);
        }
        for pic in all {
            assert_eq!(pic.rgb.len() as i32, pic.w * pic.h * 3);
        }
    }
}
