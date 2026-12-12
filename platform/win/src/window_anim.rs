//! Windows 7's windows opening and closing (`bevel_core::seven::window_anim`) for Bevel95's own
//! windows under the 7 style (the property sheets): Windows 11's own animation is turned off for
//! them (DWMWA_TRANSITIONS_FORCEDISABLED, and its round corners: Windows 7's frame has its own),
//! and under Aero a picture of the window, see-through to the pointer, grows and fades in over it
//! while the window itself is still unseen, or shrinks and fades out where it was once it has
//! gone. Windows 7 Basic had no such animation, and other looks keep Windows' own.

use std::cell::RefCell;
use std::ptr::{null, null_mut};
use std::time::Instant;

use bevel_core::fb::{Framebuffer, Rect};
use bevel_core::seven::window_anim;
use bevel_winkit::kit::{self, Hosted};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::Graphics::Dwm::{DWMWA_TRANSITIONS_FORCEDISABLED, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND, DwmSetWindowAttribute};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, GWL_EXSTYLE, GetWindowLongPtrW, GetWindowRect, IsWindow, KillTimer, LWA_ALPHA, SW_SHOWNOACTIVATE,
    SetLayeredWindowAttributes, SetTimer, SetWindowLongPtrW, ShowWindow, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_EX_TRANSPARENT, WS_POPUP,
};

use crate::log::{log, log_win32};
use crate::util::wide;

/// A picture of a window opening (over `real`, unseen till it is done) or closing (`real` null).
struct Ghost {
    hwnd: HWND,
    real: HWND,
    picture: Framebuffer,
    at: Rect,
    /// When its first frame showed (the clock starts then: the opening window's first paint and
    /// glass may hold the thread longer than the whole animation), and how many have shown.
    start: Option<Instant>,
    frames: u32,
}

thread_local! {
    static GHOSTS: RefCell<Vec<Ghost>> = const { RefCell::new(Vec::new()) };
    static TIMER: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Frames at about a 60 Hz screen's pace.
const FRAME_MS: u32 = 15;

fn rect_of(hwnd: HWND) -> Rect {
    let mut r = windows_sys::Win32::Foundation::RECT::default();
    // SAFETY: a window handle and a rectangle that lives through the call.
    unsafe { GetWindowRect(hwnd, &mut r) };
    Rect::new(r.left, r.top, r.right - r.left, r.bottom - r.top)
}

/// Windows 11 neither animates nor rounds `hwnd` (Windows 7's frame and animation stand instead).
pub fn windows_animation_off(hwnd: HWND) {
    let off: i32 = 1;
    let square = DWMWCP_DONOTROUND;
    // SAFETY: our own window; each value lives through its call (Windows 10 refuses the corner one).
    unsafe {
        DwmSetWindowAttribute(hwnd, DWMWA_TRANSITIONS_FORCEDISABLED as u32, (&off as *const i32).cast(), 4);
        DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE as u32, (&square as *const i32).cast(), 4);
    }
}

/// Windows 11's own animation and round corners back for `hwnd` (its look left the 7 style's
/// frame while it was open).
pub fn windows_animation_back(hwnd: HWND) {
    let on: i32 = 0;
    let default = windows_sys::Win32::Graphics::Dwm::DWMWCP_DEFAULT;
    // SAFETY: our own window; each value lives through its call.
    unsafe {
        DwmSetWindowAttribute(hwnd, DWMWA_TRANSITIONS_FORCEDISABLED as u32, (&on as *const i32).cast(), 4);
        DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE as u32, (&default as *const i32).cast(), 4);
    }
}

/// From a window's `created`: under the 7 style (`seven`) it opens as Windows 7's did, growing
/// in only under Aero (`aero`).
pub fn opened<H: Hosted>(hwnd: HWND, seven: bool, aero: bool) {
    if !seven {
        return;
    }
    windows_animation_off(hwnd);
    if !aero {
        return;
    }
    let Some(picture) = kit::picture::<H>() else { return };
    // SAFETY: our own window, made see-through until its picture has grown in.
    unsafe {
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, GetWindowLongPtrW(hwnd, GWL_EXSTYLE) | WS_EX_LAYERED as isize);
        SetLayeredWindowAttributes(hwnd, 0, 0, LWA_ALPHA);
    }
    start(hwnd, picture, rect_of(hwnd));
}

/// Closes the open window of kind `H`, which shrinks away as Windows 7's did under Aero (`aero`).
pub fn close<H: Hosted>(aero: bool) {
    let shot = kit::hwnd::<H>().filter(|_| aero).and_then(|hwnd| Some((kit::picture::<H>()?, rect_of(hwnd))));
    kit::close::<H>();
    if let Some((picture, at)) = shot {
        start(null_mut(), picture, at);
    }
}

fn start(real: HWND, picture: Framebuffer, at: Rect) {
    let class = wide("Static");
    // SAFETY: a window of a system class, see-through to the pointer and never activated.
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT,
            class.as_ptr(),
            null(),
            WS_POPUP,
            at.x,
            at.y,
            at.w,
            at.h,
            null_mut(),
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        )
    };
    if hwnd.is_null() {
        log_win32("CreateWindowExW(window animation)");
        show_real(real);
        return;
    }
    windows_animation_off(hwnd);
    // (One log line an animation, when it is done: `tick`.)
    // Its first frame comes at the first tick, when the thread is free again (a layered window
    // shows nothing until it has a picture).
    let ghost = Ghost { hwnd, real, picture, at, start: None, frames: 0 };
    // SAFETY: our own window.
    unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
    GHOSTS.with_borrow_mut(|g| g.push(ghost));
    if TIMER.get() == 0 {
        // SAFETY: a thread timer with our own callback.
        TIMER.set(unsafe { SetTimer(null_mut(), 0, FRAME_MS, Some(tick)) });
        if TIMER.get() == 0 {
            // No frames can come: the window shows at once (it would stay unseen, layered at 0).
            log_win32("SetTimer(window animation)");
            for g in GHOSTS.with_borrow_mut(std::mem::take) {
                show_real(g.real);
                // SAFETY: the ghost window is ours.
                unsafe { DestroyWindow(g.hwnd) };
            }
        }
    }
}

/// Shows a ghost's frame now; false once its animation is over.
fn step(g: &mut Ghost) -> bool {
    let opening = !g.real.is_null();
    // SAFETY: a plain query about a window handle.
    if opening && unsafe { IsWindow(g.real) } == 0 {
        return false;
    }
    let ms = g.start.get_or_insert_with(Instant::now).elapsed().as_millis() as u64;
    let Some((scale, alpha, down)) = window_anim::look(opening, ms) else { return false };
    let frame = window_anim::scaled(&g.picture, scale, down);
    let coverage: Vec<u8> = frame.pixels.iter().map(|&p| (p >> 24) as u8).collect();
    if !crate::layered::present_faded(g.hwnd, g.at, &frame, &coverage, (alpha * 255.0 + 0.5) as u8) {
        log(&format!("window animation: a frame was refused ({}x{} picture for {}x{})", frame.width, frame.height, g.at.w, g.at.h));
        return false;
    }
    g.frames += 1;
    true
}

fn show_real(real: HWND) {
    if real.is_null() {
        return;
    }
    // SAFETY: our own window (if it still exists): seen again, and no longer layered.
    unsafe {
        if IsWindow(real) != 0 {
            SetLayeredWindowAttributes(real, 0, 255, LWA_ALPHA);
            SetWindowLongPtrW(real, GWL_EXSTYLE, GetWindowLongPtrW(real, GWL_EXSTYLE) & !(WS_EX_LAYERED as isize));
            windows_sys::Win32::Graphics::Gdi::InvalidateRect(real, null(), 0);
        }
    }
}

unsafe extern "system" fn tick(_: HWND, _: u32, _: usize, _: u32) {
    let done: Vec<Ghost> = GHOSTS.with_borrow_mut(|gs| {
        let (mut live, mut done) = (Vec::new(), Vec::new());
        for mut g in std::mem::take(gs) {
            if step(&mut g) { live.push(g) } else { done.push(g) }
        }
        *gs = live;
        done
    });
    for g in done {
        let ms = g.start.map_or(0, |t| t.elapsed().as_millis());
        log(&format!("window animation: {} done, {} frames in {ms} ms", if g.real.is_null() { "closing" } else { "opening" }, g.frames));
        show_real(g.real);
        // SAFETY: the ghost window is ours.
        unsafe { DestroyWindow(g.hwnd) };
    }
    if GHOSTS.with_borrow(Vec::is_empty) {
        // SAFETY: our own thread timer.
        unsafe { KillTimer(null_mut(), TIMER.replace(0)) };
    }
}
