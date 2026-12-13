//! Aero Peek (Windows 7's style under Aero): the pointer resting on a window's preview shows that
//! window alone over the desktop; resting on the bar's Show desktop button shows the desktop; the
//! others leave glass sheets (`bevel_core::seven::peek`), and each change fades in 200 ms.
//!
//! DWM's own peek (Explorer's, through an undocumented call) is not used: on Windows 11 it hides
//! every window at once, ours with them whatever DWMWA_EXCLUDED_FROM_PEEK says (2026-12-10, on the
//! contributor's PC: our windows were there and never seen). So the peek is ours: one opaque window
//! covering the windows it hides, holding the desktop read without them through the magnifier and
//! the sheets drawn over it, under the window peeked at (left itself) or over every window for the
//! desktop; at the peek the screen as it was, read with it, shows over everything but the bar and
//! the previews and fades away; at its end the cover fades away over the windows.
//!
//! The bar's thread never waits on a read: once the pointer has rested (`WINDOW_AFTER_MS`,
//! `DESKTOP_AFTER_MS`), the glass's thread reads both pictures and posts `WM_PEEK_READ`; a read
//! asked again before it began is skipped. Nothing is read while the pointer only passes. A
//! fallback timer ends every fade, should the frame clock not run, and the peek at a window ends
//! when that window closes (`check`).
//! shortcut: the peek covers the bar's monitor; windows on another monitor stay. Upgrade with a
//! picture and a sheets window per monitor.
//! shortcut: other programs' topmost windows stay over a window's peek (our cover lies under the
//! window peeked at). Upgrade by covering them in a second window.
//! shortcut: the sheets are drawn when the peek comes or moves; a window moved or closed during
//! the peek keeps its sheet until then. Upgrade by drawing them again on Windows' window events.

use std::cell::RefCell;
use std::ptr::{null, null_mut};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Instant;

use bevel_core::fb::{Framebuffer, Rect};
use bevel_core::seven::peek::{self as look, Sheet};
use windows_sys::Win32::Foundation::{HWND, LPARAM, RECT};
use windows_sys::Win32::Graphics::Dwm::{
    DWMWA_EXCLUDED_FROM_PEEK, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute, DwmSetWindowAttribute,
};
use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, EnumWindows, GW_HWNDNEXT, GWL_EXSTYLE, GWL_STYLE, GetTopWindow, GetWindow, GetWindowLongPtrW,
    HWND_TOPMOST, GetWindowRect, IsIconic, IsWindow, IsZoomed, IsWindowVisible, KillTimer, SW_HIDE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOSIZE, SetTimer, SetWindowPos, ShowWindow, WS_DLGFRAME, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP, WS_THICKFRAME, PostMessageW,
};

use crate::log::{log, log_win32};
use crate::util::wide;
use crate::window_list;

/// What the pointer rests on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// A window's preview: that window.
    Window(HWND),
    /// The Show desktop button.
    Desktop,
}

/// How long the pointer rests before the peek (the VM's films at 100%, about 23 ms a frame: the
/// other windows began to go 300 ms after it came onto a preview, 580 ms onto Show desktop).
const WINDOW_AFTER_MS: u32 = 300;
const DESKTOP_AFTER_MS: u32 = 580;

struct State {
    /// The target waiting for its timer, the one asked of the glass's thread (its read's number),
    /// the one shown.
    pending: Option<Target>,
    asked: Option<(u32, Target)>,
    shown: Option<Target>,
    timer: usize,
    /// The screen as it was, fading; the cover (the desktop and the sheets). Made at the first
    /// peek, kept.
    picture: HWND,
    sheets: HWND,
    /// Where both stand (the bar's monitor); the window fading (the picture at a peek, the cover
    /// at its end), since when, and the fallback timer that ends its fade.
    area: Rect,
    fading: HWND,
    began: Option<Instant>,
    fallback: usize,
    /// When the read in `asked` was asked, and the windows in sight then (the peek's).
    asked_at: Option<Instant>,
    seen: Vec<usize>,
}

/// A peek read on the glass's thread: the screen before, the cover (the desktop and the sheets).
struct Read {
    area: Rect,
    before: Framebuffer,
    cover: Framebuffer,
}

/// The glass's thread's word to the bar: a peek's read is done (`arrived`). It only shows what the
/// bar asked for, so it keeps a number (`bar::WM_PICTURES_ARRIVED`'s kind). Registered by its name,
/// as the bar's other private messages are.
pub static WM_PEEK_READ: crate::util::Private = crate::util::Private::new("Bevel95.Bar.PeekRead");
/// A read that comes back later than this after it was asked is not shown: the bar's thread was
/// held meanwhile, and what it read is no longer what the screen shows.
const STALE_MS: u128 = 1500;
/// The number of the last read asked, and the read done with its number (None: it failed).
static ASKS: AtomicU32 = AtomicU32::new(0);
static DONE: Mutex<Option<(u32, Option<Read>)>> = Mutex::new(None);
/// Our windows every peek leaves in sight (from any thread: the classic desktop's has its own).
static KEPT: Mutex<Vec<usize>> = Mutex::new(Vec::new());

thread_local! {
    static STATE: RefCell<State> = const {
        RefCell::new(State {
            pending: None,
            asked: None,
            shown: None,
            timer: 0,
            picture: null_mut(),
            sheets: null_mut(),
            area: Rect::new(0, 0, 0, 0),
            fading: null_mut(),
            began: None,
            fallback: 0,
            asked_at: None,
            seen: Vec::new(),
        })
    };
}

fn kept() -> Vec<HWND> {
    KEPT.lock().unwrap_or_else(|e| e.into_inner()).iter().map(|&w| w as HWND).collect()
}

/// Keeps `hwnd` (one of ours) in sight through every peek.
pub fn keep(hwnd: HWND) {
    let yes: i32 = 1;
    // SAFETY: our own window and a sized value.
    unsafe { DwmSetWindowAttribute(hwnd, DWMWA_EXCLUDED_FROM_PEEK as u32, (&yes as *const i32).cast(), 4) };
    let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    // SAFETY: a plain query on any handle.
    kept.retain(|&w| unsafe { IsWindow(w as HWND) } != 0 && w != hwnd as usize);
    kept.push(hwnd as usize);
}

/// What the pointer coming to rest on `t` does, given what waits for its timer (`pending`), what was
/// asked of the glass's thread (`asked`) and what shows (`shown`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Rest {
    /// Already waited for or asked: nothing new.
    Nothing,
    /// It shows already: what was waited for or asked since (another target) is no longer wanted
    /// (an outside review of 2026-12-12, finding 33: B asked while A showed, then back on A, and B's
    /// picture arrived and was shown).
    KeepShown,
    /// Another shows: asked at once.
    AskNow,
    /// Nothing shows: after the wait.
    Wait,
}

fn on_rest(pending: Option<Target>, asked: Option<Target>, shown: Option<Target>, t: Target) -> Rest {
    if shown == Some(t) {
        return if pending.is_some() || asked.is_some() { Rest::KeepShown } else { Rest::Nothing };
    }
    if pending == Some(t) || asked == Some(t) {
        return Rest::Nothing;
    }
    if shown.is_some() { Rest::AskNow } else { Rest::Wait }
}

/// The pointer rests on `t` from now: its peek after the wait, at once while another shows.
pub fn rest(t: Target) {
    let peeking = STATE.with_borrow_mut(|s| match on_rest(s.pending, s.asked.map(|a| a.1), s.shown, t) {
        Rest::Nothing => None,
        // Back on the one shown: whatever was waited for or asked since is no longer wanted.
        Rest::KeepShown => {
            stop(s);
            None
        }
        Rest::AskNow => {
            stop(s);
            Some(true)
        }
        Rest::Wait => {
            stop(s);
            Some(false)
        }
    });
    match peeking {
        Some(true) => ask(t),
        Some(false) => {
            // Our windows made and shown (see-through) during the wait, not at the peek's instant.
            window(true);
            window(false);
            let ms = if t == Target::Desktop { DESKTOP_AFTER_MS } else { WINDOW_AFTER_MS };
            // SAFETY: a timer of this thread, which pumps messages; `fire` is its procedure.
            let timer = unsafe { SetTimer(null_mut(), 0, ms, Some(fire)) };
            STATE.with_borrow_mut(|s| {
                s.pending = Some(t);
                s.timer = timer;
            });
        }
        None => {}
    }
}

/// The pointer left the Show desktop button (`desktop`) or the previews: their peek ends, or is
/// no longer waited for.
pub fn leave(desktop: bool) {
    let ours = |t: Option<Target>| t.is_some_and(|t| (t == Target::Desktop) == desktop);
    if STATE.with_borrow(|s| ours(s.pending) || ours(s.asked.map(|a| a.1)) || ours(s.shown)) {
        end();
    }
}

/// The bar's windows changed: a peek at a window that closed (or hid) ends.
pub fn check() {
    let gone = |t: Option<Target>| match t {
        // SAFETY: plain queries that accept any handle.
        Some(Target::Window(w)) => unsafe { IsWindow(w) == 0 || IsWindowVisible(w) == 0 || IsIconic(w) != 0 },
        _ => false,
    };
    if STATE.with_borrow(|s| gone(s.pending) || gone(s.asked.map(|a| a.1)) || gone(s.shown)) {
        end();
        return;
    }
    // A window that appeared since the peek was read (a program's new window, a message box) ends
    // it: the cover would hide it, or show it over glass it was not read under.
    let Some(t) = STATE.with_borrow(|s| s.shown) else { return };
    let shown = match t {
        Target::Window(w) => w,
        Target::Desktop => null_mut(),
    };
    let seen = STATE.with_borrow(|s| s.seen.clone());
    if hidden_windows(shown, &kept()).iter().any(|&w| !seen.contains(&(w as usize))) {
        end();
    }
}

/// Every peek ends (a press, the previews gone, the window peeked at closed): the cover fades away
/// over the windows. Nothing is read.
pub fn end() {
    let (shown, picture, cover) = STATE.with_borrow_mut(|s| {
        stop(s);
        (s.shown.take(), s.picture, s.sheets)
    });
    if shown.is_none() {
        return;
    }
    clear(picture);
    fade(cover);
}

/// Every peek ends at once (the bar's exit).
pub fn end_now() {
    let (picture, sheets) = STATE.with_borrow_mut(|s| {
        stop(s);
        stop_fade(s);
        s.shown = None;
        (s.picture, s.sheets)
    });
    // SAFETY: our own windows (null ones are refused harmlessly).
    unsafe {
        ShowWindow(picture, SW_HIDE);
        ShowWindow(sheets, SW_HIDE);
    }
}

/// No peek waited for any more: its timer goes, a read asked is no longer wanted.
fn stop(s: &mut State) {
    s.pending = None;
    s.asked = None;
    if s.timer != 0 {
        // SAFETY: a timer of this thread's.
        unsafe { KillTimer(null_mut(), s.timer) };
        s.timer = 0;
    }
}

unsafe extern "system" fn fire(_: HWND, _: u32, _: usize, _: u32) {
    let t = STATE.with_borrow_mut(|s| {
        let t = s.pending;
        stop(s);
        t
    });
    if let Some(t) = t {
        ask(t);
    }
}

/// Has the glass's thread read a peek at `t` on the bar's monitor: the screen as it shows now, and
/// the desktop without every window the peek hides, the sheets laid over it (`arrived` shows them).
/// The windows and their sheets are found here; the thread only reads and paints.
fn ask(t: Target) {
    let area = monitor_of(bar());
    let (picture, cover) = (window(true), window(false));
    if picture.is_null() || cover.is_null() || area.w <= 0 || area.h <= 0 {
        return;
    }
    let (hidden, active) = key_of(t);
    let shown = match t {
        Target::Window(w) => Some(w),
        Target::Desktop => None,
    };
    let out: Vec<usize> = hidden.iter().map(|k| k.0).chain(shown).chain([picture, cover]).map(|w| w as usize).collect();
    let sheets: Vec<Sheet> =
        hidden.iter().filter(|k| framed(k.0)).filter_map(|&(w, rect)| rect.map(|rect| Sheet { rect, active: w == active, maximized: is_zoomed(w) })).collect();
    let n = ASKS.fetch_add(1, Ordering::SeqCst).wrapping_add(1);
    // Every window in sight now: one that appears later ends the peek (`check`).
    let seen: Vec<usize> = hidden.iter().map(|k| k.0 as usize).chain(shown.map(|w| w as usize)).collect();
    STATE.with_borrow_mut(|s| {
        s.asked = Some((n, t));
        s.asked_at = Some(Instant::now());
        s.seen = seen;
    });
    let (bar, began, what) = (bar() as usize, Instant::now(), if shown.is_none() { "the desktop" } else { "a window" });
    crate::glass::later(move || {
        // Asked again since: this read is not wanted.
        if ASKS.load(Ordering::SeqCst) != n {
            return;
        }
        let read = crate::glass::screen(area, &[]).zip(crate::glass::screen(area, &out)).map(|(before, mut cover)| {
            let (over_black, coverage) = look::paint(area, area, &sheets);
            for ((d, &p), &a) in cover.pixels.iter_mut().zip(&over_black.pixels).zip(&coverage) {
                let ch = |k: u32| (p >> k & 255) + ((*d >> k & 255) * (255 - u32::from(a)) + 127) / 255;
                *d = 0xFF00_0000 | ch(16).min(255) << 16 | ch(8).min(255) << 8 | ch(0).min(255);
            }
            Read { area, before, cover }
        });
        // The peek's one line (no window's name or class).
        let how = if read.is_some() { format!("{} sheet(s)", sheets.len()) } else { "the screen could not be read".into() };
        log(&format!("Aero Peek: {what}: {how}, read in {} ms", began.elapsed().as_millis()));
        *DONE.lock().unwrap_or_else(|e| e.into_inner()) = Some((n, read));
        // SAFETY: posting to the bar's window from any thread.
        unsafe { PostMessageW(bar as HWND, WM_PEEK_READ.id(), 0, 0) };
    });
}

/// The glass's thread read a peek (`WM_PEEK_READ`): shown if it is still the one wanted, the
/// screen fading from how it was.
pub fn arrived() {
    let Some((n, read)) = DONE.lock().unwrap_or_else(|e| e.into_inner()).take() else { return };
    let Some((t, asked_at)) = STATE.with_borrow_mut(|s| s.asked.filter(|a| a.0 == n).map(|a| {
        s.asked = None;
        (a.1, s.asked_at.take())
    })) else {
        return;
    };
    // Late (the bar's thread was held), or the window peeked at went meanwhile: nothing shown.
    let late = asked_at.is_none_or(|at| at.elapsed().as_millis() > STALE_MS);
    // SAFETY: plain queries that accept any handle.
    let gone = matches!(t, Target::Window(w) if unsafe { IsWindow(w) == 0 || IsWindowVisible(w) == 0 });
    if late || gone {
        log(if late { "Aero Peek: a read came too late and was not shown" } else { "Aero Peek: the window went before its peek showed" });
        return;
    }
    let (picture, cover) = (window(true), window(false));
    let shown = read.filter(|r| r.area == monitor_of(bar())).filter(|r| {
        crate::layered::present(picture, r.area, &r.before, &vec![255; r.before.pixels.len()])
            && crate::layered::present(cover, r.area, &r.cover, &vec![255; r.cover.pixels.len()])
    });
    let Some(r) = shown else { return };
    match t {
        Target::Desktop => raise(cover),
        // SAFETY: our own window, put under another program's.
        Target::Window(w) => unsafe {
            SetWindowPos(cover, w, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            ShowWindow(cover, SW_SHOWNOACTIVATE);
        },
    }
    raise(picture);
    STATE.with_borrow_mut(|s| {
        s.shown = Some(t);
        s.area = r.area;
    });
    fade(picture);
}

fn bar() -> HWND {
    crate::bar::BAR_HWND.load(std::sync::atomic::Ordering::SeqCst) as HWND
}

/// The bar's monitor, in screen pixels.
fn monitor_of(bar: HWND) -> Rect {
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    // SAFETY: a plain query and a sized out-buffer.
    unsafe { GetMonitorInfoW(MonitorFromWindow(bar, MONITOR_DEFAULTTONEAREST), &mut info) };
    let r = info.rcMonitor;
    Rect::new(r.left, r.top, r.right - r.left, r.bottom - r.top)
}

/// One of our two windows, made at the first use (null if Windows refused): see-through to the
/// pointer, never activated, kept through every peek.
fn window(picture: bool) -> HWND {
    let hwnd = STATE.with_borrow(|s| if picture { s.picture } else { s.sheets });
    if !hwnd.is_null() {
        return hwnd;
    }
    let class = wide("Static");
    // SAFETY: a window of a system class.
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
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
        log_win32("CreateWindowExW(Aero Peek)");
        return hwnd;
    }
    // Shown at once, wholly see-through (the pointer passes), and never hidden after: DWM's peek
    // hid them when they were made or shown at the peek's instant (2026-12-10, Windows 11), where
    // the previews, made like this and shown long before, stay.
    clear(hwnd);
    // SAFETY: our own window.
    unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
    keep(hwnd);
    STATE.with_borrow_mut(|s| if picture { s.picture = hwnd } else { s.sheets = hwnd });
    hwnd
}

/// Puts our window `hwnd` just under our lowest window kept in sight in front of every other (the
/// bar, the previews) and shows it.
fn raise(hwnd: HWND) {
    let (kept, picture, sheets) = (kept(), STATE.with_borrow(|s| s.picture), STATE.with_borrow(|s| s.sheets));
    let mut under = null_mut();
    // SAFETY: plain walks of Windows' order.
    unsafe {
        let mut w = GetTopWindow(null_mut());
        while !w.is_null() {
            if kept.contains(&w)
                && w != picture
                && w != sheets
                && IsWindowVisible(w) != 0
                && GetWindowLongPtrW(w, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST != 0
            {
                under = w;
            }
            w = GetWindow(w, GW_HWNDNEXT);
        }
    }
    // SAFETY: our own window.
    unsafe {
        SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        if !under.is_null() {
            SetWindowPos(hwnd, under, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    }
    // Again once shown: a window never shown may not keep it (unverified on Windows 11).
    keep(hwnd);
}

/// The windows a peek at `t` covers with their frames, and the active window.
fn key_of(t: Target) -> (Vec<(HWND, Option<Rect>)>, HWND) {
    let shown = match t {
        Target::Window(w) => w,
        Target::Desktop => null_mut(),
    };
    (hidden_windows(shown, &kept()).into_iter().map(|w| (w, frame_of(w))).collect(), window_list::foreground())
}

fn is_zoomed(w: HWND) -> bool {
    // SAFETY: a plain query on any handle.
    unsafe { IsZoomed(w) != 0 }
}

/// Where a window's frame shows, in screen pixels: a maximized window's whole window, partly off
/// the screen, as Windows 7 placed its sheet (Windows 11's frame bounds stop at the screen).
fn frame_of(w: HWND) -> Option<Rect> {
    let mut r = RECT::default();
    if is_zoomed(w) {
        // SAFETY: a plain query, a sized out-buffer.
        return (unsafe { GetWindowRect(w, &mut r) } != 0 && r.right > r.left && r.bottom > r.top)
            .then(|| Rect::new(r.left, r.top, r.right - r.left, r.bottom - r.top));
    }
    // SAFETY: a plain query on another program's window, a sized out-buffer.
    let ok = unsafe {
        DwmGetWindowAttribute(w, DWMWA_EXTENDED_FRAME_BOUNDS as u32, (&mut r as *mut RECT).cast(), size_of::<RECT>() as u32)
    } >= 0;
    (ok && r.right > r.left && r.bottom > r.top).then(|| Rect::new(r.left, r.top, r.right - r.left, r.bottom - r.top))
}

/// The windows a peek at `shown` (null: the desktop) hides, the back one first: shown, not
/// minimized nor cloaked, not ours kept in sight, not the desktop.
fn hidden_windows(shown: HWND, kept: &[HWND]) -> Vec<HWND> {
    unsafe extern "system" fn collect(hwnd: HWND, lparam: LPARAM) -> windows_sys::core::BOOL {
        // SAFETY: `lparam` is the &mut Vec<HWND> given to EnumWindows below.
        unsafe { (*(lparam as *mut Vec<HWND>)).push(hwnd) };
        1
    }
    let mut all: Vec<HWND> = Vec::new();
    // SAFETY: `collect` only pushes into the Vec passed through `lparam`, which outlives the call.
    unsafe { EnumWindows(Some(collect), &mut all as *mut Vec<HWND> as LPARAM) };
    all.into_iter()
        .rev()
        .filter(|&w| {
            // SAFETY: plain queries that accept any handle.
            let (seen, ex) = unsafe { (IsWindowVisible(w) != 0 && IsIconic(w) == 0, GetWindowLongPtrW(w, GWL_EXSTYLE) as u32) };
            seen && w != shown
                && ex & WS_EX_TRANSPARENT == 0
                && !kept.contains(&w)
                && !window_list::is_cloaked(w)
                && !matches!(window_list::class_name(w).as_str(), "Progman" | "WorkerW")
        })
        .collect()
}

/// Whether Windows 7 left a sheet for `w`: framed (a caption or a sizing border; none for a
/// borderless window), not a tool window (none either).
fn framed(w: HWND) -> bool {
    // SAFETY: plain queries that accept any handle.
    let (style, ex) = unsafe { (GetWindowLongPtrW(w, GWL_STYLE) as u32, GetWindowLongPtrW(w, GWL_EXSTYLE) as u32) };
    style & (WS_DLGFRAME | WS_THICKFRAME) != 0 && ex & WS_EX_TOOLWINDOW == 0
}

/// Our window `hwnd` (the picture, or the cover at the end) fades away from now
/// (`look::fading`), in place of a fade still going (the window it faded was just given its new
/// picture, or cleared); a fallback timer ends it should the frame clock not run.
fn fade(hwnd: HWND) {
    STATE.with_borrow_mut(|s| {
        stop_fade(s);
        s.fading = hwnd;
        s.began = Some(Instant::now());
        // SAFETY: a timer of this thread, which pumps messages; `fade_over` is its procedure.
        s.fallback = unsafe { SetTimer(null_mut(), 0, look::FADE_MS + 300, Some(fade_over)) };
    });
    crate::frame::start(bar(), crate::bar::PEEK_FADE);
}

fn stop_fade(s: &mut State) {
    s.began = None;
    if s.fallback != 0 {
        // SAFETY: a timer of this thread's.
        unsafe { KillTimer(null_mut(), s.fallback) };
        s.fallback = 0;
    }
    crate::frame::stop(bar(), crate::bar::PEEK_FADE);
}

/// The fallback: a fade not over by now ends (the frame clock did not run its steps).
unsafe extern "system" fn fade_over(_: HWND, _: u32, _: usize, _: u32) {
    let fading = STATE.with_borrow_mut(|s| {
        let fading = s.began.map(|_| s.fading);
        stop_fade(s);
        fading
    });
    if let Some(w) = fading {
        clear(w);
    }
}

/// One frame of the fade (the frame clock's step on the bar: `bar::PEEK_FADE`).
pub fn fade_step() {
    let (fading, ms) = STATE.with_borrow(|s| (s.fading, s.began.map(|b| b.elapsed().as_millis().min(10_000) as u32)));
    let alpha = ms.map_or(0, look::fading);
    crate::layered::fade(fading, alpha);
    if alpha == 0 {
        STATE.with_borrow_mut(stop_fade);
        clear(fading);
    }
}

/// Our window `hwnd` left shown as one see-through pixel: nothing to see or catch the pointer.
fn clear(hwnd: HWND) {
    crate::layered::present(hwnd, Rect::new(0, 0, 1, 1), &bevel_core::fb::Framebuffer::new(1, 1, 0xFF00_0000), &[0]);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An outside review of 2026-12-12, finding 33, in the order of the events: A shows; the pointer
    /// rests on B (asked at once); back on A before B's picture arrives. The return to A cancels B's
    /// read (`KeepShown`: `rest` stops what was asked, so `arrived` drops B's picture, whose number is
    /// no longer the one asked); the old rule did nothing there and B's picture was shown.
    #[test]
    fn back_on_the_peek_shown_cancels_the_one_asked_since() {
        let (a, b) = (Target::Window(1 as HWND), Target::Window(2 as HWND));
        assert_eq!(on_rest(None, None, Some(a), b), Rest::AskNow, "B while A shows: asked at once");
        assert_eq!(on_rest(None, Some(b), Some(a), a), Rest::KeepShown, "back on A: B no longer wanted");
        assert_eq!(on_rest(Some(b), None, Some(a), a), Rest::KeepShown, "also while B only waited");
        assert_eq!(on_rest(None, None, Some(a), a), Rest::Nothing, "A alone: nothing to do");
        assert_eq!(on_rest(None, Some(b), Some(a), b), Rest::Nothing, "B already asked");
        assert_eq!(on_rest(None, None, None, Target::Desktop), Rest::Wait, "nothing shows: after the wait");
    }
}
