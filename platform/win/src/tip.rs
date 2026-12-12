//! The tooltip window: one small topmost window that shows a `bevel_core::tooltip` box over
//! what the pointer rests on (a notification icon, the clock). It never takes the focus and
//! clicks go through it.

use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicUsize, Ordering};

use bevel_core::fb::{Framebuffer, Rect};
use bevel_core::scale::Scale;
use bevel_core::tooltip;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{BeginPaint, EndPaint, PAINTSTRUCT};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, HTTRANSPARENT, WM_TIMER, HWND_TOPMOST, MA_NOACTIVATE, SW_HIDE,
    SWP_NOACTIVATE, SWP_SHOWWINDOW, SetWindowPos, ShowWindow, WM_ERASEBKGND, WM_MOUSEACTIVATE, WM_NCHITTEST,
    WM_LBUTTONDOWN, WM_MBUTTONDOWN, WM_PAINT, WM_RBUTTONDOWN, WS_EX_LAYERED,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

use crate::bar::with_app;
use crate::log::log_win32;
use crate::util::{rect_h, rect_w, wide};

pub const TIP_CLASS: &str = "Bevel95Tip";

/// Windows' tooltip control puts a tooltip this far below the pointer when there is room (at
/// 1×); under the bar there never is, so ours always sit on top of what they describe.
const BELOW_POINTER: i32 = 20;

static TIP: AtomicUsize = AtomicUsize::new(0);
/// The fade in's timer on the tooltip window, and when it started.
const FADE: usize = 1;
const FADE_MS: f32 = 200.0;
static FADE_FROM: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);

/// Shows `text` for the pointer at `pointer` over `tool` (both in screen pixels).
pub fn show(owner: HWND, text: &str, pointer: POINT, tool: Rect) {
    show_placed(owner, text, false, &|w, h, screen, work, _, _, scale| {
        tooltip::place((pointer.x, pointer.y), w, h, tool, screen, work, scale.len(BELOW_POINTER), scale.len(1))
    });
}

/// Shows a Quick Launch icon's tooltip: where each look put it (`tooltip::place_quick_launch`).
pub fn show_quick_launch(owner: HWND, text: &str, pointer: POINT, tool: Rect) {
    let xp = crate::bar::with_app(|app| app.bar_style == bevel_core::theme::BarStyle::Xp).unwrap_or(false);
    show_placed(owner, text, false, &|w, h, screen, _, era, bar_top, scale| {
        if xp {
            tooltip::place_quick_launch_xp((pointer.x, pointer.y), w, h, bar_top, screen, scale.len(1), scale)
        } else {
            tooltip::place_quick_launch(era, (pointer.x, pointer.y), w, h, tool, bar_top, screen, scale.len(1), scale)
        }
    });
}

/// Shows one of Windows 7's bar tooltips (under Aero: Start, a pinned program, Show desktop, the
/// hidden icons' arrow; under Basic: a running program's button, its title), a row lower than the
/// clock's: its bottom edge on `tool`'s top, at the pointer's x, or `centred` over `tool` (a pinned
/// program's slot, a running button). The Windows 7 VM, 2026-12-10.
pub fn show_seven(owner: HWND, text: &str, pointer: POINT, tool: Rect, centred: bool) {
    show_placed(owner, text, true, &|w, h, screen, work, _, _, scale| {
        let at = if centred { POINT { x: tool.x + (tool.w - w) / 2, y: pointer.y } } else { pointer };
        tooltip::place((at.x, at.y), w, h, tool, screen, work, scale.len(BELOW_POINTER), scale.len(1))
    });
}

type Placer<'a> = dyn Fn(i32, i32, Rect, Rect, bevel_core::theme::Era, i32, Scale) -> (i32, i32) + 'a;

/// The tooltip's picture for `text` and each pixel's see-through share: under the 7 style Windows
/// 7's own tooltip at the scale in the screen's own pixels (brief 120), its rounded corners as
/// the owner's capture shows them (brief 125): the theme picture's wholly see-through pixels show
/// what is behind, its soft edge pixels are laid over white (Windows cut the window's shape where
/// the picture is see-through and drew the rest over the tooltip's white: exact on the clock's
/// tooltip at 100%); else the look's, enlarged, opaque.
fn picture(app: &crate::bar::App, text: &str, bar_tip: bool) -> (Framebuffer, Vec<u8>) {
    // Vista's tooltip (2026-12-09): its own picture at 100%, its see-through corners as 7's, the
    // whole enlarged by the size as its bar.
    if app.vista() {
        let (w, h) = bevel_core::seven::popup::tooltip_size_vista(text);
        let paint = |fb: &mut Framebuffer| {
            let behind = fb.pixels.first().copied().unwrap_or(0xFF00_0000);
            bevel_core::seven::popup::tooltip_paint_vista(fb, text, behind);
        };
        let shape: Vec<u8> = crate::layered::coverage_of(w, h, paint).into_iter().map(|c| if c == 0 { 0 } else { 255 }).collect();
        let mut fb = Framebuffer::new(w, h, 0xFFFF_FFFF);
        paint(&mut fb);
        let s = app.scale;
        if s.quarters() > 4 {
            let big = s.enlarge(&fb);
            let big_shape = (0..big.height)
                .flat_map(|y| (0..big.width).map(move |x| (x, y)))
                .map(|(x, y)| shape[(s.old_in(y, h) * w + s.old_in(x, w)) as usize])
                .collect();
            return (big, big_shape);
        }
        return (fb, shape);
    }
    if let Some(dpi) = app.seven_menu_dpi() {
        use bevel_core::seven::popup::{bar_tooltip_size, tooltip_size};
        let (w, h) = if bar_tip { bar_tooltip_size(dpi, text) } else { tooltip_size(dpi, text) };
        let paint = |fb: &mut Framebuffer| {
            let behind = fb.pixels.first().copied().unwrap_or(0xFF00_0000);
            bevel_core::seven::popup::tooltip_paint(fb, dpi, text, behind);
        };
        let shape: Vec<u8> = crate::layered::coverage_of(w, h, paint).into_iter().map(|c| if c == 0 { 0 } else { 255 }).collect();
        let mut fb = Framebuffer::new(w, h, 0xFFFF_FFFF);
        paint(&mut fb);
        // Above 2 (2026-12-08): the measured size's tooltip enlarged, its shape with it.
        let factor = app.seven_factor();
        if factor.quarters() > 4 {
            let big = factor.enlarge(&fb);
            let big_shape = (0..big.height)
                .flat_map(|y| (0..big.width).map(move |x| (x, y)))
                .map(|(x, y)| shape[(factor.old_in(y, h) * w + factor.old_in(x, w)) as usize])
                .collect();
            return (big, big_shape);
        }
        return (fb, shape);
    }
    let font = app.fonts().regular;
    let (w, h) = tooltip::size(font, text);
    let mut fb = Framebuffer::new(w, h, 0);
    tooltip::paint(&mut fb, app.theme, font, text);
    (app.scale.enlarge(&fb), Vec::new())
}

fn show_placed(owner: HWND, text: &str, bar_tip: bool, place: &Placer) {
    let Some((pic, coverage, screen, work, era, bar_top, scale, fades)) = with_app(|app| {
        let (pic, coverage) = picture(app, text, bar_tip);
        let m = app.monitor;
        let screen = Rect::new(m.left, m.top, rect_w(&m), rect_h(&m));
        let work = Rect::new(m.left, m.top, rect_w(&m), app.bar_top_on_screen() - m.top);
        // Windows 7's fade in: under Aero only (Windows 7 Basic's tooltips show at once, as before).
        (pic, coverage, screen, work, app.era, app.bar_top_on_screen(), app.scale, app.aero_glass())
    }) else {
        return;
    };
    let (w, h) = (pic.width, pic.height);
    let (x, y) = place(w, h, screen, work, era, bar_top, scale);
    let mut hwnd = TIP.load(Ordering::SeqCst) as HWND;
    if hwnd.is_null() {
        let class = wide(TIP_CLASS);
        // SAFETY: a registered class; owned by the bar so it stays above it.
        hwnd = unsafe {
            CreateWindowExW(
                // Layered and transparent: Windows' hit test passes it by for every program and thread,
                // so a press over it reaches the window under it (brief 90; HTTRANSPARENT alone passes a
                // press on only to windows of the bar's own thread).
                TIP_EX_STYLE,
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
            )
        };
        if hwnd.is_null() {
            log_win32("CreateWindowExW(tooltip)");
            return;
        }
        TIP.store(hwnd as usize, Ordering::SeqCst);
        // Kept out of the 7 bar's glass, as the menus are, or the bar shows it glowing under it.
        crate::glass::leave_out(hwnd);
    }
    // Its picture with each pixel's see-through share (brief 125; before, the whole window was
    // made opaque once): a layered window shows nothing until it is given one, and gets no
    // WM_PAINT after.
    // Windows 7's fade in from nothing over about 200 ms (the VM, 2026-12-10).
    crate::layered::present_faded(hwnd, Rect::new(x, y, w, h), &pic, &coverage, if fades { 0 } else { 255 });
    if fades {
        *FADE_FROM.lock().unwrap_or_else(|e| e.into_inner()) = Some(std::time::Instant::now());
        crate::frame::start(hwnd, FADE);
    }
    // SAFETY: our own window, shown without taking the focus.
    unsafe {
        SetWindowPos(hwnd, HWND_TOPMOST, x, y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
    }
    // Under the Monitor Lines at once (brief 102).
    crate::monitor_lines::raise();
}

/// Hides the tooltip (if one is showing).
pub fn hide() {
    let hwnd = TIP.load(Ordering::SeqCst) as HWND;
    if !hwnd.is_null() {
        // SAFETY: our own window and timer.
        unsafe {
            crate::frame::stop(hwnd, FADE);
            ShowWindow(hwnd, SW_HIDE);
        }
    }
}

/// Destroys the tooltip window (when the bar closes).
pub fn destroy() {
    let hwnd = TIP.swap(0, Ordering::SeqCst) as HWND;
    if !hwnd.is_null() {
        // SAFETY: our own window.
        unsafe { DestroyWindow(hwnd) };
    }
}

/// A layered window given its picture gets no WM_PAINT; one that comes all the same is only
/// validated (the picture is `show_placed`'s).
fn paint(hwnd: HWND) {
    let mut ps = PAINTSTRUCT::default();
    // SAFETY: paired BeginPaint/EndPaint on our own window.
    unsafe {
        BeginPaint(hwnd, &mut ps);
        EndPaint(hwnd, &ps);
    }
}

/// The tooltip window's extended style (see show_placed).
const TIP_EX_STYLE: u32 = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_LAYERED;

pub unsafe extern "system" fn tip_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_ERASEBKGND => return 1,
        WM_TIMER if wparam == FADE => {
            let ms = FADE_FROM.lock().unwrap_or_else(|e| e.into_inner()).map_or(FADE_MS, |t| t.elapsed().as_secs_f32() * 1000.0);
            crate::layered::fade(hwnd, (ms / FADE_MS * 255.0).min(255.0) as u8);
            if ms >= FADE_MS {
                crate::frame::stop(hwnd, FADE);
            }
            return 0;
        }
        WM_PAINT => {
            paint(hwnd);
            return 0;
        }
        // Clicks and the pointer go to whatever is under the tooltip.
        WM_NCHITTEST => return HTTRANSPARENT as LRESULT,
        WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
        // Should never come (the window is passed by); if it does, the log says so.
        WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN => {
            static TAKEN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
            bevel_winkit::log::counted(&TAKEN, "tooltip: a press landed on the tooltip and went nowhere");
            return 0;
        }
        _ => {}
    }
    // SAFETY: default handling for everything else.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

#[cfg(test)]
mod tests {
    use std::ptr::{null, null_mut};
    use std::sync::mpsc;

    use windows_sys::Win32::Foundation::{HWND, POINT};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW, HWND_TOPMOST, LWA_ALPHA, MSG,
        PostThreadMessageW, RegisterClassW, SWP_NOACTIVATE, SWP_SHOWWINDOW, SetLayeredWindowAttributes, SetWindowPos,
        WM_QUIT, WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP, WindowFromPoint,
    };

    use super::TIP_EX_STYLE;
    use crate::util::wide;

    /// Far outside every screen: the test's windows are shown there, where nobody sees them (the
    /// review of brief 90: nothing on the owner's screen).
    const AWAY: i32 = -30000;

    /// A plain window of this test's own, shown (off every screen) without taking the front.
    fn window(class: &str, ex: u32, x: i32, y: i32) -> HWND {
        let name = wide(class);
        // SAFETY: a class of the test's own with the default procedure; a window of it.
        unsafe {
            let wc = WNDCLASSW { lpfnWndProc: Some(DefWindowProcW), hInstance: GetModuleHandleW(null()), lpszClassName: name.as_ptr(), ..Default::default() };
            RegisterClassW(&wc);
            let hwnd = CreateWindowExW(ex, name.as_ptr(), null(), WS_POPUP, x, y, 60, 30, null_mut(), null_mut(), GetModuleHandleW(null()), null());
            SetWindowPos(hwnd, HWND_TOPMOST, x, y, 60, 30, SWP_NOACTIVATE | SWP_SHOWWINDOW);
            hwnd
        }
    }

    /// The bar's tooltip lets a press through to the window under it, also when that window is
    /// another thread's (brief 90): Windows' hit test passes a layered, transparent window by.
    /// Proven with windows of this test's own, off every screen: one on a thread of its own, the
    /// tooltip's look-alike above it; and, so that the test cannot pass for nothing, a window of
    /// the same kind without the two styles above the same window elsewhere, which Windows does
    /// find. (It no longer shows the old style's fault: that style answered HTTRANSPARENT to the
    /// hit test, which a test window of its own would need its own procedure to imitate.)
    #[test]
    fn a_press_over_the_tooltip_reaches_the_window_under_it() {
        let (x, y) = (AWAY, AWAY);
        let (tx, rx) = mpsc::channel();
        let under = std::thread::spawn(move || {
            let hwnd = window("Bevel95TestUnderTip", WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, x, y);
            let wide_under = window("Bevel95TestUnderPlain", WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, x + 100, y);
            // SAFETY: the thread's id, for the quit message.
            tx.send((hwnd as usize, wide_under as usize, unsafe { windows_sys::Win32::System::Threading::GetCurrentThreadId() })).unwrap();
            let mut msg = MSG::default();
            // SAFETY: this thread's own message loop.
            unsafe {
                while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                    DispatchMessageW(&msg);
                }
                DestroyWindow(hwnd);
                DestroyWindow(wide_under);
            }
        });
        let (under_hwnd, _, thread) = rx.recv().unwrap();
        let tip = window("Bevel95TestTip", TIP_EX_STYLE, x, y);
        // SAFETY: the test's own window.
        unsafe { SetLayeredWindowAttributes(tip, 0, 255, LWA_ALPHA) };
        let plain = window("Bevel95TestPlainAbove", WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, x + 100, y);
        // SAFETY: plain queries and our own windows.
        let (through, found) = unsafe {
            (WindowFromPoint(POINT { x: x + 30, y: y + 15 }), WindowFromPoint(POINT { x: x + 130, y: y + 15 }))
        };
        unsafe {
            DestroyWindow(tip);
            DestroyWindow(plain);
            PostThreadMessageW(thread, WM_QUIT, 0, 0);
        }
        under.join().unwrap();
        assert_eq!(through as usize, under_hwnd, "the press goes through the tooltip to the window under it");
        assert_eq!(found, plain, "a window without the tooltip's styles is found there (the test is not empty)");
    }
}