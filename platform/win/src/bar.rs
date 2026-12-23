//! The bar window: a borderless, always-on-top strip along the bottom of the main screen.
//! It reserves its space like the real taskbar (an appbar), never takes the keyboard focus
//! from your apps, and paints itself with `bevel_core` at 1×, scaled up by a whole number.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};

use bevel_core::taskbar_record::Owed;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use bevel_core::bar_menu::{self, BarCommand};
use bevel_core::config::{self, AltTab, Config, LogonScreens, QuickSearch, StartOptions, TaskbarOptions, WinE, WindowsKey};
use bevel_core::datetime::Moment;
use bevel_core::desktop::DesktopCommand;
use bevel_core::dialog::DialogKind;
use bevel_core::fb::{Framebuffer, Icon, Rect};
use bevel_core::flyout::{self, Flyout};
use bevel_core::layout::BarLayout;
use bevel_core::paint::{self, Bar, ScrollArrow, Task, TaskState};
use bevel_core::programs::{Folder, Shown};
use bevel_core::properties::Page;
use bevel_core::scale::Scale;
use bevel_core::start::{self, StartEntry};
use bevel_core::tasks::{self, ButtonPress, Click, ClickState, Group, Motion, Release, TaskList, WindowInfo};
use bevel_core::text::{Font, Fonts};
use bevel_core::theme::{self, Depth, Era, Theme};
use bevel_core::window_icons;
use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HWND, LPARAM, LRESULT, POINT, RECT, SYSTEMTIME, WPARAM,
};
use windows_sys::Win32::Globalization::{DATE_LONGDATE, GetDateFormatEx, GetTimeFormatEx, TIME_NOSECONDS};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, EndPaint, GetMonitorInfoW, InvalidateRect, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromPoint,
    PAINTSTRUCT, UpdateWindow,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::System::Threading::{CreateMutexW, GetCurrentProcessId};
use windows_sys::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForMonitor, GetSystemMetricsForDpi, MDT_EFFECTIVE_DPI,
    SetProcessDpiAwarenessContext,
};
use windows_sys::Win32::UI::Controls::WM_MOUSELEAVE;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetCapture, GetDoubleClickTime, MOD_CONTROL, MOD_NOREPEAT, MOD_WIN, RegisterHotKey, ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT,
    TrackMouseEvent, UnregisterHotKey,
};
use windows_sys::Win32::UI::Shell::{ABN_FULLSCREENAPP, ABN_POSCHANGED};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DeregisterShellHookWindow, DestroyWindow, DispatchMessageW,
    GetCursorPos, GetMessageW, HSHELL_HIGHBIT, HSHELL_REDRAW, HTCLIENT, WM_SETCURSOR,
    HSHELL_WINDOWACTIVATED, HSHELL_WINDOWCREATED, HSHELL_WINDOWDESTROYED, HWND_BOTTOM, HWND_NOTOPMOST, HWND_TOP,
    HWND_TOPMOST, IDC_ARROW,
    KillTimer, LoadCursorW, MA_NOACTIVATE, MSG, PostMessageW, PostQuitMessage, RegisterClassExW,
    RegisterShellHookWindow, RegisterWindowMessageW, SW_HIDE, SW_SHOWNA, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
    SM_CXDRAG, SetTimer, SetWindowPos, ShowWindow, TranslateMessage, WM_APP, WM_CAPTURECHANGED, WM_DESTROY, WM_DISPLAYCHANGE,
    WM_DPICHANGED, WM_ENDSESSION, WM_ERASEBKGND, WM_HOTKEY, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MBUTTONUP,
    WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_PAINT, WM_QUERYENDSESSION, WM_RBUTTONDOWN, WM_RBUTTONUP, WM_SETTINGCHANGE,
    WM_TIMER, WM_WINDOWPOSCHANGED, WNDCLASSEXW, WNDPROC, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

use crate::fullscreen::{Fullscreen, HSHELL_FULLSCREENENTER, HSHELL_FULLSCREENEXIT};
use crate::log::{data_dir, log, log_win32};
use bevel_winkit::perf::{self, Metric};
use bevel_winkit::state_file;
use crate::util::{Private, blit, point, rect_h, rect_w, wide};
use crate::{
    about_window, appbar, apps, audio, autostart, datetime_window, desktop, dialogs, explorer, find_window, font, keys, kit, own_icon, popup,
    properties_window, quick_launch, start_menu, status, tip, tray, volume_popup, watcher, window_list, zones,
};

/// Bevel95's own notification icons, the network connection and the battery (Windows 11 hands
/// out neither): keys no program's icon has (no window handle is negative).
pub const NETWORK_KEY: tray::Key = (-95, 1);
pub const POWER_KEY: tray::Key = (-95, 2);
/// How often (in ticks) the connection's counters are looked at: the screens' blink rate.
const NETWORK_TICKS: u32 = 2;
/// Windows' own Display settings (the screen's resolution and scale): what Properties on the
/// desktop's menu opens, where Windows 95 to XP had their Display Properties.
pub const WINDOWS_DISPLAY_SETTINGS: &str = "ms-settings:display";

/// Not in windows-sys; WinUser.h defines them as HSHELL_REDRAW | HSHELL_HIGHBIT and
/// HSHELL_WINDOWACTIVATED | HSHELL_HIGHBIT.
const HSHELL_FLASH: u32 = HSHELL_REDRAW | HSHELL_HIGHBIT;
const HSHELL_RUDEAPPACTIVATED: u32 = HSHELL_WINDOWACTIVATED | HSHELL_HIGHBIT;
/// Every this many ticks (2 s) the window list is re-read in full, in case a change
/// notification was missed.
const REFRESH_TICKS: u32 = 20;

/// Window class of the bar; `--restore` and restore-taskbar.exe find a running bar by it (one place
/// for both: `bevel_core::taskbar_record::BAR_CLASS`).
pub const BAR_CLASS: &str = bevel_core::taskbar_record::BAR_CLASS;
const TICK: usize = 1;
/// How often the bar checks the clock, the screen, fullscreen apps and the Windows
/// taskbar (which can pop back up; RetroBar's library checks every 100 ms too).
const TICK_MS: u32 = 100;

/// The tick rests while the screen is off or the session is locked (the audit of 2026-12-02,
/// finding 8: it ran ten times a second with nobody to see the bar). Windows says both by
/// messages to the bar (a display-state power notification, a session notification); the rule
/// itself is `bevel_core::idle_tick::runs`. Back on, the tick runs at once (the clock, the screen
/// and Windows' taskbar are looked at within 100 ms, as after any pause).
mod idle {
    use std::sync::atomic::{AtomicBool, Ordering};

    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::System::Power::{POWERBROADCAST_SETTING, RegisterPowerSettingNotification};
    use windows_sys::Win32::System::RemoteDesktop::{NOTIFY_FOR_THIS_SESSION, WTSRegisterSessionNotification};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        DEVICE_NOTIFY_WINDOW_HANDLE, KillTimer, PBT_POWERSETTINGCHANGE, SetTimer, WM_POWERBROADCAST, WM_WTSSESSION_CHANGE,
        WTS_SESSION_LOCK, WTS_SESSION_UNLOCK,
    };

    use crate::log::log;

    /// GUID_SESSION_DISPLAY_STATUS (Windows' SDK, Windows 8 and later; its windows-sys feature is
    /// not otherwise needed): THIS session's display, 0 off, 1 on, 2 dimmed. Not the console's
    /// (GUID_CONSOLE_DISPLAY_STATE): over Remote Desktop the PC's own screen may be off while the
    /// person works (the review of 2026-12-03, B3).
    const DISPLAY_STATE: windows_sys::core::GUID = windows_sys::core::GUID::from_u128(0x2b84c20e_ad23_4ddf_93db_05ffbd7efca5);
    static SCREEN_OFF: AtomicBool = AtomicBool::new(false);
    static LOCKED: AtomicBool = AtomicBool::new(false);

    /// Asks Windows to tell the bar when the screen goes off or on and the session is locked.
    pub fn watch(bar: HWND) {
        // SAFETY: our own window; the registrations end with it (the process).
        unsafe {
            if RegisterPowerSettingNotification(bar, &DISPLAY_STATE, DEVICE_NOTIFY_WINDOW_HANDLE) == 0 {
                crate::log::log_win32("RegisterPowerSettingNotification (the tick runs while the screen is off)");
            }
            if WTSRegisterSessionNotification(bar, NOTIFY_FOR_THIS_SESSION) == 0 {
                crate::log::log_win32("WTSRegisterSessionNotification (the tick runs while the session is locked)");
            }
        }
    }

    /// One of the two messages: true when it was about the screen or the lock (then handled).
    pub fn heard(bar: HWND, msg: u32, wparam: usize, lparam: isize) -> bool {
        match msg {
            WM_POWERBROADCAST if wparam as u32 == PBT_POWERSETTINGCHANGE && lparam != 0 => {
                // SAFETY: Windows' POWERBROADCAST_SETTING for this message; its first data byte
                // is the display state (0 off, 1 on, 2 dimmed).
                let (guid, state) = unsafe {
                    let s = &*(lparam as *const POWERBROADCAST_SETTING);
                    (s.PowerSetting, s.Data[0])
                };
                if (guid.data1, guid.data2, guid.data3, guid.data4) != (DISPLAY_STATE.data1, DISPLAY_STATE.data2, DISPLAY_STATE.data3, DISPLAY_STATE.data4) {
                    return false;
                }
                SCREEN_OFF.store(state == 0, Ordering::SeqCst);
            }
            WM_WTSSESSION_CHANGE if matches!(wparam as u32, WTS_SESSION_LOCK | WTS_SESSION_UNLOCK) => {
                LOCKED.store(wparam as u32 == WTS_SESSION_LOCK, Ordering::SeqCst);
            }
            _ => return false,
        }
        let runs = bevel_core::idle_tick::runs(SCREEN_OFF.load(Ordering::SeqCst), LOCKED.load(Ordering::SeqCst));
        // SAFETY: our own window and timer.
        unsafe {
            if runs {
                SetTimer(bar, super::TICK, super::TICK_MS, None);
            } else {
                KillTimer(bar, super::TICK);
            }
        }
        // The glass rests too; the paint that follows sets it reading again.
        if runs {
            super::repaint();
        } else {
            crate::glass::unwatch();
        }
        log(if runs { "the bar's tick runs again (the screen is on and the session unlocked)" } else { "the bar's tick rests (the screen is off or the session locked)" });
        true
    }
}
const HOTKEY_TOGGLE: i32 = 1;
/// The classic desktop on and off (`bar_menu::DESKTOP_KEY`).
const HOTKEY_DESKTOP: i32 = 2;
// The bar's own messages that do or change something are registered by name (`Private`: a number
// Windows gives every program of the session that asks by the same name), as the desktop's and
// the folder windows' are: a fixed `WM_APP + n` could be hit by another program's stray broadcast,
// which could close the bar, restart it, switch the look or the size and save it (the fourth
// safety review of 2026-11-18, C3). Their names and old numbers are listed in decisions.md
// ("Desktop icons", the registered messages); `tools\dev\postbar.ps1` posts one by its name.
/// Appbar notifications from the shell (the callback message given to SHAppBarMessage).
static WM_APPBAR: Private = Private::new("Bevel95.Bar.AppBar");
/// "Paint again later" (when a paint arrived while the state was busy). Only paints: a number.
const WM_REPAINT: u32 = WM_APP + 2;
/// A menu entry was chosen: wParam = its `BarCommand::code`, lParam = 1 if Shift was held.
pub static WM_BAR_COMMAND: Private = Private::new("Bevel95.Bar.Command");
/// A size was chosen in the Size submenu: the new size is wParam / lParam, lParam 0 (a whole
/// size, as before quarter sizes came: `tools\dev\postbar.ps1 Size 3`) or 4 (wParam in quarters:
/// 7 is 1.75). `size_of_message` reads it. A size between whole numbers asks first whether to
/// keep it (`choose_size`); the question's answer comes back as lParam 8 (keep) or 9 (back),
/// wParam the question's ticket.
pub static WM_BAR_SIZE: Private = Private::new("Bevel95.Bar.Size");
/// A Start menu entry without a submenu was chosen (Run, Shut Down, ...): wParam = its index.
pub static WM_START_ACTION: Private = Private::new("Bevel95.Bar.StartAction");
/// A look was chosen in the Theme submenu: wParam = its index in `Era::ALL`.
pub static WM_BAR_THEME: Private = Private::new("Bevel95.Bar.Theme");
/// Open the Taskbar Properties window (the Start menu's Settings > Taskbar... entry).
pub static WM_OPEN_PROPERTIES: Private = Private::new("Bevel95.Bar.OpenProperties");
/// The volume or mute may have changed (Windows' volume icon changed, or our volume control
/// was used): the speaker's picture is brought up to date. Only reads and paints: a number.
pub const WM_VOLUME_CHANGED: u32 = WM_APP + 9;
/// A command of the classic desktop (its menus, a key on its icons) for the bar to carry out:
/// wParam = its `DesktopCommand::code`, lParam `desktop::command_param` (the icons' ticket, by
/// the keyboard). Registered by name, like the desktop's own messages (the third safety review of
/// 2026-11-18, C4: `WM_APP + 10` could be hit by another program's broadcast).
static WM_DESKTOP_COMMAND: crate::util::Private = crate::util::Private::new("Bevel95.Desktop.Command");

/// The message `WM_DESKTOP_COMMAND`.
pub fn wm_desktop_command() -> u32 {
    WM_DESKTOP_COMMAND.id()
}
/// A Create Shortcut wizard started by Taskbar Properties' Add... has ended (`add_shortcut`).
pub static WM_SHORTCUT_WIZARD_ENDED: Private = Private::new("Bevel95.Bar.ShortcutWizardEnded");
/// Sent by a live test (`private/probes/drag/smooth.ps1`): whose task button is at the point
/// (wParam, lParam) in the bar window (screen pixels from its corner)? Answers with the handle
/// of the button's first window, or 0 if no button is there. It only answers (it does and changes
/// nothing), so it keeps its number.
/// (WM_APP + 12 is Quick Search's programs read, which only refreshes its list.)
pub const WM_TASK_AT: u32 = WM_APP + 16;
/// The picture store's thread read pictures (brief 125): an open XP or 7 Start menu takes them
/// up (`popup::pictures_arrived`). It only paints, so it is not registered by name.
pub const WM_PICTURES_ARRIVED: u32 = WM_APP + 60;
/// The thread that asks Explorer's windows for their places found an answer changed
/// (`explorer_place`: a window showing the Control Panel or one of its pages): the windows are read
/// again. It only reads and paints, so it is not registered by name.
pub const WM_PLACES_READ: u32 = WM_APP + 61;
/// Add/Remove Programs' threads (`appwiz_window::message`): wParam 1, Windows' list of programs was
/// read (the window shows it); 2, an uninstaller ended (the list is read again); 3, nothing was
/// started (the look's message). Registered by name like the bar's other private messages (the
/// review of 2026-12-06, finding 12; it was `WM_APP + 62`); posted by the bar's own threads only.
pub static WM_APPWIZ: Private = Private::new("Bevel95.Bar.AddRemovePrograms");
/// A real tray component (real_tray) died at once: wParam 0 volume, 1 network,
/// 2 battery -- open the recreated panel as the named fallback, on the bar's
/// own thread. Posted by the bar's own watcher thread only.
pub static WM_TRAY_FALLBACK: Private = Private::new("Bevel95.Bar.TrayFallback");
/// The colors were chosen (the Colors submenu, Quick Search, a live test): wParam = its index
/// in `Depth::ALL` (0: 16 Colors, 1: 256 Colors, 2: True Color; before 256 Colors came, 1 was
/// True Color).
pub static WM_BAR_COLORS: Private = Private::new("Bevel95.Bar.Colors");
/// Quick Launch, for live tests (`tools\dev\postbar.ps1 QuickLaunch 100`): wParam 100 has the
/// folder read again (the band's Refresh); 101 opens Windows 2000's list of the icons left out
/// (where none is left out, a list of every icon of the band: the list window's leak check) and
/// 102 closes it; any other wParam does nothing. It never clicks an icon or a row:
/// those start the person's real programs and act on their windows, and a test command acts on
/// test items only (the review before 0.1.2, A1).
pub static WM_QUICK_LAUNCH: Private = Private::new("Bevel95.Bar.QuickLaunch");
/// Display Properties for live tests (`display_window::test_message`): opens and closes it and the
/// Pattern window, and shows a test's wallpaper or pattern on the desktop without saving it.
pub static WM_DISPLAY: Private = Private::new("Bevel95.Bar.Display");
/// Paint's File > Set As Wallpaper wrote the look's lines of background.txt: the bar reads the file
/// again and the classic desktop shows it (it only reads Bevel95's own file; no parameters).
pub static WM_WALLPAPER: Private = Private::new("Bevel95.Bar.Wallpaper");
/// A live test's long menu (brief 92, `private\probes\start-long\live.ps1`): opens a menu of made-up
/// entries and folders ("Entry 000" ...; wParam: how many entries, 1 to 500) laid out and placed by
/// the look's own rule as the Programs menu beside the Start menu would be. Its entries start
/// nothing: choosing one closes the menu and writes a line to the log. A test command for test
/// items only (`popup::open_test_long_menu`); it had no `WM_APP` number before.
pub static WM_TEST_LONG_MENU: Private = Private::new("Bevel95.Bar.TestLongMenu");
/// Monitor Lines chosen (the Bevel95 menus' Monitor Lines, Quick Search): wParam its index in
/// `monitor_lines::Strength::ALL` (0 Off, 1 Light, 2 Medium, 3 Strong), put on and saved.
pub static WM_BAR_MONITOR_LINES: Private = Private::new("Bevel95.Bar.MonitorLines");
/// A live test's Monitor Lines (brief 102, `private\probes\monitor-lines\live.ps1`): wParam 1 to 3
/// shows Light, Medium or Strong for at most `MONITOR_LINES_TEST_SECS` seconds WITHOUT saving
/// anything (settings.txt is not touched); 0 ends it at once. Answers the lines' window (0: none).
pub static WM_TEST_MONITOR_LINES: Private = Private::new("Bevel95.Bar.TestMonitorLines");
/// A live test's lines end by themselves this long after its FIRST message, whatever comes after
/// (brief 104, N5); a new test can begin only `MONITOR_LINES_TEST_GAP_SECS` after a test's first
/// message, so no stream of messages keeps them up.
const MONITOR_LINES_TEST_SECS: u64 = 20;
const MONITOR_LINES_TEST_GAP_SECS: u64 = 60;
/// The project's own screen-photographing helpers (`tools\dev\lines-pause.ps1`, brief 104): wParam 1
/// takes the lines away for at most `MONITOR_LINES_PAUSE_SECS` seconds, 0 ends the pause at once.
/// Nothing is saved. Answers 1 if the lines' window was there or a pause was on, else 0.
pub static WM_PAUSE_MONITOR_LINES: Private = Private::new("Bevel95.Bar.PauseMonitorLines");
const MONITOR_LINES_PAUSE_SECS: u64 = 60;
/// A live test's choice of notification icons (GitHub issue 13, `private\probes\tray-choice\live.ps1`):
/// wParam 0 the look's own rule, 1 show, 2 hide, for the project's test icon ONLY
/// (`tools\dev\testicon.ps1`: shown by PowerShell, its tooltip `TEST_ICON_TIP`, no GUID, and its
/// number `TEST_ICON_NUMBER`, which the script gives it and nothing else would use; so its identity
/// is no other PowerShell-hosted icon's); every other icon is left alone. Kept as any choice
/// (`tray_choice::set`); 0 takes the test icon's line away again.
pub static WM_TEST_ICON_CHOICE: Private = Private::new("Bevel95.Bar.TestIconChoice");
/// The first-launch welcome (`welcome_window`): wParam 0 opens it at a first start (the bar posts
/// it to itself; it does nothing when no first start is held), 1 opens the owner's trial over the
/// settings in force (`bevel95.exe --welcome`: nothing is saved unless its OK is pressed). It had
/// no `WM_APP` number.
pub static WM_BAR_WELCOME: Private = Private::new("Bevel95.Bar.Welcome");
/// The ISO request (`iso_setup`): wParam 0 opens it when it stands,
/// 1 takes build results from its worker thread.
pub static WM_BAR_ISO: Private = Private::new("Bevel95.Bar.IsoSetup");
const TEST_ICON_TIP: &str = "Bevel95 test icon";
/// 0xBE95_7E57 ("Bevel95 test"), set by `tools\dev\testicon.ps1`.
const TEST_ICON_NUMBER: u32 = 0xBE95_7E57;

/// Whether `icon` is the project's test icon (`WM_TEST_ICON_CHOICE`).
fn is_test_icon(icon: &tray::TrayIcon) -> bool {
    let program = crate::tray_choice::program_of(icon.hwnd);
    let host = std::path::Path::new(&program).file_name().and_then(|f| f.to_str()).unwrap_or("").to_ascii_lowercase();
    icon.tip == TEST_ICON_TIP && icon.uid == TEST_ICON_NUMBER && icon.guid == [0; 16] && (host == "powershell.exe" || host == "pwsh.exe")
}

/// Every message of the bar registered by name, with the `WM_APP + n` it was before (the names
/// `tools\dev\postbar.ps1` knows and decisions.md lists).
pub static BAR_MESSAGES: [(&Private, u32); 13] = [
    (&WM_APPBAR, 1),
    (&WM_BAR_COMMAND, 3),
    (&WM_BAR_SIZE, 4),
    (&WM_START_ACTION, 5),
    (&keys::WM_START_KEY, 6),
    (&WM_BAR_THEME, 7),
    (&WM_OPEN_PROPERTIES, 8),
    (&WM_SHORTCUT_WIZARD_ENDED, 11),
    (&keys::WM_DRAG_ESC, 13),
    (&WM_BAR_COLORS, 40),
    (&own_icon::WM_OWN_ICON, 41),
    (&WM_QUICK_LAUNCH, 42),
    (&WM_DISPLAY, 43),
];

/// Registers them all at the start, so that no thread (the keyboard hook's least of all) asks
/// Windows for a number in the middle of its work.
fn register_messages() {
    for (message, _) in &BAR_MESSAGES {
        message.id();
    }
    // The bar's own, posted by its threads only (never by a live test).
    crate::pictures::WM_PICTURE.id();
    crate::pictures::WM_PICTURE_AGAIN.id();
    crate::wallpaper_browse::WM_BROWSED.id();
    WM_TEST_LONG_MENU.id();
    WM_BAR_MONITOR_LINES.id();
    WM_TEST_MONITOR_LINES.id();
    WM_PAUSE_MONITOR_LINES.id();
    WM_TEST_ICON_CHOICE.id();
    WM_BAR_WELCOME.id();
    WM_BAR_ISO.id();
    WM_APPWIZ.id();
    bevel_winkit::on_top::WM_RAISE_LINES.id();
    // Posted by the keyboard hook's thread at Win+E (2026-12-09): registered before the hook runs.
    keys::WM_EXPLORE.id();
    crate::alt_tab::WM_ALT_TAB.id();
}

/// `WM_TEST_ICON_CHOICE`: the test icon's choice set; answers how many icons it was set for.
fn test_icon_choice(wparam: usize) -> isize {
    use bevel_core::tray_choice::Choice;
    let choice = match wparam {
        0 => Choice::Default,
        1 => Choice::Show,
        2 => Choice::Hide,
        _ => return 0,
    };
    let changes: Vec<_> = tray::shown()
        .iter()
        .filter(|i| is_test_icon(i))
        .filter_map(|i| crate::tray_choice::identity(i).map(|who| (who, "Bevel95 test icon".to_string(), choice)))
        .collect();
    if !changes.is_empty() {
        crate::tray_choice::set(&changes);
    }
    log(&format!("test icon choice: {choice:?} for {} test icon(s)", changes.len()));
    changes.len() as isize
}
/// The timer that slides an auto-hiding bar in and out, and its step.
const SLIDE: usize = 2;
const SLIDE_MS: u32 = 15;
/// How many ticks (100 ms each) the pointer must stay off an auto-hiding bar before it slides
/// away.
const HIDE_AFTER_TICKS: u32 = 5;
/// Rows of an auto-hidden bar left on the screen (Windows 2000 in the v86 emulator: its top
/// edge, 2px).
const HIDDEN_ROWS: i32 = 2;
/// Timers that show a tooltip once the pointer has rested, and take it away again.
const TIP_SHOW: usize = 3;
const TIP_HIDE: usize = 4;
/// The frame clock's step that repaints the task buttons while one is dragged or they slide (and
/// only then: `frame`). The pointer's moves are painted as they come besides (`tasks::Motion`;
/// "Task buttons: grouping and dragging" in decisions.md).
const MOTION: usize = 5;
/// The classic dialogs' gray fade's timer step (`dialogs`): about one frame of a 60 Hz screen.
pub(crate) const MOTION_MS: u32 = 15;
/// The frame clock's step of Aero Peek's fade (`peek::fade_step`).
pub(crate) const PEEK_FADE: usize = 9;
/// The frame clock's step of a program's marquee and flash on its button (`progress::moving`):
/// the marquee crosses the button in 1.5 s, 8 px a step on the tick.
const PROGRESS: usize = 10;
/// The timer that moves the 7 style's parts lighting up or going out under the pointer
/// (`seven_bar::step_glow`), at the motion timer's pace, and only while one moves.
const GLOW: usize = 7;
/// The timer that paints Windows 7's launch feedback on a pinned slot (`seven::launch_look`) while
/// it shows.
const LAUNCH: usize = 8;
/// What the pointer rests on, for tooltips.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hover {
    Tray(tray::Key),
    Clock,
    /// Windows 7's language button (its tooltip: the language's name).
    Language,
    /// A Quick Launch icon (its place on the band).
    Quick(usize),
    /// Under Aero (`aero_only::tooltip`): Windows 7's Start button, a pinned program that is not
    /// running, Show desktop, the hidden icons' arrow (a running program's button shows its previews).
    Start,
    Pinned(usize),
    ShowDesktop,
    TrayArrow,
    /// Under Windows 7 Basic only (`aero_only::tooltip`, an accepted exception): a running
    /// program's button (its group), its window's title.
    Task(usize),
}

/// The bar window, for the panic hook (which must not touch the app state).
pub static BAR_HWND: AtomicUsize = AtomicUsize::new(0);
/// Whether `bar_menu::DESKTOP_KEY` was registered at the start (another program may hold it):
/// the menus show it beside their desktop entry only then.
static DESKTOP_KEY: AtomicBool = AtomicBool::new(false);
/// This start fell back to the classic style after a failure (`failsafe`): it says so once.
static TELL_FAILURE: AtomicBool = AtomicBool::new(false);
/// The "TaskbarCreated" message Explorer broadcasts when it (re)starts.
static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);
/// The "SHELLHOOK" message: windows opening, closing, activating, changing, flashing.
static SHELL_HOOK: AtomicU32 = AtomicU32::new(0);

pub struct App {
    pub era: Era,
    /// True Color, 256 Colors or 16 Colors (`colors` in settings.txt).
    pub colors: Depth,
    /// The look in these colors (`theme::theme_in(era, colors)`).
    pub theme: &'static Theme,
    regular: Font,
    bold: Font,
    /// Scale from the settings file for the bar style in use; `None` = automatic.
    scale_setting: Option<Scale>,
    /// Each bar style's own size as settings.txt keeps it (`config::scale_key`; the owner,
    /// 2026-11-25): a switch of style puts its own size on.
    style_scales: bevel_core::config::Config,
    /// How a size between whole numbers is drawn (the "scaling" setting).
    scaling: bevel_core::scale::Way,
    /// A size between whole numbers chosen in the Size menu or Quick Search, on but not saved
    /// while the look's question asks whether to keep it (`choose_size`).
    size_asking: bar_menu::SizeAsking,
    /// The size in use (a whole number, or a quarter step between: `bevel_core::scale`).
    pub scale: Scale,
    /// The main screen, in screen pixels.
    pub monitor: RECT,
    /// Where the bar was last placed.
    placed: RECT,
    dpi: u32,
    clock: String,
    /// Our bar is showing (false after "Switch back to Windows").
    ours: bool,
    /// The fullscreen app the bar stepped behind, if any (`fullscreen.rs`).
    fullscreen: Fullscreen,
    rehides: u32,
    /// The look back at the screen's work area against the bar's strip (`check_place`).
    place_watch: bevel_core::bar_place::Watch,
    ticks: u32,
    /// Open menus, root first.
    pub menus: Vec<popup::Popup>,
    /// The taskbar windows now, and the buttons they make.
    pub windows: Vec<WindowInfo>,
    task_list: TaskList,
    pub groups: Vec<Group>,
    programs: window_list::Programs,
    pub icons: HashMap<u64, Option<Icon>>,
    /// Under XP's and 7's styles: each window's own large picture at its own size
    /// (`window_list::window_big_icon`), for the live pictures above size 1 and 7's slots of a
    /// window whose program file has no picture (the owner, 2026-11-25).
    big_window_icons: HashMap<u64, Option<Icon>>,
    /// Windows that asked for attention and have not been activated since.
    flashing: HashSet<u64>,
    active: Option<u64>,
    /// The window in front at the last refresh (also when it is no taskbar window).
    front: u64,
    /// The window that was in front when the classic desktop was last pressed, while it still is
    /// (`tasks::still_left`): Windows did not let the desktop come forward, but the person left
    /// that program, so its button is not drawn pressed and a click on it brings it forward.
    left_for_desktop: Option<u64>,
    /// Where each long menu was last scrolled to, by `popup::scroll_key` (while the bar runs:
    /// Windows 98 reopened a menu where it was left, survey part 1).
    pub menu_scroll: HashMap<String, i32>,
    /// The program window in front as the left press on a task button saw it (`tasks::front_seen`),
    /// and the one Windows had in front at that press, for the click at its release.
    press_front: Option<(Option<u64>, Option<u64>)>,
    /// Where things were last drawn (1× pixels), to find what a click hit.
    layout: Option<BarLayout>,
    /// The task buttons as last drawn (each one's windows, in `groups`' order then): a click finds
    /// the button drawn where it landed among the buttons now (`tasks::shown_target`).
    shown_tasks: Vec<Vec<u64>>,
    /// The bar window's clip to the main screen (`clip_to_screen`): None, the whole window; else its
    /// width and the rows from its top that are on the main screen (`bar_place::clip_region`).
    clipped: Option<(i32, i32)>,
    /// The task button the left mouse button went down on, and whether the pointer is
    /// still over it (then it is drawn pushed in, as in Windows 95).
    pressed: Option<usize>,
    pressed_inside: bool,
    /// That press closed the pressed button's own list of windows: its click ends there.
    pressed_closed_list: bool,
    /// The press followed until the release: a click, or a drag that moves the button
    /// (`tasks::ButtonPress`; `pressed` is where the button is now).
    press: Option<ButtonPress>,
    /// Where a dragged button was when its drag began (for the log).
    drag_from: Option<usize>,
    /// The pointer across the bar (screen pixels) at the last move of a drag.
    drag_x: i32,
    /// Windows 7's slots, each known by who it is (a pinned shortcut's file, or the program file of
    /// a running program not pinned): the order the person dragged them into (kept in
    /// `seven-order.txt`), the order of every slot at the last paint, and a slot held down with the
    /// left button (`seven_drag_move`).
    seven_order: Vec<String>,
    seven_ids: Vec<String>,
    /// The pinned shortcut just started from its slot, and when (Windows 7's launch feedback).
    seven_launch: Option<(String, Instant)>,
    /// Windows 7's slots as the last paint laid them out (`seven_row`): where those left slide from
    /// when a pinned one goes.
    seven_drawn: Vec<(Rect, String)>,
    /// Each running program and its slot's id at the last paint (`seven_bar::keep_places`).
    seven_pairs: Vec<(String, String)>,
    seven_drag: Option<SevenDrag>,
    /// Where the task buttons are drawn while one is dragged or they slide (`tasks::Motion`),
    /// and since when the MOTION timer runs, with how many frames were painted and how many
    /// times the timer came (`None`: at rest).
    motion: Motion,
    motion_on: Option<(Instant, u32, u32)>,
    /// The clock the motion counts its milliseconds on.
    epoch: Instant,
    /// The window a click last brought forward, and when (`check_activated`).
    pub activated: Option<(u64, Instant)>,
    /// The row of task buttons shown when they need several, and a scroll arrow held down.
    task_row: usize,
    scroll_pressed: Option<ScrollArrow>,
    /// The Programs folders, read when the Start menu opens.
    pub start_programs: Folder,
    /// Your Favorites (Windows 98's Start menu), read when the Start menu opens.
    pub start_favorites: Folder,
    /// The Taskbar Options and Windows 2000's Start Menu Settings in effect.
    pub options: TaskbarOptions,
    pub start_options: StartOptions,
    /// Bevel95's own desktop is switched on (it shows while our bar does: `desktop.rs`).
    pub desktop: bool,
    /// What the Programs menu shows (Bevel95 Settings, Programs page).
    pub programs_shown: Shown,
    /// What a lone press of the Windows key opens (Bevel95 Settings, Taskbar page).
    pub windows_key: WindowsKey,
    /// What Windows key + E opens (`win_e`; Bevel95 Settings, Taskbar page; 2026-12-09).
    pub win_e: WinE,
    /// What Alt+Tab opens (`alt_tab` in settings.txt; lot 3).
    pub alt_tab: AltTab,
    /// The logon/welcome/lock screens (`logon` in settings.txt; lot 4).
    pub logon: LogonScreens,
    /// A program's windows share one task button (Bevel95 Settings, Taskbar page); the task
    /// list carries it out (`TaskList::group`).
    pub group: bool,
    /// What Quick Search lists (Bevel95 Settings, Taskbar page).
    pub quick_search: QuickSearch,
    /// The battery's percentage stands beside its icon (Bevel95 Settings, Taskbar page).
    pub battery_percent: bool,
    /// Resting on 7's Show desktop peeks at the desktop under Aero (its menu's Peek at desktop).
    pub seven_peek: bool,
    /// Properties on the desktop's menu opens Windows' own display settings (Bevel95 Settings,
    /// Desktop page), not Display Properties.
    pub windows_display_settings: bool,
    /// Bevel95's own "Thicker lines at larger sizes" under the 7 style (`seven_thick_lines`).
    pub seven_thick_lines: bool,
    /// The 7 style's Aero look (`seven_aero`), its colour (`seven_color`) and Enable transparency
    /// (`seven_transparency`).
    pub seven_aero: bool,
    pub seven_color: bevel_core::seven::glass::Colorization,
    pub seven_transparency: bool,
    /// Era sounds replace the host's (`host_sounds`, default on).
    pub host_sounds: bool,
    pub glass: bevel_core::glass::Settings,
    /// Aero's glass behind the bar, as last made.
    /// Windows XP above size 1 drawn from Bevel95's own 4x masters (`xp_drawn`; brief 121).
    pub xp_upscaled: bool,
    /// Quick Launch: whether it shows, its icons, the one under the pointer and the one held down.
    pub ql: quick_launch::State,
    /// Auto hide: how many pixels of the bar are on the screen now, how many it is sliding
    /// to, and how many ticks the pointer has been away from it.
    shown_px: i32,
    target_px: i32,
    away_ticks: u32,
    /// The widest time of day in the clock's format: the clock's part of the well is made that
    /// wide, so it keeps its width all day.
    clock_widest: String,
    /// The notification icons shown at the last paint, left to right.
    tray_keys: Vec<tray::Key>,
    /// The pictures of Bevel95's own icons and Windows' volume icon, as last painted.
    own_pictures: Vec<(tray::Key, Icon)>,
    /// Under the 7 style, the icons in the box the arrow opens, in their order (brief 125:
    /// `seven::overflow::split`); empty under the other styles.
    tray_hidden: Vec<tray::Key>,
    /// How many icons the person's choices and the look's rule hide now (GitHub issue 13): logged
    /// when it changes (a count only).
    tray_hidden_count: usize,
    /// Every icon the choices and the look's rule hide at the last paint, also while XP's area is
    /// opened out (a new tooltip of one of these is worth a paint under the XP style: finding 8 of
    /// the review of 2026-12-04).
    tray_hidden_by_rule: Vec<tray::Key>,
    /// Under the XP style (GitHub issue 13): the notification area opened out by its round arrow,
    /// when the pointer was last over the area (it closes `XP_OPEN_FOR_MS` after), and when the bar
    /// must look again (an icon going inactive, the opened area closing).
    xp_tray_open: bool,
    xp_tray_seen: Instant,
    xp_tray_wake: Option<Instant>,
    /// Where the notification area's stand-in windows were last put (the bar, the well).
    stand_in: Option<(RECT, RECT)>,
    /// What the pointer is on, whether WM_MOUSELEAVE is armed, and whether a tooltip shows.
    hover: Option<Hover>,
    tracking: bool,
    tip_showing: bool,
    /// Under XP's and 7's styles only (brief 116): the bar's part under the pointer, and whether
    /// the left button is held on it (their buttons have states under the pointer and pressed).
    pointer: Option<bevel_core::paint::PointerPart>,
    pointer_down: bool,
    /// The pointer's last column over the bar, in the layout's pixels (7's light stands there).
    pointer_x: i32,
    /// Under 7's style: the parts lighting up or going out (`Bar::glow`), and when they last moved.
    glow: Vec<(bevel_core::paint::PointerPart, f32, i32)>,
    glow_at: Instant,
    /// The notification icon a mouse button went down on (its release goes to it too).
    tray_pressed: Option<(tray::Key, tray::Button)>,
    /// MS Sans Serif, the old dialog font, which the volume control uses in every look.
    pub shell_font: Font,
    /// The speakers are muted (the speaker is drawn with the red "no" sign).
    volume_muted: bool,
    /// The master volume, 0.0 to 1.0 (Windows 7's speaker shows it in waves; 2026-12-03).
    volume_level: f32,
    /// When a click on the speaker last opened the volume control: a second click within
    /// Windows' double-click time makes it a double-click (Windows' volume mixer).
    speaker_clicked: Option<u32>,
    /// The network connection and the battery, as their icons show them (`status.rs`), and
    /// when one of them was last clicked (a second click soon after is a double-click).
    network: bevel_core::status::Network,
    network_reader: status::NetworkReader,
    power: bevel_core::status::Power,
    status_clicked: Option<(tray::Key, u32)>,
    /// Seconds Bevel95's clock runs ahead of the PC's (Date/Time Properties sets it).
    pub clock_offset: i64,
    /// The zone Bevel95's clock keeps (`None`: the PC's) and whether it follows daylight
    /// saving time (Date/Time Properties' Time Zone page).
    pub clock_zone: Option<&'static str>,
    pub clock_dst: bool,
    /// When the clock was last clicked: a second click soon after opens Date/Time Properties.
    clock_clicked: Option<u32>,
    /// Windows asked whether the session may end (sign-out, restart, shut down): the Windows
    /// taskbar is back and must stay so until Windows says the session goes on after all.
    ending: bool,
    /// Monitor Lines as settings.txt has them (`monitor_lines`; brief 102), and a live test's
    /// strength in force for a few seconds instead, never saved (`WM_TEST_MONITOR_LINES`).
    pub monitor_lines: bevel_core::monitor_lines::Strength,
    monitor_lines_test: Option<(bevel_core::monitor_lines::Strength, Instant)>,
    /// When the last live test began (its first message): its cap and the gap count from it.
    monitor_lines_test_began: Option<Instant>,
    /// A screen-photographing helper's pause (`WM_PAUSE_MONITOR_LINES`): since when.
    monitor_lines_paused: Option<Instant>,
    /// Tabs in folder windows as settings.txt has them (`folder_tabs`, `folder_tabs_close`;
    /// brief 110): Bevel95 Settings' Folders page shows them.
    pub folder_tabs: (bevel_core::folder::tabs::Place, bevel_core::folder::tabs::CloseAt),
    /// How the taskbar and the Start menu are drawn (`bar_style`, brief 112): Windows XP's goes
    /// with the 2000 look (`era`) for everything else, always in True Color.
    pub bar_style: theme::BarStyle,
    /// The style settings.txt says (in the run after a failure the bar runs classic while this is
    /// still XP or 7: `theme::look_chosen`).
    pub saved_style: theme::BarStyle,
}

impl App {
    /// Whether the bar is drawn in Windows XP's style (brief 112).
    pub fn xp(&self) -> bool {
        self.bar_style.is_later()
    }

    /// Whether the bar is drawn in Windows Vista's style (2026-12-09).
    pub fn vista(&self) -> bool {
        self.bar_style == theme::BarStyle::Vista
    }

    /// The Vista orb's state (`vista::orb_state`) while its rows above the bar should show
    /// (`orb_cap`): under the Vista style, the bar ours and shown whole (not slid away, not behind a
    /// full-screen program).
    pub fn orb_cap_state(&self) -> Option<i32> {
        let whole = self.shown_px >= self.bar_scale().len(self.bar_rows());
        if !self.vista() || !self.ours || !whole || self.fullscreen.is_behind() {
            return None;
        }
        Some(bevel_core::vista::orb_state(&bevel_core::paint::Bar {
            start_pressed: self.menus.first().is_some_and(popup::Popup::is_start),
            pointer: self.pointer,
            pointer_down: self.pointer_down,
            ..bevel_core::paint::Bar::default()
        }))
    }

    /// What the bar style does with the person's choices of notification icons (GitHub issue 13).
    pub fn tray_rule(&self) -> Option<bevel_core::tray_choice::Rule> {
        use bevel_core::tray_choice::Rule;
        match self.bar_style {
            theme::BarStyle::Classic | theme::BarStyle::Win31 => Some(Rule::Classic),
            theme::BarStyle::Seven => Some(Rule::Seven),
            // Vista hid inactive icons behind its arrow as XP did (2026-12-09).
            theme::BarStyle::Xp | theme::BarStyle::Vista => Some(Rule::Xp { hide_inactive: self.options.hide_inactive }),
        }
    }

    pub fn fonts(&self) -> Fonts<'_> {
        Fonts { regular: &self.regular, bold: &self.bold }
    }

    /// The scale Windows 7's bar is drawn for in the screen's own pixels (brief 116, step 5):
    /// under the 7 style at Bevel95's sizes 1.25, 1.5 and 2, as Windows 7 drew 125%, 150% and
    /// 200%; none at other sizes and styles (those keep the enlarging).
    pub fn seven_native(&self) -> Option<bevel_core::seven::Dpi> {
        use bevel_core::seven::Dpi;
        self.seven_menu_dpi().filter(|&d| d != Dpi::P100)
    }

    /// The scale Windows 7's Start menu is laid out and drawn for (brief 119): under the 7 style at
    /// every size, 100% included; none under the other styles. Above 2 it is the measured size whose
    /// picture is enlarged (`seven::enlarged`, 2026-12-08); up to 2 the size itself, in the screen's
    /// own pixels.
    pub fn seven_menu_dpi(&self) -> Option<bevel_core::seven::Dpi> {
        (self.bar_style == bevel_core::theme::BarStyle::Seven).then(|| bevel_core::seven::enlarged(self.scale.quarters()).0)
    }

    /// Under the 7 style above 2 (2026-12-08): how much the measured size's picture is enlarged
    /// (`seven::enlarged`); 1 everywhere else. Windows 7's Start menu, its popups, tooltips and box
    /// of hidden icons are enlarged by it; the bar by `bar_scale`.
    pub fn seven_factor(&self) -> Scale {
        if self.bar_style == bevel_core::theme::BarStyle::Seven { bevel_core::seven::enlarged(self.scale.quarters()).1 } else { Scale::ONE }
    }

    /// A 7 task button is being dragged (held and moved past the drag threshold).
    pub fn seven_dragging(&self) -> bool {
        self.seven_drag.as_ref().is_some_and(|d| d.grab.is_some())
    }

    /// The bar window's own scale: 1 while Windows 7's bar is drawn at the screen's pixels
    /// (`seven_native`), the factor its measured picture is enlarged by under 7 above 2 (2026-12-08:
    /// at 2.75 and 3.25 the 100% bar, so the factor is the whole size over 1), else the size in force
    /// (popups and other windows always use `scale`).
    pub fn bar_scale(&self) -> Scale {
        if self.bar_style == bevel_core::theme::BarStyle::Seven && self.scale.quarters() > 8 {
            self.seven_factor()
        } else if self.seven_native().is_some() {
            Scale::ONE
        } else {
            self.scale
        }
    }

    /// The scale the bar's live program pictures are drawn at: the final size, except under 7 above
    /// 2, where they are drawn at the measured size and enlarged with the bar (2026-12-08: the
    /// whole picture one consistent enlargement), so 1.
    pub fn final_scale(&self) -> Scale {
        if self.seven_factor().quarters() > 4 { Scale::ONE } else { self.bar_scale() }
    }

    /// The bar is drawn over Aero's glass: the 7 style's Aero look, at every size (2026-12-12). Where
    /// the bar is enlarged (above size 2) its glass is the 100% glass enlarged: the screen behind it
    /// reduced to the bar's 1x pixels, blurred and coloured there (`glass::glass_enlarged`).
    /// shortcut: enlarged glass is blurrier and blockier than Windows 7's; upgrade by blurring at
    /// the screen's own size.
    pub fn aero_glass(&self) -> bool {
        aero_glass_of(self.bar_style, self.seven_aero)
    }

    /// The bar itself stands over Aero glass: Vista's bar as well as
    /// 7's (2026-12-19). The 7-only Aero features (peek, previews,
    /// progress) keep asking `aero_glass`.
    pub fn bar_glass(&self) -> bool {
        matches!(self.bar_style, theme::BarStyle::Seven | theme::BarStyle::Vista) && self.seven_aero
    }

    /// The bar's height in its own (`bar_scale`) pixels.
    pub fn bar_rows(&self) -> i32 {
        self.seven_native().map_or(self.theme.bar.height, |d| d.height())
    }

    /// The folder tree a cascading Start submenu shows.
    pub fn start_tree(&self, tree: popup::Tree) -> &Folder {
        match tree {
            popup::Tree::Programs => &self.start_programs,
            popup::Tree::Favorites => &self.start_favorites,
        }
    }

    /// Whose Quick Launch band the bar shows: XP's own under the XP style, else the look's.
    pub fn band_look(&self) -> bevel_core::quick_launch::BandLook {
        use bevel_core::quick_launch::BandLook;
        match self.bar_style {
            theme::BarStyle::Xp => BandLook::Xp,
            theme::BarStyle::Vista => BandLook::Vista,
            _ => BandLook::Classic(self.era),
        }
    }

    /// Whether Quick Launch shows now (settings.txt, else the look's default: XP's off, as XP
    /// shipped). Never under the 7 style, whose pinned programs are Quick Launch's shortcuts.
    pub fn quick_launch_on(&self) -> bool {
        self.bar_style != theme::BarStyle::Seven && self.ql.on(self.band_look())
    }

    /// Quick Launch as settings.txt (or the look's default) has it, shown or not (Bevel95
    /// Settings' box; brief 112).
    pub fn quick_launch_setting(&self) -> bool {
        self.ql.on(self.band_look())
    }

    /// The top edge of the bar, in screen pixels.
    pub fn bar_top_on_screen(&self) -> i32 {
        self.placed.top
    }

    /// The Start button, in screen pixels.
    pub fn start_button_on_screen(&self) -> Option<Rect> {
        let b = self.layout.as_ref()?.start;
        let r = self.bar_scale().rect(b);
        Some(Rect::new(self.placed.left + r.x, self.placed.top + r.y, r.w, r.h))
    }

    /// The Quick Launch band as last laid out (1x), while it shows.
    pub fn quick_band(&self) -> Option<&bevel_core::quick_launch::Layout> {
        self.layout.as_ref()?.quick.as_ref()
    }

    /// A rectangle of the bar (1x) on the screen.
    pub fn on_screen(&self, r: Rect) -> Rect {
        let r = self.bar_scale().rect(r);
        Rect::new(self.placed.left + r.x, self.placed.top + r.y, r.w, r.h)
    }

    /// Screen position of task button `index`'s top-left corner (if it is on the row shown).
    pub fn button_position(&self, index: usize) -> Option<(i32, i32)> {
        let layout = self.layout.as_ref()?;
        let button = layout.tasks.get(index.checked_sub(layout.first_task)?)?;
        let s = self.bar_scale();
        Some((self.placed.left + s.at(button.x), self.placed.top + s.at(button.y)))
    }

    /// Task button (or 7's slot) `index` on the screen (if it is on the row shown).
    pub fn button_rect(&self, index: usize) -> Option<Rect> {
        let layout = self.layout.as_ref()?;
        let button = layout.tasks.get(index.checked_sub(layout.first_task)?)?;
        Some(self.on_screen(*button))
    }

    /// A window's picture: the classic one Bevel95 has for it (Notepad's, Explorer's), else
    /// its own icon.
    pub fn window_icon(&self, id: u64) -> Option<Icon> {
        match self.classic_of(id) {
            Some(kind) => Some(self.classic_picture(kind, 16)),
            None => self.icons.get(&id).cloned().flatten(),
        }
    }

    /// The bar's top on the screen, as last placed.
    pub fn bar_top(&self) -> i32 {
        self.placed.top
    }

    /// The classic picture Bevel95 shows for window `id`, `n` square, if it has one for it.
    pub fn classic_window_picture(&self, id: u64, n: i32) -> Option<Icon> {
        self.classic_of(id).map(|kind| self.classic_picture(kind, n))
    }

    /// The picture Bevel95 shows for a window of `kind`, `n` square: the look's classic one, or
    /// under XP's and 7's styles their own (`style_pictures`, 2026-12-03).
    fn classic_picture(&self, kind: window_icons::ClassicWindow, n: i32) -> Icon {
        use bevel_core::style_pictures;
        match self.bar_style {
            theme::BarStyle::Xp => style_pictures::xp_window(kind, n),
            // Vista (2026-12-09): 7's pictures, borrowed (Vista's own not cut yet).
            theme::BarStyle::Seven | theme::BarStyle::Vista => style_pictures::seven_window(kind, n),
            theme::BarStyle::Classic | theme::BarStyle::Win31 => window_icons::icon(self.era, kind),
        }
    }

    /// The kind of classic picture window `id` shows, if any. Under the 7 style a Control Panel
    /// window has a slot of its own (`ClassicWindow::own_group`) and shows its own picture: 7's
    /// Control Panel picture is not among Bevel95's, and today's is 7's design (PROVISIONAL).
    fn classic_of(&self, id: u64) -> Option<window_icons::ClassicWindow> {
        let kind = self.windows.iter().find(|w| w.id == id).and_then(|w| w.classic)?;
        let own_picture = self.bar_style.is_seven_like() && kind == window_icons::ClassicWindow::ControlPanel;
        (!own_picture).then_some(kind)
    }

    /// The kind of classic picture a button's first window has, if any.
    fn group_classic(&self, group: &Group) -> Option<window_icons::ClassicWindow> {
        self.classic_of(*group.windows.first()?)
    }

    /// A button's own picture under XP's and 7's styles at `side` (their slots and buttons above
    /// size 1): 7's program picture for a window Bevel95 has a classic picture for; under XP, with
    /// `xp_drawn = upscaled`, XP's own at that size (exactly: XP's 1x enlarged, so none).
    fn group_style_picture(&self, group: &Group, side: i32) -> Option<Icon> {
        let kind = self.group_classic(group)?;
        match self.bar_style {
            theme::BarStyle::Seven => Some(bevel_core::style_pictures::seven_window(kind, side)),
            theme::BarStyle::Xp if side > 16 && bevel_core::luna::upscaled() => Some(if group.windows.len() > 1 {
                bevel_core::style_pictures::xp_group(kind, side)
            } else {
                bevel_core::style_pictures::xp_window(kind, side)
            }),
            _ => None,
        }
    }

    /// A button's large live picture: its first window's own large one (`big_window_icons`);
    /// none for a window Bevel95 shows a classic picture for (those stay enlarged).
    fn group_big_icon(&self, group: &Group) -> Option<Icon> {
        let first = *group.windows.first()?;
        if self.group_is_classic(group) {
            return None;
        }
        self.big_window_icons.get(&first).cloned().flatten()
    }

    /// Whether a button shows a classic picture Bevel95 has for its first window.
    fn group_is_classic(&self, group: &Group) -> bool {
        group.windows.first().is_some_and(|&first| self.classic_of(first).is_some())
    }

    /// A button's picture: its first window's, except that a button holding several of
    /// Explorer's folder windows shows a folder (Control Panel's keep Control Panel's).
    fn group_icon(&self, group: &Group) -> Option<Icon> {
        let first = *group.windows.first()?;
        match self.group_classic(group) {
            // XP names such a button "Windows Explorer" and shows that program's picture.
            Some(kind) if group.windows.len() > 1 && self.bar_style == theme::BarStyle::Xp => {
                Some(bevel_core::style_pictures::xp_group(kind, 16))
            }
            Some(kind) if group.windows.len() > 1 => Some(self.classic_picture(kind.for_group(), 16)),
            _ => self.window_icon(first),
        }
    }
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

/// Runs `f` on the app state, if there is one and it is not already in use further up the
/// stack. (Windows calls window procedures re-entrantly, so Win32 calls that can send us
/// messages are never made while the state is borrowed; a busy state just means "skip".)
/// A skip is logged with the caller's place in the code (the code review of 2026-11-09: a
/// skipped handler was silent), the first 20 and then every 100th.
#[track_caller]
pub fn with_app<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    let caller = std::panic::Location::caller();
    APP.with(|cell| match cell.try_borrow_mut() {
        Ok(mut app) => app.as_mut().map(f),
        Err(_) => {
            static SKIPS: AtomicU32 = AtomicU32::new(0);
            let n = SKIPS.fetch_add(1, Ordering::Relaxed) + 1;
            if n <= 20 || n.is_multiple_of(100) {
                log(&format!(
                    "the bar's state was busy: skipped what {}:{} wanted to do (skip {n})",
                    caller.file().rsplit(['\\', '/']).next().unwrap_or(""),
                    caller.line()
                ));
            }
            None
        }
    })
}

/// The name of the bar's place: one bar at a time holds it (`take_place`).
pub const PLACE_NAME: &str = bevel_core::taskbar_record::PLACE_NAME;

/// The bar's place, held while this bar runs (a mutex handle; 0: not held).
static PLACE: AtomicUsize = AtomicUsize::new(0);
/// Set once this bar has given up its place (`give_up_place`): from then on this process is no
/// longer "the running Bevel95", only, perhaps, an old bar finishing a file job.
static GAVE_UP: AtomicBool = AtomicBool::new(false);

/// Takes the place `name` (a named mutex) for this process; false if another holds it.
#[cfg(test)]
fn take_place(name: &str) -> Option<usize> {
    take_place_or_error(name).ok()
}

/// `take_place` that tells why not: `Err(None)` another bar holds it (an ordinary second start);
/// `Err(Some(error))` Windows refused the lock itself: `ERROR_ACCESS_DENIED` is a lock of that name
/// made by a program with higher rights (a bar started as administrator: another bar in practice,
/// no box, `place_refused`), any other a failed start (`start_failure`).
fn take_place_or_error(name: &str) -> Result<usize, Option<u32>> {
    let name = wide(name);
    // SAFETY: a null-terminated name; the handle is returned to the caller, who keeps or closes it.
    unsafe {
        let mutex = CreateMutexW(null(), 0, name.as_ptr());
        if mutex.is_null() {
            return Err(Some(GetLastError()));
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            CloseHandle(mutex);
            return Err(None);
        }
        Ok(mutex as usize)
    }
}

/// The log's words for a place another bar holds (no box: an ordinary second start): an ordinary
/// running bar (`None`), or one started with higher rights, whose lock this bar may not even open
/// (error 5, access denied), told apart by Windows' error number.
fn place_refused(error: Option<u32>) -> &'static str {
    match error {
        None => "another Bevel95 bar is already running; this one exits",
        Some(_) => "another Bevel95 bar started with higher rights (as administrator) holds the place (error 5, access denied); this one exits",
    }
}

/// Gives up the bar's place, so a new bar can start at once (the second safety review of
/// 2026-11-18, B1): called at the end of `on_destroy`, once the windows, the hotkeys, the keyboard
/// hook and the notification-area stand-in are gone and Windows' taskbar is back. What may still
/// run in this process afterwards is a file job finishing (`main::finish_file_jobs`).
fn give_up_place() {
    GAVE_UP.store(true, Ordering::SeqCst);
    let place = PLACE.swap(0, Ordering::SeqCst);
    if place != 0 {
        // SAFETY: the handle `run` kept; closing it frees the name for the next bar.
        unsafe { CloseHandle(place as windows_sys::Win32::Foundation::HANDLE) };
    }
}

/// Whether this bar has given up its place (see `give_up_place`).
pub fn gave_up_place() -> bool {
    GAVE_UP.load(Ordering::SeqCst)
}

/// Runs the bar until it exits; returns the process exit code.
pub fn run() -> u32 {
    crate::log::started();
    // Window glass reads through the glass thread, the one thread Windows' magnifier
    // serves in this process (a second magnifier thread crashed Bevel95 Settings
    // under Vista, 2026-12-19).
    bevel_winkit::backdrop::set_reader(crate::glass::window_behind);
    register_messages();
    // Each look's wallpaper and pattern, before the desktop first shows.
    crate::display_window::load();
    // SAFETY: plain Win32 calls.
    unsafe {
        // (Already set if Bevel95 Setup showed first: Windows then answers "access denied".)
        if SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) == 0
            && GetLastError() != windows_sys::Win32::Foundation::ERROR_ACCESS_DENIED
        {
            log_win32("SetProcessDpiAwarenessContext");
        }
    }
    // What a helper needs to judge a report (GitHub issue 16), after the DPI awareness so the
    // screens' sizes are true ones (decisions.md, "When Bevel95 cannot start").
    for line in bevel_core::start_failure::fact_lines(&bevel_winkit::start_facts::facts(bevel_winkit::start_facts::copy_kind())) {
        log(&line);
    }
    let mut steps = bevel_core::start_failure::Steps::default();
    match take_place_or_error(PLACE_NAME) {
        Ok(mutex) => {
            PLACE.store(mutex, Ordering::SeqCst);
            steps.ok("place");
        }
        Err(None) => {
            log(place_refused(None));
            return 0;
        }
        Err(Some(windows_sys::Win32::Foundation::ERROR_ACCESS_DENIED)) => {
            log(place_refused(Some(windows_sys::Win32::Foundation::ERROR_ACCESS_DENIED)));
            return 0;
        }
        Err(Some(error)) => {
            steps.failed("place", error);
            log(&steps.line());
            crate::start_failure::failed(bevel_core::start_failure::Step::Place, Some(error), false);
            return 1;
        }
    }

    let mut settings = load_settings();
    // The era pack's desktop pictures from the start (Athrio,
    // 2026-12-21: everything from the ISOs, used as soon as extracted).
    bevel_winkit::era_pack::refresh_desktop_pack(bevel_core::era_assets::PackEra::of(
        settings.era,
        settings.bar_style,
    ));
    // The era's own startup sound from the pack, when it has one.
    crate::era_assets::play(
        bevel_core::era_assets::PackEra::of(settings.era, settings.bar_style),
        bevel_core::era_assets::SOUND_STARTUP,
    );
    let saved_style = settings.bar_style;
    // The way back after a failure (the review of brief 112): the bar stopped by an error in a
    // style other than the classic one last time: the classic style for this run, said at every
    // start until a look is chosen (the mark stays till then); settings.txt is left as it is. A
    // mark under the classic style is old: it goes, except at a first start (the welcome's), where
    // it is the style chosen in a welcome that failed: told, and kept until the welcome's OK.
    let (style, tell) = theme::style_after_failure(settings.bar_style, crate::failsafe::marked(), crate::welcome_window::held());
    if !tell {
        crate::failsafe::clear();
    }
    TELL_FAILURE.store(tell, Ordering::SeqCst);
    settings.bar_style = style;
    crate::failsafe::style_now(style);
    // The picture store of XP and 7 takes wishes only under those styles (brief 115).
    crate::seven_store::set_xp(style == theme::BarStyle::Xp);
    crate::seven_store::set_later(style.is_later());
    // 7's wireless picture shows the signal's bars (read off this thread, seldom).
    crate::status::want_signal(style.is_seven_like());
    // Windows XP's bar style goes with the 2000 look for everything else (brief 112); Windows 3.1's
    // with the 95 look (its borrowed windows).
    settings.era = theme::era_under(settings.era, settings.bar_style);
    zones::set_clock(settings.clock_zone, settings.clock_dst);
    let theme = theme::bar_theme(settings.era, settings.colors, settings.bar_style);
    start_menu::set_xp_style(settings.bar_style == theme::BarStyle::Xp);
    start_menu::set_win31(settings.bar_style == theme::BarStyle::Win31);
    start_menu::set_own_programs(!settings.bar_style.is_later());
    start_menu::set_xp_own_folders(settings.xp_folders_own);
    let regular = font::letters(theme.font_face, theme.font_px, false).with_period_glyphs();
    let bold = font::letters(theme.font_face, theme.font_px, true).with_period_glyphs();

    // SAFETY: the window procedures are valid for the life of the program; handles checked.
    let mut class_error = None;
    let mut other_class_error = None;
    let bar = unsafe {
        let instance = GetModuleHandleW(null());
        if let Err(e) = register_class(instance, BAR_CLASS, Some(bar_proc)) {
            class_error = Some(e);
        }
        // The bar's other kinds of window: each one's failure is logged; the first error counts as
        // the step's (the bar itself can still show without them).
        let mut other = |r: Result<(), u32>| {
            if let (Err(e), None) = (r, other_class_error) {
                other_class_error = Some(e);
            }
        };
        other(register_class(instance, popup::MENU_CLASS, Some(popup::menu_proc)));
        kit::ensure_class();
        kit::register::<dialogs::DialogHost>();
        other(register_class(instance, dialogs::DIM_CLASS, Some(dialogs::dim_proc)));
        kit::register::<properties_window::PropertiesHost>();
        kit::register::<properties_window::SettingsHost>();
        kit::register::<crate::remove_window::RemoveHost>();
        kit::register::<datetime_window::DateTimeHost>();
        kit::register::<crate::clock_flyout_window::ClockFlyoutHost>();
        kit::register::<find_window::FindHost>();
        kit::register::<crate::welcome_window::WelcomeHost>();
        kit::register::<crate::iso_setup::IsoHost>();
        other(register_class(instance, tray::TRAY_CLASS, Some(tray::tray_proc)));
        other(register_class(instance, tray::NOTIFY_CLASS, Some(tray::tray_proc)));
        other(register_class(instance, tip::TIP_CLASS, Some(tip::tip_proc)));
        other(register_class(instance, volume_popup::VOLUME_CLASS, Some(volume_popup::volume_proc)));
        other(register_class(instance, crate::tray_box::TRAY_BOX_CLASS, Some(crate::tray_box::box_proc)));
        other(register_class(instance, crate::seven_volume::SEVEN_VOLUME_CLASS, Some(crate::seven_volume::seven_volume_proc)));
        other(register_class(instance, crate::seven_network::SEVEN_NETWORK_CLASS, Some(crate::seven_network::seven_network_proc)));
        other(register_class(instance, crate::era_flyout::ERA_FLYOUT_CLASS, Some(crate::era_flyout::era_flyout_proc)));
        other(register_class(instance, crate::jump_list::JUMP_CLASS, Some(crate::jump_list::jump_proc)));
        other(register_class(instance, crate::preview::PREVIEW_CLASS, Some(crate::preview::preview_proc)));
        other(register_class(instance, desktop::DESKTOP_CLASS, Some(desktop::desktop_proc)));
        other(register_class(instance, desktop::KEYS_CLASS, Some(desktop::keys_proc)));
        let class = wide(BAR_CLASS);
        let title = wide("Bevel95");
        CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
            class.as_ptr(),
            title.as_ptr(),
            WS_POPUP,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            instance,
            null(),
        )
    };
    if bar.is_null() {
        // SAFETY: reads this thread's last error.
        let error = unsafe { GetLastError() };
        log_win32("CreateWindowExW(bar)");
        use bevel_core::start_failure::Step;
        let (step, error) = match class_error {
            Some(e) => {
                steps.failed("window class", e);
                (Step::WindowClass, e)
            }
            None => {
                steps.ok("window class");
                (Step::Window, error)
            }
        };
        steps.failed("window", error);
        log(&steps.line());
        // The place is freed before the box waits: another start, Setup's Update and Remove are not
        // held by a box nobody has seen yet (the review of 2026-12-02, finding 11).
        let place = PLACE.swap(0, Ordering::SeqCst);
        if place != 0 {
            // SAFETY: the handle `run` kept; nothing else uses it.
            unsafe { CloseHandle(place as windows_sys::Win32::Foundation::HANDLE) };
        }
        crate::start_failure::failed(step, Some(error), false);
        return 1;
    }
    match class_error {
        Some(e) => steps.failed("window class", e),
        None => steps.ok("window class"),
    }
    match other_class_error {
        Some(e) => steps.failed("other window classes", e),
        None => steps.ok("other window classes"),
    }
    steps.ok("window");
    BAR_HWND.store(bar as usize, Ordering::SeqCst);
    crate::peek::keep(bar);

    // The watcher (restore-taskbar.exe beside the bar, 2026-12-08): it brings Windows' taskbar back
    // should this process end without doing so itself. Started once, never again: a second start of
    // the bar has met the place above and ended, so there is one watcher per bar. "ok" only when the
    // watcher signalled that it watches (the review of 2026-12-08, 3).
    // SAFETY: plain Win32 call.
    if watcher::start(unsafe { GetCurrentProcessId() }, bar) {
        steps.ok("watcher");
    } else {
        steps.not_done("watcher");
    }
    let created = wide("TaskbarCreated");
    // SAFETY: valid null-terminated string.
    TASKBAR_CREATED.store(unsafe { RegisterWindowMessageW(created.as_ptr()) }, Ordering::SeqCst);

    let clock_widest = widest_time(&regular);
    let shell_font = font::letters("MS Sans Serif", 11, false);
    audio::init();
    let (volume_muted, volume_level) = audio::Volume::open().map_or((false, 1.0), |v| (v.muted(), v.level()));
    APP.with(|cell| {
        *cell.borrow_mut() = Some(App {
            era: settings.era,
            colors: settings.colors,
            theme,
            regular,
            bold,
            scale_setting: settings.scale_of(settings.bar_style),
            style_scales: settings,
            scaling: settings.scaling,
            size_asking: bar_menu::SizeAsking::default(),
            scale: Scale::ONE,
            monitor: RECT::default(),
            placed: RECT::default(),
            dpi: 96,
            clock: clock_text(settings.clock_offset),
            ours: false,
            fullscreen: Fullscreen::default(),
            rehides: 0,
            place_watch: bevel_core::bar_place::Watch::default(),
            ticks: 0,
            menus: Vec::new(),
            windows: Vec::new(),
            task_list: {
                // Windows 7 always combines a program's windows (brief 114).
                let mut list = TaskList::new(settings.group || settings.bar_style == theme::BarStyle::Seven);
                list.set_order(load_task_order());
                list
            },
            groups: Vec::new(),
            programs: window_list::Programs::default(),
            icons: HashMap::new(),
            big_window_icons: HashMap::new(),
            flashing: HashSet::new(),
            active: None,
            front: 0,
            left_for_desktop: None,
            menu_scroll: HashMap::new(),
            press_front: None,
            layout: None,
            shown_tasks: Vec::new(),
            clipped: None,
            pressed: None,
            pressed_inside: false,
            pressed_closed_list: false,
            press: None,
            drag_from: None,
            drag_x: 0,
            seven_order: load_seven_order(),
            seven_ids: Vec::new(),
            seven_launch: None,
            seven_drawn: Vec::new(),
            seven_pairs: Vec::new(),
            seven_drag: None,
            motion: Motion::default(),
            motion_on: None,
            epoch: Instant::now(),
            activated: None,
            task_row: 0,
            scroll_pressed: None,
            start_programs: Folder::default(),
            start_favorites: Folder::default(),
            options: settings.options,
            start_options: settings.start,
            desktop: settings.desktop,
            programs_shown: settings.programs,
            windows_key: settings.windows_key,
            win_e: settings.win_e,
            alt_tab: settings.alt_tab,
            logon: settings.logon,
            group: settings.group,
            quick_search: settings.quick_search,
            battery_percent: settings.battery_percent,
            seven_peek: settings.seven_peek,
            windows_display_settings: settings.windows_display_settings,
            seven_thick_lines: settings.seven_thick_lines,
            seven_aero: settings.seven_aero,
            seven_color: settings.seven_color,
            seven_transparency: settings.seven_transparency,
            host_sounds: settings.host_sounds,
            glass: settings.glass,
            xp_upscaled: settings.xp_upscaled,
            ql: quick_launch::State::new(settings.quick_launch),
            shown_px: 0,
            target_px: 0,
            away_ticks: 0,
            clock_widest,
            tray_keys: Vec::new(),
            own_pictures: Vec::new(),
            tray_hidden: Vec::new(),
            tray_hidden_count: 0,
            tray_hidden_by_rule: Vec::new(),
            xp_tray_open: false,
            xp_tray_seen: Instant::now(),
            xp_tray_wake: None,
            stand_in: None,
            hover: None,
            tracking: false,
            tip_showing: false,
            pointer: None,
            pointer_down: false,
            pointer_x: 0,
            glow: Vec::new(),
            glow_at: Instant::now(),
            tray_pressed: None,
            shell_font,
            volume_muted,
            volume_level,
            speaker_clicked: None,
            network: bevel_core::status::Network::default(),
            network_reader: status::NetworkReader::default(),
            power: status::power(),
            status_clicked: None,
            clock_offset: settings.clock_offset,
            clock_zone: settings.clock_zone,
            clock_dst: settings.clock_dst,
            clock_clicked: None,
            ending: false,
            monitor_lines: settings.monitor_lines,
            monitor_lines_test: None,
            monitor_lines_test_began: None,
            monitor_lines_paused: None,
            folder_tabs: (settings.folder_tabs, settings.folder_tabs_close),
            bar_style: settings.bar_style,
            saved_style,
        });
    });
    // The bar's other windows (the kit's, a program's menus, the dragged picture) put the Monitor
    // Lines back above them as they come up (brief 102).
    bevel_winkit::on_top::set(crate::monitor_lines::raise);
    let scale = settings.scale_of(settings.bar_style).map_or_else(|| "auto".to_string(), |s| s.label());
    log(&format!("started: {} look in {}, scale setting {scale}, {:?}", theme.slug, settings.colors.title(), settings.options));
    // The account's picture read in the background now, for the Start menu's first opening: only
    // under the XP and 7 styles, whose Start menus show it (reading it loads GDI+, its thread and
    // window, which the other looks never had).
    if matches!(settings.bar_style, theme::BarStyle::Xp | theme::BarStyle::Seven) {
        crate::account_picture::get();
    }

    let shell_hook = wide("SHELLHOOK");
    // SAFETY: plain Win32 calls on our own window.
    unsafe {
        let done = RegisterHotKey(bar, HOTKEY_TOGGLE, MOD_CONTROL | MOD_WIN | MOD_NOREPEAT, u32::from(b'T')) != 0;
        steps.record("hotkey Ctrl+Win+T", done, GetLastError());
        if !done {
            log_win32("RegisterHotKey(Ctrl+Win+T)");
        }
        let key = bar_menu::DESKTOP_KEY;
        let done = RegisterHotKey(bar, HOTKEY_DESKTOP, MOD_CONTROL | MOD_WIN | MOD_NOREPEAT, u32::from(bar_menu::DESKTOP_KEY_LETTER)) != 0;
        steps.record("hotkey Ctrl+Win+W", done, GetLastError());
        if !done {
            log_win32(&format!("RegisterHotKey({key}) (another program holds it? The menus show the desktop's entry without it)"));
        } else {
            DESKTOP_KEY.store(true, Ordering::SeqCst);
        }
        SHELL_HOOK.store(RegisterWindowMessageW(shell_hook.as_ptr()), Ordering::SeqCst);
        let done = RegisterShellHookWindow(bar) != 0;
        steps.record("shell hook", done, GetLastError());
        if !done {
            log_win32("RegisterShellHookWindow (window changes will only show every 2 s)");
        }
    }
    keys::install(bar);
    if crate::explorer::taskbar_windows().main {
        steps.ok("Windows' taskbar window found");
    } else {
        steps.not_done("Windows' taskbar window found");
    }
    show_ours(bar);
    // SAFETY: a plain query on our own window.
    if unsafe { windows_sys::Win32::UI::WindowsAndMessaging::IsWindowVisible(bar) } != 0 {
        steps.ok("shown");
    } else {
        steps.not_done("shown");
    }
    log(&steps.line());
    crate::start_failure::bar_showed();
    // Windows' Quick Launch folder, read on a thread of its own (and again when it changes).
    quick_launch::start(bar);
    // The check for a new version (brief 125): its thread asks a little later, never now.
    crate::update_check::start(settings.update_check);
    // The look's mouse pointers, now that the bar shows (and from then on at every tick: `sync_pointers`).
    crate::pointers::set_setting(settings.pointers);
    sync_pointers();
    // A portable copy whose folder moved puts its own desktop shortcuts right (brief 128), quietly.
    crate::portable_links::follow_at_start();
    // The installed copy's exit shortcut never left dead when restore-taskbar.exe is gone (and back).
    crate::install::fit_exit_link_at_start();
    // SAFETY: plain Win32 call on our own window.
    if unsafe { SetTimer(bar, TICK, TICK_MS, None) } == 0 {
        log_win32("SetTimer");
    }
    idle::watch(bar);
    // Windows' list of apps is read right away, on a thread of its own, so the Start menu and
    // the icons read ahead (3 s from now) have its Store-style apps.
    apps::refresh();
    start_menu::read_icons_ahead(settings.era);
    // (At a first start the welcome shows the message over itself once it is open, so the welcome
    // does not hide it: `welcome_window::open`.)
    if TELL_FAILURE.load(Ordering::SeqCst) {
        log("the last bar stopped with an error in a later Windows' style: this run is classic (settings.txt is as it was)");
        if !crate::welcome_window::held() {
            crate::confirm_window::message("Bevel95", &crate::failsafe::message());
        }
    }
    // A program of this copy that is missing (an antivirus may have taken it): named once.
    crate::copy_check::tell_once_shown();
    // The watcher that is not there (it did not signal, or is another build's): said once.
    crate::watcher::tell_once_shown();
    // The first-launch welcome, once the bar's loop runs.
    if crate::welcome_window::held() {
        // SAFETY: posting to our own window.
        unsafe { PostMessageW(bar, WM_BAR_WELCOME.id(), 0, 0) };
    }
    // The ISO request (2026-12-19): asked at the start whenever some
    // era has no pack and the person has not answered — the welcome's
    // OK asks too, so a first start is welcome first, ISOs after.
    if !crate::welcome_window::held() && crate::iso_setup::stands() {
        // SAFETY: posting to our own window.
        unsafe { PostMessageW(bar, WM_BAR_ISO.id(), 0, 0) };
    }

    let mut msg = MSG::default();
    let _session = perf::Session::start();
    // SAFETY: the standard message loop.
    unsafe {
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            let _event = perf::event(&msg, false);
            if msg.message == WM_TIMER {
                crate::frame::took(msg.hwnd, msg.wParam);
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    APP.with(|cell| cell.borrow_mut().take());
    wait_for_explorer_at_exit(msg.wParam as u32)
}

/// Set by `on_destroy` when its restore kept the record because the first taskbar window did not
/// answer (`Kept::NoAnswer`) at an ordinary exit (`taskbar_record::waits_at_exit`).
static EXIT_WAIT_DUE: AtomicBool = AtomicBool::new(false);

/// After the bar's window is gone and its place given up (a new bar may start at once, `--after`
/// included, and `--restore` finds no window): when `on_destroy` met a busy Explorer, this process
/// looks every `EXIT_LOOK` for up to `EXIT_WAIT` whether the first taskbar window answers, and then
/// restores once more, only under the record's lock and only while no new bar holds the place
/// (`explorer::restore_unless_a_bar_runs`). Nothing of the bar shows or takes clicks meanwhile (its
/// windows are gone; this thread's messages are still handled, as `jobs::wait_while_busy` does). The
/// exit code follows what came of it: `GAVE_BACK` once the setting is back, so the watcher then does
/// nothing (the fourth round of the repairs after the outside review of 2026-12-12, 2; v0.1.14 waited
/// at its exit too).
fn wait_for_explorer_at_exit(code: u32) -> u32 {
    use bevel_core::taskbar_record::{AtExit, EXIT_LOOK, EXIT_WAIT, wait_at_exit};
    if !EXIT_WAIT_DUE.swap(false, Ordering::SeqCst) {
        return code;
    }
    log(&format!(
        "bar closed: Windows' taskbar did not answer in time; its place is free, and this process waits up to {} s for it to answer, then puts its setting back",
        EXIT_WAIT.as_secs()
    ));
    let began = Instant::now();
    let pause = || {
        let mut msg = MSG::default();
        // SAFETY: a plain wait and the standard handling of this thread's messages (no window of the
        // bar is left; a WM_QUIT that comes meanwhile is let go: the program is ending).
        unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::MsgWaitForMultipleObjects(
                0,
                null(),
                0,
                EXIT_LOOK.as_millis() as u32,
                windows_sys::Win32::UI::WindowsAndMessaging::QS_ALLINPUT,
            );
            while windows_sys::Win32::UI::WindowsAndMessaging::PeekMessageW(&mut msg, null_mut(), 0, 0, windows_sys::Win32::UI::WindowsAndMessaging::PM_REMOVE) != 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    };
    let waited = wait_at_exit(|| began.elapsed(), explorer::first_window_answers_soon, || explorer::restore_unless_a_bar_runs(PLACE_NAME), pause);
    let after = began.elapsed().as_millis();
    match waited {
        AtExit::Restored(restored) => {
            let code = bevel_core::taskbar_watch::exit_code_after(restored);
            log(&format!(
                "bar closed: after {after} ms Windows' taskbar answered; Windows' taskbar: {} (exit code {code})",
                bevel_core::taskbar_report::words(explorer::look_now(restored))
            ));
            tray::broadcast_taskbar_created();
            code
        }
        AtExit::NewBar => {
            log(&format!("bar closed: after {after} ms a new bar holds the place; the record of Windows' taskbar's setting is its own now"));
            code
        }
        AtExit::NotAnswered => {
            log(&format!(
                "bar closed: Windows' taskbar did not answer within {} s; the record of its setting stays (the watcher, the exit shortcut or the next start puts it back)",
                EXIT_WAIT.as_secs()
            ));
            code
        }
    }
}

/// # Safety
/// `proc_` must be a valid window procedure for the life of the program.
unsafe fn register_class(instance: *mut core::ffi::c_void, name: &str, proc_: WNDPROC) -> Result<(), u32> {
    let name = wide(name);
    let class = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        lpfnWndProc: proc_,
        hInstance: instance,
        // SAFETY: loading a system cursor.
        hCursor: unsafe { LoadCursorW(null_mut(), IDC_ARROW) },
        lpszClassName: name.as_ptr(),
        ..Default::default()
    };
    // SAFETY: a fully initialized class description (the name is copied by Windows).
    if unsafe { RegisterClassExW(&class) } == 0 {
        // SAFETY: reads this thread's last error, before the log's own calls change it.
        let error = unsafe { GetLastError() };
        log_win32("RegisterClassExW");
        return Err(error);
    }
    Ok(())
}

/// Reads %LOCALAPPDATA%\Bevel95\settings.txt, creating it with the defaults if missing. A file
/// that is there but cannot be read is kept as it is: the bar runs on the defaults, and each
/// later save of a setting is skipped while it cannot be read (`state_file`).
fn load_settings() -> Config {
    let path = data_dir().join("settings.txt");
    // The first start (no settings.txt of Bevel95's, or a fresh portable copy's): the welcome
    // shows over the bar, and nothing is written before its OK (decisions.md, "The first-launch
    // welcome"); the bar starts in the welcome's look.
    if let Some(held) = crate::welcome_window::first_start(&path) {
        log("first start: the welcome shows; settings.txt is written at its OK");
        let (settings, _) = config::parse(&held);
        bevel_core::icon_style::set_style(settings.icon_style);
        return settings;
    }
    settings_at(&path)
}

fn settings_at(path: &std::path::Path) -> Config {
    let path = path.to_path_buf();
    let text = match state_file::load(&path) {
        state_file::Read::Text(text) => text,
        state_file::Read::Missing => {
            // Through the settings' own write: a file that came meanwhile and is not Bevel95's is
            // never written over (the third safety review of 2026-11-18, A1).
            if let Err(e) = change_settings(&path, str::to_string)
                && !state_file::already_logged(&e)
            {
                log(&format!("could not create {}: {e}", crate::log::path_kind(&path)));
            }
            config::DEFAULT_FILE.to_string()
        }
        state_file::Read::Unreadable(_) => config::DEFAULT_FILE.to_string(),
    };
    let (settings, warnings) = config::parse(&text);
    for warning in warnings {
        log(&format!("settings.txt {warning}"));
    }
    // Today's icons in the old style or not (by hand only: `icon_style`).
    bevel_core::icon_style::set_style(settings.icon_style);
    settings
}

/// The time of day and date in the zone Bevel95's clock keeps (normally the PC's own), before
/// Bevel95's offset.
pub fn real_now() -> Moment {
    datetime_window::to_moment(&zones::now())
}

/// Bevel95's own clock: the PC's time, `offset` seconds on (what Date/Time Properties set).
pub fn clock_now(offset: i64) -> Moment {
    Moment::from_seconds(real_now().to_seconds() + offset)
}

/// Bevel95's time in the user's short time format ("3:45 PM").
fn clock_text(offset: i64) -> String {
    time_text(&datetime_window::to_systemtime(clock_now(offset)))
}

/// Sets how far Bevel95's clock runs from the PC's, and saves it in settings.txt.
pub fn set_clock_offset(offset: i64) {
    let bar = BAR_HWND.load(Ordering::SeqCst) as HWND;
    with_app(|app| {
        app.clock_offset = offset;
        app.clock = clock_text(offset);
    });
    let path = data_dir().join("settings.txt");
    let value = offset.to_string();
    if let Err(e) = change_settings(&path, |text| config::with_setting(text, "clock_offset", &value))
        && !state_file::already_logged(&e)
    {
        log(&format!("could not save the clock setting to {}: {e}", crate::log::path_kind(&path)));
    }
    log(&format!("Bevel95's clock now runs {offset} s from the PC's"));
    properties_window::clock_offset_changed(offset);
    // SAFETY: our own window.
    unsafe { InvalidateRect(bar, null(), 0) };
}

/// Sets the zone Bevel95's clock keeps (`None`: the PC's) and whether it follows daylight
/// saving time, and saves both in settings.txt.
pub fn set_clock_zone(zone: Option<&'static str>, dst: bool) {
    let bar = BAR_HWND.load(Ordering::SeqCst) as HWND;
    zones::set_clock(zone, dst);
    with_app(|app| {
        app.clock_zone = zone;
        app.clock_dst = dst;
        app.clock = clock_text(app.clock_offset);
    });
    let path = data_dir().join("settings.txt");
    let changed = change_settings(&path, |text| {
        let text = config::with_setting(text, "clock_zone", zone.unwrap_or("pc"));
        config::with_setting(&text, "clock_dst", if dst { "yes" } else { "no" })
    });
    if let Err(e) = changed
        && !state_file::already_logged(&e)
    {
        log(&format!("could not save the clock's time zone to {}: {e}", crate::log::path_kind(&path)));
    }
    log(&format!("Bevel95's clock now keeps {} ({})", zone.unwrap_or("the PC's zone"), if dst { "with daylight saving" } else { "standard time all year" }));
    // SAFETY: our own window.
    unsafe { InvalidateRect(bar, null(), 0) };
}

/// Whether a click on the clock comes within Windows' double-click time of the last one
/// (then the two open Date/Time Properties). Either way the next click starts afresh.
fn clock_double_click() -> bool {
    let now = press_time();
    let earlier = with_app(|app| app.clock_clicked.replace(now)).flatten();
    let double = earlier.is_some_and(|at| within_double_click(at, now));
    if double {
        with_app(|app| app.clock_clicked = None);
    }
    double
}

/// A time in the user's short time format.
fn time_text(t: &SYSTEMTIME) -> String {
    let mut buf = [0u16; 64];
    // SAFETY: valid pointers; the buffer length is passed. A null locale name means
    // LOCALE_NAME_USER_DEFAULT.
    let n = unsafe { GetTimeFormatEx(null(), TIME_NOSECONDS, t, null(), buf.as_mut_ptr(), buf.len() as i32) };
    if n > 1 {
        // Some formats use no-break spaces, which a Windows 95 font does not have.
        String::from_utf16_lossy(&buf[..n as usize - 1]).replace(['\u{202F}', '\u{A0}'], " ")
    } else {
        format!("{}:{:02}", t.wHour, t.wMinute)
    }
}

/// The widest time of day in the user's format and `font` ("12:00 AM"): the clock keeps that
/// width all day, as Windows' did.
fn widest_time(font: &Font) -> String {
    let mut t = SYSTEMTIME::default();
    // SAFETY: a valid out-pointer (for the date part of the times formatted below).
    unsafe { GetLocalTime(&mut t) };
    (0..24 * 60)
        .map(|m| time_text(&SYSTEMTIME { wHour: (m / 60) as u16, wMinute: (m % 60) as u16, wSecond: 0, ..t }))
        .max_by_key(|text| font.measure(text))
        .unwrap_or_default()
}

/// Bevel95's date in the user's long date format ("Sunday, November 8, 2026"): the clock's
/// tooltip.
fn long_date(offset: i64) -> String {
    let mut buf = [0u16; 128];
    let day = datetime_window::to_systemtime(clock_now(offset));
    // SAFETY: the buffer length is passed; null means the user's locale and its format.
    let n = unsafe { GetDateFormatEx(null(), DATE_LONGDATE, &day, null(), buf.as_mut_ptr(), buf.len() as i32, null()) };
    if n > 1 { String::from_utf16_lossy(&buf[..n as usize - 1]).replace(['\u{202F}', '\u{A0}'], " ") } else { String::new() }
}

/// Bevel95's date in the user's short date format ("11/25/2026"): Windows 7's clock's second line
/// (brief 114).
fn short_date(offset: i64) -> String {
    let mut buf = [0u16; 64];
    let day = datetime_window::to_systemtime(clock_now(offset));
    // SAFETY: the buffer length is passed; null means the user's locale and its format.
    let n = unsafe {
        GetDateFormatEx(null(), windows_sys::Win32::Globalization::DATE_SHORTDATE, &day, null(), buf.as_mut_ptr(), buf.len() as i32, null())
    };
    if n > 1 { String::from_utf16_lossy(&buf[..n as usize - 1]).replace(['\u{202F}', '\u{A0}'], " ") } else { String::new() }
}

/// The main screen's rectangle and DPI.
fn primary_monitor() -> (RECT, u32) {
    // SAFETY: valid out-pointers.
    unsafe {
        let monitor = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let ok = GetMonitorInfoW(monitor, &mut info) != 0;
        let (mut dpi_x, mut dpi_y) = (96, 96);
        if GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) < 0 || dpi_x == 0 {
            dpi_x = 96;
        }
        let r = info.rcMonitor;
        if ok && r.right > r.left && r.bottom > r.top {
            return (r, dpi_x);
        }
        (primary_fallback(), dpi_x)
    }
}

/// The primary screen when Windows' monitor call fails (it would place the bar at zero size): the
/// screen's size (GetSystemMetrics), else its work area (SystemParametersInfoW). Logged in fixed
/// words, once.
fn primary_fallback() -> RECT {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN, SPI_GETWORKAREA, SystemParametersInfoW};
    static LOGGED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    // SAFETY: plain queries; a valid out-pointer.
    let (w, h) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
    let mut r = RECT { left: 0, top: 0, right: w, bottom: h };
    let how = if w > 0 && h > 0 {
        "the screen's size"
    } else {
        // SAFETY: SPI_GETWORKAREA writes one RECT.
        let got = unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut r as *mut RECT).cast(), 0) } != 0;
        if got { "the work area" } else { "nothing" }
    };
    if !LOGGED.swap(true, Ordering::SeqCst) {
        log(&format!("Windows' monitor information could not be read; the primary screen taken from {how}"));
    }
    r
}

fn same_rect(a: &RECT, b: &RECT) -> bool {
    (a.left, a.top, a.right, a.bottom) == (b.left, b.top, b.right, b.bottom)
}

/// Shows our bar: hides the Windows taskbar, reserves the screen edge, appears.
fn show_ours(bar: HWND) {
    // Bevel95's own notification icon leaves Windows' taskbar first: once the stand-in below
    // is up, it would be taken for an icon of Bevel95's own notification area.
    own_icon::hide(bar);
    // A setting a switch left owed is the hide's to settle now (its record is kept as it was).
    OWED.with(|o| o.set(Owed::default()));
    hide_windows_taskbar();
    appbar::register(bar, WM_APPBAR.id());
    with_app(|app| {
        app.ours = true;
        app.fullscreen = Fullscreen::default();
    });
    keys::set_active(true);
    reposition_anew(bar);
    refresh(bar);
    // Windows 3.1 has no taskbar: the bar's window stays hidden and reserves nothing (`reposition`).
    let bar_less = with_app(|app| app.bar_style.is_bar_less()).unwrap_or(false);
    if !bar_less {
        // SAFETY: our own window.
        unsafe { ShowWindow(bar, SW_SHOWNA) };
    }
    // The notification area: programs are asked for their icons once the bar is in place (under
    // 3.1 the stand-in takes them and shows none, as 3.1 had none: its strip of no height).
    if let Some(placed) = with_app(|app| app.placed) {
        tray::start(bar, placed);
    }
    sync_desktop();
    sync_lines();
    // Windows 3.1's shell comes up with the style (the bar's start, the way back from Windows'
    // taskbar): Program Manager started, the look at the style begun (`win31::check`).
    if bar_less {
        crate::win31::style_came_up(true);
    }
}

/// Whether the classic desktop shows (switched on, and the bar is Bevel95's): `sync_desktop`'s
/// test.
pub fn classic_desktop_shows() -> bool {
    with_app(|app| app.ours && desktop_wanted(app)).unwrap_or(false)
}

/// Whether Bevel95's desktop is wanted: switched on (the classic one, XP's, or
/// Vista's/7's own since 2026-12-16), or always under Windows 3.1 (2026-12-10:
/// its desktop holds the minimized windows; the `desktop` setting itself is not
/// changed).
fn desktop_wanted(app: &App) -> bool {
    app.bar_style.is_bar_less() || app.desktop
}

/// Bevel95's own desktop shows while it is switched on and our bar is showing, in the color of
/// the look in use; otherwise it is taken away (Windows' own desktop shows). Under XP's bar style
/// it is the XP desktop (2026-11-29: Bliss and XP's icons; the same `desktop` setting, so a person
/// whose setting says yes sees it at once); never under 7's (brief 114: "no apps etc").
pub fn sync_desktop() {
    let Some(look) = with_app(|app| {
        (app.ours && desktop_wanted(app)).then(|| desktop::Look {
            era: app.era,
            theme: app.theme,
            font: app.regular.clone(),
            scale: app.scale,
            xp: app.bar_style == theme::BarStyle::Xp,
            xp_upscaled: app.xp_upscaled,
            // The XP desktop: XP's Display Properties' choice ((None), Bliss or the person's own
            // picture; `xp_desktop::ground_for`).
            background: if app.bar_style == theme::BarStyle::Xp { crate::display_window::xp_choice() } else { crate::display_window::choice(app.era) },
            background_chosen: crate::display_window::chosen(app.era),
            picture: None,
            win31: app.bar_style.is_bar_less(),
        })
    }) else {
        return;
    };
    // A picture to read (a JPEG, the person's own) is asked for on its own thread; the desktop
    // shows its color or pattern until it has come (`display_window::pictures_came`).
    let look = look.map(|mut l| {
        let era = if l.xp { theme::Era::Win2000 } else { l.era };
        l.picture = crate::display_window::picture_for(era, &l.background);
        l
    });
    match look {
        Some(look) => desktop::show(look),
        None => {
            desktop::hide();
            // The desktop's picture is no longer wanted (read again when it shows again).
            crate::display_window::desktop_gone();
        }
    }
    // The desktop has been handed its picture: a large one is let go (`pictures::let_go_large`).
    crate::display_window::settle();
}

/// Switches Bevel95's desktop on or off and remembers it in settings.txt.
fn set_desktop(on: bool) {
    if with_app(|app| std::mem::replace(&mut app.desktop, on) == on).unwrap_or(true) {
        return;
    }
    save_setting("desktop", if on { "yes" } else { "no" });
    log(if on { "desktop: switched on" } else { "desktop: switched off (the bar's Bevel95 menu, its key or Bevel95 Settings brings it back)" });
    sync_desktop();
    properties_window::desktop_changed(on);
    crate::welcome_window::look_changed();
}

/// The owner's trial of the welcome closed without OK (`welcome_window`): the look, the size and
/// the desktop put back as they were, through the same paths (their saves are still held, and then
/// dropped). `saved_style`: the style settings.txt said at the trial's start, which the bar keeps
/// knowing again (after a failed style the classic one runs while the file still says XP or 7: the
/// put-back must not make the bar think the file says classic; the review of 2026-12-05, W5).
pub fn put_back_look(era: Era, style: theme::BarStyle, scale: Scale, desktop: bool, saved_style: theme::BarStyle) {
    let bar = BAR_HWND.load(Ordering::SeqCst) as HWND;
    if with_app(|app| (app.era, app.bar_style) != (era, style)).unwrap_or(false) {
        set_era(bar, era, style);
    }
    if with_app(|app| app.scale.quarters() != scale.quarters()).unwrap_or(false) {
        set_size(bar, scale);
    }
    set_desktop(desktop);
    set_saved_style(saved_style);
}

/// The style settings.txt says (after a failed style it differs from the style shown).
pub fn saved_style() -> Option<theme::BarStyle> {
    with_app(|app| app.saved_style)
}

/// The welcome wrote (or put back) settings.txt's style: the bar knows what the file says.
pub fn set_saved_style(style: theme::BarStyle) {
    with_app(|app| app.saved_style = style);
}

/// Whether this run started classic because a later style failed last time (`failsafe`).
pub fn told_failure() -> bool {
    TELL_FAILURE.load(Ordering::SeqCst)
}

/// The welcome's OK: what the Windows key opens, in effect at once (its line goes into the file
/// the welcome writes).
pub fn set_windows_key(key: bevel_core::config::WindowsKey) {
    with_app(|app| app.windows_key = key);
}

/// The look, the bar style, the size and whether the classic desktop is on, as the bar shows them.
pub fn shown_look() -> Option<(Era, theme::BarStyle, Scale, bool)> {
    with_app(|app| (app.era, app.bar_style, app.scale, app.desktop))
}

/// Whether `bar_menu::DESKTOP_KEY` is the bar's (the menus show it then).
pub fn desktop_key() -> bool {
    DESKTOP_KEY.load(Ordering::SeqCst)
}

/// `bar_menu::DESKTOP_KEY`: the classic desktop on if it is off, off if it is on, as the
/// Bevel95 submenu's entry. While the bar is switched to Windows' taskbar the key does nothing
/// (the classic desktop shows only with the bar, so a switch nobody sees would only surprise at
/// the way back).
fn toggle_desktop() {
    let Some((ours, on)) = with_app(|app| (app.ours, app.desktop)) else {
        return;
    };
    if !ours {
        log(&format!("{}: ignored while the Windows taskbar is shown", bar_menu::DESKTOP_KEY));
        return;
    }
    // Windows 3.1 always shows its desktop: the key does nothing and writes nothing, so the person's
    // `desktop` setting is as it was after the style (the review's finding 12a).
    if with_app(|app| app.bar_style.is_bar_less()).unwrap_or(false) {
        log(&format!("{}: ignored under the Windows 3.1 style (its desktop always shows)", bar_menu::DESKTOP_KEY));
        return;
    }
    // Under XP it is XP's desktop (2026-11-29), under Vista/7 theirs (2026-12-16).
    popup::close(false);
    log(&format!("{}: the classic desktop {}", bar_menu::DESKTOP_KEY, if on { "off" } else { "on" }));
    set_desktop(!on);
}

/// Under Windows XP's or 7's bar style, a switch that shows nothing there but would change what a
/// classic look gets (Quick Launch, the classic desktop, 16 or 256 colors) does nothing, and the
/// log says why once per run (the review of brief 112, finding 4; the style named: the review of
/// brief 114, doubt 9). True if it was refused.
fn xp_refuses(what: &str) -> bool {
    static SAID: AtomicBool = AtomicBool::new(false);
    let Some(style) = with_app(|app| app.bar_style).filter(|s| s.is_later()) else {
        return false;
    };
    if !SAID.swap(true, Ordering::SeqCst) {
        let name = theme::look_title(Era::Win2000, style);
        log(&format!("{what}: ignored under the {name} style (it shows nothing there; choose a classic look first; said once)"));
    }
    true
}

/// Carries out an entry of the desktop's right-click menu or of the menu on an icon (`code`: its
/// `DesktopCommand::code`; `by_keyboard`: a key on the desktop asked, not a menu). The icon
/// commands act on `desktop::targets_of(ticket)`, the selection when that menu opened or that key
/// went down (the ticket travels with the message: a later click or key cannot replace it), and
/// only when the menu on those icons holds them (the look's own icons are never cut, copied,
/// deleted or renamed).
fn run_desktop_command(code: usize, by_keyboard: bool, ticket: u32) {
    // A live test's command (`desktop::WM_TEST_COMMAND`): only what acts on test items, and its
    // Paste and Undo take test items only (the third safety review of 2026-11-18, C4).
    if desktop::is_test_ticket(ticket) {
        let allowed = DesktopCommand::from_code(code).is_some_and(|c| desktop::test_command_allowed(c, !desktop::targets_of(ticket).is_empty()));
        if !allowed {
            log("desktop: a test's command was refused (it would not act on test items only)");
            return;
        }
        crate::file_ops::for_a_test(|| run_desktop_command_now(code, by_keyboard, ticket));
        return;
    }
    run_desktop_command_now(code, by_keyboard, ticket);
}

fn run_desktop_command_now(code: usize, by_keyboard: bool, ticket: u32) {
    use DesktopCommand::*;
    let command = DesktopCommand::from_code(code);
    let targets = desktop::targets_of(ticket);
    if let Some(c) = command
        && matches!(c, Open | Explore | Cut | Copy | CreateShortcut | Delete | Rename | ItemProperties | EmptyRecycleBin)
    {
        let kinds: Vec<_> = targets.iter().map(|t| t.kind).collect();
        let offered = if with_app(|app| app.bar_style.is_seven_like()).unwrap_or(false) {
            bevel_core::desktop::later_item_entries(&kinds).contains(&Some(c))
        } else {
            bevel_core::desktop::desktop_item_entries(&kinds).contains(&Some(c))
        };
        // Alt+Enter with nothing selected: the desktop's own Properties.
        if c == ItemProperties && targets.is_empty() {
            properties_window::open_settings_on(Page::Desktop);
            return;
        }
        if !offered || (c == EmptyRecycleBin && !desktop::recycle_full()) {
            return;
        }
    }
    let bar = BAR_HWND.load(Ordering::SeqCst) as HWND;
    match command {
        // Today's Windows' Run as administrator / Run as different user (GitHub issue 51): one file,
        // decided again and started off this thread; Windows' own prompt.
        Some(c @ (RunAsAdmin | RunAsOtherUser)) => {
            if let [one] = targets.as_slice()
                && one.kind == bevel_core::desktop::ItemKind::File
            {
                let verb = if c == RunAsAdmin { bevel_core::elevate::Verb::Admin } else { bevel_core::elevate::Verb::OtherUser };
                bevel_winkit::elevate::start_or(one.id.clone(), verb, 0, || log("desktop: the icon chosen cannot be run that way now; nothing was started"));
            }
        }
        Some(Open) => targets.into_iter().for_each(|t| desktop::open_item(t.id)),
        Some(Explore) => crate::file_ops::explore(&targets),
        Some(ItemProperties) => {
            // The one way in (`file_props::route`): files and folders open the look's own window in
            // the folder windows' program; Shift, the XP and 7 styles and everything else Windows'.
            let classic = with_app(|app| app.bar_style == bevel_core::theme::BarStyle::Classic).unwrap_or(false);
            bevel_winkit::file_props::route(&targets, classic, |mine| {
                if !bevel_winkit::file_props::ask_folders_program(&mine, by_keyboard) {
                    crate::file_ops::properties(&mine);
                }
            });
        }
        Some(Cut | Copy) => {
            let cut = command == Some(Cut);
            if let Some(seq) = crate::file_ops::put_on_clipboard(bar, &targets, cut) {
                let ids = if cut { targets.iter().map(|t| t.id.clone()).collect() } else { Vec::new() };
                desktop::set_cut(ids, seq);
            }
        }
        Some(Paste) => {
            if let Some(dir) = crate::desktop_items::desktop_folder() {
                crate::file_ops::paste(bar, dir);
            }
        }
        Some(PasteShortcut) => {
            if let Some(dir) = crate::desktop_items::desktop_folder() {
                crate::file_ops::paste_shortcuts(bar, dir, desktop::select_when_shown);
            }
        }
        Some(CreateShortcut) => {
            if let Some(dir) = crate::desktop_items::desktop_folder() {
                crate::file_ops::create_shortcuts(&targets, dir, desktop::select_when_shown);
            }
        }
        // Bevel95's own icons are only taken off the desktop (GitHub issue 18; `desktop_item_entries`
        // offers Delete for them alone or for files alone).
        Some(Delete) if targets.iter().all(|t| matches!(t.kind, bevel_core::desktop::ItemKind::System(_))) => {
            desktop::ask_take_off(&targets, by_keyboard);
        }
        Some(Delete) => crate::confirm_window::ask_delete(targets, by_keyboard),
        Some(EmptyRecycleBin) => {
            // Vista/7's recycle sound, from the era pack when it holds one.
            if let Some(style) = with_app(|app| app.bar_style).filter(|s| s.is_seven_like()) {
                crate::era_assets::play(
                    bevel_core::era_assets::PackEra::of(theme::Era::Win2000, style),
                    "sounds/empty-recycle-bin",
                );
            }
            crate::confirm_window::ask_empty(by_keyboard);
        }
        Some(Rename) => {
            if let Some(t) = targets.into_iter().next() {
                desktop::rename(t.id);
            }
        }
        Some(DesktopCommand::SwitchToWindowsDesktop) => set_desktop(false),
        // Windows' own Display settings, started as the Start menu's Settings entries start
        // Windows' pages (a failure is logged there). Bevel95 Settings stays on the menu's
        // Bevel95 entry.
        Some(DesktopCommand::Properties) => crate::display_window::open_from_desktop(),
        // Its Desktop page, where the desktop is switched on and off.
        Some(DesktopCommand::Settings) => properties_window::open_settings_on(Page::Desktop),
        Some(DesktopCommand::Arrange(by)) => desktop::arrange(by),
        Some(DesktopCommand::AutoArrange) => desktop::toggle_auto_arrange(),
        Some(DesktopCommand::LineUp) => desktop::line_up(),
        Some(DesktopCommand::Refresh) => crate::desktop_items::read_again(),
        Some(DesktopCommand::NewShortcut) => crate::add_shortcut::start_on_desktop(),
        Some(DesktopCommand::NewFolder) => desktop::new_item(true),
        Some(DesktopCommand::NewTextDocument) => desktop::new_item(false),
        Some(DesktopCommand::Undo) => crate::confirm_window::undo(),
        Some(DesktopCommand::QuickSearch) => open_find(),
        Some(DesktopCommand::Support) => about_window::open_page(bevel_core::about::Part::Support),
        Some(DesktopCommand::UpdatePage) => about_window::open_page(bevel_core::about::Part::Updates),
        // The Vista/7 desktop's own entries: Personalize opens Bevel95's own
        // Control Panel, Screen resolution today's Windows' Display settings, and
        // View's choices go to the desktop's thread.
        Some(DesktopCommand::Personalize) => crate::start_menu::open_target(bevel_core::start::Target::ControlPanel),
        Some(DesktopCommand::ScreenResolution) => crate::window_list::launch(WINDOWS_DISPLAY_SETTINGS),
        Some(DesktopCommand::IconLarge) => desktop::set_icon_px(96),
        Some(DesktopCommand::IconMedium) => desktop::set_icon_px(48),
        Some(DesktopCommand::IconSmall) => desktop::set_icon_px(32),
        Some(DesktopCommand::AlignToGrid) => desktop::toggle_align_grid(),
        Some(DesktopCommand::ShowDesktopIcons) => desktop::toggle_show_icons(),
        // Only a drive in a folder window has it (the desktop shows no drives).
        Some(DesktopCommand::UnlockDrive) | None => {}
    }
}

/// Re-reads the taskbar windows and rebuilds the buttons; repaints if anything changed.
/// Looking windows up talks to other programs, so it happens outside the app state.
fn refresh(bar: HWND) {
    let _refresh = perf::timer(Metric::Refresh);
    let hwnds = window_list::taskbar_windows();
    let front = window_list::active_window() as u64;
    let Some((mut programs, known_icons, known_big, later)) = with_app(|app| {
        (
            std::mem::take(&mut app.programs),
            app.icons.keys().copied().collect::<HashSet<u64>>(),
            app.big_window_icons.keys().copied().collect::<HashSet<u64>>(),
            // (Windows 3.1's desktop shows the minimized windows' 32 x 32 pictures too.)
            app.bar_style.is_later() || app.bar_style.is_bar_less(),
        )
    }) else {
        return;
    };
    let mut infos: Vec<WindowInfo> = hwnds.iter().map(|&h| window_list::window_info(h, &mut programs)).collect();
    programs.keep_only(&hwnds);
    let new_icons: Vec<(u64, Option<Icon>)> = hwnds
        .iter()
        .filter(|&&h| !known_icons.contains(&(h as u64)))
        .map(|&h| (h as u64, window_list::icon(h, &programs.of(h).path)))
        .collect();
    // The windows' large pictures, under XP and 7 only (asked as the small ones are).
    let new_big: Vec<(u64, Option<Icon>)> = if later {
        hwnds.iter().filter(|&&h| !known_big.contains(&(h as u64))).map(|&h| (h as u64, window_list::window_big_icon(h))).collect()
    } else {
        Vec::new()
    };
    let changed = with_app(|app| {
        app.programs = programs;
        let icons_changed = !new_icons.is_empty() || !new_big.is_empty();
        app.icons.extend(new_icons);
        app.icons.retain(|id, _| infos.iter().any(|w| w.id == *id));
        app.big_window_icons.extend(new_big);
        app.big_window_icons.retain(|id, _| infos.iter().any(|w| w.id == *id));
        // The person left the program in front for the classic desktop: its button is not drawn
        // pressed while it stays in front (brief 90).
        app.left_for_desktop = tasks::still_left(app.left_for_desktop, front);
        let active = infos.iter().any(|w| w.id == front && app.left_for_desktop != Some(front)).then_some(front);
        if let Some(id) = active {
            app.flashing.remove(&id);
        }
        app.flashing.retain(|id| infos.iter().any(|w| w.id == *id));
        for w in &mut infos {
            w.flashing = app.flashing.contains(&w.id);
        }
        let groups = app.task_list.update(&infos, active);
        let changed = icons_changed || groups != app.groups || active != app.active;
        // Another window came to the front: if its button is on a row not shown, show that row
        // (not while a task button is held: a drag stays in its row).
        if active != app.active
            && app.press.is_none()
            && let (Some(id), Some(layout)) = (active, app.layout.as_ref())
            && let Some(index) = groups.iter().position(|g| g.windows.contains(&id))
        {
            app.task_row = bevel_core::layout::row_of(layout, index);
        }
        // A pressed button is found again by its windows (buttons may have come or gone); if
        // they are all gone, so is the press.
        let mut press_gone = false;
        if let Some(press) = &app.press {
            app.pressed = tasks::find(&groups, &press.windows);
            press_gone = app.pressed.is_none();
        }
        app.windows = infos;
        let regrouped = groups != app.groups;
        app.groups = groups;
        app.active = active;
        app.front = front;
        let dragging = app.press.as_ref().is_some_and(|p| p.dragging);
        (changed, press_gone, (dragging && regrouped && !press_gone).then_some(app.drag_x))
    })
    .unwrap_or((false, false, None));
    let (changed, press_gone, drag_at) = changed;
    // A window of the button whose previews show closed or opened: they close up or open out.
    if changed {
        crate::preview::windows_changed();
    }
    if press_gone {
        log("task buttons: the pressed button's window closed; the press ends");
        end_press(bar, false);
    }
    if changed {
        // SAFETY: our own window.
        unsafe { InvalidateRect(bar, null(), 0) };
        // A window came or went during a drag: once the bar is laid out anew, the dragged
        // button takes the place its middle is over then.
        if let Some(x) = drag_at {
            // SAFETY: our own window; the paint brings `layout` up to date.
            unsafe { UpdateWindow(bar) };
            drag_move(bar, x);
        }
    }
}

/// The task button under a point in the bar window (screen pixels from its corner), as an
/// index into `App::groups`: the button drawn there, found again by its windows (a refresh may
/// have rebuilt the buttons since the last paint); None if its windows are all gone.
fn task_at(x: i32, y: i32) -> Option<usize> {
    task_hit(x, y).map(|(now, _)| now)
}

/// `task_at`'s button, and its place among the buttons as drawn (for its rectangle in `layout`).
fn task_hit(x: i32, y: i32) -> Option<(usize, usize)> {
    with_app(|app| {
        let layout = app.layout.as_ref()?;
        let i = layout.tasks.iter().position(|r| r.contains(app.bar_scale().old(x), app.bar_scale().old(y)))?;
        let shown = layout.first_task + i;
        Some((tasks::shown_target(&app.shown_tasks, &app.groups, shown)?, shown))
    })
    .flatten()
}

thread_local! {
    /// A pinned program's slot held down (its shortcut), until the release.
    static PINNED_PRESS: RefCell<Option<String>> = const { RefCell::new(None) };
    /// The last pinned program started, and when: the same one again within the double-click
    /// time is the second click of a double click, and starts nothing.
    static PINNED_STARTED: RefCell<Option<(String, std::time::Instant)>> = const { RefCell::new(None) };
}

/// Whether a release over pinned slot `link` at `now` starts its program (not the second click of
/// a double click on it).
fn pinned_start_due(link: &str, now: std::time::Instant) -> bool {
    // SAFETY: a plain query.
    let wait = std::time::Duration::from_millis(u64::from(unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime() }));
    PINNED_STARTED.with(|s| {
        let mut s = s.borrow_mut();
        let due = bevel_core::seven_bar::start_due(s.as_ref().map(|(l, at)| (l.as_str(), *at)), link, now, wait);
        if due {
            *s = Some((link.to_string(), now));
        }
        due
    })
}

/// The part of the bar under a point (screen pixels from its corner) for XP's and 7's states
/// under the pointer (brief 116); nothing under the classic looks, which track no such thing.
fn pointer_part_at(x: i32, y: i32) -> Option<bevel_core::paint::PointerPart> {
    use bevel_core::paint::PointerPart;
    with_app(|app| {
        if !app.bar_style.is_later() {
            return None;
        }
        let layout = app.layout.as_ref()?;
        let (x, y) = (app.bar_scale().old(x), app.bar_scale().old(y));
        if layout.start.contains(x, y) {
            return Some(PointerPart::Start);
        }
        if let Some(i) = layout.tasks.iter().position(|r| r.w > 0 && r.contains(x, y)) {
            return Some(PointerPart::Task(layout.first_task + i));
        }
        if let Some(k) = layout.pinned.iter().position(|r| r.w > 0 && r.contains(x, y)) {
            return Some(PointerPart::Pinned(k));
        }
        if layout.show_desktop.is_some_and(|r| r.contains(x, y)) {
            return Some(PointerPart::ShowDesktop);
        }
        if layout.scroll.is_some_and(|s| s.up.contains(x, y) || s.down.contains(x, y)) {
            return Some(PointerPart::Pages);
        }
        // The boxes over the notification icons, the clock and the language button light under
        // Aero only: Windows 7 Basic stays as before Aero came.
        if app.aero_glass() {
            if let Some(i) = layout.tray_icon_at(app.theme, x, y) {
                return Some(PointerPart::TrayIcon(i));
            }
            if layout.clock.w > 0 && layout.clock.contains(x, y) {
                return Some(PointerPart::Clock);
            }
            if layout.language.is_some_and(|r| r.contains(x, y)) {
                return Some(PointerPart::Language);
            }
        }
        layout.tray_arrow.filter(|r| r.contains(x, y)).map(|_| PointerPart::TrayArrow)
    })
    .flatten()
}

/// The part under the pointer changed (XP and 7): repainted.
fn set_pointer(bar: HWND, now: Option<bevel_core::paint::PointerPart>) {
    let changed = with_app(|app| {
        let changed = app.pointer != now;
        app.pointer = now;
        if now.is_none() {
            app.pointer_down = false;
        }
        changed
    })
    .unwrap_or(false);
    if changed {
        glow_step(bar, true);
        // SAFETY: our own window.
        unsafe { InvalidateRect(bar, null(), 0) };
        crate::preview::pointer_on(match now {
            Some(bevel_core::paint::PointerPart::Task(t)) => Some(t),
            _ => None,
        });
        if matches!(now, Some(bevel_core::paint::PointerPart::ShowDesktop)) && with_app(|app| app.aero_glass() && app.seven_peek).unwrap_or(false) {
            crate::peek::rest(crate::peek::Target::Desktop);
        } else {
            crate::peek::leave(true);
        }
    }
}

/// The running program's button the pointer rests on, for its previews (`preview.rs`): none while
/// the button is held or dragged, or a menu or a Jump List is open (Windows 7 shows none then).
pub fn resting_task() -> Option<usize> {
    // The part under the pointer is a place among the buttons as drawn: the button drawn there,
    // found again among the buttons now (`tasks::shown_target`; an outside review of 2026-12-12,
    // finding 24).
    with_app(|app| match app.pointer {
        Some(bevel_core::paint::PointerPart::Task(t)) if !app.pointer_down && !app.seven_dragging() && app.menus.is_empty() => {
            tasks::shown_target(&app.shown_tasks, &app.groups, t)
        }
        _ => None,
    })
    .flatten()
    .filter(|_| !crate::jump_list::is_open())
}

/// The 7 style's parts lighting up or going out one step on (`started`: the pointer moved to
/// another part, the step starts from now); the timer runs while one moves.
fn glow_step(bar: HWND, started: bool) {
    let moving = with_app(|app| {
        let ms = if started { 0.0 } else { app.glow_at.elapsed().as_secs_f32() * 1000.0 };
        app.glow_at = Instant::now();
        // Aero's only: under Windows 7 Basic a part lights at once, as before Aero came (no frame
        // clock runs for it).
        let aero = app.aero_glass();
        let pointer = app.pointer.filter(|_| aero).map(|p| (p, app.pointer_x));
        if !aero {
            app.glow.clear();
            return false;
        }
        bevel_core::seven_bar::step_glow(&mut app.glow, pointer, ms)
    })
    .unwrap_or(false);
    // SAFETY: our own window and timer (setting it again only restarts its count).
    unsafe {
        if moving {
            crate::frame::start(bar, GLOW);
        } else {
            crate::frame::stop(bar, GLOW);
        }
        if !started {
            InvalidateRect(bar, null(), 0);
        }
    }
}

/// The pointer moved over a running program's button under the 7 style: its light follows it
/// (`Bar::glow`).
fn follow_light(bar: HWND) {
    let moved = with_app(|app| {
        let x = app.pointer_x;
        let under = app.pointer;
        let g = app.glow.iter_mut().find(|g| Some(g.0) == under && matches!(g.0, bevel_core::paint::PointerPart::Task(_)))?;
        (g.2 != x).then(|| g.2 = x)
    })
    .flatten()
    .is_some();
    if moved {
        // SAFETY: our own window.
        unsafe { InvalidateRect(bar, null(), 0) };
    }
}

/// The pointer is over (or left) the Vista orb's rows above the bar (`orb_cap`): the orb is the part
/// under the pointer, as over its part inside the bar.
pub fn orb_pointer(over: bool) {
    let bar = BAR_HWND.load(Ordering::SeqCst) as HWND;
    if bar.is_null() {
        return;
    }
    if over {
        set_pointer(bar, Some(bevel_core::paint::PointerPart::Start));
    } else if with_app(|app| app.pointer == Some(bevel_core::paint::PointerPart::Start)).unwrap_or(false) {
        set_pointer(bar, None);
    }
}

/// The left button went down or up on the part under the pointer (XP and 7): repainted.
fn set_pointer_down(bar: HWND, down: bool) {
    let changed = with_app(|app| {
        let down = down && app.pointer.is_some();
        std::mem::replace(&mut app.pointer_down, down) != down
    })
    .unwrap_or(false);
    if changed {
        // SAFETY: our own window.
        unsafe { InvalidateRect(bar, null(), 0) };
    }
}

/// What a press on Windows 7's bar that is not on a running program's slot does (brief 114).
enum SevenExtra {
    ShowDesktop,
    /// A pinned program that is not running: its shortcut starts.
    Pinned(String),
}

/// Windows 7's Show desktop, or a pinned program's slot, under a point in the bar window.
fn seven_extra_at(x: i32, y: i32) -> Option<SevenExtra> {
    with_app(|app| {
        let layout = app.layout.as_ref()?;
        let (x, y) = (app.bar_scale().old(x), app.bar_scale().old(y));
        if layout.show_desktop.is_some_and(|r| r.contains(x, y)) {
            return Some(SevenExtra::ShowDesktop);
        }
        let k = layout.pinned.iter().position(|r| r.contains(x, y))?;
        app.ql.shortcuts.get(k).map(|s| SevenExtra::Pinned(s.path.display().to_string()))
    })
    .flatten()
}

/// Whether Shift is held now.
fn shift_held() -> bool {
    // SAFETY: a plain query.
    unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::GetKeyState(i32::from(windows_sys::Win32::UI::Input::KeyboardAndMouse::VK_SHIFT)) < 0 }
}

/// The program of Windows 7's slot under a point in the bar window, for its Jump List: a running
/// program (pinned or not) or a pinned one that is not running.
fn jump_program(x: i32, y: i32) -> Option<crate::jump_list::Program> {
    let link_name = |link: &str| {
        let file = std::path::Path::new(link).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        bevel_core::quick_launch::shortcut_tooltip(&file).to_string()
    };
    let links = with_app(|app| app.ql.shortcuts.iter().map(|s| s.path.display().to_string()).collect::<Vec<_>>()).unwrap_or_default();
    if let Some(index) = task_at(x, y) {
        let (key, label, windows, slot, icon) = with_app(|app| {
            let g = app.groups.get(index)?;
            let icon = app.group_style_picture(g, 32).or_else(|| crate::seven_store::picture(&g.key)).or_else(|| app.group_big_icon(g));
            Some((g.key.clone(), g.label.clone(), g.windows.clone(), app.button_rect(index)?, icon))
        })
        .flatten()?;
        let pinned = links.into_iter().find(|l| crate::seven_store::program_of(l).is_some_and(|p| p.eq_ignore_ascii_case(&key)));
        // Read off the bar's thread: whether it is a file, its description (`jump_list::described`).
        let file = std::path::Path::new(&key).is_absolute().then(|| key.clone());
        let name = match &pinned {
            Some(link) => link_name(link),
            None => label,
        };
        let start = pinned.clone().or_else(|| file.clone()).unwrap_or_default();
        return Some(crate::jump_list::Program { name, icon, start, file, pinned, windows, slot });
    }
    let (link, slot) = with_app(|app| {
        let layout = app.layout.as_ref()?;
        let (x, y) = (app.bar_scale().old(x), app.bar_scale().old(y));
        let k = layout.pinned.iter().position(|r| r.w > 0 && r.contains(x, y))?;
        Some((links.get(k)?.clone(), app.on_screen(layout.pinned[k])))
    })
    .flatten()?;
    let icon = crate::seven_store::picture_or_default(&link);
    Some(crate::jump_list::Program { name: link_name(&link), icon, start: link.clone(), file: None, pinned: Some(link), windows: Vec::new(), slot })
}

/// The scroll arrow under a point in the bar window, if the arrows are showing.
fn scroll_arrow_at(x: i32, y: i32) -> Option<ScrollArrow> {
    with_app(|app| {
        let s = app.layout.as_ref()?.scroll?;
        let (x, y) = (app.bar_scale().old(x), app.bar_scale().old(y));
        if s.up.contains(x, y) {
            Some(ScrollArrow::Up)
        } else if s.down.contains(x, y) {
            Some(ScrollArrow::Down)
        } else {
            None
        }
    })
    .flatten()
}

/// Shows the previous or next row of task buttons (the layout keeps it within the rows).
fn scroll_tasks(bar: HWND, arrow: ScrollArrow) {
    with_app(|app| {
        app.task_row = match arrow {
            ScrollArrow::Up => app.task_row.saturating_sub(1),
            ScrollArrow::Down => app.task_row + 1,
        };
    });
    // SAFETY: our own window.
    unsafe { InvalidateRect(bar, null(), 0) };
}

/// Whether a point in the bar window (screen pixels from its corner) is on the Start button.
fn on_start_button(x: i32, y: i32) -> bool {
    with_app(|app| app.layout.as_ref().is_some_and(|l| l.start.contains(app.bar_scale().old(x), app.bar_scale().old(y)))).unwrap_or(false)
}

/// The notification icon under a point in the bar window (screen pixels from its corner).
fn tray_icon_at(x: i32, y: i32) -> Option<tray::Key> {
    with_app(|app| {
        let layout = app.layout.as_ref()?;
        let i = layout.tray_icon_at(app.theme, app.bar_scale().old(x), app.bar_scale().old(y))?;
        app.tray_keys.get(i).copied()
    })
    .flatten()
}

/// Whether a point in the bar window is on Windows 7's hidden-icons arrow (shown only while an
/// icon is hidden: brief 125).
fn on_tray_arrow(x: i32, y: i32) -> bool {
    with_app(|app| {
        let (x, y) = (app.bar_scale().old(x), app.bar_scale().old(y));
        app.layout.as_ref().and_then(|l| l.tray_arrow).is_some_and(|r| r.contains(x, y))
    })
    .unwrap_or(false)
}

/// Whether a point in the bar window is on the notification area (its icons, arrow and clock).
fn on_well(x: i32, y: i32) -> bool {
    with_app(|app| app.layout.as_ref().is_some_and(|l| l.well.contains(app.bar_scale().old(x), app.bar_scale().old(y)))).unwrap_or(false)
}

/// Whether a point in the bar window is on Windows 7's language button.
fn on_language(x: i32, y: i32) -> bool {
    with_app(|app| app.layout.as_ref().and_then(|l| l.language).is_some_and(|r| r.contains(app.bar_scale().old(x), app.bar_scale().old(y))))
        .unwrap_or(false)
}

/// Whether a point in the bar window is on the clock.
fn on_clock(x: i32, y: i32) -> bool {
    with_app(|app| {
        app.layout.as_ref().is_some_and(|l| l.clock.w > 0 && l.clock.contains(app.bar_scale().old(x), app.bar_scale().old(y)))
    })
    .unwrap_or(false)
}

/// The Quick Launch icon under a point in the bar window (screen pixels from its corner), as its
/// place on the band.
fn quick_at(x: i32, y: i32) -> Option<usize> {
    with_app(|app| app.layout.as_ref()?.quick.as_ref()?.button_at(app.bar_scale().old(x), app.bar_scale().old(y))).flatten()
}

/// Whether a point in the bar window is on the Quick Launch band's own part (its lines, grips and
/// gaps), not on one of its icons: the band's menu opens there. Never on XP's band: it is locked
/// as XP shipped, and a right-click beside its buttons opens the taskbar's own menu
/// (`ql-band-menu-locked-at-x102`).
fn on_band(x: i32, y: i32) -> bool {
    with_app(|app| {
        if app.bar_style == theme::BarStyle::Xp {
            return None;
        }
        let band = app.layout.as_ref()?.quick.as_ref()?;
        let (x, y) = (app.bar_scale().old(x), app.bar_scale().old(y));
        Some(band.rect.contains(x, y) && band.button_at(x, y).is_none())
    })
    .flatten()
    .unwrap_or(false)
}

/// The Quick Launch icon under the pointer rises (`None`: none); repainted when that changes.
fn set_quick_hot(bar: HWND, hot: Option<usize>) {
    if with_app(|app| std::mem::replace(&mut app.ql.hot, hot) != hot).unwrap_or(false) {
        // SAFETY: our own window.
        unsafe { InvalidateRect(bar, null(), 0) };
    }
}

/// What part of the Quick Launch band is under a point in the bar window (screen pixels from its
/// corner): an icon, an overflow control (98's arrows, 2000's "»"), the grip before the task buttons.
fn quick_part_at(x: i32, y: i32) -> Option<bevel_core::quick_launch::Part> {
    with_app(|app| app.layout.as_ref()?.quick.as_ref()?.part_at(app.bar_scale().old(x), app.bar_scale().old(y))).flatten()
}

/// The overflow control under the pointer is drawn with its ring (`None`: none); repainted when
/// that changes.
fn set_quick_hot_control(bar: HWND, hot: Option<bevel_core::quick_launch::Control>) {
    if with_app(|app| std::mem::replace(&mut app.ql.hot_control, hot) != hot).unwrap_or(false) {
        // SAFETY: our own window.
        unsafe { InvalidateRect(bar, null(), 0) };
    }
}

/// A press on the Quick Launch band's grip, its arrows or its "»" (brief 70): the grip starts a
/// drag of the band's width (the bar keeps the mouse until the release); an arrow of Windows 98
/// scrolls the icons by one at once and stays pushed in until the release; Windows 2000's "»"
/// opens the list of the icons left out (`list_was_open`: the press closed it, so it only closes).
/// True when the press was the band's.
fn press_quick_part(bar: HWND, x: i32, y: i32, list_was_open: bool) -> bool {
    use bevel_core::quick_launch::{self as ql, Control, Part};
    match quick_part_at(x, y) {
        Some(Part::Grip) => {
            with_app(|app| {
                let shown = app.layout.as_ref().and_then(|l| l.quick.as_ref()).map_or(0, |b| b.width);
                app.ql.sizing.press(app.bar_scale().old(x), shown);
            });
            // SAFETY: our own window; capture lets us follow the pointer off the bar.
            unsafe { SetCapture(bar) };
            // A window holding the mouse gets no WM_SETCURSOR: the drag's pointer is set here.
            bevel_winkit::pointer::show(bevel_core::kit::Pointer::HeaderDivider);
            true
        }
        Some(Part::Control(c @ (Control::Left | Control::Right))) => {
            with_app(|app| {
                let Some(band) = app.layout.as_ref().and_then(|l| l.quick.as_ref()) else {
                    return;
                };
                app.ql.scroll = if c == Control::Left { ql::scroll_left(band.scroll) } else { ql::scroll_right(band.scroll, band.max_scroll) };
                app.ql.pressed_control = Some(c);
            });
            // SAFETY: our own window; capture lets us see the release even off the bar.
            unsafe {
                SetCapture(bar);
                InvalidateRect(bar, null(), 0);
            }
            true
        }
        Some(Part::Control(Control::Chevron)) => {
            if !list_was_open {
                popup::open_quick_list(bar, false);
            }
            // SAFETY: our own window.
            unsafe { InvalidateRect(bar, null(), 0) };
            true
        }
        _ => false,
    }
}

/// The pointer moved to `x` while the band's grip is held: the band's end follows it. True while
/// such a drag lasts.
fn drag_quick_width(bar: HWND, x: i32) -> bool {
    let Some(changed) = with_app(|app| {
        if !app.ql.sizing.dragging() {
            return None;
        }
        let band = app.layout.as_ref().and_then(|l| l.quick.as_ref())?;
        let (min, max) = (band.min_width, band.max_width);
        Some(app.ql.sizing.move_to(app.era, app.bar_scale().old(x), min, max))
    })
    .flatten() else {
        return false;
    };
    bevel_winkit::pointer::show(bevel_core::kit::Pointer::HeaderDivider);
    if changed {
        hide_tip(bar);
        // SAFETY: our own window.
        unsafe { InvalidateRect(bar, null(), 0) };
    }
    true
}

/// A drag of the band's grip ends (the release, or the bar lost the mouse): the band keeps the
/// width reached, and it is remembered (quick-launch.txt) when the drag moved it. True when a
/// drag was going on.
fn end_quick_drag(bar: HWND, why: &str) -> bool {
    let Some(width) = with_app(|app| app.ql.sizing.dragging().then(|| app.ql.sizing.end())).flatten() else {
        return false;
    };
    if let Some(w) = width {
        let saved = quick_launch::save_width(w);
        log(&format!("quick launch: the band's grip was dragged ({why}); its width is now {w}{}", if saved { "" } else { " (not saved)" }));
    }
    // SAFETY: our own window.
    unsafe { InvalidateRect(bar, null(), 0) };
    true
}

/// The pointer for a point in the bar window (screen pixels from its corner): Windows' two-sided
/// arrow over the band's grip, its divider pointer while the grip is dragged (resize.md, 1: the
/// plain left-right arrow while hovering, the split-bar arrow while dragging). `None`: the bar's
/// own arrow.
fn quick_pointer(x: i32, y: i32) -> Option<bevel_core::kit::Pointer> {
    use bevel_core::kit::Pointer;
    if with_app(|app| app.ql.sizing.dragging()).unwrap_or(false) {
        return Some(Pointer::HeaderDivider);
    }
    (quick_part_at(x, y) == Some(bevel_core::quick_launch::Part::Grip)).then_some(Pointer::SizeWE)
}

/// A click on the Quick Launch icon `target` (the one pressed, still under the pointer at the
/// release): what it stands for starts (`quick_launch::start_item`).
fn click_quick(target: &quick_launch::Target) {
    let Some((browser, mail)) = with_app(|app| (app.ql.browser.clone(), app.ql.mail.clone())) else {
        return;
    };
    quick_launch::start_item(target, browser.as_deref(), mail.as_deref());
}

/// The left button came up: the mouse goes back if the bar still has it (a press the bar took it
/// for may have been ended meanwhile; it must never stay with the bar).
fn give_back_mouse(bar: HWND) {
    // SAFETY: plain calls; only our own window's capture is released.
    unsafe {
        if GetCapture() == bar {
            ReleaseCapture();
        }
    }
}

/// An entry of the menu on a Quick Launch icon, carried out on the icon it opened on, and only
/// while that icon is still on the band ("Remembered by what it is, never by where it is"): Open
/// starts it as a click does; Delete takes a built-in icon off the band (remembered in
/// quick-launch.txt) and puts the person's shortcut in the Recycle Bin after the look's own
/// question, as the desktop's Delete does; Properties is Windows' own window for the shortcut.
pub fn quick_item_command(target: &quick_launch::Target, entry: bevel_core::quick_launch::IconEntry) {
    use bevel_core::quick_launch::IconEntry;
    let Some((browser, mail)) = with_app(|app| app.ql.holds(target).then(|| (app.ql.browser.clone(), app.ql.mail.clone()))).flatten() else {
        log("quick launch: a menu's command was refused (its icon is no longer on the band)");
        return;
    };
    match (entry, target) {
        (IconEntry::Open, _) => quick_launch::start_item(target, browser.as_deref(), mail.as_deref()),
        // A built-in icon: the look's question first (its name in it); Yes takes it off the band
        // (quick-launch.txt), No does nothing. Switching Quick Launch off and on brings it back.
        (IconEntry::Delete, quick_launch::Target::Builtin(b)) => {
            let b = *b;
            let Some(name) = with_app(|app| app.band_look().tooltip(b).lines().next().unwrap_or_default().to_string()) else {
                return;
            };
            let question = bevel_core::delete_confirm::Question::RemoveFromBand(name);
            crate::confirm_window::ask_then(
                question,
                false,
                Box::new(move || {
                    let removed = quick_launch::take_off(b);
                    with_app(|app| app.ql.removed = removed);
                    let bar = BAR_HWND.load(Ordering::SeqCst) as HWND;
                    // SAFETY: our own window.
                    unsafe { InvalidateRect(bar, null(), 0) };
                }),
            );
        }
        (IconEntry::Delete, quick_launch::Target::File(path)) => quick_launch::delete_shortcut(path, false),
        (IconEntry::Properties, quick_launch::Target::File(path)) => quick_launch::shortcut_properties(path),
        (IconEntry::Properties, quick_launch::Target::Builtin(_)) => {}
    }
}

/// Switches Quick Launch on or off (Bevel95 Settings, the Toolbars menu, the band's Close) and
/// writes `quick_launch` into settings.txt: only then, so a file that never had the line keeps the
/// look's default.
pub fn set_quick_launch(on: bool) {
    let bar = BAR_HWND.load(Ordering::SeqCst) as HWND;
    let Some(was) = with_app(|app| {
        let was = app.quick_launch_on();
        app.ql.setting = Some(on);
        app.ql.hot = None;
        was
    }) else {
        return;
    };
    save_setting("quick_launch", if on { "yes" } else { "no" });
    if was != on {
        log(if on { "quick launch: switched on" } else { "quick launch: switched off" });
    }
    // Switched off and on again: every built-in icon taken off comes back (the way back after
    // Delete on one of them).
    if on && !was {
        quick_launch::put_back_all();
        with_app(|app| app.ql.removed.clear());
    }
    properties_window::quick_launch_changed(on);
    hide_tip(bar);
    // SAFETY: our own window.
    unsafe { InvalidateRect(bar, null(), 0) };
}

/// What a point in the bar window is on, for tooltips: a notification icon or the clock.
fn hover_at(x: i32, y: i32) -> Option<Hover> {
    use crate::aero_only::SevenTip;
    // Windows 7's own bar tooltips: under Aero; under Basic only the running button's title (the
    // accepted exception), main's tooltips for the rest.
    if let Some(aero) = with_app(|app| (app.bar_style == theme::BarStyle::Seven).then(|| app.aero_glass())).flatten() {
        match crate::aero_only::tooltip(aero, pointer_part_at(x, y)) {
            Some(SevenTip::Start) => return Some(Hover::Start),
            Some(SevenTip::Pinned(k)) => return Some(Hover::Pinned(k)),
            Some(SevenTip::ShowDesktop) => return Some(Hover::ShowDesktop),
            Some(SevenTip::TrayArrow) => return Some(Hover::TrayArrow),
            Some(SevenTip::Running(t)) => return Some(Hover::Task(t)),
            None => {}
        }
    }
    if let Some(key) = tray_icon_at(x, y) {
        return Some(Hover::Tray(key));
    }
    if let Some(i) = quick_at(x, y) {
        return Some(Hover::Quick(i));
    }
    with_app(|app| {
        let layout = app.layout.as_ref()?;
        let (x, y) = (app.bar_scale().old(x), app.bar_scale().old(y));
        if layout.language.is_some_and(|r| r.contains(x, y)) {
            return Some(Hover::Language);
        }
        (layout.clock.w > 0 && layout.clock.contains(x, y)).then_some(Hover::Clock)
    })
    .flatten()
}

/// The pointer's position on the screen.
fn cursor() -> POINT {
    let mut at = POINT::default();
    // SAFETY: a valid out-pointer.
    unsafe { GetCursorPos(&mut at) };
    at
}

/// The pointer is now on `now` (`None`: on neither, or off the bar). An icon's program hears
/// of every move over its icon (programs refresh their tooltip text then) and, for newer ones,
/// of the pointer coming and going. A new target gets its tooltip after the usual pause:
/// Windows' double-click time, a fifth of it if another tooltip was just showing.
fn set_hover(bar: HWND, now: Option<Hover>) {
    let at = cursor();
    let Some((before, showing)) = with_app(|app| (std::mem::replace(&mut app.hover, now), app.tip_showing)) else {
        return;
    };
    // (The speaker is ours: Windows' volume icon hears nothing, or it would open its own panel.)
    let program = |hover: Option<Hover>| match hover {
        Some(Hover::Tray(key)) if !tray::is_volume(key) => Some(key),
        _ => None,
    };
    if let Some(key) = program(now) {
        tray::mouse_move(key, at);
    }
    if before == now {
        return;
    }
    if let Some(key) = program(before) {
        tray::hover(key, false, at);
    }
    if let Some(key) = program(now) {
        tray::hover(key, true, at);
    }
    hide_tip(bar);
    if now.is_some() {
        // SAFETY: a plain query and a timer on our own window.
        unsafe {
            // A pinned program's waits about three times longer (the Windows 7 VM: 1.5 s, Start 0.5 s).
            let pause = GetDoubleClickTime() * if matches!(now, Some(Hover::Pinned(_))) { 3 } else { 1 };
            SetTimer(bar, TIP_SHOW, if showing { pause / 5 } else { pause }, None);
        }
    }
}

/// Takes the tooltip away (and forgets one about to show).
fn hide_tip(bar: HWND) {
    // SAFETY: our own window's timers (harmless if not running).
    unsafe {
        KillTimer(bar, TIP_SHOW);
        KillTimer(bar, TIP_HIDE);
    }
    if with_app(|app| std::mem::replace(&mut app.tip_showing, false)).unwrap_or(false) {
        tip::hide();
    }
}

/// The pointer has rested: the tooltip of what it is on (an icon's text, or for the clock the
/// date), on top of it, for ten double-click times (Windows' default).
fn show_tip(bar: HWND) {
    // SAFETY: our own window's timer.
    unsafe { KillTimer(bar, TIP_SHOW) };
    let Some((target, tool)) = with_app(|app| {
        let target = app.hover?;
        // An icon in the box of hidden icons (brief 125): its cell there, on the screen.
        if let Hover::Tray(key) = target
            && !app.tray_keys.contains(&key)
        {
            return Some((target, crate::tray_box::cell_on_screen(key)?));
        }
        let layout = app.layout.as_ref()?;
        let r = match target {
            Hover::Tray(key) => layout.tray[app.tray_keys.iter().position(|k| *k == key)?],
            // Windows 98's clock tooltip sits 2 rows below the well's top (the reference PC).
            Hover::Clock => Rect::new(layout.clock.x, layout.well.y + 2, layout.clock.w, layout.well.h - 4),
            Hover::Language => layout.language?,
            // An icon cut at the band's edge (98): the part that shows.
            Hover::Quick(i) => layout.quick.as_ref()?.visible_button(i)?,
            // Windows 7's Start button stands 7 rows above the bar (at 100%): its tooltip ends above it.
            Hover::Start => {
                let up = 7 * app.seven_menu_dpi().map_or(4, |d| d.quarters()) / 4;
                Rect::new(layout.start.x, layout.start.y - up, layout.start.w, layout.start.h + up)
            }
            Hover::Pinned(k) => *layout.pinned.get(k)?,
            Hover::ShowDesktop => layout.show_desktop?,
            Hover::TrayArrow => layout.tray_arrow?,
            Hover::Task(t) => *layout.tasks.get(t.checked_sub(layout.first_task)?)?,
        };
        let r = app.bar_scale().rect(r);
        Some((target, Rect::new(app.placed.left + r.x, app.placed.top + r.y, r.w, r.h)))
    })
    .flatten() else {
        return;
    };
    let text = match target {
        // The speaker's tooltip, as Windows 2000 shows it.
        Hover::Tray(key) if tray::is_volume(key) => Some("Volume".to_string()),
        Hover::Tray(NETWORK_KEY) => {
            with_app(|app| bevel_core::status::network_tooltip(app.era, &app.network))
        }
        Hover::Tray(POWER_KEY) => with_app(|app| bevel_core::status::power_tooltip(app.era, &app.power)),
        Hover::Tray(key) => tray::tooltip_of(key),
        Hover::Clock => Some(long_date(with_app(|app| app.clock_offset).unwrap_or(0))),
        // "French (France)", as Windows 7 shows it.
        Hover::Language => Some(crate::language::long_name(crate::language::current())),
        Hover::Quick(i) => with_app(|app| app.ql.tooltip(app.band_look(), i)).flatten(),
        Hover::Start => Some("Start".to_string()),
        Hover::Pinned(k) => with_app(|app| {
            let link = app.ql.shortcuts.get(k)?.path.file_name()?.to_string_lossy().into_owned();
            Some(bevel_core::quick_launch::shortcut_tooltip(&link).to_string())
        })
        .flatten(),
        Hover::ShowDesktop => Some("Show desktop".to_string()),
        Hover::TrayArrow => Some("Show hidden icons".to_string()),
        // The button's label: its window's title (Windows 7 Basic). shortcut: unmeasured under
        // Basic, a stack's label included; upgrade from Basic captures.
        Hover::Task(t) => with_app(|app| app.groups.get(t).map(|g| g.label.clone())).flatten(),
    };
    let Some(text) = text.filter(|t| !t.is_empty()) else {
        return;
    };
    if matches!(target, Hover::Start | Hover::Pinned(_) | Hover::ShowDesktop | Hover::TrayArrow | Hover::Task(_)) {
        tip::show_seven(bar, &text, cursor(), tool, matches!(target, Hover::Pinned(_) | Hover::Task(_)));
    } else if matches!(target, Hover::Quick(_)) {
        tip::show_quick_launch(bar, &text, cursor(), tool);
    } else {
        tip::show(bar, &text, cursor(), tool);
    }
    with_app(|app| app.tip_showing = true);
    // SAFETY: a plain query and a timer on our own window.
    unsafe { SetTimer(bar, TIP_HIDE, GetDoubleClickTime() * 10, None) };
}

/// A mouse button went down on a notification icon: its program hears of it (the speaker is
/// ours). The pointer is not captured (as with RetroBar): a program that opens its menu right
/// away must get the mouse.
fn press_tray(bar: HWND, key: tray::Key, button: tray::Button) {
    hide_tip(bar);
    with_app(|app| app.tray_pressed = Some((key, button)));
    // Under Aero another program's icon held with the left button may be dragged (`tray_drag`,
    // GitHub issue 13); its program hears of the press only at the release. Under Basic, as main:
    // at the press.
    let mut held = false;
    if crate::aero_only::press_heard(aero_now(), button == tray::Button::Left) == crate::aero_only::PressHeard::AtRelease
        && let Some(icon) = tray_on_screen().and_then(|(_, _, row)| row.into_iter().find(|(k, _)| *k == key))
    {
        crate::tray_drag::press(bar, key, bevel_core::seven::tray_drag::Place::Bar, cursor(), icon.1);
        held = true;
    }
    if !tray::is_volume(key) && !held {
        tray::mouse_down(key, button, cursor());
    }
}

/// A press on a notification icon whose release never came (the pointer was let go off the
/// bar, which has no mouse capture then) must not take the next release, say a task button's.
fn forget_tray_press() {
    with_app(|app| app.tray_pressed = None);
}

/// A mouse button came up on the bar: if it went down on a notification icon and the pointer
/// is still on that icon, the icon's program hears of it (the speaker opens ours). True if it
/// was such a press.
fn release_tray(bar: HWND, button: tray::Button, x: i32, y: i32) -> bool {
    let Some((key, _)) = with_app(|app| app.tray_pressed.take_if(|p| p.1 == button)).flatten() else {
        return false;
    };
    // Windows 7 Basic, as before Aero came: another program's icon dragged from the bar onto the
    // arrow goes into the box (GitHub issue 13, Windows 7's own way): kept as unticking it in 7's
    // list keeps it (the look's rule, so not hidden in the other looks); its program hears no
    // release. (Under Aero `tray_drag` has the drag.)
    let basic = with_app(|app| app.bar_style == theme::BarStyle::Seven && !app.aero_glass()).unwrap_or(false);
    if basic && button == tray::Button::Left && key != NETWORK_KEY && key != POWER_KEY && on_tray_arrow(x, y) {
        if crate::tray_choice::set_for_key(key, bevel_core::tray_choice::Rule::Seven.choice_for(false)) {
            log("notification area: an icon was dragged into the box");
        }
        return true;
    }
    if tray_icon_at(x, y) == Some(key) {
        if tray::is_volume(key) {
            speaker_click(bar, button);
        } else if key == NETWORK_KEY || key == POWER_KEY {
            status_click(bar, key, button);
        } else {
            if crate::tray_drag::take_held(key) {
                tray::mouse_down(key, button, cursor());
            }
            tray::mouse_up(key, button, cursor());
        }
    }
    true
}

/// The speaker, clicked: as in Windows 95 to 2000, a click opens the volume control, a
/// double-click Windows' volume mixer, a right-click the speaker's menu. Windows' own taskbar
/// waited a double-click time before opening the volume control (to tell a click from a
/// double-click); ours opens it at once and leaves it for the mixer if a second click follows.
/// Windows 11's own panel for its volume icon is not opened.
/// The named fallback for a real tray component that died at once:
/// posts back to the bar so the recreated panel opens on its thread.
fn tray_fallback(code: usize) -> impl FnOnce() + Send + 'static {
    move || {
        let bar = BAR_HWND.load(Ordering::SeqCst) as HWND;
        if !bar.is_null() {
            // SAFETY: a plain post to our own bar window.
            unsafe {
                windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(
                    bar,
                    WM_TRAY_FALLBACK.id(),
                    code,
                    0,
                )
            };
        }
    }
}

fn speaker_click(bar: HWND, button: tray::Button) {
    match button {
        tray::Button::Left => {
            // XP/Vista/7: the era's own SndVol/sndvol32 from the ISO
            // (Athrio, 2026-12-23), recreated only as named fallback.
            let style = with_app(|app| app.bar_style);
            if speaker_double_click() {
                volume_popup::close(false);
                crate::seven_network::close(false);
                if let Some(style) = style
                    && crate::real_tray::open(
                        style,
                        crate::real_tray::Component::Volume,
                        true,
                        tray_fallback(0),
                    )
                {
                    return;
                }
                volume_popup::open_mixer();
            } else {
                with_app(|app| app.speaker_clicked = Some(press_time()));
                if let Some(style) = style
                    && crate::real_tray::open(
                        style,
                        crate::real_tray::Component::Volume,
                        false,
                        tray_fallback(0),
                    )
                {
                    return;
                }
                volume_popup::open(bar, cursor());
            }
        }
        tray::Button::Right => {
            let at = cursor();
            popup::open_speaker_menu(bar, at.x, at.y);
        }
        tray::Button::Middle => {}
    }
}

/// Bevel95's own network or battery icon, clicked. Network: a click opens Windows 11's own list
/// of Wi-Fi networks (the one its taskbar opens: where a phone's hotspot shows up; under the 7
/// style Windows 7's flyout instead, and Windows' list on Shift+click), a
/// double-click its network status (Status, as in 95 to 2000). Battery: a double-click opens
/// Windows' battery settings (the Power Meter's place). A right-click gives each its menu.
fn status_click(bar: HWND, key: tray::Key, button: tray::Button) {
    let at = cursor();
    match button {
        tray::Button::Left => {
            let now = press_time();
            let double = with_app(|app| {
                let last = app.status_clicked.take();
                let double = last.is_some_and(|(k, when)| k == key && within_double_click(when, now));
                if !double {
                    app.status_clicked = Some((key, now));
                }
                double
            })
            .unwrap_or(false);
            match (key == NETWORK_KEY, double) {
                // Under Aero, Windows 7's network flyout; Shift+click always Windows' own list.
                // Windows 7 Basic and the other looks as main: Windows' own list.
                (true, false) => {
                    // XP/Vista/7: the era's own network component from
                    // the ISO (van.dll / ncpa.cpl); Shift+click is the
                    // named escape to Windows' own list. Recreated
                    // panel only as named fallback, never Windows 11
                    // by default.
                    if shift_held() {
                        window_list::launch(status::WIFI_LIST);
                    } else if with_app(|app| app.bar_style).is_some_and(|style| {
                        crate::real_tray::open(
                            style,
                            crate::real_tray::Component::Network,
                            false,
                            tray_fallback(1),
                        )
                    }) {
                    } else if !crate::era_flyout::open(bar, crate::era_flyout::Kind::Network) {
                        window_list::launch(status::WIFI_LIST);
                    }
                }
                (true, true) => {
                    if with_app(|app| app.bar_style).is_some_and(|style| {
                        crate::real_tray::open(
                            style,
                            crate::real_tray::Component::Network,
                            true,
                            tray_fallback(1),
                        )
                    }) {
                    } else if !crate::era_flyout::open(bar, crate::era_flyout::Kind::Network) {
                        window_list::launch(status::NETWORK_STATUS);
                    }
                }
                // Battery (XP/Vista/7): the era's own powercfg.cpl from
                // the ISO; recreated panel only as named fallback.
                (false, _) => {
                    if with_app(|app| app.bar_style).is_some_and(|style| {
                        crate::real_tray::open(
                            style,
                            crate::real_tray::Component::Battery,
                            double,
                            tray_fallback(2),
                        )
                    }) {
                    } else if !crate::era_flyout::open(bar, crate::era_flyout::Kind::Battery) && double {
                        window_list::launch(status::POWER_METER);
                    }
                }
            }
        }
        tray::Button::Right => popup::open_status_menu(bar, key == NETWORK_KEY, at.x, at.y),
        tray::Button::Middle => {}
    }
}

/// A mouse button went down on the bar: if one of Windows' own flyouts is in front (the Wi-Fi
/// list the network icon opens, quick settings, the notification center), the bar takes the
/// front for a moment, so Windows closes the flyout as it does when its taskbar is clicked
/// (ours never takes the front by itself, so the flyout stayed, and Windows refused to bring
/// any window forward meanwhile). Returns which flyout was in front, if one was.
pub fn close_flyout(bar: HWND) -> Option<Flyout> {
    let front = window_list::foreground();
    if front.is_null() {
        return None;
    }
    let kind = flyout::flyout(&window_list::class_name(front), &window_list::program_path(front))?;
    let how = crate::util::bring_forward(bar);
    let closed = window_list::foreground() != front;
    static TIMES: AtomicU32 = AtomicU32::new(0);
    let n = TIMES.fetch_add(1, Ordering::Relaxed) + 1;
    if !closed || n <= 3 || n.is_multiple_of(100) {
        log(&format!(
            "a press on the bar found Windows' {kind:?} flyout in front: {} ({how:?}, time {n})",
            if closed { "it lost the front" } else { "it is STILL in front" }
        ));
    }
    Some(kind)
}

/// Whether this click on the speaker comes within Windows' double-click time of the one that
/// opened the volume control (then the two make a double-click). Either way the next click
/// starts afresh.
fn speaker_double_click() -> bool {
    let now = press_time();
    with_app(|app| app.speaker_clicked.take().is_some_and(|at| within_double_click(at, now))).unwrap_or(false)
}

/// When the mouse message being handled happened (Windows' message time, as the desktop and the
/// kit windows tell double-clicks), not when the bar got to it: a bar held up (a slow Explorer, a
/// program being started) still tells a double-click from two clicks (brief 90). A press read
/// late is counted in the log.
fn press_time() -> u32 {
    // SAFETY: plain queries.
    let (at, now) = unsafe { (windows_sys::Win32::UI::WindowsAndMessaging::GetMessageTime() as u32, windows_sys::Win32::System::SystemInformation::GetTickCount()) };
    let late = now.wrapping_sub(at);
    if late > 250 && late < 60_000 {
        static LATE: AtomicU32 = AtomicU32::new(0);
        bevel_winkit::log::counted(&LATE, &format!("bar: a click was read {late} ms after it happened; told by its own time"));
    }
    at
}

/// Two clicks at message times `earlier` and `now` are a double-click (Windows' double-click time).
fn within_double_click(earlier: u32, now: u32) -> bool {
    // SAFETY: a plain query.
    now.wrapping_sub(earlier) <= unsafe { GetDoubleClickTime() }
}

/// Asks for a WM_MOUSELEAVE when the pointer leaves the bar (once per visit).
fn arm_leave(bar: HWND) {
    if with_app(|app| !std::mem::replace(&mut app.tracking, true)).unwrap_or(false) {
        let mut track =
            TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: bar, dwHoverTime: 0 };
        // SAFETY: a correctly sized struct for our own window.
        unsafe { TrackMouseEvent(&mut track) };
    }
}

/// Carries out an entry of Windows XP's Start menu that has no submenu (brief 112): each goes where
/// the classic Start menu's matching entry goes; the folders open in Windows' own Explorer (XP's
/// bar style has no folder windows of Bevel95's); Search is Quick Search; Log Off and Turn Off
/// Computer open the 2000 look's Log Off and Shut Down windows (PROVISIONAL).
pub fn xp_start_action(item: bevel_core::xp_start::Item) {
    use bevel_core::xp_start::{Item, Right};
    if let Some(place) = xp_start_place(item) {
        window_list::launch(&place);
        return;
    }
    match item {
        Item::Right(Right::Search) => open_find(),
        Item::Right(Right::Run) => dialogs::open(DialogKind::Run),
        Item::LogOff => dialogs::open(DialogKind::LogOff),
        Item::TurnOff => dialogs::open(DialogKind::ShutDown),
        // Places (`xp_start_place`), cascades and programs: opened or started by the menu itself.
        _ => {}
    }
}

/// The place an entry of Windows 7's Start menu opens (brief 114): as the XP menu's matching
/// entry; the user's name their profile folder; Default Programs Windows' own default apps page.
/// `None`: the search box, Shut down, a cascade or a program.
pub fn seven_start_place(item: bevel_core::seven_start::Item) -> Option<String> {
    use bevel_core::seven_start::{Item, Right};
    use bevel_core::xp_start::{Item as XpItem, Right as XpRight};
    let xp = |r: XpRight| xp_start_place(XpItem::Right(r));
    match item {
        Item::User => Some(bevel_winkit::shell::profile_folder().map_or("shell:Profile".into(), |p| p.display().to_string())),
        Item::Right(Right::Documents) => xp(XpRight::MyDocuments),
        Item::Right(Right::Pictures) => xp(XpRight::MyPictures),
        Item::Right(Right::Music) => xp(XpRight::MyMusic),
        Item::Right(Right::Computer) => xp(XpRight::MyComputer),
        Item::Right(Right::ControlPanel) => xp(XpRight::ControlPanel),
        Item::Right(Right::Devices) => xp(XpRight::Printers),
        Item::Right(Right::DefaultPrograms) => Some("ms-settings:defaultapps".into()),
        Item::Right(Right::Help) => xp(XpRight::Help),
        // Vista's own entries (2026-12-09): Windows' own windows for them. Recent Items opens
        // Windows' recent items folder (Vista's fold-out is not built), Network Windows' network
        // folder, Connect To Windows' list of networks. (Games is not listed: no such place today.)
        Item::Right(Right::RecentItems) => Some("shell:Recent".into()),
        Item::Right(Right::Network) => Some("shell:NetworkPlacesFolder".into()),
        Item::Right(Right::ConnectTo) => Some("ms-availablenetworks:".into()),
        _ => None,
    }
}

/// XP folder windows: the folder an entry of XP's Start menu opens in Bevel95's own XP folder window
/// (My Computer, My Documents, My Pictures, My Music), unless `xp_folders = windows`; `None`:
/// the entry opens as `xp_start_place` says.
pub fn xp_own_folder(item: bevel_core::xp_start::Item) -> Option<String> {
    use bevel_core::xp_start::{Item, Right};
    use windows_sys::Win32::UI::Shell::{FOLDERID_Music, FOLDERID_Pictures};
    if !start_menu::xp_own_folders() {
        return None;
    }
    // Never read on the bar's thread (an offline network folder would hold the bar: the review of
    // 2026-11-30, finding 10): the folder program reads the place off its windows' threads and
    // shows a place it cannot read as it shows any other.
    let dir = |p: Option<std::path::PathBuf>| p.map(|p| p.display().to_string());
    match item {
        Item::Right(Right::MyComputer) => Some("::my-computer".into()),
        Item::Right(Right::MyDocuments) => dir(start_menu::documents_folder()),
        Item::Right(Right::MyPictures) => dir(start_menu::known_folder(&FOLDERID_Pictures)),
        Item::Right(Right::MyMusic) => dir(start_menu::known_folder(&FOLDERID_Music)),
        _ => None,
    }
}

/// Vista's/7's Start menu places in our own Explorer (never
/// Windows 11's): Computer, Documents, Pictures, Music, the
/// profile folder, Recent Items and Network.
pub fn seven_own_folder(item: bevel_core::seven_start::Item) -> Option<String> {
    use bevel_core::seven_start::{Item, Right};
    use windows_sys::Win32::UI::Shell::{FOLDERID_Music, FOLDERID_Pictures, FOLDERID_Recent};
    let dir = |p: Option<std::path::PathBuf>| p.map(|p| p.display().to_string());
    match item {
        Item::Right(Right::Computer) => Some("::my-computer".into()),
        Item::Right(Right::Documents) => dir(start_menu::documents_folder()),
        Item::Right(Right::Pictures) => dir(start_menu::known_folder(&FOLDERID_Pictures)),
        Item::Right(Right::Music) => dir(start_menu::known_folder(&FOLDERID_Music)),
        Item::Right(Right::RecentItems) => dir(start_menu::known_folder(&FOLDERID_Recent)),
        Item::User => dir(bevel_winkit::shell::profile_folder()),
        _ => None,
    }
}

/// Whether Windows key + E is Bevel95's (2026-12-09): the setting says classic and the look has
/// Bevel95's own folder windows (the classic looks; XP with `xp_folders = own`; never 7 or Vista).
pub fn explore_is_ours(win_e: WinE, style: bevel_core::theme::BarStyle, xp_own: bool) -> bool {
    // Vista and 7: always our Explorer (never Windows 11's).
    style.is_seven_like()
        || (win_e == WinE::Classic && bevel_core::folder::shortcut::own_folder_windows(style, xp_own))
}

/// Windows key + E was taken by the keyboard hook (`keys::WM_EXPLORE`): Bevel95's own Windows
/// Explorer on My Computer (`folders.exe --explore ::my-computer`, with the copy's flag), started as
/// the bar starts its other folder windows. If the folder program cannot start, Windows' own File
/// Explorer opens on This PC instead (the E was taken, so something must open).
fn explore_my_computer() {
    // Vista/7: the real Explorer from the person's ISO (Athrio,
    // 2026-12-22), never Windows 11's; recreated only as fallback.
    let style = with_app(|app| app.bar_style);
    if let Some(style) = style
        && crate::real_explorer::open(style, "::my-computer")
    {
        return log("Win+E: the real Explorer of the era, from the extracted ISO");
    }
    if let Some(exe) = start_menu::companion_program("folders.exe") {
        let mut c = std::process::Command::new(&exe);
        c.arg("--explore").arg("::my-computer");
        match c.args(bevel_winkit::log::flag_for(&exe)).spawn() {
            Ok(child) => {
                // The folder program may bring its window forward (as the Help viewer's start and a
                // notification icon's click hand it on): the bar got no input of its own here, so
                // this holds when Windows lets the bar hand the right on; else the folder program
                // comes forward with its input joined, as it does at every start.
                // SAFETY: a plain call naming the child just started.
                if unsafe { windows_sys::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(child.id()) } == 0 {
                    static REFUSED: AtomicU32 = AtomicU32::new(0);
                    bevel_winkit::log::counted(&REFUSED, "Win+E: Windows did not let the bar hand the front to the folder program; it comes forward by itself");
                }
                return log("Win+E: Bevel95's Windows Explorer on My Computer");
            }
            Err(e) => log(&format!("Win+E: could not start the folder windows ({e}); Windows' File Explorer opens")),
        }
    } else {
        log("Win+E: the folder program is not there; Windows' File Explorer opens");
    }
    window_list::launch("shell:MyComputerFolder");
}

/// Windows Explorer under XP's style: My Documents with the Folders tree, in Bevel95's XP folder
/// window (`folders.exe --explore`), or Windows' own Explorer with `xp_folders = windows` (or when
/// the folder program cannot start). Nothing is read on the bar's thread.
pub fn xp_explorer() {
    let docs = start_menu::documents_folder().map(|d| d.display().to_string());
    if start_menu::xp_own_folders()
        && let Some(exe) = start_menu::companion_program("folders.exe")
    {
        let mut c = std::process::Command::new(&exe);
        if let Some(d) = &docs {
            c.arg("--explore").arg(d);
        }
        match c.args(bevel_winkit::log::flag_for(&exe)).spawn() {
            Ok(_) => return log("Windows Explorer (XP): Bevel95's folder window"),
            Err(e) => log(&format!("Windows Explorer (XP): could not start the folder windows ({e}); Windows' Explorer opens")),
        }
    }
    // Windows' own Explorer, by its whole path, on My Documents with its folder pane.
    // (System32's parent is the Windows folder, where explorer.exe is)
    let system = std::path::PathBuf::from(bevel_winkit::shell::system_program("explorer.exe"));
    let explorer = system.parent().and_then(|s| s.parent()).map_or_else(|| std::path::PathBuf::from("C:\\Windows\\explorer.exe"), |w| w.join("explorer.exe"));
    let mut c = std::process::Command::new(&explorer);
    if let Some(d) = &docs {
        c.arg(format!("/e,{d}"));
    }
    if let Err(e) = c.spawn() {
        log(&format!("Windows Explorer (XP): Windows' Explorer did not start ({e})"));
    }
}

/// Carries out an entry of Windows 7's Start menu that is no place (brief 114): the search box
/// opens Quick Search (PROVISIONAL: 7 searched in place); Shut down and its arrow the 2000 look's
/// Shut Down window (PROVISIONAL).
pub fn seven_start_action(item: bevel_core::seven_start::Item) {
    use bevel_core::seven_start::Item;
    match item {
        // (Vista's right-column Search too: XP's Search is Quick Search as well)
        Item::Search | Item::Right(bevel_core::seven_start::Right::Search) => open_find(),
        // Vista's power button: what 7's Shut down does; its lock button is the
        // system's real lock ("Lock (Windows)"), as Vista's own was — the era's
        // lock screen is the power menu's separate shortcut.
        Item::ShutDown => dialogs::open(DialogKind::ShutDown),
        Item::Lock => dialogs::lock_windows(),
        _ => {}
    }
}

/// Vista's Start menu took a typed character (2026-12-09): the search box's job, Quick Search
/// opens with it typed (the 7 style's search box opens Quick Search too).
pub fn open_find_typed(ch: char) {
    open_find();
    crate::find_window::type_char(ch);
}

/// The place an entry of XP's Start menu opens (a folder, Windows' own window, the Help page):
/// started by the menu as the classic entries' folders are, while its vanished window still
/// holds the focus, so the new window may come to the front (the review of brief 112,
/// finding 8). `None`: a dialog, Quick Search, a cascade or a program.
pub fn xp_start_place(item: bevel_core::xp_start::Item) -> Option<String> {
    use bevel_core::xp_start::{Item, Right};
    Some(match item {
        Item::Right(Right::MyDocuments) => match start_menu::documents_folder() {
            Some(dir) => dir.display().to_string(),
            None => "shell:Personal".into(),
        },
        Item::Right(Right::MyPictures) => "shell:My Pictures".into(),
        Item::Right(Right::MyMusic) => "shell:My Music".into(),
        Item::Right(Right::MyComputer) => "shell:MyComputerFolder".into(),
        Item::Right(Right::ControlPanel) => "shell:ControlPanelFolder".into(),
        Item::Right(Right::Printers) => "shell:PrintersFolder".into(),
        Item::Right(Right::Help) => "https://support.microsoft.com/windows".into(),
        _ => return None,
    })
}

/// Carries out a Start menu entry that has no submenu.
fn start_action(index: usize) {
    let (era, opts) = with_app(|app| (app.era, app.start_options)).unwrap_or_default();
    match start::entry_at(era, opts, index) {
        Some(StartEntry::Help) => window_list::launch("https://support.microsoft.com/windows"),
        Some(StartEntry::WindowsUpdate) => window_list::launch("ms-settings:windowsupdate"),
        Some(StartEntry::Run) => dialogs::open(DialogKind::Run),
        Some(StartEntry::ShutDown) => dialogs::open(DialogKind::ShutDown),
        Some(StartEntry::LogOff) => dialogs::open(DialogKind::LogOff),
        _ => {}
    }
}

/// The window in front at a press on the bar, as a task button's click is to see it
/// (`tasks::front_seen`), and the one Windows has in front. Read first of all at the press, before
/// Quick Search, a flyout, a menu or the volume control is closed (the review of brief 90, R1).
/// The press's desktop mark is used up.
fn front_at_press() -> (Option<u64>, Option<u64>) {
    let front = window_list::active_window() as u64;
    let front = (front != 0).then_some(front);
    // One of the bar's own windows that has no button: a menu, the volume control, Quick Search.
    let own = front.is_some_and(|w| window_list::is_own(w as HWND));
    let seen = with_app(|app| {
        let own_in_front = own && !app.windows.iter().any(|w| Some(w.id) == front);
        tasks::front_seen(front, app.left_for_desktop.take(), own_in_front)
    })
    .flatten();
    (seen, front)
}

/// A click on a task button: one window comes to the front (or is minimized if it already
/// is); several windows get a list to pick from (`tasks::click` decides).
fn click_task(bar: HWND, index: usize, seen: Option<(Option<u64>, Option<u64>)>) {
    let Some((windows, list_was_open)) = with_app(|app| {
        let list_was_open = std::mem::take(&mut app.pressed_closed_list);
        app.groups.get(index).map(|g| (g.windows.clone(), list_was_open))
    })
    .flatten() else {
        return;
    };
    // The window in front as the press saw it (`tasks::front_seen`: not the tick's, which can be
    // 100 ms old, nor the release's, after a menu the press closed had handed the front on), handed
    // over by the release (`seen`); read now only without a press (a click made otherwise). Outside
    // the app state: whether the button's one window is minimized.
    let (front, raw) = seen.unwrap_or_else(|| {
        let front = window_list::active_window();
        let front = (!front.is_null()).then_some(front as u64);
        (front, front)
    });
    let minimized = matches!(windows.as_slice(), [only] if window_list::is_minimized(*only as HWND));
    match tasks::click(&windows, ClickState { front, minimized, list_was_open }) {
        Click::Nothing => {}
        Click::Minimize(id) => window_list::minimize(id as HWND),
        Click::Activate(id) => {
            // Brought forward though Windows had it in front at the press: the desktop was the
            // last thing pressed, and Windows had not let the desktop come forward (brief 90).
            if raw == Some(id) && front != raw {
                static INSTEAD: AtomicU32 = AtomicU32::new(0);
                bevel_winkit::log::counted(
                    &INSTEAD,
                    "task buttons: a click brought its window forward though it was in front: the desktop was the last thing pressed",
                );
            }
            window_list::activate(id as HWND);
            with_app(|app| app.activated = Some((id, Instant::now())));
        }
        // Aero shows the stack's previews (`preview.rs`), Windows 7 Basic and the classic looks the list.
        Click::OpenList => {
            if !crate::preview::show(index) {
                popup::open_window_list(bar, index);
            }
        }
    }
}

/// How long after a click's activate its window must be in front (and not minimized), or the
/// log says it was not (`check_activated`).
const ACTIVATE_CHECK: Duration = Duration::from_millis(500);

/// On the tick: a window a click on its button (or in its button's list) brought forward that
/// is still not in front half a second later is logged, with its class and program file but
/// no title, so a button that "does nothing" leaves evidence.
fn check_activated() {
    let Some((id, _)) =
        with_app(|app| app.activated.take_if(|(_, at)| at.elapsed() >= ACTIVATE_CHECK)).flatten()
    else {
        return;
    };
    let hwnd = id as HWND;
    if !window_list::exists(hwnd) {
        return;
    }
    let front = window_list::active_window();
    let minimized = window_list::is_minimized(hwnd);
    if front != hwnd || minimized {
        let exe = window_list::program_path(hwnd);
        let exe = exe.rsplit(['\\', '/']).next().unwrap_or("");
        log(&format!(
            "a click's window is not in front {} ms later: {}, program {exe}{}; in front: {}",
            ACTIVATE_CHECK.as_millis(),
            window_list::kind_of(hwnd),
            if minimized { ", still minimized" } else { "" },
            window_list::kind_of(front),
        ));
    }
}

/// The buttons built again from the windows as last read (after their order changed).
fn regroup(app: &mut App) {
    app.groups = app.task_list.update(&app.windows, app.active);
}

/// Windows' drag threshold (SM_CXDRAG, 4 at 96 DPI) in the bar's screen pixels: scaled like
/// everything the bar draws.
fn drag_threshold(scale: Scale) -> i32 {
    // SAFETY: a plain query.
    let at_96 = unsafe { GetSystemMetricsForDpi(SM_CXDRAG, 96) };
    scale.len(at_96.max(1))
}

/// The pointer moved to `x` (bar pixels) while a task button is held down: past Windows' drag
/// threshold the press becomes a drag. The button then follows the pointer within the row
/// shown, and takes the place its middle is over (`tasks::drag_step`); the neighbours slide out
/// of its way as the bar paints (`tasks::Motion`, on the MOTION timer).
fn drag_move(bar: HWND, x: i32) {
    // Windows 7's slots: dragged under Aero only (Basic, as before Aero came: no dragging of them).
    if with_app(|app| app.bar_style == theme::BarStyle::Seven).unwrap_or(false) {
        if crate::aero_only::slots_dragged(aero_now()) {
            seven_drag_move(bar, x);
        }
        return;
    }
    let Some(started) = with_app(|app| {
        let threshold = drag_threshold(app.bar_scale());
        let press = app.press.as_mut()?;
        let started = press.moved(x, threshold);
        if !press.dragging {
            return None;
        }
        let grab = press.grab;
        app.drag_x = x;
        if started {
            app.drag_from = app.pressed;
            app.motion.slide_ms = tasks::SLIDE_MS;
            // From now on Esc is the drag's (an atomic switch: nothing waits here).
            keys::set_dragging(true);
        }
        app.pressed_inside = true;
        let at = app.pressed?;
        let layout = app.layout.as_ref()?;
        let first = layout.first_task;
        let row: Vec<(i32, i32)> = layout.tasks.iter().map(|r| (r.x, r.w)).collect();
        let place = at.checked_sub(first).filter(|&p| p < row.len())?;
        let (to, _) = tasks::drag_step(&row, place, grab, app.bar_scale().old(x))?;
        if to != place {
            let groups = std::mem::take(&mut app.groups);
            app.task_list.move_button(&groups, at, first + to);
            app.pressed = Some(first + to);
            regroup(app);
        }
        Some(started)
    })
    .flatten() else {
        return;
    };
    if started {
        start_motion(bar);
    }
    // The dragged button is drawn where the pointer is now.
    invalidate_tasks(bar);
}

/// A slot of Windows 7's bar held down with the left button (`App::seven_drag`).
struct SevenDrag {
    /// Who the slot is (`App::seven_ids`).
    id: String,
    /// Where the press was (bar window pixels).
    start_x: i32,
    /// Once dragged: the point of the slot under the pointer, from its left (bar pixels).
    grab: Option<i32>,
    /// The order when the press began (Esc, the mouse lost).
    saved: Vec<String>,
}

/// How far the pointer goes sideways before a held slot of Windows 7's bar is dragged, at 100%
/// (more than it: measured 12 pixels at 150% on Windows 7, 2026-12-08; scaled like the bar).
const SEVEN_DRAG_THRESHOLD: i32 = 8;

/// Windows 7's slots shown in `l`, left to right: each one's place and who it is (a pinned
/// shortcut's file, else the program file of a running program not pinned).
fn seven_row(app: &App, l: &BarLayout) -> Vec<(Rect, String)> {
    let mut row: Vec<(Rect, String)> = l.pinned.iter().zip(&app.ql.shortcuts).map(|(r, s)| (*r, s.path.display().to_string())).collect();
    let running: Vec<(Rect, String)> =
        l.tasks.iter().zip(&app.groups).filter(|(r, _)| !row.iter().any(|(p, _)| p == *r)).map(|(r, g)| (*r, g.key.clone())).collect();
    row.extend(running);
    row.retain(|(r, _)| r.w > 0);
    row.sort_by_key(|(r, _)| r.x);
    row
}

/// How far right a dragged slot of Windows 7's bar goes (its right edge, bar pixels): to the
/// band's end, where a last slot of a full band would end, past the slots there are (measured
/// on Windows 7 at 150%, 2026-12-10). The pointer further right, or off the bar, it stays there.
fn seven_drag_end(l: &BarLayout) -> i32 {
    let band_end = l.scroll.as_ref().map(|s| s.up.x).or(l.language.map(|r| r.x)).unwrap_or(l.well.x);
    band_end - 1 - bevel_core::seven::SLOT_GAP
}

/// The pointer moved to `x` (bar window pixels) with a slot of Windows 7's bar held: past Windows
/// 7's threshold the slot follows the pointer from where it is (it does not jump to keep the
/// pressed point under the pointer), and takes the place its middle is over
/// (`tasks::drag_step`): a pinned program and a running one alike, anywhere among the others. The
/// others slide out of its way (`tasks::Motion`, in Windows 7's time). Measured on Windows 7 at
/// 150%, 2026-12-08.
fn seven_drag_move(bar: HWND, x: i32) {
    let started = with_app(|app| {
        app.seven_drag.as_ref()?;
        let row = seven_row(app, app.layout.as_ref()?);
        let end = seven_drag_end(app.layout.as_ref()?);
        let threshold = app.scale.len(SEVEN_DRAG_THRESHOLD);
        let ox = app.bar_scale().old(x);
        let d = app.seven_drag.as_mut()?;
        let at = row.iter().position(|(_, id)| *id == d.id)?;
        let started = d.grab.is_none();
        if started {
            if (x - d.start_x).abs() <= threshold {
                return None;
            }
            d.grab = Some(ox - row[at].0.x);
            // From now on Esc is the drag's.
            keys::set_dragging(true);
            app.motion.slide_ms = tasks::SEVEN_SLIDE_MS;
        }
        app.drag_x = x;
        let places: Vec<(i32, i32)> = row.iter().map(|(r, _)| (r.x, r.w)).collect();
        let (to, _) = tasks::drag_step_to(&places, at, d.grab?, ox, end)?;
        if to != at {
            let ids = &mut app.seven_ids;
            let (from, target) = (ids.iter().position(|i| *i == d.id)?, ids.iter().position(|i| *i == row[to].1)?);
            let id = ids.remove(from);
            ids.insert(target, id);
            app.seven_order = app.seven_ids.clone();
        }
        Some(started)
    })
    .flatten();
    let Some(started) = started else {
        return;
    };
    if started {
        start_motion(bar);
    }
    // SAFETY: our own window.
    unsafe { InvalidateRect(bar, null(), 0) };
}

/// A drag of Windows 7's slots ends without a drop (Esc, the mouse lost): the slots go back where
/// they were. Returns whether a slot was dragged.
fn end_seven_drag(bar: HWND) -> bool {
    let dragged = with_app(|app| match app.seven_drag.take() {
        Some(d) if d.grab.is_some() => {
            app.seven_order = d.saved.clone();
            app.seven_ids = d.saved;
            true
        }
        _ => false,
    })
    .unwrap_or(false);
    if dragged {
        keys::set_dragging(false);
        // SAFETY: our own window.
        unsafe { InvalidateRect(bar, null(), 0) };
    }
    dragged
}

/// The file that keeps the order of Windows 7's slots the person dragged them into
/// (`App::seven_order`), one a line (the log never names them).
fn seven_order_file() -> std::path::PathBuf {
    data_dir().join("seven-order.txt")
}

fn save_seven_order() {
    let Some(order) = with_app(|app| app.seven_order.clone()) else {
        return;
    };
    let text: String = order.iter().map(|id| format!("{id}
")).collect();
    if let Err(e) = state_file::save(&seven_order_file(), &text)
        && !state_file::is_read_only(&e)
    {
        log(&format!("could not save the order of Windows 7's slots: {e}"));
    }
}

fn load_seven_order() -> Vec<String> {
    let text = state_file::load(&seven_order_file()).text();
    text.map(|t| t.lines().filter(|l| !l.is_empty()).map(String::from).collect()).unwrap_or_default()
}

/// Starts the MOTION timer (a drag began), unless it runs already.
fn start_motion(bar: HWND) {
    let begins = with_app(|app| {
        let begins = app.motion_on.is_none();
        if begins {
            app.motion_on = Some((Instant::now(), 0, 0));
        }
        begins
    });
    if begins.unwrap_or(false) {
        crate::frame::start(bar, MOTION);
    }
}

/// On the MOTION timer: the task buttons are painted again while a drag lasts or one of them
/// slides; once everything is at rest the timer stops and the last frame is painted at the
/// buttons' places.
fn motion_step(bar: HWND) {
    let at_rest = with_app(|app| {
        let dragging = app.press.as_ref().is_some_and(|p| p.dragging) || app.seven_dragging();
        let now = app.epoch.elapsed().as_millis() as u64;
        if let Some((_, _, steps)) = app.motion_on.as_mut() {
            *steps += 1;
        }
        if dragging || app.motion.sliding(now) {
            return None;
        }
        app.motion.clear();
        app.motion_on.take()
    })
    .flatten();
    if let Some((since, frames, steps)) = at_rest {
        crate::frame::stop(bar, MOTION);
        log(&format!(
            "task buttons: a drag and its slides painted {frames} frames in {} ms ({steps} timer steps)",
            since.elapsed().as_millis()
        ));
    }
    invalidate_tasks(bar);
}

/// Asks for the task buttons' part of the bar to be painted again (only that part reaches the
/// screen; the bar's picture is made whole at 1x, which is quick).
fn invalidate_tasks(bar: HWND) {
    let area = with_app(|app| {
        // Windows 7's slots: the pinned ones slide too, which `tasks` does not hold.
        if app.bar_style == theme::BarStyle::Seven {
            return None;
        }
        let layout = app.layout.as_ref()?;
        let (first, last) = (layout.tasks.first()?, layout.tasks.last()?);
        let d = app.bar_scale().dirty(Rect::new(first.x, 0, last.right() - first.x, app.bar_rows()));
        Some(RECT { left: d.x, top: 0, right: d.right(), bottom: app.bar_scale().len(app.bar_rows()) })
    })
    .flatten();
    // SAFETY: our own window; a null rectangle means the whole window.
    unsafe { InvalidateRect(bar, area.as_ref().map_or(null(), |r| r as *const RECT), 0) };
}

/// Ends the press on a task button without a click (its window closed, Esc, the mouse capture
/// lost): a dragged button goes back where it was if `put_back`. Returns whether it was a drag.
fn end_press(bar: HWND, put_back: bool) -> bool {
    keys::set_dragging(false);
    let dragged = with_app(|app| {
        app.pressed = None;
        app.drag_from = None;
        let press = app.press.take()?;
        if press.dragging && put_back {
            app.task_list.set_order(press.saved);
            regroup(app);
        }
        Some(press.dragging)
    })
    .flatten()
    .unwrap_or(false);
    // SAFETY: our own window (its WM_CAPTURECHANGED finds no press any more).
    unsafe {
        ReleaseCapture();
        InvalidateRect(bar, null(), 0);
    }
    dragged
}

/// The file that keeps the order of the task buttons across a restart of the bar: the time
/// Windows started, then the windows' handles. Handles live only until Windows restarts, so
/// a file from before that is ignored.
fn task_order_file() -> std::path::PathBuf {
    data_dir().join("task-order.txt")
}

/// When Windows started, in seconds since 1970 (to the second or two).
fn boot_time() -> u64 {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    // SAFETY: a plain query.
    now.saturating_sub(unsafe { windows_sys::Win32::System::SystemInformation::GetTickCount64() } / 1000)
}

fn save_task_order() {
    let Some(order) = with_app(|app| app.task_list.order().to_vec()) else {
        return;
    };
    let mut text = format!("boot {}\n", boot_time());
    for id in order {
        text += &format!("{id:x}\n");
    }
    if let Err(e) = state_file::save(&task_order_file(), &text)
        && !state_file::is_read_only(&e)
    {
        log(&format!("could not save the order of the task buttons: {e}"));
    }
}

/// The order kept by `save_task_order`, if it is from since Windows started (else nothing).
fn load_task_order() -> Vec<u64> {
    let Some(text) = state_file::load(&task_order_file()).text() else {
        return Vec::new();
    };
    let mut lines = text.lines();
    let boot = lines.next().and_then(|l| l.strip_prefix("boot ")).and_then(|b| b.trim().parse::<u64>().ok());
    if !boot.is_some_and(|b| b.abs_diff(boot_time()) <= 60) {
        return Vec::new();
    }
    let order: Vec<u64> = lines.filter_map(|l| u64::from_str_radix(l.trim(), 16).ok()).collect();
    log(&format!("task buttons: the order kept from before the restart has {} windows", order.len()));
    order
}

/// Middle-click: start another copy of the button's program.
fn launch_task(index: usize) {
    let path = with_app(|app| {
        let first = *app.groups.get(index)?.windows.first()?;
        Some(app.programs.of(first as HWND).path)
    })
    .flatten();
    match path {
        Some(path) if !path.is_empty() => window_list::launch(&path),
        _ => log("middle-click: no program file known for this button"),
    }
}

/// "Switch back to Windows": hides our bar, gives the space back, restores Windows'. Our
/// notification area's window goes too, and programs are asked to send their icons to Windows'
/// taskbar again (it has them already: everything was passed on to it).
fn show_windows_taskbar(bar: HWND) {
    // Nothing of the bar's stays over Windows' taskbar: Aero's peek cover (opaque, topmost) and the
    // previews first, then the menus, flyouts, the box of hidden icons, a Jump List and a held icon.
    crate::peek::end_now();
    crate::preview::close();
    popup::close(false);
    volume_popup::close(false);
    crate::seven_network::close(false);
    crate::tray_box::close(false);
    crate::jump_list::close();
    crate::tray_drag::cancel();
    hide_tip(bar);
    with_app(|app| {
        app.ours = false;
        app.stand_in = None;
    });
    // The Monitor Lines go with the bar, and the look's mouse pointers (back with the bar: `tick`).
    crate::monitor_lines::set(None);
    crate::pointers::give_back("switched to Windows' taskbar");
    // Windows' own desktop comes back with its taskbar.
    desktop::hide();
    // A stretch of the 3.1 style ends here: the way back starts Program Manager again (finding 2).
    crate::win31::stretch_ended();
    keys::set_active(false);
    crate::glass::unwatch();
    // Windows' taskbar is asked to show FIRST (posted calls: nothing waits), before the bar hides
    // and before the calls that wait on Explorer (the strip given back, the setting put back): a
    // slow Explorer then delays only those, never leaves the screen without any taskbar once it
    // answers (an outside review of 2026-12-12, finding 6).
    explorer::show_trays();
    // SAFETY: our own window.
    unsafe { ShowWindow(bar, SW_HIDE) };
    tray::stop();
    // The strip is given back only by a first taskbar window that answers at once (`appbar`), and
    // the restore asks only one that answers (`taskbar_record::restore_with`); what either could not
    // do for want of an answer is owed and settled on the tick once Explorer answers
    // (`settle_owed`; fifth round, item 4: ABM_REMOVE here waited on a stalled Explorer without a
    // limit, and a restore that met no answer left auto-hide on for as long as Windows' taskbar was
    // in charge).
    appbar::remove(bar);
    let restored = explorer::restore();
    OWED.with(|o| o.set(Owed { setting: bevel_core::taskbar_record::setting_owed(restored), ..Owed::default() }));
    tray::broadcast_taskbar_created();
    // With the stand-in gone, Bevel95's own icon goes to Windows' notification area: a sign
    // that Bevel95 still runs, and the way back (`own_icon.rs`).
    let dpi = with_app(|app| app.dpi).unwrap_or(96);
    own_icon::show(bar, dpi);
}

/// Windows' taskbar told the bar about Bevel95's own notification icon (`own_icon.rs`): a
/// click switches back, as Ctrl+Win+T does; a right click opens the icon's menu.
fn own_icon_event(bar: HWND, wparam: WPARAM, lparam: LPARAM) {
    let (event, x, y) = own_icon::event_of(wparam, lparam);
    let ours = with_app(|app| app.ours).unwrap_or(true);
    match bevel_core::tray_icon::respond(event, !ours) {
        bevel_core::tray_icon::Response::SwitchBack => {
            log(&format!("switching back to Bevel95 (its notification icon: {event:?})"));
            popup::close(false);
            show_ours(bar);
        }
        bevel_core::tray_icon::Response::OpenMenu => popup::open_own_icon_menu(bar, x, y),
        bevel_core::tray_icon::Response::Nothing => {}
    }
}

fn toggle(bar: HWND) {
    if with_app(|app| app.ours).unwrap_or(false) {
        log("switching to the Windows taskbar");
        show_windows_taskbar(bar);
    } else {
        log("switching back to Bevel95");
        show_ours(bar);
    }
}

thread_local! {
    /// What the bar still owes Windows' taskbar (`settle_owed`): the setting a switch's restore could
    /// not put back, and the looks so far; the strip's call owed is `appbar::owed`.
    static OWED: Cell<Owed> = const { Cell::new(Owed { strip: false, setting: false, looks: 0 }) };
}

/// The bar's tick, every 2 s (fifth round, item 4): an appbar call skipped for want of an answer
/// (`appbar::owed`: while in charge the reservation, asked again by `reserve_afresh` with the stand-in
/// down, or the strip given back by `reposition_anew` when the bar reserves nothing; while
/// switched the strip given back) and, while switched, the setting a restore could not put back,
/// settled once the first taskbar window answers (`taskbar_record::settle`: the quick probe before
/// each step; at once for a minute, then every 30 s; never given up while the bar runs). The bar's
/// end restores as before, owed or not.
fn settle_owed(bar: HWND, ours: bool) {
    let owed = Owed { strip: appbar::owed(), ..OWED.with(Cell::get) };
    if !owed.any() {
        OWED.with(|o| o.set(Owed::default()));
        return;
    }
    let after = bevel_core::taskbar_record::settle(
        owed,
        ours,
        explorer::first_window_answers_soon,
        // What is owed is cleared by the call that goes out (`appbar::Owed`: the latest wish wins), not
        // beforehand (the sixth round, item 3).
        || {
            // A reservation goes to Explorer itself, the stand-in down around it, as leaving 3.1
            // does (the sixth round, item 1: through the stand-in it may never take); a bar that
            // reserves nothing (its Auto hide, 3.1) only gives the strip back.
            let reserves = with_app(|app| {
                bevel_core::bar_place::stand(app.bar_style, app.options.auto_hide) == bevel_core::bar_place::Stand::Reserves
            })
            .unwrap_or(false);
            if reserves {
                reserve_afresh(bar)
            } else {
                reposition_anew(bar);
                !appbar::owed()
            }
        },
        || appbar::remove(bar),
        explorer::restore,
    );
    if owed.any() && !after.any() {
        log("appbar: what was owed to Windows' taskbar (its strip or its setting) is settled now that it answers");
    }
    OWED.with(|o| o.set(after));
}

/// Hides Windows' own taskbar (`explorer::hide`); when that switched its auto-hide on, the look at
/// the bar's strip waits for Explorer to settle (`bar_place::Watch::settle`, the review of
/// 2026-12-08, finding 2).
fn hide_windows_taskbar() {
    if explorer::hide() {
        with_app(|app| app.place_watch.settle());
    }
}

/// Whether Bevel95's bar is in charge at this very moment: not switched to Windows' taskbar, the
/// session not ending, no panic. Asked again right before the tick hides Windows' taskbar: a
/// message box inside the tick (the 3.1 fallback's) lets Ctrl+Win+T switch to Windows' taskbar
/// meanwhile, and the tick's earlier answer is stale by then (an outside review of 2026-12-12,
/// finding 4).
fn in_charge_now() -> bool {
    with_app(|app| app.ours && !app.ending).unwrap_or(false) && !bevel_winkit::panic::happened()
}

/// `reposition` in a new situation (Explorer's restart, a display change, a change of look, style
/// or size, switching back from Windows' taskbar): the look at the bar's strip gets its tries in a
/// row back (`bar_place::Watch::fresh`; the review of 2026-12-08, finding 1). A plain tick and
/// ABN_POSCHANGED (which the look's own corrections cause) use `reposition`, which does not.
fn reposition_anew(bar: HWND) {
    with_app(|app| app.place_watch.fresh());
    reposition(bar);
}

/// The reservation asked for afresh with the notification area's stand-in down, so that it goes to
/// Explorer itself (`taskbar_record::reserve_with_stand_in_down`): leaving 3.1, and the tick's
/// settling of a reservation owed while the bar is in charge (`settle_owed`). True when no appbar
/// call is left owed.
fn reserve_afresh(bar: HWND) -> bool {
    bevel_core::taskbar_record::reserve_with_stand_in_down(
        || {
            tray::stop();
            with_app(|app| app.stand_in = None);
        },
        || {
            appbar::register(bar, WM_APPBAR.id());
        },
        || {
            reposition_anew(bar);
            !appbar::owed()
        },
        || {
            if let Some(placed) = with_app(|app| app.placed) {
                tray::start(bar, placed);
            }
        },
    )
}

/// Fits the bar to the main screen at the current scale (also after the screen or the
/// Windows display scale changes). It reserves its strip of the screen like the real taskbar,
/// except when it hides itself (Auto hide): then it reserves nothing and sits mostly below
/// the screen's edge until the pointer comes. Always on top decides whether other windows can
/// cover it.
fn reposition(bar: HWND) {
    // Switched to Windows' taskbar (Bevel95 Settings, opened from Bevel95's notification icon,
    // may apply a new size or look meanwhile): no space is reserved and nothing is placed until
    // the bar comes back (`show_ours` places it then).
    if !with_app(|app| app.ours).unwrap_or(false) {
        return;
    }
    let (monitor, dpi) = primary_monitor();
    // Windows 3.1 (2026-12-10; `bar_place::stand`): no bar is shown and no strip reserved, so the
    // whole screen is the work area; the bar's window stays (its messages, the notification area's
    // stand-in, the keys) but hidden. Its place is a strip of no height at the screen's bottom.
    let bar_less = with_app(|app| {
        app.monitor = monitor;
        app.dpi = dpi;
        app.scale = config::scale_in_force_for(app.bar_style, app.scale_setting, app.scaling, dpi);
        bevel_core::bar_place::stand(app.bar_style, app.options.auto_hide) == bevel_core::bar_place::Stand::Hidden
    })
    .unwrap_or(false);
    if bar_less {
        // SAFETY: our own timer and window (KillTimer is harmless when the timer is not running).
        unsafe {
            KillTimer(bar, SLIDE);
            ShowWindow(bar, SW_HIDE);
        }
        appbar::remove(bar);
        let rc = RECT { left: monitor.left, top: monitor.bottom, right: monitor.right, bottom: monitor.bottom };
        let moved = with_app(|app| !same_rect(&std::mem::replace(&mut app.placed, rc), &rc)).unwrap_or(true);
        if moved {
            log(&format!(
                "the bar is not shown and reserves nothing (Windows 3.1 has no taskbar; screen {}x{}, {dpi} DPI)",
                rect_w(&monitor),
                rect_h(&monitor)
            ));
        }
        sync_desktop();
        sync_lines();
        crate::monitor_lines::raise();
        return;
    }
    // Back from the 3.1 style: the bar shows again.
    // SAFETY: plain query and our own window.
    unsafe {
        if windows_sys::Win32::UI::WindowsAndMessaging::IsWindowVisible(bar) == 0 {
            ShowWindow(bar, SW_SHOWNA);
        }
    }
    let Some((height, conceded, scale, options, shown)) = with_app(|app| {
        app.monitor = monitor;
        app.dpi = dpi;
        app.scale = config::scale_in_force_for(app.bar_style, app.scale_setting, app.scaling, dpi);
        let height = app.bar_scale().len(app.bar_rows());
        let hidden = app.bar_scale().len(HIDDEN_ROWS);
        // A new size or setting: no slide, straight to where the bar should be.
        app.target_px = if app.options.auto_hide && app.target_px <= hidden { hidden } else { height };
        app.shown_px = app.target_px;
        (height, app.fullscreen.is_behind(), app.scale, app.options, app.shown_px)
    }) else {
        return;
    };
    // SAFETY: our own timer (harmless if it is not running).
    unsafe { KillTimer(bar, SLIDE) };
    let rc = if options.auto_hide {
        appbar::remove(bar);
        RECT { left: monitor.left, top: monitor.bottom - shown, right: monitor.right, bottom: monitor.bottom - shown + height }
    } else {
        appbar::register(bar, WM_APPBAR.id());
        appbar::place(bar, monitor, height)
    };
    // Changing the auto-hide setting makes Windows send several "settings changed"
    // messages, each of which re-fits the bar; only log real moves. Whatever moved, the work area
    // is looked at again half a second from now (`check_place`): Windows' answer is never trusted
    // blind (2026-12-08).
    let moved = with_app(|app| {
        app.place_watch.soon();
        !same_rect(&std::mem::replace(&mut app.placed, rc), &rc)
    })
    .unwrap_or(true);
    if moved {
        log(&format!(
            "placed the bar at {},{} {}x{} (screen {}x{}, {dpi} DPI, scale {scale})",
            rc.left,
            rc.top,
            rect_w(&rc),
            rect_h(&rc),
            rect_w(&monitor),
            rect_h(&monitor)
        ));
    }
    // SAFETY: our own window.
    unsafe {
        SetWindowPos(bar, z_order(conceded, options), rc.left, rc.top, rect_w(&rc), rect_h(&rc), SWP_NOACTIVATE);
        InvalidateRect(bar, null(), 0);
    }
    clip_to_screen(bar, &rc, &monitor);
    // The desktop's icons follow the scale and the screen's free area.
    sync_desktop();
    // The Monitor Lines follow the screen and the size at once, and stay above the bar just
    // put on top.
    sync_lines();
    crate::monitor_lines::raise();
}

/// Where the bar goes among the windows: behind a fullscreen app; else above every window
/// (Always on top), or among them, where others can cover it.
fn z_order(conceded: bool, options: TaskbarOptions) -> HWND {
    if conceded {
        HWND_BOTTOM
    } else if options.always_on_top {
        HWND_TOPMOST
    } else {
        HWND_NOTOPMOST
    }
}

/// Auto hide: starts sliding the bar onto the screen (`show`) or off it.
fn slide(bar: HWND, show: bool) {
    let start = with_app(|app| {
        // (Windows 3.1 has no bar to slide.)
        if !app.options.auto_hide || app.bar_style.is_bar_less() {
            return false;
        }
        let target = if show { app.bar_scale().len(app.bar_rows()) } else { app.bar_scale().len(HIDDEN_ROWS) };
        let start = app.target_px != target;
        app.target_px = target;
        start
    })
    .unwrap_or(false);
    if start {
        // SAFETY: our own window and timer.
        unsafe { SetTimer(bar, SLIDE, SLIDE_MS, None) };
    }
}

/// One step of the slide: a sixth of the bar's height (as quick as Windows 95's).
fn slide_step(bar: HWND) {
    let Some((rc, done, monitor)) = with_app(|app| {
        let height = app.bar_scale().len(app.bar_rows());
        let step = (height / 6).max(1);
        let d = app.target_px - app.shown_px;
        app.shown_px += d.signum() * d.abs().min(step);
        let m = app.monitor;
        let rc = RECT {
            left: m.left,
            top: m.bottom - app.shown_px,
            right: m.right,
            bottom: m.bottom - app.shown_px + height,
        };
        app.placed = rc;
        (rc, app.shown_px == app.target_px, m)
    }) else {
        return;
    };
    // SAFETY: our own window and timer.
    unsafe {
        SetWindowPos(bar, null_mut(), rc.left, rc.top, rect_w(&rc), rect_h(&rc), SWP_NOZORDER | SWP_NOACTIVATE);
        if done {
            KillTimer(bar, SLIDE);
        }
    }
    clip_to_screen(bar, &rc, &monitor);
}

/// The bar's window clipped to the main screen (`monitor`), its drawing and its input alike, while
/// part of it stands below the screen's bottom (auto-hide: hidden or sliding); the clip goes once it
/// is whole on the screen again (an outside review of 2026-12-12, finding 36: a screen directly
/// below the main one showed the hidden bar's rows and took their clicks). Set only when it changes.
fn clip_to_screen(bar: HWND, rc: &RECT, monitor: &RECT) {
    // Remembered by width and rows (`clip_region`): a new width alone sets a new region.
    let clip = bevel_core::bar_place::clip_region(rc.top, rect_h(rc), rect_w(rc), monitor.bottom);
    if with_app(|app| std::mem::replace(&mut app.clipped, clip) == clip).unwrap_or(true) {
        return;
    }
    // SAFETY: our own window; a region handed to SetWindowRgn belongs to Windows from then on (and
    // null takes the clip away).
    unsafe {
        use windows_sys::Win32::Graphics::Gdi::{CreateRectRgn, SetWindowRgn};
        let region = match clip {
            Some((width, rows)) => CreateRectRgn(0, 0, width, rows),
            None => null_mut(),
        };
        if SetWindowRgn(bar, region, 1) == 0 {
            log_win32("SetWindowRgn (the bar's clip to the main screen)");
            if !region.is_null() {
                windows_sys::Win32::Graphics::Gdi::DeleteObject(region);
            }
            with_app(|app| app.clipped = None);
        }
    }
}

/// Before the Start menu opens from the keyboard: an auto-hidden bar comes up at once, and a
/// bar that is not always on top comes in front of the other windows.
fn bring_up(bar: HWND) {
    let Some((options, hidden)) = with_app(|app| (app.options, app.shown_px < app.bar_scale().len(app.bar_rows()))) else {
        return;
    };
    if with_app(|app| app.bar_style.is_bar_less()).unwrap_or(false) {
        return;
    }
    if options.auto_hide && hidden {
        with_app(|app| {
            app.target_px = app.bar_scale().len(app.bar_rows());
            app.away_ticks = 0;
        });
        reposition(bar);
    }
    if !options.always_on_top {
        // SAFETY: our own window.
        unsafe { SetWindowPos(bar, HWND_TOP, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
    }
}

/// Whether a program's progress or flash moves on the bar: only the 7 style draws progress, and
/// only Aero a flash's fades (Basic and the other looks flash as before, with no frame clock).
fn progress_moves() -> bool {
    with_app(|app| crate::aero_only::progress_drawn(app.aero_glass()) && crate::progress::moving(true)).unwrap_or(false)
}

/// Auto hide: the bar comes up while the pointer is on it (or one of its menus is open, or a
/// button is held), and slides away half a second after the pointer leaves.
fn auto_hide_tick(bar: HWND) {
    let mut at = POINT::default();
    // SAFETY: a valid out-pointer.
    unsafe { GetCursorPos(&mut at) };
    let Some((wanted, away)) = with_app(|app| {
        let m = app.monitor;
        let over = at.x >= m.left && at.x < m.right && at.y >= app.placed.top && at.y < m.bottom;
        // Also while the Quick Launch band's grip is dragged, an arrow or an icon of it held down.
        let busy = !app.menus.is_empty()
            || app.pressed.is_some()
            || app.scroll_pressed.is_some()
            || app.ql.sizing.dragging()
            || app.ql.pressed_control.is_some()
            || app.ql.held.is_some();
        app.away_ticks = if over || busy { 0 } else { app.away_ticks + 1 };
        (over || busy, app.away_ticks)
    }) else {
        return;
    };
    if wanted {
        slide(bar, true);
    } else if away >= HIDE_AFTER_TICKS {
        slide(bar, false);
    }
}

/// What the Programs menu shows from now on (into effect and into settings.txt): the Start
/// menu takes the choice each time it opens.
pub fn set_programs_shown(shown: Shown) {
    if with_app(|app| std::mem::replace(&mut app.programs_shown, shown) != shown).unwrap_or(false) {
        save_setting("programs", shown.setting());
        log(&format!("programs: the menu now shows {}", shown.setting()));
    }
}

/// Puts what Taskbar Properties or Bevel95 Settings says into effect and into settings.txt
/// (`values`: that window's own settings, the rest as they are in effect: `Sheet::merge_changed`).
/// `style_chosen`: the person chose the look or style in that window (`Sheet::style_chosen`); only
/// then is a style differing from the saved one written (a 3.1 fallback's classic look is for one
/// run: an outside review of 2026-12-12, finding 22).
pub fn apply_properties(values: bevel_core::properties::Values, style_chosen: bool) {
    let bar = BAR_HWND.load(Ordering::SeqCst) as HWND;
    if values.start_with_windows != autostart::is_on() {
        autostart::set(values.start_with_windows);
    }
    // XP's Hide inactive icons (GitHub issue 13): written only when changed, as battery_percent.
    if with_app(|app| app.options.hide_inactive != values.options.hide_inactive).unwrap_or(false) {
        save_setting("hide_inactive", if values.options.hide_inactive { "yes" } else { "no" });
        log(&format!("Hide inactive icons is now {}", if values.options.hide_inactive { "on" } else { "off" }));
        repaint();
    }
    let changed = with_app(|app| {
        let changed = app.options != values.options
            || app.start_options != values.start
            || app.desktop != values.desktop
            || app.group != values.group;
        app.options = values.options;
        app.start_options = values.start;
        app.desktop = values.desktop;
        app.group = values.group;
        app.task_list.group = values.group || app.bar_style == theme::BarStyle::Seven;
        changed
    })
    .unwrap_or(false);
    if changed {
        let config = Config {
            options: values.options,
            start: values.start,
            desktop: values.desktop,
            group: values.group,
            ..Config::default()
        };
        let path = data_dir().join("settings.txt");
        let changed = change_settings(&path, |text| {
            let mut text = text.to_string();
            for (key, value) in config::flag_settings(&config) {
                text = config::with_setting(&text, key, value);
            }
            text
        });
        if let Err(e) = changed
            && !state_file::already_logged(&e)
        {
            log(&format!("could not save the taskbar options to {}: {e}", crate::log::path_kind(&path)));
        }
        log(&format!(
            "properties: {:?}, {:?}, desktop {}, group {}",
            values.options, values.start, values.desktop, values.group
        ));
    }
    set_programs_shown(values.programs);
    if with_app(|app| std::mem::replace(&mut app.windows_key, values.windows_key) != values.windows_key).unwrap_or(false) {
        save_setting("windows_key", values.windows_key.setting());
        log(&format!("the Windows key now opens {}", values.windows_key.setting()));
    }
    let win_e = if values.win_e_classic { WinE::Classic } else { WinE::Windows };
    if with_app(|app| std::mem::replace(&mut app.win_e, win_e) != win_e).unwrap_or(false) {
        save_setting("win_e", win_e.setting());
        log(&format!("Win+E now opens the {} Explorer", win_e.setting()));
    }
    let quick_search = if values.quick_search_all { QuickSearch::Everything } else { QuickSearch::Programs };
    if with_app(|app| std::mem::replace(&mut app.quick_search, quick_search) != quick_search).unwrap_or(false) {
        save_setting("quick_search", quick_search.setting());
        log(&format!("Quick Search now lists {}", quick_search.setting()));
        find_window::programs_read();
    }
    // Quick Launch: written only when it changes from what holds now (the look's default while
    // settings.txt does not say).
    // (The setting, not whether the band shows: under XP's bar style it never shows, brief 112.)
    if with_app(|app| app.quick_launch_setting() != values.quick_launch).unwrap_or(false) {
        set_quick_launch(values.quick_launch);
    }
    // Written only when changed, so a settings.txt that never had the line does not get one.
    let battery_percent = values.battery_percent;
    if with_app(|app| std::mem::replace(&mut app.battery_percent, battery_percent) != battery_percent).unwrap_or(false) {
        save_setting("battery_percent", if battery_percent { "yes" } else { "no" });
        log(&format!("the battery's percentage is now {}", if battery_percent { "shown" } else { "hidden" }));
    }
    // The check for a new version (brief 125), written only when changed.
    let update_check = values.update_check;
    if crate::update_check::enabled() != update_check {
        crate::update_check::set_enabled(update_check);
        save_setting("update_check", if update_check { "yes" } else { "no" });
        log(&format!("the check for a new version is now {}", if update_check { "on" } else { "off" }));
    }
    // A portable copy's own desktop shortcuts (brief 128): made or taken away when the box differs
    // from what is on the desktop now; nothing is written into settings.txt.
    if let Some(folder) = crate::portable_links::portable_folder()
        && values.portable
        && crate::portable_links::present(&folder) != values.desktop_shortcuts
    {
        crate::portable_links::set_from_settings(values.desktop_shortcuts);
    }
    // Written only when changed, as the battery's.
    let windows_display = values.windows_display;
    if with_app(|app| std::mem::replace(&mut app.windows_display_settings, windows_display) != windows_display).unwrap_or(false) {
        save_setting("windows_display_settings", if windows_display { "yes" } else { "no" });
        log(&format!("the desktop's Properties now opens {}", if windows_display { "Windows' display settings" } else { "Display Properties" }));
    }
    // Bevel95's own "Thicker lines at larger sizes" under 7 (brief 120, step 4): the bar is
    // painted anew.
    // XP above size 1: exactly as it was, or upscaled from the masters (brief 121).
    let up = values.xp_upscaled;
    if with_app(|app| std::mem::replace(&mut app.xp_upscaled, up) != up).unwrap_or(false) {
        save_setting("xp_drawn", if up { "upscaled" } else { "exact" });
        log(&format!("XP above size 1: {}", if up { "upscaled" } else { "exact" }));
        // The bar's own pictures read the drawing way from `luna` too (its task buttons'), and the
        // open programs follow it as they follow the look: they read settings.txt again (an outside
        // review of 2026-12-12, finding 38: they kept the old way until they were started again).
        bevel_core::luna::set_upscaled(up);
        kit::tell_programs_look_changed();
        // SAFETY: our own window.
        unsafe { InvalidateRect(bar, null(), 0) };
    }
    // The look's mouse pointers (written only when the setting changed; a choice that is the
    // default on this PC leaves it absent: the review of 2026-12-08, 6): on or off at once. Ticked
    // again by the person (unticked and ticked): the bar tries afresh, also after it stepped aside.
    let pointers = values.pointers.setting;
    if pointers != crate::pointers::setting() {
        match pointers {
            Some(on) => save_setting("pointers", if on { "yes" } else { "no" }),
            None => forget_setting("pointers"),
        }
        crate::pointers::set_setting(pointers);
    }
    if values.pointers.retry {
        crate::pointers::retry();
    }
    sync_pointers();
    let thick = values.seven_thick;
    if with_app(|app| std::mem::replace(&mut app.seven_thick_lines, thick) != thick).unwrap_or(false) {
        save_setting("seven_thick_lines", if thick { "yes" } else { "no" });
        log(&format!("thicker lines at larger sizes: {}", if thick { "on" } else { "off" }));
        // SAFETY: our own window.
        unsafe { InvalidateRect(bar, null(), 0) };
    }
    // The 7 style's Aero look, its colour and transparency (2026-12-08): the bar is painted anew.
    let (aero, color, clear) = (values.seven_aero, values.seven_color, values.seven_transparency);
    let was = with_app(|app| {
        let was = (app.seven_aero, app.seven_color, app.seven_transparency);
        (app.seven_aero, app.seven_color, app.seven_transparency) = (aero, color, clear);
        was
    });
    if let Some((was_aero, was_color, was_clear)) = was
        && (was_aero, was_color, was_clear) != (aero, color, clear)
    {
        if was_aero != aero {
            save_setting("seven_aero", if aero { "yes" } else { "no" });
        }
        if was_color != color {
            save_setting("seven_color", &color.name().unwrap_or("sky").to_ascii_lowercase());
        }
        if was_clear != clear {
            save_setting("seven_transparency", if clear { "yes" } else { "no" });
        }
        log(&format!("Aero: {}", if aero { "on" } else { "off (Basic)" }));
        // SAFETY: our own window.
        unsafe { InvalidateRect(bar, null(), 0) };
        if was_aero != aero {
            // Out of Aero: its glass, hooks, peek and previews stop at once.
            aero_check(true);
            // The open sheets take Windows 7's frame and look, or leave them.
            properties_window::look_changed();
            crate::iso_setup::look_changed();
        }
    }
    // Era sounds replacing the host's (Athrio, 2026-12-22): on applies
    // the standing era's pack sounds, off restores the host's exactly.
    let host_sounds = values.host_sounds;
    if with_app(|app| std::mem::replace(&mut app.host_sounds, host_sounds) != host_sounds).unwrap_or(false) {
        save_setting("host_sounds", if host_sounds { "yes" } else { "no" });
        if host_sounds {
            if let Some((era, style)) = with_app(|app| (app.era, app.bar_style)) {
                crate::era_sounds::apply(bevel_core::era_assets::PackEra::of(era, style));
            }
        } else {
            crate::era_sounds::restore();
        }
        log(&format!("era sounds replacing the host's: {}", if host_sounds { "on" } else { "off, host sounds restored" }));
    }
    if with_app(|app| app.clock_offset != values.clock_offset).unwrap_or(false) {
        set_clock_offset(values.clock_offset);
    }
    if with_app(|app| app.scaling != values.scale.way).unwrap_or(false) {
        set_scaling(bar, values.scale.way);
    }
    if with_app(|app| app.scale.quarters() != values.scale.quarters()).unwrap_or(false) {
        set_size(bar, values.scale);
    }
    if with_app(|app| app.era != values.era || app.bar_style != values.bar_style || (style_chosen && app.saved_style != values.bar_style)).unwrap_or(false) {
        crate::failsafe::clear();
        set_era(bar, values.era, values.bar_style);
    }
    if with_app(|app| app.colors != values.colors).unwrap_or(false) {
        set_colors(bar, values.colors);
    }
    // Monitor Lines (the Desktop page; brief 102), after the size, so they are put on for the size
    // now in force (brief 104, N3): written only when changed.
    if with_app(|app| app.monitor_lines != values.monitor_lines).unwrap_or(false) {
        set_monitor_lines(values.monitor_lines, false);
    }
    // Tabs in folder windows (the Folders page; brief 110): written only when changed; the open
    // folder windows follow at once (they read the settings again as at a change of look).
    let tabs_now = (values.folder_tabs, values.folder_tabs_close);
    if with_app(|app| std::mem::replace(&mut app.folder_tabs, tabs_now) != tabs_now).unwrap_or(false) {
        save_setting("folder_tabs", values.folder_tabs.word());
        save_setting("folder_tabs_close", values.folder_tabs_close.word());
        log(&format!("folder windows' tabs: {}, the X {}", values.folder_tabs.word(), values.folder_tabs_close.word()));
        kit::tell_programs_look_changed();
    }
    sync_desktop();
    reposition(bar);
    refresh(bar);
}

/// The checks that run every TICK_MS while our bar is showing.
/// Under the 3.1 style: the windows of the bar's list that are minimized go to the desktop as icons
/// (`win31::windows_read`), with their titles, program files and large pictures.
fn win31_icons() {
    let Some(windows) = with_app(|app| {
        (app.ours && app.bar_style.is_bar_less()).then(|| {
            let ids: Vec<(u64, String, Option<window_icons::ClassicWindow>)> = app.windows.iter().map(|w| (w.id, w.title.clone(), w.classic)).collect();
            ids.into_iter()
                .map(|(id, title, kind)| {
                    let path = app.programs.of(id as HWND).path.clone();
                    let big = app.big_window_icons.get(&id).cloned().flatten();
                    (id, title, kind, path, big)
                })
                .collect::<Vec<_>>()
        })
    })
    .flatten() else {
        return;
    };
    // Asking whether each is minimized and its class are plain queries, outside the app state.
    let own_only = crate::win31::test_own_only();
    let read: Vec<crate::win31::Read31> = windows
        .into_iter()
        .filter(|(_, _, _, path, _)| own_only.as_ref().is_none_or(|dir| crate::win31::is_inside(path, dir)))
        .map(|(id, title, kind, path, big)| crate::win31::Read31 {
            id,
            title,
            path,
            class: window_list::class_name(id as HWND),
            kind,
            big,
            minimized: window_list::is_minimized(id as HWND),
        })
        .collect();
    crate::win31::windows_read(&read);
}

/// Windows 3.1's look at itself from the moment the style comes up (the bar's start, a switch into
/// it, the way back from Windows' taskbar: `win31::style_came_up`), first after 10 s: its desktop
/// must be up (the minimized windows' icons, the Task List's double-click) and Program Manager must
/// show its window. Otherwise the classic bar comes back for this run (`win31_fallback`).
/// Judged by facts (`win31::check`, `session::judge`; the review's finding 5): the desktop window is
/// not up, progman.exe is missing, or its process ended without ever showing a window; a process alive
/// but slow gets 30 s. Looked at every 2 s from the style's coming up until judged.
/// True when it fell back (its message box has been shown and answered).
fn win31_check(bar: HWND) -> bool {
    use bevel_core::win31::session::Verdict;
    match crate::win31::check() {
        Some(Verdict::Fail(why)) => {
            win31_fallback(bar, why);
            true
        }
        Some(Verdict::Fine) => {
            log("Windows 3.1: its desktop and Program Manager are up");
            false
        }
        Some(Verdict::Wait) | None => false,
    }
}

/// The 3.1 style cannot be shown whole (`why`): nobody is left without a taskbar. Bevel95's classic
/// bar shows for this run in the person's OWN classic look as settings.txt has it
/// (`session::fallback_era`), settings.txt untouched (`set_era_saving` without saving: finding 4), and a
/// plain Windows message says what happened, worded by whether 3.1 is offered
/// (`session::fallback_message`). No failure mark is left (`failsafe`, the live try of 2026-12-10):
/// the mark stayed until a look was chosen, so every later start was classic with a message sending
/// the person to a Theme menu that does not offer 3.1, while this message promised that the next start
/// tries 3.1 again. It does now: a Program Manager put right (its file back) simply works at the next
/// start; one still missing falls back again. A crash under 3.1 still leaves the mark (the panic rule).
fn win31_fallback(bar: HWND, why: &str) {
    if !with_app(|app| app.bar_style.is_bar_less()).unwrap_or(false) {
        return;
    }
    log(&format!("Windows 3.1: {why}; Bevel95's classic taskbar is shown for this run (the next start tries Windows 3.1 again)"));
    let text = state_file::read(&data_dir().join("settings.txt")).text().unwrap_or_default();
    let era = bevel_core::win31::session::fallback_era(&text);
    set_era_saving(bar, era, theme::BarStyle::Classic, false);
    let title = bevel_winkit::util::wide(bevel_core::about::NAME);
    let text = bevel_winkit::util::wide(bevel_core::win31::session::fallback_message(theme::WIN31_OFFERED));
    // SAFETY: valid null-terminated strings; Windows' own box, owned by nobody.
    unsafe {
        windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW(
            null_mut(),
            text.as_ptr(),
            title.as_ptr(),
            windows_sys::Win32::UI::WindowsAndMessaging::MB_OK
                | windows_sys::Win32::UI::WindowsAndMessaging::MB_ICONINFORMATION
                | windows_sys::Win32::UI::WindowsAndMessaging::MB_SETFOREGROUND,
        )
    };
}

/// When the bar looks at itself after its start: 10 s (in ticks of 100 ms), and 2 s after a try
/// to put itself right.
const SIGHT_TICKS: u32 = 100;
const SIGHT_AGAIN_TICKS: u32 = 20;
/// Set when the first look found the bar not showing and it tried once to put itself right.
static SIGHT_RETRIED: AtomicBool = AtomicBool::new(false);

/// Looks at the bar's window some seconds after the start and logs what a helper needs (fixed
/// words and numbers). The first look that finds it not showing tries once to put it right (the
/// screen's edges read again, the window placed and shown again); the second, if the window still
/// cannot be shown (not visible, or no size), gives the screen back, shows the one box and ends
/// the bar (`start_failure`). Off its screen after the try is logged only.
fn look_after_start(bar: HWND, second: bool) {
    use bevel_core::start_failure::{self as sf, Edges, Sight};
    let edges = |r: RECT| Edges { left: r.left, top: r.top, right: r.right, bottom: r.bottom };
    let Some((ours, behind, scale, style)) = with_app(|app| (app.ours, app.fullscreen.is_behind(), app.scale, app.bar_style)) else {
        return;
    };
    // Windows 3.1 has no bar to look at: its desktop and Program Manager are judged on the tick from
    // the style's coming up on (`win31_check`), not at this one deadline.
    if ours && style.is_bar_less() {
        return;
    }
    let mut window = RECT::default();
    // SAFETY: plain queries on our own window and the main screen.
    let (visible, screen, work) = unsafe {
        windows_sys::Win32::UI::WindowsAndMessaging::GetWindowRect(bar, &mut window);
        let monitor = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        GetMonitorInfoW(monitor, &mut info);
        (windows_sys::Win32::UI::WindowsAndMessaging::IsWindowVisible(bar) != 0, info.rcMonitor, info.rcWork)
    };
    let sight = Sight { ours, visible, window: edges(window), screen: edges(screen), work: edges(work), behind_fullscreen: behind };
    let when = if second { "after the try to put it right" } else { "10 s after the start" };
    let style = format!("{style:?}").to_lowercase();
    log(&sf::sight_line(when, &sight, &scale.to_string(), &style, crate::explorer::taskbar_windows()));
    let seen = sf::judge(&sight);
    if !second {
        if seen.wrong() {
            log("the bar does not show: trying once to put it right (the screen's edges read again)");
            SIGHT_RETRIED.store(true, Ordering::SeqCst);
            reposition(bar);
            // SAFETY: our own window.
            unsafe { ShowWindow(bar, SW_SHOWNA) };
        }
        return;
    }
    if seen.cannot_show() {
        // Under a later Windows' style the next start is classic once, as after a panic (`failsafe`).
        crate::failsafe::bar_failed();
        crate::start_failure::failed(sf::Step::Showing, None, true);
        // SAFETY: a message posted to our own window: the bar ends the ordinary way.
        unsafe { PostMessageW(bar, windows_sys::Win32::UI::WindowsAndMessaging::WM_CLOSE, 0, 0) };
    }
}

fn tick(bar: HWND) {
    // Bevel95's own window resources: logged every ten minutes, warned about past 2,000.
    bevel_winkit::log::watch_gui_resources();
    // Whether Win+E is Bevel95's now (the keyboard hook asks only this; the look, the style and the
    // setting can change at any moment).
    if let Some(ours) = with_app(|app| explore_is_ours(app.win_e, app.bar_style, start_menu::xp_own_folders())) {
        keys::set_explore(ours);
    }
    // Classic Alt-Tab (lot 3): ours while the bar shows, the look has a switcher and
    // settings say classic; the hook takes nothing else. Gadgets follow the look.
    if let Some((on, gadget_era, showing)) = with_app(|app| {
        (
            app.alt_tab == AltTab::Classic
                && bevel_core::alt_tab::Look::of(app.era, app.bar_style).is_some(),
            match app.bar_style {
                theme::BarStyle::Vista => Some(bevel_core::gadgets::GadgetEra::Vista),
                theme::BarStyle::Seven => Some(bevel_core::gadgets::GadgetEra::Seven),
                _ => None,
            },
            app.ours,
        )
    }) {
        crate::alt_tab::set_enabled(on && showing);
        crate::gadgets::sync(if showing { gadget_era } else { None });
    }
    crate::alt_tab::tick();
    // The logon screens (lot 4): ours while the bar shows and settings say own;
    // the first tick also considers the welcome after this session's logon.
    if let Some(on) = with_app(|app| app.logon == LogonScreens::Own && app.ours) {
        crate::logon::set_enabled(on);
    }
    crate::logon::tick();
    // Under the XP style: an icon went inactive, or the opened notification area closes (GitHub
    // issue 13). The paint works out what holds now.
    if with_app(|app| app.xp_tray_wake.is_some_and(|w| Instant::now() >= w) && std::mem::take(&mut app.xp_tray_wake).is_some()).unwrap_or(false) {
        repaint();
    }
    let Some((ours, ending, monitor, dpi, clock_changed, ticks, last_front)) = with_app(|app| {
        let now = clock_text(app.clock_offset);
        let changed = now != app.clock;
        app.clock = now;
        app.ticks = app.ticks.wrapping_add(1);
        (app.ours, app.ending, app.monitor, app.dpi, changed, app.ticks, app.front)
    }) else {
        return;
    };
    // A live test's Monitor Lines end by themselves; the lines follow what decides them (they go
    // while the bar does not show: `sync_lines`).
    // A helper's pause ends by itself too.
    let (test_over, pause_over) = with_app(|app| {
        let over = app.monitor_lines_test.is_some()
            && app.monitor_lines_test_began.is_some_and(|at| at.elapsed().as_secs() >= MONITOR_LINES_TEST_SECS);
        if over {
            app.monitor_lines_test = None;
        }
        let pause_over = app.monitor_lines_paused.is_some_and(|at| at.elapsed().as_secs() >= MONITOR_LINES_PAUSE_SECS);
        if pause_over {
            app.monitor_lines_paused = None;
        }
        (over, pause_over)
    })
    .unwrap_or_default();
    if test_over {
        log("monitor lines: the live test's lines ended by themselves");
    }
    if pause_over {
        log("monitor lines: a helper's pause ended by itself");
    }
    sync_lines();
    sync_pointers();
    // (A watcher that ended is never replaced: nothing restarts it, 2026-12-08.) One that signals
    // after the start's wait is noted once (`watcher::look_late`; it only looks).
    if ticks.is_multiple_of(50) {
        watcher::look_late();
    }
    // Program Manager's Notification Area group: the list sent again when it changed, or the group
    // taken out while the 3.1 notification area is not there: switched to Windows' taskbar, another
    // style (every half second, also while switched: `notify_group`).
    if ticks.is_multiple_of(5) {
        let in_charge = with_app(|app| app.ours && app.bar_style.is_bar_less()).unwrap_or(false);
        crate::notify_group::tick(bar, in_charge && !ending);
    }
    // What a call skipped for want of an answer left owed to Windows' taskbar, in charge or
    // switched (fifth round, item 4); never while the session ends or after a panic.
    if ticks % REFRESH_TICKS == 0 && !ending && !bevel_winkit::panic::happened() {
        settle_owed(bar, ours);
    }
    // While the session may be ending, the Windows taskbar stays as it was put back; so it does
    // after a panic, until the bar's window closes (`main::install_panic_hook`).
    if !ours || ending || bevel_winkit::panic::happened() {
        return;
    }
    // Some seconds after the start: does the bar show? (decisions.md, "When Bevel95 cannot start")
    if ticks == SIGHT_TICKS {
        look_after_start(bar, false);
    } else if ticks == SIGHT_TICKS + SIGHT_AGAIN_TICKS && SIGHT_RETRIED.load(Ordering::SeqCst) {
        look_after_start(bar, true);
    }
    // The clock, or under the 7 style the language of the window in front (Alt+Shift, another
    // window, a language added) changed.
    if clock_changed || (with_app(|app| app.aero_glass()).unwrap_or(false) && crate::language::changed()) {
        // SAFETY: our own window.
        unsafe { InvalidateRect(bar, null(), 0) };
    }
    // The window list: in full every 2 s (in case a notification was missed), and at once
    // when another window comes to the front.
    if ticks % REFRESH_TICKS == 0 || window_list::active_window() as u64 != last_front {
        refresh(bar);
    }
    // Windows 3.1's desktop: the minimized windows looked at three times a second.
    if ticks.is_multiple_of(3) {
        win31_icons();
    }
    // Windows 3.1: the look at the style that came up (its desktop and Program Manager), every 2 s
    // until it is judged (`win31::check`, `session::judge`).
    // A fallback's message box ran a loop of its own: the rest of this tick waits for the next one,
    // which looks afresh at who is in charge (an outside review of 2026-12-12, finding 4).
    if ticks % REFRESH_TICKS == 0 && with_app(|app| app.ours && app.bar_style.is_bar_less()).unwrap_or(false) && win31_check(bar) {
        return;
    }
    check_activated();
    crate::find_window::close_if_turned_away();
    // The network and battery icons: the connection's counters every 200 ms (its screens light
    // while data moves), the battery every 2 s; repainted only when a picture changes.
    if ticks.is_multiple_of(NETWORK_TICKS) && status_changed(ticks) {
        // SAFETY: our own window.
        unsafe { InvalidateRect(bar, null(), 0) };
    }
    // The notification area: our window stays the one programs find, and icons of programs
    // that ended without removing them go (every 2 s).
    tray::keep_first();
    if ticks % REFRESH_TICKS == 0 && tray::prune() {
        // SAFETY: our own window.
        unsafe { InvalidateRect(bar, null(), 0) };
    }
    // Bevel95's desktop stays right on top of Windows' own, as large as all screens.
    desktop::tick();
    // The Windows taskbar likes to pop back up (Win key, mouse at the screen edge, ...). Who is in
    // charge is asked again here (`in_charge_now`): never hidden after a switch to it.
    if explorer::any_visible() && in_charge_now() {
        let n = with_app(|app| {
            app.rehides += 1;
            app.rehides
        })
        .unwrap_or(0);
        if n <= 3 || n % 100 == 0 {
            log(&format!("the Windows taskbar reappeared; hiding it again (time {n})"));
        }
        hide_windows_taskbar();
    } else if ticks % REFRESH_TICKS == 0 && explorer::ask_again_due() && in_charge_now() {
        // The last hide could not read Windows' auto-hide answer for certain: asked again (a few
        // dozen times at most, `explorer::ask_again_due`), so its strip is freed once it answers;
        // only when Explorer's taskbar answers now (200 ms at most on this thread).
        explorer::ask_again_on_tick(|| explorer::answers(explorer::explorer_tray()), hide_windows_taskbar);
    }
    // Screen size or Windows display scale changed?
    let (now_monitor, now_dpi) = primary_monitor();
    if !same_rect(&now_monitor, &monitor) || now_dpi != dpi {
        reposition_anew(bar);
    }
    // A fullscreen app (a video, a game) on our screen: step behind it, like the real taskbar.
    let (changed, fullscreen, options) =
        with_app(|app| (app.fullscreen.update(&now_monitor), app.fullscreen.is_behind(), app.options))
            .unwrap_or_default();
    if changed {
        log(if fullscreen { "a fullscreen app is showing; stepping behind it" } else { "back on top" });
        // SAFETY: our own window.
        unsafe {
            SetWindowPos(bar, z_order(fullscreen, options), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE)
        };
        // The Monitor Lines go and come back with the bar, at the same moment.
        sync_lines();
    }
    if options.auto_hide && !fullscreen {
        auto_hide_tick(bar);
    }
    // A program's marquee (indeterminate progress) or flash moves.
    if progress_moves() {
        crate::frame::start(bar, PROGRESS);
    }
    // Aero's glass is read only while the whole bar shows in front: not hidden, auto-hidden or
    // behind a fullscreen program.
    let whole = with_app(|app| app.shown_px >= app.bar_scale().len(app.bar_rows())).unwrap_or(false);
    // SAFETY: a plain query of our own window.
    crate::glass::may_read(whole && !fullscreen && unsafe { windows_sys::Win32::UI::WindowsAndMessaging::IsWindowVisible(bar) } != 0);
    // The screen's work area against the bar's strip: half a second after every change of the
    // bar's place, else every 3 s (`bevel_core::bar_place`).
    if with_app(|app| app.place_watch.due()).unwrap_or(false) {
        check_place(bar, fullscreen, options);
    }
    // A window come above the Monitor Lines goes back under them (`monitor_lines::keep_on_top`).
    crate::monitor_lines::keep_on_top();
}

/// Maximized windows left above an older work area's bottom grow to the one in force
/// (`bevel_core::bar_place::stale_maximized`: never shrunk, never while something is fullscreen),
/// each once for a work area: a program that keeps its own size is not fought.
fn fit_maximized(work: RECT, fullscreen: bool) {
    static FITTED: std::sync::Mutex<Vec<(usize, i32)>> = std::sync::Mutex::new(Vec::new());
    use windows_sys::Win32::Graphics::Dwm::{DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetWindowRect, IsZoomed, SWP_ASYNCWINDOWPOS, SWP_NOOWNERZORDER, SWP_NOZORDER};
    static TIMES: AtomicU32 = AtomicU32::new(0);
    let edges = |r: RECT| bevel_core::start_failure::Edges { left: r.left, top: r.top, right: r.right, bottom: r.bottom };
    for h in window_list::taskbar_windows() {
        let (mut rect, mut frame) = (RECT::default(), RECT::default());
        // SAFETY: plain queries of a window with valid out-pointers of the sizes given.
        let read = unsafe {
            IsZoomed(h) != 0
                && GetWindowRect(h, &mut rect) != 0
                && DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS as u32, (&mut frame as *mut RECT).cast(), size_of::<RECT>() as u32) == 0
        };
        let Some(rows) = read.then(|| bevel_core::bar_place::stale_maximized(edges(frame), edges(work), fullscreen)).flatten() else {
            continue;
        };
        {
            let mut fitted = FITTED.lock().unwrap_or_else(|e| e.into_inner());
            fitted.retain(|&(_, bottom)| bottom == work.bottom);
            if fitted.contains(&(h as usize, work.bottom)) {
                continue;
            }
            fitted.push((h as usize, work.bottom));
        }
        let n = TIMES.fetch_add(1, Ordering::Relaxed) + 1;
        if n <= 5 || n.is_multiple_of(100) {
            log(&format!("a maximized window ended at row {} of a work area to row {}: fitted again (time {n})", frame.bottom, work.bottom));
        }
        // SAFETY: another program's window, moved without waiting for it (it may be busy).
        let moved = unsafe {
            SetWindowPos(h, null_mut(), rect.left, rect.top, rect_w(&rect), rect_h(&rect) + rows, SWP_NOZORDER | SWP_NOOWNERZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS)
        };
        if moved == 0 && (n <= 5 || n.is_multiple_of(100)) {
            crate::log::log_win32("SetWindowPos(a maximized window fitted again)");
        }
    }
}

/// One look at the main screen's work area against the bar's window (2026-12-08: maximized
/// windows ended above the bar, a few pixels after changes of look on one PC, about a whole bar on
/// another). The rule, its pace and its bounds are `bevel_core::bar_place`'s; here only the facts
/// are read and its answer carried out: the bar's strip given back and reserved afresh, after
/// asking Windows' own taskbar to hide itself again when it still reserves its strip
/// (`explorer::hide`, whose record rules decide whether auto-hide may be switched on; at most once
/// a run). Called by the tick, which runs only while the bar is Bevel95's and the session is not
/// ending.
///
/// The look itself sends nothing to any window. Only before a correction is Explorer's taskbar
/// asked whether it answers (IsHungAppWindow, then WM_NULL with a 200 ms limit: `explorer::answers`)
/// and, for a gap with its window along the bottom, for its auto-hide setting (ABM_GETSTATE through
/// the stand-in's 2 s limit: `explorer::autohide_now`). A taskbar that does not answer gets no
/// correction this round and uses no try (the review of 2026-12-08, finding 4).
fn check_place(bar: HWND, fullscreen: bool, options: TaskbarOptions) {
    use bevel_core::bar_place::{Action, needs_state};
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetWindowRect, IsWindowVisible};
    let mut window = RECT::default();
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    // SAFETY: plain queries with valid out-pointers; our own window and the main screen.
    let (visible, read) = unsafe {
        let got_window = GetWindowRect(bar, &mut window) != 0;
        let monitor = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        let got_monitor = GetMonitorInfoW(monitor, &mut info) != 0;
        (IsWindowVisible(bar) != 0, got_window && got_monitor)
    };
    if !read {
        return;
    }
    let tray = explorer::explorer_tray();
    let windows_taskbar = (!tray.is_null())
        .then(|| {
            let mut r = RECT::default();
            // SAFETY: a plain query of another process's window (nothing is sent to it).
            (unsafe { GetWindowRect(tray, &mut r) } != 0).then_some(r)
        })
        .flatten();
    let dpi = with_app(|app| app.dpi).unwrap_or(96);
    let mut facts = place_facts(PlaceReadings {
        reserving: visible && !options.auto_hide,
        fullscreen,
        monitor: info.rcMonitor,
        work: info.rcWork,
        bar: window,
        windows_taskbar,
        explorer: !tray.is_null(),
        dpi,
        whole_screen: with_app(|app| app.bar_style.is_bar_less()).unwrap_or(false),
    });
    // Only before a correction: does Explorer answer, and (where it decides) is auto-hide on?
    if with_app(|app| app.place_watch.would_correct(&facts)).unwrap_or(false) {
        let answers = explorer::answers(tray);
        facts.answers = Some(answers);
        if answers && needs_state(&facts) {
            facts.windows_autohide = explorer::autohide_now();
        }
    }
    // The work area agrees with the reserving bar: maximized windows still at an older one fit it
    // again. Not with auto-hide, where programs leave rows free for the hidden bar on purpose.
    if visible && !options.auto_hide && info.rcWork.bottom == window.top {
        fit_maximized(info.rcWork, fullscreen);
    }
    let Some(step) = with_app(|app| app.place_watch.step(&facts)) else {
        return;
    };
    if let Some(line) = &step.line {
        log(line);
    }
    match step.action {
        Action::Reassert | Action::Rehide => {
            if step.action == Action::Rehide && in_charge_now() {
                hide_windows_taskbar();
            }
            // Given back and asked for afresh: Windows works the work area out anew (`reposition`
            // registers again: the bar reserves, so its own Auto hide is off).
            appbar::remove(bar);
            reposition(bar);
        }
        Action::Nothing | Action::Agree | Action::Wait | Action::Leave | Action::GiveUp => {}
    }
}

/// What `check_place` read of Windows, before it becomes the rule's facts.
#[derive(Clone, Copy, Default)]
struct PlaceReadings {
    reserving: bool,
    fullscreen: bool,
    monitor: RECT,
    work: RECT,
    bar: RECT,
    windows_taskbar: Option<RECT>,
    explorer: bool,
    dpi: u32,
    /// The 3.1 style: the work area must be the whole screen (`bar_place::Facts::whole_screen`).
    whole_screen: bool,
}

/// `check_place`'s readings as the rule's facts (`bevel_core::bar_place::Facts`); Explorer's answer
/// and its auto-hide setting are not asked yet.
fn place_facts(s: PlaceReadings) -> bevel_core::bar_place::Facts {
    use bevel_core::start_failure::Edges;
    let edges = |r: RECT| Edges { left: r.left, top: r.top, right: r.right, bottom: r.bottom };
    bevel_core::bar_place::Facts {
        reserving: s.reserving,
        fullscreen: s.fullscreen,
        monitor: edges(s.monitor),
        work: edges(s.work),
        bar: edges(s.bar),
        windows_taskbar: s.windows_taskbar.map(edges),
        explorer: s.explorer,
        dpi: s.dpi,
        answers: None,
        windows_autohide: None,
        whole_screen: s.whole_screen,
    }
}

/// Reads the connection (and every 2 s the battery) afresh; true if an icon's picture changed.
fn status_changed(ticks: u32) -> bool {
    with_app(|app| {
        let network = app.network_reader.read();
        // What the style's picture shows (7 and Vista: the signal's bars, never the traffic).
        let look = |n: &bevel_core::status::Network| bevel_core::style_pictures::network_shown(app.bar_style, n);
        let mut changed = look(&network) != look(&app.network);
        app.network = network;
        if ticks.is_multiple_of(REFRESH_TICKS) {
            let power = status::power();
            changed |= power != app.power;
            app.power = power;
        }
        changed
    })
    .unwrap_or(false)
}

fn paint_bar(bar: HWND) {
    let mut ps = PAINTSTRUCT::default();
    // SAFETY: paired BeginPaint/EndPaint on our own window.
    let hdc = unsafe { BeginPaint(bar, &mut ps) };
    let paint_time = perf::enabled().then(|| (Instant::now(), bevel_core::perf::BarLayoutTime::begin()));
    let icons = tray::shown();
    let painted = with_app(|app| {
        // Bevel95's own icons first (Windows' system icons were the first to arrive), then the
        // programs'. The battery's only on a PC with a battery, as in Windows 95 to 2000.
        // Under XP's and 7's styles their own pictures (2026-12-03): XP's speaker and network (its
        // battery pictures are 2000's own), 7's at the scale's size.
        let seven_px = app.seven_native().map_or(16, |d| d.tray_icon());
        let (network, power, speaker) = {
            use bevel_core::style_pictures as sp;
            match app.bar_style {
                theme::BarStyle::Xp => (sp::xp_network(&app.network), bevel_core::status::power_icon(app.era, &app.power), sp::xp_speaker(app.volume_muted)),
                // Vista (2026-12-09): 7's pictures at 16, borrowed (Vista's own not cut yet).
                theme::BarStyle::Seven | theme::BarStyle::Vista => (
                    sp::seven_network(&app.network, seven_px),
                    sp::seven_power(&app.power, seven_px),
                    sp::seven_speaker(app.volume_level, app.volume_muted, seven_px),
                ),
                theme::BarStyle::Classic | theme::BarStyle::Win31 => (
                    bevel_core::status::network_icon(app.era, &app.network),
                    bevel_core::status::power_icon(app.era, &app.power),
                    bevel_core::icons::speaker(app.volume_muted),
                ),
            }
        };
        // Lot 10: with the era's asset pack present, the tray's own
        // pictures are the era's (network/Wi-Fi by state, volume,
        // power), extracted from the person's ISO; without it the
        // code-drawn pictures above stand (the no-pack mode).
        let (network, power, speaker) = {
            let era = match app.bar_style {
                theme::BarStyle::Win31 => bevel_core::era_assets::PackEra::Win31,
                theme::BarStyle::Classic => match app.era {
                    theme::Era::Win98 => bevel_core::era_assets::PackEra::Win98,
                    theme::Era::Win2000 => bevel_core::era_assets::PackEra::Win2000,
                    _ => bevel_core::era_assets::PackEra::Win95,
                },
                theme::BarStyle::Xp => bevel_core::era_assets::PackEra::Xp,
                theme::BarStyle::Vista => bevel_core::era_assets::PackEra::Vista,
                theme::BarStyle::Seven => bevel_core::era_assets::PackEra::Seven,
            };
            let from_pack = |name: String, fallback: Icon| {
                bevel_winkit::era_pack::picture_cached(era, &name)
                    .map(|icon| icon.downscaled(fallback.width))
                    .unwrap_or(fallback)
            };
            (
                from_pack(bevel_core::era_icons::tray_network_name(app.bar_style, &app.network), network),
                from_pack(bevel_core::era_icons::tray_power_name(&app.power), power),
                from_pack(bevel_core::era_icons::tray_volume_name(app.volume_level, app.volume_muted), speaker),
            )
        };
        let mut own: Vec<(tray::Key, Icon)> = vec![(NETWORK_KEY, network)];
        if app.power.battery {
            own.push((POWER_KEY, power));
        }
        // For the box of hidden icons and a drag: Bevel95's own pictures and the speaker drawn
        // for Windows' volume icon.
        app.own_pictures = own.clone();
        app.own_pictures.extend(icons.iter().filter(|i| i.is_volume()).map(|i| (i.key(), speaker.clone())));
        let width = rect_w(&app.monitor);
        let width_1x = app.bar_scale().old_cover(width).max(1);
        let mut fb = Framebuffer::new(width_1x, app.bar_rows(), 0);
        // A dragged button keeps the look it had before the press (raised, or sunken for the
        // window in front); only a press that is not (yet) a drag looks pushed in.
        let dragging = app.press.as_ref().is_some_and(|p| p.dragging) || app.seven_dragging();
        let tasks = app
            .groups
            .iter()
            .enumerate()
            .map(|(i, group)| Task {
                title: group.label.clone(),
                icon: app.group_icon(group),
                state: if app.pressed == Some(i) && app.pressed_inside && !dragging {
                    TaskState::Active
                } else {
                    group.state
                },
            })
            .collect();
        let start_pressed = app.menus.first().is_some_and(popup::Popup::is_start);
        // Windows' volume icon shows the classic speaker (muted or not).
        // The programs' icons are kept at their own size: shrunk to 16 here for the classic
        // looks and XP; under 7 the bar draws each at the scale's size (brief 120).
        let all_pictures: Vec<Option<Icon>> = own
            .iter()
            .map(|(_, icon)| Some(icon.clone()))
            .chain(icons.iter().map(|i| {
                if i.is_volume() {
                    Some(speaker.clone())
                } else if app.seven_native().is_some() {
                    i.picture.clone()
                } else {
                    i.picture.as_ref().map(|p| p.downscaled(16))
                }
            }))
            .collect();
        let all_keys: Vec<tray::Key> = own.iter().map(|(key, _)| *key).chain(icons.iter().map(tray::TrayIcon::key)).collect();
        // Which icons are hidden (GitHub issue 13): each other program's icon by the person's
        // choice (`tray_choice`) and the look's own rule. Bevel95's own speaker, network and
        // battery, and Windows' volume icon drawn as the speaker, always show. In the 95, 98 and
        // 2000 looks a hidden icon is simply not drawn and takes no room; under the 7 style it goes
        // into the box the arrow opens (by default every program's icon, as a fresh Windows 7).
        // Under the XP style an icon left to the rule hides once it has been inactive for
        // `XP_INACTIVE_AFTER_MS` (no click, no new picture or tooltip; PROVISIONAL) while Hide
        // inactive icons is ticked, behind the round arrow at the area's left; a click on the arrow
        // opens the area out to show them all, and it closes again `XP_OPEN_FOR_MS` after the
        // pointer was last over it, or at a second click.
        let seven = app.bar_style == theme::BarStyle::Seven;
        // Icons dragged Windows 7's own way (their order, Bevel95's own and the volume icon in the
        // box): under Aero only; Windows 7 Basic as before Aero came.
        let dragged_way = seven && crate::aero_only::icons_dragged(app.aero_glass());
        // (Vista hides behind its arrow as XP does, 2026-12-09)
        let xp_style = matches!(app.bar_style, theme::BarStyle::Xp | theme::BarStyle::Vista);
        let rule = app.tray_rule();
        let now = Instant::now();
        let inactive_after = Duration::from_millis(bevel_core::tray_choice::XP_INACTIVE_AFTER_MS);
        let mut wake: Option<Instant> = None;
        let hides: Vec<bool> = (0..all_keys.len())
            .map(|i| {
                // Under Aero Bevel95's own icons and Windows' volume icon go into the box only when
                // dragged there (Windows 7's system icons: shown by default); elsewhere they always show.
                let Some(icon) = i.checked_sub(own.len()).map(|k| &icons[k]) else {
                    return dragged_way && crate::tray_choice::own_choice(all_keys[i]).0 == bevel_core::tray_choice::Choice::Hide;
                };
                if icon.is_volume() {
                    return dragged_way && crate::tray_choice::choice_of(icon) == Some(bevel_core::tray_choice::Choice::Hide);
                }
                let Some(rule) = rule else { return false };
                // An icon that cannot be chosen (Windows does not say whose it is) always shows.
                let Some(choice) = crate::tray_choice::choice_of(icon) else { return false };
                let goes = tray::active_since(icon.key()) + inactive_after;
                let hides = rule.hides(choice, now >= goes);
                // An icon that will go inactive later: the bar looks again then.
                if !hides && rule.hides(choice, true) {
                    wake = Some(wake.map_or(goes, |w| w.min(goes)));
                }
                hides
            })
            .collect();
        let (mut on_bar, mut hidden): (Vec<usize>, Vec<usize>) = (0..all_keys.len()).partition(|&i| !hides[i]);
        // Under Aero the icons stand in the order they were dragged into
        // (`tray_choice::order_of`; the others after, as they came, Bevel95's own first).
        if dragged_way {
            let place = |i: &usize| {
                let at = match i.checked_sub(own.len()) {
                    Some(k) => crate::tray_choice::order_of(&icons[k]),
                    None => crate::tray_choice::own_choice(all_keys[*i]).1,
                };
                at.unwrap_or(usize::MAX)
            };
            on_bar.sort_by_key(place);
            hidden.sort_by_key(place);
        }
        app.tray_hidden_by_rule.clear();
        app.tray_hidden_by_rule.extend(hidden.iter().map(|&i| all_keys[i]));
        if hidden.len() != app.tray_hidden_count {
            app.tray_hidden_count = hidden.len();
            log(&format!("notification area: {} icon(s) hidden by the choices and the look's rule", hidden.len()));
        }
        let open_until = app.xp_tray_seen + Duration::from_millis(bevel_core::tray_choice::XP_OPEN_FOR_MS);
        if app.xp_tray_open && (hidden.is_empty() || !xp_style || now >= open_until) {
            app.xp_tray_open = false;
        }
        let xp_open = xp_style && app.xp_tray_open;
        if xp_open {
            on_bar = (0..all_keys.len()).collect();
            wake = Some(wake.map_or(open_until, |w| w.min(open_until)));
        }
        app.xp_tray_wake = if xp_style { wake } else { None };
        // Under the Vista style (2026-12-09) the system's icons stand last, apart from the programs'
        // (the Reference PC: the network, then the speaker; the battery after them, PROVISIONAL).
        let mut system_icons = 0;
        if app.bar_style == theme::BarStyle::Vista {
            let rank = |i: usize| match all_keys[i] {
                k if k == NETWORK_KEY => Some(0),
                k if k == POWER_KEY => Some(2),
                _ => i.checked_sub(own.len()).filter(|&k| icons[k].is_volume()).map(|_| 1),
            };
            let (mut system, programs): (Vec<usize>, Vec<usize>) = on_bar.iter().partition(|&&i| rank(i).is_some());
            system.sort_by_key(|&i| rank(i));
            system_icons = system.len();
            on_bar = programs.into_iter().chain(system).collect();
        }
        let xp_arrow = (xp_style && !hidden.is_empty()).then_some(xp_open);
        let hidden = if seven || (xp_style && !xp_open) { hidden } else { Vec::new() };
        app.tray_hidden = hidden.iter().map(|&i| all_keys[i]).collect();
        let mut state = Bar {
            start_pressed,
            // Both XP and 7 draw hot/pressed artwork from the tracked pointer state (issue 25).
            pointer: app.pointer,
            pointer_down: app.pointer_down,
            glow: app.glow.clone(),
            tasks,
            tray: on_bar.iter().map(|&i| all_pictures[i].clone()).collect(),
            tray_all_shown: hidden.is_empty(),
            tray_box_open: seven && crate::tray_box::is_open(),
            xp_arrow,
            system_icons,
            // Show Clock off: no clock (and without icons, no well either).
            clock: if app.options.show_clock { app.clock.clone() } else { String::new() },
            clock_widest: app.clock_widest.clone(),
            // The battery's percentage beside its icon (Bevel95's own option): only with the
            // icon and while Windows knows the percentage.
            tray_number: own
                .iter()
                .position(|(key, _)| *key == POWER_KEY)
                .filter(|_| app.battery_percent)
                .and_then(|i| Some((i, bevel_core::status::percent_text(&app.power)?))),
            row: app.task_row,
            scroll_pressed: app.scroll_pressed,
            quick_launch: if app.quick_launch_on() {
                let look = app.band_look();
                app.ql.refresh(look);
                Some(app.ql.band(look, app.menus.first().is_some_and(popup::Popup::is_quick_list)))
            } else {
                None
            },
            ..Bar::default()
        };
        // Windows 7's slots (brief 114): Quick Launch's shortcuts pinned, a running program in its
        // pinned place (its program file the shortcut's target), 32×32 pictures, the short date.
        if app.bar_style == theme::BarStyle::Seven {
            let look = app.band_look();
            app.ql.refresh(look);
            let links: Vec<String> = app.ql.shortcuts.iter().map(|s| s.path.display().to_string()).collect();
            let programs: Vec<String> = app.groups.iter().map(|g| g.key.clone()).collect();
            // Only lookups here: the files are read on the store's own thread, which repaints the
            // bar when they arrive (the review of brief 114, finding 2).
            let default = vec![crate::seven_store::DEFAULT_PROGRAM.to_string()];
            crate::seven_store::want(crate::seven_store::Asker::Bar, &[links.clone(), programs.clone(), default].concat());
            let targets: Vec<Option<String>> = links.iter().map(|l| crate::seven_store::program_of(l)).collect();
            let tasks_of = bevel_core::seven_bar::pin_tasks(&targets, &programs);
            // Windows 7's launch feedback, until the program's window takes its slot or its time is up.
            let launch = app.seven_launch.as_ref().and_then(|(link, at)| {
                let k = links.iter().position(|l| l == link).filter(|&k| tasks_of[k].is_none())?;
                let ms = at.elapsed().as_millis().min(u32::MAX as u128) as u32;
                (ms < bevel_core::seven::LAUNCH_END_MS).then(|| (k, bevel_core::seven::launch_look(ms)))
            });
            if launch.is_none() {
                app.seven_launch = None;
            }
            state.seven_launch = launch;
            // Each running program and its slot's id (its shortcut if pinned): pinned or unpinned
            // while it runs, it keeps its place.
            // Under Aero only: Windows 7 Basic keeps no order of its slots, as before Aero came (the
            // order dragged under Aero stays as it was for Aero's next paint).
            let ordered = crate::aero_only::slots_dragged(app.aero_glass());
            if ordered {
                let pairs: Vec<(String, String)> = programs
                    .iter()
                    .enumerate()
                    .map(|(t, p)| (p.clone(), links.iter().zip(&tasks_of).find(|(_, k)| **k == Some(t)).map_or_else(|| p.clone(), |(l, _)| l.clone())))
                    .collect();
                bevel_core::seven_bar::keep_places(&mut app.seven_order, &app.seven_ids, &app.seven_pairs, &pairs);
                app.seven_pairs = pairs;
            }
            // A pinned shortcut the shell gives no picture for shows the default program's (brief
            // 123: never a blank slot).
            state.pinned = links
                .iter()
                .zip(tasks_of)
                .map(|(link, task)| bevel_core::paint::Pinned { icon: crate::seven_store::picture_or_default(link), task })
                .collect();
            // A true 32×32 for every slot (the owner, 2026-11-25): the program file's, else the
            // window's own large one shrunk to 32, and only then its 16×16 doubled.
            state.big_icons = app
                .groups
                .iter()
                .map(|g| {
                    // A window Bevel95 has a classic picture for shows 7's own program picture
                    // (Notepad's, Windows Explorer's), not today's program file's (2026-12-03).
                    app.group_style_picture(g, 32)
                        .or_else(|| crate::seven_store::picture(&g.key))
                        .or_else(|| app.group_big_icon(g).filter(|i| i.width >= 32).map(|i| i.downscaled(32)))
                })
                .collect();
            state.date = if app.options.show_clock { short_date(app.clock_offset) } else { String::new() };
            // Brief 116: each program's windows (a stack).
            state.task_windows = app.groups.iter().map(|g| g.windows.len()).collect();
            // A program's progress on its button: its first window that shows some. Under Aero only
            // (Windows 7 Basic as before Aero came: none drawn, flashes as before).
            if crate::aero_only::progress_drawn(app.aero_glass()) {
                state.task_progress = app.groups.iter().map(|g| g.windows.iter().find_map(|&w| crate::progress::of(w))).collect();
                state.task_flash = app.groups.iter().map(|g| g.windows.iter().find_map(|&w| crate::progress::flash_of(w))).collect();
            }
            // Step 5: at 1.25, 1.5 and 2 the bar as Windows 7 drew those scales, not enlarged.
            state.seven_dpi = app.seven_native().unwrap_or_default();
            state.seven_thick = app.seven_thick_lines;
            // Windows 7's language button, while Windows has several input languages (under Aero
            // only: Windows 7 Basic's bar stays as before Aero came).
            state.language = if app.aero_glass() { crate::language::label() } else { None };
            // The order the person dragged the slots into, of the slots there are now: a program
            // closed since, or a shortcut no longer pinned, loses its place (back, it comes last,
            // as in Windows 7).
            use bevel_core::seven_bar::SlotOf;
            let slot_of = |id: &String| {
                links.iter().position(|l| l == id).map(|k| SlotOf::Pinned(k, None)).or_else(|| programs.iter().position(|p| p == id).map(SlotOf::Task))
            };
            if ordered {
                state.seven_order = app.seven_order.iter().filter_map(slot_of).collect();
            }
            let order = bevel_core::seven_bar::slots(&state);
            let id_of = |s: &SlotOf| match *s {
                SlotOf::Pinned(k, _) => links[k].clone(),
                SlotOf::Task(t) => programs[t].clone(),
            };
            app.seven_ids = order.iter().map(id_of).collect();
            // A pinned slot gone (unpinned): the others slide to their new places, as Windows 7's
            // (under Aero; Basic's slots take their places at once, as before Aero came).
            if ordered && app.seven_drag.is_none() && app.seven_drawn.iter().any(|(_, id)| std::path::Path::new(id).extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk")) && !app.seven_ids.contains(id)) {
                let row: Vec<(i32, i32)> = app.seven_drawn.iter().map(|(r, _)| (r.x, r.w)).collect();
                let keys: Vec<&str> = app.seven_drawn.iter().map(|(_, id)| id.as_str()).collect();
                app.motion.seed(&keys, &row);
                app.motion.slide_ms = tasks::SEVEN_SLIDE_MS;
                if app.motion_on.is_none() {
                    app.motion_on = Some((Instant::now(), 0, 0));
                    crate::frame::start(bar, MOTION);
                }
            }
            if ordered {
                let ids = &app.seven_ids;
                app.seven_order.retain(|id| ids.contains(id));
            }
            // The dragged slot looks held wherever the pointer is (the places under it are others').
            if let Some(d) = app.seven_drag.as_ref().filter(|d| d.grab.is_some())
                && let Some(s) = app.seven_ids.iter().position(|id| *id == d.id).map(|i| order[i])
            {
                state.pointer = Some(match s {
                    SlotOf::Pinned(k, None) => bevel_core::paint::PointerPart::Pinned(k),
                    SlotOf::Pinned(_, Some(t)) | SlotOf::Task(t) => bevel_core::paint::PointerPart::Task(t),
                });
            }
        }
        // Vista's grouped button shows its count and its arrow (2026-12-09).
        if app.bar_style == theme::BarStyle::Vista {
            state.task_windows = app.groups.iter().map(|g| g.windows.len()).collect();
        }
        state.seven_glass = if app.bar_glass() {
            crate::glass::glass_for(bar, &app.placed, &app.monitor, app.seven_color, app.seven_transparency, app.bar_scale())
        } else {
            crate::glass::unwatch();
            None
        };
        if let Some((_, frames, _)) = app.motion_on.as_mut() {
            *frames += 1;
            let layout = paint::bar_layout(app.theme, &app.fonts(), width_1x, &state);
            let now = app.epoch.elapsed().as_millis() as u64;
            // Windows 7's slots shown, the held one where the pointer puts it.
            if app.bar_style == theme::BarStyle::Seven {
                let shown = seven_row(app, &layout);
                let row: Vec<(i32, i32)> = shown.iter().map(|(r, _)| (r.x, r.w)).collect();
                let keys: Vec<&str> = shown.iter().map(|(_, id)| id.as_str()).collect();
                let dragged = app.seven_drag.as_ref().and_then(|d| {
                    let at = shown.iter().position(|(_, id)| *id == d.id)?;
                    tasks::drag_step_to(&row, at, d.grab?, app.bar_scale().old(app.drag_x), seven_drag_end(&layout)).map(|(_, left)| (at, left))
                });
                state.task_x = app.motion.frame(&keys, &row, dragged, now);
                state.task_on_top = dragged.map(|(at, _)| at);
            }
            let row: Vec<(i32, i32)> = layout.tasks.iter().map(|r| (r.x, r.w)).collect();
            let first = layout.first_task;
            // The dragged button: where the pointer puts it in the row shown.
            let dragged = app
                .press
                .as_ref()
                .filter(|p| p.dragging)
                .zip(app.pressed.and_then(|at| at.checked_sub(first)))
                .and_then(|(p, at)| {
                    tasks::drag_step(&row, at, p.grab, app.bar_scale().old(app.drag_x)).map(|(_, left)| (at, left))
                });
            let keys: Vec<&str> = app.groups.iter().skip(first).take(row.len()).map(|g| g.key.as_str()).collect();
            if app.bar_style != theme::BarStyle::Seven {
                state.task_x = app.motion.frame(&keys, &row, dragged, now);
                state.task_on_top = dragged.map(|(at, _)| at);
            }
        }
        let finals = final_pictures(app, &mut state, width_1x);
        let bar_scale = app.bar_scale();
        // XP above size 1 upscaled (brief 121): the parts with masters drawn again at the size.
        let upscaled = app.bar_style == theme::BarStyle::Xp && app.xp_upscaled && bar_scale.quarters() > 4;
        let (layout, ops) = if upscaled {
            bevel_core::xp4::record(|| paint::paint_bar(&mut fb, app.theme, &app.fonts(), &state))
        } else {
            (paint::paint_bar(&mut fb, app.theme, &app.fonts(), &state), Vec::new())
        };
        app.task_row = layout.scroll.map_or(0, |s| s.row); // within the rows there are now
        // Under 7 above 2 (2026-12-08) the live pictures are drawn at the measured size and
        // enlarged with the bar: one consistent picture.
        let final_scale = app.final_scale();
        if final_scale != bar_scale {
            for (r, icon) in &finals {
                paint::draw_final_icon(&mut fb, final_scale, *r, icon);
            }
        }
        if let Some((start, layout_time)) = paint_time {
            let elapsed = start.elapsed();
            let layout = layout_time.finish();
            perf::record(Metric::BarLayout, layout);
            perf::record(Metric::BarPaint, elapsed.saturating_sub(layout));
        }
        let present = perf::timer(Metric::BarPresent);
        let mut screen = if upscaled { bevel_core::xp4::upscale(&fb, &ops, bar_scale) } else { bar_scale.enlarge(&fb) };
        // XP's and 7's live pictures at their final size over the enlarged bar (the owner,
        // 2026-11-25: a deliberate exception to "paint at 1x and enlarge").
        if final_scale == bar_scale {
            for (r, icon) in &finals {
                paint::draw_final_icon(&mut screen, bar_scale, *r, icon);
            }
        }
        blit(hdc, &screen, width);
        drop(present);
        // Where the icons and the well are on the screen: for programs that ask where their
        // icon is, and for the stand-in windows (only moved when that changed).
        app.tray_keys = on_bar.iter().map(|&i| all_keys[i]).collect();
        let (s, x0, y0) = (bar_scale, app.placed.left, app.placed.top);
        let on_screen = |r: Rect| RECT { left: x0 + s.at(r.x), top: y0 + s.at(r.y), right: x0 + s.at(r.right()), bottom: y0 + s.at(r.bottom()) };
        let mut rects: Vec<(tray::Key, RECT)> = app.tray_keys.iter().zip(&layout.tray).map(|(k, r)| (*k, on_screen(*r))).collect();
        // A hidden icon is where its box shows it, or else at the arrow (brief 125: for programs
        // that ask where their icon is; PROVISIONAL).
        let arrow = layout.tray_arrow.map(on_screen);
        rects.extend(app.tray_hidden.iter().filter_map(|k| {
            let r = crate::tray_box::cell_on_screen(*k).map(|r| RECT { left: r.x, top: r.y, right: r.right(), bottom: r.bottom() }).or(arrow)?;
            Some((*k, r))
        }));
        let well = on_screen(layout.well);
        let moved = app.stand_in.is_none_or(|(b, w)| !same_rect(&b, &app.placed) || !same_rect(&w, &well));
        if moved {
            app.stand_in = Some((app.placed, well));
        }
        // The band as it was laid out: the pictures wanted, 98's scroll position kept within it,
        // 2000's band grown by icons arriving (`quick_launch::State::shown`).
        let look = app.band_look();
        app.ql.shown(look, layout.quick.as_ref());
        app.seven_drawn = if app.bar_style == theme::BarStyle::Seven { seven_row(app, &layout) } else { Vec::new() };
        app.shown_tasks = app.groups.iter().map(|g| g.windows.clone()).collect();
        app.layout = Some(layout);
        (rects, well, moved.then_some(app.placed))
    });
    // SAFETY: see above.
    unsafe {
        EndPaint(bar, &ps);
        if painted.is_none() {
            PostMessageW(bar, WM_REPAINT, 0, 0);
        }
    }
    // The Vista orb's rows above the bar follow its state (2026-12-09).
    crate::orb_cap::sync();
    if let Some((rects, well, moved)) = painted {
        tray::set_screen_rects(rects, well);
        if let Some(placed) = moved {
            tray::place(placed, well);
        }
        // Aero just turned off another way (the screen's DPI changed the size): everything of it stops.
        aero_check(false);
        // An open box of hidden icons follows what is hidden now (brief 125).
        crate::tray_box::follow();
        // An open Aero flyout takes its glass once it is read.
        crate::seven_volume::follow();
        crate::seven_network::follow();
        // The first paint in the XP or 7 style: the Start menu's large pictures are asked for
        // before it first opens (brief 125).
        static ASKED: AtomicBool = AtomicBool::new(false);
        if with_app(|app| app.bar_style.is_later()).unwrap_or(false) && !ASKED.swap(true, Ordering::SeqCst) {
            ask_start_pictures_now();
        }
    }
}

/// Under the XP and 7 styles: the Start menu's program rows' large pictures asked for now, in the
/// background (`popup::ask_start_pictures`): the pinned programs (Quick Launch's shortcuts) and the
/// programs started most often (brief 125). Nothing under the classic looks.
pub fn ask_start_pictures_now() {
    let pinned = with_app(|app| {
        if !app.bar_style.is_later() {
            return None;
        }
        let look = app.band_look();
        app.ql.refresh(look);
        Some(app.ql.shortcuts.iter().map(|s| s.path.display().to_string()).collect::<Vec<_>>())
    })
    .flatten();
    let Some(pinned) = pinned else { return };
    let often: Vec<String> = crate::often::top(12).into_iter().map(|(_, t)| t).collect();
    popup::ask_start_pictures(&pinned, &often);
}

/// What the box of hidden icons needs to open (brief 125), under the 7 style with icons hidden:
/// its scale and the factor its picture is enlarged by (above 2, 2026-12-08; else 1), the hidden
/// icons in their order, the column it is centred on (the arrow's picture's middle, on the
/// screen), the bar's top row and the screen.
pub fn tray_box_anchor() -> Option<(bevel_core::seven::Dpi, Scale, Vec<tray::Key>, i32, i32, Rect)> {
    with_app(|app| {
        let dpi = app.seven_menu_dpi()?;
        if app.bar_style != theme::BarStyle::Seven || app.tray_hidden.is_empty() {
            return None;
        }
        let arrow = app.layout.as_ref()?.tray_arrow?;
        let s = app.bar_scale();
        let centre = app.placed.left + s.at(bevel_core::seven::overflow_centre(app.seven_native().unwrap_or_default(), arrow.x));
        let m = app.monitor;
        Some((dpi, app.seven_factor(), app.tray_hidden.clone(), centre, app.bar_top_on_screen(), Rect::new(m.left, m.top, rect_w(&m), rect_h(&m))))
    })
    .flatten()
}

/// Under the 7 style, where the flyout of Bevel95's speaker (`volume`) or network icon stands: the
/// scale, the picture's enlargement (as `tray_box_anchor`), the icon's middle column on the screen,
/// the bar's top and the monitor.
pub fn seven_flyout_anchor(volume: bool) -> Option<(bevel_core::seven::Dpi, Scale, i32, i32, Rect)> {
    with_app(|app| {
        // Vista shares the Aero tray flyouts (2026-12-23): its own
        // anchor at the same measured sizes, never Windows 11's.
        if !matches!(app.bar_style, theme::BarStyle::Seven | theme::BarStyle::Vista) {
            return None;
        }
        let dpi = app.seven_menu_dpi().unwrap_or_else(|| bevel_core::seven::enlarged(app.scale.quarters()).0);
        let i = app.tray_keys.iter().position(|&k| if volume { tray::is_volume(k) } else { k == NETWORK_KEY })?;
        let r = *app.layout.as_ref()?.tray.get(i)?;
        let centre = app.placed.left + app.bar_scale().at(r.x + (r.w - 1) / 2);
        let m = app.monitor;
        Some((dpi, app.seven_factor(), centre, app.bar_top_on_screen(), Rect::new(m.left, m.top, rect_w(&m), rect_h(&m))))
    })
    .flatten()
}

/// The well, the arrow and the bar's icons on the screen (`tray_on_screen`).
pub type TrayOnScreen = (Rect, Option<Rect>, Vec<(tray::Key, Rect)>);

/// Under the 7 style, the notification area on the screen, for a drag of its icons (GitHub issue
/// 13): the well, the hidden icons' arrow (while there is one), and the icons on the bar, left to
/// right, each its picture's place.
pub fn tray_on_screen() -> Option<TrayOnScreen> {
    with_app(|app| {
        let l = app.layout.as_ref().filter(|_| app.bar_style == theme::BarStyle::Seven)?;
        let (s, x0, y0) = (app.bar_scale(), app.placed.left, app.placed.top);
        let on_screen = |r: Rect| Rect::new(x0 + s.at(r.x), y0 + s.at(r.y), s.at(r.right()) - s.at(r.x), s.at(r.bottom()) - s.at(r.y));
        Some((on_screen(l.well), l.tray_arrow.map(on_screen), app.tray_keys.iter().zip(&l.tray).map(|(k, r)| (*k, on_screen(*r))).collect()))
    })
    .flatten()
}

/// The picture the bar draws for Bevel95's own icon or Windows' volume icon `key` (`None` for
/// another program's: its own picture).
pub fn own_picture(key: tray::Key) -> Option<Icon> {
    with_app(|app| app.own_pictures.iter().find(|(k, _)| *k == key).map(|(_, p)| p.clone())).flatten()
}

/// A click on Bevel95's own icon or Windows' volume icon `key`, from the bar or the box: its
/// flyout or menu. False for another program's icon.
pub fn own_click(key: tray::Key, button: tray::Button) -> bool {
    let bar = BAR_HWND.load(Ordering::SeqCst) as HWND;
    if tray::is_volume(key) {
        speaker_click(bar, button);
    } else if key == NETWORK_KEY || key == POWER_KEY {
        status_click(bar, key, button);
    } else {
        return false;
    }
    true
}

/// Vista/7 Aero on, with transparency and window glass (Athrio,
/// 2026-12-21: "Tem que ter Aero do Windows Vista também ao extrair"):
/// building the Vista (or 7) pack turns Aero on even if it was ticked
/// off, saved to settings.txt, so the bar, Start menu and our own
/// windows take the measured OpenGlass-style glass at once. No system
/// file is touched and nothing is injected: the glass is our own
/// windows' painting over a captured, blurred backdrop.
fn enable_aero() {
    let changed = with_app(|app| {
        let was = (app.seven_aero, app.seven_transparency, app.glass.enabled);
        app.seven_aero = true;
        app.seven_transparency = true;
        app.glass.enabled = true;
        was != (true, true, true)
    })
    .unwrap_or(false);
    if changed {
        save_setting("seven_aero", "yes");
        save_setting("seven_transparency", "yes");
        save_setting("glass", "yes");
        log("ISO request: Vista/7 pack built; Aero glass on");
    }
    aero_check(true);
}

/// The ISO selection applies (Athrio, 2026-12-22: "O seletor de ISOs
/// não está fazendo mudar tudo do Windows ao clicar em escolher as
/// ISOs, nada"): the active era takes over the whole desktop at once
/// -- its look (bar, Start menu, windows, tray, clock, Alt-Tab,
/// gadgets follow the look), the classic desktop switched on with the
/// era's classic wallpaper from its pack, Aero on for Vista/7, the
/// era's startup sound, and every program told to read the look
/// again. Saved in settings.txt, so the next start wears it too. No
/// system file is touched. Even when that era already stood, the
/// desktop/Aero/reload still happen, so choosing its ISO again is
/// never a no-op.
fn apply_iso_era(bar: HWND, pack_era: bevel_core::era_assets::PackEra) {
    let (era, style) = pack_era.look();
    crate::era_assets::forget();
    bevel_winkit::era_pack::forget();
    bevel_winkit::era_pack::refresh_desktop_pack(pack_era);
    if matches!(pack_era, bevel_core::era_assets::PackEra::Vista | bevel_core::era_assets::PackEra::Seven) {
        enable_aero();
    }
    set_era(bar, era, style);
    set_desktop(true);
    sync_desktop();
    repaint();
    kit::tell_programs_look_changed();
    properties_window::look_changed();
    crate::era_assets::play(pack_era, bevel_core::era_assets::SOUND_STARTUP);
    // The era's sounds replace the host's too (Athrio, 2026-12-22),
    // unless the person turned that off in Settings.
    if with_app(|app| app.host_sounds).unwrap_or(true) {
        crate::era_sounds::apply(pack_era);
    }
    log(&format!(
        "ISO request: {} applied -- bar, desktop, wallpaper, windows and sounds from its ISO",
        pack_era.dir()
    ));
}

/// Every pack switched off ("Without any ISO"): the era that stands
/// reloads reduced at once, instead of keeping pack art until restart.
fn reload_iso_era() {
    // Without any ISO the host sounds come back exactly.
    crate::era_sounds::restore();
    crate::era_assets::forget();
    bevel_winkit::era_pack::forget();
    if let Some((era, style)) = with_app(|app| (app.era, app.bar_style)) {
        bevel_winkit::era_pack::refresh_desktop_pack(bevel_core::era_assets::PackEra::of(era, style));
    }
    repaint();
    sync_desktop();
    kit::tell_programs_look_changed();
    properties_window::look_changed();
    log("ISO request: no ISO; the era reloads reduced");
}

/// Paints the bar again (a choice of notification icons changed: GitHub issue 13).
pub fn repaint() {
    let bar = BAR_HWND.load(Ordering::SeqCst) as HWND;
    if !bar.is_null() {
        // SAFETY: our own window; only queues a repaint.
        unsafe { InvalidateRect(bar, null(), 0) };
    }
}

/// Whether Bevel95's bar hides itself (its own auto-hide setting).
pub fn auto_hides() -> bool {
    with_app(|app| app.options.auto_hide).unwrap_or(false)
}

/// Whether a new tooltip of the icon with `key` changes what the bar draws: only under the XP style,
/// and only for an icon hidden at the last paint (it becomes active again and may come back, or
/// take the round arrow away). Under the other styles, and for an icon on the bar, nothing.
pub fn tooltip_shows_again(key: tray::Key) -> bool {
    with_app(|app| matches!(app.bar_style, theme::BarStyle::Xp | theme::BarStyle::Vista) && app.tray_hidden_by_rule.contains(&key)).unwrap_or(false)
}

/// The icons hidden in the box now (brief 125).
pub fn tray_hidden() -> Vec<tray::Key> {
    with_app(|app| app.tray_hidden.clone()).unwrap_or_default()
}

/// The pointer is on an icon of the box of hidden icons, or left it (brief 125): its program
/// hears of it and its tooltip shows as for an icon on the bar.
pub fn box_hover(key: Option<tray::Key>) {
    set_hover(BAR_HWND.load(Ordering::SeqCst) as HWND, key.map(Hover::Tray));
}

/// A press on an icon of the box takes the tooltip away, as on the bar (brief 125).
pub fn box_press() {
    hide_tip(BAR_HWND.load(Ordering::SeqCst) as HWND);
}

/// The live program pictures drawn at their final size over the enlarged bar, under XP's and 7's
/// styles above size 1 (the owner, 2026-11-25: "icons at 2x on 7" looked enlarged): each box's
/// true picture of `Scale::rect(box)`'s size, from the store (a shortcut's or a program file's,
/// read off the bar's thread) or the window's own large one; those found are put in
/// `Bar::drawn_later`, so the 1x painting leaves them out. A box with no picture that large keeps
/// its enlarged 1x one. The classic looks never get here.
fn final_pictures(app: &App, state: &mut Bar, width_1x: i32) -> Vec<(Rect, Icon)> {
    use bevel_core::paint::LiveIcon;
    use crate::seven_store::{self, Asker};
    // Also at size 1 (the owner, 2026-11-25: "1x still isn't what I'd expect"): the shell's own
    // small pictures come at the screen's scale and were shrunk crudely; these are averaged.
    // The classic looks never touch the store (brief 115; `seven_store::set_later`).
    if !app.bar_style.is_later() {
        return Vec::new();
    }
    let boxes = paint::live_icon_boxes(app.theme, &app.fonts(), width_1x, state);
    let mut wanted: Vec<(String, i32)> = Vec::new();
    let mut out = Vec::new();
    for (which, r) in boxes {
        let side = app.final_scale().rect(r).w;
        let window = |t: usize| app.groups.get(t).and_then(|g| app.group_big_icon(g)).filter(|i| i.width >= side);
        let mut file = |path: String| {
            let found = seven_store::picture_at(&path, side);
            wanted.push((path, side));
            found
        };
        let picture = match which {
            LiveIcon::Pinned(k) => app.ql.shortcuts.get(k).and_then(|s| file(s.path.display().to_string())),
            // XP's Quick Launch: a built-in icon's XP picture at the final size above size 1
            // (`xp_icons`' rule; at size 1 the band's own, as XP drew it), the person's shortcut's
            // own from the store, as a task button's program file.
            LiveIcon::Quick(i) => match app.ql.items.get(i) {
                Some(bevel_core::quick_launch::Item::Builtin(b)) if side > 16 => {
                    Some(bevel_core::xp_icons::icon(bevel_core::quick_launch::xp_picture(*b), side))
                }
                Some(bevel_core::quick_launch::Item::Builtin(_)) => None,
                Some(bevel_core::quick_launch::Item::Shortcut(k)) => app.ql.shortcuts.get(*k).and_then(|s| file(s.path.display().to_string())),
                None => None,
            },
            LiveIcon::Task(t) if app.groups.get(t).is_some_and(|g| app.group_is_classic(g)) => {
                app.groups.get(t).and_then(|g| app.group_style_picture(g, side))
            }
            LiveIcon::Task(t) if app.bar_style == theme::BarStyle::Seven => {
                let key = app.groups.get(t).map(|g| g.key.clone()).filter(|k| seven_store::is_file(k));
                key.and_then(&mut file).or_else(|| window(t))
            }
            // XP: a window Bevel95 shows a classic picture for has its own above (XP's); else the
            // program file's picture, else the window's own large one.
            LiveIcon::Task(t) => {
                let group = app.groups.get(t);
                if group.is_none() {
                    None
                } else {
                    let key = group.map(|g| g.key.clone()).filter(|k| seven_store::is_file(k));
                    key.and_then(&mut file).or_else(|| window(t))
                }
            }
        };
        if let Some(p) = picture {
            state.drawn_later.push(which);
            out.push((r, p));
        }
    }
    seven_store::want_sized(Asker::BarSized, &wanted);
    out
}

/// Carries out a chosen menu entry (`code`: its `BarCommand::code`).
fn run_command(bar: HWND, code: usize, shift: bool) {
    let Some(command) = BarCommand::from_code(code) else {
        return;
    };
    // Under XP and 7 a switch nobody sees there would only surprise at the way back (the review
    // of brief 112, finding 4: it put back deleted icons); every route to it, the menus' and
    // Quick Search's (the review of brief 114, finding 5).
    if let Some(what) = command.shows_nothing_under(with_app(|app| app.bar_style).unwrap_or_default())
        && xp_refuses(what)
    {
        return;
    }
    let ours = with_app(|app| app.ours).unwrap_or(false);
    // Windows 3.1 always shows its desktop: switching the classic desktop writes nothing then.
    if matches!(command, BarCommand::DesktopOn | BarCommand::DesktopOff) && with_app(|app| app.bar_style.is_bar_less()).unwrap_or(false) {
        log("menu: the classic desktop's switch does nothing under the Windows 3.1 style");
        return;
    }
    match command {
        BarCommand::AdjustDateTime => datetime_window::open(),
        BarCommand::SwitchToWindowsTaskbar if !ours => log("menu: switch to the Windows taskbar: it shows already"),
        BarCommand::SwitchToWindowsTaskbar => {
            log("menu: switch to the Windows taskbar");
            show_windows_taskbar(bar);
        }
        BarCommand::SwitchToBevel95 if ours => log("menu: switch to Bevel95: its bar shows already"),
        BarCommand::SwitchToBevel95 => {
            log("switching back to Bevel95 (its notification icon's menu)");
            show_ours(bar);
        }
        BarCommand::Properties => properties_window::open(),
        // Windows 3.1's Task List (Program Manager's Switch To...), centred as Ctrl+Esc opens it.
        BarCommand::TaskList if ours && with_app(|app| app.bar_style.is_bar_less()).unwrap_or(false) => crate::task_list::open(None),
        BarCommand::TaskList => log("menu: the Task List belongs to the Windows 3.1 style"),
        BarCommand::Settings => properties_window::open_settings(),
        BarCommand::AddIsos => crate::iso_setup::open_always(),
        BarCommand::Find => open_find(),
        BarCommand::Run => dialogs::open(DialogKind::Run),
        BarCommand::ShutDown => dialogs::open(DialogKind::ShutDown),
        // Under XP's style (the owner, 2026-11-30: "I still can't launch it from quick search in
        // XP"): XP's Windows Explorer opened My Documents with Folders on (the survey, section 9),
        // in Bevel95's XP folder window, or Windows' own with `xp_folders = windows`.
        BarCommand::Explorer if start_menu::own_programs_hidden() => xp_explorer(),
        BarCommand::Explorer => match start_menu::own_program_target("folders.exe") {
            Some(target) => window_list::launch(&target),
            None => log("Quick Search: the folder windows' program is missing"),
        },
        BarCommand::MyComputer => desktop::open_item("::my-computer".into()),
        BarCommand::MyDocuments => match start_menu::documents_folder() {
            // (as the desktop's My Documents opens: the look's rule, under XP the XP window)
            Some(d) => desktop::open_item(d.display().to_string()),
            None => log("Quick Search: My Documents has no folder"),
        },
        BarCommand::AddRemovePrograms => crate::appwiz_window::open(),
        BarCommand::Cascade | BarCommand::ShowStacked | BarCommand::ShowSideBySide => {
            let how = match command {
                BarCommand::Cascade => bevel_core::bar_menu::Arrange::Cascade,
                BarCommand::ShowStacked => bevel_core::bar_menu::Arrange::Stacked,
                _ => bevel_core::bar_menu::Arrange::SideBySide,
            };
            let windows: Vec<u64> = with_app(|app| app.groups.iter().flat_map(|g| g.windows.iter().copied()).collect()).unwrap_or_default();
            window_list::arrange(&windows, how);
        }
        BarCommand::UndoArrange => window_list::undo_arrange(),
        BarCommand::ShowDesktop => quick_launch::show_desktop(),
        BarCommand::PeekAtDesktop => {
            let on = !with_app(|app| app.seven_peek).unwrap_or(true);
            with_app(|app| app.seven_peek = on);
            save_setting("seven_peek", if on { "yes" } else { "no" });
        }
        BarCommand::TaskManager => window_list::launch(&bevel_winkit::shell::system_program("Taskmgr.exe")),
        // As the 7 box's "Customize..." line.
        BarCommand::CustomizeIcons => {
            properties_window::open_settings_on(bevel_core::properties::Page::OwnTaskbar);
            crate::notify_window::open::<true>();
        }
        // (Windows 7's opened its Libraries)
        BarCommand::OpenWindowsExplorer => window_list::launch("shell:Libraries"),
        BarCommand::StartMenuProperties => properties_window::open_on(bevel_core::properties::Page::StartMenuPrograms),
        BarCommand::DesktopOn => set_desktop(true),
        BarCommand::DesktopOff => set_desktop(false),
        BarCommand::About => {
            popup::close(false);
            about_window::open();
        }
        // The latest release page in the person's browser, as About's button opens it (brief 100).
        BarCommand::CheckForUpdates => {
            popup::close(false);
            about_window::open_page(bevel_core::about::Part::Updates);
        }
        // The Patreon page in the person's own browser, as About's Support button (brief 125).
        BarCommand::Support => {
            popup::close(false);
            about_window::open_page(bevel_core::about::Part::Support);
        }
        BarCommand::QuickLaunch => {
            let on = with_app(|app| app.quick_launch_on()).unwrap_or(false);
            set_quick_launch(!on);
        }
        BarCommand::QuickLaunchClose => set_quick_launch(false),
        BarCommand::QuickLaunchOpen => quick_launch::open_folder(),
        BarCommand::QuickLaunchRefresh => quick_launch::read_again(),
        BarCommand::Restart => restart(bar),
        BarCommand::Exit if shift => restart(bar),
        BarCommand::Exit => {
            log("menu: exit");
            // SAFETY: our own window; WM_DESTROY does the cleanup.
            unsafe { DestroyWindow(bar) };
        }
    }
}

/// Opens Find (or brings it forward), as the bar's own window, after any menu of ours is gone.
fn open_find() {
    popup::close(false);
    volume_popup::close(false);
    crate::seven_network::close(false);
    find_window::open();
}

/// Every save of the bar's settings.txt (`state_file::change_settings`). A save refused because a
/// portable copy's settings.txt has lost its first line is no longer silent: once per run the bar
/// says so on screen, in the look's own message window (the fourth safety review of 2026-11-18,
/// C1), at its next tick (`show_settings_notice`), not in the middle of what saved.
fn change_settings(path: &std::path::Path, f: impl FnOnce(&str) -> String) -> std::io::Result<()> {
    // While the welcome is open every save is held in memory (`crate::welcome_window::Hold`):
    // nothing is written before its OK.
    let Some(f) = crate::welcome_window::hold_change(f) else {
        return Ok(());
    };
    let result = state_file::change_settings(path, f);
    if let Err(e) = &result
        && state_file::is_not_ours(e)
    {
        let _ = SETTINGS_NOTICE.compare_exchange(0, 1, Ordering::SeqCst, Ordering::SeqCst);
    }
    result
}

/// The notice that the settings could not be saved: 0 none yet, 1 to be shown, 2 shown (once per run).
static SETTINGS_NOTICE: AtomicU32 = AtomicU32::new(0);

/// The notice's words. PROVISIONAL.
const SETTINGS_NOTICE_TEXT: &str = concat!(
    bevel_core::product_name!(),
    " could not save your settings: the first line \"# Bevel95 settings\" is missing from settings.txt next to the \
     program, so ",
    bevel_core::product_name!(),
    " cannot tell that the file is its own and does not write it.\n\nPut that line back as the first line of the file \
     to save settings again. Until then a change holds only until ",
    bevel_core::product_name!(),
    " ends."
);

/// Shows the notice (the bar's tick), once per run.
fn show_settings_notice() {
    if SETTINGS_NOTICE.compare_exchange(1, 2, Ordering::SeqCst, Ordering::SeqCst).is_ok() {
        log("settings.txt could not be saved (its mark is missing): the look's message says so (once per run)");
        crate::confirm_window::message(bevel_core::about::NAME, SETTINGS_NOTICE_TEXT);
    }
}

/// Writes one setting into settings.txt, keeping everything else in the file as it was.
fn save_setting(key: &str, value: &str) {
    let path = data_dir().join("settings.txt");
    if let Err(e) = change_settings(&path, |text| config::with_setting(text, key, value))
        && !state_file::already_logged(&e)
    {
        log(&format!("could not save {key} to {}: {e}", crate::log::path_kind(&path)));
    }
}

/// Takes one setting's line out of settings.txt (its default decides again), keeping everything
/// else in the file as it was.
fn forget_setting(key: &str) {
    let path = data_dir().join("settings.txt");
    if let Err(e) = change_settings(&path, |text| config::without_setting(text, key))
        && !state_file::already_logged(&e)
    {
        log(&format!("could not take {key} out of {}: {e}", crate::log::path_kind(&path)));
    }
}

/// The wParam and lParam of `WM_BAR_SIZE` for `scale`: in quarters.
pub fn size_message(scale: Scale) -> (usize, isize) {
    (scale.quarters() as usize, 4)
}

/// The size a `WM_BAR_SIZE` asks for: wParam a whole size (lParam 0) or quarters (lParam 4),
/// from 1 to 8; anything else is no size.
fn size_of_message(wparam: usize, lparam: isize) -> Option<Scale> {
    let quarters = match lparam {
        0 => i32::try_from(wparam).ok()?.checked_mul(4)?,
        4 => i32::try_from(wparam).ok()?,
        _ => return None,
    };
    (bevel_core::scale::MIN_QUARTERS..=bevel_core::scale::MAX_QUARTERS).contains(&quarters).then(|| Scale::from_quarters(quarters))
}

/// `WM_BAR_SIZE`'s lParam for the Size question's answers (wParam its ticket): keep the size, or
/// go back to the one before. Posted by the question's own actions, so that the size changes
/// only once the question's window has gone.
const SIZE_KEEP: isize = 8;
const SIZE_BACK: isize = 9;

/// The Size menu and Quick Search (`WM_BAR_SIZE`): a whole size at once and saved (`set_size`);
/// a size between whole numbers is put on at once, so the person sees it, but saved only after
/// Yes to the look's question; No, closing it, or the bar ending or changing its look while it is
/// open goes back to the size before, and nothing is saved. It asks every time, also from
/// another such size.
fn choose_size(bar: HWND, scale: Scale) {
    // Faithful sizes go on and are saved at once: the whole ones, under the 7 style every size
    // (`bar_menu::faithful`; brief 118).
    let style = with_app(|app| app.bar_style).unwrap_or_default();
    let faithful = bar_menu::faithful(style, Scale::from_quarters(scale.quarters()));
    if faithful {
        set_size(bar, scale);
        return;
    }
    let chosen = with_app(|app| {
        let chosen = app.size_asking.choose_as(app.scale_setting, scale, false);
        if let bar_menu::SizeChosen::Ask(scale, _) = chosen {
            app.scale_setting = Some(scale);
        }
        chosen
    });
    let Some(bar_menu::SizeChosen::Ask(scale, ticket)) = chosen else {
        return;
    };
    log(&format!("size: {scale}x, on until the question is answered"));
    size_changed(bar);
    let bar_id = bar as usize; // the window's id travels in the closures as a number
    let answer = move |keep: bool| -> Box<dyn FnOnce()> {
        Box::new(move || {
            // SAFETY: posting to the bar's own window (gone: the post fails harmlessly).
            unsafe { PostMessageW(bar_id as HWND, WM_BAR_SIZE.id(), ticket, if keep { SIZE_KEEP } else { SIZE_BACK }) };
        })
    };
    crate::confirm_window::ask_choice(bevel_core::delete_confirm::Question::KeepSize, false, answer(true), answer(false));
}

/// The Size question's answer (`choose_size`); an answer of an older question does nothing.
fn size_answered(bar: HWND, ticket: usize, keep: bool) {
    let answer = with_app(|app| {
        let answer = app.size_asking.answer(ticket, keep)?;
        if let bar_menu::SizeAnswer::Back(before) = answer {
            app.scale_setting = before;
        }
        Some(answer)
    });
    match answer.flatten() {
        Some(bar_menu::SizeAnswer::Keep(scale)) => {
            let style = with_app(|app| {
                let style = app.bar_style;
                app.style_scales.set_scale_of(style, Some(scale));
                style
            })
            .unwrap_or_default();
            save_setting(config::scale_key(style), &scale.label());
            log(&format!("size: {scale}x kept"));
            // Bevel95's other programs read the size from settings.txt: now it is there.
            kit::tell_programs_look_changed();
        }
        Some(bar_menu::SizeAnswer::Back(_)) => {
            log("size: back to the size before (the question was not answered Yes); nothing saved");
            size_changed(bar);
        }
        None => {}
    }
}

/// Switches to a new scale at once and remembers it in settings.txt (a whole size from the Size
/// menu, Bevel95 Settings' OK or Apply). A Size question still open is closed: its size is gone.
fn set_size(bar: HWND, scale: Scale) {
    let scale = Scale::from_quarters(scale.quarters());
    if with_app(|app| app.size_asking.forget()).unwrap_or(false) {
        bevel_winkit::confirm::close_asked();
    }
    // The size of the bar style in use, in its own line (the owner, 2026-11-25).
    let style = with_app(|app| {
        app.scale_setting = Some(scale);
        app.style_scales.set_scale_of(app.bar_style, Some(scale));
        app.bar_style
    })
    .unwrap_or_default();
    save_setting(config::scale_key(style), &scale.label());
    log(&format!("size: {scale}x ({})", config::scale_key(style)));
    size_changed(bar);
}

/// Bevel95 Settings: a size between whole numbers is drawn another way from now on, remembered
/// in settings.txt (at a whole size nothing shows of it).
fn set_scaling(bar: HWND, way: bevel_core::scale::Way) {
    with_app(|app| app.scaling = way);
    save_setting("scaling", way.setting());
    log(&format!("a size between whole numbers is drawn {} now", way.setting()));
    size_changed(bar);
}

/// After a change of the size or of its way of drawing: the bar, its desktop and every program
/// of Bevel95's take it.
fn size_changed(bar: HWND) {
    reposition_anew(bar);
    refresh(bar);
    // Aero is drawn at 100% only: the new size may have turned it off (the sheets follow in
    // `look_changed` below).
    aero_check(true);
    // Bevel95's other programs take the new size too: they read settings.txt again.
    kit::tell_programs_look_changed();
    // So do Taskbar Properties and Bevel95 Settings, if they are open.
    properties_window::look_changed();
    find_window::look_changed();
    about_window::look_changed();
    crate::display_window::look_changed();
    crate::welcome_window::look_changed();
    crate::iso_setup::look_changed();
}

/// Theme menu: switches to another look at once (its colors, sizes and font) and remembers
/// it in settings.txt.
fn set_era(bar: HWND, era: Era, style: theme::BarStyle) {
    set_era_saving(bar, era, style, true);
}

/// Whether Aero is on now: the one meaning everywhere (`App::aero_glass`: the 7 style, Aero ticked,
/// at every size). Not to be called inside `with_app`.
pub(crate) fn aero_now() -> bool {
    with_app(|app| app.aero_glass()).unwrap_or(false)
}

/// The Aero tray flyouts (volume/network) stand under Vista as under
/// 7 when Aero is ticked (2026-12-23); XP keeps its classic volume
/// control and era panels, classic looks theirs.
/// Plays the era's volume ding at the level just set (XP/Vista/7).
pub fn ding_volume() {
    if let Some(style) = with_app(|app| app.bar_style) {
        crate::era_assets::play_volume_ding(style);
    }
}

pub(crate) fn tray_aero_now() -> bool {
    with_app(|app| app.bar_glass()).unwrap_or(false)
}

/// Snapshot for the era battery/network panels: era, network, power,
/// monitor rect and the bar's top on screen.
pub fn tray_snapshot() -> Option<(
    bevel_core::era_tray::TrayEra,
    bevel_core::status::Network,
    bevel_core::status::Power,
    bevel_core::fb::Rect,
    i32,
)> {
    with_app(|app| {
        let era = crate::era_flyout::era_of(app.bar_style)?;
        let m = app.monitor;
        Some((
            era,
            app.network.clone(),
            app.power,
            bevel_core::fb::Rect::new(m.left, m.top, rect_w(&m), rect_h(&m)),
            app.bar_top_on_screen(),
        ))
    })
    .flatten()
}

/// `App::aero_glass` from its two facts: the bar style and Aero ticked; never the size (since
/// 2026-12-12 an enlarged bar has glass too).
pub(crate) fn aero_glass_of(style: theme::BarStyle, aero_ticked: bool) -> bool {
    style == theme::BarStyle::Seven && aero_ticked
}

/// Aero was on at the last `aero_check`.
static AERO_WAS: AtomicBool = AtomicBool::new(false);

/// After anything that can turn Aero off (Aero unticked, a change of size or style; each paint, for
/// what else may change the size, such as the screen's DPI): when it is off, everything of it stops
/// (`leave_aero`): after a paint only when it has just turned off, else (`always`) whenever it is
/// off. Not to be called inside `with_app`.
fn aero_check(always: bool) {
    let Some(on) = with_app(|app| app.aero_glass()) else {
        return;
    };
    let was = AERO_WAS.swap(on, Ordering::SeqCst);
    // Programs' taskbar-list calls come to the bar under Aero only (changed only when it differs).
    tray::set_taskband(crate::aero_only::progress_drawn(on));
    if !on && (was || always) {
        if was {
            log("Aero is off now: its glass, peek and previews stop");
        }
        leave_aero();
    }
}

/// Everything of Aero's stops: the glass's reads and window-event hooks (`glass::unwatch`), a
/// peek, the previews. Nothing of it runs again until Aero's glass is drawn again.
pub(crate) fn leave_aero() {
    crate::glass::unwatch();
    crate::peek::end_now();
    crate::preview::close();
}

/// `set_era`; `save` false: for this run only, settings.txt untouched (the 3.1 style's fallback:
/// the review of the 3.1 commits, finding 4).
fn set_era_saving(bar: HWND, era: Era, style: theme::BarStyle, save: bool) {
    // Windows XP's bar style goes with the 2000 look (brief 112); Windows 3.1's with the 95 look.
    let era = theme::era_under(era, style);
    let Some((apply, write_style)) = with_app(|app| theme::look_chosen((app.era, app.bar_style), app.saved_style, (era, style))) else {
        return;
    };
    let was_31 = with_app(|app| app.bar_style.is_bar_less()).unwrap_or(false);
    // Written only when it differs from what settings.txt says, so a settings.txt that never had
    // the line does not get one; also when nothing changes on screen (the classic look shown
    // chosen in the run after a failure: the review of brief 114, finding 5).
    if write_style && save {
        with_app(|app| app.saved_style = style);
        save_setting("bar_style", style.setting());
        log(&format!("look: the {} style is kept for the next start", theme::look_title(era, style)));
    }
    if !apply {
        return;
    }
    // Each style has its own size (the owner, 2026-11-25): a Size question still open belongs to
    // the style left (its answer does nothing now), and the new style's size goes on
    // (`reposition` below reserves the screen's strip for it).
    let forgot = with_app(|app| {
        let forgot = app.size_asking.forget();
        app.bar_style = style;
        app.scale_setting = app.style_scales.scale_of(style);
        forgot
    })
    .unwrap_or(false);
    if forgot {
        log("size: the question about a size was left unanswered by a change of style; nothing saved");
    }
    crate::failsafe::style_now(style);
    // The new era's pack pictures for the desktop/folder painters.
    bevel_winkit::era_pack::refresh_desktop_pack(bevel_core::era_assets::PackEra::of(era, style));
    // Out of Aero (into any other look, 3.1's included, whose hidden bar is never painted): its
    // glass is no longer read nor its windows heard, and a peek or the previews end.
    aero_check(true);
    // Back to a classic look: the picture store forgets everything and sleeps (brief 115).
    crate::seven_store::set_xp(style == theme::BarStyle::Xp);
    crate::seven_store::set_later(style.is_later());
    crate::status::want_signal(style.is_seven_like());
    start_menu::set_xp_style(style == theme::BarStyle::Xp);
    start_menu::set_win31(style == theme::BarStyle::Win31);
    start_menu::set_own_programs(!style.is_later());
    // Into XP or 7: the Start menu's large pictures asked for before it opens (brief 125).
    ask_start_pictures_now();
    // Windows 7 always combines a program's windows (brief 114); the setting is kept as it is.
    with_app(|app| app.task_list.group = app.group || style == theme::BarStyle::Seven);
    start_menu::set_era(era);
    let theme = theme::bar_theme(era, with_app(|app| app.colors).unwrap_or_default(), style);
    let regular = font::letters(theme.font_face, theme.font_px, false).with_period_glyphs();
    let bold = font::letters(theme.font_face, theme.font_px, true).with_period_glyphs();
    // A dialog open in the old look goes away, and so does a question of Quick Launch's (its
    // action with it: nothing is done); menus are already closed.
    dialogs::close();
    bevel_winkit::confirm::close_asked();
    let widest = widest_time(&regular);
    // The setting, not whether the band shows (under XP it never shows: the review of brief 112,
    // finding 1, an open Settings window was told "off" and saved it).
    let quick_launch = with_app(|app| {
        let before = app.quick_launch_setting();
        app.era = era;
        app.theme = theme;
        app.regular = regular;
        app.bold = bold;
        app.clock_widest = widest;
        app.layout = None;
        app.ql.hot = None;
        let after = app.quick_launch_setting();
        (before != after).then_some(after)
    })
    .flatten();
    // A look whose default differs (95 off, 98 and 2000 on) while settings.txt does not say.
    if let Some(on) = quick_launch {
        properties_window::quick_launch_changed(on);
    }
    // Under XP the classic look the person had stays in settings.txt as it was (the review of
    // brief 112, finding 9): XP runs over 2000 whatever `era` says, and the earlier look is
    // there to see on the way back.
    // Likewise under 3.1, which runs over 95 for its borrowed windows.
    if style == theme::BarStyle::Classic && save {
        save_setting("era", era.setting());
    }
    if !style.is_bar_less() {
        crate::win31::forget();
        // Left the 3.1 style for another: its Program Manager closes quietly (finding 7). Not for the
        // fallback (`save` false): the person keeps what is open.
        if was_31 && save {
            crate::win31::close_progman_quietly();
        }
    }
    log(&format!("look: {}", theme::look_title(era, style)));
    // Out of the 3.1 style with Bevel95's bar in charge (another style, or the fallback): the strip is
    // asked for as at the way back from Windows' taskbar (`show_ours`): with the notification area's
    // stand-in down, so the reservation goes to Explorer itself. Asked through the stand-in after
    // 3.1's ABM_REMOVE, Explorer kept the whole screen as the work area (the live try of 2026-12-10:
    // the bar showed, maximized windows went under it, and the look at the strip's correction changed
    // nothing). The stand-in comes back at once and asks the programs for their icons again.
    let leaving_31 = was_31 && !style.is_bar_less() && with_app(|app| app.ours).unwrap_or(false);
    // The desktop takes the new look's color.
    sync_desktop();
    if leaving_31 {
        reserve_afresh(bar);
    } else {
        reposition_anew(bar);
    }
    refresh(bar);
    // Into the 3.1 style: Program Manager is started now, and the look at the style begins.
    if style.is_bar_less() && !was_31 {
        crate::win31::style_came_up(with_app(|app| app.ours).unwrap_or(false));
    }
    // Bevel95's other programs take the new look too: they read settings.txt again.
    kit::tell_programs_look_changed();
    // So do Taskbar Properties and Bevel95 Settings, if they are open.
    properties_window::look_changed();
    find_window::look_changed();
    about_window::look_changed();
    crate::display_window::look_changed();
    crate::welcome_window::look_changed();
    crate::iso_setup::look_changed();
}

/// Asks the bar for colour mode `depth` the way the Colors menu does (`WM_BAR_COLORS`, posted):
/// Display Properties' Settings tab (2026-12-12).
pub fn post_colors(depth: Depth) {
    let bar = BAR_HWND.load(Ordering::SeqCst) as HWND;
    let Some(index) = Depth::ALL.iter().position(|&d| d == depth) else { return };
    // SAFETY: the bar's own window (or null, which PostMessageW refuses); the message carries no
    // pointer.
    if unsafe { PostMessageW(bar, WM_BAR_COLORS.id(), index, 0) } == 0 {
        log("display: the colour mode could not be posted to the bar");
    }
}

/// Colors menu: switches between True Color, 256 Colors and 16 Colors at once (the look's colors, patterns
/// and pictures; sizes and font stay) and remembers it in settings.txt.
fn set_colors(bar: HWND, depth: Depth) {
    if xp_refuses("the Colors choice") {
        return;
    }
    let Some(era) = with_app(|app| (app.colors != depth).then_some(app.era)).flatten() else {
        return;
    };
    // A dialog open in the old colors goes away, as for a new look, and so does a question of
    // Quick Launch's (nothing of it is done); menus are already closed.
    dialogs::close();
    bevel_winkit::confirm::close_asked();
    with_app(|app| {
        app.colors = depth;
        app.theme = theme::bar_theme(era, depth, app.bar_style);
        app.layout = None;
    });
    save_setting("colors", depth.setting());
    log(&format!("colors: {}", depth.title()));
    sync_desktop();
    reposition(bar);
    refresh(bar);
    // SAFETY: our own window.
    unsafe { InvalidateRect(bar, null(), 0) };
    kit::tell_programs_look_changed();
    properties_window::look_changed();
    find_window::look_changed();
    about_window::look_changed();
    // Display Properties stays open in the new colours (its Settings tab's Apply came here).
    crate::display_window::colors_changed();
    crate::welcome_window::look_changed();
}

/// Monitor Lines as they should be now (brief 102): shown while the bar is Bevel95's and showing
/// (not switched to Windows' taskbar, not stepped behind a full-screen program, the session not
/// ending, no panic), at a whole size from 2 up, with a strength other than Off (a live test's,
/// while it lasts, else the setting's). Called wherever one of these may change and on every tick;
/// it changes nothing when nothing changed. A busy state changes nothing either.
/// Whether WM_SETTINGCHANGE's `lparam` (none, or the name of what changed) is `name`.
fn setting_name_is(lparam: LPARAM, name: &str) -> bool {
    if lparam == 0 {
        return false;
    }
    // SAFETY: WM_SETTINGCHANGE's lParam is null or a null-terminated string; at most 64 read.
    unsafe {
        let p = lparam as *const u16;
        let mut n = 0;
        while n < 64 && *p.add(n) != 0 {
            n += 1;
        }
        String::from_utf16_lossy(std::slice::from_raw_parts(p, n)) == name
    }
}

/// The look's mouse pointers follow what decides them (`pointers.rs`): on while the bar is the
/// person's taskbar (not switched to Windows', the session not ending, no panic), in the look and
/// style in use at the size's whole factor; Windows' own otherwise. Cheap when nothing changed.
pub fn sync_pointers() {
    use bevel_core::system_pointers as sp;
    let Some(look) = with_app(|app| {
        (app.ours && !app.ending && !bevel_winkit::panic::happened())
            .then(|| (sp::set_for(app.era, app.bar_style), sp::factor(app.scale.quarters())))
    }) else {
        return;
    };
    crate::pointers::sync(look);
}

pub fn sync_lines() {
    use bevel_core::monitor_lines::{self as lines, Strength};
    let Some(wanted) = with_app(|app| {
        let strength = app.monitor_lines_test.map_or(app.monitor_lines, |(s, _)| s);
        let shows = app.ours
            && !app.ending
            && !app.fullscreen.is_behind()
            && app.monitor_lines_paused.is_none()
            && !bevel_winkit::panic::happened();
        let period = lines::period(app.scale)?;
        let m = app.monitor;
        (shows && strength != Strength::Off && rect_w(&m) > 0 && rect_h(&m) > 0).then_some(crate::monitor_lines::Wanted {
            left: m.left,
            top: m.top,
            width: rect_w(&m),
            height: rect_h(&m),
            period,
            strength,
        })
    }) else {
        return;
    };
    crate::monitor_lines::set(wanted);
}

/// The Monitor Lines menus and Quick Search (`from_menu`), or Bevel95 Settings: the lines put on
/// (where they can show) and saved; an open settings window shows a menu's choice.
fn set_monitor_lines(strength: bevel_core::monitor_lines::Strength, from_menu: bool) {
    let Some(changed) = with_app(|app| {
        // A choice ends a live test's lines too.
        app.monitor_lines_test = None;
        std::mem::replace(&mut app.monitor_lines, strength) != strength
    }) else {
        return;
    };
    if changed {
        save_setting("monitor_lines", strength.setting());
        let possible = with_app(|app| bevel_core::monitor_lines::possible(app.scale)).unwrap_or(false);
        log(&format!(
            "monitor lines: set to {}{}",
            strength.setting(),
            if possible { "" } else { " (they show once the size is a whole number from 2 up)" }
        ));
        if from_menu {
            properties_window::monitor_lines_changed(strength);
        }
    }
    sync_lines();
}

/// `WM_TEST_MONITOR_LINES`: a live test's lines on (wParam 1 to 3) or off (0), never saved; answers
/// the lines' window, if one shows. A test lasts at most `MONITOR_LINES_TEST_SECS` from its first
/// message (a later "on" changes the strength, never the end), and a new one can begin only
/// `MONITOR_LINES_TEST_GAP_SECS` after the last one began (brief 104, N5). Logged only when it did
/// something.
fn test_monitor_lines(wparam: usize) -> LRESULT {
    use bevel_core::monitor_lines::Strength;
    let strength = match wparam {
        1..=3 => Strength::ALL.get(wparam).copied(),
        _ => None,
    };
    let done = with_app(|app| {
        let running = app.monitor_lines_test.is_some();
        match strength {
            Some(s) if running => {
                app.monitor_lines_test = Some((s, Instant::now()));
                Some(format!("monitor lines: the live test shows {} now (not saved)", s.setting()))
            }
            Some(s) => {
                let may = app.monitor_lines_test_began.is_none_or(|at| at.elapsed().as_secs() >= MONITOR_LINES_TEST_GAP_SECS);
                may.then(|| {
                    app.monitor_lines_test = Some((s, Instant::now()));
                    app.monitor_lines_test_began = Some(Instant::now());
                    format!("monitor lines: a live test's {} for at most {MONITOR_LINES_TEST_SECS} s (not saved)", s.setting())
                })
            }
            None => app.monitor_lines_test.take().map(|_| "monitor lines: the live test's lines ended".to_string()),
        }
    })
    .flatten();
    if let Some(line) = done {
        log(&line);
        sync_lines();
    }
    crate::monitor_lines::window() as LRESULT
}

/// `WM_PAUSE_MONITOR_LINES`: a screen-photographing helper's pause (wParam 1) or its end (0).
/// Nothing is saved; the pause ends by itself after `MONITOR_LINES_PAUSE_SECS`. Answers 1 if the
/// lines' window was there or a pause was on (the helper then knows to wait for the screen).
fn pause_monitor_lines(wparam: usize) -> LRESULT {
    let showing = !crate::monitor_lines::window().is_null();
    let Some((was_paused, changed)) = with_app(|app| {
        let was = app.monitor_lines_paused.is_some();
        let changed = match wparam {
            // Only while the lines show: with them off a photograph needs nothing.
            1 if !was && showing => {
                app.monitor_lines_paused = Some(Instant::now());
                true
            }
            0 if was => {
                app.monitor_lines_paused = None;
                true
            }
            _ => false,
        };
        (was, changed)
    }) else {
        return 0;
    };
    if changed {
        log(if wparam == 1 { "monitor lines: paused for a photograph (at most 60 s)" } else { "monitor lines: the pause ended" });
        sync_lines();
    }
    LRESULT::from(showing || was_paused)
}

/// Ends this bar and starts a fresh one: the new bar (`--after`) is started first and waits until
/// this one has given up its place. Since 2026-12-08 always so: the watcher never starts anything.
fn restart(bar: HWND) {
    // SAFETY: plain Win32 calls; the handle is closed right away.
    let pid = unsafe { GetCurrentProcessId() };
    if let Some((handle, _)) = watcher::spawn(&format!("--after {pid}")) {
        unsafe { CloseHandle(handle) };
        log("menu: restart (the new bar was started; it waits for this one's place)");
        // SAFETY: our own window; WM_DESTROY does the cleanup.
        unsafe { DestroyWindow(bar) };
    } else {
        // The review of 2026-12-08, 7: without a new bar, this bar stays.
        log("menu: restart: the new bar could not be started (the reason is in the line above); this bar stays");
    }
}

fn on_destroy(bar: HWND) {
    // The buttons' order (as dragged) for the bar that starts next (a restart, an update).
    save_task_order();
    // The Monitor Lines go first, for good: nothing of them outlives the bar's window (a file job
    // may keep the process a while). So do the look's mouse pointers.
    crate::monitor_lines::end();
    crate::pointers::give_back("the bar ends");
    popup::close(false);
    volume_popup::close(false);
    crate::seven_network::close(false);
    dialogs::close();
    properties_window::close();
    about_window::close();
    // A question of Quick Launch's goes too, doing nothing (with a file job still running the
    // process outlives this window, and the question would stay as a window that does not answer).
    bevel_winkit::confirm::close_asked();
    crate::peek::end_now();
    desktop::hide();
    quick_launch::stop();
    tip::destroy();
    crate::alt_tab::close();
    crate::logon::close();
    crate::gadgets::end();
    keys::uninstall();
    // SAFETY: our own window, timers, hotkey and shell hook.
    unsafe {
        KillTimer(bar, TICK);
        KillTimer(bar, SLIDE);
        KillTimer(bar, TIP_SHOW);
        KillTimer(bar, TIP_HIDE);
        crate::frame::stop(bar, MOTION);
        UnregisterHotKey(bar, HOTKEY_TOGGLE);
        if DESKTOP_KEY.swap(false, Ordering::SeqCst) {
            UnregisterHotKey(bar, HOTKEY_DESKTOP);
        }
        DeregisterShellHookWindow(bar);
    }
    // Our notification area goes first, so the calls below reach Windows' taskbar directly;
    // once it is back, programs are asked to send it their icons (it has them already).
    // Bevel95's own notification icon (there while switched to Windows' taskbar) goes too.
    own_icon::hide(bar);
    with_app(|app| app.ours = false);
    // Windows' taskbar is asked to show FIRST (posted calls: nothing waits), before any call that
    // waits on Explorer (a review of round 2 of the repairs after an outside review of 2026-12-12).
    // The strip is given back only by a taskbar that answers (ABM_REMOVE waits on it without a
    // limit), sent straight after that proof (`remove_proven`); one that does not drops the appbar of
    // this window when the window goes. The order is the core's (`taskbar_record::give_back`), tested
    // by behaviour.
    let restored = bevel_core::taskbar_record::give_back(
        explorer::show_trays,
        tray::stop,
        explorer::first_window_answers,
        || appbar::remove_proven(bar),
        || log("bar closing: Windows' taskbar did not answer in time; its strip is not asked for back (it follows the bar's window)"),
        explorer::restore,
    );
    // Put back, then looked at (a second at most): the exit line says what was found.
    let taskbar = explorer::look_now(restored);
    tray::broadcast_taskbar_created();
    // Connect to a Network goes, a connection under way undone now (its profile made with the
    // key deleted on this thread, 2 s at most): the process may end right after. Windows'
    // taskbar is back first.
    crate::key_dialog::end_now();
    BAR_HWND.store(0, Ordering::SeqCst);
    // The exit code tells the watcher whether this bar gave Windows' taskbar back itself
    // (`taskbar_watch::GAVE_BACK`: it then does nothing); a record kept (Explorer not there, the
    // setting not taken) leaves it the restore, as the watchdog did before.
    let code = bevel_core::taskbar_watch::exit_code_after(restored);
    // A busy Explorer (the record kept for want of an answer) at an ordinary exit: once the window
    // is gone and the place given up, `run` waits a little for it (`wait_for_explorer_at_exit`).
    // Not after a panic, nor while the session ends.
    let ordinary = !bevel_winkit::panic::happened() && !with_app(|app| app.ending).unwrap_or(false);
    EXIT_WAIT_DUE.store(bevel_core::taskbar_record::waits_at_exit(restored, ordinary), Ordering::SeqCst);
    // The look the welcome was previewing is no longer shown to the programs once this bar ends as
    // a bar (Exit, Restart, `--restore`, an update, a panic's close): a process that stays for a
    // file job must not keep it published (the review of 2026-12-08, A1).
    bevel_winkit::preview::withdraw();
    give_up_place();
    log(&format!(
        "bar closed (exit code {code}); its place is free for the next bar; Windows' taskbar: {}",
        bevel_core::taskbar_report::words(taskbar)
    ));
    // SAFETY: ends our message loop.
    unsafe { PostQuitMessage(code as i32) };
}

unsafe extern "system" fn bar_proc(bar: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let ours = || with_app(|app| app.ours).unwrap_or(false);
    match msg {
        // Clicking the bar must not take the focus from the app you are using.
        WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
        WM_ERASEBKGND => return 1,
        WM_PAINT => {
            static PAINTS: std::sync::Mutex<crate::frame::Times> = std::sync::Mutex::new(crate::frame::Times::new("the bar's paints"));
            let began = Instant::now();
            paint_bar(bar);
            PAINTS.lock().unwrap_or_else(|e| e.into_inner()).add(began.elapsed());
            return 0;
        }
        WM_REPAINT => {
            // SAFETY: our own window.
            unsafe { InvalidateRect(bar, null(), 0) };
            return 0;
        }
        WM_TIMER if wparam == TICK => {
            tick(bar);
            show_settings_notice();
            return 0;
        }
        WM_TIMER if wparam == SLIDE => {
            slide_step(bar);
            return 0;
        }
        WM_TASK_AT => {
            let window = task_at(wparam as i32, lparam as i32)
                .and_then(|i| with_app(|app| app.groups.get(i).and_then(|g| g.windows.first().copied())).flatten());
            return window.unwrap_or(0) as LRESULT;
        }
        WM_TIMER if wparam == LAUNCH => {
            // The feedback is over once the paint found its slot taken by a window, or its time up.
            if with_app(|app| app.seven_launch.is_none()).unwrap_or(true) {
                crate::frame::stop(bar, LAUNCH);
            }
            // SAFETY: our own window.
            unsafe { InvalidateRect(bar, null(), 0) };
            return 0;
        }
        WM_TIMER if wparam == GLOW => {
            glow_step(bar, false);
            return 0;
        }
        WM_TIMER if wparam == PROGRESS => {
            if progress_moves() {
                repaint();
            } else {
                crate::frame::stop(bar, PROGRESS);
            }
            return 0;
        }
        WM_TIMER if wparam == PEEK_FADE => {
            crate::peek::fade_step();
            return 0;
        }
        m if m == crate::peek::WM_PEEK_READ.id() => {
            crate::peek::arrived();
            return 0;
        }
        WM_TIMER if wparam == MOTION => {
            motion_step(bar);
            return 0;
        }
        WM_TIMER if wparam == TIP_SHOW => {
            show_tip(bar);
            return 0;
        }
        WM_TIMER if wparam == TIP_HIDE => {
            hide_tip(bar);
            return 0;
        }
        WM_PICTURES_ARRIVED => {
            crate::seven_store::menus_told();
            popup::pictures_arrived();
            return 0;
        }
        WM_PLACES_READ => {
            refresh(bar);
            return 0;
        }
        WM_VOLUME_CHANGED => {
            let (muted, level) = audio::Volume::open().map_or((false, 1.0), |v| (v.muted(), v.level()));
            let changed = with_app(|app| {
                let was = (app.volume_muted, app.volume_level);
                app.volume_muted = muted;
                app.volume_level = level;
                // The level only shows under the 7 style (its speaker's waves).
                was.0 != muted || (app.bar_style.is_seven_like() && was.1 != level)
            });
            if changed.unwrap_or(false) {
                // SAFETY: our own window.
                unsafe { InvalidateRect(bar, null(), 0) };
            }
            return 0;
        }
        m if m == WM_OPEN_PROPERTIES.id() => {
            properties_window::open();
            return 0;
        }
        m if m == wm_desktop_command() => {
            let (ticket, by_keyboard) = desktop::command_of_param(lparam);
            run_desktop_command(wparam, by_keyboard, ticket);
            return 0;
        }
        // A rename on the classic desktop changes a file's extension: the look's warning.
        m if m == desktop::WM_DESKTOP_RENAME_ASK.id() => {
            // lParam 1: a name that cannot be a file's name (the look's message); else the
            // extension warning.
            if lparam == 1 {
                crate::confirm_window::bad_name();
            } else {
                crate::confirm_window::ask_rename(wparam == 1);
            }
            return 0;
        }
        // A press on the classic desktop (posted by its own thread): Windows' flyouts, our
        // menus and the volume control close, as at a press on the bar.
        m if m == desktop::WM_DESKTOP_PRESS.id() => {
            crate::find_window::close_for_a_press();
            close_flyout(bar);
            popup::close(false);
            volume_popup::close(false);
            crate::seven_network::close(false);
            crate::tray_box::close(false);
            crate::jump_list::close();
            // Read after the menus closed: the program in front now is the one the person left.
            let front = window_list::active_window() as u64;
            with_app(|app| app.left_for_desktop = (front != 0).then_some(front));
            // Its button is drawn raised at once (the buttons are built again).
            refresh(bar);
            return 0;
        }
        m if m == desktop::wm_desktop_menu() => {
            popup::open_desktop_menu(bar, wparam as isize as i32, lparam as i32);
            return 0;
        }
        m if m == desktop::wm_desktop_item_menu() => {
            let (x, y) = desktop::point_of_param(lparam);
            popup::open_desktop_item_menu(bar, x, y, wparam as u32);
            return 0;
        }
        m if m == WM_SHORTCUT_WIZARD_ENDED.id() => {
            crate::add_shortcut::wizard_ended();
            return 0;
        }
        WM_HOTKEY if wparam as i32 == HOTKEY_TOGGLE => {
            popup::close(false);
            toggle(bar);
            return 0;
        }
        WM_HOTKEY if wparam as i32 == HOTKEY_DESKTOP => {
            toggle_desktop();
            return 0;
        }
        WM_LBUTTONDOWN => {
            forget_tray_press();
            crate::preview::close();
            crate::tray_drag::cancel();
            crate::tray_box::forget_drag();
            set_pointer_down(bar, true);
            // The window in front at the press, read before anything closes (closing Quick
            // Search, a flyout, a menu or the volume control hands the front to the program under
            // it): what a task button's click decides from (brief 90, the review's R1).
            let (seen, front_now) = front_at_press();
            crate::find_window::close_for_a_press();
            // First of all, a Windows flyout in front closes (and the network icon's own list
            // is not opened again by the press that closed it).
            let closed_flyout = close_flyout(bar);
            let was_open = popup::start_open();
            let language_was_open = popup::language_open();
            // A button's list closes at this press, as a click outside it would; remember
            // whose it was, so that a click on that same button does not open it again.
            let list_open = popup::window_list_open();
            // The same for Windows 2000's Quick Launch list: a press on its "»" only closes it.
            let quick_list_was_open = popup::quick_list_open();
            popup::close(false);
            // The bar never takes the focus, so a click on it does not reach the volume
            // control as a click elsewhere would (Windows' own taskbar did take it): it closes
            // the volume control here. A click on the speaker while it is open just closes it,
            // unless it follows the opening click closely: then the two are a double-click.
            let volume_was_open = volume_popup::close(false);
            let network_was_open = crate::seven_network::close(false);
            // The box of hidden icons likewise (brief 125); a press on the arrow opens it, and
            // a second press there only closes it (as the Start button's).
            let box_was_open = crate::tray_box::close(false);
            crate::jump_list::close();
            let (x, y) = point(lparam);
            if on_tray_arrow(x, y) {
                hide_tip(bar);
                // XP's round arrow opens the area out, or closes it again (GitHub issue 13).
                if with_app(|app| matches!(app.bar_style, theme::BarStyle::Xp | theme::BarStyle::Vista)).unwrap_or(false) {
                    with_app(|app| {
                        app.xp_tray_open = !app.xp_tray_open;
                        app.xp_tray_seen = Instant::now();
                    });
                    repaint();
                } else if !box_was_open {
                    crate::tray_box::open(bar);
                }
                return 0;
            }
            if let Some(key) = tray_icon_at(x, y) {
                if !flyout::icon_press_acts(key == NETWORK_KEY, closed_flyout) {
                    hide_tip(bar);
                } else if network_was_open && key == NETWORK_KEY {
                    // A press on the icon only closes its flyout; a quick second one (a
                    // double-click) opens Windows 11's own Wi-Fi list (see seven_network.rs).
                    let now = press_time();
                    if with_app(|app| app.status_clicked.is_some_and(|(k, when)| k == key && within_double_click(when, now))).unwrap_or(false) {
                        window_list::launch(status::WIFI_LIST);
                    }
                } else if !(volume_was_open && tray::is_volume(key)) {
                    press_tray(bar, key, tray::Button::Left);
                } else if speaker_double_click() {
                    volume_popup::open_mixer();
                }
                return 0;
            }
            hide_tip(bar);
            // Windows 7's language button: its menu, which a second press only closes.
            if on_language(x, y) {
                if !language_was_open {
                    let at = cursor();
                    popup::open_language_menu(bar, front_now.unwrap_or(0), at.x, at.y);
                }
                return 0;
            }
            // The band's grip, its arrows, its "»".
            if press_quick_part(bar, x, y, quick_list_was_open) {
                return 0;
            }
            // A Quick Launch icon sinks while held; it acts when the button comes up over it.
            // It is remembered by what it is (`quick_launch::Held`), not only by its place.
            if let Some(i) = quick_at(x, y) {
                let held = with_app(|app| {
                    app.ql.held = app.ql.target(i).map(|target| bevel_core::quick_launch::Held { index: i, target });
                    app.ql.held.is_some()
                });
                if held == Some(true) {
                    // SAFETY: our own window; capture lets us see the release even off the bar.
                    unsafe {
                        SetCapture(bar);
                        InvalidateRect(bar, null(), 0);
                    }
                }
                return 0;
            }
            // A double-click on the clock opens Date/Time Properties, as in Windows;
            // Vista/7 open their analog clock/calendar flyout on a single click (lot 10).
            if on_clock(x, y) {
                let later = with_app(|app| matches!(app.bar_style, theme::BarStyle::Vista | theme::BarStyle::Seven)).unwrap_or(false);
                if later {
                    crate::clock_flyout_window::open();
                } else if clock_double_click() {
                    datetime_window::open();
                }
                return 0;
            }
            // The Start menu opens as the button goes down (and a second click closes it),
            // as in Windows 95.
            if on_start_button(x, y) {
                if !was_open {
                    popup::open_start(bar, false);
                }
                return 0;
            }
            // A scroll arrow acts as it goes down (like Windows' up-down control) and stays
            // pushed in until the button comes up.
            if let Some(arrow) = scroll_arrow_at(x, y) {
                with_app(|app| app.scroll_pressed = Some(arrow));
                scroll_tasks(bar, arrow);
                // SAFETY: our own window.
                unsafe { SetCapture(bar) };
                return 0;
            }
            // A slot of Windows 7's bar held: dragged, it moves (`seven_drag_move`).
            // Under Aero only: Windows 7 Basic, as before Aero came, drags no slot.
            with_app(|app| {
                let (ox, oy) = (app.bar_scale().old(x), app.bar_scale().old(y));
                let seven = crate::aero_only::slots_dragged(app.aero_glass());
                let held = app.layout.as_ref().filter(|_| seven).and_then(|l| seven_row(app, l).into_iter().find(|(r, _)| r.contains(ox, oy)));
                app.seven_drag = held.map(|(_, id)| SevenDrag { id, start_x: x, grab: None, saved: app.seven_ids.clone() });
            });
            // Windows 7's Show desktop and a pinned program that is not running (brief 114).
            if task_at(x, y).is_none()
                && let Some(extra) = seven_extra_at(x, y)
            {
                match extra {
                    SevenExtra::ShowDesktop => quick_launch::show_desktop(),
                    // Held like a Quick Launch icon: started at the release over the same slot
                    // (the review of brief 114, finding 4).
                    SevenExtra::Pinned(link) => {
                        PINNED_PRESS.with(|p| *p.borrow_mut() = Some(link));
                        // SAFETY: our own window; capture lets us see the release even off it.
                        unsafe { SetCapture(bar) };
                    }
                }
                return 0;
            }
            if let Some((index, shown)) = task_hit(x, y) {
                with_app(|app| {
                    app.pressed = Some(index);
                    app.pressed_inside = true;
                    // The windows of a button belong to it alone, so one shared window is
                    // enough to tell its list (a window may have come or gone meanwhile).
                    app.pressed_closed_list = list_open.as_ref().is_some_and(|list| {
                        app.groups.get(index).is_some_and(|g| g.windows.iter().any(|id| list.contains(id)))
                    });
                    // Followed until the release: a click, or a drag (`drag_move`).
                    let windows = app.groups.get(index).map(|g| g.windows.clone()).unwrap_or_default();
                    // Where on the button it was pressed: that point stays under the pointer
                    // if it is dragged.
                    let left = app.layout.as_ref().and_then(|l| l.tasks.get(shown.checked_sub(l.first_task)?)).map_or(0, |r| r.x);
                    let grab = app.bar_scale().old(x) - left;
                    app.press = Some(ButtonPress::new(windows, x, app.task_list.order().to_vec(), grab));
                    app.press_front = Some((seen, front_now));
                });
                // SAFETY: our own window; capture lets us see the release even off the bar.
                unsafe {
                    SetCapture(bar);
                    InvalidateRect(bar, null(), 0);
                }
            } else {
                // The bar's empty space (as on Windows' own taskbar, nothing happens): counted, so
                // a press that "did nothing" can be told apart from one on a part (brief 90).
                static ON_NOTHING: AtomicU32 = AtomicU32::new(0);
                bevel_winkit::log::counted(&ON_NOTHING, "bar: a press on nothing that acts");
            }
            return 0;
        }
        WM_MOUSEMOVE => {
            // A notification icon dragged (the bar has the mouse then): nothing else.
            if crate::tray_drag::moved(cursor(), wparam & 1 != 0 /* MK_LBUTTON */) {
                return 0;
            }
            // The pointer reached an auto-hidden bar's strip: up it comes.
            slide(bar, true);
            let (x, y) = point(lparam);
            arm_leave(bar);
            // The band's grip held: only its drag.
            if drag_quick_width(bar, x) {
                return 0;
            }
            set_hover(bar, hover_at(x, y));
            with_app(|app| app.pointer_x = app.bar_scale().old(x));
            set_pointer(bar, pointer_part_at(x, y));
            follow_light(bar);
            // XP's opened notification area stays open while the pointer is over it (GitHub issue 13).
            with_app(|app| {
                let (ox, oy) = (app.bar_scale().old(x), app.bar_scale().old(y));
                let over = |l: &BarLayout| l.well.contains(ox, oy) || l.tray_arrow.is_some_and(|r| r.contains(ox, oy));
                if app.xp_tray_open && app.layout.as_ref().is_some_and(over) {
                    app.xp_tray_seen = Instant::now();
                }
            });
            set_quick_hot(bar, quick_at(x, y));
            set_quick_hot_control(bar, match quick_part_at(x, y) {
                Some(bevel_core::quick_launch::Part::Control(c)) => Some(c),
                _ => None,
            });
            drag_move(bar, x);
            if let Some(index) = with_app(|app| app.pressed.filter(|_| !app.press.as_ref().is_some_and(|p| p.dragging)))
                .flatten()
            {
                let inside = task_at(x, y) == Some(index);
                if with_app(|app| std::mem::replace(&mut app.pressed_inside, inside) != inside).unwrap_or(false) {
                    // SAFETY: our own window.
                    unsafe { InvalidateRect(bar, null(), 0) };
                }
            }
            return 0;
        }
        // Over the band's grip, and while it is dragged: the pointer of a band's grip.
        WM_SETCURSOR if (lparam as u32 & 0xffff) == HTCLIENT => {
            let at = cursor();
            if let Some((left, top)) = with_app(|app| (app.placed.left, app.placed.top))
                && let Some(pointer) = quick_pointer(at.x - left, at.y - top)
                && bevel_winkit::pointer::show(pointer)
            {
                return 1;
            }
        }
        WM_MOUSELEAVE => {
            with_app(|app| app.tracking = false);
            set_hover(bar, None);
            set_pointer(bar, None);
            set_quick_hot(bar, None);
            set_quick_hot_control(bar, None);
            return 0;
        }
        WM_LBUTTONUP => {
            let (x, y) = point(lparam);
            set_pointer_down(bar, false);
            // Under the 7 style, a notification icon dragged and let go: where it lands
            // (`tray_drag`, GitHub issue 13); its program hears no release.
            if crate::tray_drag::release(cursor()) {
                forget_tray_press();
                return 0;
            }
            // Windows 7 Basic, as before Aero came: an icon held in the box and let go over the
            // notification area comes out of the box onto the bar (GitHub issue 13): kept as "show".
            if let Some(key) = crate::tray_box::take_drag() {
                let over_well = with_app(|app| {
                    let (ox, oy) = (app.bar_scale().old(x), app.bar_scale().old(y));
                    app.bar_style == theme::BarStyle::Seven && app.layout.as_ref().is_some_and(|l| l.well.contains(ox, oy))
                })
                .unwrap_or(false);
                if over_well {
                    crate::tray_box::close(false);
                    if crate::tray_choice::set_for_key(key, bevel_core::tray_choice::Choice::Show) {
                        log("notification area: an icon was dragged out of the box onto the bar");
                    }
                    return 0;
                }
            }
            // A slot of Windows 7's bar let go after a drag: in another place, nothing is clicked
            // or started; back in its own, the release goes on as a click (as brief 90's buttons).
            if let Some(d) = with_app(|app| app.seven_drag.take()).flatten().filter(|d| d.grab.is_some()) {
                keys::set_dragging(false);
                if with_app(|app| app.seven_ids != d.saved).unwrap_or(false) {
                    PINNED_PRESS.with(|p| p.borrow_mut().take());
                    give_back_mouse(bar);
                    with_app(|app| {
                        app.pressed = None;
                        app.press = None;
                        app.press_front = None;
                    });
                    save_seven_order();
                    log("Windows 7's bar: a slot was dragged to another place");
                    // SAFETY: our own window.
                    unsafe { InvalidateRect(bar, null(), 0) };
                    return 0;
                }
            }
            // A pinned program of Windows 7's bar: started only at the release over its own slot,
            // and once for a double click (the review of brief 114, finding 4).
            if let Some(link) = PINNED_PRESS.with(|p| p.borrow_mut().take()) {
                give_back_mouse(bar);
                let over = matches!(seven_extra_at(x, y), Some(SevenExtra::Pinned(l)) if l == link);
                if over && pinned_start_due(&link, std::time::Instant::now()) {
                    window_list::launch(&link);
                    // Windows 7's launch feedback on the slot: under Aero (Basic as main, none).
                    if aero_now() {
                        with_app(|app| app.seven_launch = Some((link, Instant::now())));
                        crate::frame::start(bar, LAUNCH);
                    }
                }
                return 0;
            }
            if release_tray(bar, tray::Button::Left, x, y) {
                return 0;
            }
            // The band's grip: the drag ends, the width is remembered; then the mouse goes back.
            if end_quick_drag(bar, "released") {
                give_back_mouse(bar);
                return 0;
            }
            // A 98 arrow pops back up (it scrolled at the press).
            if with_app(|app| app.ql.pressed_control.take()).flatten().is_some() {
                give_back_mouse(bar);
                // SAFETY: our own window.
                unsafe { InvalidateRect(bar, null(), 0) };
                return 0;
            }
            // A Quick Launch icon held down: the mouse goes back whatever happened to the band
            // meanwhile, and one click only if that very icon is under the pointer now.
            if let Some(held) = with_app(|app| app.ql.held.take()).flatten() {
                let under = quick_at(x, y).and_then(|i| with_app(|app| app.ql.target(i)).flatten());
                let release = bevel_core::quick_launch::release(Some(held), under);
                if release.give_back {
                    give_back_mouse(bar);
                }
                // SAFETY: our own window.
                unsafe { InvalidateRect(bar, null(), 0) };
                if let Some(target) = release.start {
                    click_quick(&target);
                }
                return 0;
            }
            if with_app(|app| app.scroll_pressed.take()).flatten().is_some() {
                // SAFETY: our own window.
                unsafe {
                    ReleaseCapture();
                    InvalidateRect(bar, null(), 0);
                }
                return 0;
            }
            // The window in front as the press saw it is taken with the press, before the mouse is
            // given back: ReleaseCapture sends WM_CAPTURECHANGED at once, which forgets it (an
            // outside review of 2026-12-12, finding 26: the click then read the new front and could
            // minimize the window it should have raised).
            let Some((index, press, from, count, seen)) = with_app(|app| {
                let index = app.pressed.take()?;
                Some((index, app.press.take(), app.drag_from.take(), app.groups.len(), app.press_front.take()))
            })
            .flatten() else {
                // Nothing of the bar's was held: the mouse must not stay with the bar all the same.
                give_back_mouse(bar);
                return 0;
            };
            keys::set_dragging(false);
            // SAFETY: our own window.
            unsafe {
                ReleaseCapture();
                InvalidateRect(bar, null(), 0);
            }
            let order = with_app(|app| app.task_list.order().to_vec()).unwrap_or_default();
            let past_threshold = press.as_ref().is_some_and(ButtonPress::went_past_threshold);
            let on_button = task_at(x, y) == Some(index);
            let release = press.map_or(if on_button { Release::Click } else { Release::Nothing }, |p| p.release(&order, on_button));
            match release {
                // A drag: the button stays where it was dropped; nothing is clicked.
                Release::Dropped => {
                    let from = from.map_or(String::from("?"), |f| (f + 1).to_string());
                    log(&format!("task buttons: a drag moved a button from place {from} to {} of {count}", index + 1));
                    save_task_order();
                }
                // Let go on the button in its own place: a click, also past the drag threshold and
                // back (brief 90).
                Release::Click => {
                    if past_threshold {
                        static BACK: AtomicU32 = AtomicU32::new(0);
                        bevel_winkit::log::counted(&BACK, "task buttons: a press went past the drag threshold, the button stayed in its place: a click");
                    }
                    click_task(bar, index, seen);
                }
                // Let go elsewhere: nothing (the review of brief 90, R2).
                Release::Nothing => {}
            }
            return 0;
        }
        WM_CAPTURECHANGED => {
            // A press cancelled by another window must not leave XP's or 7's artwork held down.
            set_pointer_down(bar, false);
            // A dragged notification icon goes back.
            crate::tray_drag::cancel();
            // A drag of the band's grip that loses the mouse ends where it is; the band keeps
            // that width. An arrow held down pops back up.
            end_quick_drag(bar, "the bar lost the mouse");
            if with_app(|app| app.ql.pressed_control.take()).flatten().is_some() {
                // SAFETY: our own window.
                unsafe { InvalidateRect(bar, null(), 0) };
            }
            // A drag that loses the mouse (another window took it) puts its button back.
            let (held, dragged) = with_app(|app| {
                app.tray_pressed = None;
                app.drag_from = None;
                app.press_front = None;
                let dragged = match app.press.take() {
                    Some(press) if press.dragging => {
                        app.task_list.set_order(press.saved);
                        regroup(app);
                        true
                    }
                    _ => false,
                };
                (app.pressed.take().is_some() | app.scroll_pressed.take().is_some() | app.ql.held.take().is_some(), dragged)
            })
            .unwrap_or((false, false));
            if dragged {
                keys::set_dragging(false);
                log("task buttons: a drag lost the mouse; the button went back");
            }
            if end_seven_drag(bar) {
                PINNED_PRESS.with(|p| p.borrow_mut().take());
                log("Windows 7's bar: a drag lost the mouse; the slot went back");
            }
            if held {
                // SAFETY: our own window.
                unsafe { InvalidateRect(bar, null(), 0) };
            }
            return 0;
        }
        m if m == keys::WM_DRAG_ESC.id() => {
            // A dragged notification icon goes back.
            if crate::tray_drag::cancel() {
                return 0;
            }
            // Windows 7's slot goes back; the release that follows does nothing.
            if end_seven_drag(bar) {
                PINNED_PRESS.with(|p| p.borrow_mut().take());
                give_back_mouse(bar);
                log("Windows 7's bar: Esc ended a drag; the slot went back");
                return 0;
            }
            if with_app(|app| app.press.as_ref().is_some_and(|p| p.dragging)).unwrap_or(false) {
                end_press(bar, true);
                log("task buttons: Esc ended a drag; the button went back");
            }
            return 0;
        }
        WM_MBUTTONDOWN => {
            forget_tray_press();
            crate::find_window::close_for_a_press();
            close_flyout(bar);
            popup::close(false);
            volume_popup::close(false);
            crate::seven_network::close(false);
            crate::tray_box::close(false);
            crate::jump_list::close();
            let (x, y) = point(lparam);
            if let Some(key) = tray_icon_at(x, y) {
                press_tray(bar, key, tray::Button::Middle);
            }
            return 0;
        }
        WM_MBUTTONUP => {
            let (x, y) = point(lparam);
            if release_tray(bar, tray::Button::Middle, x, y) {
                return 0;
            }
            // Under Windows 7's style the middle button does nothing in this version (brief 114).
            if let Some(index) = task_at(x, y).filter(|_| !with_app(|app| app.bar_style == theme::BarStyle::Seven).unwrap_or(false)) {
                launch_task(index);
            }
            return 0;
        }
        WM_RBUTTONDOWN => {
            forget_tray_press();
            crate::preview::close();
            crate::find_window::close_for_a_press();
            close_flyout(bar);
            popup::close(false);
            volume_popup::close(false);
            crate::seven_network::close(false);
            crate::tray_box::close(false);
            crate::jump_list::close();
            let (x, y) = point(lparam);
            match tray_icon_at(x, y) {
                Some(key) => press_tray(bar, key, tray::Button::Right),
                None => hide_tip(bar),
            }
            return 0;
        }
        WM_RBUTTONUP => {
            let (x, y) = point(lparam);
            if release_tray(bar, tray::Button::Right, x, y) {
                return 0;
            }
            let at = cursor();
            if let Some(i) = quick_at(x, y) {
                popup::open_quick_item_menu(bar, i, at.x, at.y);
                return 0;
            }
            if on_band(x, y) {
                popup::open_band_menu(bar, at.x, at.y);
                return 0;
            }
            // Under Aero, Windows 7's own menus on its orb and its Show desktop, and its clock's menu
            // anywhere on the notification area that is not an icon (the arrow, the gaps), as
            // Windows 7 had it; Windows 7 Basic and the other looks as main (`aero_only::right_click`).
            let aero = aero_now();
            let clock = match crate::aero_only::right_click(
                aero,
                on_start_button(x, y),
                matches!(seven_extra_at(x, y), Some(SevenExtra::ShowDesktop)),
                on_clock(x, y),
                on_well(x, y),
            ) {
                crate::aero_only::RightClick::Orb => {
                    popup::open_seven_menu(bar, true, at.x, at.y);
                    return 0;
                }
                crate::aero_only::RightClick::ShowDesktop => {
                    popup::open_seven_menu(bar, false, at.x, at.y);
                    return 0;
                }
                crate::aero_only::RightClick::BarMenu { clock } => clock,
            };
            // Aero's Jump List on a program's slot; with Shift its window menu, as Windows 7 (Basic
            // keeps the window menu).
            if aero && !shift_held()
                && let Some(program) = jump_program(x, y)
            {
                crate::jump_list::open(bar, program);
                return 0;
            }
            match task_at(x, y) {
                Some(index) => popup::open_task_menu(bar, index, at.x, at.y),
                None => popup::open(bar, at.x, at.y, clock),
            }
            return 0;
        }
        m if m == WM_TEST_LONG_MENU.id() => {
            popup::open_test_long_menu(bar, wparam.clamp(1, 500));
            return 0;
        }
        m if m == WM_BAR_COMMAND.id() => {
            run_command(bar, wparam, lparam != 0);
            return 0;
        }
        m if m == WM_BAR_SIZE.id() => {
            match lparam {
                SIZE_KEEP | SIZE_BACK => size_answered(bar, wparam, lparam == SIZE_KEEP),
                _ => {
                    if let Some(scale) = size_of_message(wparam, lparam) {
                        choose_size(bar, scale);
                    }
                }
            }
            return 0;
        }
        m if m == WM_BAR_WELCOME.id() => {
            crate::welcome_window::open(wparam == 1);
            return 0;
        }
        m if m == WM_BAR_ISO.id() => {
            if wparam == 2 {
                // The selection applies: wear the active era now.
                match crate::iso_setup::take_apply() {
                    Some(crate::iso_setup::Apply::Era(era)) => apply_iso_era(bar, era),
                    Some(crate::iso_setup::Apply::Reload) => reload_iso_era(),
                    None => {}
                }
            } else if wparam == 1 {
                let built = crate::iso_setup::poll();
                if !built.is_empty() {
                    // A pack was built from the person's ISO: the active era
                    // reflects it at once (bar, desktop, programs), no restart.
                    // Athrio, 2026-12-21: use everything from the ISOs as soon
                    // as it is extracted, and Vista's Aero turns on with its
                    // pack, as 7's does.
                    if built.iter().any(|era| {
                        matches!(era, bevel_core::era_assets::PackEra::Vista | bevel_core::era_assets::PackEra::Seven)
                    }) {
                        enable_aero();
                    }
                    if let Some((era, style)) = with_app(|app| (app.era, app.bar_style)) {
                        bevel_winkit::era_pack::refresh_desktop_pack(
                            bevel_core::era_assets::PackEra::of(era, style),
                        );
                    }
                    repaint();
                    sync_desktop();
                    kit::tell_programs_look_changed();
                    properties_window::look_changed();
                    log("ISO request: pack built; the era reloaded from it");
                }
            } else {
                crate::iso_setup::maybe_open();
            }
            return 0;
        }
        m if m == WM_APPWIZ.id() => {
            crate::appwiz_window::message(wparam);
            return 0;
        }
        m if m == WM_TRAY_FALLBACK.id() => {
            log("real tray: recreated panel opens as the named fallback");
            match wparam {
                0 => volume_popup::open(bar, cursor()),
                1 => {
                    crate::era_flyout::open(bar, crate::era_flyout::Kind::Network);
                }
                _ => {
                    crate::era_flyout::open(bar, crate::era_flyout::Kind::Battery);
                }
            }
            return 0;
        }
        // Program Manager's Notification Area group (2026-12-10, `notify_group`): its asking for the
        // list, and an item acted on (passed on to the icon only under 3.1 with the bar in charge).
        m if m == crate::notify_group::WM_NOTIFY_LIST.id() => {
            crate::notify_group::asked(wparam as HWND);
            return 0;
        }
        m if m == crate::notify_group::WM_NOTIFY_ACT.id() => {
            let in_charge = with_app(|app| app.ours && app.bar_style.is_bar_less()).unwrap_or(false);
            crate::notify_group::act(in_charge, wparam, lparam);
            return 0;
        }
        m if m == WM_BAR_THEME.id() => {
            // A look by its code (`theme::look_code`: 3 is Windows XP, 5 Windows Vista).
            if let Some((era, style)) = theme::look_of_code(wparam) {
                // A look chosen: the mark of a failed style goes (`failsafe`); while the welcome
                // holds the settings, only at its OK (a trial closed with X keeps it: W5).
                if !crate::welcome_window::held() {
                    crate::failsafe::clear();
                }
                set_era(bar, era, style);
            }
            return 0;
        }
        m if m == WM_DISPLAY.id() => {
            crate::display_window::test_message(wparam, lparam);
            return 0;
        }
        m if m == WM_TEST_ICON_CHOICE.id() => return test_icon_choice(wparam),
        // Paint's Set As Wallpaper wrote background.txt: read it again and show it.
        m if m == WM_WALLPAPER.id() => {
            crate::display_window::load();
            sync_desktop();
            return 0;
        }
        m if m == crate::pictures::WM_PICTURE.id() => {
            crate::display_window::pictures_came();
            return 0;
        }
        m if m == crate::pictures::WM_PICTURE_AGAIN.id() => {
            crate::display_window::desktop_needs_again(wparam as u64);
            return 0;
        }
        m if m == crate::wallpaper_browse::WM_BROWSED.id() => {
            crate::display_window::browsed(wparam as u64);
            return 0;
        }
        m if m == WM_QUICK_LAUNCH.id() => {
            match wparam {
                100 => quick_launch::read_again(),
                // The leak check of Windows 2000's list (brief 70): open it (every icon of the band
                // where none is left out), and close it again. Neither starts anything.
                101 => popup::open_quick_list(bar, true),
                102 if popup::quick_list_open() => popup::close(true),
                _ => {}
            }
            return 0;
        }
        m if m == WM_BAR_COLORS.id() => {
            if let Some(&depth) = Depth::ALL.get(wparam) {
                set_colors(bar, depth);
            }
            return 0;
        }
        m if m == WM_BAR_MONITOR_LINES.id() => {
            if let Some(strength) = bar_menu::monitor_lines_at(wparam) {
                set_monitor_lines(strength, true);
            }
            return 0;
        }
        m if m == WM_TEST_MONITOR_LINES.id() => return test_monitor_lines(wparam),
        m if m == WM_PAUSE_MONITOR_LINES.id() => return pause_monitor_lines(wparam),
        // Bevel95's own windows came up (a companion program's, or one of another thread of the
        // bar's): the lines go where they belong. Does nothing else, whoever posts it.
        m if m == bevel_winkit::on_top::WM_RAISE_LINES.id() => {
            crate::monitor_lines::raise();
            return 0;
        }
        m if m == WM_START_ACTION.id() => {
            start_action(wparam);
            return 0;
        }
        // Windows 3.1 has no Start menu: Ctrl+Esc opens (or closes) the Task List, as in 3.1; the
        // Windows key opens Quick Search in 3.1's dress whatever `windows_key` says.
        m if m == keys::WM_START_KEY.id() && with_app(|app| app.bar_style.is_bar_less()).unwrap_or(false) => {
            popup::close(false);
            if wparam == 0 {
                if crate::task_list::is_open() {
                    crate::task_list::close();
                } else if ours() {
                    crate::task_list::open(None);
                }
            } else if find_window::in_front() {
                find_window::close();
            } else if ours() {
                open_find();
            }
            return 0;
        }
        m if m == desktop::WM_WIN31_ICON_MENU.id() => {
            let (x, y) = desktop::point_of_param(lparam);
            if ours() && window_list::exists(wparam as HWND) {
                popup::open_win31_system_menu(bar, wparam as u64, x, y);
            }
            return 0;
        }
        m if m == desktop::WM_WIN31_RESTORE.id() => {
            if ours() && window_list::exists(wparam as HWND) {
                window_list::activate(wparam as HWND);
            }
            return 0;
        }
        m if m == desktop::WM_WIN31_TASK_LIST.id() => {
            if ours() {
                crate::task_list::open(Some(desktop::point_of_param(lparam)));
            }
            return 0;
        }
        // The Windows key (wParam: the key) with windows_key = find: Find opens, or closes
        // when it is the window in front, or comes forward when it is behind. An open menu of
        // ours closes first. (How the keyboard hook reports the key is unchanged.)
        m if m == keys::WM_START_KEY.id() && wparam != 0 && with_app(|app| app.windows_key == WindowsKey::Find).unwrap_or(false) => {
            let find_in_front = find_window::in_front();
            popup::close(false);
            volume_popup::close(false);
            crate::seven_network::close(false);
            if find_in_front {
                find_window::close();
            } else if ours() {
                open_find();
            }
            return 0;
        }
        find_window::WM_FIND_PROGRAMS_READ => {
            find_window::programs_read();
            return 0;
        }
        // Windows key + E, taken by the keyboard hook (2026-12-09): asked again here, as the look
        // may have changed since the press; an open menu of ours closes first.
        m if m == crate::alt_tab::WM_ALT_TAB.id() => {
            crate::alt_tab::on_key(wparam);
            return 0;
        }
        m if m == keys::WM_EXPLORE.id() => {
            let ours_now = with_app(|app| explore_is_ours(app.win_e, app.bar_style, start_menu::xp_own_folders())).unwrap_or(false);
            if ours() && ours_now {
                popup::close(false);
                volume_popup::close(false);
                explore_my_computer();
            } else {
                // The E never reached Windows: its own File Explorer opens in its place.
                log("Win+E: taken by the keyboard, but it is no longer Bevel95's: Windows' File Explorer opens");
                window_list::launch("shell:MyComputerFolder");
            }
            return 0;
        }
        // The Windows key or Ctrl+Esc (see keys.rs): open or close the Start menu.
        m if m == keys::WM_START_KEY.id() => {
            if popup::start_open() {
                popup::close(true);
            } else if ours() {
                bring_up(bar);
                popup::open_start(bar, true);
            }
            return 0;
        }
        m if m == WM_APPBAR.id() => {
            match wparam as u32 {
                ABN_POSCHANGED if ours() => reposition(bar),
                ABN_FULLSCREENAPP => {
                    log(&format!("shell: fullscreen app {}", if lparam != 0 { "opened" } else { "closed" }))
                }
                _ => {}
            }
            return 0;
        }
        WM_WINDOWPOSCHANGED => {
            appbar::window_pos_changed(bar);
            // The Vista orb's rows above the bar follow its place, showing and hiding.
            crate::orb_cap::sync();
        }
        // Windows loaded its own mouse pointers again (the person's Mouse settings, a theme): the
        // look's come back at the next tick unless the person's settings now keep Windows' own.
        WM_SETTINGCHANGE
            if matches!(wparam as u32, windows_sys::Win32::UI::WindowsAndMessaging::SPI_SETCURSORS)
                || (wparam == 0 && setting_name_is(lparam, "Cursors")) =>
        {
            crate::pointers::windows_reloaded(&format!("WM_SETTINGCHANGE {wparam:#x}"));
            if ours() {
                reposition(bar);
            }
        }
        windows_sys::Win32::UI::WindowsAndMessaging::WM_THEMECHANGED => crate::pointers::windows_reloaded("WM_THEMECHANGED"),
        // The time format may have changed: the clock's widest time is worked out again.
        WM_SETTINGCHANGE if ours() => {
            with_app(|app| {
                app.clock_widest = widest_time(&app.regular);
                app.clock = clock_text(app.clock_offset);
            });
            reposition(bar);
        }
        WM_DISPLAYCHANGE | WM_DPICHANGED if ours() => {
            crate::pointers::windows_reloaded(if msg == WM_DISPLAYCHANGE { "WM_DISPLAYCHANGE" } else { "WM_DPICHANGED" });
            reposition_anew(bar);
        }
        // The screen went off or on, the session was locked or unlocked: the tick rests meanwhile.
        // A session coming back (unlocked, connected) may have Windows' own pointers loaded again.
        windows_sys::Win32::UI::WindowsAndMessaging::WM_POWERBROADCAST | windows_sys::Win32::UI::WindowsAndMessaging::WM_WTSSESSION_CHANGE
            if {
                if msg == windows_sys::Win32::UI::WindowsAndMessaging::WM_WTSSESSION_CHANGE
                    && matches!(
                        wparam as u32,
                        windows_sys::Win32::UI::WindowsAndMessaging::WTS_SESSION_UNLOCK
                            | windows_sys::Win32::UI::WindowsAndMessaging::WTS_CONSOLE_CONNECT
                            | windows_sys::Win32::UI::WindowsAndMessaging::WTS_REMOTE_CONNECT
                    )
                {
                    crate::pointers::windows_reloaded(&format!("WM_WTSSESSION_CHANGE {wparam}"));
                    // Windows' own unlock just happened (the password was
                    // Windows' to ask): the look's welcome screen, briefly
                    // (lot 4; `logon = windows` turns it off).
                    if wparam as u32 == windows_sys::Win32::UI::WindowsAndMessaging::WTS_SESSION_UNLOCK {
                        crate::logon::show_welcome();
                    }
                }
                idle::heard(bar, msg, wparam, lparam)
            } =>
        {
            return 1;
        }
        // Signing out or shutting down: put the Windows taskbar setting back while Explorer
        // is surely still running. The 100 ms tick leaves it alone from here on, or it would
        // hide it again (and switch its auto-hide back on) before the session ends.
        // While the stand-in for the notification area is up, the setting is asked for through
        // it and the record stays (`explorer::Kept::StandIn`); the record goes only at
        // WM_ENDSESSION, once the stand-in is gone and Windows' taskbar itself read back the
        // setting (the audit of 2026-12-02, finding 2).
        WM_QUERYENDSESSION => {
            log("the session may end: restoring the Windows taskbar");
            with_app(|app| app.ending = true);
            explorer::restore();
            // The Monitor Lines go with the bar (they come back if the session goes on), and the
            // look's mouse pointers.
            sync_lines();
            crate::pointers::give_back("the session may end");
            return 1;
        }
        WM_ENDSESSION => {
            // Restart Manager asks this program to close (an installer, an update): the bar
            // ends the ordinary way (the audit of 2026-12-02: it gave the taskbar back and ran
            // on, both taskbars showing).
            if wparam != 0 && (lparam as u32) & windows_sys::Win32::UI::WindowsAndMessaging::ENDSESSION_CLOSEAPP != 0 {
                log("Windows asks Bevel95 to close (Restart Manager): the bar ends");
                // SAFETY: our own window, on its own thread.
                unsafe { DestroyWindow(bar) };
                return 0;
            }
            if wparam != 0 {
                // The session ends for certain: the stand-in goes first, so the setting is put
                // back by Windows' taskbar itself and read back before the record goes. The probe
                // waits 1.5 s here, not 5 (Windows allows only a few seconds at this point).
                tray::stop();
                match explorer::restore_at_session_end() {
                    explorer::Restored::Kept { why, .. } => {
                        log(&format!("the session ends: the Windows taskbar's setting was not put back ({why:?}); the record stays for the next start"));
                    }
                    _ => log("the session ends: the Windows taskbar's setting is back"),
                }
                // A join of an open network under way is undone, as a keyed attempt's dialog
                // undoes its own (an outside review of 2026-12-12, finding 19).
                crate::key_dialog::end_open_joins("the session ends");
            } else {
                with_app(|app| app.ending = false);
                if ours() {
                    log("the session goes on: hiding the Windows taskbar again");
                    hide_windows_taskbar();
                }
            }
            return 0;
        }
        WM_DESTROY => {
            on_destroy(bar);
            return 0;
        }
        // Under Aero only, the stand-in tray names the bar as the taskband (`tray::set_taskband`):
        // a program's progress on its button (ITaskbarList3) comes here, drawn; every other
        // taskbar-list message is passed on to Explorer's own taskband (`progress::forward`). In
        // every other case these messages are not the bar's, as before Aero came.
        _ if crate::progress::is_taskband_message(msg) && crate::tray::taskband_named() => {
            if crate::progress::message(msg, wparam, lparam) {
                if crate::aero_only::progress_drawn(aero_now()) {
                    repaint();
                }
                if progress_moves() {
                    crate::frame::start(bar, PROGRESS);
                }
            } else {
                crate::progress::forward(msg, wparam, lparam);
            }
            return 0;
        }
        _ if msg != 0 && msg == SHELL_HOOK.load(Ordering::SeqCst) => {
            let id = lparam as u64;
            match wparam as u32 {
                HSHELL_FLASH => {
                    with_app(|app| app.flashing.insert(id));
                    crate::progress::flash_heard(id, Some(true));
                    // Aero's flash fades in at once; the other looks flash as they always have.
                    if progress_moves() {
                        repaint();
                        crate::frame::start(bar, PROGRESS);
                    }
                }
                // Its title or icon changed: read the icon again (a flash's off half too).
                HSHELL_REDRAW => {
                    with_app(|app| app.icons.remove(&id));
                    crate::progress::flash_heard(id, Some(false));
                    if progress_moves() {
                        crate::frame::start(bar, PROGRESS);
                    }
                }
                HSHELL_WINDOWACTIVATED | HSHELL_RUDEAPPACTIVATED => {
                    with_app(|app| app.flashing.remove(&id));
                    crate::progress::flash_heard(id, None);
                }
                HSHELL_WINDOWCREATED | HSHELL_WINDOWDESTROYED => {}
                // The next tick (within 0.1 s) steps behind it or comes back.
                HSHELL_FULLSCREENENTER | HSHELL_FULLSCREENEXIT => {
                    let entered = wparam as u32 == HSHELL_FULLSCREENENTER;
                    // Which kind of window (no title): Windows reports the classic desktop too.
                    let window = lparam as HWND;
                    log(&format!("shell: {} {} fullscreen", window_list::kind_of(window), if entered { "entered" } else { "left" }));
                    // The classic desktop (or its keyboard window) announced so: counted on its own
                    // (2026-12-09; once as it appears is known, never since at a click).
                    if entered && desktop::is_ours(window) {
                        static DESKTOP_FULLSCREEN: AtomicU32 = AtomicU32::new(0);
                        bevel_winkit::log::counted(&DESKTOP_FULLSCREEN, "shell: Windows announced the classic desktop as fullscreen");
                    }
                    with_app(|app| app.fullscreen.reported(lparam as HWND, entered));
                    return 0;
                }
                _ => return 0,
            }
            if ours() {
                refresh(bar);
            }
            return 0;
        }
        _ if msg != 0 && msg == TASKBAR_CREATED.load(Ordering::SeqCst) => {
            // Our own call for icons: nothing to do here.
            if tray::own_broadcast() {
                return 0;
            }
            // Explorer restarted: it forgot our reserved space and shows its taskbar again.
            // Programs have just sent their icons to whichever "Shell_TrayWnd" came first, maybe
            // Explorer's new one: ours goes in front again and asks once more.
            if ours() {
                log("Explorer restarted: hiding its taskbar and reserving our space again");
                hide_windows_taskbar();
                appbar::register(bar, WM_APPBAR.id());
                reposition_anew(bar);
                tray::keep_first();
                tray::broadcast_taskbar_created();
                tray::ask_again_soon();
            } else if own_icon::wanted() {
                // Switched to Windows' taskbar: Bevel95's icon goes to the new one.
                log("Explorer restarted: Bevel95's notification icon goes to Windows' taskbar again");
                let dpi = with_app(|app| app.dpi).unwrap_or(96);
                own_icon::show(bar, dpi);
            }
            return 0;
        }
        m if m == own_icon::WM_OWN_ICON.id() => {
            own_icon_event(bar, wparam, lparam);
            return 0;
        }
        _ => {}
    }
    // SAFETY: default handling for everything else.
    unsafe { DefWindowProcW(bar, msg, wparam, lparam) }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An outside review of 2026-12-12, finding 26, in the order of the events: a task button
    /// pressed while one of Bevel95's menus was in front (the press closes it, so the window seen in
    /// front is none: `tasks::front_seen`); the front changes to the button's window before the
    /// release; the release gives the mouse back (ReleaseCapture sends WM_CAPTURECHANGED at once,
    /// which forgets `press_front`); then the click. Decided from what the press saw, the window
    /// comes forward; decided from the front read after the capture went, it was minimized. The
    /// release takes the snapshot with the press, before ReleaseCapture, and hands it to the click
    /// (read in the source: the window procedure needs a live desktop).
    #[test]
    fn a_task_click_decides_from_the_front_its_press_saw() {
        use bevel_core::tasks::{Click, ClickState, click, front_seen};
        let seen = front_seen(Some(99), None, true);
        let state = |front| ClickState { front, minimized: false, list_was_open: false };
        assert_eq!(click(&[7], state(seen)), Click::Activate(7), "from the press's snapshot");
        assert_eq!(click(&[7], state(Some(7))), Click::Minimize(7), "from the front read after the capture went");
        let source = include_str!("bar.rs");
        let release = source.split("WM_LBUTTONUP => {").nth(1).and_then(|s| s.split("WM_CAPTURECHANGED => {").next()).unwrap();
        let taken = release.find("app.press_front.take()").expect("the release takes the snapshot");
        let given_back = release[taken..].find("ReleaseCapture()").expect("then gives the mouse back");
        assert!(given_back > 0);
        assert!(release.contains("click_task(bar, index, seen)"), "the snapshot goes to the click");
        let click_body = source.split("fn click_task(").nth(1).and_then(|s| s.split("\n}\n").next()).unwrap();
        assert!(!click_body.contains("press_front"), "the click never reads what the capture's end may have cleared");
    }

    /// An outside review of 2026-12-12, finding 38: switching only XP's drawing way (upscaled or
    /// exact) changes the bar's own flag (`luna`, which its task pictures read) and tells the open
    /// programs, which read settings.txt again as at a change of look (`look::load` sets their
    /// flag). Read in the source: the bar and the programs need a desktop.
    #[test]
    fn xps_drawing_way_reaches_the_bars_pictures_and_the_open_programs() {
        let source = include_str!("bar.rs");
        let branch = source.split("save_setting(\"xp_drawn\"").nth(1).and_then(|s| s.split("InvalidateRect").next()).unwrap();
        assert!(branch.contains("bevel_core::luna::set_upscaled(up)"), "the bar's own flag");
        assert!(branch.contains("kit::tell_programs_look_changed()"), "the open programs follow");
        let look = include_str!("../../winkit/src/look.rs");
        assert!(look.contains("bevel_core::luna::set_upscaled(settings.xp_upscaled)"), "a program's look sets it from settings.txt");
    }

    /// `check_place`'s readings become the rule's facts unchanged, Explorer's answer and setting
    /// not yet asked; and only a look that would correct asks them (the review of 2026-12-08).
    #[test]
    fn the_place_readings_become_the_rules_facts() {
        use bevel_core::bar_place::{Action, Watch};
        let rect = |left, top, right, bottom| RECT { left, top, right, bottom };
        let readings = PlaceReadings {
            reserving: true,
            fullscreen: false,
            monitor: rect(0, 0, 2560, 1440),
            work: rect(0, 0, 2560, 1380),
            bar: rect(0, 1384, 2560, 1440),
            windows_taskbar: Some(rect(0, 1438, 2560, 1510)),
            explorer: true,
            dpi: 144,
            whole_screen: false,
        };
        let f = place_facts(readings);
        assert_eq!((f.monitor.bottom, f.work.bottom, f.bar.top, f.bar.bottom), (1440, 1380, 1384, 1440));
        assert_eq!(f.windows_taskbar.map(|t| (t.top, t.bottom)), Some((1438, 1510)));
        assert_eq!((f.explorer, f.dpi, f.answers, f.windows_autohide), (true, 144, None, None));
        let w = Watch::default();
        assert!(w.would_correct(&f), "a 4 px gap would be corrected: Explorer is asked first");
        assert!(bevel_core::bar_place::needs_state(&f), "its window lies along the bottom");
        assert_eq!(bevel_core::bar_place::decide(&f, 0, 0), Action::Reassert, "a 2 px edge at 150% is auto-hidden");
        // Explorer gone (restarting): nothing asked, nothing corrected.
        let gone = place_facts(PlaceReadings { explorer: false, windows_taskbar: None, ..readings });
        assert!(!w.would_correct(&gone));
        // Agreeing: nothing asked.
        let agree = place_facts(PlaceReadings { work: rect(0, 0, 2560, 1384), ..readings });
        assert!(!w.would_correct(&agree));
    }

    /// The bar's registered messages and the `WM_APP + n` each replaced: the agreed list, kept here
    /// in the open (live tests and `tools\dev\postbar.ps1` post them by these names). A name or an
    /// old number changed, or a message added or taken away, must change this list too.
    const LISTED: [(&str, u32); 13] = [
        ("Bevel95.Bar.AppBar", 1),
        ("Bevel95.Bar.Command", 3),
        ("Bevel95.Bar.Size", 4),
        ("Bevel95.Bar.StartAction", 5),
        ("Bevel95.Bar.StartKey", 6),
        ("Bevel95.Bar.Theme", 7),
        ("Bevel95.Bar.OpenProperties", 8),
        ("Bevel95.Bar.ShortcutWizardEnded", 11),
        ("Bevel95.Bar.DragEsc", 13),
        ("Bevel95.Bar.Colors", 40),
        ("Bevel95.Bar.OwnIcon", 41),
        ("Bevel95.Bar.QuickLaunch", 42),
        ("Bevel95.Bar.Display", 43),
    ];

    /// The bar's messages that do or change something are registered by name, each its own, and
    /// are the agreed list above with their old numbers (on every clone and on GitHub's check);
    /// the only `WM_APP + n` left in the bar's files are those that only paint, read or answer
    /// (the fourth safety review of 2026-11-18, C3: a stray broadcast of `WM_APP + 3` with a
    /// command's code closed or restarted the bar).
    #[test]
    fn the_bars_messages_are_registered_by_name() {
        let mut names: Vec<&str> = BAR_MESSAGES.iter().map(|(m, _)| m.name()).collect();
        let registered: Vec<(&str, u32)> = BAR_MESSAGES.iter().map(|(m, old)| (m.name(), *old)).collect();
        assert_eq!(registered, LISTED, "the agreed list of the bar's messages and their old numbers");
        for (message, _) in &BAR_MESSAGES {
            assert!(message.name().starts_with("Bevel95.Bar."), "{}", message.name());
        }
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), BAR_MESSAGES.len(), "each name its own");
        let src = concat!(env!("CARGO_MANIFEST_DIR"), "/src/");
        let mut left: Vec<String> = Vec::new();
        for file in ["bar.rs", "keys.rs", "own_icon.rs", "popup.rs", "find_window.rs", "start_menu.rs", "add_shortcut.rs"] {
            for line in std::fs::read_to_string(format!("{src}{file}")).unwrap().lines() {
                let code = line.split("//").next().unwrap_or("");
                let declared = ["const ", "pub const "].iter().any(|d| code.trim_start().starts_with(d));
                if declared && code.contains("WM_APP + ") {
                    let name = code.split_whitespace().skip_while(|w| *w != "const").nth(1).unwrap_or(code);
                    left.push(name.trim_end_matches(':').to_string());
                }
            }
        }
        left.sort();
        // (WM_MENU_PRESENT, brief 125: a layered menu presents its picture again; it only paints)
        // (WM_MASK, 2026-12-09: like WM_RELEASE_WIN, the keyboard hook's thread posts it to itself)
        // (WM_MENU_GLASS: the glass's thread read 7's Start menu's glass; it only paints)
        assert_eq!(
            left,
            ["WM_FIND_PROGRAMS_READ", "WM_MASK", "WM_MENU_GLASS", "WM_MENU_PRESENT", "WM_PICTURES_ARRIVED", "WM_PLACES_READ", "WM_RELEASE_WIN", "WM_REPAINT", "WM_TASK_AT", "WM_VOLUME_CHANGED"]
        );
    }

    /// One bar holds the place; once it is given up (closed), a new bar takes it at once, while the
    /// old process still runs (the second safety review of 2026-11-18, B1).
    #[test]
    fn a_place_given_up_is_free_for_the_next_bar() {
        let name = format!("Local\\Bevel95.Test.Bar.{}", std::process::id());
        let first = take_place(&name).expect("the place is free");
        assert!(take_place(&name).is_none(), "a second bar meets the first");
        // An ordinary second start, not a failed one: no "could not start" box (`run`).
        assert_eq!(take_place_or_error(&name), Err(None));
        assert_ne!(place_refused(None), place_refused(Some(windows_sys::Win32::Foundation::ERROR_ACCESS_DENIED)), "told apart in the log");
        assert!(place_refused(Some(windows_sys::Win32::Foundation::ERROR_ACCESS_DENIED)).contains("error 5"));
        // SAFETY: the handle taken above.
        unsafe { CloseHandle(first as windows_sys::Win32::Foundation::HANDLE) };
        let next = take_place(&name).expect("given up: the next bar takes it");
        // SAFETY: as above.
        unsafe { CloseHandle(next as windows_sys::Win32::Foundation::HANDLE) };
    }

    /// The wait for a busy Explorer at the bar's exit (the fourth round of the repairs after the
    /// outside review of 2026-12-12, 2; the decision itself is `taskbar_record::wait_at_exit`'s test):
    /// decided in `on_destroy` from its restore, never after a panic or while the session ends; made
    /// only once the message loop has ended (the window gone) and AFTER the place was given up, so a
    /// new bar, `--after` and `--restore` are not held by it; each restore in it under the guard.
    #[test]
    fn the_exit_waits_for_explorer_only_after_the_window_and_the_place_are_gone() {
        let src = include_str!("bar.rs");
        let end = &src[src.find("fn on_destroy(").unwrap()..src.find("unsafe extern \"system\" fn bar_proc(").unwrap()];
        let (restore, decide, give_up) = (
            end.find("let restored = bevel_core::taskbar_record::give_back(").unwrap(),
            end.find("EXIT_WAIT_DUE.store(bevel_core::taskbar_record::waits_at_exit(restored, ordinary)").unwrap(),
            end.find("give_up_place();").unwrap(),
        );
        assert!(restore < decide && decide < give_up);
        assert!(end.contains("let ordinary = !bevel_winkit::panic::happened() && !with_app(|app| app.ending).unwrap_or(false);"));
        let run = &src[src.find("pub fn run() -> u32 {").unwrap()..src.find("fn wait_for_explorer_at_exit(").unwrap()];
        let (lp, wait) = (run.find("while GetMessageW(").unwrap(), run.find("wait_for_explorer_at_exit(msg.wParam as u32)").unwrap());
        assert!(lp < wait, "after the loop: the window is gone");
        let waiting = &src[src.find("fn wait_for_explorer_at_exit(").unwrap()..];
        let waiting = &waiting[..waiting.find("\n}\n").unwrap()];
        assert!(waiting.contains("explorer::first_window_answers_soon, || explorer::restore_unless_a_bar_runs(PLACE_NAME)"));
        assert!(waiting.contains("PeekMessageW") && !waiting.contains("explorer::restore()"), "messages handled; never the unguarded restore");
        // The session's end restores in its own handler, which never comes here.
        let session = &src[src.find("        WM_ENDSESSION => {").unwrap()..src.find("        WM_DESTROY => {").unwrap()];
        assert!(!session.contains("EXIT_WAIT_DUE"));
    }

    /// settings.txt that cannot be read (UTF-16, as Notepad can save it) is kept byte for byte: the
    /// bar runs on the defaults and a setting changed meanwhile is not saved over it (it was
    /// replaced by the defaults: the safety review of 2026-11-18, B1).
    #[test]
    fn an_unreadable_settings_file_is_never_replaced() {
        let dir = std::env::temp_dir().join(format!("bevel95-bar-settings-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.txt");
        let utf16: Vec<u8> =
            [0xFEFFu16].into_iter().chain("era = win2000\r\nscale = 3\r\n".encode_utf16()).flat_map(u16::to_le_bytes).collect();
        std::fs::write(&path, &utf16).unwrap();
        assert_eq!(settings_at(&path), Config::default());
        assert_eq!(std::fs::read(&path).unwrap(), utf16, "kept after the load");
        assert!(state_file::change_settings(&path, |t| config::with_setting(t, "scale", "2")).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), utf16, "kept after a save");
        // With a byte-order mark (UTF-8): read as if it were not there.
        std::fs::write(&path, b"\xEF\xBB\xBFera = win2000\r\n").unwrap();
        assert_eq!(settings_at(&path).era, bevel_core::theme::Era::Win2000);
        // Missing: created with the defaults.
        std::fs::remove_file(&path).unwrap();
        assert_eq!(settings_at(&path), Config::default());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), config::DEFAULT_FILE);
        // Readable but not Bevel95's (no mark): read for this run, never written (the third
        // safety review of 2026-11-18, A1: a setting changed wrote Bevel95's keys into it).
        let theirs: &[u8] = b"[Options]\r\nscale = 3\r\n";
        std::fs::write(&path, theirs).unwrap();
        let _ = settings_at(&path);
        assert!(state_file::change_settings(&path, |t| config::with_setting(t, "era", "win98")).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), theirs, "their file byte for byte");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
