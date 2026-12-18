//! Logon, welcome and lock screens on Windows (lot 4, front B, 2026-12-16): the
//! host side of the core's screens (`bevel_core::logon`). One layered, topmost
//! window of our own over the bar's monitor, painted by the core at 1× and
//! enlarged by the size in force, as the Alt-Tab box is — but this one takes the
//! focus while it stands (it is a screen, not a tooltip) and gives it back when
//! it goes.
//!
//! **This program never collects a password, and never replaces the real sign-in
//! screen.** That would take a credential provider registered with the system —
//! a system modification, outside Bevel Frutivia's rule (`docs/logon-screens.md`).
//! What stands here is only what needs no authentication:
//!
//! - the look's **welcome** screen after Windows' own logon (the bar starting
//!   moments after `WTSLogonTime`) and after Windows' own unlock
//!   (`WTS_SESSION_UNLOCK`, registered already for the idle tick);
//! - our **lock curtain** (the era's lock screen, its own shortcut in the
//!   power menu) — a click or a key lifts it asking nothing (Unlock in the
//!   classic, Vista and 7 looks); no screen mentions a password at all
//!   (Athrio, 2026-12-17: the password is Windows' own). The system's real
//!   lock keeps its own separate paths — Vista's lock button and the power
//!   menu's "Lock (Windows)", both `LockWorkStation` at once, and the same
//!   labelled button on the curtain — and the era screen never replaces it;
//! - the look's **user list** for Switch User — choosing another account calls
//!   `LockWorkStation` too, and Windows' own sign-in asks their password and
//!   does the switching, exactly where Windows' own Switch User ends;
//! - the **logging-off** screen, then the real `ExitWindowsEx` logoff.
//!
//! Users are the real local accounts (`NetUserEnum`, disabled ones left out, the
//! current account first); pictures are the account pictures Windows itself
//! names (read only, `account_picture`), the neutral code-drawn silhouette where
//! an account has none. Background and sounds come from the user's own era asset
//! pack where it has them, hash-verified (`era_assets`); absent, the code-drawn
//! backdrop and silence. Vista/7's ISOs are temporarily missing from the owner's
//! media, so their backdrop is that neutral fallback until they return.
//!
//! The setting is `logon = own | windows` (own by default, as `alt_tab`);
//! `set_enabled` is told it on every tick, and `windows` makes every entry go
//! straight to Windows' own screens, as before this lot. Nothing outside this
//! process is changed either way: no system file, no registry write, no hook.
//!
//! shortcut: the screen stands on the bar's monitor only, like the Alt-Tab box;
//! another monitor keeps showing the desktop behind our curtain (one more
//! reason the curtain asks nothing and the real lock is Windows' own
//! away). Upgrade with a window per monitor when the bar learns other monitors.

use std::cell::RefCell;
use std::ptr::{null, null_mut};
use std::time::Instant;

use bevel_core::era_assets::PackEra;
use bevel_core::fb::{Framebuffer, Icon, Rect};
use bevel_core::logon as core;
use bevel_core::scale::Scale;
use bevel_core::text::{Font, Fonts};
use bevel_core::theme::{self, Theme};
use windows_sys::Win32::Foundation::{FILETIME, HWND, LPARAM, LRESULT, SYSTEMTIME, WPARAM};
use windows_sys::Win32::NetworkManagement::NetManagement::{
    FILTER_NORMAL_ACCOUNT, NetApiBufferFree, NetUserEnum, UF_ACCOUNTDISABLE, USER_INFO_1,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::RemoteDesktop::{
    WTS_CURRENT_SERVER_HANDLE, WTS_CURRENT_SESSION, WTSFreeMemory, WTSLogonTime, WTSQuerySessionInformationW,
};
use windows_sys::Win32::System::Shutdown::{EWX_LOGOFF, ExitWindowsEx, LockWorkStation, SHTDN_REASON_FLAG_PLANNED};
use windows_sys::Win32::System::SystemInformation::{GetLocalTime, GetSystemTimeAsFileTime};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    SetFocus, VK_DOWN, VK_ESCAPE, VK_LEFT, VK_RETURN, VK_RIGHT, VK_TAB, VK_UP,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, GetForegroundWindow, HWND_TOPMOST, KillTimer, RegisterClassW, SW_HIDE,
    SW_SHOW, SetForegroundWindow, SetTimer, SetWindowPos, ShowWindow, WM_KEYDOWN, WM_LBUTTONDOWN,
    WM_MOUSEMOVE, WM_SYSKEYDOWN, WM_TIMER, WNDCLASSW, WS_EX_LAYERED, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

use crate::bar::with_app;
use crate::log::{log, log_win32};
use crate::util::{point, wide};

/// The screen window's class (registered at the first use, as the Alt-Tab box's).
pub const LOGON_CLASS: &str = "Bevel95Logon";

/// The screen's timer: the welcome/logging-off/waiting clocks, the spinner, the
/// lock curtain's clock minute. 50 ms is soon enough to feel instant.
const TIMER: usize = 1;
const TIMER_MS: u32 = 50;
/// The welcome screen shows at bar start only if the session signed in this
/// recently: the bar autostarts at logon, and a manual restart hours later must
/// not replay the welcome.
const WELCOME_AFTER_LOGON_MS: i64 = 180_000;
/// The most accounts listed (the current one first, so it always stands).
const MAX_USERS: usize = 8;

struct Open {
    screen: core::Screen,
    layout: core::Layout,
    pictures: Vec<Option<Icon>>,
    background: Option<Icon>,
    branding: Option<Icon>,
    frame: Option<Icon>,
    pack_era: PackEra,
    scale: Scale,
    theme: &'static Theme,
    fonts: (Font, Font),
    /// Where the screen stands, in screen pixels (the bar's monitor).
    at: Rect,
    /// The window in front before us, given the focus back when we go.
    previous: HWND,
    clock: String,
    date: String,
    last_frame: u64,
}

struct State {
    hwnd: HWND,
    open: Option<Open>,
    enabled: bool,
    /// The after-logon welcome was already considered this run.
    logon_checked: bool,
    epoch: Instant,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State {
        hwnd: null_mut(),
        open: None,
        enabled: true,
        logon_checked: false,
        epoch: Instant::now(),
    });
}

fn now_ms() -> u64 {
    STATE.with(|s| s.borrow().epoch.elapsed().as_millis() as u64)
}

/// The setting, told on every tick (as `alt_tab::set_enabled` is): switching it
/// off takes the screen away at once.
pub fn set_enabled(on: bool) {
    STATE.with(|s| s.borrow_mut().enabled = on);
    if !on {
        close();
    }
}

fn enabled() -> bool {
    STATE.with(|s| s.borrow().enabled)
}

/// Every tick: once, at the bar's start, the welcome screen if the session has
/// just signed in (the bar autostarts at logon). Later ticks do nothing here —
/// the screen's own timer runs it while it stands.
pub fn tick() {
    let check = STATE.with(|s| {
        let mut s = s.borrow_mut();
        if s.logon_checked {
            false
        } else {
            s.logon_checked = true;
            s.enabled
        }
    });
    if check && signed_in_moments_ago() {
        log("logon: the session signed in moments ago; the welcome screen shows");
        show_welcome();
    }
}

/// Whether `WTSLogonTime` is within `WELCOME_AFTER_LOGON_MS` of now. Unknown
/// (the query refused): no welcome — a screen that appears for no reason is
/// worse than one that does not.
fn signed_in_moments_ago() -> bool {
    // SAFETY: documented query; the buffer is freed with WTSFreeMemory.
    unsafe {
        let mut buffer: *mut u16 = null_mut();
        let mut bytes = 0u32;
        let ok = WTSQuerySessionInformationW(
            WTS_CURRENT_SERVER_HANDLE,
            WTS_CURRENT_SESSION,
            WTSLogonTime,
            &mut buffer,
            &mut bytes,
        );
        if ok == 0 || buffer.is_null() || bytes < 8 {
            if !buffer.is_null() {
                WTSFreeMemory(buffer.cast());
            }
            return false;
        }
        let logon = *(buffer as *const i64);
        WTSFreeMemory(buffer.cast());
        let mut now = FILETIME::default();
        GetSystemTimeAsFileTime(&mut now);
        let now = (i64::from(now.dwHighDateTime) << 32) | i64::from(now.dwLowDateTime);
        // FILETIME counts 100 ns steps.
        let ago_ms = (now - logon) / 10_000;
        (0..=WELCOME_AFTER_LOGON_MS).contains(&ago_ms)
    }
}

/// The welcome screen (after the system's logon or unlock). Nothing is asked;
/// a click, a key or the timer takes it away.
pub fn show_welcome() {
    if enabled() {
        show(core::State::Welcome { user: 0 });
    }
}

/// Our lock curtain, from the bar/menu's Lock. False where the setting or the
/// look has no screen of ours: the caller then locks for real, as before.
pub fn show_lock() -> bool {
    enabled() && show(core::State::Locked { user: 0 })
}

/// The user list, from Switch User. False as `show_lock`.
pub fn show_choose_user() -> bool {
    enabled() && show(core::State::ChooseUser)
}

/// The logging-off screen; its timer really logs off. False as `show_lock`:
/// the caller logs off at once, as before.
pub fn begin_logoff() -> bool {
    enabled() && show(core::State::LoggingOff { user: 0 })
}

/// Takes the screen away (the setting switched off, the bar ending, a choice
/// made), giving the focus back to the window that had it. The window itself
/// is kept hidden for the next showing; it goes with the process.
pub fn close() {
    let (hwnd, open) = STATE.with(|s| {
        let mut s = s.borrow_mut();
        (s.hwnd, s.open.take())
    });
    if hwnd.is_null() {
        return;
    }
    // SAFETY: our own window and its timer; the previous window may have gone,
    // which SetForegroundWindow simply refuses.
    unsafe {
        KillTimer(hwnd, TIMER);
        if let Some(open) = open {
            ShowWindow(hwnd, SW_HIDE);
            if !open.previous.is_null() {
                SetForegroundWindow(open.previous);
            }
        }
    }
}

/// Shows the screen in `state` over the bar's monitor. False where the look
/// has no logon screen (3.1) or Windows refused the window.
fn show(state: core::State) -> bool {
    let Some((look, pack_era, scale, monitor, theme, fonts)) = with_app(|app| {
        let look = core::Look::of(app.era, app.bar_style)?;
        let pack_era = PackEra::of(app.era, app.bar_style);
        let fonts = (app.fonts().regular.clone(), app.fonts().bold.clone());
        Some((look, pack_era, app.scale, app.monitor, theme::windows_theme(app.theme), fonts))
    })
    .flatten() else {
        return false;
    };
    let (users, pictures) = real_users();
    let current = users.iter().position(|u| u.current).unwrap_or(0);
    let state = match state {
        core::State::Welcome { .. } => core::State::Welcome { user: current },
        core::State::Locked { .. } => core::State::Locked { user: current },
        core::State::LoggingOff { .. } => core::State::LoggingOff { user: current },
        other => other,
    };
    let screen = core::Screen::new(look, users, state, now_ms());
    let field = Rect::new(
        0,
        0,
        scale.old_fit(monitor.right - monitor.left),
        scale.old_fit(monitor.bottom - monitor.top),
    );
    let layout = core::layout(look, state, screen.users.len(), field);
    let at = Rect::new(monitor.left, monitor.top, monitor.right - monitor.left, monitor.bottom - monitor.top);
    let background = crate::era_assets::picture_large(pack_era, core::BACKGROUND_PICTURE, 1920);
    // The era's own logon furniture from the person's pack (lot 11):
    // branding/logo and picture frame; absent, drawn by code.
    let branding = crate::era_assets::picture_large(pack_era, core::BRANDING_PICTURE, 720)
        .or_else(|| crate::era_assets::picture_large(pack_era, core::LOGO_PICTURE, 720));
    let frame = crate::era_assets::picture_large(pack_era, core::FRAME_PICTURE, 256);
    let (clock, date) = clock_and_date();
    let hwnd = window();
    if hwnd.is_null() {
        return false;
    }
    // SAFETY: a plain query.
    let previous = unsafe { GetForegroundWindow() };
    STATE.with(|s| {
        s.borrow_mut().open = Some(Open {
            screen,
            layout,
            pictures,
            background,
            branding,
            frame,
            pack_era,
            scale,
            theme,
            fonts,
            at,
            previous,
            clock,
            date,
            last_frame: u64::MAX,
        });
    });
    // An open menu of ours closes as the screen takes over, as Windows' own does.
    crate::popup::close(false);
    paint();
    // SAFETY: our own window, shown above everything and given the focus (it is
    // a screen); its timer.
    unsafe {
        ShowWindow(hwnd, SW_SHOW);
        SetWindowPos(hwnd, HWND_TOPMOST, at.x, at.y, at.w, at.h, 0);
        SetForegroundWindow(hwnd);
        SetFocus(hwnd);
        SetTimer(hwnd, TIMER, TIMER_MS, None);
    }
    // The era's sound from the person's pack, where it has one; else silence.
    match state {
        core::State::Welcome { .. } => crate::era_assets::play(pack_era, core::WELCOME_SOUND),
        core::State::Locked { .. } | core::State::ChooseUser => crate::era_assets::play(pack_era, core::LOCK_SOUND),
        core::State::LoggingOff { .. } => crate::era_assets::play(pack_era, core::LOGOFF_SOUND),
        _ => {}
    }
    log(&format!("logon: {} screen ({:?})", look.title(), state));
    true
}

/// Our screen window, made at the first use (null if Windows refused).
fn window() -> HWND {
    let hwnd = STATE.with(|s| s.borrow().hwnd);
    if !hwnd.is_null() {
        return hwnd;
    }
    let class = wide(LOGON_CLASS);
    // SAFETY: a window of our own registered class. Registering a class that is
    // already registered fails and is ignored: the class is ours either way.
    let hwnd = unsafe {
        let wc = WNDCLASSW {
            lpfnWndProc: Some(logon_proc),
            hInstance: GetModuleHandleW(null()),
            lpszClassName: class.as_ptr(),
            ..Default::default()
        };
        RegisterClassW(&wc);
        CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            class.as_ptr(),
            null(),
            WS_POPUP,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        )
    };
    if hwnd.is_null() {
        log_win32("CreateWindowExW(logon screen)");
    } else {
        crate::glass::leave_out(hwnd);
        crate::peek::keep(hwnd);
        STATE.with(|s| s.borrow_mut().hwnd = hwnd);
    }
    hwnd
}

/// Paints the screen as it now stands.
fn paint() {
    let Some((hwnd, at, picture, coverage)) = STATE.with(|s| {
        let s = s.borrow();
        let open = s.open.as_ref()?;
        let shown_users: Vec<core::ShownUser> =
            open.pictures.iter().map(|p| core::ShownUser { picture: p.as_ref() }).collect();
        let shown = core::Shown {
            users: &shown_users,
            background: open.background.as_ref(),
            clock: &open.clock,
            date: &open.date,
            branding: open.branding.as_ref(),
            frame: open.frame.as_ref(),
        };
        let mut fb = Framebuffer::new(open.layout.window.w, open.layout.window.h, 0xFF00_0000);
        let fonts = Fonts { regular: &open.fonts.0, bold: &open.fonts.1 };
        core::paint(&mut fb, open.theme, &fonts, &open.screen, &open.layout, &shown, open.screen.frame(now_ms()));
        // The screen is opaque whole: every pixel's see-through share is full.
        let coverage = vec![255u8; fb.pixels.len()];
        let (picture, coverage) = crate::layered::enlarged(open.scale, &fb, &coverage);
        Some((s.hwnd, open.at, picture, coverage))
    }) else {
        return;
    };
    crate::layered::present(hwnd, at, &picture, &coverage);
}

/// Carries out a core action.
fn finish(action: core::Action) {
    match action {
        core::Action::None => {}
        core::Action::Repaint => {
            // The layout follows the state (choosing a user, switching from the
            // curtain to the list); the welcome sound plays as it appears.
            let welcomed = STATE.with(|s| {
                let mut s = s.borrow_mut();
                let Some(open) = s.open.as_mut() else { return false };
                let field = open.layout.window;
                open.layout = core::layout(open.screen.look, open.screen.state, open.screen.users.len(), field);
                matches!(open.screen.state, core::State::Welcome { .. })
            });
            paint();
            if welcomed {
                if let Some(era) = STATE.with(|s| s.borrow().open.as_ref().map(|o| o.pack_era)) {
                    crate::era_assets::play(era, core::WELCOME_SOUND);
                }
            }
        }
        core::Action::Dismiss => close(),
        core::Action::SystemLock | core::Action::SwitchTo(_) => {
            // The system's own lock/sign-in, where the password is asked and the
            // switching is done. Paint the waiting screen first where the core
            // put us in it, so the handover is seen, then hand over.
            finish(core::Action::Repaint);
            // SAFETY: plain Win32 call, the same Win+L makes.
            if unsafe { LockWorkStation() } == 0 {
                log_win32("LockWorkStation (logon screen)");
                STATE.with(|s| {
                    if let Some(open) = s.borrow_mut().open.as_mut() {
                        open.screen.back_to_choose(now_ms());
                    }
                });
                finish(core::Action::Repaint);
            } else {
                // Windows' sign-in owns the screen now; when this session comes
                // back, the unlock welcome shows.
                close();
            }
        }
        core::Action::Power => {
            close();
            crate::dialogs::open(bevel_core::dialog::DialogKind::ShutDown);
        }
        core::Action::Accessibility => {
            close();
            // Windows' own Ease of Access settings page, as the Control Panel's
            // links open the host's pages.
            crate::window_list::launch("ms-settings:easeofaccess");
        }
        core::Action::LogOff => {
            // SAFETY: plain Win32 call, as the Log Off dialog's Yes made before.
            if unsafe { ExitWindowsEx(EWX_LOGOFF, SHTDN_REASON_FLAG_PLANNED) } == 0 {
                log_win32("ExitWindowsEx(log off, logon screen)");
                close();
            }
        }
    }
}

/// A point of the window in the layout's 1× pixels.
fn layout_point(open: &Open, x: i32, y: i32) -> (i32, i32) {
    (open.scale.old_in(x, open.layout.window.w), open.scale.old_in(y, open.layout.window.h))
}

/// The screen's window procedure: clicks, keys and the timer go to the core.
pub unsafe extern "system" fn logon_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_LBUTTONDOWN => {
            let (x, y) = point(lparam);
            let action = STATE.with(|s| {
                let mut s = s.borrow_mut();
                let Some(open) = s.open.as_mut() else { return core::Action::None };
                let (lx, ly) = layout_point(open, x, y);
                open.screen.click(&open.layout.clone(), lx, ly, now_ms())
            });
            finish(action);
            return 0;
        }
        WM_MOUSEMOVE => {
            let (x, y) = point(lparam);
            let changed = STATE.with(|s| {
                let mut s = s.borrow_mut();
                let Some(open) = s.open.as_mut() else { return false };
                let (lx, ly) = layout_point(open, x, y);
                let layout = open.layout.clone();
                open.screen.hover_at(&layout, lx, ly)
            });
            if changed {
                paint();
            }
            return 0;
        }
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            let key = match wparam as u16 {
                VK_RETURN => core::Key::Enter,
                VK_ESCAPE => core::Key::Escape,
                VK_TAB => core::Key::Tab,
                VK_UP => core::Key::Up,
                VK_DOWN => core::Key::Down,
                VK_LEFT => core::Key::Left,
                VK_RIGHT => core::Key::Right,
                _ => core::Key::Other,
            };
            let action = STATE.with(|s| {
                let mut s = s.borrow_mut();
                let Some(open) = s.open.as_mut() else { return core::Action::None };
                open.screen.key(key, now_ms())
            });
            finish(action);
            return 0;
        }
        WM_TIMER if wparam == TIMER => {
            let action = STATE.with(|s| {
                let mut s = s.borrow_mut();
                let Some(open) = s.open.as_mut() else { return core::Action::None };
                open.screen.tick(now_ms())
            });
            if action != core::Action::None {
                finish(action);
                return 0;
            }
            // The spinner/dots step, and the lock curtain's clock minute.
            let repaint = STATE.with(|s| {
                let mut s = s.borrow_mut();
                let Some(open) = s.open.as_mut() else { return false };
                let frame = open.screen.frame(now_ms());
                let spinning = matches!(
                    open.screen.state,
                    core::State::Welcome { .. } | core::State::Waiting { .. } | core::State::LoggingOff { .. }
                );
                let (clock, date) = clock_and_date();
                let minute = clock != open.clock;
                open.clock = clock;
                open.date = date;
                let stepped = spinning && frame != open.last_frame;
                open.last_frame = frame;
                stepped || minute
            });
            if repaint {
                paint();
            }
            return 0;
        }
        _ => {}
    }
    // SAFETY: default handling.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

/// The real local accounts and their pictures: `NetUserEnum` (normal accounts,
/// disabled ones and machine accounts left out), the current account first and
/// marked, capped at `MAX_USERS`. The current account stands even where the
/// enumeration refuses (a domain PC, say): the screens then list one user,
/// which is the truth this process can see.
fn real_users() -> (Vec<core::User>, Vec<Option<Icon>>) {
    let current_name = crate::start_menu::user_name();
    let mut names: Vec<String> = Vec::new();
    // SAFETY: documented enumeration; the buffer is freed with NetApiBufferFree.
    unsafe {
        let mut buffer: *mut u8 = null_mut();
        let mut read = 0u32;
        let mut total = 0u32;
        let status = NetUserEnum(
            null(),
            1,
            FILTER_NORMAL_ACCOUNT,
            &mut buffer,
            u32::MAX, // MAX_PREF_LENGTH
            &mut read,
            &mut total,
            null_mut(),
        );
        if status == 0 && !buffer.is_null() {
            let entries = std::slice::from_raw_parts(buffer as *const USER_INFO_1, read as usize);
            for entry in entries {
                if entry.usri1_flags & UF_ACCOUNTDISABLE != 0 {
                    continue;
                }
                let name = wide_string(entry.usri1_name);
                if name.is_empty() || name.ends_with('$') {
                    continue;
                }
                names.push(name);
            }
            NetApiBufferFree(buffer.cast());
        } else if !buffer.is_null() {
            NetApiBufferFree(buffer.cast());
        }
    }
    // The current account first, the rest as Windows listed them.
    names.retain(|n| !n.eq_ignore_ascii_case(&current_name));
    names.insert(0, current_name.clone());
    names.truncate(MAX_USERS);
    let users: Vec<core::User> = names
        .iter()
        .enumerate()
        .map(|(i, name)| core::User {
            name: name.clone(),
            detail: if i == 0 { "Signed in".to_string() } else { String::new() },
            current: i == 0,
        })
        .collect();
    let pictures = names
        .iter()
        .enumerate()
        .map(|(i, name)| {
            if i == 0 {
                crate::account_picture::get().map(|icon| (*icon).clone())
            } else {
                crate::account_picture::for_user(name)
            }
        })
        .collect();
    (users, pictures)
}

/// A null-terminated wide string Windows handed us, as a `String`.
fn wide_string(text: *mut u16) -> String {
    if text.is_null() {
        return String::new();
    }
    // SAFETY: NetUserEnum's strings are null-terminated; the scan is bounded.
    unsafe {
        let mut len = 0usize;
        while len < 512 && *text.add(len) != 0 {
            len += 1;
        }
        String::from_utf16_lossy(std::slice::from_raw_parts(text, len))
    }
}

/// The clock and date lines for the glass lock screen, in the PC's own time.
fn clock_and_date() -> (String, String) {
    let mut t = SYSTEMTIME::default();
    // SAFETY: plain call with a valid out-pointer.
    unsafe { GetLocalTime(&mut t) };
    const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
    const MONTHS: [&str; 12] = [
        "January", "February", "March", "April", "May", "June", "July", "August", "September", "October",
        "November", "December",
    ];
    let day = DAYS.get(t.wDayOfWeek as usize).copied().unwrap_or("");
    let month = MONTHS.get(t.wMonth.saturating_sub(1) as usize).copied().unwrap_or("");
    (format!("{:02}:{:02}", t.wHour, t.wMinute), format!("{day}, {} {month}", t.wDay))
}
