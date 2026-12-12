//! Windows whose pixels may be see-through (brief 125): XP's and 7's Start menus, whose rounded
//! corners show what is behind them, and Windows 7's tooltip with its soft corners. Such a window
//! is layered (`WS_EX_LAYERED`) and is given its whole picture with `UpdateLayeredWindow`, each
//! pixel with its own see-through share, premultiplied (`bevel_core::fb::premultiplied`), as
//! Monitor Lines are. Windows lets the pointer through a pixel that is wholly see-through (alpha 0)
//! to the window under it; every other pixel is the window's.

use std::ptr::null_mut;

use bevel_core::fb::{self, Framebuffer, Rect};
use bevel_core::scale::Scale;
use windows_sys::Win32::Foundation::{HWND, POINT, SIZE};
use windows_sys::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, CreateCompatibleDC, CreateDIBSection,
    DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, ReleaseDC, SelectObject,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{ULW_ALPHA, UpdateLayeredWindow};

use crate::log::log_win32;

/// A picture painted twice by `paint` (into a canvas filled black, then white) made into the
/// see-through shares of its pixels (`fb::coverage`): what a layered window needs besides its
/// colours. The shares of a picture never change while the window shows (the corners stay where
/// they are), so this is made once per window.
pub fn coverage_of(width: i32, height: i32, paint: impl Fn(&mut Framebuffer)) -> Vec<u8> {
    let mut black = Framebuffer::new(width, height, 0xFF00_0000);
    paint(&mut black);
    let mut white = Framebuffer::new(width, height, 0xFFFF_FFFF);
    paint(&mut white);
    fb::coverage(&black, &white)
}

/// A layered window's picture made at its 1x pixels (`over_black`, with the see-through shares
/// `coverage`) enlarged by `factor` for the screen (Windows 7's menus and flyouts on glass above
/// size 2): whole factors in blocks, between them the even way, the shares alike (over black the
/// colours are already times their share, so both enlarge the same way). At 1x as given.
pub fn enlarged(factor: Scale, over_black: &Framebuffer, coverage: &[u8]) -> (Framebuffer, Vec<u8>) {
    if factor.quarters() == 4 {
        return (over_black.clone(), coverage.to_vec());
    }
    let big = factor.enlarge_premultiplied(over_black);
    let shares = Framebuffer {
        width: over_black.width,
        height: over_black.height,
        pixels: (0..(over_black.width * over_black.height).max(0) as usize).map(|i| 0xFF00_0000 | (u32::from(coverage.get(i).copied().unwrap_or(0)) * 0x01_0101)).collect(),
    };
    let big_shares = factor.enlarge_premultiplied(&shares).pixels.iter().map(|p| (p & 255) as u8).collect();
    (big, big_shares)
}

/// A layered window with DWM's shadow (`flyout::SHADOW`, in its 1x pixels) round its face at `r`
/// (screen pixels), its picture enlarged by `factor`.
pub fn shadowed(r: Rect, factor: Scale) -> Rect {
    let [left, top, right, bottom] = bevel_core::seven::flyout::SHADOW.map(|s| factor.len(s));
    Rect::new(r.x - left, r.y - top, r.w + left + right, r.h + top + bottom)
}

/// Gives the layered window `hwnd` the picture `over_black` (painted over black) with the
/// see-through shares `coverage`, and puts it at `at` (screen pixels; the picture's size is the
/// window's). False, logged, if Windows refused.
pub fn present(hwnd: HWND, at: Rect, over_black: &Framebuffer, coverage: &[u8]) -> bool {
    present_faded(hwnd, at, over_black, coverage, 255)
}

/// `present` with the whole window seen at `alpha` of 255 (a fade: `fade` changes only that).
pub fn present_faded(hwnd: HWND, at: Rect, over_black: &Framebuffer, coverage: &[u8], alpha: u8) -> bool {
    let (w, h) = (over_black.width, over_black.height);
    if w <= 0 || h <= 0 || (at.w, at.h) != (w, h) {
        return false;
    }
    let pixels = fb::premultiplied(over_black, coverage);
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h, // rows top to bottom
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..Default::default()
        },
        ..Default::default()
    };
    // SAFETY: a DIB of w x h 32-bit pixels, written only within its size (the picture has exactly
    // that many), selected into a memory DC for the one call and freed after it; the screen DC is
    // released.
    unsafe {
        let screen = GetDC(null_mut());
        let dc = CreateCompatibleDC(screen);
        let mut bits: *mut core::ffi::c_void = null_mut();
        let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if bitmap.is_null() || bits.is_null() {
            log_win32("CreateDIBSection(layered window)");
            if !bitmap.is_null() {
                DeleteObject(bitmap);
            }
            DeleteDC(dc);
            ReleaseDC(null_mut(), screen);
            return false;
        }
        std::slice::from_raw_parts_mut(bits.cast::<u32>(), pixels.len()).copy_from_slice(&pixels);
        let old = SelectObject(dc, bitmap);
        let place = POINT { x: at.x, y: at.y };
        let size = SIZE { cx: w, cy: h };
        let src = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: alpha, AlphaFormat: AC_SRC_ALPHA as u8 };
        let ok = UpdateLayeredWindow(hwnd, screen, &place, &size, dc, &src, 0, &blend, ULW_ALPHA) != 0;
        if !ok {
            log_win32("UpdateLayeredWindow(layered window)");
        }
        SelectObject(dc, old);
        DeleteObject(bitmap);
        DeleteDC(dc);
        ReleaseDC(null_mut(), screen);
        ok
    }
}

/// Makes the layered window `hwnd` wholly see-through at once, its picture kept (a menu taken off
/// the screen at a click before it is destroyed: `popup::vanish`); the pointer passes it by.
pub fn vanish(hwnd: HWND) {
    fade(hwnd, 0);
}

/// Shows the layered window `hwnd` at `alpha` of 255, its picture kept.
pub fn fade(hwnd: HWND, alpha: u8) {
    let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: alpha, AlphaFormat: AC_SRC_ALPHA as u8 };
    // SAFETY: our own window; only its blend changes (no DC, place or size given).
    if unsafe { UpdateLayeredWindow(hwnd, null_mut(), std::ptr::null(), std::ptr::null(), null_mut(), std::ptr::null(), 0, &blend, ULW_ALPHA) } == 0 {
        log_win32("UpdateLayeredWindow(fade)");
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::ptr::{null, null_mut};

    use bevel_core::fb::{Framebuffer, Rect};
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
    use windows_sys::Win32::Graphics::Gdi::{BeginPaint, EndPaint, InvalidateRect, PAINTSTRUCT};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, HWND_TOPMOST, MSG, PM_REMOVE, PeekMessageW, RegisterClassW,
        SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowPos, ShowWindow, WM_PAINT, WNDCLASSW, WS_EX_LAYERED,
        WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP, WindowFromPoint,
    };

    use crate::util::wide;

    /// Far outside every screen: nobody sees the test's windows there.
    const AWAY: i32 = -30000;

    thread_local! {
        static PAINTS: Cell<u32> = const { Cell::new(0) };
    }

    unsafe extern "system" fn counting(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if msg == WM_PAINT {
            PAINTS.with(|p| p.set(p.get() + 1));
            let mut ps = PAINTSTRUCT::default();
            // SAFETY: paired on the test's own window.
            unsafe {
                BeginPaint(hwnd, &mut ps);
                EndPaint(hwnd, &ps);
            }
            return 0;
        }
        // SAFETY: default handling.
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    }

    fn pump() {
        let mut msg = MSG::default();
        // SAFETY: this thread's own messages.
        unsafe {
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                DispatchMessageW(&msg);
            }
        }
    }

    fn window(class: &str, ex: u32, proc_: unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT, at: Rect) -> HWND {
        let name = wide(class);
        // SAFETY: a class of the test's own; a window of it, shown off every screen.
        unsafe {
            let wc = WNDCLASSW { lpfnWndProc: Some(proc_), hInstance: GetModuleHandleW(null()), lpszClassName: name.as_ptr(), ..Default::default() };
            RegisterClassW(&wc);
            CreateWindowExW(ex, name.as_ptr(), null(), WS_POPUP, at.x, at.y, at.w, at.h, null_mut(), null_mut(), GetModuleHandleW(null()), null())
        }
    }

    /// A menu-like layered window (brief 125): its see-through corner lets the pointer through to
    /// the window under it, its opaque middle and a half see-through pixel keep it; invalidating
    /// it brings no WM_PAINT (so its owner must present each change); after `vanish` the pointer
    /// passes it by everywhere.
    #[test]
    fn a_layered_window_lets_the_pointer_through_only_where_it_is_see_through() {
        let at = Rect::new(AWAY, AWAY, 20, 20);
        let under = window("Bevel95TestUnderLayered", WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, DefWindowProcW, at);
        let top = window("Bevel95TestLayeredMenu", WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, counting, at);
        // The picture: opaque, its top-left 3x3 see-through, the pixel (5, 0) half see-through.
        let mut fb = Framebuffer::new(20, 20, 0xFF33_6699);
        let mut cover = vec![255u8; 400];
        for y in 0..3 {
            for x in 0..3 {
                cover[y * 20 + x] = 0;
            }
        }
        cover[5] = 128;
        fb.set(5, 0, 0xFF20_3040);
        assert!(super::present(top, at, &fb, &cover));
        // SAFETY: the test's own windows.
        unsafe {
            SetWindowPos(under, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            ShowWindow(under, SW_SHOWNOACTIVATE);
            ShowWindow(top, SW_SHOWNOACTIVATE);
            SetWindowPos(top, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
        pump();
        let found = |x: i32, y: i32| unsafe { WindowFromPoint(POINT { x: AWAY + x, y: AWAY + y }) };
        assert_eq!(found(1, 1), under, "a wholly see-through pixel lets the pointer through");
        assert_eq!(found(10, 10), top, "an opaque pixel is the window's");
        assert_eq!(found(5, 0), top, "a half see-through pixel is the window's");
        let before = PAINTS.with(Cell::get);
        // SAFETY: the test's own window.
        unsafe { InvalidateRect(top, null(), 0) };
        pump();
        let painted = PAINTS.with(Cell::get) > before;
        super::vanish(top);
        pump();
        let after_vanish = found(10, 10);
        // SAFETY: the test's own windows.
        unsafe {
            DestroyWindow(top);
            DestroyWindow(under);
        }
        // Found here: Windows sends no WM_PAINT to a window given its picture by
        // UpdateLayeredWindow, so the menus present every change themselves (`popup::repaint`).
        assert!(!painted, "an invalidated layered window gets no WM_PAINT");
        assert_eq!(after_vanish, under, "after vanish the pointer passes the window by");
    }
}
