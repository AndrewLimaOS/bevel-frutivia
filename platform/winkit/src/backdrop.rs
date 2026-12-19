//! The backdrop behind one of our own Aero windows, read through
//! Windows' magnifier with the window itself left out — the same road
//! the bar's glass takes (`platform/win/src/glass.rs`), so a Vista/7
//! window frame can be real glass (`aero_frame::compose_glass`)
//! instead of the opaque simulated colour Athrio's real-Windows test
//! of 2026-12-19 called broken Aero.
//!
//! Reads run on one thread of their own (Windows' magnifier serves
//! only the first thread that used it in a process). A process that
//! already reads the screen on a thread of its own — the bar, whose
//! glass thread owns the magnifier — hands that reader over with
//! `set_reader` instead: a second magnifier thread in the bar's
//! process is what opening Bevel95 Settings under Vista ran into on
//! Athrio's PC (2026-12-19, the program crashed). The caller waits a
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
use windows_sys::Win32::Foundation::WAIT_TIMEOUT;
use windows_sys::Win32::System::Threading::{GetCurrentThreadId, INFINITE};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, DispatchMessageW, LWA_ALPHA, MSG, MWMO_INPUTAVAILABLE,
    MsgWaitForMultipleObjectsEx, PM_REMOVE, PeekMessageW, PostThreadMessageW, QS_ALLINPUT,
    SetLayeredWindowAttributes, WM_NULL, WS_CHILD, WS_EX_LAYERED, WS_EX_TOOLWINDOW, WS_POPUP,
    WS_VISIBLE,
};

use crate::log::log;
use crate::util::wide;

type Job = Box<dyn FnOnce() + Send>;
static JOBS: OnceLock<mpsc::Sender<Job>> = OnceLock::new();
/// The backdrop thread's id once its message queue is made (0 before): a job sent is
/// followed by a message to it, so its wait ends at once.
static THREAD: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
/// A reader the process already has (the bar's glass thread): the window to leave out
/// (as a number) and the rectangle to read. Set once, before any window paints.
static READER: OnceLock<fn(usize, Rect) -> Option<Framebuffer>> = OnceLock::new();

/// Hands window-glass reads to a reader this process already runs (the bar's glass
/// thread, which owns Windows' magnifier there), instead of starting a second
/// magnifier thread of our own. The first call wins.
pub fn set_reader(reader: fn(usize, Rect) -> Option<Framebuffer>) {
    let _ = READER.set(reader);
}
static FAILED: AtomicBool = AtomicBool::new(false);
static CACHE: Mutex<Option<(usize, Rect, Instant, Framebuffer)>> = Mutex::new(None);

fn jobs() -> Option<&'static mpsc::Sender<Job>> {
    if FAILED.load(Ordering::SeqCst) {
        return None;
    }
    Some(JOBS.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<Job>();
        if let Err(e) = crate::worker::spawn("backdrop", move || serve(&rx)) {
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
    if let Some(reader) = READER.get() {
        let fb = reader(hwnd as usize, r)?;
        *CACHE.lock().unwrap_or_else(|e| e.into_inner()) =
            Some((hwnd as usize, r, Instant::now(), fb.clone()));
        return Some(fb);
    }
    let tx = jobs()?;
    let (answer_tx, answer_rx) = mpsc::channel();
    let (h, rect) = (hwnd as usize, r);
    tx.send(Box::new(move || {
        let _ = answer_tx.send(read_behind(h as HWND, rect));
    }))
    .ok()?;
    let id = THREAD.load(Ordering::SeqCst);
    if id != 0 {
        // SAFETY: a plain message to the backdrop thread, which only wakes it (WM_NULL).
        unsafe { PostThreadMessageW(id, WM_NULL, 0, 0) };
    }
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

/// The backdrop thread: the jobs asked of it, answering its own windows' messages
/// between them. Never asleep without answering messages: the magnifier's host is a
/// top-level window, so a program that broadcasts a message (WM_SETTINGCHANGE) would
/// wait for this thread to answer it (the bar's glass thread learned this first).
fn serve(jobs: &mpsc::Receiver<Job>) {
    // The thread's message queue made now, then its id told: a job sent from here on
    // wakes it.
    let mut msg = MSG::default();
    // SAFETY: a plain look at this thread's own (empty) queue; it makes the queue.
    unsafe { PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) };
    // SAFETY: a plain query.
    THREAD.store(unsafe { GetCurrentThreadId() }, Ordering::SeqCst);
    loop {
        // SAFETY: a plain message pump of this thread.
        while unsafe { PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) } != 0 {
            unsafe { DispatchMessageW(&msg) };
        }
        match jobs.try_recv() {
            Ok(job) => job(),
            Err(mpsc::TryRecvError::Disconnected) => return,
            Err(mpsc::TryRecvError::Empty) => {
                // SAFETY: no handles, only this thread's queue waited on.
                let woke = unsafe {
                    MsgWaitForMultipleObjectsEx(0, null(), INFINITE, QS_ALLINPUT, MWMO_INPUTAVAILABLE)
                };
                if woke == WAIT_TIMEOUT {
                    continue;
                }
            }
        }
    }
}
