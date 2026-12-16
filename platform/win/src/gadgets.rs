//! The Vista Sidebar and the Windows 7 desktop gadgets, hosted: one layered window
//! per gadget (plus the Sidebar's glass column under Vista), painted by
//! `bevel_core::gadgets` over black and white so the glass and the round corners
//! are see-through (`crate::layered`). Everything here is our own window over the
//! host Windows: no system file is modified, no Microsoft asset or binary is used,
//! and the only data read is through documented APIs — the local time
//! (`GetLocalTime`, through the bar's own clock), CPU and memory
//! (`GetSystemTimes`, `GlobalMemoryStatusEx`) and the person's own Pictures folder
//! (`SHGetKnownFolderPath`, decoded by the shared picture reader off-thread).
//!
//! Era artwork and sounds come from the person's own asset pack through the
//! shared loader (`crate::era_assets`, the Alt-Tab front's): `gadgets/clock`,
//! `gadgets/calendar`, `gadgets/cpu`, `gadgets/slideshow`, `gadgets/notes`,
//! `gadgets/sidebar` (Vista) and the sounds `gadgets/close` / `gadgets/add`,
//! in `assets/vista/` or `assets/win7/`. The loader verifies a manifest-pinned
//! SHA-256 before use and refuses a mismatch; absent or refused, the neutral
//! code-drawn artwork shows. Nothing extracted is committed or shipped, and
//! conversion (decode, cover-crop) happens only in memory. (As of 2026-12-16
//! the Vista/7 ISOs are absent from the person's media folder — removed in a
//! quota cleanup — so no Vista/7 pack exists yet and the fallback is what
//! shows; the loader needs no change when they return and a pack is built.)
//!
//! Wiring (the coordinator's, in files this module does not touch):
//! - `main.rs`: `mod gadgets;` (and `mod era_assets;`, the shared loader)
//! - `core/src/lib.rs`: `pub mod gadgets;` (and `pub mod era_assets;`)
//! - wherever the bar applies a look: `gadgets::sync(Some(GadgetEra::Vista))` under
//!   the Vista style, `Some(GadgetEra::Seven)` under 7, `None` under every other
//!   look (the windows go away, the state stays). Calling it on every tick is
//!   cheap: unchanged, it does nothing but notice a changed work area.
//! - when the bar ends: `gadgets::end()`.
//! - optionally, the bar's settings: `gadgets::set_enabled`, `gadgets::enabled`,
//!   `gadgets::toggle_sidebar`, `gadgets::show_gadget`. Without them the gadgets
//!   still turn on and off from their own right-click menu (add/close a gadget,
//!   hide the Sidebar, turn gadgets off); turning them back on from nothing needs
//!   one settings entry calling `set_enabled(true)`.
//!
//! State lives in `gadgets.txt` in the program's data folder
//! (`bevel_core::gadgets::Gadgets::serialize`), written when something changes.
//! All of this runs on the bar's thread; the only other thread is the photo
//! decoder, which hands finished pictures back through a channel the tick polls.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Instant;

use bevel_core::datetime::Moment;
use bevel_core::fb::{Framebuffer, Icon, Rect};
use bevel_core::era_assets::PackEra;
use bevel_core::gadgets::{
    Calendar, GadgetEra, GadgetHit, GadgetKind, GadgetSound, GadgetView, Gadgets, Meter, Slideshow, asset_name, hit,
    paint_gadget, paint_sidebar_with, sidebar_asset_name, sound_name,
};
use windows_sys::Win32::Foundation::{FILETIME, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows_sys::Win32::System::Threading::GetSystemTimes;
use windows_sys::Win32::UI::Controls::WM_MOUSELEAVE;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, SetFocus, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent};
use windows_sys::Win32::UI::Shell::FOLDERID_Pictures;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CS_DBLCLKS, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow, GWLP_USERDATA,
    GetCursorPos, GetWindowLongPtrW, HWND_NOTOPMOST, HWND_TOP, HWND_TOPMOST, KillTimer, MF_CHECKED, MF_SEPARATOR, MF_STRING,
    RegisterClassExW, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetTimer, SetWindowLongPtrW,
    SetWindowPos, ShowWindow, SPI_GETWORKAREA, SystemParametersInfoW, TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu,
    WM_CAPTURECHANGED, WM_CHAR, WM_DESTROY, WM_KEYDOWN, WM_KILLFOCUS, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_MOUSEMOVE, WM_RBUTTONUP, WM_TIMER, WNDCLASSEXW, WS_EX_LAYERED, WS_EX_TOOLWINDOW, WS_POPUP,
};

use crate::layered;
use crate::log::{data_dir, log, log_win32};
use crate::util::wide;

/// The gadget windows' class (a test or a script finds them by it).
pub const CLASS: &str = "Bevel95Gadget";
/// The Sidebar column window's class.
pub const SIDEBAR_CLASS: &str = "Bevel95Sidebar";

/// The tick: fast enough for the second hand and the slideshow crossfade,
/// slow enough to cost nothing between them.
const TICK_MS: u32 = 250;
const TIMER_ID: usize = 1;
/// Pointer travel that turns a press into a drag instead of a click.
const DRAG_SLOP: i32 = 4;
/// Photos kept from the Pictures folder (the gadget cycles; a huge library
/// should not make the scan or the cycle endless).
const MAX_PHOTOS: usize = 200;
/// Decoded photos are shrunk to this width: twice the gadget, for the fade.
const PHOTO_W: i32 = 280;

struct Drag {
    kind: GadgetKind,
    /// Where inside the gadget the pointer took hold.
    grab: (i32, i32),
    down_at: (i32, i32),
    moved: bool,
    /// What the press landed on, for the click that ends a press that never moved.
    hit: GadgetHit,
}

struct Photos {
    paths: Vec<PathBuf>,
    loaded: HashMap<usize, Option<Icon>>,
    pending: HashSet<usize>,
    tx: Sender<(usize, Option<Icon>)>,
    rx: Receiver<(usize, Option<Icon>)>,
    scanned: bool,
}

impl Photos {
    fn new() -> Photos {
        let (tx, rx) = channel();
        Photos { paths: Vec::new(), loaded: HashMap::new(), pending: HashSet::new(), tx, rx, scanned: false }
    }

    /// Lists the person's Pictures folder (and one level of subfolders, as the
    /// original slideshow gathered them). Runs once, on first need; the known
    /// folder lookup can touch the network for a redirected folder, so it runs
    /// on the decoder's side of the channel, never on the bar's thread.
    fn scan(&mut self) {
        if self.scanned {
            return;
        }
        self.scanned = true;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let mut paths = Vec::new();
            if let Some(root) = bevel_winkit::shell::known_folder(&FOLDERID_Pictures) {
                collect_photos(&root, 0, &mut paths);
            }
            paths.sort();
            paths.truncate(MAX_PHOTOS);
            // Index usize::MAX carries the list itself: the paths wait in
            // SCANNED_PATHS and this message says they are ready (see `poll`).
            *SCANNED_PATHS.lock().unwrap() = Some(paths);
            let _ = tx.send((usize::MAX, None));
        });
    }

    fn poll(&mut self) -> bool {
        let mut changed = false;
        while let Ok((index, icon)) = self.rx.try_recv() {
            if index == usize::MAX {
                self.paths = SCANNED_PATHS.lock().unwrap().take().unwrap_or_default();
                changed = true;
            } else {
                self.pending.remove(&index);
                self.loaded.insert(index, icon);
                changed = true;
            }
        }
        changed
    }

    /// Asks for photo `index` decoded (off-thread) if it is not here or coming.
    fn want(&mut self, index: usize) {
        if index >= self.paths.len() || self.loaded.contains_key(&index) || self.pending.contains(&index) {
            return;
        }
        self.pending.insert(index);
        let path = self.paths[index].clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let icon = crate::picture_file::load_file(&path)
                .and_then(|bytes| crate::picture_file::read_owned_within(std::borrow::Cow::Owned(bytes), 4096))
                .ok()
                .map(|pic| shrink(&pic));
            let _ = tx.send((index, icon));
        });
    }

    fn get(&self, index: usize) -> Option<&Icon> {
        self.loaded.get(&index).and_then(|o| o.as_ref())
    }
}

/// The scan thread's hand-off for the path list (it has no other way back
/// that keeps the channel's shape; the list is taken by `poll`).
static SCANNED_PATHS: std::sync::Mutex<Option<Vec<PathBuf>>> = std::sync::Mutex::new(None);

fn collect_photos(dir: &std::path::Path, depth: u32, out: &mut Vec<PathBuf>) {
    if out.len() >= MAX_PHOTOS || depth > 1 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_photos(&path, depth + 1, out);
        } else if path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "jpg" | "jpeg" | "png" | "bmp" | "gif"))
        {
            out.push(path);
            if out.len() >= MAX_PHOTOS {
                return;
            }
        }
    }
}

/// A decoded picture shrunk to gadget width by box averaging (the core's cover
/// crop does the rest). Straight alpha out, as `Icon` holds it.
fn shrink(pic: &bevel_core::display::Picture) -> Icon {
    if pic.width <= PHOTO_W || pic.width <= 0 || pic.height <= 0 {
        return Icon { width: pic.width, height: pic.height, pixels: pic.pixels.clone() };
    }
    let w = PHOTO_W;
    let h = (pic.height * PHOTO_W / pic.width).max(1);
    let mut pixels = Vec::with_capacity((w * h) as usize);
    for y in 0..h {
        let (y0, y1) = (y * pic.height / h, ((y + 1) * pic.height / h).max(y * pic.height / h + 1));
        for x in 0..w {
            let (x0, x1) = (x * pic.width / w, ((x + 1) * pic.width / w).max(x * pic.width / w + 1));
            let (mut sum, mut n) = ([0u64; 4], 0u64);
            for sy in y0..y1.min(pic.height) {
                for sx in x0..x1.min(pic.width) {
                    let p = pic.pixels[(sy * pic.width + sx) as usize];
                    for (k, shift) in [24, 16, 8, 0].into_iter().enumerate() {
                        sum[k] += u64::from((p >> shift) & 0xFF);
                    }
                    n += 1;
                }
            }
            let c = |k: usize| ((sum[k] + n / 2) / n.max(1)) as u32;
            pixels.push((c(0) << 24) | (c(1) << 16) | (c(2) << 8) | c(3));
        }
    }
    Icon { width: w, height: h, pixels }
}

struct State {
    era: Option<GadgetEra>,
    gadgets: Gadgets,
    loaded: bool,
    work: Rect,
    windows: HashMap<GadgetKind, HWND>,
    sidebar: HWND,
    host: HWND,
    hover: Option<GadgetKind>,
    drag: Option<Drag>,
    calendar: Calendar,
    meter: Meter,
    slideshow: Slideshow,
    photos: Photos,
    last_tick: Instant,
    last_sample: Instant,
    last_second: u32,
    last_day: (i32, u32, u32),
    cpu_before: Option<(u64, u64)>, // (idle, kernel+user) in 100ns units
    editing_notes: bool,
    ended: bool,
    /// Era artwork from the person's pack, per gadget and for the column,
    /// read when the era is applied (None: the code-drawn fallback).
    art: HashMap<GadgetKind, Option<Icon>>,
    sidebar_art: Option<Icon>,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

fn state_file() -> PathBuf {
    data_dir().join("gadgets.txt")
}

fn save(gadgets: &Gadgets) {
    let path = state_file();
    if let Err(e) = std::fs::write(&path, gadgets.serialize()) {
        log(&format!("gadgets: could not save {}: {e}", crate::log::path_kind(&path)));
    }
}

fn load(era: GadgetEra, work: Rect) -> Gadgets {
    match std::fs::read_to_string(state_file()) {
        Ok(text) => {
            let (mut gadgets, skipped) = Gadgets::parse(&text);
            if skipped > 0 {
                log(&format!("gadgets: {skipped} damaged lines in gadgets.txt skipped"));
            }
            // A set saved under 7 (nothing docked) meeting Vista: the visible
            // gadgets take their places in the column, as a fresh Sidebar's did.
            if era == GadgetEra::Vista && gadgets.gadgets.iter().all(|g| !g.in_sidebar) {
                for g in &mut gadgets.gadgets {
                    g.in_sidebar = g.visible;
                }
            }
            gadgets
        }
        Err(_) => Gadgets::fresh(era, work),
    }
}

fn work_area() -> Rect {
    let mut r = RECT::default();
    // SAFETY: SPI_GETWORKAREA writes one RECT.
    let ok = unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut r as *mut RECT).cast(), 0) } != 0;
    if ok && r.right > r.left && r.bottom > r.top {
        Rect::new(r.left, r.top, r.right - r.left, r.bottom - r.top)
    } else {
        Rect::new(0, 0, 1920, 1040)
    }
}

/// Shows the gadgets for `era` (or takes them away for `None`): the one call the
/// bar makes when its look is applied, and safely on every tick after.
pub fn sync(era: Option<GadgetEra>) {
    STATE.with(|cell| {
        let mut slot = cell.borrow_mut();
        let st = slot.get_or_insert_with(|| State {
            era: None,
            gadgets: Gadgets::fresh(GadgetEra::Seven, work_area()),
            loaded: false,
            work: work_area(),
            windows: HashMap::new(),
            sidebar: null_mut(),
            host: null_mut(),
            hover: None,
            drag: None,
            calendar: Calendar::new(crate::bar::real_now()),
            meter: Meter::default(),
            slideshow: Slideshow::new(0, 10_000),
            photos: Photos::new(),
            last_tick: Instant::now(),
            last_sample: Instant::now() - std::time::Duration::from_secs(2),
            last_second: u32::MAX,
            last_day: (0, 0, 0),
            cpu_before: None,
            editing_notes: false,
            ended: false,
            art: HashMap::new(),
            sidebar_art: None,
        });
        if st.ended {
            return;
        }
        let work = work_area();
        if st.era == era && st.work == work && st.loaded {
            return;
        }
        st.work = work;
        let Some(era) = era else {
            st.era = None;
            hide_all(st);
            return;
        };
        if !st.loaded {
            st.gadgets = load(era, work);
            st.loaded = true;
            let slide = st.gadgets.get(GadgetKind::Slideshow).map(|g| g.slide_seconds).unwrap_or(10);
            st.slideshow.interval_ms = (slide * 1000).max(1000);
            log(&format!(
                "gadgets: {} ({} visible)",
                if st.gadgets.enabled { "on" } else { "off" },
                st.gadgets.gadgets.iter().filter(|g| g.visible).count()
            ));
        } else if era == GadgetEra::Vista && st.gadgets.gadgets.iter().all(|g| !g.in_sidebar) {
            for g in &mut st.gadgets.gadgets {
                g.in_sidebar = g.visible;
            }
        }
        st.era = Some(era);
        load_art(st, era);
        ensure_host(st);
        relayout(st);
        repaint_all(st);
    });
}

/// The bar is ending: the windows go, the state is saved, nothing is left behind.
pub fn end() {
    STATE.with(|cell| {
        if let Some(st) = cell.borrow_mut().as_mut() {
            if st.loaded {
                save(&st.gadgets);
            }
            hide_all(st);
            if !st.host.is_null() {
                // SAFETY: our own hidden host window.
                unsafe {
                    KillTimer(st.host, TIMER_ID);
                    DestroyWindow(st.host);
                }
                st.host = null_mut();
            }
            st.ended = true;
        }
    });
}

/// Whether gadgets are on (for a settings entry; true before the first sync,
/// as a fresh set is on).
#[allow(dead_code)] // settings-page API, wired when the settings entry lands
pub fn enabled() -> bool {
    STATE.with(|cell| cell.borrow().as_ref().map(|st| st.gadgets.enabled).unwrap_or(true))
}

/// Turns gadgets on or off whole (the settings entry; the right-click menu's
/// "Turn off gadgets" is the same switch from the other side).
#[allow(dead_code)] // settings-page API, wired when the settings entry lands
pub fn set_enabled(on: bool) {
    STATE.with(|cell| {
        if let Some(st) = cell.borrow_mut().as_mut() {
            if st.gadgets.enabled != on {
                st.gadgets.enabled = on;
                if st.loaded {
                    save(&st.gadgets);
                }
                log(&format!("gadgets: turned {}", if on { "on" } else { "off" }));
            }
            if st.era.is_some() {
                relayout(st);
                repaint_all(st);
            }
        }
    });
}

/// Vista: shows or hides the Sidebar column (docked gadgets hide with it;
/// undocked ones stay on the desktop).
#[allow(dead_code)] // settings-page API, wired when the settings entry lands
pub fn toggle_sidebar() {
    STATE.with(|cell| {
        if let Some(st) = cell.borrow_mut().as_mut() {
            st.gadgets.sidebar_visible = !st.gadgets.sidebar_visible;
            if st.loaded {
                save(&st.gadgets);
            }
            relayout(st);
            repaint_all(st);
        }
    });
}

/// Brings one gadget back (the settings entry and the menu's "Add" items).
#[allow(dead_code)] // settings-page API, wired when the settings entry lands
pub fn show_gadget(kind: GadgetKind) {
    STATE.with(|cell| {
        if let Some(st) = cell.borrow_mut().as_mut() {
            st.gadgets.enabled = true;
            st.gadgets.set_visible(kind, true);
            if st.era == Some(GadgetEra::Vista) && st.gadgets.sidebar_visible {
                if let Some(g) = st.gadgets.get_mut(kind) {
                    g.in_sidebar = true;
                }
            }
            if st.loaded {
                save(&st.gadgets);
            }
            relayout(st);
            repaint_all(st);
        }
    });
}

fn pack_era(era: GadgetEra) -> PackEra {
    match era {
        GadgetEra::Vista => PackEra::Vista,
        GadgetEra::Seven => PackEra::Seven,
    }
}

/// Reads the era's gadget artwork from the person's pack (hash-verified by the
/// shared loader where the manifest pins it). Absent artwork is the normal
/// case and stays silent; present artwork is logged by name count only.
fn load_art(st: &mut State, era: GadgetEra) {
    let pack = pack_era(era);
    st.art = GadgetKind::ALL.into_iter().map(|kind| (kind, crate::era_assets::picture(pack, asset_name(kind)))).collect();
    st.sidebar_art = if era == GadgetEra::Vista {
        crate::era_assets::picture(pack, sidebar_asset_name())
    } else {
        None
    };
    let present = st.art.values().filter(|a| a.is_some()).count() + usize::from(st.sidebar_art.is_some());
    if present > 0 {
        log(&format!("gadgets: {present} era picture(s) from the person's asset pack"));
    }
}

/// The pack's gadget sound, if it has one (silence otherwise).
fn play(st: &State, event: GadgetSound) {
    if let Some(era) = st.era {
        crate::era_assets::play(pack_era(era), sound_name(event));
    }
}

fn hide_all(st: &mut State) {
    for (_, hwnd) in st.windows.drain() {
        // SAFETY: our own windows.
        unsafe { DestroyWindow(hwnd) };
    }
    if !st.sidebar.is_null() {
        // SAFETY: our own window.
        unsafe { DestroyWindow(st.sidebar) };
        st.sidebar = null_mut();
    }
    st.hover = None;
    st.drag = None;
}

/// The hidden host window that owns the tick timer (the gadgets themselves come
/// and go; the clock, meter and slideshow keep time regardless).
fn ensure_host(st: &mut State) {
    if !st.host.is_null() {
        return;
    }
    register_classes();
    let class = wide(CLASS);
    // SAFETY: a registered class; never shown, no owner, no title.
    let hwnd = unsafe {
        CreateWindowExW(WS_EX_TOOLWINDOW, class.as_ptr(), null(), WS_POPUP, 0, 0, 0, 0, null_mut(), null_mut(), GetModuleHandleW(null()), null())
    };
    if hwnd.is_null() {
        log_win32("CreateWindowExW(gadgets host)");
        return;
    }
    st.host = hwnd;
    // SAFETY: our own window; the timer posts WM_TIMER to it.
    unsafe { SetTimer(hwnd, TIMER_ID, TICK_MS, None) };
}

fn register_classes() {
    use std::sync::Once;
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        for (name, proc) in [(CLASS, gadget_proc as unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT), (SIDEBAR_CLASS, sidebar_proc)] {
            let class = wide(name);
            let wc = WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as u32,
                style: CS_DBLCLKS,
                lpfnWndProc: Some(proc),
                // SAFETY: a plain query.
                hInstance: unsafe { GetModuleHandleW(null()) },
                lpszClassName: class.as_ptr(),
                ..Default::default()
            };
            // SAFETY: a class description that lives through the call.
            if unsafe { RegisterClassExW(&wc) } == 0 {
                log_win32("RegisterClassExW(gadgets)");
            }
        }
    });
}

fn create_window(class_name: &str, r: Rect, topmost: bool, kind: Option<GadgetKind>) -> HWND {
    register_classes();
    let class = wide(class_name);
    let ex = WS_EX_LAYERED | WS_EX_TOOLWINDOW | if topmost { windows_sys::Win32::UI::WindowsAndMessaging::WS_EX_TOPMOST } else { 0 };
    // SAFETY: a registered class; a popup of our own, no owner, no title.
    let hwnd = unsafe {
        CreateWindowExW(ex, class.as_ptr(), null(), WS_POPUP, r.x, r.y, r.w, r.h, null_mut(), null_mut(), GetModuleHandleW(null()), null())
    };
    if hwnd.is_null() {
        log_win32("CreateWindowExW(gadget)");
        return hwnd;
    }
    if let Some(kind) = kind {
        // SAFETY: our own window's user data: the gadget's index in ALL.
        unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, GadgetKind::ALL.iter().position(|k| *k == kind).unwrap_or(0) as isize) };
    }
    hwnd
}

/// Puts every window where the core's layout says: creating, moving, showing and
/// destroying as the set changes. The Sidebar column first (under its gadgets).
fn relayout(st: &mut State) {
    let Some(era) = st.era else {
        hide_all(st);
        return;
    };
    let work = st.work;
    match st.gadgets.sidebar_rect(era, work) {
        Some(r) => {
            if st.sidebar.is_null() {
                st.sidebar = create_window(SIDEBAR_CLASS, r, false, None);
            }
            if !st.sidebar.is_null() {
                place(st.sidebar, r, false);
                paint_sidebar_window(st, r);
                // SAFETY: our own window, shown without taking the focus.
                unsafe { ShowWindow(st.sidebar, SW_SHOWNOACTIVATE) };
            }
        }
        None => {
            if !st.sidebar.is_null() {
                // SAFETY: our own window.
                unsafe { DestroyWindow(st.sidebar) };
                st.sidebar = null_mut();
            }
        }
    }
    let placed = st.gadgets.layout(era, work);
    let mut wanted: HashMap<GadgetKind, Rect> = placed.into_iter().collect();
    let stale: Vec<GadgetKind> = st.windows.keys().filter(|k| !wanted.contains_key(k)).copied().collect();
    for kind in stale {
        if let Some(hwnd) = st.windows.remove(&kind) {
            // SAFETY: our own window.
            unsafe { DestroyWindow(hwnd) };
        }
    }
    // Stacking order is list order: place back to front so later gadgets end nearer.
    for (kind, r) in st.gadgets.gadgets.iter().filter_map(|g| wanted.remove(&g.kind).map(|r| (g.kind, r))).collect::<Vec<_>>() {
        let topmost = st.gadgets.get(kind).is_some_and(|g| g.always_on_top && !g.in_sidebar);
        let hwnd = *st.windows.entry(kind).or_insert_with(|| create_window(CLASS, r, topmost, Some(kind)));
        if hwnd.is_null() {
            continue;
        }
        place(hwnd, r, topmost);
        // SAFETY: our own window, shown without taking the focus.
        unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
    }
    if st.gadgets.get(GadgetKind::Slideshow).is_some_and(|g| g.visible) && st.gadgets.enabled {
        st.photos.scan();
    }
}

fn place(hwnd: HWND, r: Rect, topmost: bool) {
    // SAFETY: our own window; moved and sized without activation.
    unsafe {
        SetWindowPos(hwnd, if topmost { HWND_TOPMOST } else { HWND_NOTOPMOST }, r.x, r.y, r.w, r.h, SWP_NOACTIVATE);
    }
}

fn paint_sidebar_window(st: &State, r: Rect) {
    if st.sidebar.is_null() {
        return;
    }
    let art = st.sidebar_art.as_ref();
    let mut black = Framebuffer::new(r.w, r.h, 0xFF00_0000);
    paint_sidebar_with(&mut black, Rect::new(0, 0, r.w, r.h), art);
    let coverage = layered::coverage_of(r.w, r.h, |fb| paint_sidebar_with(fb, Rect::new(0, 0, r.w, r.h), art));
    layered::present(st.sidebar, r, &black, &coverage);
}

fn repaint_all(st: &mut State) {
    let kinds: Vec<GadgetKind> = st.windows.keys().copied().collect();
    for kind in kinds {
        repaint(st, kind);
    }
}

fn repaint(st: &mut State, kind: GadgetKind) {
    let (Some(era), Some(&hwnd)) = (st.era, st.windows.get(&kind)) else { return };
    if hwnd.is_null() {
        return;
    }
    let Some(gadget) = st.gadgets.get(kind).cloned() else { return };
    let (w, h) = kind.size();
    let r = Rect::new(0, 0, w, h);
    if kind == GadgetKind::Slideshow {
        st.photos.want(st.slideshow.index);
        if let Some(next) = st.slideshow.next_index() {
            st.photos.want(next);
        }
    }
    let mut gadget = gadget;
    if kind == GadgetKind::Notes && st.editing_notes {
        gadget.note.push('|');
    }
    let view = GadgetView {
        now: crate::bar::real_now(),
        calendar: &st.calendar,
        meter: &st.meter,
        photo: st.photos.get(st.slideshow.index),
        photo_next: st.slideshow.next_index().and_then(|i| st.photos.get(i)),
        slideshow: &st.slideshow,
        hover: st.hover == Some(kind),
        background: st.art.get(&kind).and_then(|a| a.as_ref()),
    };
    let mut black = Framebuffer::new(w, h, 0xFF00_0000);
    paint_gadget(&mut black, era, &gadget, r, &view);
    let coverage = layered::coverage_of(w, h, |fb| paint_gadget(fb, era, &gadget, r, &view));
    layered::present(hwnd, Rect::new(gadget.x, gadget.y, w, h), &black, &coverage);
}

/// One tick: time passes for the slideshow, the meter samples once a second,
/// the clock and calendar notice the second and the day turning, decoded
/// photos arrive. Only what changed repaints.
fn tick(st: &mut State) {
    if st.era.is_none() || !st.gadgets.enabled {
        return;
    }
    let now = Instant::now();
    let dt = now.duration_since(st.last_tick).as_millis() as u32;
    st.last_tick = now;
    let moment: Moment = crate::bar::real_now();
    let mut dirty: Vec<GadgetKind> = Vec::new();
    if st.photos.poll() {
        st.slideshow.set_count(st.photos.paths.len());
        dirty.push(GadgetKind::Slideshow);
    }
    if st.gadgets.get(GadgetKind::Slideshow).is_some_and(|g| g.visible) {
        let before = (st.slideshow.index, st.slideshow.fade() > 0.0);
        st.slideshow.advance(dt);
        if (st.slideshow.index, st.slideshow.fade() > 0.0) != before || st.slideshow.fade() > 0.0 {
            dirty.push(GadgetKind::Slideshow);
        }
    }
    if now.duration_since(st.last_sample).as_millis() >= 1000 {
        st.last_sample = now;
        if let Some((cpu, mem)) = sample(st) {
            st.meter.push(cpu, mem);
            dirty.push(GadgetKind::CpuMeter);
        }
    }
    if moment.second != st.last_second {
        st.last_second = moment.second;
        let seconds = st.gadgets.get(GadgetKind::Clock).is_some_and(|g| g.show_seconds);
        if seconds || moment.second == 0 {
            dirty.push(GadgetKind::Clock);
        }
    }
    let day = (moment.year, moment.month, moment.day);
    if day != st.last_day {
        let first = st.last_day == (0, 0, 0);
        st.last_day = day;
        st.calendar.today = day;
        if !first {
            st.calendar.go_today();
        }
        dirty.push(GadgetKind::Calendar);
        dirty.push(GadgetKind::Clock);
    }
    dirty.sort_by_key(|k| GadgetKind::ALL.iter().position(|a| a == k).unwrap_or(0));
    dirty.dedup();
    for kind in dirty {
        if st.windows.contains_key(&kind) {
            repaint(st, kind);
        }
    }
}

/// Real CPU and memory percentages. CPU is the busy share of the time since the
/// last sample (`GetSystemTimes`: kernel time includes idle, so busy is
/// (kernel+user-idle) of (kernel+user)); memory is the load Windows itself
/// reports (`GlobalMemoryStatusEx`). The first call only primes the counters.
fn sample(st: &mut State) -> Option<(f32, f32)> {
    let (mut idle, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
    // SAFETY: three valid out-pointers.
    if unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) } == 0 {
        log_win32("GetSystemTimes(gadgets)");
        return None;
    }
    let units = |t: FILETIME| (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime);
    let (idle, total) = (units(idle), units(kernel) + units(user));
    let cpu = match st.cpu_before.replace((idle, total)) {
        Some((idle_before, total_before)) if total > total_before => {
            let busy = (total - total_before).saturating_sub(idle.saturating_sub(idle_before));
            busy as f32 * 100.0 / (total - total_before) as f32
        }
        _ => return None,
    };
    let mut mem = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    // SAFETY: a valid struct with its length set, as the API requires.
    let mem_percent = if unsafe { GlobalMemoryStatusEx(&mut mem) } != 0 {
        mem.dwMemoryLoad as f32
    } else {
        log_win32("GlobalMemoryStatusEx(gadgets)");
        0.0
    };
    Some((cpu, mem_percent))
}

fn kind_of(hwnd: HWND) -> Option<GadgetKind> {
    // SAFETY: a plain query of our own window's user data.
    let index = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) };
    GadgetKind::ALL.get(index as usize).copied()
}

fn point_of(lparam: LPARAM) -> (i32, i32) {
    ((lparam & 0xFFFF) as i16 as i32, ((lparam >> 16) & 0xFFFF) as i16 as i32)
}

unsafe extern "system" fn sidebar_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if msg == WM_RBUTTONUP {
        // The column's own menu: hide it, add a gadget back, turn gadgets off.
        menu(hwnd, None);
        return 0;
    }
    // SAFETY: default handling; the column takes no clicks of its own beyond that.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

unsafe extern "system" fn gadget_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_TIMER => {
            STATE.with(|cell| {
                if let Ok(mut slot) = cell.try_borrow_mut() {
                    if let Some(st) = slot.as_mut() {
                        tick(st);
                    }
                }
            });
            0
        }
        WM_MOUSEMOVE => {
            let at = point_of(lparam);
            STATE.with(|cell| {
                if let Ok(mut slot) = cell.try_borrow_mut() {
                    if let Some(st) = slot.as_mut() {
                        on_move(st, hwnd, at);
                    }
                }
            });
            0
        }
        WM_MOUSELEAVE => {
            STATE.with(|cell| {
                if let Ok(mut slot) = cell.try_borrow_mut() {
                    if let Some(st) = slot.as_mut() {
                        if let Some(kind) = kind_of(hwnd) {
                            if st.hover == Some(kind) && st.drag.is_none() {
                                st.hover = None;
                                repaint(st, kind);
                            }
                        }
                    }
                }
            });
            0
        }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            let at = point_of(lparam);
            STATE.with(|cell| {
                if let Ok(mut slot) = cell.try_borrow_mut() {
                    if let Some(st) = slot.as_mut() {
                        on_press(st, hwnd, at, msg == WM_LBUTTONDBLCLK);
                    }
                }
            });
            0
        }
        WM_LBUTTONUP => {
            STATE.with(|cell| {
                if let Ok(mut slot) = cell.try_borrow_mut() {
                    if let Some(st) = slot.as_mut() {
                        on_release(st, hwnd);
                    }
                }
            });
            0
        }
        WM_CAPTURECHANGED => {
            STATE.with(|cell| {
                if let Ok(mut slot) = cell.try_borrow_mut() {
                    if let Some(st) = slot.as_mut() {
                        if st.drag.take().is_some() {
                            relayout(st);
                            repaint_all(st);
                        }
                    }
                }
            });
            0
        }
        WM_RBUTTONUP => {
            menu(hwnd, kind_of(hwnd));
            0
        }
        WM_CHAR => {
            STATE.with(|cell| {
                if let Ok(mut slot) = cell.try_borrow_mut() {
                    if let Some(st) = slot.as_mut() {
                        on_char(st, wparam as u32);
                    }
                }
            });
            0
        }
        WM_KEYDOWN => {
            STATE.with(|cell| {
                if let Ok(mut slot) = cell.try_borrow_mut() {
                    if let Some(st) = slot.as_mut() {
                        on_key(st, wparam as u32);
                    }
                }
            });
            0
        }
        WM_KILLFOCUS => {
            STATE.with(|cell| {
                if let Ok(mut slot) = cell.try_borrow_mut() {
                    if let Some(st) = slot.as_mut() {
                        if st.editing_notes {
                            st.editing_notes = false;
                            save(&st.gadgets);
                            repaint(st, GadgetKind::Notes);
                        }
                    }
                }
            });
            0
        }
        WM_DESTROY => 0,
        // SAFETY: default handling for everything else.
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn on_move(st: &mut State, hwnd: HWND, at: (i32, i32)) {
    let Some(kind) = kind_of(hwnd) else { return };
    if let Some(drag) = &mut st.drag {
        if drag.kind == kind {
            // `at` is in the gadget's own coordinates, which move with it; the
            // cursor's screen place is the steady reference.
            let mut cursor = POINT::default();
            // SAFETY: a valid out-pointer.
            unsafe { GetCursorPos(&mut cursor) };
            if (cursor.x - drag.down_at.0).abs() > DRAG_SLOP || (cursor.y - drag.down_at.1).abs() > DRAG_SLOP {
                drag.moved = true;
            }
            if drag.moved {
                let (x, y) = (cursor.x - drag.grab.0, cursor.y - drag.grab.1);
                if let Some(g) = st.gadgets.get_mut(kind) {
                    g.x = x;
                    g.y = y;
                }
                let (w, h) = kind.size();
                place(hwnd, Rect::new(x, y, w, h), false);
                // SAFETY: our own window, above the others while it is carried.
                unsafe { SetWindowPos(hwnd, HWND_TOP, 0, 0, 0, 0, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE) };
                repaint(st, kind);
            }
            return;
        }
    }
    if st.hover != Some(kind) {
        let before = st.hover.replace(kind);
        let mut track = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
        // SAFETY: a valid struct naming our own window.
        unsafe { TrackMouseEvent(&mut track) };
        if let Some(before) = before {
            repaint(st, before);
        }
        repaint(st, kind);
    }
    let _ = at;
}

fn on_press(st: &mut State, hwnd: HWND, at: (i32, i32), double: bool) {
    let Some(kind) = kind_of(hwnd) else { return };
    let Some(gadget) = st.gadgets.get(kind).cloned() else { return };
    let r = gadget.rect();
    let hit = hit(kind, r, r.x + at.0, r.y + at.1, st.hover == Some(kind));
    if hit == GadgetHit::Close {
        st.gadgets.set_visible(kind, false);
        st.hover = None;
        save(&st.gadgets);
        play(st, GadgetSound::Close);
        relayout(st);
        repaint_all(st);
        log(&format!("gadgets: {} closed", kind.name()));
        return;
    }
    if double && kind == GadgetKind::Clock {
        if let Some(g) = st.gadgets.get_mut(kind) {
            g.show_seconds = !g.show_seconds;
        }
        save(&st.gadgets);
        repaint(st, kind);
        return;
    }
    st.gadgets.raise(kind);
    let mut cursor = POINT::default();
    // SAFETY: a valid out-pointer.
    unsafe {
        GetCursorPos(&mut cursor);
        SetCapture(hwnd);
    }
    st.drag = Some(Drag { kind, grab: at, down_at: (cursor.x, cursor.y), moved: false, hit });
}

fn on_release(st: &mut State, hwnd: HWND) {
    let Some(drag) = st.drag.take() else { return };
    // SAFETY: releasing our own capture.
    unsafe { ReleaseCapture() };
    let kind = drag.kind;
    if drag.moved {
        // The drop: Vista takes it back into the column or leaves it free;
        // 7 leaves it where it lies. Either way the place is saved.
        if let (Some(era), Some(g)) = (st.era, st.gadgets.get(kind).cloned()) {
            let docked = st.gadgets.drag_to(era, st.work, kind, g.x, g.y);
            log(&format!("gadgets: {} dropped at {},{}{}", kind.name(), g.x, g.y, if docked { " (docked)" } else { "" }));
        }
        save(&st.gadgets);
        relayout(st);
        repaint_all(st);
        return;
    }
    // A click that never became a drag does the gadget's own small thing.
    match drag.hit {
        GadgetHit::StepMonth(delta) => {
            st.calendar.step_month(delta);
            repaint(st, kind);
        }
        GadgetHit::NextPhoto => {
            st.slideshow.step(1);
            repaint(st, kind);
        }
        GadgetHit::Drag if kind == GadgetKind::Notes => {
            st.editing_notes = true;
            // SAFETY: our own window takes the keyboard for the note.
            unsafe { SetFocus(hwnd) };
            repaint(st, kind);
        }
        GadgetHit::Drag if kind == GadgetKind::Calendar => {
            st.calendar.go_today();
            repaint(st, kind);
        }
        _ => {}
    }
    let _ = hwnd;
}

/// Typing into the notes pad (it has the focus after a click): characters and
/// Enter append, Backspace rubs out. Saved when the focus leaves.
fn on_char(st: &mut State, ch: u32) {
    if !st.editing_notes {
        return;
    }
    let Some(g) = st.gadgets.get_mut(GadgetKind::Notes) else { return };
    match ch {
        0x08 => {
            g.note.pop();
        }
        0x0D => g.note.push('\n'),
        0x1B => {
            st.editing_notes = false;
            save(&st.gadgets);
        }
        _ => {
            if let Some(c) = char::from_u32(ch) {
                if !c.is_control() && g.note.chars().count() < 2000 {
                    g.note.push(c);
                }
            }
        }
    }
    repaint(st, GadgetKind::Notes);
}

fn on_key(st: &mut State, vk: u32) {
    // Delete clears the pad while editing (with the focus, so it cannot fire
    // by accident over another program).
    if st.editing_notes && vk == 0x2E {
        if let Some(g) = st.gadgets.get_mut(GadgetKind::Notes) {
            g.note.clear();
        }
        repaint(st, GadgetKind::Notes);
    }
}

// --- the right-click menu ---------------------------------------------------

const MENU_CLOSE: usize = 1;
const MENU_TOP: usize = 2;
const MENU_SECONDS: usize = 3;
const MENU_SIDEBAR: usize = 4;
const MENU_OFF: usize = 5;
const MENU_ADD_BASE: usize = 10; // + index in GadgetKind::ALL

/// The gadget's (or the column's) menu. Built from a snapshot, shown with the
/// state released (the modal loop delivers timer messages), then applied.
fn menu(owner: HWND, kind: Option<GadgetKind>) {
    let snapshot = STATE.with(|cell| {
        cell.borrow().as_ref().map(|st| {
            (
                st.era,
                st.gadgets.sidebar_visible,
                st.gadgets.gadgets.iter().map(|g| (g.kind, g.visible, g.always_on_top, g.show_seconds, g.in_sidebar)).collect::<Vec<_>>(),
            )
        })
    });
    let Some((era, sidebar_visible, gadgets)) = snapshot else { return };
    let mut cursor = POINT::default();
    // SAFETY: a valid out-pointer.
    unsafe { GetCursorPos(&mut cursor) };
    // SAFETY: a menu of our own, destroyed after the choice; every label is a
    // NUL-terminated wide string that lives through its AppendMenuW call.
    let choice = unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return;
        }
        let add = |id: usize, label: &str, checked: bool| {
            let text = wide(label);
            AppendMenuW(menu, MF_STRING | if checked { MF_CHECKED } else { 0 }, id, text.as_ptr());
        };
        if let Some(kind) = kind {
            let state = gadgets.iter().find(|(k, ..)| *k == kind);
            if kind == GadgetKind::Clock {
                add(MENU_SECONDS, "Second hand", state.is_some_and(|s| s.3));
            }
            if era == Some(GadgetEra::Seven) || state.is_some_and(|s| !s.4) {
                add(MENU_TOP, "Always on top", state.is_some_and(|s| s.2));
            }
            add(MENU_CLOSE, "Close gadget", false);
            AppendMenuW(menu, MF_SEPARATOR, 0, null());
        }
        for (i, (k, visible, ..)) in gadgets.iter().enumerate() {
            if !visible {
                add(MENU_ADD_BASE + i, &format!("Add {}", gadget_label(*k)), false);
            }
        }
        if era == Some(GadgetEra::Vista) {
            add(MENU_SIDEBAR, "Sidebar", sidebar_visible);
        }
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        add(MENU_OFF, "Turn off gadgets", false);
        let picked = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, cursor.x, cursor.y, 0, owner, null());
        DestroyMenu(menu);
        picked as usize
    };
    if choice == 0 {
        return;
    }
    STATE.with(|cell| {
        if let Ok(mut slot) = cell.try_borrow_mut() {
            if let Some(st) = slot.as_mut() {
                match choice {
                    MENU_CLOSE => {
                        if let Some(kind) = kind {
                            st.gadgets.set_visible(kind, false);
                            play(st, GadgetSound::Close);
                        }
                    }
                    MENU_TOP => {
                        if let Some(g) = kind.and_then(|k| st.gadgets.get_mut(k)) {
                            g.always_on_top = !g.always_on_top;
                        }
                    }
                    MENU_SECONDS => {
                        if let Some(g) = st.gadgets.get_mut(GadgetKind::Clock) {
                            g.show_seconds = !g.show_seconds;
                        }
                    }
                    MENU_SIDEBAR => st.gadgets.sidebar_visible = !st.gadgets.sidebar_visible,
                    MENU_OFF => st.gadgets.enabled = false,
                    id if id >= MENU_ADD_BASE => {
                        if let Some(&add_kind) = GadgetKind::ALL.get(id - MENU_ADD_BASE) {
                            st.gadgets.enabled = true;
                            st.gadgets.set_visible(add_kind, true);
                            if st.era == Some(GadgetEra::Vista) && st.gadgets.sidebar_visible {
                                if let Some(g) = st.gadgets.get_mut(add_kind) {
                                    g.in_sidebar = true;
                                }
                            }
                            play(st, GadgetSound::Add);
                        }
                    }
                    _ => return,
                }
                save(&st.gadgets);
                relayout(st);
                repaint_all(st);
            }
        }
    });
}

fn gadget_label(kind: GadgetKind) -> &'static str {
    match kind {
        GadgetKind::Clock => "Clock",
        GadgetKind::Calendar => "Calendar",
        GadgetKind::CpuMeter => "CPU Meter",
        GadgetKind::Slideshow => "Slide Show",
        GadgetKind::Notes => "Notes",
    }
}
