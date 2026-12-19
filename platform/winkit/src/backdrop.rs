//! The backdrop behind one of our own Aero windows, read through
//! Windows' magnifier with the window itself left out — the same road
//! the bar's glass takes (`platform/win/src/glass.rs`), so a Vista/7
//! window frame can be real glass (`aero_frame::compose_glass`)
//! instead of the opaque simulated colour Athrio's real-Windows test
//! of 2026-12-19 called broken Aero.
//!
//! Reads run on one thread of their own (Windows' magnifier serves
//! only the first thread that used it in a process; in the bar's
//! process that is the bar glass's thread, so the bar's own windows
//! fall back to the opaque frame, logged once). The caller waits a
//! short while; a failed or slow read answers None and the caller
//! paints the opaque frame — never a black or missing window.
//! Results are cached by window rectangle for a second, so a window
//! repainting often (a game) does not read the screen every frame.

use std::cell::{Cell, RefCell};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock, mpsc};
use std::time::{Duration, Instant};

use bevel_core::fb::{Framebuffer, Rect};
use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::Graphics::Gdi::HRGN;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Magnification::{
    MAGIMAGEHEADER, MW_FILTERMODE_EXCLUDE, MagInitialize, MagSetImageScalingCallback,
    MagSetWindowFilterList, MagSetWindowSource, WC_MAGNIFIER,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, LWA_ALPHA, SetLayeredWindowAttributes, WS_CHILD,
    WS_EX_LAYERED, WS_EX_TOOLWINDOW, WS_POPUP, WS_VISIBLE,
};

use crate::log::log;
use crate::util::wide;

type Job = Box<dyn FnOnce() + Send>;
static JOBS: OnceLock<mpsc::Sender<Job>> = OnceLock::new();
static FAILED: AtomicBool = AtomicBool::new(false);
static CACHE: Mutex<Option<(usize, Rect, Instant, Framebuffer)>> = Mutex::new(None);

fn jobs() -> Option<&'static mpsc::Sender<Job>> {
    if FAILED.load(Ordering::SeqCst) {
        return None;
    }
    Some(JOBS.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<Job>();
        if let Err(e) = crate::worker::spawn("backdrop", move || {
            while let Ok(job) = rx.recv() {
                job();
            }
        }) {
            log(&format!("Aero window glass: the backdrop thread could not start ({e}); windows keep the opaque frame"));
            FAILED.store(true, Ordering::SeqCst);
        }
        tx
    }))
}

/// The screen behind `hwnd` at `r` (screen pixels), the window left
/// out, or None (magnifier unavailable, read failed or too slow):
/// the caller then paints the opaque simulated frame.
pub fn behind(hwnd: HWND, r: Rect) -> Option<Framebuffer> {
    if r.w <= 0 || r.h <= 0 || hwnd.is_null() {
        return None;
    }
    {
        let cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((h, rect, at, fb)) = cache.as_ref()
            && *h == hwnd as usize
            && *rect == r
            && at.elapsed() < Duration::from_secs(1)
        {
            return Some(fb.clone());
        }
    }
    let tx = jobs()?;
    let (answer_tx, answer_rx) = mpsc::channel();
    let (h, rect) = (hwnd as usize, r);
    tx.send(Box::new(move || {
        let _ = answer_tx.send(read_behind(h as HWND, rect));
    }))
    .ok()?;
    let fb = answer_rx.recv_timeout(Duration::from_millis(250)).ok()??;
    *CACHE.lock().unwrap_or_else(|e| e.into_inner()) =
        Some((hwnd as usize, r, Instant::now(), fb.clone()));
    Some(fb)
}

thread_local! {
    static SHOWN: RefCell<Option<Framebuffer>> = const { RefCell::new(None) };
    static HOST: Cell<HWND> = const { Cell::new(null_mut()) };
    /// One magnifier per size read lately (a resized magnifier fails
    /// inside Windows, as the bar's glass found): (size, window, the
    /// window it leaves out, last use).
    static READERS: RefCell<Vec<((i32, i32), HWND, HWND, u64)>> = const { RefCell::new(Vec::new()) };
    static READS: Cell<u64> = const { Cell::new(0) };
}

unsafe extern "system" fn shown(
    _: HWND,
    src: *mut core::ffi::c_void,
    head: MAGIMAGEHEADER,
    _: *mut core::ffi::c_void,
    _: MAGIMAGEHEADER,
    _: RECT,
    _: RECT,
    _: HRGN,
) -> windows_sys::core::BOOL {
    let (w, h, stride) = (head.width as usize, head.height as usize, head.stride as usize);
    if src.is_null() || stride == 0 || w == 0 || h == 0 || stride < 4 * w || head.cbSize < stride * h {
        return 0;
    }
    // SAFETY: the magnifier hands `cbSize` bytes of picture at `src`.
    let bytes = unsafe { std::slice::from_raw_parts(src.cast::<u8>(), head.cbSize) };
    let mut fb = Framebuffer::new(w as i32, h as i32, 0);
    for (y, row) in bytes.chunks_exact(stride).take(h).enumerate() {
        for (x, p) in row.as_chunks::<4>().0.iter().take(w).enumerate() {
            fb.set(x as i32, y as i32, 0xFF00_0000 | u32::from_le_bytes([p[0], p[1], p[2], 0]));
        }
    }
    SHOWN.set(Some(fb));
    1
}

/// On the backdrop thread only.
fn read_behind(window: HWND, r: Rect) -> Option<Framebuffer> {
    // SAFETY: plain calls; the class names are valid, the windows ours.
    unsafe {
        let module = GetModuleHandleW(null());
        if HOST.get().is_null() {
            if MagInitialize() == 0 {
                return fail("Windows' magnifier could not start");
            }
            let stat = wide("Static");
            let host = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOOLWINDOW,
                stat.as_ptr(),
                null(),
                WS_POPUP,
                0, 0, 0, 0,
                null_mut(),
                null_mut(),
                module,
                null(),
            );
            if host.is_null() {
                return fail("the magnifier's host window could not be made");
            }
            SetLayeredWindowAttributes(host, 0, 255, LWA_ALPHA);
            HOST.set(host);
        }
        let host = HOST.get();
        let reads = READS.get().wrapping_add(1);
        READS.set(reads);
        let mag = READERS.with_borrow_mut(|readers| {
            if let Some(entry) = readers.iter_mut().find(|e| e.0 == (r.w, r.h)) {
                entry.3 = reads;
                return entry.1;
            }
            if readers.len() >= 4 {
                let oldest = readers.iter().enumerate().min_by_key(|(_, e)| e.3).map(|(i, _)| i).unwrap_or(0);
                let (_, old, _, _) = readers.remove(oldest);
                DestroyWindow(old);
            }
            let mag = CreateWindowExW(0, WC_MAGNIFIER, null(), WS_CHILD | WS_VISIBLE, 0, 0, r.w, r.h, host, null_mut(), module, null());
            if mag.is_null() || MagSetImageScalingCallback(mag, Some(shown)) == 0 {
                if !mag.is_null() {
                    DestroyWindow(mag);
                }
                return null_mut();
            }
            readers.push(((r.w, r.h), mag, null_mut(), reads));
            mag
        });
        if mag.is_null() {
            return fail("a magnifier could not be made");
        }
        let leaves_out = READERS.with_borrow(|readers| {
            readers.iter().find(|e| e.1 == mag).map(|e| e.2).unwrap_or(null_mut())
        });
        if leaves_out != window {
            let mut out = [window];
            if MagSetWindowFilterList(mag, MW_FILTERMODE_EXCLUDE, 1, out.as_mut_ptr()) == 0 {
                return fail("the magnifier would not leave the window out");
            }
            READERS.with_borrow_mut(|readers| {
                if let Some(entry) = readers.iter_mut().find(|e| e.1 == mag) {
                    entry.2 = window;
                }
            });
        }
        let source = RECT { left: r.x, top: r.y, right: r.right(), bottom: r.bottom() };
        let read = MagSetWindowSource(mag, source) != 0;
        let fb = SHOWN.take();
        fb.filter(|f| read && f.width == r.w && f.height == r.h)
    }
}

fn fail<T>(why: &str) -> Option<T> {
    if !FAILED.swap(true, Ordering::SeqCst) {
        log(&format!("Aero window glass: {why}; Vista/7 windows keep the opaque frame"));
    }
    None
}
