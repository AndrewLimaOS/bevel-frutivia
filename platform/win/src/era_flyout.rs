//! Battery and network flyouts of the era (XP/Vista/7), painted by
//! `bevel_core::era_tray` -- never Windows 11's quick settings
//! (Athrio, 2026-12-23). A click on our bar's battery or (on XP)
//! network icon opens this panel above the bar; the foot link is the
//! one named place the host's own settings still open. Vista/7
//! network keeps `seven_network`, volume keeps its own flyouts.

use std::cell::RefCell;
use std::ptr::{null, null_mut};

use bevel_core::era_tray::{self, TrayEra};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{BeginPaint, EndPaint, PAINTSTRUCT};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{VK_ESCAPE, VK_RETURN};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetForegroundWindow, IsWindow, PostMessageW,
    SW_SHOW, SetForegroundWindow, ShowWindow, WA_INACTIVE, WM_ACTIVATE, WM_ERASEBKGND, WM_KEYDOWN,
    WM_LBUTTONDOWN, WM_PAINT, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

use crate::log::log_win32;
use crate::util::{blit, point, take_focus, wide};

pub const ERA_FLYOUT_CLASS: &str = "Bevel95EraFlyout";

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Battery,
    Network,
}

struct Open {
    hwnd: HWND,
    kind: Kind,
    era: TrayEra,
    previous: HWND,
}

thread_local! {
    static OPEN: RefCell<Option<Open>> = const { RefCell::new(None) };
}

pub fn era_of(style: bevel_core::theme::BarStyle) -> Option<TrayEra> {
    use bevel_core::theme::BarStyle;
    match style {
        BarStyle::Xp => Some(TrayEra::Xp),
        BarStyle::Vista => Some(TrayEra::Vista),
        BarStyle::Seven => Some(TrayEra::Seven),
        _ => None,
    }
}

/// Opens the era panel for `kind` above the bar. False when the look
/// has no era panel (classic looks keep their status windows).
pub fn open(owner: HWND, kind: Kind) -> bool {
    close(false);
    let Some((era, net, power, monitor, bar_top)) = crate::bar::tray_snapshot() else {
        return false;
    };
    let _ = (net, power);
    let (w, h) = (era_tray::WIDTH, era_tray::HEIGHT);
    let x = (monitor.right() - w - 8).max(monitor.x);
    let y = (bar_top - h - 4).max(monitor.y);
    let class = wide(ERA_FLYOUT_CLASS);
    // SAFETY: a registered class; owned by the bar.
    let (hwnd, previous) = unsafe {
        let previous = GetForegroundWindow();
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            class.as_ptr(),
            null(),
            WS_POPUP,
            x,
            y,
            w,
            h,
            owner,
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        (hwnd, previous)
    };
    if hwnd.is_null() {
        log_win32("CreateWindowExW(era flyout)");
        return false;
    }
    OPEN.with(|cell| *cell.borrow_mut() = Some(Open { hwnd, kind, era, previous }));
    // SAFETY: our own window.
    unsafe {
        ShowWindow(hwnd, SW_SHOW);
        take_focus(hwnd);
    }
    true
}

pub fn close(restore_focus: bool) {
    let open = OPEN.with(|cell| cell.borrow_mut().take());
    if let Some(open) = open {
        // SAFETY: our own window; the previous window only if it stands.
        unsafe {
            if IsWindow(open.hwnd) != 0 {
                DestroyWindow(open.hwnd);
            }
            if restore_focus && IsWindow(open.previous) != 0 {
                SetForegroundWindow(open.previous);
            }
        }
    }
}

fn paint(hwnd: HWND) {
    let Some((kind, era)) = OPEN.with(|cell| cell.borrow().as_ref().map(|o| (o.kind, o.era))) else {
        return;
    };
    let Some((_, net, power, _, _)) = crate::bar::tray_snapshot() else { return };
    let fb = match kind {
        Kind::Battery => era_tray::paint_battery(era, &power),
        Kind::Network => era_tray::paint_network(era, &net),
    };
    // SAFETY: painting our own window.
    unsafe {
        let mut ps: PAINTSTRUCT = std::mem::zeroed();
        let dc = BeginPaint(hwnd, &mut ps);
        blit(dc, &fb, fb.width);
        EndPaint(hwnd, &ps);
    }
}

pub extern "system" fn era_flyout_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            paint(hwnd);
            return 0;
        }
        WM_ERASEBKGND => return 1,
        WM_LBUTTONDOWN => {
            let (x, y) = point(lparam);
            let link = OPEN.with(|cell| {
                cell.borrow().as_ref().map(|o| (o.kind, era_tray::LINK.contains(x, y)))
            });
            close(false);
            if let Some((kind, true)) = link {
                // The named host link: Windows' own settings page.
                crate::window_list::launch(match kind {
                    Kind::Battery => crate::status::POWER_METER,
                    Kind::Network => crate::status::WIFI_LIST,
                });
            }
            return 0;
        }
        WM_KEYDOWN if wparam as u16 == VK_ESCAPE => {
            close(true);
            return 0;
        }
        WM_KEYDOWN if wparam as u16 == VK_RETURN => {
            let kind = OPEN.with(|cell| cell.borrow().as_ref().map(|o| o.kind));
            close(false);
            if let Some(kind) = kind {
                crate::window_list::launch(match kind {
                    Kind::Battery => crate::status::POWER_METER,
                    Kind::Network => crate::status::WIFI_LIST,
                });
            }
            return 0;
        }
        WM_ACTIVATE if (wparam & 0xFFFF) as u32 == WA_INACTIVE => {
            // Defer: destroying inside activation confuses focus.
            // SAFETY: our own window.
            unsafe { PostMessageW(hwnd, WM_CLOSE_DEFERRED, 0, 0) };
            return 0;
        }
        WM_CLOSE_DEFERRED => {
            close(false);
            return 0;
        }
        _ => {}
    }
    // SAFETY: default handling for everything else.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

const WM_CLOSE_DEFERRED: u32 = 0x8000 + 0x51;
