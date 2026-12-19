//! Aero's glass behind the bar (the 7 style's Aero look): the screen behind the bar, blurred and
//! coloured as Windows 7's DWM did (`bevel_core::seven::glass`), its reflection over it.
//!
//! The screen is read through Windows' magnifier with the bar left out of the magnifier's own
//! picture (`MagSetWindowFilterList`): the bar stays in screen captures, where it must, for a
//! screen that reaches its person through one (a remote desktop's stream, a virtual machine's
//! window); kept out of them the bar vanished there (2026-12-08).
//!
//! Nothing here runs unless Aero's glass is drawn: the thread starts at the first glass asked for,
//! and the window-event hooks are set only while the bar is drawn with clear glass (`unwatch`
//! takes them off). The glass is read on its own thread (`serve`): a read at the bar's size takes
//! about 13 ms (2,580×47, 2026-12-10: mostly waiting, 1 to 4 ms of processor) and its blur 3 to 4
//! ms more. The bar's thread never waits on a read: `glass_for` hands back the glass last made (or
//! one colour) and the bar is painted again when the new one is ready. The thread reads only on an
//! event (a window moved, showed, hid or came to the front; the bar's place or colour changed),
//! then at a 60 Hz screen's pace until the screen behind stays still, and never while the bar is
//! hidden, auto-hidden or behind a fullscreen program (`may_read`). Once started the thread stays,
//! asleep on its queue: Windows' magnifier serves only the first thread that used it.
//! Above size 2 under the 7 style the bar (and Windows 7's menus and flyouts) is a 1x picture
//! enlarged: its glass is the screen read as always, reduced to those 1x pixels, blurred and
//! coloured as at 100% and enlarged with the rest (`glass::glass_enlarged`): the blur's work does
//! not grow with the factor, only the read does.
//! shortcut: Bevel95's own windows by the bar (a tooltip, the Start menu) are blurred into its top
//! rows, where Windows 7 left windows above the bar out; upgrade by leaving them out too.

use std::cell::Cell;
use std::ptr::{null, null_mut};
use std::sync::{Mutex, OnceLock, mpsc};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::{Duration, Instant};

use bevel_core::fb::{Framebuffer, Rect};
use bevel_core::scale::Scale;
use bevel_core::seven::glass::{self, Colorization};
use windows_sys::Win32::Foundation::{HWND, RECT, WAIT_TIMEOUT};
use windows_sys::Win32::System::Threading::{GetCurrentThreadId, INFINITE};
use windows_sys::Win32::Graphics::Gdi::{HRGN, InvalidateRect};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows_sys::Win32::UI::Magnification::{
    MAGIMAGEHEADER, MW_FILTERMODE_EXCLUDE, MagInitialize, MagSetImageScalingCallback, MagSetWindowFilterList,
    MagSetWindowSource, WC_MAGNIFIER,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CHILDID_SELF, CreateWindowExW, DestroyWindow, DispatchMessageW, EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_SHOW,
    EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MINIMIZEEND, LWA_ALPHA, MSG, MWMO_INPUTAVAILABLE, MsgWaitForMultipleObjectsEx, OBJID_WINDOW,
    PM_NOREMOVE, PM_REMOVE, PostMessageW, PostThreadMessageW, QS_ALLINPUT, WINEVENT_OUTOFCONTEXT, WM_NULL,
    WINEVENT_SKIPOWNPROCESS, IsWindowVisible, PeekMessageW, SetLayeredWindowAttributes,
    WS_CHILD, WS_EX_LAYERED, WS_EX_TOOLWINDOW, WS_POPUP, WS_VISIBLE,
};

use crate::log::log;
use crate::util::wide;

/// What the bar's glass is made for: the bar window, its place and monitor (screen pixels), the
/// colour, and the factor the bar's 1x picture is enlarged by (`App::bar_scale`: 1 but above size 2
/// under the 7 style, where the glass is made at the bar's 1x pixels: `glass::glass_enlarged`).
#[derive(Clone, Copy, PartialEq)]
struct Watch {
    hwnd: usize,
    bar: Rect,
    monitor: Rect,
    color: Colorization,
    factor: Scale,
}

/// The bar's glass last made, and what it was made for and from.
struct Made {
    watch: Watch,
    /// The screen around the bar, the bar left out, as read.
    around: Framebuffer,
    glass: Framebuffer,
}

/// The glass the watcher keeps (None: the bar has no clear glass, and nothing is read).
static WATCH: Mutex<Option<Watch>> = Mutex::new(None);
static MADE: Mutex<Option<Made>> = Mutex::new(None);
/// Whether the bar shows whole and in front (not hidden, auto-hidden or behind a fullscreen
/// program: `may_read`); the thread reads only then.
static MAY_READ: AtomicBool = AtomicBool::new(true);
/// The thread's last read of the bar's glass failed: the bar is drawn as Basic.
static FAILED: AtomicBool = AtomicBool::new(false);
/// Windows' magnifier refused (its log line, counted: `bevel_winkit::log::counted`).
static MAG_FAILURES: AtomicU32 = AtomicU32::new(0);
/// Windows refused the window-event hooks (its log line, counted).
static HOOK_FAILURES: AtomicU32 = AtomicU32::new(0);

/// Our other windows the glass never shows (Windows 7's previews and box of hidden icons, which
/// stand over the bar's top rows with their shadow: DWM's glass showed no window above it), and
/// how many times that list changed (every thread's magnifiers take it again).
static ALSO_OUT: Mutex<Vec<usize>> = Mutex::new(Vec::new());
static OUT_CHANGES: AtomicU32 = AtomicU32::new(0);

fn rect(r: &RECT) -> Rect {
    Rect::new(r.left, r.top, r.right - r.left, r.bottom - r.top)
}

/// The screen the blur reads around `bar`, kept on `monitor` (Windows repeats the edge pixels).
fn reach(bar: Rect, monitor: Rect) -> Rect {
    reach_by(bar, monitor, Scale::ONE)
}

/// `reach` for a picture enlarged by `factor`: the blur's reach of its 1x pixels, on the screen.
fn reach_by(bar: Rect, monitor: Rect, factor: Scale) -> Rect {
    let (rx, ry) = glass::reach_on_screen(factor);
    let (x, y) = ((bar.x - rx).max(monitor.x), (bar.y - ry).max(monitor.y));
    let (right, bottom) = ((bar.right() + rx).min(monitor.right()), (bar.bottom() + ry).min(monitor.bottom()));
    Rect::new(x, y, right - x, bottom - y)
}

/// The size, in its 1x pixels, of a picture covering `r` on the screen enlarged by `factor`.
fn small_size(r: Rect, factor: Scale) -> (i32, i32) {
    (factor.old_cover(r.w.max(0)), factor.old_cover(r.h.max(0)))
}

/// The glass of `r` (screen pixels) from the screen `around` read at `at` (`reach_by`), at the 1x
/// pixels of a picture enlarged by `factor` (at 1x the screen's own), without the reflection.
fn glass_of(around: &Framebuffer, at: Rect, r: Rect, factor: Scale, color: &Colorization) -> Framebuffer {
    let (w, h) = small_size(r, factor);
    glass::glass_enlarged(around, (r.x - at.x, r.y - at.y), w, h, factor, color)
}

thread_local! {
    /// What the magnifier last showed (its callback runs inside `MagSetWindowSource`, on the
    /// reading thread: the bar's thread and the watcher read at the same time).
    static SHOWN: std::cell::RefCell<Option<Framebuffer>> = const { std::cell::RefCell::new(None) };
}

/// The magnifier's picture, kept as the screen's own pixels: 32-bit, blue first.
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
    // (A zero stride or size would panic below, inside Windows' call: a panic there aborts the
    // process without giving Windows' taskbar back.)
    if src.is_null() || stride == 0 || w == 0 || h == 0 || stride < 4 * w || head.cbSize < stride * h {
        return 0;
    }
    // SAFETY: the magnifier hands `cbSize` bytes of picture at `src` for the call.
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

/// One magnifier, made for the one size it reads and never resized: the bar it leaves out (null:
/// its filter is set at the next read) and `OUT_CHANGES` when it was set, and the read it last
/// served.
#[derive(Clone, Copy)]
struct Reader {
    mag: HWND,
    left_out: HWND,
    changes: u32,
    size: (i32, i32),
    used: u32,
}

const NO_READER: Reader = Reader { mag: null_mut(), left_out: null_mut(), changes: 0, size: (0, 0), used: 0 };

/// The magnifiers' host window (never shown) and one magnifier for each size read lately (the
/// bar's, the previews', a flyout's): making one costs about 90 ms, a read at its size about 5.
#[derive(Clone, Copy)]
struct Mag {
    host: HWND,
    readers: [Reader; 3],
    reads: u32,
}

thread_local! {
    /// Each thread's magnifiers (the bar's thread's, the watcher's); null until made.
    static MAGNIFIER: Cell<Mag> = const { Cell::new(Mag { host: null_mut(), readers: [NO_READER; 3], reads: 0 }) };
}

fn also_out() -> std::sync::MutexGuard<'static, Vec<usize>> {
    ALSO_OUT.lock().unwrap_or_else(|e| e.into_inner())
}

/// Leaves `hwnd` out of every glass read from now on, as the bar is.
pub fn leave_out(hwnd: HWND) {
    let mut out = also_out();
    if !out.contains(&(hwnd as usize)) {
        out.push(hwnd as usize);
        OUT_CHANGES.fetch_add(1, Ordering::SeqCst);
    }
}

/// Takes `hwnd` off the windows left out (before it is destroyed: the magnifier refuses a list
/// that names a window gone).
pub fn let_in(hwnd: HWND) {
    also_out().retain(|&w| w != hwnd as usize);
    OUT_CHANGES.fetch_add(1, Ordering::SeqCst);
}

/// The bar and the windows left out with it.
fn left_out(bar: HWND) -> Vec<HWND> {
    std::iter::once(bar).chain(also_out().iter().map(|&w| w as HWND)).collect()
}

/// The screen's `r` as it shows, but for the bar, our windows left out (`leave_out`) and the
/// windows `out`: Aero Peek's pictures (`peek.rs`). On the glass's thread only (`later`): the
/// bar's thread never waits on a read. None: it could not be read.
pub fn screen(r: Rect, out: &[usize]) -> Option<Framebuffer> {
    let bar = crate::bar::BAR_HWND.load(Ordering::SeqCst) as HWND;
    if !ON_GLASS.get() {
        return None;
    }
    if out.is_empty() {
        return read_behind(bar, r);
    }
    read_without(bar, r, out)
}

/// `screen` with other windows left out, read by a magnifier made for it: one that has read takes
/// a new list of windows only later (100 ms later it had, at once it had not: 2026-12-10, Windows
/// 11), so it read them still there.
fn read_without(bar: HWND, r: Rect, out: &[usize]) -> Option<Framebuffer> {
    let host = MAGNIFIER.get().host;
    if host.is_null() || r.w <= 0 || r.h <= 0 {
        return None;
    }
    let mut left_out: Vec<HWND> = left_out(bar).into_iter().chain(out.iter().map(|&w| w as HWND)).collect();
    // SAFETY: our own magnifier, made, given its list and read once, then destroyed; `left_out` holds
    // that many windows; its picture comes back through `shown`, within the call.
    unsafe {
        let mag = CreateWindowExW(0, WC_MAGNIFIER, null(), WS_CHILD | WS_VISIBLE, 0, 0, r.w, r.h, host, null_mut(), GetModuleHandleW(null()), null());
        if mag.is_null() {
            return None;
        }
        let read = MagSetImageScalingCallback(mag, Some(shown)) != 0
            && MagSetWindowFilterList(mag, MW_FILTERMODE_EXCLUDE, left_out.len() as i32, left_out.as_mut_ptr()) != 0
            && MagSetWindowSource(mag, RECT { left: r.x, top: r.y, right: r.right(), bottom: r.bottom() }) != 0;
        DestroyWindow(mag);
        let fb = SHOWN.take();
        fb.filter(|f| read && f.width == r.w && f.height == r.h)
    }
}

/// The screen's `r` without the window `bar`, read through Windows' magnifier on the glass's
/// thread, waiting for it (the tests only: the bar's thread never waits). None: the magnifier
/// could not be made or read (logged).
#[cfg(test)]
fn behind(bar: HWND, r: Rect) -> Option<Framebuffer> {
    let bar = bar as usize;
    on_glass(move || read_behind(bar as HWND, r)).flatten()
}

/// A read for the glass's thread; it sends its own answer back.
type Job = Box<dyn FnOnce() + Send>;

static JOBS: OnceLock<mpsc::Sender<Job>> = OnceLock::new();

thread_local! {
    /// True on the glass's thread.
    static ON_GLASS: Cell<bool> = const { Cell::new(false) };
}

/// Runs `job` on the glass's thread, where every magnifier is: Windows' magnifier serves only the
/// first thread that used it (on a second, `MagSetImageScalingCallback` fails: 2026-12-10,
/// Windows 11; the bar's glass then never changed). None: the thread could not start or answer.
#[cfg(test)]
fn on_glass<T: Send + 'static>(job: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    if ON_GLASS.get() {
        return Some(job());
    }
    let (tx, rx) = mpsc::channel();
    send(Box::new(move || {
        let _ = tx.send(job());
    }))?;
    rx.recv_timeout(Duration::from_secs(2)).ok()
}

/// The glass's thread's id once it has its message queue (0 before): a job sent is followed by a
/// message to it, so its wait (`serve`, which also answers its windows' messages) ends at once.
static GLASS_THREAD: AtomicU32 = AtomicU32::new(0);

/// Hands `job` to the glass's thread (starting it the first time) and wakes it. None: the thread
/// is gone.
fn send(job: Job) -> Option<()> {
    JOBS.get_or_init(start).send(job).ok()?;
    let id = GLASS_THREAD.load(Ordering::SeqCst);
    if id != 0 {
        // SAFETY: a plain message to the glass's thread, which only wakes it (WM_NULL).
        unsafe { PostThreadMessageW(id, WM_NULL, 0, 0) };
    }
    Some(())
}

/// The glass's thread: the reads asked of it, and the bar's glass kept (`serve`).
fn start() -> mpsc::Sender<Job> {
    let (tx, rx) = mpsc::channel();
    if let Err(e) = bevel_winkit::worker::spawn("glass", move || serve(&rx)) {
        log(&format!("Aero: the glass's thread could not start ({e}); the bar is drawn as Basic"));
    }
    tx
}

/// The screen behind one of the bar's own Aero windows at `r`, the window itself (and
/// the bar) left out: window glass for the kit (`bevel_winkit::backdrop::set_reader`).
/// Read on the glass's thread — the one thread Windows' magnifier serves in this
/// process; a second magnifier thread is what opening Bevel95 Settings under Vista
/// ran into on Athrio's PC (2026-12-19, the program crashed). The caller (a window
/// painting) waits a short while; None keeps the opaque frame.
pub fn window_behind(window: usize, r: Rect) -> Option<Framebuffer> {
    if r.w <= 0 || r.h <= 0 || window == 0 {
        return None;
    }
    let read = move || {
        let bar = crate::bar::BAR_HWND.load(Ordering::SeqCst) as HWND;
        if window == bar as usize {
            read_behind(bar, r)
        } else {
            read_without(bar, r, &[window])
        }
    };
    if ON_GLASS.get() {
        return read();
    }
    let (tx, rx) = mpsc::channel();
    send(Box::new(move || {
        let _ = tx.send(read());
    }))?;
    rx.recv_timeout(Duration::from_millis(250)).ok().flatten()
}

/// Has `job` run on the glass's thread, without waiting for it.
pub fn later(job: impl FnOnce() + Send + 'static) {
    let _ = send(Box::new(job));
}

/// Reads the screen behind `bar` at `r` (on the glass's thread). Nothing is read for an empty `r`.
fn read_behind(bar: HWND, r: Rect) -> Option<Framebuffer> {
    if r.w <= 0 || r.h <= 0 {
        return None;
    }
    let mut m = MAGNIFIER.get();
    // SAFETY: plain calls; the class names are valid null-terminated strings, the windows are ours.
    let k = unsafe {
        let module = GetModuleHandleW(null());
        if m.host.is_null() {
            let stat = wide("Static");
            if MagInitialize() != 0 {
                m.host = CreateWindowExW(
                    WS_EX_LAYERED | WS_EX_TOOLWINDOW,
                    stat.as_ptr(),
                    null(),
                    WS_POPUP,
                    0,
                    0,
                    0,
                    0,
                    null_mut(),
                    null_mut(),
                    module,
                    null(),
                );
            }
            if m.host.is_null() {
                bevel_winkit::log::counted(&MAG_FAILURES, "Aero: Windows' magnifier could not be made; the bar is drawn as Basic");
                return None;
            }
            SetLayeredWindowAttributes(m.host, 0, 255, LWA_ALPHA);
        }
        // A magnifier whose window changes size after it read once fails inside Windows (an access
        // violation in magnification.dll, 2026-12-09: the bar's read, then a preview's): one is
        // made for each size read instead, in place of the one read least lately.
        m.reads = m.reads.wrapping_add(1);
        let k = match m.readers.iter().position(|x| !x.mag.is_null() && x.size == (r.w, r.h)) {
            Some(k) => k,
            None => {
                let k = (0..m.readers.len()).min_by_key(|&k| if m.readers[k].mag.is_null() { 0 } else { m.readers[k].used }).unwrap_or(0);
                if !m.readers[k].mag.is_null() {
                    DestroyWindow(m.readers[k].mag);
                }
                let mag = CreateWindowExW(0, WC_MAGNIFIER, null(), WS_CHILD | WS_VISIBLE, 0, 0, r.w, r.h, m.host, null_mut(), module, null());
                if mag.is_null() || MagSetImageScalingCallback(mag, Some(shown)) == 0 {
                    bevel_winkit::log::counted(&MAG_FAILURES, "Aero: Windows' magnifier could not be made; the bar is drawn as Basic");
                    if !mag.is_null() {
                        DestroyWindow(mag);
                    }
                    m.readers[k] = NO_READER;
                    MAGNIFIER.set(m);
                    return None;
                }
                m.readers[k] = Reader { mag, left_out: null_mut(), changes: 0, size: (r.w, r.h), used: 0 };
                k
            }
        };
        m.readers[k].used = m.reads;
        k
    };
    let reader = &mut m.readers[k];
    let changes = OUT_CHANGES.load(Ordering::SeqCst);
    if reader.left_out != bar || reader.changes != changes {
        let mut out = left_out(bar);
        // SAFETY: `reader.mag` is our magnifier; `out` holds that many windows.
        if unsafe { MagSetWindowFilterList(reader.mag, MW_FILTERMODE_EXCLUDE, out.len() as i32, out.as_mut_ptr()) } == 0 {
            bevel_winkit::log::counted(&MAG_FAILURES, "Aero: the magnifier would not leave the bar out");
            MAGNIFIER.set(m);
            return None;
        }
        reader.left_out = bar;
        reader.changes = changes;
    }
    let mag = reader.mag;
    MAGNIFIER.set(m);
    let source = RECT { left: r.x, top: r.y, right: r.right(), bottom: r.bottom() };
    // SAFETY: `mag` is our magnifier; its picture comes back through `shown`, within the call.
    let read = unsafe { MagSetWindowSource(mag, source) != 0 };
    let fb = SHOWN.take();
    fb.filter(|f| read && f.width == r.w && f.height == r.h)
}

/// The glass behind the bar window `hwnd` at `bar` on `monitor` (screen pixels), as the glass's
/// thread last made it, at the bar's 1x pixels when its picture is enlarged by `factor` (above size
/// 2 under the 7 style; else the screen's own); with Enable transparency cleared (`clear` false)
/// one opaque colour, nothing read. Never waits: while a new glass is read, the last one made (at
/// the bar's size) or the opaque colour stands in, and the bar is painted again once it is ready.
/// None: the screen could not be read, and the bar is drawn as Basic.
pub fn glass_for(hwnd: HWND, bar: &RECT, monitor: &RECT, color: Colorization, clear: bool, factor: Scale) -> Option<Framebuffer> {
    let watch = Watch { hwnd: hwnd as usize, bar: rect(bar), monitor: rect(monitor), color, factor };
    let size = small_size(watch.bar, factor);
    let opaque = || {
        let mut g = Framebuffer::new(size.0, size.1, color.opaque());
        reflect(&mut g, &watch);
        g
    };
    if !clear {
        unwatch();
        return Some(opaque());
    }
    // Windows are heard only while the glass may be read (`may_read`).
    if MAY_READ.load(Ordering::SeqCst) {
        hook();
    }
    let changed = WATCH.lock().unwrap_or_else(|e| e.into_inner()).replace(watch) != Some(watch);
    let last = {
        let made = MADE.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(m) = made.as_ref().filter(|m| m.watch == watch && !changed) {
            return Some(m.glass.clone());
        }
        made.as_ref().filter(|m| (m.glass.width, m.glass.height) == size).map(|m| m.glass.clone())
    };
    if changed {
        wake();
    }
    if FAILED.load(Ordering::SeqCst) {
        return None;
    }
    Some(last.unwrap_or_else(opaque))
}

/// Whether the glass may be read: the bar shows whole and in front (the bar's tick says so; on the
/// bar's thread). While it may not (auto-hidden, behind a fullscreen program, hidden) no window is
/// heard either; back in front, the hooks return and it is read again.
pub fn may_read(yes: bool) {
    let was = MAY_READ.swap(yes, Ordering::SeqCst);
    if !yes {
        if was {
            unhook();
        }
        return;
    }
    if !was && WATCH.lock().unwrap_or_else(|e| e.into_inner()).is_some() {
        hook();
        wake();
    }
}

/// Stops the glass being read and the windows being heard (the bar is no longer drawn with clear
/// glass). Called on the bar's thread.
pub fn unwatch() {
    *WATCH.lock().unwrap_or_else(|e| e.into_inner()) = None;
    unhook();
}

/// The bar's thread's window-event hooks taken off.
fn unhook() {
    HOOKS.with_borrow_mut(|hooks| {
        for h in hooks.drain(..) {
            // SAFETY: a hook this thread set.
            unsafe { UnhookWinEvent(h) };
        }
    });
}

/// DWM's reflection over the glass, stretched over the bar's screen (at the bar's 1x pixels, the
/// screen counted in them, when its picture is enlarged).
fn reflect(g: &mut Framebuffer, w: &Watch) {
    let f = w.factor;
    glass::reflect(g, f.old(w.bar.x - w.monitor.x), f.old(w.bar.y - w.monitor.y), f.old_cover(w.monitor.w), f.old_cover(w.monitor.h));
}

/// The bar's glass from the screen `around` it.
fn make(w: &Watch, around: &Framebuffer) -> Framebuffer {
    let at = reach_by(w.bar, w.monitor, w.factor);
    let mut g = glass_of(around, at, w.bar, w.factor, &w.color);
    reflect(&mut g, w);
    g
}

thread_local! {
    /// The bar's thread's window-event hooks, while the bar has clear glass.
    static HOOKS: std::cell::RefCell<Vec<HWINEVENTHOOK>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Hears windows move, show, hide or come to the front (each such event has the glass read), on
/// the bar's thread, which pumps messages; once, until `unwatch`. The glass's own thread starts with
/// the first read asked of it. A read that sees a window opened over the bar (a preview, a flyout)
/// is made with a magnifier made again when the windows left out change: one that has read takes
/// a new list only about 100 ms later (2026-12-10, Windows 11).
fn hook() {
    HOOKS.with_borrow_mut(|hooks| {
        if !hooks.is_empty() {
            return;
        }
        for (first, last) in [(EVENT_OBJECT_SHOW, EVENT_OBJECT_LOCATIONCHANGE), (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MINIMIZEEND)] {
            // SAFETY: a hook of this thread, which pumps messages; `moved` only notes the time.
            let h = unsafe { SetWinEventHook(first, last, null_mut(), Some(moved), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS) };
            if h.is_null() {
                // (Tried again at the next paint: the line is counted, not written each time.)
                bevel_winkit::log::counted(&HOOK_FAILURES, "Aero: the glass could not hear windows move; it is read only when the bar changes");
            } else {
                hooks.push(h);
            }
        }
    });
}

/// Has the glass's thread read the bar's glass soon (starting the thread the first time).
fn wake() {
    let first = {
        let mut at = MOVED.lock().unwrap_or_else(|e| e.into_inner());
        let first = at.is_none();
        at.get_or_insert_with(Instant::now);
        first
    };
    if first {
        later(|| {});
    }
}

thread_local! {
    /// What else is told when a window moves, shows, hides or comes to the front (`follow`).
    static FOLLOWERS: std::cell::RefCell<Vec<fn()>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Has `f` called (on the bar's thread) at each window event the bar's glass hears: a window of
/// Bevel95's with glass of its own reads it again then (`read_later`). Only while the bar has
/// clear glass, as the hooks are.
pub fn follow(f: fn()) {
    FOLLOWERS.with_borrow_mut(|all| {
        if !all.contains(&f) {
            all.push(f);
        }
    });
}

/// Reads the screen round `r` on `monitor` (screen pixels; the bar `bar` and the windows
/// `leave_out` was given unseen) on the glass's thread, never waiting for it: `done` gets it there
/// with where it lies (None: it could not be read). Such reads come at most every `gap_ms` (the
/// glass's thread waits the rest of it first).
pub fn read_later(bar: HWND, r: Rect, monitor: &RECT, gap_ms: u64, done: impl FnOnce(Option<(Framebuffer, Rect)>) + Send + 'static) {
    static LAST: Mutex<Option<Instant>> = Mutex::new(None);
    let (bar, monitor) = (bar as usize, rect(monitor));
    later(move || {
        let since = LAST.lock().unwrap_or_else(|e| e.into_inner()).map(|t| t.elapsed());
        if let Some(rest) = since.and_then(|s| Duration::from_millis(gap_ms).checked_sub(s)) {
            std::thread::sleep(rest);
        }
        *LAST.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
        let at = reach(r, monitor);
        done(read_behind(bar as HWND, at).map(|fb| (fb, at)));
    });
}

/// Whether the glass may be read now (`may_read`): for the other windows with glass of their own.
pub fn reading_allowed() -> bool {
    MAY_READ.load(Ordering::SeqCst)
}

/// When a window first moved since the glass's thread last looked.
static MOVED: Mutex<Option<Instant>> = Mutex::new(None);

unsafe extern "system" fn moved(_: HWINEVENTHOOK, _: u32, _: HWND, object: i32, child: i32, _: u32, _: u32) {
    if object != OBJID_WINDOW || child != CHILDID_SELF as i32 || WATCH.lock().unwrap_or_else(|e| e.into_inner()).is_none() {
        return;
    }
    FOLLOWERS.with_borrow(|f| f.iter().for_each(|f| f()));
    if MAY_READ.load(Ordering::SeqCst) {
        wake();
    }
}

/// The glass's thread: the jobs asked of it, and the bar's glass read after each event (`wake`),
/// at most every 16.7 ms (a 60 Hz screen's frame), until it stays the same for `STILL_READS`
/// reads; then it sleeps until the next event. Each change is made into glass and the bar painted.
fn serve(jobs: &mpsc::Receiver<Job>) {
    const STILL_READS: u32 = 30;
    ON_GLASS.set(true);
    // The thread's message queue made now, then its id told: a job sent from here on wakes it.
    let mut msg = MSG::default();
    // SAFETY: a plain look at this thread's own (empty) queue; it makes the queue.
    unsafe { PeekMessageW(&mut msg, null_mut(), 0, 0, PM_NOREMOVE) };
    // SAFETY: a plain query.
    GLASS_THREAD.store(unsafe { GetCurrentThreadId() }, Ordering::SeqCst);
    let (mut left, mut changes, mut next, mut since) = (0, OUT_CHANGES.load(Ordering::SeqCst), Instant::now(), None);
    let (mut reads, mut steps) = (crate::frame::Times::new("Aero: the glass's reads"), crate::frame::Times::new("Aero: the glass's steps (read, blur)"));
    let mut lag = crate::frame::Times::new("Aero: from a window's move to the bar's glass made");
    loop {
        // The thread's own windows (the magnifiers' host) answer the messages sent them.
        let mut msg = MSG::default();
        // SAFETY: a plain message pump of this thread.
        while unsafe { PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) } != 0 {
            unsafe { DispatchMessageW(&msg) };
        }
        if let Some(at) = MOVED.lock().unwrap_or_else(|e| e.into_inner()).take() {
            (left, next, since) = (STILL_READS, Instant::now(), since.or(Some(at)));
        }
        match jobs.try_recv() {
            Ok(job) => {
                job();
                continue;
            }
            Err(mpsc::TryRecvError::Disconnected) => return,
            Err(mpsc::TryRecvError::Empty) => {}
        }
        // Nothing to do now: asleep until a job (each sent with a message: `send`), a message to
        // the thread's windows, or the next read's time. Never asleep without answering messages:
        // the magnifiers' host is a top-level window, so a program that broadcasts a message
        // (WM_SETTINGCHANGE) waits for this thread to answer it.
        let wait = if left == 0 {
            INFINITE
        } else {
            let ms = next.saturating_duration_since(Instant::now()).as_micros().div_ceil(1000);
            u32::try_from(ms).unwrap_or(INFINITE - 1)
        };
        if wait > 0 {
            // SAFETY: no handles, only this thread's queue waited on.
            let woke = unsafe { MsgWaitForMultipleObjectsEx(0, null(), wait, QS_ALLINPUT, MWMO_INPUTAVAILABLE) };
            if woke != WAIT_TIMEOUT && (left == 0 || Instant::now() < next) {
                // A message or a job: answered at the loop's top.
                continue;
            }
        }
        if left == 0 {
            continue;
        }
        let began = Instant::now();
        next = began + Duration::from_micros(16_667);
        left -= 1;
        let watch = *WATCH.lock().unwrap_or_else(|e| e.into_inner());
        // SAFETY: a plain query of the bar's window.
        let Some(w) = watch.filter(|w| MAY_READ.load(Ordering::SeqCst) && unsafe { IsWindowVisible(w.hwnd as HWND) } != 0) else {
            (left, since) = (0, None);
            continue;
        };
        let now_changes = OUT_CHANGES.load(Ordering::SeqCst);
        if now_changes != changes {
            changes = now_changes;
            forget_readers();
        }
        let Some(around) = read_behind(w.hwnd as HWND, reach_by(w.bar, w.monitor, w.factor)) else {
            (left, since) = (0, None);
            if !FAILED.swap(true, Ordering::SeqCst) {
                // SAFETY: the bar's window, only a repaint queued (from any thread): drawn as Basic.
                unsafe { InvalidateRect(w.hwnd as HWND, null(), 0) };
            }
            continue;
        };
        FAILED.store(false, Ordering::SeqCst);
        let read = began.elapsed();
        let same = MADE.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|m| m.watch == w && m.around == around);
        if !same {
            left = STILL_READS;
            let glass = make(&w, &around);
            *MADE.lock().unwrap_or_else(|e| e.into_inner()) = Some(Made { watch: w, around, glass });
            // SAFETY: the bar's window, only a repaint queued (from any thread).
            unsafe { InvalidateRect(w.hwnd as HWND, null(), 0) };
            if let Some(at) = since.take() {
                lag.add(at.elapsed());
            }
        }
        reads.add(read);
        steps.add(began.elapsed());
        if left == 0 {
            since = None;
        }
    }
}

/// This thread's magnifiers go, made again at their next read.
fn forget_readers() {
    let mut m = MAGNIFIER.get();
    for r in &mut m.readers {
        if !r.mag.is_null() {
            // SAFETY: this thread's own magnifier.
            unsafe { DestroyWindow(r.mag) };
        }
        *r = NO_READER;
    }
    MAGNIFIER.set(m);
}

/// The glasses read for windows over the bar (`glass_over`), not taken yet: place, colour, factor,
/// glass.
static OVER: Mutex<Vec<(Rect, Colorization, Scale, Framebuffer)>> = Mutex::new(Vec::new());

/// The glass behind `r` (screen pixels) on `monitor`, the bar `bar` and the windows `leave_out`
/// was given unseen, without the reflection (a flyout's frame lays its own: `seven::flyout`), at
/// the 1x pixels of a window whose picture is enlarged by `factor` (`glass_enlarged`; 1: the
/// screen's own); with Enable transparency cleared (`clear` false) one opaque colour. Never waits:
/// until the glass's thread has read it, the opaque colour, and `false`; once read, the bar is
/// painted again (its paint asks again: `tray_box::follow`). None: the screen could not be read.
pub fn bare_glass_at(bar: HWND, r: Rect, monitor: &RECT, color: Colorization, clear: bool, factor: Scale) -> Option<(Framebuffer, bool)> {
    glass_over(bar, bar, 0, r, monitor, color, clear, factor)
}

/// `bare_glass_at` for our window `to` over the bar (a preview's frame, a Jump List): once read,
/// `msg` is posted to it (0: it is painted again), and asked again it gets the glass.
#[allow(clippy::too_many_arguments)]
pub fn glass_over(bar: HWND, to: HWND, msg: u32, r: Rect, monitor: &RECT, color: Colorization, clear: bool, factor: Scale) -> Option<(Framebuffer, bool)> {
    let (w, h) = small_size(r, factor);
    let opaque = Framebuffer::new(w, h, color.opaque());
    if !clear {
        return Some((opaque, true));
    }
    // (taken once: a window opened again reads afresh)
    let mut over = OVER.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(k) = over.iter().position(|o| o.0 == r && o.1 == color && o.2 == factor) {
        return Some((over.swap_remove(k).3, true));
    }
    drop(over);
    if FAILED.load(Ordering::SeqCst) {
        return None;
    }
    let (bar, to, monitor) = (bar as usize, to as usize, rect(monitor));
    later(move || {
        let at = reach_by(r, monitor, factor);
        let Some(around) = read_behind(bar as HWND, at) else { return };
        let g = glass_of(&around, at, r, factor, &color);
        let mut over = OVER.lock().unwrap_or_else(|e| e.into_inner());
        over.retain(|o| o.0 != r);
        // A few at most: one never taken (its window gone) does not stay for ever.
        if over.len() >= 4 {
            over.remove(0);
        }
        over.push((r, color, factor, g));
        drop(over);
        // SAFETY: our window, only a repaint queued or a word posted (from any thread).
        unsafe {
            if msg == 0 {
                InvalidateRect(to as HWND, null(), 0);
            } else {
                PostMessageW(to as HWND, msg, 0, 0);
            }
        }
    });
    Some((opaque, false))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_blur_reads_around_the_bar_on_its_monitor() {
        let monitor = Rect::new(0, 0, 1920, 1080);
        assert_eq!(reach(Rect::new(0, 1040, 1920, 40), monitor), Rect::new(0, 1033, 1920, 47));
        assert_eq!(reach(Rect::new(100, 0, 500, 40), monitor), Rect::new(90, 0, 520, 47));
    }

    /// Two sizes read in turn, as the bar's glass and a preview's are: a magnifier resized after a
    /// read failed inside Windows (2026-12-09). It reads the screen and touches nothing.
    #[test]
    fn the_glass_reads_two_sizes_in_turn() {
        let stat = wide("Static");
        // SAFETY: a window of ours, never shown, stands for the bar.
        let bar = unsafe {
            CreateWindowExW(WS_EX_TOOLWINDOW, stat.as_ptr(), null(), WS_POPUP, 0, 0, 10, 10, null_mut(), null_mut(), GetModuleHandleW(null()), null())
        };
        let sizes = [Rect::new(0, 0, 640, 47), Rect::new(0, 0, 210, 150)];
        // No magnifier where no desktop shows (a service's session): nothing to try.
        if behind(bar, sizes[0]).is_some() {
            for i in 1..40 {
                let r = sizes[i % 2];
                let fb = behind(bar, r).expect("read again");
                assert_eq!((fb.width, fb.height), (r.w, r.h));
            }
        }
        // SAFETY: ours.
        unsafe { DestroyWindow(bar) };
    }

    /// Once Aero has read, the glass's thread owns a top-level window (the magnifiers' host); asleep
    /// between reads it still answers a message sent to it at once, so a program broadcasting
    /// WM_SETTINGCHANGE never waits on it (before, it slept in a channel's `recv` and a sent
    /// message waited until the next job).
    #[test]
    fn the_glass_thread_answers_messages_while_it_sleeps() {
        use windows_sys::Win32::UI::WindowsAndMessaging::{SMTO_ABORTIFHUNG, SMTO_BLOCK, SendMessageTimeoutW};
        let stat = wide("Static");
        // SAFETY: a window of ours, never shown, stands for the bar.
        let bar = unsafe {
            CreateWindowExW(WS_EX_TOOLWINDOW, stat.as_ptr(), null(), WS_POPUP, 0, 0, 10, 10, null_mut(), null_mut(), GetModuleHandleW(null()), null())
        };
        // No magnifier where no desktop shows (a service's session): nothing to try.
        if behind(bar, Rect::new(0, 0, 64, 16)).is_some() {
            let host = on_glass(|| MAGNIFIER.get().host as usize).expect("the glass's thread answers");
            assert_ne!(host, 0);
            for _ in 0..3 {
                // Asleep by now (nothing left to read).
                std::thread::sleep(Duration::from_millis(200));
                let (began, mut answer) = (Instant::now(), 0usize);
                // SAFETY: a plain message to a window of this process, with a time limit.
                let ok = unsafe { SendMessageTimeoutW(host as HWND, WM_NULL, 0, 0, SMTO_BLOCK | SMTO_ABORTIFHUNG, 2000, &mut answer) };
                assert_ne!(ok, 0, "the glass's thread did not answer");
                assert!(began.elapsed() < Duration::from_millis(500), "answered only after {:?}", began.elapsed());
            }
        }
        // SAFETY: ours.
        unsafe { DestroyWindow(bar) };
    }

    /// The watcher reads on its own thread while the bar's thread reads too: each gets its own
    /// picture back.
    #[test]
    fn two_threads_read_at_once() {
        let read = |r: Rect| {
            move || {
                let stat = wide("Static");
                // SAFETY: a window of ours, never shown, stands for the bar.
                let bar = unsafe {
                    CreateWindowExW(WS_EX_TOOLWINDOW, stat.as_ptr(), null(), WS_POPUP, 0, 0, 10, 10, null_mut(), null_mut(), GetModuleHandleW(null()), null())
                };
                // No magnifier where no desktop shows (a service's session): nothing to try.
                let all = (0..10).all(|_| behind(bar, r).is_some_and(|fb| (fb.width, fb.height) == (r.w, r.h)));
                // SAFETY: ours.
                unsafe { DestroyWindow(bar) };
                all
            }
        };
        // The bar's thread reads first, as in the app (its first paint); then both at once.
        if !read(Rect::new(0, 0, 200, 30))() {
            return; // no magnifier where no desktop shows (a service's session)
        }
        let other = std::thread::spawn(read(Rect::new(0, 0, 300, 47)));
        assert!(read(Rect::new(0, 0, 200, 30))());
        assert!(other.join().unwrap(), "the watcher's thread could not read");
    }
}
