//! The classic Control Panel, for every look Bevel95 wears, each in its own era's dress
//! (lot 9, 2026-12-17): 3.1's Program Manager-style icon window, 95's plain Explorer grid,
//! 98/2000 with the web-view pane, XP's category view over the blue pane (Classic View one
//! switch away, in the pane as XP had it), Vista's Control Panel Home with its tasks pane,
//! search box and breadcrumb (Classic View likewise), and 7's home with search, breadcrumb
//! and the "View by: Category / Large icons / Small icons" switch. Vista and 7 name their
//! categories as they named them, not as XP did.
//!
//! What an applet does when opened (`Action`):
//!
//! - `Own`: Bevel95 already has the window (Display Properties `display`, Add/Remove Programs
//!   `appwiz`, Date/Time Properties `datetime`, Taskbar Properties `properties`). Those windows
//!   live in the bar's process today, so the host first looks for a sibling program of that name
//!   beside itself (`OwnScreen::sibling_exe`) and, finding none, opens today's real equivalent
//!   (`OwnScreen::fallback`). Nothing is faked: the fallback is the genuine Windows applet.
//! - `Real`: today's Windows opens it: `control /name Microsoft.X`, a `.cpl` through
//!   `control.exe`, an `ms-settings:` page, or a system program (`devmgmt.msc`, ...). Opening a
//!   settings page is all this ever does; no registry value and no system file is touched.
//! - `Unavailable`: the applet is gone from today's Windows and has no honest equivalent (3.1's
//!   MIDI Mapper, PC Card, Infrared). It is listed, grayed in the status line with the reason,
//!   and opening it says so instead of pretending.
//!
//! The catalogue is filtered by look, with each era's own names ("Add/Remove Programs" becomes
//! "Programs and Features", "Accessibility Options" becomes "Ease of Access Center", ...). The
//! categories are XP's, as XP's category view named them; Vista and 7 kept near enough the same
//! grouping for the list to stay truthful. The applet and category pictures are the era's
//! own, from the person's asset pack (`era_icons`, lot 10: no generic icons in the Windows
//! eras); only in the no-pack mode do they fall back to the pictures drawn here by code, in
//! the spirit of each thing (a monitor, a mouse, a speaker). No Microsoft picture is copied
//! into the repository either way. The window's own title picture is the pack's Control
//! Panel icon where the pack has one, else the core's existing picture (`window_icons`).
//!
//! `Era` knows only 95, 98 and 2000 and `BarStyle` carries XP, Vista, 7 and 3.1, so this module
//! has its own `Look` for the seven Control Panels and maps a running look onto it (`Look::of`).

use crate::fb::{Framebuffer, Icon, Rect};
use crate::kit::{Effect, Form, Key, Mods, Pointer, Press};
use crate::text::Fonts;
use crate::theme::{BarStyle, Era, Theme, rgb};
use crate::window::{self, ButtonLook, Frame, TitleButton};
use crate::window_icons::{self, ClassicWindow};

pub const TITLE: &str = "Control Panel";

/// Which Windows' Control Panel this is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Look {
    Win31,
    Win95,
    Win98,
    Win2000,
    Xp,
    Vista,
    Seven,
}

impl Look {
    pub const ALL: [Look; 7] = [Look::Win31, Look::Win95, Look::Win98, Look::Win2000, Look::Xp, Look::Vista, Look::Seven];

    /// The Control Panel of a running look: the bar style names the later and the earlier
    /// Windows, the classic style leaves the era to say which.
    pub const fn of(era: Era, style: BarStyle) -> Look {
        match style {
            BarStyle::Win31 => Look::Win31,
            BarStyle::Xp => Look::Xp,
            BarStyle::Vista => Look::Vista,
            BarStyle::Seven => Look::Seven,
            BarStyle::Classic => match era {
                Era::Win95 => Look::Win95,
                Era::Win98 => Look::Win98,
                Era::Win2000 => Look::Win2000,
            },
        }
    }

    /// The era whose frame and colours paint this Control Panel (as the rest of Bevel95 paints
    /// under each style: XP, Vista and 7 over the 2000 look, 3.1 borrowing 95's windows).
    pub const fn era(self) -> Era {
        match self {
            Look::Win31 | Look::Win95 => Era::Win95,
            Look::Win98 => Era::Win98,
            Look::Win2000 | Look::Xp | Look::Vista | Look::Seven => Era::Win2000,
        }
    }

    pub const fn title(self) -> &'static str {
        match self {
            Look::Win31 => "Windows 3.1",
            Look::Win95 => "Windows 95",
            Look::Win98 => "Windows 98",
            Look::Win2000 => "Windows 2000",
            Look::Xp => "Windows XP",
            Look::Vista => "Windows Vista",
            Look::Seven => "Windows 7",
        }
    }

    /// Its bit in an applet's `looks` mask.
    pub const fn bit(self) -> u8 {
        match self {
            Look::Win31 => 1 << 0,
            Look::Win95 => 1 << 1,
            Look::Win98 => 1 << 2,
            Look::Win2000 => 1 << 3,
            Look::Xp => 1 << 4,
            Look::Vista => 1 << 5,
            Look::Seven => 1 << 6,
        }
    }

    /// XP, Vista and 7 opened an applet with one click, as a link; the classic Control Panel
    /// (and 3.1's) wanted a double-click, as Explorer did.
    pub const fn single_click(self) -> bool {
        matches!(self, Look::Xp | Look::Vista | Look::Seven)
    }

    /// How it first shows: XP, Vista and 7 opened on their category home; the rest, the grid.
    pub const fn default_view(self) -> View {
        match self {
            Look::Xp | Look::Vista | Look::Seven => View::Categories,
            _ => View::Grid,
        }
    }

    /// Vista and 7 had a search box in the Control Panel; the earlier ones did not.
    pub const fn has_search(self) -> bool {
        matches!(self, Look::Vista | Look::Seven)
    }

    /// A category's name as this era's home page called it.
    pub const fn category_title(self, category: Category) -> &'static str {
        match (self, category) {
            (Look::Vista, Category::Security) => "Security",
            (Look::Seven, Category::Security) => "System and Security",
            (Look::Vista | Look::Seven, Category::Appearance) => "Appearance and Personalization",
            (Look::Vista | Look::Seven, Category::PrintersHardware) => "Hardware and Sound",
            (Look::Vista | Look::Seven, Category::NetworkInternet) => "Network and Internet",
            (Look::Seven, Category::UserAccounts) => "User Accounts and Family Safety",
            (Look::Vista | Look::Seven, Category::Programs) => "Programs",
            (Look::Vista | Look::Seven, Category::DateTimeLanguage) => "Clock, Language, and Region",
            (Look::Vista | Look::Seven, Category::SoundsSpeech) => "Sound and Speech",
            (Look::Vista | Look::Seven, Category::Accessibility) => "Ease of Access",
            (Look::Vista, Category::Performance) => "System and Maintenance",
            (Look::Seven, Category::Performance) => "System and Maintenance",
            _ => category.title(),
        }
    }
}

/// XP's Control Panel categories, in XP's order (Security Center came with SP2, first).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Category {
    Security,
    Appearance,
    PrintersHardware,
    NetworkInternet,
    UserAccounts,
    Programs,
    DateTimeLanguage,
    SoundsSpeech,
    Accessibility,
    Performance,
}

impl Category {
    pub const ALL: [Category; 10] = [
        Category::Security,
        Category::Appearance,
        Category::PrintersHardware,
        Category::NetworkInternet,
        Category::UserAccounts,
        Category::Programs,
        Category::DateTimeLanguage,
        Category::SoundsSpeech,
        Category::Accessibility,
        Category::Performance,
    ];

    pub const fn title(self) -> &'static str {
        match self {
            Category::Security => "Security Center",
            Category::Appearance => "Appearance and Themes",
            Category::PrintersHardware => "Printers and Other Hardware",
            Category::NetworkInternet => "Network and Internet Connections",
            Category::UserAccounts => "User Accounts",
            Category::Programs => "Add or Remove Programs",
            Category::DateTimeLanguage => "Date, Time, Language, and Regional Options",
            Category::SoundsSpeech => "Sounds, Speech, and Audio Devices",
            Category::Accessibility => "Accessibility Options",
            Category::Performance => "Performance and Maintenance",
        }
    }

    /// The category's slug in the asset pack (`icons/category-<slug>`).
    pub const fn slug(self) -> &'static str {
        match self {
            Category::Security => "security",
            Category::Appearance => "appearance",
            Category::PrintersHardware => "printers-hardware",
            Category::NetworkInternet => "network-internet",
            Category::UserAccounts => "user-accounts",
            Category::Programs => "programs",
            Category::DateTimeLanguage => "date-time-language",
            Category::SoundsSpeech => "sounds-speech",
            Category::Accessibility => "accessibility",
            Category::Performance => "performance",
        }
    }

    /// The line under the title in XP's category view.
    pub const fn blurb(self) -> &'static str {
        match self {
            Category::Security => "Firewall, updates and protection",
            Category::Appearance => "Themes, wallpaper, screen saver and display",
            Category::PrintersHardware => "Printers, mouse, keyboard and devices",
            Category::NetworkInternet => "Connections, Internet and sharing",
            Category::UserAccounts => "Accounts, passwords and sign-in",
            Category::Programs => "Install, change or remove programs",
            Category::DateTimeLanguage => "Clock, region, language and formats",
            Category::SoundsSpeech => "Volume, sounds, speech and audio",
            Category::Accessibility => "Magnifier, narrator and ease of access",
            Category::Performance => "System, power, backup and tools",
        }
    }
}

/// A window Bevel95 already has, that an applet stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OwnScreen {
    /// Display Properties (`crate::display`).
    Display,
    /// Add/Remove Programs (`crate::appwiz`).
    AddRemovePrograms,
    /// Date/Time Properties (`crate::datetime`).
    DateTime,
    /// Taskbar and Start Menu Properties (`crate::properties`).
    TaskbarSettings,
    /// Mouse Properties (`crate::applet_screens`, lot 4).
    Mouse,
    /// Keyboard Properties (`crate::applet_screens`, lot 4).
    Keyboard,
    /// Sounds (`crate::applet_screens`, lot 4).
    Sounds,
    /// Accessibility Options / Ease of Access (`crate::applet_screens`, lot 4).
    Accessibility,
}

impl OwnScreen {
    pub const fn title(self) -> &'static str {
        match self {
            OwnScreen::Display => "Display Properties",
            OwnScreen::AddRemovePrograms => "Add/Remove Programs",
            OwnScreen::DateTime => "Date/Time Properties",
            OwnScreen::TaskbarSettings => "Taskbar and Start Menu Properties",
            OwnScreen::Mouse => "Mouse Properties",
            OwnScreen::Keyboard => "Keyboard Properties",
            OwnScreen::Sounds => "Sounds",
            OwnScreen::Accessibility => "Accessibility Options",
        }
    }

    /// The sibling program the host launches when one stands beside it. None ships yet (the
    /// windows live in the bar's process); the name is the route a future split would take, and
    /// until then `fallback` opens today's real applet.
    pub const fn sibling_exe(self) -> &'static str {
        match self {
            OwnScreen::Display => "display-properties.exe",
            OwnScreen::AddRemovePrograms => "add-remove-programs.exe",
            OwnScreen::DateTime => "date-time-properties.exe",
            OwnScreen::TaskbarSettings => "taskbar-properties.exe",
            // The Control Panel host paints these itself (lot 4); the names are the route a
            // split would take, and `fallback` is today's real applet.
            OwnScreen::Mouse => "mouse-properties.exe",
            OwnScreen::Keyboard => "keyboard-properties.exe",
            OwnScreen::Sounds => "sounds-properties.exe",
            OwnScreen::Accessibility => "accessibility-options.exe",
        }
    }

    /// Today's real equivalent, opened when no sibling program is there.
    pub const fn fallback(self) -> Real {
        match self {
            OwnScreen::Display => Real::ControlArgs("desk.cpl"),
            OwnScreen::AddRemovePrograms => Real::ControlArgs("appwiz.cpl"),
            OwnScreen::DateTime => Real::ControlArgs("timedate.cpl"),
            OwnScreen::TaskbarSettings => Real::ControlName("Microsoft.TaskbarandStartMenu"),
            OwnScreen::Mouse => Real::ControlName("Microsoft.Mouse"),
            OwnScreen::Keyboard => Real::ControlName("Microsoft.Keyboard"),
            OwnScreen::Sounds => Real::ControlName("Microsoft.Sound"),
            OwnScreen::Accessibility => Real::ControlName("Microsoft.EaseOfAccessCenter"),
        }
    }
}

/// A settings page of today's Windows, and how it is asked for. The host resolves system
/// programs in the system folder (never the working folder) and starts them with ShellExecute.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Real {
    /// `control.exe /name Microsoft.X` (the canonical name Vista and 7 gave the applet).
    ControlName(&'static str),
    /// `control.exe <args>`: a `.cpl` file (a `,,n` suffix picks its tab), or one of control's
    /// own words (`fonts`, `printers`, `schedtasks`, `admintools`).
    ControlArgs(&'static str),
    /// An `ms-settings:` page, where today's Windows moved the setting.
    MsSettings(&'static str),
    /// A program or console in the system folder (`devmgmt.msc`, `odbcad32.exe`, ...).
    SystemProgram(&'static str),
}

impl Real {
    /// The command as a person would type it (the status line, the log, the tests).
    pub fn describe(self) -> String {
        match self {
            Real::ControlName(name) => format!("control /name {name}"),
            Real::ControlArgs(args) => format!("control {args}"),
            Real::MsSettings(page) => format!("ms-settings:{page}"),
            Real::SystemProgram(program) => program.to_string(),
        }
    }
}

/// What opening an applet does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Bevel95's own window, by sibling program if present, else its real equivalent.
    Own(OwnScreen),
    /// Today's real settings page.
    Real(Real),
    /// Gone, with no honest equivalent: why, in plain words.
    Unavailable(&'static str),
}

impl Action {
    /// Whether opening it can do anything at all.
    pub const fn available(self) -> bool {
        !matches!(self, Action::Unavailable(_))
    }
}

/// The little picture an applet wears, drawn by code in `draw_icon` (no copied art).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IconKind {
    Monitor,
    Palette,
    Mouse,
    Keyboard,
    Speaker,
    Clock,
    Programs,
    Computer,
    Font,
    Printer,
    Network,
    User,
    Battery,
    Globe,
    Accessibility,
    Internet,
    Controller,
    Camera,
    Calendar,
    Tools,
    Folder,
    Check,
    Shield,
    Backup,
    Key,
    Chip,
    Firewall,
    Disc,
    Speech,
    Search,
    Recovery,
    Sync,
    Phone,
    Hardware,
    Mail,
    Database,
    Sliders,
}

/// One Control Panel applet in one era. The same `id` may appear again for another era with
/// that era's name and action; the `looks` masks of one id never overlap.
#[derive(Clone, Copy, Debug)]
pub struct Applet {
    /// Stable across eras ("display", "programs", ...).
    pub id: &'static str,
    /// The name this era showed.
    pub name: &'static str,
    pub category: Category,
    /// The looks it appears in (`Look::bit` mask).
    pub looks: u8,
    pub icon: IconKind,
    pub action: Action,
    /// One line saying what it is for (the list view and the status line).
    pub about: &'static str,
}

const W31: u8 = 1 << 0;
const W95: u8 = 1 << 1;
const W98: u8 = 1 << 2;
const W2000: u8 = 1 << 3;
const WXP: u8 = 1 << 4;
const WVISTA: u8 = 1 << 5;
const W7: u8 = 1 << 6;
/// 95, 98 and 2000.
const CLASSIC: u8 = W95 | W98 | W2000;
/// Vista and 7.
const AERO: u8 = WVISTA | W7;
/// Every look from 95 on.
const FROM95: u8 = CLASSIC | WXP | AERO;
/// Every look from 98 on.
const FROM98: u8 = W98 | W2000 | WXP | AERO;
/// Every look from 2000 on.
const FROM2000: u8 = W2000 | WXP | AERO;

const fn a(id: &'static str, name: &'static str, category: Category, looks: u8, icon: IconKind, action: Action, about: &'static str) -> Applet {
    Applet { id, name, category, looks, icon, action, about }
}
const fn ms(name: &'static str) -> Action {
    Action::Real(Real::ControlName(name))
}
const fn cpl(args: &'static str) -> Action {
    Action::Real(Real::ControlArgs(args))
}
const fn mss(page: &'static str) -> Action {
    Action::Real(Real::MsSettings(page))
}
const fn sys(program: &'static str) -> Action {
    Action::Real(Real::SystemProgram(program))
}
const fn own(screen: OwnScreen) -> Action {
    Action::Own(screen)
}
const fn gone(why: &'static str) -> Action {
    Action::Unavailable(why)
}

use Category as C;
use IconKind as I;

/// Every applet of every era. Within one look they show in this order (the classic Control
/// Panel sorted by name; XP's categories keep their own order inside a category).
#[rustfmt::skip]
pub static APPLETS: &[Applet] = &[
    // Appearance and Themes
    a("display", "Display", C::Appearance, W31 | CLASSIC | WXP, I::Monitor, own(OwnScreen::Display), "Wallpaper, screen saver, appearance and settings"),
    a("display", "Personalization", C::Appearance, AERO, I::Palette, ms("Microsoft.Personalization"), "Theme, desktop background, window color and sounds"),
    a("color", "Color", C::Appearance, W31, I::Palette, own(OwnScreen::Display), "The colors of windows, text and buttons"),
    a("desktop", "Desktop", C::Appearance, W31, I::Monitor, own(OwnScreen::Display), "Wallpaper, pattern and screen saver"),
    a("taskbar", "Taskbar and Start Menu", C::Appearance, CLASSIC | WXP, I::Sliders, own(OwnScreen::TaskbarSettings), "Taskbar, Start menu and notification area"),
    a("taskbar", "Taskbar and Start Menu", C::Appearance, AERO, I::Sliders, ms("Microsoft.TaskbarandStartMenu"), "Taskbar, Start menu and notification area"),
    a("folder-options", "Folder Options", C::Appearance, FROM2000 & !AERO, I::Folder, cpl("folders"), "How folders look and open"),
    a("folder-options", "Folder Options", C::Appearance, AERO, I::Folder, ms("Microsoft.FolderOptions"), "How folders look and open"),
    a("fonts", "Fonts", C::Appearance, W31 | CLASSIC | WXP, I::Font, cpl("fonts"), "The fonts installed on this computer"),
    a("fonts", "Fonts", C::Appearance, AERO, I::Font, ms("Microsoft.Fonts"), "The fonts installed on this computer"),
    a("gadgets", "Windows Sidebar Properties", C::Appearance, WVISTA, I::Sliders, cpl("sidebar.cpl"), "Sidebar and its gadgets"),
    a("gadgets", "Desktop Gadgets", C::Appearance, W7, I::Sliders, ms("Microsoft.DesktopGadgets"), "Gadgets on the desktop"),
    a("notification-icons", "Notification Area Icons", C::Appearance, W7, I::Check, ms("Microsoft.NotificationAreaIcons"), "Which icons show by the clock"),
    a("color-management", "Color Management", C::Appearance, AERO, I::Palette, ms("Microsoft.ColorManagement"), "Color profiles for screens and printers"),
    a("display-settings", "Display", C::Appearance, AERO, I::Monitor, ms("Microsoft.Display"), "Resolution, orientation and multiple displays"),
    // Printers and Other Hardware
    a("printers", "Printers", C::PrintersHardware, W31 | CLASSIC, I::Printer, cpl("printers"), "Printers installed on this computer"),
    a("printers", "Printers and Faxes", C::PrintersHardware, WXP, I::Printer, cpl("printers"), "Printers and fax devices"),
    a("printers", "Printers", C::PrintersHardware, WVISTA, I::Printer, ms("Microsoft.Printers"), "Printers installed on this computer"),
    a("printers", "Devices and Printers", C::PrintersHardware, W7, I::Printer, ms("Microsoft.DevicesAndPrinters"), "Devices and printers connected to this computer"),
    a("mouse", "Mouse", C::PrintersHardware, W31 | CLASSIC | WXP, I::Mouse, own(OwnScreen::Mouse), "Buttons, pointers, wheel and speed"),
    a("mouse", "Mouse", C::PrintersHardware, AERO, I::Mouse, own(OwnScreen::Mouse), "Buttons, pointers, wheel and speed"),
    a("keyboard", "Keyboard", C::PrintersHardware, W31 | CLASSIC | WXP, I::Keyboard, own(OwnScreen::Keyboard), "Repeat rate, cursor blink and hardware"),
    a("keyboard", "Keyboard", C::PrintersHardware, AERO, I::Keyboard, own(OwnScreen::Keyboard), "Repeat rate, cursor blink and hardware"),
    a("game-controllers", "Game Controllers", C::PrintersHardware, FROM95 & !AERO, I::Controller, cpl("joy.cpl"), "Joysticks and game pads, tested and calibrated"),
    a("game-controllers", "Game Controllers", C::PrintersHardware, AERO, I::Controller, ms("Microsoft.GameControllers"), "Joysticks and game pads, tested and calibrated"),
    a("scanners-cameras", "Scanners and Cameras", C::PrintersHardware, W98 | W2000 | WXP, I::Camera, cpl("sticpl.cpl"), "Scanners and digital cameras"),
    a("scanners-cameras", "Scanners and Cameras", C::PrintersHardware, AERO, I::Camera, ms("Microsoft.ScannersAndCameras"), "Scanners and digital cameras"),
    a("add-hardware", "Add New Hardware", C::PrintersHardware, CLASSIC, I::Hardware, cpl("hdwwiz.cpl"), "Install hardware Windows did not find"),
    a("add-hardware", "Add Hardware", C::PrintersHardware, WXP | AERO, I::Hardware, cpl("hdwwiz.cpl"), "Install hardware Windows did not find"),
    a("phone-modem", "Modems", C::PrintersHardware, CLASSIC, I::Phone, cpl("telephon.cpl"), "Modems and dialing rules"),
    a("phone-modem", "Phone and Modem Options", C::PrintersHardware, WXP, I::Phone, cpl("telephon.cpl"), "Modems, dialing rules and area codes"),
    a("phone-modem", "Phone and Modem", C::PrintersHardware, AERO, I::Phone, ms("Microsoft.PhoneAndModem"), "Modems, dialing rules and area codes"),
    a("power", "Power Management", C::PrintersHardware, W98, I::Battery, cpl("powercfg.cpl"), "When the screen and disks turn off"),
    a("power", "Power Options", C::PrintersHardware, W2000 | WXP, I::Battery, cpl("powercfg.cpl"), "Power plans, sleep and battery"),
    a("power", "Power Options", C::PrintersHardware, AERO, I::Battery, ms("Microsoft.PowerOptions"), "Power plans, sleep and battery"),
    a("autoplay", "AutoPlay", C::PrintersHardware, AERO, I::Disc, ms("Microsoft.AutoPlay"), "What happens when media or a device is inserted"),
    a("pen-touch", "Pen and Touch", C::PrintersHardware, AERO, I::Check, ms("Microsoft.PenAndTouch"), "Pen buttons, flicks and touch"),
    a("tablet-pc", "Tablet PC Settings", C::PrintersHardware, AERO, I::Monitor, ms("Microsoft.TabletPCSettings"), "Handedness, calibration and display"),
    a("biometric", "Biometric Devices", C::PrintersHardware, W7, I::User, ms("Microsoft.BiometricDevices"), "Fingerprint and other biometric devices"),
    a("location-sensors", "Location and Other Sensors", C::PrintersHardware, W7, I::Globe, ms("Microsoft.LocationAndOtherSensors"), "Sensors that report where this computer is"),
    a("mobility", "Windows Mobility Center", C::PrintersHardware, AERO, I::Battery, ms("Microsoft.MobilityCenter"), "Brightness, volume, battery and presentation"),
    a("pc-card", "PC Card (PCMCIA)", C::PrintersHardware, W95 | W98, I::Chip, gone("PC Card slots are gone from today's Windows"), "PC Card slots and their cards"),
    a("infrared", "Infrared", C::PrintersHardware, W98 | W2000 | WXP, I::Network, gone("Infrared transfer is gone from today's Windows"), "Infrared links to other devices"),
    a("ports", "Ports", C::PrintersHardware, W31, I::Chip, gone("Serial and parallel port settings live in Device Manager now"), "Serial and parallel ports"),
    a("drivers", "Drivers", C::PrintersHardware, W31, I::Chip, gone("Drivers are managed in Device Manager now"), "Installed device drivers"),
    // Network and Internet Connections
    a("network", "Network", C::NetworkInternet, W31 | W95 | W98, I::Network, cpl("ncpa.cpl"), "Network adapters, protocols and sharing"),
    a("network", "Network and Dial-up Connections", C::NetworkInternet, W2000, I::Network, cpl("ncpa.cpl"), "Network and dial-up connections"),
    a("network", "Network Connections", C::NetworkInternet, WXP, I::Network, cpl("ncpa.cpl"), "Network connections"),
    a("network", "Network and Sharing Center", C::NetworkInternet, AERO, I::Network, ms("Microsoft.NetworkAndSharingCenter"), "Networks, sharing and connection status"),
    a("internet-options", "Internet Options", C::NetworkInternet, FROM95 & !AERO, I::Internet, cpl("inetcpl.cpl"), "Home page, history, security and connections"),
    a("internet-options", "Internet Options", C::NetworkInternet, AERO, I::Internet, ms("Microsoft.InternetOptions"), "Home page, history, security and connections"),
    a("mail", "Mail", C::NetworkInternet, CLASSIC | WXP, I::Mail, cpl("mlcfg32.cpl"), "Mail accounts and profiles"),
    a("wireless-setup", "Wireless Network Setup Wizard", C::NetworkInternet, WXP, I::Network, mss("network-wifi"), "Set up a wireless network"),
    a("homegroup", "HomeGroup", C::NetworkInternet, W7, I::Network, ms("Microsoft.HomeGroup"), "Share libraries with the home group"),
    a("offline-files", "Offline Files", C::NetworkInternet, AERO, I::Sync, ms("Microsoft.OfflineFiles"), "Network files kept on this computer"),
    a("sync-center", "Sync Center", C::NetworkInternet, AERO, I::Sync, ms("Microsoft.SyncCenter"), "Sync partnerships and conflicts"),
    a("remoteapp", "RemoteApp and Desktop Connections", C::NetworkInternet, W7, I::Monitor, ms("Microsoft.RemoteAppandDesktopConnections"), "Programs and desktops from a work connection"),
    // User Accounts
    a("users", "Passwords", C::UserAccounts, W95, I::Key, mss("signinoptions"), "Passwords and user profiles"),
    a("users", "Users", C::UserAccounts, W98, I::User, cpl("nusrmgr.cpl"), "Users of this computer"),
    a("users", "Users and Passwords", C::UserAccounts, W2000, I::User, cpl("nusrmgr.cpl"), "Users, passwords and sign-in"),
    a("users", "User Accounts", C::UserAccounts, WXP, I::User, cpl("nusrmgr.cpl"), "Accounts, pictures and passwords"),
    a("users", "User Accounts", C::UserAccounts, AERO, I::User, ms("Microsoft.UserAccounts"), "Accounts, pictures and passwords"),
    a("credential-manager", "Credential Manager", C::UserAccounts, W7, I::Key, ms("Microsoft.CredentialManager"), "Saved user names and passwords"),
    a("parental-controls", "Parental Controls", C::UserAccounts, AERO, I::Shield, ms("Microsoft.ParentalControls"), "Time limits, games and programs for children"),
    a("cardspace", "Windows CardSpace", C::UserAccounts, WVISTA, I::User, gone("Windows CardSpace was removed from Windows"), "Information cards for signing in"),
    // Add or Remove Programs
    a("programs", "Windows Setup", C::Programs, W31, I::Programs, gone("Windows 3.1 Setup has no equivalent today"), "Windows components and drivers"),
    a("programs", "Add/Remove Programs", C::Programs, CLASSIC, I::Programs, own(OwnScreen::AddRemovePrograms), "Install, change or remove programs"),
    a("programs", "Add or Remove Programs", C::Programs, WXP, I::Programs, cpl("appwiz.cpl"), "Install, change or remove programs"),
    a("programs", "Programs and Features", C::Programs, AERO, I::Programs, ms("Microsoft.ProgramsAndFeatures"), "Uninstall or change a program"),
    a("default-programs", "Set Program Access and Defaults", C::Programs, WXP, I::Check, cpl("appwiz.cpl,,3"), "Default programs and access to them"),
    a("default-programs", "Default Programs", C::Programs, AERO, I::Check, ms("Microsoft.DefaultPrograms"), "Default programs, file types and AutoPlay"),
    a("windows-update", "Windows Update", C::Programs, AERO, I::Shield, ms("Microsoft.WindowsUpdate"), "Updates for Windows"),
    a("getting-started", "Getting Started", C::Programs, W7, I::Check, ms("Microsoft.GettingStarted"), "First steps with Windows 7"),
    a("welcome-center", "Welcome Center", C::Programs, WVISTA, I::Check, ms("Microsoft.WelcomeCenter"), "First steps with Windows Vista"),
    // Date, Time, Language, and Regional Options
    a("date-time", "Date/Time", C::DateTimeLanguage, W31 | CLASSIC, I::Clock, own(OwnScreen::DateTime), "Date, time and time zone"),
    a("date-time", "Date and Time", C::DateTimeLanguage, WXP, I::Clock, cpl("timedate.cpl"), "Date, time and time zone"),
    a("date-time", "Date and Time", C::DateTimeLanguage, AERO, I::Clock, ms("Microsoft.DateAndTime"), "Date, time and time zone"),
    a("regional", "International", C::DateTimeLanguage, W31, I::Globe, cpl("intl.cpl"), "Country, language, numbers and currency"),
    a("regional", "Regional Settings", C::DateTimeLanguage, W95 | W98, I::Globe, cpl("intl.cpl"), "Country, language, numbers and currency"),
    a("regional", "Regional and Language Options", C::DateTimeLanguage, W2000 | WXP, I::Globe, cpl("intl.cpl"), "Formats, location, languages and keyboards"),
    a("regional", "Region and Language", C::DateTimeLanguage, AERO, I::Globe, ms("Microsoft.RegionAndLanguage"), "Formats, location, languages and keyboards"),
    // Sounds, Speech, and Audio Devices
    a("sounds", "Sound", C::SoundsSpeech, W31, I::Speaker, own(OwnScreen::Sounds), "Sounds for system events"),
    a("sounds", "Sounds", C::SoundsSpeech, CLASSIC, I::Speaker, own(OwnScreen::Sounds), "Sound scheme and audio devices"),
    a("sounds", "Sounds and Audio Devices", C::SoundsSpeech, WXP, I::Speaker, own(OwnScreen::Sounds), "Volume, sound scheme and audio devices"),
    a("sounds", "Sound", C::SoundsSpeech, AERO, I::Speaker, own(OwnScreen::Sounds), "Playback, recording and sound scheme"),
    a("multimedia", "Multimedia", C::SoundsSpeech, W95 | W98, I::Speaker, cpl("mmsys.cpl"), "Audio, video, MIDI and CD music"),
    a("midi-mapper", "MIDI Mapper", C::SoundsSpeech, W31, I::Speaker, gone("The MIDI Mapper is gone from today's Windows"), "Which instrument plays each MIDI channel"),
    a("speech", "Speech", C::SoundsSpeech, WXP, I::Speech, cpl("sapi.cpl"), "Speech recognition and text-to-speech"),
    a("speech", "Speech Recognition", C::SoundsSpeech, AERO, I::Speech, ms("Microsoft.SpeechRecognition"), "Control the computer by voice"),
    a("text-to-speech", "Text to Speech", C::SoundsSpeech, AERO, I::Speech, ms("Microsoft.TextToSpeech"), "The voice that reads text aloud"),
    // Accessibility Options
    a("accessibility", "Accessibility Options", C::Accessibility, CLASSIC | WXP, I::Accessibility, own(OwnScreen::Accessibility), "StickyKeys, display, mouse and sound aids"),
    a("accessibility", "Ease of Access Center", C::Accessibility, AERO, I::Accessibility, own(OwnScreen::Accessibility), "Magnifier, Narrator, keyboard and mouse aids"),
    // Security Center
    a("security-center", "Security Center", C::Security, WXP, I::Shield, mss("windowsdefender"), "Firewall, updates and virus protection"),
    a("security-center", "Security Center", C::Security, WVISTA, I::Shield, cpl("wscui.cpl"), "Firewall, updates and malware protection"),
    a("action-center", "Action Center", C::Security, W7, I::Shield, ms("Microsoft.ActionCenter"), "Security and maintenance messages"),
    a("firewall", "Windows Firewall", C::Security, WXP, I::Firewall, cpl("firewall.cpl"), "Allow programs through the firewall"),
    a("firewall", "Windows Firewall", C::Security, AERO, I::Firewall, ms("Microsoft.WindowsFirewall"), "Allow programs through the firewall"),
    a("bitlocker", "BitLocker Drive Encryption", C::Security, AERO, I::Key, ms("Microsoft.BitLockerDriveEncryption"), "Encrypt drives and manage recovery keys"),
    // Performance and Maintenance
    a("system", "System", C::Performance, CLASSIC | WXP, I::Computer, cpl("sysdm.cpl"), "Computer name, hardware, performance and restore"),
    a("system", "System", C::Performance, AERO, I::Computer, ms("Microsoft.System"), "Computer name, hardware, performance and restore"),
    a("device-manager", "Device Manager", C::Performance, W95 | W98, I::Chip, cpl("sysdm.cpl,,1"), "Hardware in this computer and its drivers"),
    a("device-manager", "Device Manager", C::Performance, W2000 | WXP, I::Chip, sys("devmgmt.msc"), "Hardware in this computer and its drivers"),
    a("device-manager", "Device Manager", C::Performance, AERO, I::Chip, ms("Microsoft.DeviceManager"), "Hardware in this computer and its drivers"),
    a("admin-tools", "Administrative Tools", C::Performance, W2000 | WXP, I::Tools, cpl("admintools"), "Services, event viewer, computer management"),
    a("admin-tools", "Administrative Tools", C::Performance, AERO, I::Tools, ms("Microsoft.AdministrativeTools"), "Services, event viewer, computer management"),
    a("scheduled-tasks", "Scheduled Tasks", C::Performance, FROM98 & !AERO, I::Calendar, cpl("schedtasks"), "Programs that run on a schedule"),
    a("scheduled-tasks", "Task Scheduler", C::Performance, AERO, I::Calendar, sys("taskschd.msc"), "Programs that run on a schedule"),
    a("backup", "Backup and Restore Center", C::Performance, WVISTA, I::Backup, ms("Microsoft.BackupAndRestoreCenter"), "Back up files and restore the computer"),
    a("backup", "Backup and Restore", C::Performance, W7, I::Backup, ms("Microsoft.BackupAndRestoreCenter"), "Back up files and restore the computer"),
    a("recovery", "Recovery", C::Performance, W7, I::Recovery, ms("Microsoft.Recovery"), "System Restore and recovery options"),
    a("indexing", "Indexing Options", C::Performance, AERO, I::Search, ms("Microsoft.IndexingOptions"), "What Windows Search indexes"),
    a("performance-info", "Performance Information and Tools", C::Performance, AERO, I::Computer, ms("Microsoft.PerformanceInformationAndTools"), "Windows Experience Index and performance tools"),
    a("troubleshooting", "Troubleshooting", C::Performance, W7, I::Tools, ms("Microsoft.Troubleshooting"), "Find and fix common problems"),
    a("problem-reports", "Problem Reports and Solutions", C::Performance, WVISTA, I::Tools, ms("Microsoft.ProblemReportsAndSolutions"), "Problems Windows found and their solutions"),
    a("odbc", "ODBC Data Sources", C::Performance, W95 | W98, I::Database, sys("odbcad32.exe"), "Data sources for programs"),
    a("odbc", "Data Sources (ODBC)", C::Performance, FROM2000, I::Database, sys("odbcad32.exe"), "Data sources for programs"),
    a("enhanced386", "386 Enhanced", C::Performance, W31, I::Computer, gone("386 Enhanced mode settings have no equivalent today"), "Virtual memory and multitasking"),
];

/// The applets of `look`, in catalogue order.
pub fn catalog(look: Look) -> Vec<&'static Applet> {
    APPLETS.iter().filter(|applet| applet.looks & look.bit() != 0).collect()
}

/// The categories that have at least one applet in `look`, in XP's order.
pub fn categories(look: Look) -> Vec<Category> {
    Category::ALL.into_iter().filter(|&category| APPLETS.iter().any(|a| a.category == category && a.looks & look.bit() != 0)).collect()
}

/// The applets of one category in `look`, in catalogue order.
pub fn in_category(look: Look, category: Category) -> Vec<&'static Applet> {
    APPLETS.iter().filter(|a| a.category == category && a.looks & look.bit() != 0).collect()
}

/// The applet with this id in `look`, if that era had it.
pub fn applet(look: Look, id: &str) -> Option<&'static Applet> {
    APPLETS.iter().find(|a| a.id == id && a.looks & look.bit() != 0)
}

// ---- The applet pictures, drawn by code -------------------------------------------------
//
// Simple, flat, 32x32, in the spirit of each thing: a monitor for Display, a mouse for Mouse.
// Drawn here rather than copied, so no Microsoft picture is reproduced; the shapes stay
// readable at 16x16 by downscaling.

const INK: u32 = rgb(0x202020);
const PAPER: u32 = rgb(0xFFFFFF);
const BLUE: u32 = rgb(0x2456C8);
const SKY: u32 = rgb(0x7FB2E8);
const TEAL: u32 = rgb(0x008080);
const GREEN: u32 = rgb(0x2E9E4F);
const RED: u32 = rgb(0xC83232);
const AMBER: u32 = rgb(0xE8A020);
const GRAY: u32 = rgb(0x808080);
const LIGHT: u32 = rgb(0xD8D8D0);
const BROWN: u32 = rgb(0x8A5A2B);
const PURPLE: u32 = rgb(0x7A4FA3);

fn box_(fb: &mut Framebuffer, x: i32, y: i32, w: i32, h: i32, fill: u32) {
    fb.fill(Rect::new(x, y, w, h), fill);
    fb.frame(Rect::new(x, y, w, h), INK, INK);
}

fn line(fb: &mut Framebuffer, x0: i32, y0: i32, x1: i32, y1: i32, color: u32) {
    // Bresenham, one pixel wide.
    let (dx, dy) = ((x1 - x0).abs(), -(y1 - y0).abs());
    let (sx, sy) = (if x0 < x1 { 1 } else { -1 }, if y0 < y1 { 1 } else { -1 });
    let (mut err, mut x, mut y) = (dx + dy, x0, y0);
    loop {
        fb.set(x, y, color);
        if x == x1 && y == y1 {
            break;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x += sx;
        }
        if e2 <= dx {
            err += dx;
            y += sy;
        }
    }
}

/// A filled circle (a disc) of radius `r` around (cx, cy), outlined in ink.
fn disc(fb: &mut Framebuffer, cx: i32, cy: i32, r: i32, fill: u32) {
    for y in cy - r..=cy + r {
        for x in cx - r..=cx + r {
            let d2 = (x - cx) * (x - cx) + (y - cy) * (y - cy);
            if d2 <= r * r {
                fb.set(x, y, if d2 > (r - 1) * (r - 1) { INK } else { fill });
            }
        }
    }
}

/// Draws `kind`'s picture with its top-left at (x, y), 32x32.
pub fn draw_icon(fb: &mut Framebuffer, kind: IconKind, x: i32, y: i32) {
    use IconKind::*;
    match kind {
        Monitor => {
            box_(fb, x + 3, y + 5, 26, 19, SKY);
            box_(fb, x + 5, y + 7, 22, 15, TEAL);
            line(fb, x + 5, y + 21, x + 14, y + 8, PAPER);
            box_(fb, x + 13, y + 24, 6, 3, GRAY);
            box_(fb, x + 8, y + 27, 16, 3, LIGHT);
        }
        Palette => {
            disc(fb, x + 15, y + 16, 12, LIGHT);
            for (dx, dy, c) in [(9, 10, RED), (17, 8, AMBER), (22, 14, GREEN), (10, 20, BLUE), (19, 21, PURPLE)] {
                disc(fb, x + dx, y + dy, 3, c);
            }
        }
        Mouse => {
            box_(fb, x + 10, y + 6, 12, 21, PAPER);
            line(fb, x + 16, y + 6, x + 16, y + 14, INK);
            box_(fb, x + 14, y + 8, 4, 6, LIGHT);
            line(fb, x + 16, y + 6, x + 24, y + 2, INK);
            line(fb, x + 24, y + 2, x + 28, y + 6, INK);
        }
        Keyboard => {
            box_(fb, x + 2, y + 9, 28, 15, LIGHT);
            for row in 0..3 {
                for col in 0..7 {
                    box_(fb, x + 4 + col * 4, y + 11 + row * 4, 3, 3, PAPER);
                }
            }
            box_(fb, x + 9, y + 20, 14, 3, PAPER);
        }
        Speaker => {
            box_(fb, x + 4, y + 13, 6, 7, GRAY);
            for i in 0..7 {
                fb.vline(x + 10 + i, y + 13 - i, 7 + 2 * i, BLUE);
            }
            for r in [5, 9] {
                for a in -3..=3 {
                    fb.set(x + 17 + r, y + 16 + a * r / 3, INK);
                }
            }
        }
        Clock => {
            disc(fb, x + 16, y + 16, 13, PAPER);
            for (dx, dy) in [(0, -10), (10, 0), (0, 10), (-10, 0)] {
                disc(fb, x + 16 + dx, y + 16 + dy, 1, INK);
            }
            line(fb, x + 16, y + 16, x + 16, y + 8, INK);
            line(fb, x + 16, y + 16, x + 22, y + 19, RED);
        }
        Programs => {
            box_(fb, x + 5, y + 8, 22, 18, BROWN);
            line(fb, x + 5, y + 14, x + 27, y + 14, INK);
            line(fb, x + 16, y + 8, x + 16, y + 26, INK);
            box_(fb, x + 13, y + 12, 6, 5, AMBER);
        }
        Computer => {
            box_(fb, x + 4, y + 4, 24, 17, SKY);
            box_(fb, x + 6, y + 6, 20, 13, BLUE);
            box_(fb, x + 12, y + 21, 8, 3, GRAY);
            box_(fb, x + 4, y + 25, 24, 4, LIGHT);
            for col in 0..6 {
                fb.set(x + 7 + col * 4, y + 27, INK);
            }
        }
        Font => {
            // A capital A, and a smaller one beside it.
            line(fb, x + 4, y + 27, x + 13, y + 5, BLUE);
            line(fb, x + 13, y + 5, x + 22, y + 27, BLUE);
            line(fb, x + 8, y + 19, x + 18, y + 19, BLUE);
            line(fb, x + 21, y + 27, x + 26, y + 15, RED);
            line(fb, x + 26, y + 15, x + 30, y + 27, RED);
            line(fb, x + 23, y + 23, x + 28, y + 23, RED);
        }
        Printer => {
            box_(fb, x + 8, y + 3, 16, 8, PAPER);
            box_(fb, x + 3, y + 11, 26, 10, LIGHT);
            disc(fb, x + 24, y + 15, 2, GREEN);
            box_(fb, x + 8, y + 19, 16, 10, PAPER);
            for row in 0..3 {
                fb.hline(x + 10, y + 22 + row * 3, 12, GRAY);
            }
        }
        Network => {
            disc(fb, x + 16, y + 8, 5, SKY);
            disc(fb, x + 7, y + 24, 5, SKY);
            disc(fb, x + 25, y + 24, 5, SKY);
            line(fb, x + 14, y + 12, x + 9, y + 20, INK);
            line(fb, x + 18, y + 12, x + 23, y + 20, INK);
            line(fb, x + 12, y + 24, x + 20, y + 24, INK);
        }
        User => {
            disc(fb, x + 16, y + 11, 6, AMBER);
            for row in 0..8 {
                let half = 4 + row;
                fb.hline(x + 16 - half, y + 20 + row, 2 * half + 1, BLUE);
            }
            fb.frame(Rect::new(x + 4, y + 19, 25, 10), INK, INK);
        }
        Battery => {
            box_(fb, x + 3, y + 10, 24, 13, PAPER);
            box_(fb, x + 27, y + 14, 3, 5, GRAY);
            box_(fb, x + 5, y + 12, 14, 9, GREEN);
            line(fb, x + 17, y + 12, x + 13, y + 17, AMBER);
            line(fb, x + 13, y + 17, x + 18, y + 17, AMBER);
            line(fb, x + 18, y + 17, x + 14, y + 22, AMBER);
        }
        Globe => {
            disc(fb, x + 16, y + 16, 13, SKY);
            for dx in [-8, 0, 8] {
                fb.vline(x + 16 + dx, y + 5, 23, BLUE);
            }
            for dy in [-8, 0, 8] {
                fb.hline(x + 5, y + 16 + dy, 23, BLUE);
            }
            disc(fb, x + 11, y + 11, 4, GREEN);
            disc(fb, x + 21, y + 20, 3, GREEN);
        }
        Accessibility => {
            disc(fb, x + 16, y + 6, 4, BLUE);
            line(fb, x + 7, y + 13, x + 25, y + 13, BLUE);
            line(fb, x + 16, y + 10, x + 16, y + 19, BLUE);
            line(fb, x + 16, y + 19, x + 10, y + 28, BLUE);
            line(fb, x + 16, y + 19, x + 22, y + 28, BLUE);
        }
        Internet => {
            disc(fb, x + 16, y + 16, 13, PAPER);
            for (dx, dy, c) in [(10, 10, BLUE), (20, 9, SKY), (9, 20, SKY), (21, 21, BLUE)] {
                disc(fb, x + dx, y + dy, 4, c);
            }
            line(fb, x + 6, y + 26, x + 26, y + 6, RED);
        }
        Controller => {
            box_(fb, x + 3, y + 11, 26, 12, LIGHT);
            line(fb, x + 9, y + 14, x + 9, y + 20, INK);
            line(fb, x + 6, y + 17, x + 12, y + 17, INK);
            for (dx, dy, c) in [(21, 14, RED), (25, 17, AMBER), (21, 20, GREEN), (17, 17, BLUE)] {
                disc(fb, x + dx, y + dy, 2, c);
            }
        }
        Camera => {
            box_(fb, x + 3, y + 10, 26, 16, GRAY);
            box_(fb, x + 12, y + 6, 8, 4, GRAY);
            disc(fb, x + 16, y + 18, 6, SKY);
            disc(fb, x + 16, y + 18, 3, BLUE);
            disc(fb, x + 25, y + 13, 2, RED);
        }
        Calendar => {
            box_(fb, x + 4, y + 6, 24, 22, PAPER);
            box_(fb, x + 4, y + 6, 24, 6, RED);
            for col in 0..4 {
                for row in 0..3 {
                    box_(fb, x + 7 + col * 5, y + 15 + row * 4, 3, 3, if (col, row) == (2, 1) { AMBER } else { LIGHT });
                }
            }
        }
        Tools => {
            line(fb, x + 8, y + 26, x + 22, y + 10, GRAY);
            line(fb, x + 9, y + 27, x + 23, y + 11, GRAY);
            disc(fb, x + 24, y + 8, 5, LIGHT);
            disc(fb, x + 26, y + 6, 3, PAPER);
            line(fb, x + 6, y + 8, x + 18, y + 22, BROWN);
            box_(fb, x + 3, y + 4, 8, 6, AMBER);
        }
        Folder => {
            box_(fb, x + 3, y + 9, 12, 5, AMBER);
            box_(fb, x + 3, y + 12, 26, 15, rgb(0xF2D06B));
            line(fb, x + 3, y + 16, x + 29, y + 16, BROWN);
        }
        Check => {
            box_(fb, x + 5, y + 5, 22, 22, PAPER);
            line(fb, x + 9, y + 17, x + 14, y + 23, GREEN);
            line(fb, x + 10, y + 16, x + 15, y + 22, GREEN);
            line(fb, x + 14, y + 23, x + 24, y + 10, GREEN);
            line(fb, x + 15, y + 22, x + 25, y + 9, GREEN);
        }
        Shield => {
            for row in 0..20 {
                let half = if row < 12 { 10 } else { 10 - (row - 12) };
                fb.hline(x + 16 - half, y + 5 + row, 2 * half + 1, if row < 3 { AMBER } else { BLUE });
            }
            line(fb, x + 11, y + 15, x + 15, y + 19, PAPER);
            line(fb, x + 15, y + 19, x + 22, y + 10, PAPER);
        }
        Backup => {
            box_(fb, x + 4, y + 12, 24, 14, LIGHT);
            disc(fb, x + 16, y + 19, 5, SKY);
            line(fb, x + 16, y + 4, x + 16, y + 12, GREEN);
            line(fb, x + 11, y + 8, x + 16, y + 12, GREEN);
            line(fb, x + 21, y + 8, x + 16, y + 12, GREEN);
        }
        Key => {
            disc(fb, x + 11, y + 11, 7, AMBER);
            disc(fb, x + 11, y + 11, 3, PAPER);
            line(fb, x + 16, y + 16, x + 27, y + 27, AMBER);
            line(fb, x + 22, y + 22, x + 27, y + 20, AMBER);
            line(fb, x + 25, y + 25, x + 29, y + 22, AMBER);
        }
        Chip => {
            box_(fb, x + 9, y + 9, 15, 15, INK);
            box_(fb, x + 13, y + 13, 7, 7, GRAY);
            for i in 0..4 {
                let at = 11 + i * 4;
                fb.vline(x + at, y + 4, 5, GRAY);
                fb.vline(x + at, y + 24, 5, GRAY);
                fb.hline(x + 4, y + at, 5, GRAY);
                fb.hline(x + 24, y + at, 5, GRAY);
            }
        }
        Firewall => {
            box_(fb, x + 3, y + 8, 26, 18, rgb(0xC86A4A));
            for row in 0..3 {
                fb.hline(x + 3, y + 14 + row * 6, 26, INK);
                for col in 0..3 {
                    fb.vline(x + 9 + col * 7 + row * 3, y + 8 + row * 6, 6, INK);
                }
            }
            disc(fb, x + 16, y + 6, 4, RED);
            disc(fb, x + 16, y + 7, 2, AMBER);
        }
        Disc => {
            disc(fb, x + 16, y + 16, 13, LIGHT);
            disc(fb, x + 16, y + 16, 5, SKY);
            disc(fb, x + 16, y + 16, 2, PAPER);
            line(fb, x + 8, y + 8, x + 13, y + 13, PAPER);
        }
        Speech => {
            box_(fb, x + 4, y + 5, 24, 16, PAPER);
            line(fb, x + 10, y + 21, x + 8, y + 28, INK);
            line(fb, x + 8, y + 28, x + 16, y + 21, INK);
            for i in 0..3 {
                fb.hline(x + 8, y + 9 + i * 4, 16 - i * 4, BLUE);
            }
        }
        Search => {
            disc(fb, x + 14, y + 14, 10, SKY);
            disc(fb, x + 14, y + 14, 7, PAPER);
            line(fb, x + 21, y + 21, x + 28, y + 28, BROWN);
            line(fb, x + 22, y + 20, x + 29, y + 27, BROWN);
        }
        Recovery => {
            disc(fb, x + 16, y + 16, 13, PAPER);
            disc(fb, x + 16, y + 16, 6, SKY);
            for (dx, dy) in [(-9, -9), (9, -9), (-9, 9), (9, 9)] {
                box_(fb, x + 16 + dx - 3, y + 16 + dy - 3, 7, 7, RED);
            }
        }
        Sync => {
            line(fb, x + 8, y + 10, x + 24, y + 10, GREEN);
            line(fb, x + 19, y + 5, x + 24, y + 10, GREEN);
            line(fb, x + 19, y + 15, x + 24, y + 10, GREEN);
            line(fb, x + 24, y + 22, x + 8, y + 22, BLUE);
            line(fb, x + 13, y + 17, x + 8, y + 22, BLUE);
            line(fb, x + 13, y + 27, x + 8, y + 22, BLUE);
        }
        Phone => {
            box_(fb, x + 9, y + 4, 14, 24, INK);
            box_(fb, x + 11, y + 7, 10, 12, SKY);
            for col in 0..3 {
                for row in 0..2 {
                    fb.set(x + 13 + col * 3, y + 22 + row * 3, PAPER);
                }
            }
        }
        Hardware => {
            box_(fb, x + 5, y + 12, 22, 14, LIGHT);
            box_(fb, x + 14, y + 4, 4, 22, GREEN);
            box_(fb, x + 5, y + 13, 22, 4, GREEN);
        }
        Mail => {
            box_(fb, x + 3, y + 8, 26, 17, PAPER);
            line(fb, x + 3, y + 8, x + 16, y + 18, BLUE);
            line(fb, x + 29, y + 8, x + 16, y + 18, BLUE);
        }
        Database => {
            for row in 0..3 {
                let top = y + 6 + row * 7;
                box_(fb, x + 6, top, 20, 7, if row == 1 { SKY } else { LIGHT });
            }
            disc(fb, x + 16, y + 9, 3, BLUE);
        }
        Sliders => {
            box_(fb, x + 4, y + 5, 24, 22, LIGHT);
            for (row, at) in [(10, 10), (16, 19), (22, 13)] {
                fb.hline(x + 7, y + row, 18, INK);
                box_(fb, x + at, y + row - 3, 5, 7, BLUE);
            }
        }
    }
}

/// The Control Panel's own picture (a panel of sliders), drawn by code at `size` pixels:
/// the host's taskbar and Alt+Tab picture, and the build script's executable icon.
pub fn program_icon(size: i32) -> Icon {
    let mut fb = Framebuffer::new(32, 32, 0);
    draw_icon(&mut fb, IconKind::Sliders, 0, 0);
    let icon = Icon { width: 32, height: 32, pixels: fb.pixels };
    if size == 32 {
        icon
    } else if size < 32 {
        icon.downscaled(size.max(1))
    } else {
        // Nearest-neighbour up, as the classic pictures are enlarged.
        let pixels = (0..size * size).map(|i| icon.pixels[((i / size) * 32 / size * 32 + (i % size) * 32 / size) as usize]).collect();
        Icon { width: size, height: size, pixels }
    }
}

// ---- The window -------------------------------------------------------------------------

/// How the applets are laid out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    /// Large icons in a grid (3.1, 95, 98, 2000; XP's classic view; Vista/7 large icons).
    Grid,
    /// XP's category view: categories first, then the chosen category's applets.
    Categories,
    /// Vista's and 7's list of all items, icon and description per row (a category page,
    /// and search results).
    List,
    /// 7's "View by: Small icons": dense rows of small icon and name.
    SmallIcons,
}

/// The parts of the window the mouse and keyboard act on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Icon,
    Minimize,
    Maximize,
    Close,
    /// Switch between the category/list view and the classic icon grid.
    ToggleView,
    /// Back from a category to the categories (XP).
    Back,
    /// The breadcrumb's "Control Panel" (Vista/7): back to the home page.
    Breadcrumb,
    /// Vista/7's search box.
    Search,
    /// Item `i` of what is shown now (a category on XP's home page, else an applet).
    Item(usize),
    /// Open the selected applet (Enter, Space, a double-click, or XP/Vista/7's single click).
    /// The host reads `ControlPanelWindow::selected_applet` and carries its action out.
    Open,
    ScrollUp,
    ScrollDown,
    ScrollTrack,
    ScrollThumb,
}

const HEADER_H: i32 = 64;
const STATUS_H: i32 = 22;
const GRID_CELL: (i32, i32) = (96, 84);
const LIST_ROW: i32 = 42;
const CATEGORY_CELL_H: i32 = 68;
const XP_PANE_W: i32 = 152;
const VISTA_PANE_W: i32 = 148;
const WEB_PANE_W: i32 = 140;
const SMALL_CELL: (i32, i32) = (176, 24);
const SCROLL_W: i32 = 16;

/// The Control Panel window as a control kit form.
pub struct ControlPanelWindow {
    look: Look,
    view: View,
    /// XP's chosen category; `None` is the categories themselves.
    page: Option<Category>,
    selected: usize,
    scroll: usize,
    focus: Part,
    hover: Option<Part>,
    pressed: Option<Part>,
    active: bool,
    keys: bool,
    title: String,
    /// Vista/7's search text; while it stands, the applets shown are its matches.
    query: String,
    /// The era pack's pictures by well-known name (lot 10); empty is the
    /// documented no-pack mode, where the code-drawn pictures stand.
    pack_icons: crate::era_icons::PackIcons,
}

impl ControlPanelWindow {
    pub fn new(look: Look) -> ControlPanelWindow {
        ControlPanelWindow {
            look,
            view: look.default_view(),
            page: None,
            selected: 0,
            scroll: 0,
            focus: Part::Item(0),
            hover: None,
            pressed: None,
            active: true,
            keys: look.era().always_shows_keys(),
            title: TITLE.to_string(),
            query: String::new(),
            pack_icons: crate::era_icons::PackIcons::new(),
        }
    }

    /// Hands the window the era pack's pictures (the host loads them from
    /// the person's pack, verified against its manifest). With them, every
    /// applet, category and the title wear the era's own icon; without,
    /// the code-drawn fallback stands and is never called faithful.
    pub fn set_pack_icons(&mut self, icons: crate::era_icons::PackIcons) {
        self.pack_icons = icons;
    }

    /// Whether the era pack's pictures are in hand.
    pub fn has_pack_icons(&self) -> bool {
        !self.pack_icons.is_empty()
    }

    /// Paints an applet's picture at 32x32: the pack's own where present.
    fn paint_applet_icon(&self, fb: &mut Framebuffer, applet: Option<&Applet>, x: i32, y: i32) {
        if let Some(applet) = applet
            && let Some(icon) = crate::era_icons::sized(&self.pack_icons, &crate::era_icons::applet_name(applet.id), 32)
        {
            fb.draw_icon(&icon, x, y);
            return;
        }
        draw_icon(fb, applet.map_or(IconKind::Sliders, |a| a.icon), x, y);
    }

    /// Paints an applet's picture at 16x16: the pack's own where present.
    fn paint_applet_icon_small(&self, fb: &mut Framebuffer, applet: &Applet, x: i32, y: i32) {
        if let Some(icon) = crate::era_icons::sized(&self.pack_icons, &crate::era_icons::applet_name(applet.id), 16) {
            fb.draw_icon(&icon, x, y);
            return;
        }
        draw_icon_small(fb, applet.icon, x, y);
    }

    /// Paints a category's picture at 32x32: the pack's own where present.
    fn paint_category_icon(&self, fb: &mut Framebuffer, category: Category, x: i32, y: i32) {
        if let Some(icon) = crate::era_icons::sized(&self.pack_icons, &crate::era_icons::category_name(category.slug()), 32) {
            fb.draw_icon(&icon, x, y);
            return;
        }
        draw_icon(fb, category_icon(category), x, y);
    }

    pub fn look(&self) -> Look {
        self.look
    }

    pub fn view(&self) -> View {
        self.view
    }

    pub fn page(&self) -> Option<Category> {
        self.page
    }

    /// The bar changed its look: the Control Panel of the new look, from its first page.
    pub fn set_look(&mut self, look: Look) {
        let icons = std::mem::take(&mut self.pack_icons);
        *self = ControlPanelWindow::new(look);
        self.pack_icons = icons;
    }

    /// Whether the category home page is showing (not a category, not search results).
    pub fn showing_categories(&self) -> bool {
        self.view == View::Categories && self.page.is_none() && self.query.is_empty()
    }

    /// The search text (Vista/7; empty elsewhere).
    pub fn query(&self) -> &str {
        &self.query
    }

    /// The applet selected now (`None` on a category home page, where categories are).
    pub fn selected_applet(&self) -> Option<&'static Applet> {
        if self.showing_categories() {
            return None;
        }
        self.applets().get(self.selected).copied()
    }

    /// The applets shown now (search matches, a category's, or the whole catalogue).
    fn applets(&self) -> Vec<&'static Applet> {
        if !self.query.is_empty() {
            let needle = self.query.to_lowercase();
            return catalog(self.look)
                .into_iter()
                .filter(|a| a.name.to_lowercase().contains(&needle) || a.about.to_lowercase().contains(&needle))
                .collect();
        }
        match (self.view, self.page) {
            (View::Categories, Some(category)) => in_category(self.look, category),
            _ => catalog(self.look),
        }
    }

    /// How many items are shown now (categories on a home page, else applets).
    pub fn item_count(&self) -> usize {
        if self.showing_categories() {
            categories(self.look).len()
        } else {
            self.applets().len()
        }
    }

    fn item_name(&self, i: usize) -> &'static str {
        if self.showing_categories() {
            categories(self.look).get(i).map_or("", |&c| self.look.category_title(c))
        } else {
            self.applets().get(i).map_or("", |a| a.name)
        }
    }

    /// The label of the view switch, where the look has one (XP, Vista, 7).
    pub fn view_toggle_label(&self) -> Option<&'static str> {
        match (self.look, self.view) {
            (Look::Xp, View::Categories) => Some("Switch to Classic View"),
            (Look::Xp, _) => Some("Switch to Category View"),
            (Look::Vista, View::Categories) => Some("Classic View"),
            (Look::Vista, _) => Some("Control Panel Home"),
            (Look::Seven, View::Categories) => Some("View by: Category"),
            (Look::Seven, View::Grid) => Some("View by: Large icons"),
            (Look::Seven, _) => Some("View by: Small icons"),
            _ => None,
        }
    }

    /// Switches the view, keeping the selected applet selected where it still shows.
    pub fn toggle_view(&mut self) {
        let keep = self.selected_applet().map(|a| a.id);
        self.view = match (self.look, self.view) {
            (Look::Xp | Look::Vista, View::Categories) => View::Grid,
            (Look::Xp | Look::Vista, _) => View::Categories,
            // 7's "View by" cycles Category -> Large icons -> Small icons.
            (Look::Seven, View::Categories) => View::Grid,
            (Look::Seven, View::Grid) => View::SmallIcons,
            (Look::Seven, _) => View::Categories,
            _ => self.view,
        };
        self.page = None;
        self.query.clear();
        self.scroll = 0;
        self.selected = keep
            .and_then(|id| self.applets().iter().position(|a| a.id == id))
            .unwrap_or(0)
            .min(self.item_count().saturating_sub(1));
        self.focus = Part::Item(self.selected);
        self.ensure_visible();
        self.retitle();
    }

    /// Back to the home page (the breadcrumb): no category, no search.
    pub fn go_home(&mut self) {
        self.page = None;
        self.query.clear();
        if self.view == View::List {
            self.view = View::Categories;
        }
        self.selected = 0;
        self.scroll = 0;
        self.focus = Part::Item(0);
        self.retitle();
    }

    /// Back to XP's categories, the category just left selected.
    pub fn go_back(&mut self) {
        if let Some(category) = self.page.take() {
            self.selected = categories(self.look).iter().position(|&c| c == category).unwrap_or(0);
            self.scroll = 0;
            self.focus = Part::Item(self.selected);
            self.retitle();
        }
    }

    fn retitle(&mut self) {
        self.title = match self.page {
            Some(category) => self.look.category_title(category).to_string(),
            None => TITLE.to_string(),
        };
    }

    /// The breadcrumb as Vista/7 showed it: "Control Panel" and, in a category, its name.
    pub fn breadcrumb(&self) -> String {
        match self.page {
            Some(category) => format!("Control Panel  >  {}", self.look.category_title(category)),
            None if !self.query.is_empty() => format!("Control Panel  >  Search results for \"{}\"", self.query),
            None => "Control Panel".to_string(),
        }
    }

    // Geometry. All in the form's 1x pixels.

    fn header_h(&self) -> i32 {
        // Only Vista/7 wear the breadcrumb-and-search band; XP's pane and the classic
        // window carry their own furniture.
        match self.look {
            Look::Vista | Look::Seven => HEADER_H,
            _ => 0,
        }
    }

    fn status_h(&self) -> i32 {
        match self.look {
            // 3.1 and Vista had no status bar here; 7 had the details pane.
            Look::Win31 | Look::Vista => 0,
            Look::Seven => 36,
            _ => STATUS_H,
        }
    }

    fn content(&self) -> Rect {
        let (w, h) = self.size();
        let top = window::CLIENT_Y + self.header_h() + 6;
        Rect::new(8, top, w - 16, h - top - self.status_h() - 12)
    }

    fn pane_w(&self) -> i32 {
        match self.look {
            Look::Xp => XP_PANE_W,
            Look::Vista if self.view == View::Categories => VISTA_PANE_W,
            Look::Win98 | Look::Win2000 => WEB_PANE_W,
            _ => 0,
        }
    }

    /// Where the items go: the content, less XP's blue pane and the scroll bar.
    fn items_area(&self) -> Rect {
        let content = self.content();
        let pane = self.pane_w();
        let scroll = if self.max_scroll() > 0 { SCROLL_W } else { 0 };
        Rect::new(content.x + pane, content.y, content.w - pane - scroll, content.h)
    }

    fn columns(&self) -> usize {
        match self.view {
            // From the content (not `items_area`, whose scroll bar depends on the rows).
            View::Grid => ((self.content().w - self.pane_w()) / GRID_CELL.0).max(1) as usize,
            View::SmallIcons => ((self.content().w - self.pane_w()) / SMALL_CELL.0).max(1) as usize,
            View::Categories if self.showing_categories() => 2,
            _ => 1,
        }
    }

    fn row_h(&self) -> i32 {
        match self.view {
            View::Grid => GRID_CELL.1,
            View::SmallIcons => SMALL_CELL.1,
            // Vista/7 home cells carry sub-links under the category name.
            View::Categories if self.showing_categories() => {
                if self.look.has_search() { CATEGORY_CELL_H + 14 } else { CATEGORY_CELL_H }
            }
            _ => LIST_ROW,
        }
    }

    fn cell_w(&self) -> i32 {
        let area = self.items_area();
        match self.view {
            View::Grid => GRID_CELL.0,
            View::SmallIcons => SMALL_CELL.0,
            View::Categories if self.showing_categories() => area.w / 2,
            _ => area.w,
        }
    }

    fn total_rows(&self) -> usize {
        self.item_count().div_ceil(self.columns().max(1))
    }

    fn visible_rows(&self) -> usize {
        (self.content().h / self.row_h()).max(1) as usize
    }

    fn max_scroll(&self) -> usize {
        self.total_rows().saturating_sub(self.visible_rows())
    }

    /// Where item `i` is drawn (it may be scrolled out of the content).
    pub fn item_rect(&self, i: usize) -> Rect {
        let area = self.items_area();
        let (cols, row_h) = (self.columns().max(1), self.row_h());
        let (col, row) = ((i % cols) as i32, (i / cols) as i32);
        // XP's "Pick a category" heading stands over the columns.
        let head = if self.look == Look::Xp && self.showing_categories() { 36 } else { 0 };
        Rect::new(area.x + col * self.cell_w(), area.y + head + (row - self.scroll as i32) * row_h, self.cell_w(), row_h)
    }

    fn scroll_rect(&self) -> Option<Rect> {
        if self.max_scroll() == 0 {
            return None;
        }
        let content = self.content();
        Some(Rect::new(content.right() - SCROLL_W, content.y, SCROLL_W, content.h))
    }

    fn thumb_rect(&self) -> Option<Rect> {
        let track = self.scroll_rect()?;
        let (total, visible, max) = (self.total_rows().max(1) as i32, self.visible_rows() as i32, self.max_scroll() as i32);
        let span = (track.h - 2 * SCROLL_W).max(1);
        let thumb_h = (span * visible / total).max(16).min(span);
        let at = if max == 0 { 0 } else { (span - thumb_h) * self.scroll as i32 / max };
        Some(Rect::new(track.x, track.y + SCROLL_W + at, SCROLL_W, thumb_h))
    }

    fn toggle_rect(&self) -> Option<Rect> {
        self.view_toggle_label()?;
        let (w, _) = self.size();
        Some(match self.look {
            // XP's switch lives in the blue pane; Vista's in the tasks pane (or, in
            // Classic View, the header band); 7's "View by" sits under the search box.
            Look::Xp => Rect::new(24, self.content().y + 36, XP_PANE_W - 32, 30),
            Look::Vista if self.view == View::Categories => {
                Rect::new(20, self.content().y + 64, VISTA_PANE_W - 24, 18)
            }
            Look::Seven => Rect::new(w - 196, window::CLIENT_Y + 38, 184, 18),
            _ => Rect::new(w - 188, window::CLIENT_Y + 14, 176, 18),
        })
    }

    fn back_rect(&self) -> Option<Rect> {
        // XP's Back button; Vista/7 go back by the breadcrumb instead.
        if self.look != Look::Xp {
            return None;
        }
        self.page?;
        Some(Rect::new(20, self.content().y + 156, 72, 23))
    }

    fn search_rect(&self) -> Option<Rect> {
        if !self.look.has_search() {
            return None;
        }
        let (w, _) = self.size();
        Some(Rect::new(w - 196, window::CLIENT_Y + 8, 184, 22))
    }

    fn breadcrumb_rect(&self) -> Option<Rect> {
        if !self.look.has_search() {
            return None;
        }
        let (w, _) = self.size();
        Some(Rect::new(12, window::CLIENT_Y + 10, w - 220, 20))
    }

    fn status_rect(&self) -> Rect {
        let (w, h) = self.size();
        Rect::new(8, h - self.status_h() - 6, w - 16, self.status_h())
    }

    // Selection and navigation.

    pub fn selected(&self) -> usize {
        self.selected
    }

    pub fn select(&mut self, i: usize) {
        if i < self.item_count() {
            self.selected = i;
            self.focus = Part::Item(i);
            self.ensure_visible();
        }
    }

    fn ensure_visible(&mut self) {
        let row = self.selected / self.columns().max(1);
        if row < self.scroll {
            self.scroll = row;
        } else if row >= self.scroll + self.visible_rows() {
            self.scroll = row + 1 - self.visible_rows();
        }
        self.scroll = self.scroll.min(self.max_scroll());
    }

    /// Moves the selection by cells (the arrow keys), clamped to what is shown.
    pub fn move_by(&mut self, dx: i32, dy: i32) {
        let count = self.item_count();
        if count == 0 {
            return;
        }
        let cols = self.columns().max(1) as i32;
        let at = self.selected as i32 + dx + dy * cols;
        self.select(at.clamp(0, count as i32 - 1) as usize);
    }

    /// Opens what is selected: a category turns the page here; an applet is the host's to open
    /// (`Effect::Activate(Part::Open)`).
    fn activate_selected(&mut self) -> Vec<Effect<Part>> {
        if self.showing_categories() {
            if let Some(&category) = categories(self.look).get(self.selected) {
                self.page = Some(category);
                self.selected = 0;
                self.scroll = 0;
                self.focus = Part::Item(0);
                self.retitle();
            }
            Vec::new()
        } else if self.selected_applet().is_some() {
            vec![Effect::Activate(Part::Open)]
        } else {
            Vec::new()
        }
    }

    /// The status line: what the selected thing is and what opening it does.
    pub fn status_text(&self) -> String {
        if self.showing_categories() {
            return match categories(self.look).get(self.selected) {
                Some(&category) => format!(
                    "{} — {} ({} applets)",
                    self.look.category_title(category),
                    category.blurb(),
                    in_category(self.look, category).len()
                ),
                None => String::new(),
            };
        }
        match self.selected_applet() {
            Some(applet) => match applet.action {
                Action::Own(screen) => format!("{} — opens Bevel95's {} (or today's {})", applet.about, screen.title(), screen.fallback().describe()),
                Action::Real(real) => format!("{} — opens {}", applet.about, real.describe()),
                Action::Unavailable(why) => format!("{} — unavailable: {}", applet.about, why),
            },
            None => String::new(),
        }
    }
}

fn sunken(fb: &mut Framebuffer, theme: &Theme, r: Rect) {
    let c = &theme.colors;
    fb.frame(r, c.shadow, c.highlight);
    fb.frame(r.inset(1, 1, 1, 1), c.dark_shadow, c.light);
}

fn raised(fb: &mut Framebuffer, theme: &Theme, r: Rect, pressed: bool) {
    let c = &theme.colors;
    fb.fill(r, c.face);
    if pressed {
        fb.frame(r, c.dark_shadow, c.highlight);
        fb.frame(r.inset(1, 1, 1, 1), c.shadow, c.light);
    } else {
        fb.frame(r, c.highlight, c.dark_shadow);
        fb.frame(r.inset(1, 1, 1, 1), c.light, c.shadow);
    }
}

fn dotted(fb: &mut Framebuffer, r: Rect, color: u32) {
    for x in r.x..r.right() {
        if (x - r.x) % 2 == 0 {
            fb.set(x, r.y, color);
            fb.set(x, r.bottom() - 1, color);
        }
    }
    for y in r.y..r.bottom() {
        if (y - r.y) % 2 == 0 {
            fb.set(r.x, y, color);
            fb.set(r.right() - 1, y, color);
        }
    }
}

/// `text` wrapped to lines of at most `max_w`, at most `max_lines` (the last elided).
fn wrap(font: &crate::text::Font, text: &str, max_w: i32, max_lines: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        let trial = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
        if font.measure(&trial) <= max_w || line.is_empty() {
            line = trial;
        } else {
            lines.push(std::mem::take(&mut line));
            line = word.to_string();
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    if lines.len() > max_lines {
        lines.truncate(max_lines);
        if let Some(last) = lines.last_mut() {
            *last = font.elide(&format!("{last}…"), max_w);
        }
    }
    lines.into_iter().map(|l| font.elide(&l, max_w)).collect()
}

impl ControlPanelWindow {
    fn paint_header(&self, fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts) {
        if self.header_h() == 0 {
            return;
        }
        let (w, _) = self.size();
        let band = Rect::new(window::FRAME, window::CLIENT_Y, w - 2 * window::FRAME, HEADER_H);
        // Vista's band is the deeper blue; 7's is paler, as their Explorer bands were.
        let (top, bottom, edge) = if self.look == Look::Vista {
            (rgb(0xDCE9F7), rgb(0xB9D2EE), rgb(0x8FB0D8))
        } else {
            (rgb(0xF2F7FC), rgb(0xDCE9F5), rgb(0xB8CCE4))
        };
        for row in 0..band.h {
            let t = row as u32 * 255 / band.h.max(1) as u32;
            let mix = |a: u32, b: u32| {
                let ch = |sh: u32| (((a >> sh) & 0xFF) * (255 - t) + ((b >> sh) & 0xFF) * t) / 255;
                rgb((ch(16) << 16) | (ch(8) << 8) | ch(0))
            };
            fb.hline(band.x, band.y + row, band.w, mix(top, bottom));
        }
        fb.hline(band.x, band.bottom() - 1, band.w, edge);
        // The breadcrumb address bar.
        if let Some(crumb) = self.breadcrumb_rect() {
            fb.fill(crumb, PAPER);
            fb.frame(crumb, rgb(0x8FB0D8), rgb(0x8FB0D8));
            let text = fonts.regular.elide(&self.breadcrumb(), crumb.w - 14);
            let hot = self.hover == Some(Part::Breadcrumb) && (self.page.is_some() || !self.query.is_empty());
            fonts.regular.draw(fb, crumb.x + 7, crumb.y + 3, &text, if hot { rgb(0x0066CC) } else { rgb(0x1F3864) });
        }
        // The search box, with its magnifier.
        if let Some(search) = self.search_rect() {
            fb.fill(search, PAPER);
            let edge = if self.focus == Part::Search { rgb(0x3399FF) } else { rgb(0x8FB0D8) };
            fb.frame(search, edge, edge);
            let shown = if self.query.is_empty() {
                ("Search Control Panel".to_string(), rgb(0x808080))
            } else {
                (self.query.clone(), theme.colors.text)
            };
            let text = fonts.regular.elide(&shown.0, search.w - 30);
            fonts.regular.draw(fb, search.x + 7, search.y + 4, &text, shown.1);
            if self.focus == Part::Search {
                let cx = search.x + 7 + fonts.regular.measure(&text) + 1;
                fb.vline(cx, search.y + 4, 14, theme.colors.text);
            }
            draw_icon_small(fb, IconKind::Search, search.right() - 20, search.y + 3);
        }
        // Under the band's right side: 7's "View by", Vista's Classic View link.
        if let (Some(rect), Some(label)) = (self.toggle_rect(), self.view_toggle_label())
            && self.look.has_search()
            && !(self.look == Look::Vista && self.view == View::Categories)
        {
            if self.look == Look::Seven {
                fb.fill(rect, PAPER);
                fb.frame(rect, rgb(0x8FB0D8), rgb(0x8FB0D8));
                fonts.regular.draw(fb, rect.x + 7, rect.y + 2, label, rgb(0x1F3864));
                fonts.regular.draw(fb, rect.right() - 14, rect.y + 2, "v", rgb(0x1F3864));
            } else {
                let hot = self.hover == Some(Part::ToggleView);
                fonts.regular.draw(fb, rect.x, rect.y + 2, label, rgb(0x0066CC));
                if hot {
                    fb.hline(rect.x, rect.y + 2 + fonts.regular.height, fonts.regular.measure(label), rgb(0x0066CC));
                }
            }
        }
        let _ = theme;
    }

    fn paint_pane(&self, fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts) {
        let pane_w = self.pane_w();
        if pane_w == 0 {
            return;
        }
        let content = self.content();
        let pane = Rect::new(content.x, content.y, pane_w, content.h);
        match self.look {
            Look::Xp => {
                // XP's blue pane, darker at the top, in both views as XP wore it,
                // with its white task boxes (the owner's reference screenshot,
                // lot 10): "Control Panel / Switch to Classic View", "See Also".
                for row in 0..pane.h {
                    let t = row * 64 / pane.h.max(1);
                    fb.hline(pane.x, pane.y + row, pane.w, rgb((((0x3C + t / 2) << 16) | ((0x6E + t / 2) << 8) | (0xC8 + t / 4)) as u32));
                }
                let box1 = Rect::new(pane.x + 8, pane.y + 10, pane.w - 16, 62);
                fb.fill(box1, PAPER);
                fb.fill(Rect::new(box1.x, box1.y, box1.w, 20), rgb(0x2A5DB0));
                fonts.bold.draw(fb, box1.x + 8, box1.y + 3, "Control Panel", PAPER);
                if let (Some(rect), Some(label)) = (self.toggle_rect(), self.view_toggle_label()) {
                    for (i, line) in wrap(fonts.regular, label, rect.w, 2).iter().enumerate() {
                        fonts.regular.draw(fb, rect.x, rect.y + i as i32 * 15, line, rgb(0x1F3864));
                        if self.hover == Some(Part::ToggleView) {
                            fb.hline(rect.x, rect.y + i as i32 * 15 + fonts.regular.height, fonts.regular.measure(line), rgb(0x1F3864));
                        }
                    }
                }
                let box2 = Rect::new(pane.x + 8, pane.y + 82, pane.w - 16, 62);
                fb.fill(box2, PAPER);
                fb.fill(Rect::new(box2.x, box2.y, box2.w, 20), rgb(0x2A5DB0));
                fonts.bold.draw(fb, box2.x + 8, box2.y + 3, "See Also", PAPER);
                fonts.regular.draw(fb, box2.x + 8, box2.y + 26, "Windows Update", rgb(0x1F3864));
                fonts.regular.draw(fb, box2.x + 8, box2.y + 42, "Help and Support", rgb(0x1F3864));
                if let Some(back) = self.back_rect() {
                    raised(fb, theme, back, self.pressed == Some(Part::Back));
                    let shift = i32::from(self.pressed == Some(Part::Back));
                    fonts.regular.draw(fb, back.x + 14 + shift, back.y + 5 + shift, "< Back", theme.colors.text);
                }
                if let Some(category) = self.page {
                    let mut y = pane.y + 170;
                    for line in wrap(fonts.bold, category.title(), XP_PANE_W - 28, 3) {
                        fonts.bold.draw(fb, pane.x + 14, y, &line, rgb(0xFFE8A0));
                        y += 16;
                    }
                }
            }
            Look::Vista => {
                // Vista's tasks pane: pale blue, the Home/Classic switch as links.
                fb.fill(pane, rgb(0xE3EDF9));
                fb.vline(pane.right() - 1, pane.y, pane.h, rgb(0xB8CCE4));
                fonts.bold.draw(fb, pane.x + 12, pane.y + 12, "Control Panel", rgb(0x1F3864));
                fonts.bold.draw(fb, pane.x + 12, pane.y + 28, "Home", rgb(0x1F3864));
                if let (Some(rect), Some(label)) = (self.toggle_rect(), self.view_toggle_label()) {
                    fonts.regular.draw(fb, rect.x, rect.y, label, rgb(0x0066CC));
                    if self.hover == Some(Part::ToggleView) {
                        fb.hline(rect.x, rect.y + fonts.regular.height, fonts.regular.measure(label), rgb(0x0066CC));
                    }
                }
                let mut y = pane.y + 104;
                for line in wrap(fonts.regular, "One click opens an applet. Search above finds any of them.", pane.w - 24, 4) {
                    fonts.regular.draw(fb, pane.x + 12, y, &line, rgb(0x404040));
                    y += 15;
                }
            }
            Look::Win98 | Look::Win2000 => {
                // The web-view pane: gradient, big title, the selected applet described.
                for row in 0..pane.h {
                    let t = row as u32 * 255 / pane.h.max(1) as u32;
                    let mix = |a: u32, b: u32| {
                        let ch = |sh: u32| (((a >> sh) & 0xFF) * (255 - t) + ((b >> sh) & 0xFF) * t) / 255;
                        rgb((ch(16) << 16) | (ch(8) << 8) | ch(0))
                    };
                    fb.hline(pane.x, pane.y + row, pane.w, mix(rgb(0xFFFFFF), rgb(0xBFD8D8)));
                }
                fb.vline(pane.right() - 1, pane.y, pane.h, rgb(0x7FA8A8));
                draw_icon(fb, IconKind::Sliders, pane.x + 12, pane.y + 12);
                let mut y = pane.y + 52;
                for line in wrap(fonts.bold, "Control Panel", pane.w - 24, 2) {
                    fonts.bold.draw(fb, pane.x + 12, y, &line, rgb(0x004040));
                    y += 16;
                }
                fb.hline(pane.x + 12, y + 2, pane.w - 24, rgb(0x7FA8A8));
                y += 12;
                if let Some(applet) = self.selected_applet() {
                    for line in wrap(fonts.bold, applet.name, pane.w - 24, 2) {
                        fonts.bold.draw(fb, pane.x + 12, y, &line, rgb(0x004040));
                        y += 15;
                    }
                    for line in wrap(fonts.regular, applet.about, pane.w - 24, 5) {
                        fonts.regular.draw(fb, pane.x + 12, y, &line, rgb(0x202020));
                        y += 14;
                    }
                }
                let _ = theme;
            }
            _ => {}
        }
    }

    fn paint_item(&self, fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts, i: usize) {
        let rect = self.item_rect(i);
        let content = self.content();
        if rect.bottom() <= content.y || rect.y >= content.bottom() {
            return;
        }
        let selected = i == self.selected;
        let modern = self.look.single_click();
        let name = self.item_name(i);
        let applet = if self.showing_categories() { None } else { self.applets().get(i).copied() };
        let unavailable = applet.is_some_and(|a| !a.action.available());
        let xp_home = self.look == Look::Xp && self.showing_categories();
        let name_color = if unavailable {
            rgb(0x808080)
        } else if xp_home {
            PAPER
        } else if modern {
            rgb(0x0066CC)
        } else {
            theme.colors.text
        };
        if selected && modern && !xp_home {
            fb.fill(rect.inset(2, 2, 2, 2), rgb(0xDCEBFC));
            fb.frame(rect.inset(2, 2, 2, 2), rgb(0x99C2E8), rgb(0x99C2E8));
        }
        match self.view {
            View::Grid => {
                self.paint_applet_icon(fb, applet, rect.x + (rect.w - 32) / 2, rect.y + 6);
                let lines = wrap(fonts.regular, name, rect.w - 8, 2);
                let mut y = rect.y + 42;
                for line in &lines {
                    let w = fonts.regular.measure(line);
                    let x = rect.x + (rect.w - w) / 2;
                    if selected && !modern {
                        fb.fill(Rect::new(x - 2, y - 1, w + 4, fonts.regular.height + 2), theme.colors.flash_face);
                        fonts.regular.draw(fb, x, y, line, theme.colors.flash_text);
                    } else {
                        fonts.regular.draw(fb, x, y, line, name_color);
                    }
                    y += fonts.regular.height + 1;
                }
                if selected && self.keys && self.focus == Part::Item(i) {
                    dotted(fb, Rect::new(rect.x + 4, rect.y + 40, rect.w - 8, (y - rect.y - 38).max(16)), theme.colors.text);
                }
            }
            View::Categories if self.showing_categories() => {
                let category = categories(self.look)[i];
                self.paint_category_icon(fb, category, rect.x + 12, rect.y + 10);
                let title = fonts.bold.elide(self.look.category_title(category), rect.w - 58);
                fonts.bold.draw(fb, rect.x + 54, rect.y + 10, &title, name_color);
                if self.hover == Some(Part::Item(i)) {
                    fb.hline(rect.x + 54, rect.y + 10 + fonts.bold.height, fonts.bold.measure(&title), name_color);
                }
                if self.look.has_search() {
                    // Vista/7 listed a few of the category's applets under its name.
                    let names: Vec<&str> = in_category(self.look, category).iter().take(3).map(|a| a.name).collect();
                    let mut y = rect.y + 28;
                    for line in wrap(fonts.regular, &names.join("  ·  "), rect.w - 58, 2) {
                        fonts.regular.draw(fb, rect.x + 54, y, &line, rgb(0x3C7A1E));
                        y += 14;
                    }
                } else if !xp_home {
                    let blurb = fonts.regular.elide(category.blurb(), rect.w - 58);
                    fonts.regular.draw(fb, rect.x + 54, rect.y + 28, &blurb, rgb(0x595959));
                }
                if selected && self.keys && self.focus == Part::Item(i) {
                    dotted(fb, rect.inset(3, 3, 3, 3), theme.colors.text);
                }
            }
            View::SmallIcons => {
                match applet {
                    Some(applet) => self.paint_applet_icon_small(fb, applet, rect.x + 6, rect.y + 4),
                    None => draw_icon_small(fb, IconKind::Sliders, rect.x + 6, rect.y + 4),
                }
                let shown = fonts.regular.elide(name, rect.w - 30);
                fonts.regular.draw(fb, rect.x + 26, rect.y + 5, &shown, name_color);
                if selected && self.keys && self.focus == Part::Item(i) {
                    dotted(fb, rect.inset(2, 2, 2, 2), theme.colors.text);
                }
            }
            _ => {
                self.paint_applet_icon(fb, applet, rect.x + 8, rect.y + (rect.h - 32) / 2);
                let shown = fonts.regular.elide(name, rect.w - 56);
                fonts.regular.draw(fb, rect.x + 50, rect.y + 6, &shown, name_color);
                if modern && self.hover == Some(Part::Item(i)) {
                    fb.hline(rect.x + 50, rect.y + 6 + fonts.regular.height, fonts.regular.measure(&shown), name_color);
                }
                if let Some(applet) = applet {
                    let about = fonts.regular.elide(applet.about, rect.w - 56);
                    fonts.regular.draw(fb, rect.x + 50, rect.y + 23, &about, rgb(0x595959));
                }
                if selected && self.keys && self.focus == Part::Item(i) {
                    dotted(fb, rect.inset(3, 3, 3, 3), theme.colors.text);
                }
            }
        }
    }

    fn paint_scroll(&self, fb: &mut Framebuffer, theme: &Theme) {
        let Some(track) = self.scroll_rect() else { return };
        fb.fill(track, rgb(0xE8E4DC));
        for (part, rect, up) in [
            (Part::ScrollUp, Rect::new(track.x, track.y, SCROLL_W, SCROLL_W), true),
            (Part::ScrollDown, Rect::new(track.x, track.bottom() - SCROLL_W, SCROLL_W, SCROLL_W), false),
        ] {
            raised(fb, theme, rect, self.pressed == Some(part));
            let (cx, cy) = (rect.x + SCROLL_W / 2, rect.y + SCROLL_W / 2);
            for d in 0..4 {
                let (half, y) = (d, if up { cy + 2 - d } else { cy - 2 + d });
                fb.hline(cx - half, y, 2 * half + 1, theme.colors.text);
            }
        }
        if let Some(thumb) = self.thumb_rect() {
            raised(fb, theme, thumb, self.pressed == Some(Part::ScrollThumb));
        }
    }
}

/// `kind`'s picture at 16x16 (7's small icons, the search magnifier).
fn draw_icon_small(fb: &mut Framebuffer, kind: IconKind, x: i32, y: i32) {
    let mut big = Framebuffer::new(32, 32, PAPER);
    draw_icon(&mut big, kind, 0, 0);
    let icon = Icon { width: 32, height: 32, pixels: big.pixels }.downscaled(16);
    fb.draw_icon(&icon, x, y);
}

/// A category's picture on a home page.
fn category_icon(category: Category) -> IconKind {
    match category {
        Category::Security => IconKind::Shield,
        Category::Appearance => IconKind::Monitor,
        Category::PrintersHardware => IconKind::Printer,
        Category::NetworkInternet => IconKind::Network,
        Category::UserAccounts => IconKind::User,
        Category::Programs => IconKind::Programs,
        Category::DateTimeLanguage => IconKind::Clock,
        Category::SoundsSpeech => IconKind::Speaker,
        Category::Accessibility => IconKind::Accessibility,
        Category::Performance => IconKind::Computer,
    }
}

impl Form for ControlPanelWindow {
    type Part = Part;

    fn title(&self) -> &str {
        &self.title
    }

    fn size(&self) -> (i32, i32) {
        match self.look {
            Look::Win31 => (540, 404),
            Look::Win95 | Look::Win98 | Look::Win2000 => (580, 434),
            Look::Xp => (660, 504),
            Look::Vista | Look::Seven => (700, 524),
        }
    }

    fn layout(&mut self, _fonts: &Fonts) {}

    fn paint(&self, fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts) {
        let (w, _) = self.size();
        let icon = crate::era_icons::sized(&self.pack_icons, "icons/control-panel", 16)
            .unwrap_or_else(|| window_icons::icon(self.look.era(), ClassicWindow::ControlPanel));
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
        let content = self.content();
        fb.fill(content, PAPER);
        if self.look == Look::Xp && self.showing_categories() {
            // XP's category page is blue to the edges (the reference), with
            // "Pick a category" over the two columns.
            for row in 0..content.h {
                let t = row * 64 / content.h.max(1);
                fb.hline(content.x, content.y + row, content.w, rgb((((0x4A + t / 2) << 16) | ((0x7E + t / 2) << 8) | (0xD8 + t / 4)) as u32));
            }
        }
        if self.look == Look::Win31 {
            // 3.1's double-ruled group frame inside the window, no status bar.
            fb.frame(content.inset(-3, -3, -3, -3), theme.colors.shadow, theme.colors.shadow);
            fb.frame(content.inset(-1, -1, -1, -1), theme.colors.shadow, theme.colors.shadow);
        } else if !self.look.single_click() {
            sunken(fb, theme, content.inset(-2, -2, -2, -2));
        } else {
            fb.frame(content.inset(-1, -1, -1, -1), rgb(0xB8CCE4), rgb(0xB8CCE4));
        }
        self.paint_pane(fb, theme, fonts);
        if self.look == Look::Xp && self.showing_categories() {
            fonts.bold.draw(fb, content.x + XP_PANE_W + 16, content.y + 10, "Pick a category", PAPER);
        }
        for i in 0..self.item_count() {
            self.paint_item(fb, theme, fonts, i);
        }
        self.paint_scroll(fb, theme);
        self.paint_header(fb, theme, fonts);
        if self.status_h() > 0 {
            let status = self.status_rect();
            if self.look == Look::Seven {
                // 7's details pane: pale blue, the selected applet and what it does.
                fb.fill(status, rgb(0xEAF2FB));
                fb.frame(status, rgb(0xB8CCE4), rgb(0xB8CCE4));
                if let Some(applet) = self.selected_applet() {
                    self.paint_applet_icon_small(fb, applet, status.x + 8, status.y + 10);
                }
                let text = fonts.regular.elide(&self.status_text(), status.w - 40);
                fonts.regular.draw(fb, status.x + 32, status.y + 11, &text, rgb(0x1F3864));
            } else {
                fb.fill(status, theme.colors.face);
                sunken(fb, theme, status);
                let count = format!("{} object(s)   ", self.item_count());
                let text = fonts.regular.elide(&format!("{count}{}", self.status_text()), status.w - 12);
                fonts.regular.draw(fb, status.x + 6, status.y + 4, &text, theme.colors.text);
            }
        }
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
        if self.toggle_rect().is_some_and(|r| r.contains(x, y)) {
            return Some(Part::ToggleView);
        }
        if self.back_rect().is_some_and(|r| r.contains(x, y)) {
            return Some(Part::Back);
        }
        if self.search_rect().is_some_and(|r| r.contains(x, y)) {
            return Some(Part::Search);
        }
        if self.breadcrumb_rect().is_some_and(|r| r.contains(x, y)) {
            return Some(Part::Breadcrumb);
        }
        if let Some(track) = self.scroll_rect()
            && track.contains(x, y)
        {
            if y < track.y + SCROLL_W {
                return Some(Part::ScrollUp);
            }
            if y >= track.bottom() - SCROLL_W {
                return Some(Part::ScrollDown);
            }
            if self.thumb_rect().is_some_and(|r| r.contains(x, y)) {
                return Some(Part::ScrollThumb);
            }
            return Some(Part::ScrollTrack);
        }
        let content = self.content();
        if content.contains(x, y) {
            for i in 0..self.item_count() {
                let rect = self.item_rect(i);
                if rect.contains(x, y) && rect.y >= content.y && rect.bottom() <= content.bottom() + self.row_h() {
                    return Some(Part::Item(i));
                }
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
            Part::ToggleView => self.toggle_rect(),
            Part::Back => self.back_rect(),
            Part::Breadcrumb => self.breadcrumb_rect(),
            Part::Search => self.search_rect(),
            Part::Item(i) => (i < self.item_count()).then(|| self.item_rect(i)),
            Part::Open => None,
            Part::ScrollUp => self.scroll_rect().map(|t| Rect::new(t.x, t.y, SCROLL_W, SCROLL_W)),
            Part::ScrollDown => self.scroll_rect().map(|t| Rect::new(t.x, t.bottom() - SCROLL_W, SCROLL_W, SCROLL_W)),
            Part::ScrollTrack => self.scroll_rect(),
            Part::ScrollThumb => self.thumb_rect(),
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
        let mut stops = vec![Part::Item(self.selected)];
        if self.search_rect().is_some() {
            stops.push(Part::Search);
        }
        if self.back_rect().is_some() {
            stops.push(Part::Back);
        }
        if self.toggle_rect().is_some() {
            stops.push(Part::ToggleView);
        }
        stops
    }

    fn set_pressed(&mut self, part: Option<Part>) {
        self.pressed = part;
    }

    fn set_active(&mut self, active: bool) {
        self.active = active;
    }

    fn show_keys(&mut self) {
        self.keys = true;
    }

    fn enter(&self) -> Part {
        match self.focus {
            Part::ToggleView | Part::Back | Part::Breadcrumb => self.focus,
            _ => Part::Open,
        }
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
                    self.scroll = 0;
                    return Some(Vec::new());
                }
                Key::Escape => {
                    self.query.clear();
                    self.selected = 0;
                    self.scroll = 0;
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
        let page = self.visible_rows() as i32;
        match key {
            Key::Left => self.move_by(-1, 0),
            Key::Right => self.move_by(1, 0),
            Key::Up => self.move_by(0, -1),
            Key::Down => self.move_by(0, 1),
            Key::Home => self.select(0),
            Key::End => self.select(self.item_count().saturating_sub(1)),
            Key::PageUp => self.move_by(0, -page),
            Key::PageDown => self.move_by(0, page),
            Key::Enter | Key::Space => {
                return Some(match self.focus {
                    Part::ToggleView => vec![Effect::Activate(Part::ToggleView)],
                    Part::Back => vec![Effect::Activate(Part::Back)],
                    Part::Breadcrumb => vec![Effect::Activate(Part::Breadcrumb)],
                    _ => self.activate_selected(),
                });
            }
            Key::Escape if !self.query.is_empty() => {
                self.query.clear();
                self.selected = 0;
                self.scroll = 0;
            }
            Key::Escape if self.page.is_some() => self.go_back(),
            Key::Other(0x08) if self.page.is_some() => self.go_back(),
            _ => return None,
        }
        Some(Vec::new())
    }

    fn typed(&mut self, ch: char) -> Vec<Effect<Part>> {
        if self.focus == Part::Search && self.look.has_search() {
            if !ch.is_control() && self.query.chars().count() < 48 {
                self.query.push(ch);
                self.selected = 0;
                self.scroll = 0;
            }
            return Vec::new();
        }
        // Type-ahead, as Explorer's list views: the next item starting with the letter.
        let count = self.item_count();
        for step in 1..=count {
            let i = (self.selected + step) % count.max(1);
            if self.item_name(i).chars().next().is_some_and(|first| first.eq_ignore_ascii_case(&ch)) {
                self.select(i);
                break;
            }
        }
        Vec::new()
    }

    fn access(&mut self, _ch: char) -> Vec<Effect<Part>> {
        Vec::new()
    }

    fn space(&mut self) -> Vec<Effect<Part>> {
        self.key(Key::Space, Mods::default()).unwrap_or_default()
    }

    fn press(&mut self, part: Option<Part>, _x: i32, y: i32) -> Press<Part> {
        match part {
            Some(Part::Minimize | Part::Close | Part::ToggleView | Part::Back | Part::Breadcrumb) => Press::Hold(part.unwrap()),
            Some(Part::Icon) => Press::Act(Part::Icon),
            Some(Part::Search) => {
                self.focus = Part::Search;
                Press::Done
            }
            Some(Part::Item(i)) => {
                self.select(i);
                if self.look.single_click() {
                    if self.showing_categories() {
                        self.activate_selected();
                        Press::Done
                    } else {
                        Press::Act(Part::Open)
                    }
                } else {
                    Press::Done
                }
            }
            Some(Part::ScrollUp) => {
                self.scroll = self.scroll.saturating_sub(1);
                Press::Done
            }
            Some(Part::ScrollDown) => {
                self.scroll = (self.scroll + 1).min(self.max_scroll());
                Press::Done
            }
            Some(Part::ScrollTrack) => {
                let page = self.visible_rows();
                if self.thumb_rect().is_some_and(|thumb| y < thumb.y) {
                    self.scroll = self.scroll.saturating_sub(page);
                } else {
                    self.scroll = (self.scroll + page).min(self.max_scroll());
                }
                Press::Done
            }
            Some(Part::ScrollThumb) => Press::Grab(Part::ScrollThumb, self.scroll as i32),
            _ => Press::Nothing,
        }
    }

    fn double_click(&mut self, x: i32, y: i32) -> Option<Vec<Effect<Part>>> {
        match self.hit(x, y) {
            Some(Part::Item(i)) => {
                self.select(i);
                Some(self.activate_selected())
            }
            _ => None,
        }
    }

    fn drag(&mut self, part: Part, grab_y: i32, value: i32, _x: i32, y: i32) -> bool {
        if part != Part::ScrollThumb {
            return false;
        }
        let span = self.content().h - 2 * SCROLL_W;
        let rows = if span > 0 { (y - grab_y) * self.total_rows() as i32 / span } else { 0 };
        let scroll = (value + rows).clamp(0, self.max_scroll() as i32) as usize;
        let changed = scroll != self.scroll;
        self.scroll = scroll;
        changed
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

    fn wheel(&mut self, notches: i32) {
        let scroll = self.scroll as i32 - notches;
        self.scroll = scroll.clamp(0, self.max_scroll() as i32) as usize;
    }

    fn pointer(&self, x: i32, y: i32) -> Pointer {
        match self.hit(x, y) {
            Some(Part::ToggleView | Part::Back | Part::Breadcrumb) => Pointer::Hand,
            Some(Part::Item(_)) if self.look.single_click() => Pointer::Hand,
            _ => Pointer::Arrow,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn look_of_maps_every_running_look() {
        assert_eq!(Look::of(Era::Win95, BarStyle::Win31), Look::Win31);
        assert_eq!(Look::of(Era::Win95, BarStyle::Classic), Look::Win95);
        assert_eq!(Look::of(Era::Win98, BarStyle::Classic), Look::Win98);
        assert_eq!(Look::of(Era::Win2000, BarStyle::Classic), Look::Win2000);
        assert_eq!(Look::of(Era::Win2000, BarStyle::Xp), Look::Xp);
        assert_eq!(Look::of(Era::Win2000, BarStyle::Vista), Look::Vista);
        assert_eq!(Look::of(Era::Win2000, BarStyle::Seven), Look::Seven);
    }

    #[test]
    fn every_look_has_a_broad_catalogue_without_duplicates() {
        for look in Look::ALL {
            let items = catalog(look);
            assert!(items.len() >= 14, "{} has only {} applets", look.title(), items.len());
            let ids: HashSet<&str> = items.iter().map(|a| a.id).collect();
            assert_eq!(ids.len(), items.len(), "{} repeats an applet id", look.title());
            let names: HashSet<&str> = items.iter().map(|a| a.name).collect();
            assert_eq!(names.len(), items.len(), "{} repeats an applet name", look.title());
            for applet in &items {
                assert!(!applet.name.is_empty() && !applet.about.is_empty(), "{}: {}", look.title(), applet.id);
                assert!(Category::ALL.contains(&applet.category));
            }
            // Every category shown has applets, and every applet's category is shown.
            for category in categories(look) {
                assert!(!in_category(look, category).is_empty(), "{}: empty {:?}", look.title(), category);
            }
            for applet in &items {
                assert!(categories(look).contains(&applet.category), "{}: {} in a hidden category", look.title(), applet.id);
            }
        }
    }

    #[test]
    fn era_names_and_presence_are_historically_plausible() {
        // Add/Remove Programs grows up; Personalization and Action Center are late; 3.1 has
        // neither a taskbar nor Accessibility Options.
        assert_eq!(applet(Look::Win98, "programs").unwrap().name, "Add/Remove Programs");
        assert_eq!(applet(Look::Xp, "programs").unwrap().name, "Add or Remove Programs");
        assert_eq!(applet(Look::Seven, "programs").unwrap().name, "Programs and Features");
        assert!(applet(Look::Xp, "display").is_some_and(|a| a.name == "Display"));
        assert!(applet(Look::Vista, "display").is_some_and(|a| a.name == "Personalization"));
        assert!(applet(Look::Seven, "action-center").is_some());
        assert!(applet(Look::Vista, "action-center").is_none());
        assert!(applet(Look::Win31, "taskbar").is_none());
        assert!(applet(Look::Win31, "accessibility").is_none());
        assert!(applet(Look::Win95, "accessibility").is_some());
        assert!(applet(Look::Seven, "accessibility").is_some_and(|a| a.name == "Ease of Access Center"));
        assert!(applet(Look::Win95, "firewall").is_none());
        assert!(applet(Look::Xp, "firewall").is_some());
        assert!(applet(Look::Seven, "credential-manager").is_some());
        assert!(applet(Look::Vista, "credential-manager").is_none());
        // The broad coverage the panel promises, in the look that had it all (7).
        for id in [
            "display", "mouse", "keyboard", "sounds", "date-time", "programs", "system", "fonts", "printers", "network", "users",
            "power", "regional", "accessibility", "internet-options", "game-controllers", "scanners-cameras", "scheduled-tasks",
            "admin-tools", "folder-options", "default-programs", "action-center", "backup", "credential-manager", "device-manager",
            "firewall", "autoplay", "color-management", "speech", "indexing", "recovery", "sync-center", "phone-modem", "add-hardware",
        ] {
            assert!(applet(Look::Seven, id).is_some(), "Windows 7 lacks {id}");
        }
    }

    #[test]
    fn every_action_is_well_formed() {
        for applet in APPLETS {
            match applet.action {
                Action::Own(screen) => {
                    assert!(screen.sibling_exe().ends_with(".exe"));
                    assert!(!screen.fallback().describe().is_empty());
                }
                Action::Real(Real::ControlName(name)) => {
                    assert!(name.starts_with("Microsoft.") && name.len() > 10, "{}: {name}", applet.id);
                    assert!(name.chars().all(|c| c.is_ascii_alphanumeric() || c == '.'), "{}: {name}", applet.id);
                }
                Action::Real(Real::ControlArgs(args)) => {
                    let known_word = ["fonts", "printers", "schedtasks", "admintools", "folders"].contains(&args);
                    assert!(known_word || args.contains(".cpl"), "{}: {args}", applet.id);
                    assert!(!args.contains(['"', ';', '&', '|']), "{}: {args}", applet.id);
                }
                Action::Real(Real::MsSettings(page)) => {
                    assert!(!page.is_empty() && page.chars().all(|c| c.is_ascii_lowercase() || c == '-'), "{}: {page}", applet.id);
                }
                Action::Real(Real::SystemProgram(program)) => {
                    assert!(program.ends_with(".exe") || program.ends_with(".msc"), "{}: {program}", applet.id);
                    assert!(!program.contains(['\\', '/', ' ']), "{}: {program}", applet.id);
                }
                Action::Unavailable(why) => assert!(why.len() > 10, "{}: reason too thin", applet.id),
            }
        }
        // The four own screens are the ones Bevel95 has, in the classic looks.
        for (look, id, screen) in [
            (Look::Win98, "display", OwnScreen::Display),
            (Look::Win2000, "programs", OwnScreen::AddRemovePrograms),
            (Look::Win95, "date-time", OwnScreen::DateTime),
            (Look::Xp, "taskbar", OwnScreen::TaskbarSettings),
        ] {
            assert_eq!(applet(look, id).unwrap().action, Action::Own(screen), "{id}");
        }
    }

    #[test]
    fn grid_layout_and_hit_test_agree() {
        let window = ControlPanelWindow::new(Look::Win98);
        assert_eq!(window.view(), View::Grid);
        assert_eq!(window.item_count(), catalog(Look::Win98).len());
        for i in 0..window.item_count() {
            let rect = window.item_rect(i);
            // Items in the first rows are inside the window and hit themselves.
            if rect.bottom() <= window.size().1 {
                assert_eq!(window.hit(rect.x + rect.w / 2, rect.y + 20), Some(Part::Item(i)), "item {i}");
            }
        }
        // No two visible items overlap.
        for i in 0..window.item_count() {
            for j in i + 1..window.item_count() {
                let (a, b) = (window.item_rect(i), window.item_rect(j));
                let overlap = a.x < b.right() && b.x < a.right() && a.y < b.bottom() && b.y < a.bottom();
                assert!(!overlap, "items {i} and {j} overlap");
            }
        }
        assert_eq!(window.hit(2, 2), None, "the frame is no part");
        let close = window.rect(Part::Close).unwrap();
        assert_eq!(window.hit(close.x + 2, close.y + 2), Some(Part::Close));
    }

    #[test]
    fn keyboard_navigation_moves_and_clamps() {
        let mut window = ControlPanelWindow::new(Look::Win2000);
        let cols = window.columns();
        assert!(cols >= 4);
        window.key(Key::Right, Mods::default());
        assert_eq!(window.selected(), 1);
        window.key(Key::Down, Mods::default());
        assert_eq!(window.selected(), 1 + cols);
        window.key(Key::Up, Mods::default());
        window.key(Key::Left, Mods::default());
        assert_eq!(window.selected(), 0);
        window.key(Key::Left, Mods::default());
        assert_eq!(window.selected(), 0, "clamped at the first item");
        window.key(Key::End, Mods::default());
        assert_eq!(window.selected(), window.item_count() - 1);
        window.key(Key::Down, Mods::default());
        assert_eq!(window.selected(), window.item_count() - 1, "clamped at the last item");
        window.key(Key::Home, Mods::default());
        assert_eq!(window.selected(), 0);
        // Enter opens the selected applet through the host.
        let effects = window.key(Key::Enter, Mods::default()).unwrap();
        assert_eq!(effects, vec![Effect::Activate(Part::Open)]);
        assert_eq!(window.selected_applet().unwrap().id, "display");
        // Type-ahead jumps by first letter.
        window.typed('m');
        assert!(window.item_name(window.selected()).starts_with('M'));
    }

    #[test]
    fn xp_categories_open_and_go_back() {
        let mut window = ControlPanelWindow::new(Look::Xp);
        assert_eq!(window.view(), View::Categories);
        assert_eq!(window.item_count(), categories(Look::Xp).len());
        assert!(window.selected_applet().is_none(), "categories are not applets");
        // Enter on a category turns the page here, without the host.
        let effects = window.key(Key::Enter, Mods::default()).unwrap();
        assert!(effects.is_empty());
        assert_eq!(window.page(), Some(categories(Look::Xp)[0]));
        assert!(window.selected_applet().is_some());
        assert_eq!(window.item_count(), in_category(Look::Xp, categories(Look::Xp)[0]).len());
        // Esc goes back instead of closing.
        window.key(Key::Escape, Mods::default());
        assert_eq!(window.page(), None);
        // The classic view switch keeps the selected applet.
        window.key(Key::Down, Mods::default());
        window.key(Key::Enter, Mods::default());
        let keep = window.selected_applet().unwrap().id;
        window.toggle_view();
        assert_eq!(window.view(), View::Grid);
        assert_eq!(window.selected_applet().unwrap().id, keep);
        window.toggle_view();
        assert_eq!(window.view(), View::Categories);
        assert_eq!(window.page(), None);
    }

    #[test]
    fn vista_and_seven_open_on_the_category_home() {
        for look in [Look::Vista, Look::Seven] {
            let mut window = ControlPanelWindow::new(look);
            assert_eq!(window.view(), View::Categories, "{}", look.title());
            assert!(window.showing_categories());
            assert_eq!(window.item_count(), categories(look).len());
            assert!(window.selected_applet().is_none());
            assert_eq!(window.breadcrumb(), "Control Panel");
            // A category turns the page; the breadcrumb names the way back.
            window.key(Key::Enter, Mods::default());
            assert!(window.page().is_some());
            assert!(window.breadcrumb().starts_with("Control Panel  >  "));
            assert!(window.selected_applet().is_some());
            window.go_home();
            assert!(window.showing_categories());
            // Single click on an applet opens it, as a link.
            window.key(Key::Enter, Mods::default());
            let rect = window.item_rect(window.selected());
            assert_eq!(window.press(Some(Part::Item(window.selected())), rect.x + 4, rect.y + 4), Press::Act(Part::Open));
        }
    }

    #[test]
    fn vista_classic_view_and_seven_view_by_cycle() {
        let mut vista = ControlPanelWindow::new(Look::Vista);
        assert_eq!(vista.view_toggle_label(), Some("Classic View"));
        vista.toggle_view();
        assert_eq!(vista.view(), View::Grid);
        assert_eq!(vista.item_count(), catalog(Look::Vista).len());
        assert_eq!(vista.view_toggle_label(), Some("Control Panel Home"));
        vista.toggle_view();
        assert_eq!(vista.view(), View::Categories);

        let mut seven = ControlPanelWindow::new(Look::Seven);
        assert_eq!(seven.view_toggle_label(), Some("View by: Category"));
        seven.toggle_view();
        assert_eq!((seven.view(), seven.view_toggle_label()), (View::Grid, Some("View by: Large icons")));
        assert!(seven.columns() > 1);
        seven.toggle_view();
        assert_eq!((seven.view(), seven.view_toggle_label()), (View::SmallIcons, Some("View by: Small icons")));
        assert!(seven.columns() > 1 && seven.row_h() < LIST_ROW);
        seven.toggle_view();
        assert_eq!(seven.view(), View::Categories);
    }

    #[test]
    fn vista_and_seven_search_filters_the_catalogue() {
        for look in [Look::Vista, Look::Seven] {
            let mut window = ControlPanelWindow::new(look);
            assert!(window.search_rect().is_some() && window.breadcrumb_rect().is_some());
            window.press(Some(Part::Search), 0, 0);
            for ch in "mouse".chars() {
                window.typed(ch);
            }
            assert_eq!(window.query(), "mouse");
            assert!(!window.showing_categories());
            assert!(window.item_count() >= 1);
            assert_eq!(window.selected_applet().unwrap().id, "mouse");
            assert!(window.breadcrumb().contains("Search results"));
            // Backspace edits; Escape clears back to the home page.
            window.key(Key::Other(0x08), Mods::default());
            assert_eq!(window.query(), "mous");
            window.key(Key::Escape, Mods::default());
            assert_eq!(window.query(), "");
            assert!(window.showing_categories());
        }
        // The earlier eras have no search box to focus.
        for look in [Look::Win31, Look::Win95, Look::Win98, Look::Win2000, Look::Xp] {
            let window = ControlPanelWindow::new(look);
            assert!(window.search_rect().is_none(), "{}", look.title());
        }
    }

    #[test]
    fn category_names_are_each_eras_own() {
        assert_eq!(Look::Xp.category_title(Category::Appearance), "Appearance and Themes");
        assert_eq!(Look::Vista.category_title(Category::Appearance), "Appearance and Personalization");
        assert_eq!(Look::Seven.category_title(Category::Appearance), "Appearance and Personalization");
        assert_eq!(Look::Vista.category_title(Category::Security), "Security");
        assert_eq!(Look::Seven.category_title(Category::Security), "System and Security");
        assert_eq!(Look::Vista.category_title(Category::UserAccounts), "User Accounts");
        assert_eq!(Look::Seven.category_title(Category::UserAccounts), "User Accounts and Family Safety");
        assert_eq!(Look::Seven.category_title(Category::Accessibility), "Ease of Access");
        // Vista and 7 do not read as the same panel.
        let vista: Vec<&str> = Category::ALL.iter().map(|&c| Look::Vista.category_title(c)).collect();
        let seven: Vec<&str> = Category::ALL.iter().map(|&c| Look::Seven.category_title(c)).collect();
        assert_ne!(vista, seven);
    }

    #[test]
    fn era_furniture_differs() {
        // Panes: XP blue in both views, Vista tasks on Home only, web view on 98/2000.
        let xp = ControlPanelWindow::new(Look::Xp);
        assert_eq!(xp.pane_w(), XP_PANE_W);
        let mut xp_classic = ControlPanelWindow::new(Look::Xp);
        xp_classic.toggle_view();
        assert_eq!(xp_classic.pane_w(), XP_PANE_W);
        assert_eq!(ControlPanelWindow::new(Look::Vista).pane_w(), VISTA_PANE_W);
        assert_eq!(ControlPanelWindow::new(Look::Seven).pane_w(), 0);
        assert_eq!(ControlPanelWindow::new(Look::Win98).pane_w(), WEB_PANE_W);
        assert_eq!(ControlPanelWindow::new(Look::Win2000).pane_w(), WEB_PANE_W);
        assert_eq!(ControlPanelWindow::new(Look::Win95).pane_w(), 0);
        assert_eq!(ControlPanelWindow::new(Look::Win31).pane_w(), 0);
        // Status: none on 3.1/Vista, details pane on 7, classic bar elsewhere.
        assert_eq!(ControlPanelWindow::new(Look::Win31).status_h(), 0);
        assert_eq!(ControlPanelWindow::new(Look::Vista).status_h(), 0);
        assert!(ControlPanelWindow::new(Look::Seven).status_h() > STATUS_H);
        assert_eq!(ControlPanelWindow::new(Look::Win95).status_h(), STATUS_H);
    }

    #[test]
    fn classic_click_selects_and_double_click_opens() {
        let mut window = ControlPanelWindow::new(Look::Win95);
        let rect = window.item_rect(3);
        assert_eq!(window.press(Some(Part::Item(3)), rect.x + 4, rect.y + 4), Press::Done);
        assert_eq!(window.selected(), 3);
        let effects = window.double_click(rect.x + 4, rect.y + 20).unwrap();
        assert_eq!(effects, vec![Effect::Activate(Part::Open)]);
    }

    #[test]
    fn scrolling_keeps_the_selection_visible() {
        let mut window = ControlPanelWindow::new(Look::Seven);
        window.toggle_view(); // Large icons: the whole catalogue, more than fits
        window.key(Key::End, Mods::default());
        let rect = window.item_rect(window.selected());
        let content = window.content();
        assert!(rect.y >= content.y && rect.bottom() <= content.bottom(), "last item visible: {rect:?} in {content:?}");
        assert!(window.scroll > 0, "the list scrolled");
        window.wheel(100);
        assert_eq!(window.scroll, 0);
        window.wheel(-100);
        assert_eq!(window.scroll, window.max_scroll());
        // The scroll bar is there exactly when the items do not fit.
        assert!(window.scroll_rect().is_some());
        let classic = ControlPanelWindow::new(Look::Win31);
        assert_eq!(classic.scroll_rect().is_some(), classic.max_scroll() > 0);
    }

    #[test]
    fn status_line_says_what_opening_does() {
        let mut window = ControlPanelWindow::new(Look::Win98);
        assert!(window.status_text().contains("Display Properties"), "{}", window.status_text());
        let at = catalog(Look::Win98).iter().position(|a| a.id == "mouse").unwrap();
        window.select(at);
        assert!(window.status_text().contains("Mouse Properties"), "{}", window.status_text());
        let at = catalog(Look::Win98).iter().position(|a| a.id == "infrared").unwrap();
        window.select(at);
        assert!(window.status_text().contains("unavailable"), "{}", window.status_text());
    }

    #[test]
    fn program_icon_is_drawn_at_any_size() {
        for size in [16, 32, 48] {
            let icon = program_icon(size);
            assert_eq!((icon.width, icon.height), (size, size));
            assert!(icon.pixels.iter().any(|&p| p >> 24 != 0), "size {size} is blank");
        }
    }
}
