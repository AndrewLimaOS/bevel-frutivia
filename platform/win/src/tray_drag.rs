//! Windows 7's notification icons dragged (GitHub issue 13): an icon of another program held with
//! the left button on the bar or in the box of hidden icons, moved past the threshold, follows the
//! pointer (the window holding it then has the mouse); over the arrow the box opens; let go, it
//! lands where `bevel_core::seven::tray_drag::landing` says: from the box onto the bar it shows
//! ("Show icon and notifications"), from the bar into the box it hides ("Only show
//! notifications"), and within either it takes its new place. The choice and the order are kept
//! with the other choices (`tray_choice::dragged`). Let go anywhere else, at Esc or when another
//! window takes the mouse, it goes back.

use std::cell::RefCell;
use std::ptr::{null, null_mut};

use bevel_core::fb::{Framebuffer, Icon, Rect};
use bevel_core::seven::tray_drag::{self as rules, Place};
use bevel_core::tray_choice::{Choice, Rule};
use windows_sys::Win32::Foundation::{HWND, POINT};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetCapture, ReleaseCapture, SetCapture};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, HWND_TOPMOST, RegisterClassW, SW_HIDE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOSIZE, SetWindowPos, ShowWindow, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_EX_TRANSPARENT, WS_POPUP,
};

use crate::log::{log, log_win32};
use crate::tray::Key;
use crate::util::wide;

const GHOST_CLASS: &str = "Bevel95.TrayDrag";

/// An icon held (`ghost` once dragged).
struct Drag {
    key: Key,
    from: Place,
    /// The window the press went to (the bar or the box): it has the mouse during the drag.
    owner: HWND,
    start: POINT,
    /// The icon's picture on the screen when it was pressed.
    icon: Rect,
    picture: Option<Icon>,
    /// The window showing the icon at the pointer.
    ghost: Option<HWND>,
    /// The window showing the insertion mark (hidden off the bar and the box).
    mark: Option<HWND>,
}

thread_local! {
    static DRAG: RefCell<Option<Drag>> = const { RefCell::new(None) };
    /// The icon whose press came up without a drag: its program has not heard of the press yet.
    static HELD: std::cell::Cell<Option<Key>> = const { std::cell::Cell::new(None) };
}

/// Whether the press on `key` that just came up was held back from its program (`press`): the
/// caller then tells it of the press before the release, both at once, as Windows 7 does.
pub fn take_held(key: Key) -> bool {
    HELD.with(|h| h.take()) == Some(key)
}

/// The left button went down at `at` (screen) on the icon `key` of the bar or the box, shown at
/// `icon` (screen): followed until it comes up. Its program hears nothing of the press yet:
/// Windows 7 tells it of the button going down only at the release, with the release, and of
/// neither after a drag (measured 2026-12-10 with a version 0 and a version 4 icon, a click, a
/// press held 1.5 s and a drag: WM_LBUTTONDOWN, WM_LBUTTONUP and NIN_SELECT all at the release).
/// The caller leaves out `tray::mouse_down`; `take_held` says when to send it.
pub fn press(owner: HWND, key: Key, from: Place, at: POINT, icon: Rect) {
    cancel();
    let picture = crate::bar::own_picture(key).or_else(|| crate::tray::shown().into_iter().find(|i| i.key() == key).and_then(|i| i.picture));
    DRAG.with(|d| *d.borrow_mut() = Some(Drag { key, from, owner, start: at, icon, picture, ghost: None, mark: None }));
}

/// The pointer moved to `at` (screen), `down` whether the left button is still down. True while an
/// icon is dragged: the window does nothing else with the move.
pub fn moved(at: POINT, down: bool) -> bool {
    let Some((live, start, owner)) = DRAG.with(|d| d.borrow().as_ref().map(|d| (d.ghost.is_some(), d.start, d.owner))) else {
        return false;
    };
    if !down {
        // Its release went elsewhere (the pointer is not captured before the drag).
        DRAG.with(|d| d.borrow_mut().take_if(|d| d.ghost.is_none()));
        return live;
    }
    if !live {
        let t = rules::THRESHOLD;
        if (at.x - start.x).abs() <= t && (at.y - start.y).abs() <= t {
            return false;
        }
        let ghost = DRAG.with(|d| d.borrow().as_ref().and_then(new_ghost));
        let Some(ghost) = ghost else {
            DRAG.with(|d| d.borrow_mut().take());
            return false;
        };
        let mark = DRAG.with(|d| d.borrow().as_ref().and_then(new_ghost));
        DRAG.with(|d| d.borrow_mut().as_mut().map(|d| (d.ghost, d.mark) = (Some(ghost), mark)));
        // From now on the mouse is the drag's, and Esc too.
        // SAFETY: our own window.
        unsafe { SetCapture(owner) };
        crate::keys::set_dragging(true);
        crate::bar::box_hover(None);
        crate::bar::box_press();
    }
    follow(at);
    true
}

/// The ghost at the pointer; over the arrow, the box opens.
fn follow(at: POINT) {
    let Some((ghost, place, from)) = DRAG.with(|d| {
        let d = d.borrow();
        let d = d.as_ref()?;
        let place = Rect::new(at.x - d.icon.w, at.y - d.icon.h, d.icon.w, d.icon.h);
        Some((d.ghost?, place, d.from))
    }) else {
        return;
    };
    if let Some(pic) = DRAG.with(|d| d.borrow().as_ref().map(|d| ghost_picture(d.picture.as_ref(), place.w))) {
        let coverage = crate::layered::coverage_of(place.w, place.h, |fb| fb.draw_icon(&pic, 0, 0));
        let mut over_black = Framebuffer::new(place.w, place.h, 0xFF00_0000);
        over_black.draw_icon(&pic, 0, 0);
        crate::layered::present_faded(ghost, place, &over_black, &coverage, rules::GHOST_ALPHA);
    }
    show_mark(at);
    let over_arrow = crate::bar::tray_on_screen().and_then(|(_, arrow, _)| arrow).is_some_and(|a| a.contains(at.x, at.y));
    if from == Place::Bar && over_arrow && !crate::tray_box::is_open() {
        crate::tray_box::open(crate::bar::BAR_HWND.load(std::sync::atomic::Ordering::SeqCst) as HWND);
        // The box opened above it: the icon stays on top.
        // SAFETY: our own window.
        unsafe { SetWindowPos(ghost, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
        show_mark(at);
    }
}

/// A landing, the pictures it is among, the bar's icons, the box's, the well.
type Landed = (rules::Landing, Vec<Rect>, Vec<Key>, Vec<Key>, Rect);

/// Where the dragged icon would land at `at`, with the pictures of the place it lands among (the
/// dragged one left out); and the bar's and the box's icons now.
fn landing_at(key: Key, at: POINT) -> Option<Landed> {
    let (well, arrow, row) = crate::bar::tray_on_screen()?;
    let others = |cells: &[(Key, Rect)]| -> Vec<Rect> { cells.iter().filter(|(k, _)| *k != key).map(|(_, r)| *r).collect() };
    let open = crate::tray_box::icons_on_screen().map(|(window, cells)| (window, others(&cells)));
    let on_bar = others(&row);
    let to = rules::landing(at.x, at.y, well, arrow, &on_bar, open.as_ref().map(|(w, c)| (*w, &c[..])))?;
    let among = if to.place == Place::Bar { on_bar } else { open.map(|(_, c)| c).unwrap_or_default() };
    Some((to, among, row.iter().map(|(k, _)| *k).collect(), crate::bar::tray_hidden(), well))
}

/// The insertion mark where the icon would land (none off the bar and the box): black in the
/// box; on the bar's glass, where Windows 7's black lets the glass show, a light blue.
fn show_mark(at: POINT) {
    let Some((key, mark)) = DRAG.with(|d| d.borrow().as_ref().and_then(|d| Some((d.key, d.mark?)))) else {
        return;
    };
    let place = landing_at(key, at).and_then(|(to, among, .., well)| Some((to.place, rules::mark(&among, to.index, to.place, well)?)));
    let Some((place, r)) = place else {
        // SAFETY: our own window.
        unsafe { ShowWindow(mark, SW_HIDE) };
        return;
    };
    // PROVISIONAL: the bar's colour fitted on one bar colour (1D4673 lit to 255B95).
    let (color, alpha) = if place == Place::Bar { (0xFF3D_9AFB, 64) } else { (0xFF00_0000, 255) };
    let draw = |fb: &mut Framebuffer| rules::paint_mark(fb, color);
    let coverage = crate::layered::coverage_of(r.w, r.h, draw);
    let mut over_black = Framebuffer::new(r.w, r.h, 0xFF00_0000);
    draw(&mut over_black);
    crate::layered::present_faded(mark, r, &over_black, &coverage, alpha);
    // SAFETY: our own window, above the box that may have opened since.
    unsafe {
        ShowWindow(mark, SW_SHOWNOACTIVATE);
        SetWindowPos(mark, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    }
}

fn ghost_picture(picture: Option<&Icon>, side: i32) -> Icon {
    match picture {
        Some(p) if (p.width, p.height) == (side, side) => p.clone(),
        Some(p) => p.downscaled(side),
        None => Icon { width: side, height: side, pixels: vec![0; (side * side).max(0) as usize] },
    }
}

/// The see-through window the dragged icon shows in (the pointer goes through it).
fn new_ghost(d: &Drag) -> Option<HWND> {
    let class = wide(GHOST_CLASS);
    // SAFETY: a class with Windows' own procedure (a second registration fails harmlessly); the
    // window is destroyed when the drag ends.
    let hwnd = unsafe {
        let wc = WNDCLASSW { lpfnWndProc: Some(DefWindowProcW), lpszClassName: class.as_ptr(), ..Default::default() };
        RegisterClassW(&wc);
        let style = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        CreateWindowExW(style, class.as_ptr(), null(), WS_POPUP, d.icon.x, d.icon.y, d.icon.w, d.icon.h, null_mut(), null_mut(), null_mut(), null())
    };
    if hwnd.is_null() {
        log_win32("CreateWindowExW (a dragged notification icon)");
        return None;
    }
    // SAFETY: our own window.
    unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
    Some(hwnd)
}

/// Ends the drag: the ghost goes, the mouse is given back. Returns the drag if an icon was dragged.
fn end() -> Option<Drag> {
    let d = DRAG.with(|d| d.borrow_mut().take())?;
    let ghost = d.ghost?;
    crate::keys::set_dragging(false);
    // SAFETY: our own windows; the mouse is given back only if the drag still has it.
    unsafe {
        DestroyWindow(ghost);
        if let Some(mark) = d.mark {
            DestroyWindow(mark);
        }
        if GetCapture() == d.owner {
            ReleaseCapture();
        }
    }
    Some(d)
}

/// Esc, or another window took the mouse: the icon goes back. True if an icon was dragged.
pub fn cancel() -> bool {
    let ended = end().is_some();
    if ended {
        log("notification area: a drag of an icon ended without a drop; it went back");
    }
    ended
}

/// The left button came up at `at` (screen). True if an icon was dragged (nothing else happens
/// then: its program hears no release); false for a press that was not dragged (a click).
pub fn release(at: POINT) -> bool {
    let held = DRAG.with(|d| d.borrow().as_ref().filter(|d| d.ghost.is_none()).map(|d| d.key));
    HELD.with(|h| h.set(held));
    let Some(d) = end() else {
        return false;
    };
    let Some((to, _, bar, boxed, _)) = landing_at(d.key, at) else {
        log("notification area: an icon was let go off the bar and the box; it went back");
        return true;
    };
    let (bar_now, box_now) = rules::moved(&bar, &boxed, &d.key, to);
    if (&bar_now, &box_now) == (&bar, &boxed) {
        return true;
    }
    // Windows 7's system icons (Bevel95's own, the volume) show unless dragged into the box.
    let system = crate::bar::own_picture(d.key).is_some();
    let choice = (to.place != d.from).then(|| match (to.place, system) {
        (Place::Bar, true) => Choice::Default,
        (Place::Bar, false) => Choice::Show,
        (Place::Box, true) => Choice::Hide,
        (Place::Box, false) => Rule::Seven.choice_for(false),
    });
    let order: Vec<Key> = bar_now.into_iter().chain(box_now).collect();
    if crate::tray_choice::dragged(d.key, choice, &order) {
        log(match (d.from, to.place) {
            (Place::Box, Place::Bar) => "notification area: an icon was dragged out of the box onto the bar",
            (Place::Bar, Place::Box) => "notification area: an icon was dragged into the box",
            _ => "notification area: an icon was dragged to another place",
        });
    }
    true
}
