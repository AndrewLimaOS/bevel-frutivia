//! Windows 7's network flyout (`bevel_core::seven::network`), which a click on Bevel95's network icon
//! opens under the 7 style: the networks this PC is connected to (their kind's picture, name and
//! access), the refresh button, and "Open Network and Sharing Center". It works as the volume
//! flyout does (seven_volume.rs, whose window machinery it follows): it takes the keyboard focus,
//! closes when anything else is pressed or on Esc, and wears DWM's frame over the glass under Aero.
//!
//! Under them, the Wi-Fi networks in range (`wifi::available`, read on a worker thread when the
//! flyout opens, at once and again after a scan, and after a scan when the refresh button is
//! pressed; one scan at a time; the last list read shows meanwhile): a click selects one, Connect connects with its saved profile (Disconnect for the
//! connected one); an open network without a profile gets one at once, "Connect automatically"
//! its connection mode; a secured one without a profile opens "Connect to a Network" (`key_dialog`),
//! which asks for its key; an 802.1X one opens Windows' own list. A click on the adapter's entry folds its networks away (until the flyout closes); with
//! the radio off, "Turn on wireless capability" turns it on (`wifi::radio`) and scans. When
//! Windows refuses the list (location access off: Windows 11 counts it as location use), the
//! flyout says so and links to Windows' own list. Shift+click on the icon opens Windows' own list
//! instead of the flyout (bar.rs), so it is always within reach.
//!
//! Each opening has its own number: a worker's answer carries the number of the flyout it was
//! started for, and a flyout closed and opened again meanwhile drops it. A Wi-Fi reading is the
//! exception: the newest one published is told to whichever flyout is open (`tell_flyout`).
//!
//! shortcut: Connect and Disconnect close the flyout (Windows 7 keeps it open, "Connecting..."), and
//! "Connect automatically" is not written to a profile that exists; upgrade when the profile's XML
//! is edited (WlanGetProfile / WlanSetProfile, connectionMode).

use std::cell::RefCell;
use std::ptr::{null, null_mut};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use bevel_core::fb::{Framebuffer, Rect};
use bevel_core::paint::PointerPart;
use bevel_core::scale::Scale;
use bevel_core::seven::network::{self, Connected, InRange, NetworkLayout, Part, State, WifiList};
use bevel_core::seven::{Dpi, Press, flyout, overflow};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{BeginPaint, EndPaint, InvalidateRect, PAINTSTRUCT};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::WM_MOUSELEAVE;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VK_ESCAPE};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetForegroundWindow, IsWindow, PostMessageW, SW_SHOW, SWP_NOACTIVATE,
    SWP_NOZORDER, SetForegroundWindow, SetWindowPos, ShowWindow, WA_INACTIVE, WM_ACTIVATE, WM_APP, WM_CAPTURECHANGED,
    WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_PAINT, WM_RBUTTONDOWN, WM_TIMER, WS_EX_LAYERED,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

use crate::bar::{BAR_HWND, with_app};
use crate::log::log_win32;
use crate::util::{blit, point, take_focus, wide};
use crate::{status, window_list};

pub const SEVEN_NETWORK_CLASS: &str = "Bevel95SevenNetwork";

/// The refresh button's fade (as the volume flyout's buttons').
const GLOW: usize = 1;
const REFRESH: PointerPart = PointerPart::TrayIcon(0);
/// Posted to the flyout when a Wi-Fi list was read (`read_wifi`).
const WM_WIFI_READ: u32 = WM_APP + 1;
/// Posted when the radio was asked to turn on (`turn_radio_on`): the list is read again.
const WM_RADIO_ON: u32 = WM_APP + 2;

/// One Wi-Fi reading: the networks in range with everything Connect needs (adapter, profile,
/// security); every adapter's radio was off; the list was refused (location access).
struct Snapshot {
    found: Vec<crate::wifi::Available>,
    radio_off: bool,
    denied: bool,
}

/// The Wi-Fi reading last published (shown at once when the flyout opens), by its reading's number
/// (`network::Readings`: an older reading that ends late is dropped; an outside review of
/// 2026-12-12, finding 31).
static LAST: Mutex<network::Readings<Snapshot>> = Mutex::new(network::Readings::new(Snapshot { found: Vec::new(), radio_off: false, denied: false }));
/// The readings' numbers, as they start reading (after a scan's wait: `readings`).
static READS: AtomicU64 = AtomicU64::new(0);
/// A scan and the reading after it are under way (one at a time, program-wide: `scan_now`).
static SCANNING: AtomicBool = AtomicBool::new(false);
/// The open flyout's window (0: none): a reading published is the newest, so the flyout open when
/// it is published is told, whichever opening asked for it (a flyout reopened meanwhile included).
static FLYOUT: AtomicUsize = AtomicUsize::new(0);

/// What a reading asks of Windows (the tests' seam): the list as Windows has it now, and a scan,
/// waited for until it ended.
trait Wlan {
    fn read(&mut self) -> Snapshot;
    fn scan(&mut self);
}

/// Windows' own WLAN service.
struct Windows;

impl Wlan for Windows {
    fn read(&mut self) -> Snapshot {
        let (found, denied) = crate::wifi::available();
        let radio_off = found.is_empty() && crate::wifi::radio_off();
        Snapshot { found, radio_off, denied }
    }
    fn scan(&mut self) {
        crate::wifi::scan(crate::wifi::SCAN_LIMIT);
    }
}

/// Whether a request that wants a scan starts one: not while one is under way (its reading is
/// coming, and the flyout is told of it), so nothing ever scans twice at once or in a loop.
fn scan_now(scanning: &AtomicBool) -> bool {
    !scanning.swap(true, Ordering::SeqCst)
}

/// One request's readings: with `first`, the list Windows has now (its store of what the last scan
/// heard, which after a while holds only the connected network: a report of 2026-12-13); with `scan`, a scan waited for, then the list again. Each reading is numbered as it
/// starts reading, after the scan's wait (a quicker reading started during the scan never outranks
/// what the scan found), published into `last` only if no later-started one was (finding 31), and
/// `told` after each one published.
fn readings(first: bool, scan: bool, wlan: &mut impl Wlan, reads: &AtomicU64, last: &Mutex<network::Readings<Snapshot>>, mut told: impl FnMut()) {
    for after_scan in [first.then_some(false), scan.then_some(true)].into_iter().flatten() {
        if after_scan {
            wlan.scan();
        }
        let read = reads.fetch_add(1, Ordering::SeqCst) + 1;
        let snapshot = wlan.read();
        if last.lock().unwrap_or_else(|e| e.into_inner()).publish(read, snapshot) {
            told();
        } else {
            crate::log::log("Windows 7 network: an older Wi-Fi reading ended after a newer one; dropped");
        }
    }
}

/// The reading last published: its networks, radio and refusal notes.
fn last() -> (Vec<crate::wifi::Available>, bool, bool) {
    let l = LAST.lock().unwrap_or_else(|e| e.into_inner());
    (l.value.found.clone(), l.value.radio_off, l.value.denied)
}
/// The open flyout's number (`open` counts them).
static OPENING: AtomicUsize = AtomicUsize::new(0);

struct Open {
    hwnd: HWND,
    networks: Vec<Connected>,
    layout: NetworkLayout,
    factor: Scale,
    rect: Rect,
    aero: Option<Aero>,
    previous: HWND,
    hover: Option<Part>,
    tracking: bool,
    pressed: Option<Part>,
    glow: Vec<(PointerPart, f32, i32)>,
    glow_at: Instant,
    /// The Wi-Fi networks in range (as read, and as the list shows them), the selected one, and
    /// its "Connect automatically" box.
    found: Vec<crate::wifi::Available>,
    shown: Vec<InRange>,
    selected: Option<usize>,
    auto: bool,
    /// The adapter's entry folded, the radio off, the list refused (as last read).
    folded: bool,
    radio_off: bool,
    denied: bool,
    /// This opening's number (`OPENING`): workers' answers carry it.
    opening: usize,
}

/// The Aero flyout's glass behind its window (without the reflection), whether that glass was read
/// (else one colour stands in until it is: `glass::bare_glass_at`), and its screen.
struct Aero {
    glass: Framebuffer,
    read: bool,
    monitor: Rect,
}

thread_local! {
    static OPEN: RefCell<Option<Open>> = const { RefCell::new(None) };
}

fn with_open<R>(f: impl FnOnce(&mut Open) -> R) -> Option<R> {
    OPEN.with(|cell| cell.try_borrow_mut().ok().and_then(|mut open| open.as_mut().map(f)))
}

/// Opens the flyout over the network icon under the 7 style (returns false otherwise).
pub fn open(owner: HWND) -> bool {
    let Some((dpi, factor, centre, bar_top, screen)) = crate::bar::seven_flyout_anchor(false) else {
        return false;
    };
    close(false);
    let networks = status::connected_networks();
    let (found, radio_off, denied) = last();
    let shown = in_range(&found);
    let aero = with_app(|app| app.aero_glass()).unwrap_or(false);
    let list = WifiList { networks: &shown, radio_off, denied, ..WifiList::default() };
    let (layout, rect, aero) = laid_out(dpi, networks.len(), list, factor, centre, bar_top, screen, aero);
    let at = if aero.is_some() { crate::layered::shadowed(rect, factor) } else { rect };
    let class = wide(SEVEN_NETWORK_CLASS);
    // SAFETY: a registered class; owned by the bar so it stays above it; the previous foreground
    // window is only remembered.
    let (hwnd, previous) = unsafe {
        let previous = GetForegroundWindow();
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | if aero.is_some() { WS_EX_LAYERED } else { 0 },
            class.as_ptr(),
            null(),
            WS_POPUP,
            at.x,
            at.y,
            at.w,
            at.h,
            owner,
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        (hwnd, previous)
    };
    if hwnd.is_null() {
        log_win32("CreateWindowExW(Windows 7 network)");
        return true;
    }
    if aero.is_some() {
        crate::glass::leave_out(hwnd);
    }
    let opening = OPENING.fetch_add(1, Ordering::SeqCst) + 1;
    OPEN.with(|cell| {
        *cell.borrow_mut() = Some(Open {
            hwnd,
            networks,
            layout,
            factor,
            rect,
            aero,
            previous,
            hover: None,
            tracking: false,
            pressed: None,
            glow: Vec::new(),
            glow_at: Instant::now(),
            found,
            shown,
            selected: None,
            auto: false,
            folded: false,
            radio_off,
            denied,
            opening,
        })
    });
    FLYOUT.store(hwnd as usize, Ordering::SeqCst);
    // What Windows has now at once, then a scan's (Windows 7's flyout scanned as it opened).
    read_wifi(true, true);
    repaint(hwnd);
    // SAFETY: our own window.
    unsafe {
        ShowWindow(hwnd, SW_SHOW);
        take_focus(hwnd);
    }
    crate::monitor_lines::raise();
    true
}

/// The Wi-Fi networks as the list shows them.
fn in_range(found: &[crate::wifi::Available]) -> Vec<InRange> {
    found.iter().map(|n| InRange { name: n.ssid.clone(), bars: network::bars(n.signal), secured: n.secured, connected: n.connected }).collect()
}

/// Has `work` run on a worker thread (logged if one cannot start), then posts `msg` (if any) to the
/// flyout with this opening's number (a flyout opened since drops it: `answered`).
fn on_worker(hwnd: HWND, what: &str, msg: Option<u32>, work: impl FnOnce() + Send + 'static) {
    let (hwnd, opening) = (hwnd as usize, with_open(|o| o.opening).unwrap_or(0));
    let started = bevel_winkit::worker::spawn(what, move || {
        work();
        if let Some(msg) = msg {
            // SAFETY: a plain post; a flyout closed meanwhile drops it.
            unsafe { PostMessageW(hwnd as HWND, msg, opening, 0) };
        }
    });
    if let Err(e) = started {
        crate::log::log(&format!("{what}: the thread could not start ({e})"));
    }
}

/// An answer from a worker is for this flyout, not one closed since (its opening's number).
fn answered(wparam: WPARAM) -> bool {
    with_open(|o| o.opening == wparam).unwrap_or(false)
}

/// Reads the Wi-Fi networks in range on a worker thread (`readings`: with `first`, the list Windows
/// has now; with `scan`, after a scan, unless one is under way: `scan_now`), posting `WM_WIFI_READ`
/// to the open flyout after each reading published. Asked once as the flyout opens (both), once a
/// press of refresh (a scan) and after the radio was turned on (the list): never in a loop.
fn read_wifi(first: bool, scan: bool) {
    let scan = scan && scan_now(&SCANNING);
    if !first && !scan {
        return;
    }
    let started = bevel_winkit::worker::spawn("wi-fi list", move || {
        readings(first, scan, &mut Windows, &READS, &LAST, tell_flyout);
        if scan {
            SCANNING.store(false, Ordering::SeqCst);
        }
    });
    if let Err(e) = started {
        crate::log::log(&format!("wi-fi list: the thread could not start ({e})"));
        if scan {
            SCANNING.store(false, Ordering::SeqCst);
        }
    }
}

/// Tells the open flyout (if any) that a Wi-Fi reading was published.
fn tell_flyout() {
    let hwnd = FLYOUT.load(Ordering::SeqCst);
    if hwnd != 0 {
        // SAFETY: a plain post; a flyout closed meanwhile drops it.
        unsafe { PostMessageW(hwnd as HWND, WM_WIFI_READ, OPENING.load(Ordering::SeqCst), 0) };
    }
}

/// A Wi-Fi list read: its records always taken (what Connect acts on: adapter, profile, security;
/// an outside review of 2026-12-12, finding 31), drawn again only if what it shows changed, the
/// selected network kept by its name.
fn wifi_read(hwnd: HWND) {
    let (found, radio_off, denied) = last();
    let shown = in_range(&found);
    let changed = with_open(|o| {
        let (redraw, selected) = network::list_read(&o.shown, (o.radio_off, o.denied), o.selected, &shown, (radio_off, denied));
        (o.radio_off, o.denied) = (radio_off, denied);
        o.selected = selected;
        (o.found, o.shown) = (found, shown);
        redraw
    });
    if changed == Some(true) {
        relayout(hwnd);
    }
}

/// The flyout laid out again where it stands (networks or the selection changed its height).
fn relayout(hwnd: HWND) {
    let Some((dpi, factor, centre, bar_top, screen)) = crate::bar::seven_flyout_anchor(false) else {
        return;
    };
    let Some((n, shown, selected, folded, radio_off, denied, was_aero)) =
        with_open(|o| (o.networks.len(), o.shown.clone(), o.selected, o.folded, o.radio_off, o.denied, o.aero.is_some()))
    else {
        return;
    };
    let list = WifiList { networks: &shown, selected, folded, radio_off, denied };
    let (layout, rect, aero) = laid_out(dpi, n, list, factor, centre, bar_top, screen, was_aero);
    if aero.is_some() != was_aero {
        // The glass could not be read: the Basic flyout is another kind of window.
        close(false);
        open(BAR_HWND.load(Ordering::SeqCst) as HWND);
        return;
    }
    let at = if aero.is_some() { crate::layered::shadowed(rect, factor) } else { rect };
    with_open(|o| {
        o.selected = if folded { o.selected } else { layout.wifi.and_then(|w| w.selected) };
        (o.layout, o.rect, o.aero) = (layout, rect, aero);
    });
    // SAFETY: our own window.
    unsafe { SetWindowPos(hwnd, null_mut(), at.x, at.y, at.w, at.h, SWP_NOZORDER | SWP_NOACTIVATE) };
    repaint(hwnd);
}

/// The flyout's layout for `n` networks and the Wi-Fi list `wifi` (as much as fits above the bar),
/// and its window (screen pixels): with `aero`, DWM's frame and the glass behind it; else, or when
/// the screen cannot be read, the Basic flyout.
#[allow(clippy::too_many_arguments)]
fn laid_out(
    dpi: Dpi,
    n: usize,
    wifi: WifiList,
    factor: Scale,
    centre: i32,
    bar_top: i32,
    screen: Rect,
    aero: bool,
) -> (NetworkLayout, Rect, Option<Aero>) {
    let placed = |l: &NetworkLayout, bottom: i32| {
        let (w, h) = (factor.len(l.width), factor.len(l.height));
        let (x, y) = overflow::place(centre, bottom, w, h, screen);
        Rect::new(x, y, w, h)
    };
    let laid = |edge: i32, bottom: i32| network::layout(dpi, edge, n, Some(wifi), factor.old(bottom - screen.y) - 2 * edge);
    if aero {
        // (above size 2 the frame, its gap and its glass at the flyout's 1x pixels, enlarged with
        // it: `present`)
        let gap = factor.len(overflow::aero_gap(dpi));
        let layout = laid(flyout::border(dpi), bar_top - gap);
        let rect = placed(&layout, bar_top - gap);
        let glass = with_app(|app| (app.monitor, app.seven_color, app.seven_transparency)).and_then(|(monitor, color, clear)| {
            crate::glass::bare_glass_at(BAR_HWND.load(Ordering::SeqCst) as HWND, rect, &monitor, color, clear, factor)
        });
        if let Some((glass, read)) = glass {
            return (layout, rect, Some(Aero { glass, read, monitor: screen }));
        }
    }
    let layout = laid(1, bar_top);
    let rect = placed(&layout, bar_top);
    (layout, rect, None)
}

/// A point of the window (pixels from its corner, the shadow's under Aero) in the layout's pixels.
fn in_layout(o: &Open, x: i32, y: i32) -> (i32, i32) {
    let shadow = |s: i32| o.factor.len(s);
    let (x, y) = if o.aero.is_some() { (x - shadow(flyout::SHADOW[0]), y - shadow(flyout::SHADOW[1])) } else { (x, y) };
    (o.factor.old_in(x, o.layout.width), o.factor.old_in(y, o.layout.height))
}

/// Closes the flyout (if open; returns whether it was). With `give_back_focus`, the window that had
/// the focus before gets it back (after Esc; not after a press elsewhere).
pub fn close(give_back_focus: bool) -> bool {
    let Some(open) = OPEN.with(|cell| cell.try_borrow_mut().ok().and_then(|mut o| o.take())) else {
        return false;
    };
    let _ = FLYOUT.compare_exchange(open.hwnd as usize, 0, Ordering::SeqCst, Ordering::SeqCst);
    // SAFETY: our own window; `previous` is checked to still exist.
    unsafe {
        if give_back_focus && !open.previous.is_null() && IsWindow(open.previous) != 0 {
            SetForegroundWindow(open.previous);
        }
        crate::glass::let_in(open.hwnd);
        DestroyWindow(open.hwnd);
    }
    true
}

/// The bar was painted: the glass asked for when the flyout opened is taken once it is read (the
/// glass's thread repaints the bar then; the bar's thread never waits for it).
pub fn follow() {
    let Some((hwnd, rect, f)) = with_open(|o| o.aero.as_ref().is_some_and(|a| !a.read).then_some((o.hwnd, o.rect, o.factor))).flatten() else {
        return;
    };
    let glass = with_app(|app| (app.monitor, app.seven_color, app.seven_transparency))
        .and_then(|(monitor, color, clear)| crate::glass::bare_glass_at(BAR_HWND.load(Ordering::SeqCst) as HWND, rect, &monitor, color, clear, f));
    if let Some((glass, true)) = glass {
        with_open(|o| {
            if let Some(a) = o.aero.as_mut() {
                (a.glass, a.read) = (glass, true);
            }
        });
        repaint(hwnd);
    }
}

/// The part under a point of the window.
fn part_at(x: i32, y: i32) -> Option<Part> {
    with_open(|o| {
        let (x, y) = in_layout(o, x, y);
        network::part_at(&o.layout, x, y)
    })
    .flatten()
}

/// The networks read again (the refresh button), the flyout laid out for them where it stands; the
/// Wi-Fi adapters scan, and their list comes after.
fn refresh_list(hwnd: HWND) {
    let networks = status::connected_networks();
    with_open(|o| o.networks = networks);
    relayout(hwnd);
    read_wifi(false, true);
}

/// Connect (with the network's saved profile; a new one for an open network; "Connect to a Network"
/// for a secured network without a profile, which asks for its key, `key_dialog`; Windows' own list
/// for an 802.1X one) or
/// Disconnect (on the adapter it is connected through), on a worker thread; the flyout closes.
fn connect_selected(hwnd: HWND) {
    let Some((n, auto)) = with_open(|o| o.selected.and_then(|k| o.found.get(k).cloned()).map(|n| (n, o.auto))).flatten() else {
        return;
    };
    match crate::wifi::security(n.auth, n.cipher) {
        _ if n.connected => on_worker(hwnd, "wi-fi disconnect", None, move || {
            let _ = crate::wifi::disconnect(&n.interface);
        }),
        _ if n.has_profile => on_worker(hwnd, "wi-fi connect", None, move || {
            let _ = crate::wifi::connect(&n);
        }),
        // An open network: joined on a tracked worker, so that the bar's end and the session's end
        // undo it as they undo a keyed attempt (an outside review of 2026-12-12, finding 19).
        Some((_, _, None)) => crate::key_dialog::join_open(n, auto),
        Some(_) => crate::key_dialog::open(n, auto),
        None => window_list::launch(status::WIFI_LIST),
    }
    close(false);
}

/// "Turn on wireless capability": the radio turned on (Windows' radio API), then a scan.
fn turn_radio_on(hwnd: HWND) {
    on_worker(hwnd, "wi-fi radio", Some(WM_RADIO_ON), || {
        if crate::wifi::radio::turn_wifi_on() {
            // The adapter is ready a moment after its radio comes on.
            std::thread::sleep(Duration::from_secs(2));
            crate::wifi::scan(crate::wifi::SCAN_LIMIT);
        }
    });
}

fn mouse_down(hwnd: HWND, x: i32, y: i32) {
    let in_shadow = with_open(|o| {
        let (x, y) = in_layout(o, x, y);
        !Rect::new(0, 0, o.layout.width, o.layout.height).contains(x, y)
    });
    if in_shadow == Some(true) {
        close(false);
        return;
    }
    let Some(part) = part_at(x, y) else {
        return;
    };
    with_open(|o| o.pressed = Some(part));
    // SAFETY: our own window: the pointer is followed until the button comes up.
    unsafe { SetCapture(hwnd) };
    repaint(hwnd);
}

fn mouse_move(hwnd: HWND, x: i32, y: i32) {
    let arm = with_open(|o| !std::mem::replace(&mut o.tracking, true)).unwrap_or(false);
    if arm {
        let mut track = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
        // SAFETY: a correctly sized struct for our own window.
        unsafe { TrackMouseEvent(&mut track) };
    }
    let part = part_at(x, y);
    if with_open(|o| std::mem::replace(&mut o.hover, part) != part).unwrap_or(false) {
        glow_step(hwnd, true);
    }
}

fn mouse_up(hwnd: HWND, x: i32, y: i32) {
    let Some(pressed) = with_open(|o| o.pressed.take()) else {
        return;
    };
    // SAFETY: our own window.
    unsafe { ReleaseCapture() };
    let over = part_at(x, y);
    match pressed {
        Some(Part::Refresh) if over == Some(Part::Refresh) => refresh_list(hwnd),
        Some(Part::Link) if over == Some(Part::Link) => {
            close(false);
            window_list::launch(status::SHARING_CENTER);
        }
        Some(Part::Wifi(k)) if over == Some(Part::Wifi(k)) => {
            with_open(|o| o.selected = Some(k));
            relayout(hwnd);
        }
        Some(Part::AutoConnect) if over == Some(Part::AutoConnect) => {
            with_open(|o| o.auto = !o.auto);
            repaint(hwnd);
        }
        Some(Part::Connect) if over == Some(Part::Connect) => connect_selected(hwnd),
        Some(Part::Adapter) if over == Some(Part::Adapter) => {
            with_open(|o| o.folded = !o.folded);
            relayout(hwnd);
        }
        // Location access denied: the link opens Windows' own list.
        Some(Part::TurnOn) if over == Some(Part::TurnOn) && with_open(|o| o.layout.wifi.is_some_and(|w| w.denied)) == Some(true) => {
            close(false);
            window_list::launch(status::WIFI_LIST);
        }
        Some(Part::TurnOn) if over == Some(Part::TurnOn) => {
            turn_radio_on(hwnd);
            repaint(hwnd);
        }
        _ => repaint(hwnd),
    }
}

/// The refresh button's part under the pointer.
fn box_part(o: &Open) -> Option<PointerPart> {
    (o.hover == Some(Part::Refresh)).then_some(REFRESH)
}
/// Moves the boxes' fades on (`started`: the pointer just came or went) and repaints.
fn glow_step(hwnd: HWND, started: bool) {
    let moving = with_open(|o| {
        let ms = if started { 0.0 } else { o.glow_at.elapsed().as_secs_f32() * 1000.0 };
        o.glow_at = Instant::now();
        let pointer = box_part(o).map(|p| (p, 0));
        bevel_core::seven_bar::step_glow(&mut o.glow, pointer, ms)
    })
    .unwrap_or(false);
    crate::frame::run(hwnd, GLOW, with_open(|o| o.aero.is_some()).unwrap_or(false), moving);
    repaint(hwnd);
}

/// What the face shows now: the refresh button's box (pressed while held with the pointer on
/// it), the link underlined under the pointer.
fn state(o: &Open) -> State {
    let down = o.pressed == Some(Part::Refresh) && o.hover == Some(Part::Refresh);
    let boxes = bevel_core::seven_bar::tray_boxes(1, box_part(o), down, &o.glow);
    let look = |part: Part| match (o.hover == Some(part), o.pressed == Some(part)) {
        (true, true) => Press::Pressed,
        (true, false) => Press::Hot,
        _ => Press::Normal,
    };
    let wifi_hot = match o.hover {
        Some(Part::Wifi(k)) => Some(k),
        Some(Part::AutoConnect | Part::Connect) => o.selected,
        _ => None,
    };
    State {
        refresh: boxes[0],
        link_hot: o.hover == Some(Part::Link),
        wifi_hot,
        auto: o.auto,
        auto_press: look(Part::AutoConnect),
        button: look(Part::Connect),
        adapter: look(Part::Adapter),
        turn_on_hot: o.hover == Some(Part::TurnOn),
    }
}
/// The flyout shows its change: the Basic one is painted again (WM_PAINT); the Aero one, layered,
/// gets no WM_PAINT and is given its picture now.
fn repaint(hwnd: HWND) {
    if with_open(|o| o.aero.is_some()).unwrap_or(false) {
        present();
    } else {
        // SAFETY: our own window.
        unsafe { InvalidateRect(hwnd, null(), 0) };
    }
}

/// Gives the Aero flyout its picture: DWM's frame and shadow round the face, over black and over
/// white for what shows through (`layered::coverage_of`), at its place; drawn at its 1x pixels and
/// enlarged by its factor (above size 2; the glass is read at those pixels too).
fn present() {
    let picture = with_open(|o| {
        let a = o.aero.as_ref()?;
        let f = o.factor;
        let at = crate::layered::shadowed(o.rect, f);
        let small = crate::layered::shadowed(Rect::new(0, 0, o.layout.width, o.layout.height), Scale::ONE);
        let s = state(o);
        let draw = |fb: &mut Framebuffer| {
            let on_screen = (f.old(o.rect.x - a.monitor.x), f.old(o.rect.y - a.monitor.y));
            network::paint_aero(fb, &o.layout, &a.glass, on_screen, (f.old_cover(a.monitor.w), f.old_cover(a.monitor.h)), &o.networks, &o.shown, &s);
        };
        let coverage = crate::layered::coverage_of(small.w, small.h, draw);
        let mut over_black = Framebuffer::new(small.w, small.h, 0xFF00_0000);
        draw(&mut over_black);
        let (over_black, coverage) = crate::layered::enlarged(f, &over_black, &coverage);
        Some((o.hwnd, Rect::new(at.x, at.y, over_black.width, over_black.height), over_black, coverage))
    })
    .flatten();
    if let Some((hwnd, at, over_black, coverage)) = picture {
        crate::layered::present(hwnd, at, &over_black, &coverage);
    }
}

fn paint(hwnd: HWND) {
    let mut ps = PAINTSTRUCT::default();
    // SAFETY: paired BeginPaint/EndPaint on our own window.
    let hdc = unsafe { BeginPaint(hwnd, &mut ps) };
    with_open(|o| {
        if o.aero.is_some() {
            return;
        }
        let mut fb = Framebuffer::new(o.layout.width, o.layout.height, 0);
        network::paint(&mut fb, &o.layout, &o.networks, &o.shown, &state(o));
        let big = o.factor.enlarge(&fb);
        blit(hdc, &big, big.width);
    });
    // SAFETY: see above.
    unsafe { EndPaint(hwnd, &ps) };
}

pub unsafe extern "system" fn seven_network_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_ERASEBKGND => return 1,
        WM_PAINT => {
            paint(hwnd);
            return 0;
        }
        WM_MOUSEMOVE => {
            let (x, y) = point(lparam);
            mouse_move(hwnd, x, y);
            return 0;
        }
        WM_MOUSELEAVE => {
            let left = with_open(|o| {
                o.tracking = false;
                o.hover.take().is_some()
            });
            if left == Some(true) {
                glow_step(hwnd, true);
            }
            return 0;
        }
        WM_LBUTTONDOWN => {
            let (x, y) = point(lparam);
            mouse_down(hwnd, x, y);
            return 0;
        }
        WM_RBUTTONDOWN => {
            let (x, y) = point(lparam);
            if with_open(|o| {
                let (x, y) = in_layout(o, x, y);
                !Rect::new(0, 0, o.layout.width, o.layout.height).contains(x, y)
            }) == Some(true)
            {
                close(false);
            }
            return 0;
        }
        WM_LBUTTONUP => {
            let (x, y) = point(lparam);
            mouse_up(hwnd, x, y);
            return 0;
        }
        WM_CAPTURECHANGED => {
            with_open(|o| o.pressed = None);
            return 0;
        }
        WM_WIFI_READ if answered(wparam) => {
            wifi_read(hwnd);
            return 0;
        }
        WM_RADIO_ON if answered(wparam) => {
            read_wifi(true, false);
            return 0;
        }
        WM_TIMER if wparam == GLOW => {
            glow_step(hwnd, false);
            return 0;
        }
        WM_KEYDOWN if wparam as u16 == VK_ESCAPE => {
            close(true);
            return 0;
        }
        WM_ACTIVATE if (wparam & 0xFFFF) as u32 == WA_INACTIVE => {
            close(false);
            return 0;
        }
        _ => {}
    }
    // SAFETY: default handling for everything else.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn networks(n: usize) -> Vec<crate::wifi::Available> {
        (0..n)
            .map(|k| crate::wifi::Available {
                ssid: format!("N{k}"),
                signal: 90 - k as u8,
                secured: true,
                connected: k == 0,
                has_profile: k == 0,
                profile: String::new(),
                interface: windows_sys::core::GUID::from_u128(0),
                raw: Vec::new(),
                auth: 7,
                cipher: 4,
            })
            .collect()
    }

    /// A fake WLAN: each reading gives the next list's size (the last one again after them), with
    /// `during` run inside a reading (another request's readings ending meanwhile).
    struct Fake<'a> {
        lists: Vec<usize>,
        scans: usize,
        during: Option<Box<dyn FnMut() + 'a>>,
    }

    impl Wlan for Fake<'_> {
        fn read(&mut self) -> Snapshot {
            if let Some(mut f) = self.during.take() {
                f();
            }
            let n = if self.lists.len() > 1 { self.lists.remove(0) } else { self.lists[0] };
            Snapshot { found: networks(n), radio_off: false, denied: false }
        }
        fn scan(&mut self) {
            self.scans += 1;
        }
    }

    fn empty() -> Mutex<network::Readings<Snapshot>> {
        Mutex::new(network::Readings::new(Snapshot { found: Vec::new(), radio_off: false, denied: false }))
    }

    /// The report of 2026-12-13: Windows' stored list had only the connected network. Opening the
    /// flyout now reads that at once and again after one scan: the flyout, told of each, ends with
    /// the scan's five rows (redrawn, the selection kept by its name).
    #[test]
    fn the_opening_scans_and_the_flyout_ends_with_the_scans_list() {
        let (reads, last) = (AtomicU64::new(0), empty());
        let mut shown: Vec<InRange> = Vec::new();
        let mut redraws = Vec::new();
        let mut wlan = Fake { lists: vec![1, 5], scans: 0, during: None };
        readings(true, true, &mut wlan, &reads, &last, || {
            let now = in_range(&last.lock().unwrap().value.found);
            let (redraw, _) = network::list_read(&shown, (false, false), Some(0), &now, (false, false));
            redraws.push((now.len(), redraw));
            shown = now;
        });
        assert_eq!(wlan.scans, 1, "one scan");
        assert_eq!(redraws, [(1, true), (5, true)], "told twice; drawn with one row, then with five");
        assert_eq!(last.lock().unwrap().value.found.len(), 5);
        // A press of refresh: a scan, then the list (one reading told).
        let mut told = 0;
        let mut wlan = Fake { lists: vec![6], scans: 0, during: None };
        readings(false, true, &mut wlan, &reads, &last, || told += 1);
        assert_eq!((wlan.scans, told, last.lock().unwrap().value.found.len()), (1, 1, 6));
    }

    /// A reading that began before another but ends after it does not replace it (finding 31);
    /// and a reading is numbered when it starts reading, after its scan's wait, so a quick reading
    /// made while a scan ran never outranks what the scan found.
    #[test]
    fn a_late_older_reading_never_replaces_a_newer_one() {
        let (reads, last) = (AtomicU64::new(0), empty());
        // A's reading starts (numbered), B's (a scan's five) starts and ends inside it: A's two dropped.
        let mut told_b = 0;
        let mut a = Fake {
            lists: vec![2],
            scans: 0,
            during: Some(Box::new(|| readings(true, false, &mut Fake { lists: vec![5], scans: 0, during: None }, &reads, &last, || told_b += 1))),
        };
        let mut told_a = 0;
        readings(true, false, &mut a, &reads, &last, || told_a += 1);
        assert_eq!((told_a, last.lock().unwrap().value.found.len()), (0, 5), "the older reading is dropped");
        drop(a);
        assert_eq!(told_b, 1);
        // A scan's reading during whose scan a quick reading (one row) was published: the scan's
        // reading is numbered after it, and its five rows are what stays.
        let (reads, last) = (AtomicU64::new(0), empty());
        struct Scanning<'a> {
            quick: &'a dyn Fn(),
        }
        impl Wlan for Scanning<'_> {
            fn read(&mut self) -> Snapshot {
                Snapshot { found: networks(5), radio_off: false, denied: false }
            }
            fn scan(&mut self) {
                (self.quick)();
            }
        }
        let quick = || readings(true, false, &mut Fake { lists: vec![1], scans: 0, during: None }, &reads, &last, || {});
        readings(false, true, &mut Scanning { quick: &quick }, &reads, &last, || {});
        assert_eq!(last.lock().unwrap().value.found.len(), 5);
    }

    /// One scan at a time: the opening's scan starts one; a press of refresh or a reopening while it
    /// runs starts none (its reading is told to the open flyout); once it ended, the next does.
    #[test]
    fn one_scan_at_a_time() {
        let scanning = AtomicBool::new(false);
        assert!(scan_now(&scanning), "the opening scans");
        assert!(!scan_now(&scanning), "refresh during it: no second scan");
        assert!(!scan_now(&scanning), "reopened during it: no second scan");
        scanning.store(false, Ordering::SeqCst);
        assert!(scan_now(&scanning), "a press after it ended scans");
    }
}
