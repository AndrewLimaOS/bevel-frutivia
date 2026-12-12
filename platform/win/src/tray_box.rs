//! Windows 7's box of hidden notification icons (brief 125), opened by a press on the arrow at
//! the notification area's left end under the 7 style: the icons Bevel95's own rule leaves off the
//! bar (`bevel_core::seven::overflow`, PROVISIONAL), laid out and painted by the core at the
//! scale, in the screen's own pixels. Its icons work as on the bar: the pointer moving, coming and
//! going, the presses and releases of each button are told to the icon's program by the same
//! calls (`tray::mouse_move`, `hover`, `mouse_down`, `mouse_up`), and the tooltip shows by the
//! bar's own machinery (`bar::box_hover`). Like the volume control it takes the keyboard focus:
//! Esc closes it, and so does a press anywhere else (another window taking the focus, or a press
//! on the bar, which closes it in its own press handling); a second press on the arrow only
//! closes it. Nothing of it is written to disk: what is hidden is worked out at each paint of the
//! bar (`App::tray_hidden`), where the bar's other notification state lives.
//!
//! Under Aero (`App::aero_glass`) the box wears DWM's frame and shadow (`bevel_core::seven::flyout`)
//! over the glass behind it, read when it opens or changes size: a layered window, the shadow
//! part of its picture (a press there closes the box, as a press anywhere else).

use std::cell::RefCell;
use std::ptr::{null, null_mut};
use std::sync::atomic::Ordering;
use std::time::Instant;

use bevel_core::fb::{Framebuffer, Icon, Rect};
use bevel_core::paint::PointerPart;
use bevel_core::scale::Scale;
use bevel_core::seven::Dpi;
use bevel_core::seven::flyout;
use bevel_core::seven::overflow::{self, BoxLayout};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{BeginPaint, EndPaint, InvalidateRect, PAINTSTRUCT};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::WM_MOUSELEAVE;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VK_ESCAPE};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetCursorPos, GetForegroundWindow, HWND_TOPMOST, IsWindow,
    SW_SHOW, SWP_NOACTIVATE, SetForegroundWindow, SetWindowPos, ShowWindow, WA_INACTIVE, WM_ACTIVATE,
    WM_CAPTURECHANGED, WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MBUTTONUP, WM_MOUSEMOVE, WM_PAINT,
    WM_RBUTTONDOWN, WM_RBUTTONUP, WM_TIMER, WS_EX_LAYERED, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

use crate::bar::BAR_HWND;
use crate::log::log_win32;
use crate::tray::{self, Button, Key};
use crate::util::{blit, point, take_focus, wide};

pub const TRAY_BOX_CLASS: &str = "Bevel95TrayBox";

struct Open {
    hwnd: HWND,
    /// The hidden icons, in their order, and their pictures.
    keys: Vec<Key>,
    icons: Vec<Option<Icon>>,
    layout: BoxLayout,
    /// How much the box's picture is enlarged (under 7 above 2, 2026-12-08; else 1): `layout` is in
    /// the measured size's pixels, the window in the screen's.
    factor: Scale,
    /// Where the box is, in screen pixels (its window; under Aero the shadow is round it).
    rect: Rect,
    /// Under Aero: what DWM's frame needs.
    aero: Option<Aero>,
    /// The window that had the focus before (it gets it back after Esc).
    previous: HWND,
    /// A button held down on an icon (its release is told only over the same icon).
    pressed: Option<(Key, Button)>,
    /// The icon under the pointer, and whether WM_MOUSELEAVE is armed.
    hover: Option<Key>,
    tracking: bool,
    /// The cells lighting up or going out (as the bar's icons: `seven_bar::step_glow`, each
    /// `PointerPart::TrayIcon` of its place in the box), and when they last moved.
    glow: Vec<(PointerPart, f32, i32)>,
    glow_at: Instant,
}

/// The Aero box's scale, the glass behind its window (without the reflection), whether that glass
/// was read (else one colour stands in until it is: `glass::bare_glass_at`), and its screen.
struct Aero {
    dpi: Dpi,
    glass: Framebuffer,
    read: bool,
    monitor: Rect,
}

/// The box's fade timer, and its tick (the bar's).
const GLOW: usize = 1;

thread_local! {
    static OPEN: RefCell<Option<Open>> = const { RefCell::new(None) };
}

fn with_open<R>(f: impl FnOnce(&mut Open) -> R) -> Option<R> {
    OPEN.with(|cell| cell.try_borrow_mut().ok().and_then(|mut open| open.as_mut().map(f)))
}

/// Whether the box is open.
pub fn is_open() -> bool {
    with_open(|_| ()).is_some()
}

/// The pictures of `keys`, as the notification area holds them (`None`: gone or none given).
fn pictures(keys: &[Key]) -> Vec<Option<Icon>> {
    let shown = tray::shown();
    keys.iter().map(|k| crate::bar::own_picture(*k).or_else(|| shown.iter().find(|i| i.key() == *k).and_then(|i| i.picture.clone()))).collect()
}

/// Opens the box over the arrow (`bar::tray_box_anchor`: under the 7 style with icons hidden;
/// otherwise nothing opens).
pub fn open(owner: HWND) {
    close(false);
    let Some((dpi, factor, keys, centre, bar_top, screen)) = crate::bar::tray_box_anchor() else {
        return;
    };
    let icons = pictures(&keys);
    let aero = crate::bar::with_app(|app| app.aero_glass()).unwrap_or(false);
    let (layout, rect, aero) = laid_out(dpi, keys.len(), factor, centre, bar_top, screen, aero);
    let at = if aero.is_some() { crate::layered::shadowed(rect, factor) } else { rect };
    let class = wide(TRAY_BOX_CLASS);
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
        log_win32("CreateWindowExW(hidden icons)");
        return;
    }
    if aero.is_some() {
        crate::glass::leave_out(hwnd);
    }
    OPEN.with(|cell| *cell.borrow_mut() = Some(Open { hwnd, keys, icons, layout, factor, rect, aero, previous, pressed: None, hover: None, tracking: false, glow: Vec::new(), glow_at: Instant::now() }));
    repaint(hwnd);
    // SAFETY: our own windows.
    unsafe {
        ShowWindow(hwnd, SW_SHOW);
        take_focus(hwnd);
        // The arrow's button shows the box open.
        InvalidateRect(owner, null(), 0);
    }
    // Under the Monitor Lines at once (brief 102).
    crate::monitor_lines::raise();
}

/// The box's window on the screen: its layout enlarged by `factor`, over the arrow, its bottom row
/// above `bottom`.
fn placed(layout: &BoxLayout, factor: Scale, centre: i32, bottom: i32, screen: Rect) -> Rect {
    let (w, h) = (factor.len(layout.width), factor.len(layout.height));
    let (x, y) = overflow::place(centre, bottom, w, h, screen);
    Rect::new(x, y, w, h)
}

/// The box's layout and window (screen pixels) for `n` icons: with `aero`, DWM's frame and the
/// glass behind it (above size 2 both at the box's 1x pixels, enlarged with it: `present`); else,
/// or when the screen cannot be read, the Basic box.
fn laid_out(dpi: Dpi, n: usize, factor: Scale, centre: i32, bar_top: i32, screen: Rect, aero: bool) -> (BoxLayout, Rect, Option<Aero>) {
    if aero {
        let layout = overflow::layout(dpi, n, true);
        let rect = placed(&layout, factor, centre, bar_top - factor.len(overflow::aero_gap(dpi)), screen);
        let glass = crate::bar::with_app(|app| (app.monitor, app.seven_color, app.seven_transparency)).and_then(|(monitor, color, clear)| {
            crate::glass::bare_glass_at(BAR_HWND.load(Ordering::SeqCst) as HWND, rect, &monitor, color, clear, factor)
        });
        if let Some((glass, read)) = glass {
            return (layout, rect, Some(Aero { dpi, glass, read, monitor: screen }));
        }
    }
    let layout = overflow::layout(dpi, n, false);
    let rect = placed(&layout, factor, centre, bar_top, screen);
    (layout, rect, None)
}

/// A point of the box's window (pixels from its corner, the shadow's under Aero) in its layout's
/// pixels.
fn in_layout(o: &Open, x: i32, y: i32) -> (i32, i32) {
    let shadow = |s: i32| o.factor.len(s);
    let (x, y) = if o.aero.is_some() { (x - shadow(flyout::SHADOW[0]), y - shadow(flyout::SHADOW[1])) } else { (x, y) };
    (o.factor.old_in(x, o.layout.width), o.factor.old_in(y, o.layout.height))
}

/// Closes the box (if open; returns whether it was). With `give_back_focus`, the window that had
/// the focus before gets it back (after Esc; not after a press elsewhere).
pub fn close(give_back_focus: bool) -> bool {
    forget_drag();
    let Some(open) = OPEN.with(|cell| cell.try_borrow_mut().ok().and_then(|mut o| o.take())) else {
        return false;
    };
    if open.hover.is_some() {
        crate::bar::box_hover(None);
    }
    // SAFETY: our own windows; `previous` is checked to still exist.
    unsafe {
        if give_back_focus && !open.previous.is_null() && IsWindow(open.previous) != 0 {
            SetForegroundWindow(open.previous);
        }
        crate::glass::let_in(open.hwnd);
        DestroyWindow(open.hwnd);
        // The arrow's button pops back.
        InvalidateRect(BAR_HWND.load(Ordering::SeqCst) as HWND, null(), 0);
    }
    true
}

/// After a paint of the bar: an open box follows what is hidden now (an icon gone or come, a
/// picture changed); with nothing hidden any more (or under another style) it closes.
pub fn follow() {
    if !is_open() {
        return;
    }
    let keys = crate::bar::tray_hidden();
    let aero = crate::bar::with_app(|app| app.aero_glass()).unwrap_or(false);
    if keys.is_empty() || crate::bar::tray_box_anchor().is_none() || with_open(|o| o.aero.is_some() != aero).unwrap_or(false) {
        close(false);
        return;
    }
    let icons = pictures(&keys);
    let Some((dpi, factor, _, centre, bar_top, screen)) = crate::bar::tray_box_anchor() else {
        return;
    };
    // The glass read since the box opened (the bar is painted when it is ready).
    let waiting = with_open(|o| o.aero.as_ref().is_some_and(|a| !a.read).then_some((o.hwnd, o.rect, o.factor))).flatten();
    if let Some((hwnd, rect, f)) = waiting
        && let Some((glass, true)) = crate::bar::with_app(|app| (app.monitor, app.seven_color, app.seven_transparency))
            .and_then(|(monitor, color, clear)| crate::glass::bare_glass_at(BAR_HWND.load(Ordering::SeqCst) as HWND, rect, &monitor, color, clear, f))
    {
        with_open(|o| {
            if let Some(a) = o.aero.as_mut() {
                (a.glass, a.read) = (glass, true);
            }
        });
        repaint(hwnd);
    }
    let moved = with_open(|o| {
        if o.keys == keys && o.icons == icons {
            return None;
        }
        let same_count = o.keys.len() == keys.len();
        o.keys = keys;
        o.icons = icons;
        Some((o.hwnd, !same_count))
    })
    .flatten();
    let Some((hwnd, resized)) = moved else {
        return;
    };
    if resized {
        // The glass is read again with the box left out of it (`glass::leave_out`).
        let n = with_open(|o| o.keys.len()).unwrap_or(0);
        let (layout, rect, now) = laid_out(dpi, n, factor, centre, bar_top, screen, aero);
        if now.is_some() != aero {
            close(false);
            return;
        }
        with_open(|o| (o.layout, o.factor, o.rect, o.aero) = (layout, factor, rect, now));
        if !aero {
            // SAFETY: our own window (the Aero one is moved by its picture: `present`).
            unsafe { SetWindowPos(hwnd, HWND_TOPMOST, rect.x, rect.y, rect.w, rect.h, SWP_NOACTIVATE) };
        }
    }
    repaint(hwnd);
}

/// Where the icon `key` is in the open box, on the screen (its cell).
pub fn cell_on_screen(key: Key) -> Option<Rect> {
    with_open(|o| {
        let i = o.keys.iter().position(|k| *k == key)?;
        let c = o.factor.rect(*o.layout.cells.get(i)?);
        Some(Rect::new(o.rect.x + c.x, o.rect.y + c.y, c.w, c.h))
    })
    .flatten()
}

/// The open box on the screen, for a drag of its icons (GitHub issue 13): its window (without
/// Aero's shadow) and each icon's picture, in order.
pub fn icons_on_screen() -> Option<(Rect, Vec<(Key, Rect)>)> {
    with_open(|o| {
        let icons = o.keys.iter().zip(&o.layout.icons).map(|(k, r)| {
            let c = o.factor.rect(*r);
            (*k, Rect::new(o.rect.x + c.x, o.rect.y + c.y, c.w, c.h))
        });
        (o.rect, icons.collect())
    })
}

/// The icon under a point of the box (pixels from its corner).
fn key_at(x: i32, y: i32) -> Option<Key> {
    with_open(|o| {
        let (x, y) = in_layout(o, x, y);
        overflow::icon_at(&o.layout, x, y).and_then(|i| o.keys.get(i).copied())
    })
    .flatten()
}

fn cursor() -> POINT {
    let mut at = POINT::default();
    // SAFETY: a valid out-pointer.
    unsafe { GetCursorPos(&mut at) };
    at
}

/// A button went down at (x, y) of the box: on an icon, its program hears of it as from the bar
/// (`tray::mouse_down`; the tooltip goes). The pointer is not captured, as on the bar: a program
/// that opens its menu at once must get the mouse. On the "Customize..." line (GitHub issue 13):
/// the box closes and Bevel95 Settings opens on its Taskbar page with the Notification Icons window
/// over it (Windows 7's own control panel is not built: Bevel95's windows wear the 2000 frame).
fn press(x: i32, y: i32, button: Button, at: POINT) {
    crate::tray_drag::cancel();
    let in_shadow = with_open(|o| {
        let (x, y) = in_layout(o, x, y);
        !Rect::new(0, 0, o.layout.width, o.layout.height).contains(x, y)
    });
    if in_shadow == Some(true) {
        close(false);
        return;
    }
    if button == Button::Left
        && with_open(|o| {
            let (x, y) = in_layout(o, x, y);
            o.layout.customize.contains(x, y)
        })
        .unwrap_or(false)
    {
        close(false);
        crate::properties_window::open_settings_on(bevel_core::properties::Page::OwnTaskbar);
        crate::notify_window::open::<true>();
        return;
    }
    let Some(key) = key_at(x, y) else {
        return;
    };
    crate::bar::box_press();
    with_open(|o| o.pressed = Some((key, button)));
    // Windows 7 Basic, as before Aero came: its program hears of the press at once, and an icon
    // held with the left button may be let go over the bar's notification area (`take_drag`).
    if !crate::aero_only::icons_dragged(crate::bar::aero_now()) {
        if button == Button::Left {
            DRAGGED.with(|d| d.set(Some(key)));
        }
        tray::mouse_down(key, button, at);
        return;
    }
    // Under Aero, held with the left button it may be dragged (`tray_drag`): its program hears of
    // the press only at the release.
    if button == Button::Left
        && let Some((hwnd, (_, icons))) = with_open(|o| o.hwnd).zip(icons_on_screen())
        && let Some(&(_, icon)) = icons.iter().find(|(k, _)| *k == key)
    {
        crate::tray_drag::press(hwnd, key, bevel_core::seven::tray_drag::Place::Box, at, icon);
        return;
    }
    // Bevel95's own icons and Windows' volume icon act at the release (`bar::own_click`).
    if crate::bar::own_picture(key).is_none() {
        tray::mouse_down(key, button, at);
    }
}

/// A button came up at (x, y): if it went down on an icon and the pointer is still on that icon,
/// its program hears of it (`tray::mouse_up`), as on the bar.
fn release(x: i32, y: i32, button: Button, at: POINT) {
    if button == Button::Left {
        forget_drag();
    }
    let Some((key, _)) = with_open(|o| o.pressed.take_if(|p| p.1 == button)).flatten() else {
        return;
    };
    if key_at(x, y) == Some(key) {
        // Under Aero Bevel95's own icons and Windows' volume icon may be in the box (dragged there),
        // and a press held for a drag is told now. Basic's box holds other programs' icons only.
        if crate::aero_only::icons_dragged(crate::bar::aero_now()) {
            if crate::bar::own_click(key, button) {
                close(false);
                return;
            }
            if crate::tray_drag::take_held(key) {
                tray::mouse_down(key, button, at);
            }
        }
        tray::mouse_up(key, button, at);
    }
}

thread_local! {
    /// Windows 7 Basic: an icon of the box held with the left button (GitHub issue 13): let go over
    /// the bar's notification area it is dragged out of the box onto the bar (`take_drag`).
    static DRAGGED: std::cell::Cell<Option<Key>> = const { std::cell::Cell::new(None) };
}

/// The icon held in the box, if the left button that went down on it has not come up in the box
/// (the bar asks at a release over it; the press on the bar forgets it).
pub fn take_drag() -> Option<Key> {
    DRAGGED.with(|d| d.take())
}

/// The press on the bar: an icon held in the box earlier is no longer being dragged.
pub fn forget_drag() {
    DRAGGED.with(|d| d.set(None));
}

fn mouse_move(hwnd: HWND, x: i32, y: i32) {
    let arm = with_open(|o| !std::mem::replace(&mut o.tracking, true)).unwrap_or(false);
    if arm {
        let mut track = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
        // SAFETY: a correctly sized struct for our own window.
        unsafe { TrackMouseEvent(&mut track) };
    }
    let key = key_at(x, y);
    if with_open(|o| std::mem::replace(&mut o.hover, key) != key).unwrap_or(false) {
        glow_step(hwnd, true);
    }
    // Each move over an icon is told to its program, the coming and going too, and the tooltip
    // follows: as on the bar.
    crate::bar::box_hover(key);
}

/// The part of the icon under the pointer (its place in the box), as the bar's.
fn hover_part(o: &Open) -> Option<PointerPart> {
    o.hover.and_then(|k| o.keys.iter().position(|&x| x == k)).map(PointerPart::TrayIcon)
}

/// Moves the cells' fades on (`started`: the pointer just came or went) and repaints; the timer
/// runs while one still moves.
fn glow_step(hwnd: HWND, started: bool) {
    // Windows 7 Basic's box, as before Aero came: its cells never light.
    if !crate::aero_only::box_cells_lit(crate::bar::aero_now()) {
        return;
    }
    let moving = with_open(|o| {
        let ms = if started { 0.0 } else { o.glow_at.elapsed().as_secs_f32() * 1000.0 };
        o.glow_at = Instant::now();
        let pointer = hover_part(o).map(|p| (p, 0));
        bevel_core::seven_bar::step_glow(&mut o.glow, pointer, ms)
    })
    .unwrap_or(false);
    if moving {
        crate::frame::start(hwnd, GLOW);
    } else {
        crate::frame::stop(hwnd, GLOW);
    }
    repaint(hwnd);
}

/// The box shows its change: the Basic one is painted again (WM_PAINT); the Aero one, layered,
/// gets no WM_PAINT and is given its picture now.
fn repaint(hwnd: HWND) {
    if with_open(|o| o.aero.is_some()).unwrap_or(false) {
        present();
    } else {
        // SAFETY: our own window.
        unsafe { InvalidateRect(hwnd, null(), 0) };
    }
}

/// The cells' states now (as the bar's icons'), the one held with the left button pressed while
/// the pointer is on it; `lit` false (Windows 7 Basic): every cell plain, as before Aero came.
fn cell_boxes(o: &Open, lit: bool) -> Vec<(bevel_core::seven::Press, u8)> {
    if !lit {
        return bevel_core::seven_bar::tray_boxes(o.keys.len(), None, false, &[]);
    }
    let down = o.pressed.is_some_and(|(k, b)| b == Button::Left && o.hover == Some(k));
    bevel_core::seven_bar::tray_boxes(o.keys.len(), hover_part(o), down, &o.glow)
}

/// Gives the Aero box its picture: DWM's frame and shadow round the face, over black and over
/// white for what shows through (`layered::coverage_of`), at its place; drawn at its 1x pixels and
/// enlarged by its factor (above size 2; the glass is read at those pixels too).
fn present() {
    let picture = with_open(|o| {
        let a = o.aero.as_ref()?;
        let f = o.factor;
        let at = crate::layered::shadowed(o.rect, f);
        let small = crate::layered::shadowed(Rect::new(0, 0, o.layout.width, o.layout.height), Scale::ONE);
        let boxes = cell_boxes(o, true);
        let draw = |fb: &mut Framebuffer| {
            let on_screen = (f.old(o.rect.x - a.monitor.x), f.old(o.rect.y - a.monitor.y));
            overflow::paint_aero(fb, a.dpi, &o.layout, &a.glass, on_screen, (f.old_cover(a.monitor.w), f.old_cover(a.monitor.h)), &o.icons, &boxes);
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
    let lit = crate::aero_only::box_cells_lit(crate::bar::aero_now());
    with_open(|o| {
        if o.aero.is_some() {
            return;
        }
        let mut fb = Framebuffer::new(o.layout.width, o.layout.height, 0);
        let boxes = cell_boxes(o, lit);
        overflow::paint(&mut fb, &o.layout, &o.icons, &boxes);
        let big = o.factor.enlarge(&fb);
        blit(hdc, &big, big.width);
    });
    // SAFETY: see above.
    unsafe { EndPaint(hwnd, &ps) };
}

pub unsafe extern "system" fn box_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let button = match msg {
        WM_LBUTTONDOWN | WM_LBUTTONUP => Some(Button::Left),
        WM_RBUTTONDOWN | WM_RBUTTONUP => Some(Button::Right),
        WM_MBUTTONDOWN | WM_MBUTTONUP => Some(Button::Middle),
        _ => None,
    };
    match msg {
        WM_ERASEBKGND => return 1,
        WM_PAINT => {
            paint(hwnd);
            return 0;
        }
        WM_MOUSEMOVE => {
            // An icon dragged (it has the mouse then): nothing else.
            if crate::tray_drag::moved(cursor(), wparam & 1 != 0 /* MK_LBUTTON */) {
                return 0;
            }
            let (x, y) = point(lparam);
            mouse_move(hwnd, x, y);
            return 0;
        }
        WM_CAPTURECHANGED => {
            crate::tray_drag::cancel();
            return 0;
        }
        WM_MOUSELEAVE => {
            let left = with_open(|o| {
                o.tracking = false;
                o.hover.take().is_some()
            });
            if left == Some(true) {
                glow_step(hwnd, true);
                crate::bar::box_hover(None);
            }
            return 0;
        }
        WM_TIMER if wparam == GLOW => {
            glow_step(hwnd, false);
            return 0;
        }
        WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN => {
            let (x, y) = point(lparam);
            if let Some(b) = button {
                press(x, y, b, cursor());
            }
            // The cell shows pressed.
            repaint(hwnd);
            return 0;
        }
        WM_LBUTTONUP | WM_RBUTTONUP | WM_MBUTTONUP => {
            let (x, y) = point(lparam);
            // A dragged icon let go: where it lands (its program hears no release).
            if msg == WM_LBUTTONUP && crate::tray_drag::release(cursor()) {
                with_open(|o| o.pressed = None);
                repaint(hwnd);
                return 0;
            }
            if let Some(b) = button {
                release(x, y, b, cursor());
            }
            repaint(hwnd);
            return 0;
        }
        WM_KEYDOWN if wparam as u16 == VK_ESCAPE => {
            close(true);
            return 0;
        }
        // Another window got the focus (a press elsewhere, or an icon's program coming to the
        // front): close, without taking it back.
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
    use std::cell::RefCell;
    use std::ptr::{null, null_mut};

    use bevel_core::seven::{Dpi, overflow};
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, RegisterClassW, WM_APP, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_RBUTTONDOWN,
        WM_RBUTTONUP, WNDCLASSW, WS_POPUP,
    };

    use super::{OPEN, Open};
    use crate::tray::{self, Button, TrayIcon};
    use crate::util::wide;

    thread_local! {
        static HEARD: RefCell<Vec<(u32, WPARAM, LPARAM)>> = const { RefCell::new(Vec::new()) };
    }

    const CALLBACK: u32 = WM_APP + 0x55;

    unsafe extern "system" fn program(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if msg == CALLBACK {
            HEARD.with(|h| h.borrow_mut().push((msg, wparam, lparam)));
            return 0;
        }
        // SAFETY: default handling.
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    }

    fn icon(hwnd: HWND, uid: u32, callback: u32) -> TrayIcon {
        TrayIcon { hwnd: hwnd as isize, uid, guid: [0; 16], callback, version: 0, tip: "A test icon".into(), show_tip: false, picture: None, hidden: false }
    }

    /// Brief 125: a press and a release on an icon in the box reach its program as from the bar,
    /// by the same calls and so the same messages (an old-style icon: its number and the button's
    /// message); a release over another icon, or a press on the face between the cells, tells
    /// nothing; the other button too. A program's window of the test's own stands for the program
    /// (never shown).
    #[test]
    fn a_click_on_an_icon_in_the_box_reaches_its_program() {
        let name = wide("Bevel95TestTrayProgram");
        // SAFETY: a class of the test's own; a window of it, never shown.
        let hwnd = unsafe {
            let wc = WNDCLASSW { lpfnWndProc: Some(program), hInstance: GetModuleHandleW(null()), lpszClassName: name.as_ptr(), ..Default::default() };
            RegisterClassW(&wc);
            CreateWindowExW(0, name.as_ptr(), null(), WS_POPUP, 0, 0, 10, 10, null_mut(), null_mut(), GetModuleHandleW(null()), null())
        };
        assert!(!hwnd.is_null());
        tray::set_for_test(vec![icon(hwnd, 1, CALLBACK), icon(hwnd, 2, CALLBACK)]);
        let keys = vec![(hwnd as isize, 1), (hwnd as isize, 2)];
        let layout = overflow::layout(Dpi::P100, 2, false);
        let (first, second) = (layout.icons[0], layout.icons[1]);
        OPEN.with(|o| {
            *o.borrow_mut() = Some(Open {
                hwnd: null_mut(),
                keys,
                icons: vec![None, None],
                rect: bevel_core::fb::Rect::new(825, 680, layout.width, layout.height),
                layout,
                factor: bevel_core::scale::Scale::ONE,
                aero: None,
                previous: null_mut(),
                pressed: None,
                hover: None,
                tracking: false,
                glow: Vec::new(),
                glow_at: std::time::Instant::now(),
            })
        });
        let at = POINT { x: 860, y: 700 };
        let heard = || HEARD.with(|h| std::mem::take(&mut *h.borrow_mut()));
        // Windows 7 Basic (no bar here: not Aero), as before Aero came. A click on the second icon:
        // its number, the press at the press, then the release.
        super::press(second.x + 3, second.y + 3, Button::Left, at);
        assert_eq!(heard(), [(CALLBACK, 2, WM_LBUTTONDOWN as LPARAM)]);
        // Held: let go over the bar it would come out of the box (`take_drag`); let go in the box,
        // not.
        assert_eq!(super::DRAGGED.with(|d| d.get()), Some((hwnd as isize, 2)));
        super::release(second.x + 5, second.y + 5, Button::Left, at);
        assert_eq!(heard(), [(CALLBACK, 2, WM_LBUTTONUP as LPARAM)]);
        assert_eq!(super::take_drag(), None);
        // The right button on the first.
        super::press(first.x, first.y, Button::Right, at);
        super::release(first.x, first.y, Button::Right, at);
        assert_eq!(heard(), [(CALLBACK, 1, WM_RBUTTONDOWN as LPARAM), (CALLBACK, 1, WM_RBUTTONUP as LPARAM)]);
        // Pressed on the first, let go over the second: the press only.
        super::press(first.x, first.y, Button::Left, at);
        super::release(second.x, second.y, Button::Left, at);
        assert_eq!(heard().len(), 1);
        // On the face (the frame's corner): nothing.
        super::press(1, 1, Button::Left, at);
        super::release(1, 1, Button::Left, at);
        assert!(heard().is_empty());
        // The cells on the screen, for the tooltip and for programs asking where their icon is.
        assert_eq!(super::cell_on_screen((hwnd as isize, 2)), Some(bevel_core::fb::Rect::new(825 + 48, 680 + 8, 32, 32)));
        OPEN.with(|o| *o.borrow_mut() = None);
        tray::set_for_test(Vec::new());
        // SAFETY: the test's own window.
        unsafe { DestroyWindow(hwnd) };
    }
}
