//! The Start menu's dialogs as windows: Run, Shut Down Windows and (Windows 98 and 2000) Log
//! Off Windows. `bevel_core::dialog` draws them and handles their keys and mouse
//! (`DialogWindow`, a window of the control kit); this module carries out the choice.
//!
//! Shut Down first dims the whole screen with a checkerboard of black dots, as Windows 95,
//! 98 and 2000 did (XP's style: the screen fades to gray); the dimming goes away if you cancel.

use std::cell::RefCell;
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};

use bevel_core::dialog::{self, Dialog, DialogKind, DialogWindow, Part, ShutDownChoice};
use bevel_core::fb::{Framebuffer, Rect};
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM, LRESULT, LUID, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BeginPaint, BitBlt, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS,
    DeleteDC, DeleteObject, EndPaint, GdiFlush, GetDC, InvalidateRect, PAINTSTRUCT, ReleaseDC, SRCCOPY, SelectObject,
};
use windows_sys::Win32::Security::{
    AdjustTokenPrivileges, LUID_AND_ATTRIBUTES, LookupPrivilegeValueW, SE_PRIVILEGE_ENABLED, SE_SHUTDOWN_NAME,
    TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES, TOKEN_QUERY,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Power::SetSuspendState;
use windows_sys::Win32::System::Shutdown::{EWX_LOGOFF, ExitWindowsEx, SHTDN_REASON_FLAG_PLANNED};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows_sys::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_HIDEREADONLY, OPENFILENAMEW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, KillTimer, SW_HIDE, SW_SHOWNA, SetTimer, ShowWindow, WM_ERASEBKGND,
    WM_PAINT, WM_TIMER, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

use crate::bar::with_app;
use crate::kit::{self, Hosted};
use crate::log::{data_dir, log, log_win32};
use crate::util::{blit, rect_h, rect_w, wide};
use crate::window_list::launch;

pub const DIM_CLASS: &str = "Bevel95Dim";
/// How many Run commands are remembered (Up and Down in the Run box go through them).
const HISTORY_LEN: usize = 26;

/// The open dialog (one at a time).
pub struct DialogHost {
    form: DialogWindow,
}

/// Shut Down's dimming: the window over the screen, the picture it shows and, under XP's style,
/// when its fade began and how many steps it has made.
type Dim = (HWND, Framebuffer, Option<(Instant, u32)>);

thread_local! {
    static DIM: RefCell<Option<Dim>> = const { RefCell::new(None) };
}

/// XP's fade behind Turn off computer and Log Off Windows, measured on XP SP3 (2026-12-07): the
/// screen keeps its colors for 1.65 s after the box shows, then makes a step toward gray
/// (`toward_gray`) every 250 ms, 16 times. The timer looks at the clock every motion tick.
const FADE_DELAY: Duration = Duration::from_millis(1650);
const FADE_STEP: Duration = Duration::from_millis(250);
const FADE_STEPS: u32 = 16;
const FADE_TIMER: usize = 1;

impl Hosted for DialogHost {
    type F = DialogWindow;
    fn form(&self) -> &DialogWindow {
        &self.form
    }
    fn form_mut(&mut self) -> &mut DialogWindow {
        &mut self.form
    }
    fn activate(part: Part) {
        activate(part);
    }
    fn closed(&mut self) {
        if let Some((dim, ..)) = DIM.with(|d| d.borrow_mut().take()) {
            // SAFETY: our own window.
            unsafe { DestroyWindow(dim) };
        }
    }
}

/// Opens a dialog (closing one that is already open).
pub fn open(kind: DialogKind) {
    open_choosing(kind, None);
}

/// Opens a dialog with Shut Down's `choice` chosen (the Vista style's power menu).
fn open_choosing(kind: DialogKind, choice: Option<ShutDownChoice>) {
    close();
    let Some((era, monitor, bar_top, style)) = with_app(|app| (app.era, app.monitor, app.bar_top_on_screen(), app.bar_style)) else {
        return;
    };
    // Under XP's style XP's own dialogs (2026-12-04): Run in Luna's controls with XP's picture, and
    // XP's Turn off computer and Log Off Windows.
    let xp = style == bevel_core::theme::BarStyle::Xp;
    let scale = with_app(|app| app.scale).unwrap_or_default();
    let screen = Rect::new(monitor.left, monitor.top, rect_w(&monitor), rect_h(&monitor));
    // Windows 95, 98 and 2000 dimmed the screen behind Shut Down with black dots; XP turned it gray
    // behind Turn off computer and Log Off Windows.
    let dims = if xp { kind != DialogKind::Run } else { kind == DialogKind::ShutDown };
    if dims && let Some(dim) = dim_screen(screen, scale, xp) {
        DIM.with(|d| *d.borrow_mut() = Some(dim));
    }
    let history = if kind == DialogKind::Run { history() } else { Vec::new() };
    let mut dialog = if xp { Dialog::new_xp(kind) } else { Dialog::new(kind, era) };
    if let Some(choice) = choice {
        dialog.preselect(choice);
    }
    let mut form = DialogWindow::new(dialog, history);
    // Run's list opens above the field where it would reach past the screen's bottom edge
    // (Windows' rule, measured on the reference PCs: the screen's edge, not the taskbar's top).
    form.screen_bottom = scale.old(monitor.bottom);
    let opened = kit::open(DialogHost { form }, |w, h| match kind {
        // PROVISIONAL: Run opens in the lower left, above the Start button.
        DialogKind::Run => (screen.x + scale.len(12), bar_top - h - scale.len(12)),
        // Shut Down and Log Off: in the middle of the screen (Toasty Tech's screenshot).
        _ => (screen.x + (screen.w - w) / 2, screen.y + (screen.h - h) / 2),
    });
    if opened.is_none()
        && let Some((dim, ..)) = DIM.with(|d| d.borrow_mut().take())
    {
        // SAFETY: our own window.
        unsafe { DestroyWindow(dim) };
    }
}

/// Closes the open dialog (and the dimming).
pub fn close() {
    kit::close::<DialogHost>();
}

/// A copy of the screen with every other pixel (counted in 1× pixels) black, shown over
/// everything, as Windows dimmed the screen behind Shut Down; under XP's style (`gray`) the copy
/// fading from its colors to gray (`fade_step`), as XP showed the screen behind Turn off computer
/// and Log Off Windows.
fn dim_screen(screen: Rect, scale: bevel_core::scale::Scale, gray: bool) -> Option<Dim> {
    let mut shot = capture(screen)?;
    let s = scale;
    let fade = gray.then(|| (Instant::now(), 0));
    if !gray {
        for y in 0..shot.height {
            for x in 0..shot.width {
                if (s.old(x) + s.old(y)) % 2 == 1 {
                    shot.pixels[(y * shot.width + x) as usize] = 0xFF00_0000;
                }
            }
        }
    }
    let class = wide(DIM_CLASS);
    // SAFETY: a registered class; never takes the focus.
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
            class.as_ptr(),
            null(),
            WS_POPUP,
            screen.x,
            screen.y,
            screen.w,
            screen.h,
            null_mut(),
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        )
    };
    if hwnd.is_null() {
        log_win32("CreateWindowExW(dim)");
        return None;
    }
    // SAFETY: our own window.
    unsafe { ShowWindow(hwnd, SW_SHOWNA) };
    // SAFETY: our own window; the timer goes with it.
    if gray && unsafe { SetTimer(hwnd, FADE_TIMER, crate::bar::MOTION_MS, None) } == 0 {
        log_win32("SetTimer(the gray fade)");
    }
    // Under the Monitor Lines at once (brief 102).
    crate::monitor_lines::raise();
    Some((hwnd, shot, fade))
}

/// The steps of XP's fade that are due on the dimming window `hwnd`; the timer stops after the last.
fn fade_step(hwnd: HWND) {
    let (moved, done) = DIM.with(|d| {
        let mut d = d.borrow_mut();
        let Some((_, shot, Some((began, made)))) = d.as_mut().filter(|(dim, ..)| *dim == hwnd) else {
            return (false, true);
        };
        let due = began.elapsed().checked_sub(FADE_DELAY).map_or(0, |t| {
            (t.as_millis() / FADE_STEP.as_millis()).min(FADE_STEPS as u128 - 1) as u32 + 1
        });
        for _ in *made..due {
            shot.pixels.iter_mut().for_each(|p| *p = toward_gray(*p));
        }
        let moved = due > *made;
        *made = due;
        (moved, due == FADE_STEPS)
    });
    // SAFETY: our own window.
    unsafe {
        if moved {
            InvalidateRect(hwnd, null(), 0);
        }
        if done {
            KillTimer(hwnd, FADE_TIMER);
        }
    }
}

/// One step of XP's fade: each of `p`'s channels keeps 213/256 of itself and takes 43/256 of the
/// pixel's gray (18, 182 and 54 256ths of red, green and blue), the sum rounded down once (since
/// 2026-12-08: each part rounded down on its own ended white at 236, XP at 239). Fitted to XP SP3's
/// screen after its 16 steps (2026-12-07, wallpaper and Paint's colors): white 239 and pure red 21,
/// 9, 9 as XP's, pure blue within 2; XP's own reckoning is not known.
fn toward_gray(p: u32) -> u32 {
    let ch = |s: u32| (p >> s) & 0xFF;
    let g = (18 * ch(16) + 182 * ch(8) + 54 * ch(0)) >> 8;
    let mix = |s: u32| (ch(s) * 213 + g * 43) >> 8;
    0xFF00_0000 | (mix(16) << 16) | (mix(8) << 8) | mix(0)
}
/// The screen's pixels, read through GDI.
fn capture(r: Rect) -> Option<Framebuffer> {
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: r.w,
            biHeight: -r.h,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..Default::default()
        },
        ..Default::default()
    };
    // SAFETY: a private DIB the size of the screen, released before returning; the pixels
    // are copied out while it exists.
    unsafe {
        let screen = GetDC(null_mut());
        let dc = CreateCompatibleDC(screen);
        let mut bits: *mut c_void = null_mut();
        let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        let out = if bitmap.is_null() || bits.is_null() {
            None
        } else {
            let old = SelectObject(dc, bitmap);
            let ok = BitBlt(dc, 0, 0, r.w, r.h, screen, r.x, r.y, SRCCOPY) != 0;
            GdiFlush();
            let pixels = std::slice::from_raw_parts(bits.cast::<u32>(), (r.w * r.h) as usize)
                .iter()
                .map(|p| p | 0xFF00_0000)
                .collect();
            SelectObject(dc, old);
            ok.then_some(Framebuffer { width: r.w, height: r.h, pixels })
        };
        if !bitmap.is_null() {
            DeleteObject(bitmap);
        }
        DeleteDC(dc);
        ReleaseDC(null_mut(), screen);
        out
    }
}

/// Carries out a button (or the title bar's close button).
fn activate(part: Part) {
    let Some(d) = kit::with::<DialogHost, _>(|h| h.form.dialog.clone()) else {
        return;
    };
    if !d.enabled(part) {
        return;
    }
    match (d.kind, part) {
        (_, Part::TitleClose | Part::Cancel | Part::No) => close(),
        (_, Part::TitleHelp | Part::Help) => launch("https://support.microsoft.com/windows"),
        // Ctrl+Shift with Enter or OK: as administrator, as today's Windows' Run box does (GitHub
        // issue 51). The box closes and Windows shows its own prompt; a failure shows Windows' own
        // message (ShellExecuteEx's), a cancelled prompt nothing.
        (DialogKind::Run, Part::Ok) if bevel_winkit::elevate::asked_by_keys() == bevel_core::elevate::Verb::Admin => {
            let text = d.text.clone();
            remember(&text);
            close();
            let spawned = bevel_winkit::worker::spawn("run as administrator", move || {
                let _ = bevel_winkit::shell::run_typed_as_admin(&text, null_mut());
            });
            if let Err(e) = spawned {
                log(&format!("Run: could not start a thread to run as administrator: {e}"));
            }
        }
        (DialogKind::Run, Part::Ok) => {
            if run_command(&d.text) {
                remember(&d.text);
                close();
            } else {
                // Each Windows' own message (titled with what was typed; nothing of it goes into the
                // log), and the Run box stays open with its text selected, as Windows left it.
                let (title, text) = dialog::run_not_found(d.xp, d.text.trim());
                kit::update::<DialogHost>(|h| h.form.select_command());
                crate::confirm_window::message(&title, &text);
            }
        }
        (DialogKind::Run, Part::Browse) => browse(),
        (DialogKind::ShutDown, Part::Ok | Part::Yes) => {
            let choice = dialog::shut_down_choices(d.era).get(d.choice).map(|c| c.0);
            close();
            if let Some(choice) = choice {
                shut_down(choice);
            }
        }
        (DialogKind::LogOff, Part::Yes) => {
            close();
            shut_down(ShutDownChoice::LogOff);
        }
        // XP's Turn off computer and Log Off Windows: a button carries out its choice at once.
        (DialogKind::ShutDown | DialogKind::LogOff, Part::Option(i)) if d.xp => {
            let choice = dialog::xp_choices(d.kind).get(i).map(|c| c.0);
            close();
            if let Some(choice) = choice {
                shut_down(choice);
            }
        }
        _ => {}
    }
}
/// Carries out an entry of the Vista style's power menu (its Start menu's arrow button). The
/// two Locks are separate paths (Athrio, 2026-12-17): "Lock (Windows)" is the system's real
/// lock at once, "Lock screen (Vista style)" shows our era curtain and never replaces it;
/// Switch User shows our user list first (lot 4; `logon = windows` goes straight to
/// Windows' own); Sleep is Stand by, at once. Restart and Shut Down open
/// the Shut Down window with that choice chosen, and Log Off the look's Log Off question,
/// as Bevel95's other looks ask (2026-12-09: never a restart, a shut down or a log off
/// from one click; Vista itself did them at once).
pub fn vista_power(choice: bevel_core::seven_start::VistaPower) {
    use bevel_core::seven_start::VistaPower;
    match choice {
        VistaPower::SwitchUser => shut_down(ShutDownChoice::SwitchUser),
        VistaPower::LockWindows => lock_windows(),
        VistaPower::LockScreen => lock_screen(),
        VistaPower::Sleep => shut_down(ShutDownChoice::StandBy),
        VistaPower::LogOff => open(DialogKind::LogOff),
        VistaPower::Restart => open_choosing(DialogKind::ShutDown, Some(ShutDownChoice::Restart)),
        VistaPower::ShutDown => open_choosing(DialogKind::ShutDown, Some(ShutDownChoice::ShutDown)),
    }
}

/// The system's real lock, at once (Vista's lock button, the power menu's
/// "Lock (Windows)"): `LockWorkStation`, the same call Win+L makes, and
/// Windows itself asks. It is its own path, never replaced by the era's
/// lock screen (Athrio, 2026-12-17).
pub fn lock_windows() {
    // SAFETY: plain Win32 call, the same Win+L makes.
    unsafe {
        if windows_sys::Win32::System::Shutdown::LockWorkStation() == 0 {
            log_win32("LockWorkStation (lock)");
        }
    }
}

/// The era's lock screen as its own shortcut (the power menu's "Lock screen
/// (Vista style)"): our curtain in the look's dress, Unlock on it, asking
/// nothing and mentioning no password; its "Lock (Windows)" button hands
/// over to the real lock. Where `logon = windows` or the look has no screen
/// of ours, the real lock stands instead, as before.
pub fn lock_screen() {
    if !crate::logon::show_lock() {
        lock_windows();
    }
}

/// Shuts down, restarts, logs off or sleeps. (Windows' own shutdown.exe does the first two,
/// so Windows asks programs with unsaved work as usual.)
fn shut_down(choice: ShutDownChoice) {
    log(&format!("shut down dialog: {choice:?}"));
    let shutdown = |args: &str| {
        // Windows' own, by its whole path: never a file of that name in the working folder.
        let system = std::env::var_os("SystemRoot").map_or_else(|| std::path::PathBuf::from("C:\\Windows"), std::path::PathBuf::from);
        let exe = wide(&system.join("System32\\shutdown.exe").to_string_lossy());
        let args = wide(args);
        let verb = wide("open");
        // SAFETY: valid null-terminated strings.
        let result = unsafe {
            windows_sys::Win32::UI::Shell::ShellExecuteW(
                null_mut(),
                verb.as_ptr(),
                exe.as_ptr(),
                args.as_ptr(),
                null(),
                SW_HIDE,
            )
        };
        if result as usize <= 32 {
            log(&format!("shutdown.exe could not start (ShellExecute error {})", result as usize));
        }
    };
    match choice {
        ShutDownChoice::ShutDown => shutdown("/s /t 0"),
        ShutDownChoice::Restart | ShutDownChoice::RestartDos => shutdown("/r /t 0"),
        // The look's logging-off screen first (lot 4), then the real logoff from
        // its timer; at once where `logon = windows`.
        ShutDownChoice::LogOff => {
            if !crate::logon::begin_logoff() {
                // SAFETY: plain Win32 call.
                unsafe {
                    if ExitWindowsEx(EWX_LOGOFF, SHTDN_REASON_FLAG_PLANNED) == 0 {
                        log_win32("ExitWindowsEx(log off)");
                    }
                }
            }
        }
        // Switch User (XP's Log Off dialog, Vista's power menu): our user list
        // first (lot 4); choosing another account hands over to Windows' own
        // sign-in, which asks their password and switches, the person's programs
        // left running, as XP's Switch User left them. Where `logon = windows`,
        // today's Windows locks the session and shows its lock screen at once,
        // from which another account signs in (Windows' own Switch user ends at
        // the same sign-in screen).
        ShutDownChoice::SwitchUser => {
            if !crate::logon::show_choose_user() {
                // SAFETY: plain Win32 call.
                unsafe {
                    if windows_sys::Win32::System::Shutdown::LockWorkStation() == 0 {
                        log_win32("LockWorkStation (switch user)");
                    }
                }
            }
        }
        // SAFETY: plain Win32 call.
        ShutDownChoice::StandBy => unsafe {
            enable_shutdown_privilege();
            if !SetSuspendState(false, false, false) {
                log_win32("SetSuspendState (stand by)");
            }
        },
    }
}

/// Switches on the permission to shut down for this process. Every user has it, but switched
/// off, and SetSuspendState refuses to put the PC to sleep without it (Microsoft's docs).
fn enable_shutdown_privilege() {
    let mut token: HANDLE = null_mut();
    // SAFETY: valid out-pointers; the token handle is closed below.
    unsafe {
        if OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut token) == 0 {
            log_win32("OpenProcessToken (stand by)");
            return;
        }
        let mut privileges = TOKEN_PRIVILEGES {
            PrivilegeCount: 1,
            Privileges: [LUID_AND_ATTRIBUTES { Luid: LUID { LowPart: 0, HighPart: 0 }, Attributes: SE_PRIVILEGE_ENABLED }],
        };
        if LookupPrivilegeValueW(null(), SE_SHUTDOWN_NAME, &mut privileges.Privileges[0].Luid) == 0 {
            log_win32("LookupPrivilegeValueW (stand by)");
        } else if AdjustTokenPrivileges(token, 0, &privileges, 0, null_mut(), null_mut()) == 0 {
            log_win32("AdjustTokenPrivileges (stand by)");
        }
        CloseHandle(token);
    }
}

/// Starts what was typed in Run: a program (with arguments), a document, a folder or an
/// address, as Windows' Run box does. Returns false if Windows could not start it.
fn run_command(text: &str) -> bool {
    // The one way a typed command is started, shared with Program Manager's Run (`winkit::shell`).
    bevel_winkit::shell::run_typed(text, false)
}

#[cfg(test)]
use bevel_winkit::shell::in_folder;

fn history_path() -> std::path::PathBuf {
    data_dir().join("run-history.txt")
}

fn history() -> Vec<String> {
    bevel_winkit::state_file::read(&history_path()).text().unwrap_or_default().lines().map(str::to_string).collect()
}

/// The command goes first in the Run history (read again now; a history that cannot be read is
/// kept as it is and not saved over).
fn remember(command: &str) {
    let changed = bevel_winkit::state_file::change(&history_path(), "", |text| {
        let mut list: Vec<&str> = text.lines().collect();
        list.retain(|c| *c != command);
        list.insert(0, command);
        list.truncate(HISTORY_LEN);
        list.join("\n")
    });
    if let Err(e) = changed {
        log(&format!("could not save the Run history: {e}"));
    }
}


/// Browse...: Windows' file picker; the chosen file goes into the Run box.
fn browse() {
    let Some(owner) = kit::hwnd::<DialogHost>() else {
        return;
    };
    let filter: Vec<u16> = "Programs\0*.exe;*.com;*.bat;*.lnk\0All Files\0*.*\0\0".encode_utf16().collect();
    let mut file = [0u16; 1024];
    let mut ofn = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner,
        lpstrFilter: filter.as_ptr(),
        lpstrFile: file.as_mut_ptr(),
        nMaxFile: file.len() as u32,
        Flags: OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_HIDEREADONLY,
        ..Default::default()
    };
    // SAFETY: a fully initialized struct whose buffers outlive the call.
    if unsafe { GetOpenFileNameW(&mut ofn) } == 0 {
        return;
    }
    let len = file.iter().position(|&c| c == 0).unwrap_or(0);
    let path = String::from_utf16_lossy(&file[..len]);
    let text = if path.contains(' ') { format!("\"{path}\"") } else { path };
    kit::update::<DialogHost>(|h| {
        let d = &mut h.form.dialog;
        d.caret = text.chars().count();
        d.anchor = None;
        d.text = text;
        d.focus = Part::Command;
    });
}

/// The dimming window: only paints.
pub unsafe extern "system" fn dim_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            // SAFETY: paired BeginPaint/EndPaint on our own window.
            let hdc = unsafe { BeginPaint(hwnd, &mut ps) };
            DIM.with(|d| {
                if let Some((dim, shot, _)) = d.borrow().as_ref()
                    && *dim == hwnd
                {
                    blit(hdc, shot, shot.width);
                }
            });
            // SAFETY: see above.
            unsafe { EndPaint(hwnd, &ps) };
            0
        }
        WM_TIMER if wparam == FADE_TIMER => {
            fade_step(hwnd);
            0
        }
        // SAFETY: default handling.
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What Run types relative means the person's own folder; whole paths, addresses and
    /// Windows' places stay as typed (the second safety review of 2026-11-18, C2).
    #[test]
    fn run_finds_a_relative_name_in_the_persons_folder() {
        let home = std::path::Path::new("C:\\Users\\someone");
        assert_eq!(in_folder(home, "Documents"), home.join("Documents"));
        assert_eq!(in_folder(home, "notes\\a.txt"), home.join("notes\\a.txt"));
        for whole in ["D:\\Tools\\x.exe", "\\\\server\\share", "\\Windows", "C:x.txt", "https://example.com", "shell:startup", "::{20D04FE0-3AEA-1069-A2D8-08002B30309D}"] {
            assert_eq!(in_folder(home, whole), std::path::PathBuf::from(whole), "{whole}");
        }
    }

    /// XP's fade after its 16 steps: near what XP SP3 showed (white 239, pure red 21, 9, 9, pure
    /// blue 39, 39, 53), black stays black.
    #[test]
    fn the_fade_ends_near_xps_grays() {
        let end = |mut p: u32| {
            (0..FADE_STEPS).for_each(|_| p = toward_gray(p));
            [(p >> 16) & 0xFF, (p >> 8) & 0xFF, p & 0xFF]
        };
        let near = |p: u32, xp: [u32; 3]| end(p).iter().zip(xp).all(|(&a, b)| a.abs_diff(b) <= 2);
        // White and pure red end exactly as XP's (2026-12-08: white ended at 236 before).
        assert_eq!(end(0xFFFF_FFFF), [239, 239, 239]);
        assert_eq!(end(0xFFFF_0000), [21, 9, 9]);
        assert!(near(0xFF00_00FF, [39, 39, 53]), "{:?}", end(0xFF00_00FF));
        assert_eq!(end(0xFF00_0000), [0, 0, 0]);
    }
}