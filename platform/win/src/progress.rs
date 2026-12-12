//! A program's progress on its taskbar button (ITaskbarList3's SetProgressState and
//! SetProgressValue: a download, a copy, a player's position). The program's own process hands it
//! to the taskbar: the in-process TaskbarList finds the first "Shell_TrayWnd" (FindWindow) and
//! sends WM_USER + 65 (the state: wParam the window, lParam TBPF_*) and WM_USER + 64 (the value:
//! lParam done of 65534) to the window its "TaskbandHWND" property names, as ManagedShell's
//! TasksService reads them. Explorer's own taskbar window names its "MSTaskSwWClass" so (seen on
//! Windows 11, 2026-12-09); Bevel95's stand-in tray is the first "Shell_TrayWnd"
//! (`tray::start`), and under Aero only it names the bar (`tray::set_taskband`; in every other look
//! and under Windows 7 Basic it names none, as before Aero came), so the messages come here. Each
//! is passed on to Explorer's taskband, posted (`forward`: the bar never waits for Explorer), and
//! so is every other taskbar-list message (WM_USER to WM_APP - 1) Bevel95 does not handle, so
//! nothing is dropped and Explorer's taskbar stays up to date for a switch back to Windows'
//! taskbar. Whether programs send or post them is written to the log once a run per message
//! number. Nothing is injected or hooked.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ptr::null;

use bevel_core::seven::{Flash, Progress};
use windows_sys::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetPropW, ISMEX_NOTIFY, ISMEX_SEND, InSendMessageEx, IsWindow, PostMessageW, WM_APP, WM_USER};

use crate::log::log;
use crate::util::wide;

/// The window property the in-process TaskbarList reads off the first "Shell_TrayWnd".
pub const PROP: &str = "TaskbandHWND";
const SET_VALUE: u32 = WM_USER + 64;
const SET_STATE: u32 = WM_USER + 65;
/// ITaskbarList3's states (TBPFLAG).
const INDETERMINATE: u32 = 1;
const NORMAL: u32 = 2;
const ERROR: u32 = 4;
const PAUSED: u32 = 8;

thread_local! {
    /// Each window's state and value (done of 65534), while it shows progress.
    static SHOWN: RefCell<HashMap<u64, (u32, u16)>> = RefCell::new(HashMap::new());
}

/// Takes a progress message sent to the bar (true), or says it is none (false).
pub fn message(msg: u32, wparam: WPARAM, lparam: LPARAM) -> bool {
    if msg != SET_VALUE && msg != SET_STATE {
        return false;
    }
    SHOWN.with(|shown| {
        let mut shown = shown.borrow_mut();
        let e = shown.entry(wparam as u64).or_insert((0, 0));
        if msg == SET_STATE {
            e.0 = lparam as u32;
        } else {
            e.1 = lparam.clamp(0, 65534) as u16;
            // A value moves a bar with no state or the marquee to the normal one (ITaskbarList3's
            // rule for SetProgressValue).
            if e.0 == 0 || e.0 == INDETERMINATE {
                e.0 = NORMAL;
            }
        }
        // TBPF_NOPROGRESS takes the bar away; a closed window's goes too.
        // SAFETY: IsWindow accepts any value.
        shown.retain(|&id, e| e.0 != 0 && unsafe { IsWindow(id as HWND) } != 0);
    });
    post_to_band(msg, wparam, lparam);
    true
}

/// Whether `msg` is one a program's TaskbarList sends the taskband (WM_USER to WM_APP - 1; the bar
/// has none of its own there: its messages are registered by name).
pub fn is_taskband_message(msg: u32) -> bool {
    (WM_USER..WM_APP).contains(&msg)
}

/// A taskbar-list message Bevel95 does not handle (an overlay icon, thumbnail buttons, a tab's
/// order...): passed on to Explorer's own taskband, as the progress is, so nothing is dropped and
/// Explorer's taskbar is up to date for a switch back. Posted, never sent: the bar does not wait
/// for Explorer (a program that sent it gets 0 at once).
pub fn forward(msg: u32, wparam: WPARAM, lparam: LPARAM) {
    post_to_band(msg, wparam, lparam);
}

/// Posts `msg` on to Explorer's own taskband, if there is one.
fn post_to_band(msg: u32, wparam: WPARAM, lparam: LPARAM) {
    note_how(msg);
    let explorer = crate::explorer::explorer_tray();
    if explorer.is_null() {
        return;
    }
    let prop = wide(PROP);
    // SAFETY: a plain query of Explorer's window; a message meant for another process carries no
    // pointer (Windows does not carry data for these numbers), so it is posted on without waiting.
    unsafe {
        let band = GetPropW(explorer, prop.as_ptr());
        if !band.is_null() {
            PostMessageW(band as HWND, msg, wparam, lparam);
        }
    }
}

thread_local! {
    /// The taskbar-list messages heard in this run, by number (for `note_how`).
    static HEARD: RefCell<Vec<u32>> = const { RefCell::new(Vec::new()) };
}

/// Says in the log, once a run for each message number, whether a program sent it (and waited for
/// the bar) or posted it: a number only, never whose.
fn note_how(msg: u32) {
    if HEARD.with(|h| {
        let mut h = h.borrow_mut();
        let new = !h.contains(&msg) && h.len() < 64;
        if new {
            h.push(msg);
        }
        new
    }) {
        // SAFETY: a plain query about the message being handled on this thread.
        let how = unsafe { InSendMessageEx(null()) };
        let sent = how & ISMEX_SEND != 0 || how & ISMEX_NOTIFY != 0;
        log(&format!("taskbar list: message WM_USER+{} came {}; passed on to Explorer's taskband, posted", msg - WM_USER, if sent { "sent" } else { "posted" }));
    }
}

/// When the bar started: the marquee's clock.
static START: std::sync::LazyLock<std::time::Instant> = std::sync::LazyLock::new(std::time::Instant::now);

/// Window `id`'s progress.
pub fn of(id: u64) -> Option<Progress> {
    let ms = START.elapsed().as_millis() as u32;
    SHOWN.with(|shown| {
        shown.borrow().get(&id).and_then(|&(state, value)| match state {
            INDETERMINATE => Some(Progress::Indeterminate(ms)),
            NORMAL => Some(Progress::Normal(value)),
            ERROR => Some(Progress::Error(value)),
            PAUSED => Some(Progress::Paused(value)),
            _ => None,
        })
    })
}

/// A window shows the marquee, or (`flashes`: Aero only) a flash still fades: the bar then repaints
/// at the frame clock.
pub fn moving(flashes: bool) -> bool {
    SHOWN.with(|shown| shown.borrow().values().any(|&(state, _)| state == INDETERMINATE))
        || flashes && FLASHES.with(|f| f.borrow().values().any(|&(on, at)| at.elapsed().as_millis() < if on { 13200 } else { 600 }))
}

thread_local! {
    /// Each flashing window's last HSHELL_FLASH (on) or the HSHELL_REDRAW after it (off), and when.
    static FLASHES: RefCell<HashMap<u64, (bool, std::time::Instant)>> = RefCell::new(HashMap::new());
}

/// The shell said window `id` flashed (`Some(true)`), redrew (`Some(false)`: ends a flash) or came
/// to the front (`None`: no more flashing).
pub fn flash_heard(id: u64, on: Option<bool>) {
    FLASHES.with(|f| {
        let mut f = f.borrow_mut();
        match on {
            Some(true) => {
                f.insert(id, (true, std::time::Instant::now()));
            }
            Some(false) => {
                if let Some(e) = f.get_mut(&id).filter(|e| e.0) {
                    *e = (false, std::time::Instant::now());
                }
            }
            None => {
                f.remove(&id);
            }
        }
        // SAFETY: IsWindow accepts any value.
        f.retain(|&id, e| (e.0 || e.1.elapsed().as_millis() < 600) && unsafe { IsWindow(id as HWND) } != 0);
    });
}

/// Window `id`'s flashing, if it flashes or is going out.
pub fn flash_of(id: u64) -> Option<Flash> {
    FLASHES.with(|f| {
        f.borrow().get(&id).map(|&(on, at)| Flash { on, ms: at.elapsed().as_millis().min(u128::from(u32::MAX)) as u32 }).filter(|f| f.on || f.ms < 600)
    })
}
