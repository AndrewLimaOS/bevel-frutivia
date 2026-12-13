//! Windows 7's previews of a task button's windows (the 7 style's Aero look): the pointer resting
//! on a running program's button for half a second shows, above it, a live picture of each of its
//! windows (DWM's thumbnails, the window's own pixels as it draws them) in the frame the core lays
//! out and paints (`bevel_core::seven::preview`, measured on the Windows 7 VM). They fade in, slide
//! onto another button the pointer rests on (its windows taken, the old pictures fading into the
//! new: `preview::between`), and stay while it is on them or on the button; half a second after it
//! left both they fade out. On them: the entry under the pointer lights up and shows its close
//! button, and after a rest Aero Peek shows its window alone (`peek.rs`); a click on an entry
//! brings its window forward, on the close button closes it (asked as the window menu's Close
//! does). A click on a stack's button shows them at once (Windows 7 Basic and the classic looks
//! keep the list).
//!
//! One layered window, made at the first use and kept, hidden while nothing shows; its timers
//! run everything. The glass behind every place the frame can take is read when they show (the
//! bar's glass leaves the window out, `glass::leave_out`), on the glass's thread: the bar's thread
//! never waits for it, and until it is read the last glass read there (else the opaque colour)
//! stands in. They show under Aero only: Windows 7 Basic keeps its tooltips and its list.
//! shortcut: no tooltip of a title cut short; upgrade from captures of the VM.
//! shortcut: a minimized window is shown whole (its title bar too) at its restored size, since it
//! has no client area to measure; upgrade by asking DWM for its client part.

use std::cell::RefCell;
use std::ptr::{null, null_mut};
use std::time::Instant;

use bevel_core::fb::{Framebuffer, Icon, Rect};
use bevel_core::scale::Scale;
use bevel_core::seven::preview::{self, Layout, Pointer, Shown};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, SIZE, WPARAM};
use windows_sys::Win32::Graphics::Dwm::{
    DWM_THUMBNAIL_PROPERTIES, DWM_TNP_OPACITY, DWM_TNP_RECTDESTINATION, DWM_TNP_SOURCECLIENTAREAONLY, DWM_TNP_VISIBLE,
    DwmQueryThumbnailSourceSize, DwmRegisterThumbnail, DwmUnregisterThumbnail, DwmUpdateThumbnailProperties,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::WM_MOUSELEAVE;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, GetClientRect, HWND_TOPMOST, IsIconic, KillTimer, MA_NOACTIVATE, SW_HIDE, SW_SHOWNOACTIVATE,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SetTimer, SetWindowPos, ShowWindow, WM_CAPTURECHANGED, WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_APP, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_TIMER, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

use crate::bar::with_app;
use crate::log::log_win32;
use crate::util::{point, wide};
use crate::window_list;
use bevel_core::window_menu::WindowCommand;

pub const PREVIEW_CLASS: &str = "Bevel95Preview";

/// The window's timers: the pointer rested on a button, it left the button and the previews, a
/// step of a fade (a 60 Hz screen's frame, as the bar's motion), the pointer rested on another
/// button, a step of the slide there.
const SHOW: usize = 1;
const HIDE: usize = 2;
const FADE: usize = 3;
const SWITCH: usize = 4;
const SLIDE: usize = 5;

/// The previews on their way from another button's: where they were, and the old pictures (shown
/// fading out until the slide ends).
struct Slide {
    from: Layout,
    thumbs: Vec<isize>,
    client_only: Vec<bool>,
    at: Instant,
}

struct Open {
    /// The button's index, its windows, and the thumbnail of each (0: DWM gave none).
    task: usize,
    windows: Vec<HWND>,
    thumbs: Vec<isize>,
    /// Whether each thumbnail is of the client area only (not for a minimized window).
    client_only: Vec<bool>,
    layout: Layout,
    titles: Vec<String>,
    icons: Vec<Option<Icon>>,
    front: Vec<bool>,
    /// The glass behind the frame, and the screen's rectangle it covers (`prepare`).
    glass: Framebuffer,
    glass_at: Rect,
    slide: Option<Slide>,
    /// A window of the button closed or opened: where the previews were, the index there of each
    /// window now (None: new), and when (`preview::regroup`).
    regroup: Option<(Layout, Vec<Option<usize>>, Instant)>,
    /// The entry under the pointer and whether on its close button, as painted; the window whose
    /// entry the left button went down on, and whether on its close button (held: by the window
    /// itself, never by its place in the row).
    under: Option<(usize, bool)>,
    held: Option<(HWND, bool)>,
    /// The pointer is on the previews' button, on the previews; WM_MOUSELEAVE armed.
    on_button: bool,
    on_previews: bool,
    tracking: bool,
    /// When the fade began (out: `fading_out`), and the window's share now.
    fade_at: Instant,
    fading_out: bool,
    alpha: u8,
}

struct State {
    hwnd: HWND,
    /// The button the pointer rests on, waiting for `SHOW` (or, previews showing, `SWITCH`).
    pending: Option<usize>,
    open: Option<Open>,
    /// What the screen shows: the last frame presented (`paint`), kept across a change of the
    /// button's windows until the next frame; the mouse goes by it (`hit`; fifth round, item 6).
    presented: Option<preview::Presented>,
}

thread_local! {
    static STATE: RefCell<State> = const { RefCell::new(State { hwnd: null_mut(), pending: None, open: None, presented: None }) };
    /// The glass last laid behind the previews, and the strip it covers.
    static LAST_GLASS: std::cell::Cell<Option<(Rect, Framebuffer)>> = const { std::cell::Cell::new(None) };
}

/// The glass's thread's word: the glass behind the previews was read (`glass_arrived`).
const WM_GLASS: u32 = WM_APP + 1;

/// `g`, the glass behind the strip `at` on `monitor`, with DWM's reflection laid over it.
fn reflected(mut g: Framebuffer, at: Rect, monitor: &RECT) -> Framebuffer {
    let (x, y, w, h) = (monitor.left, monitor.top, monitor.right - monitor.left, monitor.bottom - monitor.top);
    bevel_core::seven::glass::reflect(&mut g, at.x - x, at.y - y, w, h);
    g
}

/// The glass behind the previews was read: laid behind them, if they still show over that strip.
fn glass_arrived(hwnd: HWND) {
    let Some(at) = STATE.with(|s| s.borrow().open.as_ref().map(|o| o.glass_at)) else { return };
    let Some((monitor, color, clear)) = with_app(|app| (app.monitor, app.seven_color, app.seven_transparency)) else { return };
    let bar = crate::bar::BAR_HWND.load(std::sync::atomic::Ordering::SeqCst) as HWND;
    let Some((glass, true)) = crate::glass::glass_over(bar, hwnd, WM_GLASS, at, &monitor, color, clear, Scale::ONE) else { return };
    let glass = reflected(glass, at, &monitor);
    LAST_GLASS.set(Some((at, glass.clone())));
    STATE.with(|s| {
        if let Some(o) = s.borrow_mut().open.as_mut() {
            o.glass = glass;
        }
    });
    paint(hwnd);
}

/// Our window, made at the first use (null if Windows refused).
fn window() -> HWND {
    let hwnd = STATE.with(|s| s.borrow().hwnd);
    if !hwnd.is_null() {
        return hwnd;
    }
    let class = wide(PREVIEW_CLASS);
    // SAFETY: a window of our own registered class, never activated.
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
            class.as_ptr(),
            null(),
            WS_POPUP,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        )
    };
    if hwnd.is_null() {
        log_win32("CreateWindowExW(previews)");
    } else {
        crate::glass::leave_out(hwnd);
        crate::peek::keep(hwnd);
        STATE.with(|s| s.borrow_mut().hwnd = hwnd);
    }
    hwnd
}

/// The pointer is now on task button `task` of the bar (None: on no running program's button, or
/// off the bar). Called when the part under it changes.
pub fn pointer_on(task: Option<usize>) {
    let task = task.filter(|_| with_app(|app| app.aero_glass()).unwrap_or(false));
    let shown = STATE.with(|s| s.borrow().open.as_ref().map(|o| (o.task, o.on_previews)));
    // Outside Aero nothing is shown and no window is made (XP's and Basic's pointer moves come here).
    if task.is_none() && shown.is_none() && STATE.with(|s| s.borrow().hwnd.is_null()) {
        return;
    }
    let hwnd = window();
    if hwnd.is_null() {
        return;
    }
    // SAFETY: our own window's timer (set again below when the pointer rests on another button).
    unsafe { KillTimer(hwnd, SWITCH) };
    match (shown, task) {
        (Some((shown, _)), Some(t)) if shown == t => {
            STATE.with(|s| {
                let mut s = s.borrow_mut();
                s.pending = None;
                if let Some(o) = s.open.as_mut() {
                    o.on_button = true;
                }
            });
            stay(hwnd);
        }
        // From one button to another: once the pointer rested there, its previews slide over.
        (Some(_), Some(t)) => {
            STATE.with(|s| {
                let mut s = s.borrow_mut();
                s.pending = Some(t);
                if let Some(o) = s.open.as_mut() {
                    o.on_button = true;
                }
            });
            stay(hwnd);
            // SAFETY: our own window's timer.
            unsafe { SetTimer(hwnd, SWITCH, preview::SLIDE_AFTER_MS, None) };
        }
        (Some((_, on_previews)), None) => {
            STATE.with(|s| {
                let mut s = s.borrow_mut();
                s.pending = None;
                if let Some(o) = s.open.as_mut() {
                    o.on_button = false;
                }
            });
            if !on_previews {
                // SAFETY: our own window's timer.
                unsafe { SetTimer(hwnd, HIDE, preview::HIDE_AFTER_MS, None) };
            }
        }
        (None, _) => {
            STATE.with(|s| s.borrow_mut().pending = task);
            // SAFETY: our own window's timer (set again: its count restarts).
            unsafe {
                if task.is_some() {
                    SetTimer(hwnd, SHOW, preview::SHOW_AFTER_MS, None);
                } else {
                    KillTimer(hwnd, SHOW);
                }
            }
        }
    }
}

/// The previews stay: the hide is forgotten, a fade out turns back.
fn stay(hwnd: HWND) {
    // SAFETY: our own window's timer.
    unsafe { KillTimer(hwnd, HIDE) };
    let back = STATE.with(|s| {
        let mut s = s.borrow_mut();
        let o = s.open.as_mut()?;
        o.fading_out.then(|| {
            o.fading_out = false;
            o.alpha = 255;
        })
    });
    if back.is_some() {
        set_alpha(hwnd, 255);
    }
}

/// Shows the previews of task button `task` now (a click on a stack's button, or the pointer
/// moved on from another button's). False: not under Aero, or nothing to show.
pub fn show(task: usize) -> bool {
    open(task, group_windows(task), true)
}

/// Task button `task`'s windows.
fn group_windows(task: usize) -> Vec<HWND> {
    with_app(|app| app.groups.get(task).map(|g| g.windows.iter().map(|&id| id as HWND).collect()))
        .flatten()
        .unwrap_or_default()
}

/// Shows the previews of `windows` (task button `task`'s), faded in or (`faded` false) at once.
fn open(task: usize, windows: Vec<HWND>, faded: bool) -> bool {
    // Under Aero only: no window is made in any other look (a click on a stack's button comes
    // here in every look).
    if !with_app(|app| app.aero_glass()).unwrap_or(false) {
        return false;
    }
    let hwnd = window();
    if hwnd.is_null() || windows.is_empty() {
        return false;
    }
    close();
    let Some(mut o) = prepare(hwnd, task, windows) else {
        return false;
    };
    o.alpha = if faded { 0 } else { 255 };
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        s.pending = None;
        s.open = Some(o);
    });
    paint(hwnd);
    // SAFETY: our own window, shown without taking the focus, above the bar; the fade's timer.
    unsafe {
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        if faded {
            crate::frame::start(hwnd, FADE);
        }
    }
    true
}

/// The previews move on to task button `task`'s windows, sliding from where they show.
fn slide_to(task: usize) {
    let hwnd = window();
    let windows = group_windows(task);
    let Some(mut old) = STATE.with(|s| s.borrow_mut().open.take()) else { return };
    // From where they stand (still sliding from a third button: from the way there).
    let from = old.now().0;
    if let Some(earlier) = old.slide.take() {
        unregister(&earlier.thumbs);
    }
    if old.held.is_some() {
        // SAFETY: our own window's capture.
        unsafe { ReleaseCapture() };
    }
    let next = if windows.is_empty() { None } else { prepare(hwnd, task, windows) };
    let Some(mut o) = next else {
        // Nothing to show there: the old previews go.
        STATE.with(|s| s.borrow_mut().open = Some(old));
        close();
        return;
    };
    o.alpha = old.alpha;
    o.fading_out = old.fading_out;
    o.fade_at = old.fade_at;
    o.slide = Some(Slide { from, thumbs: old.thumbs, client_only: old.client_only, at: Instant::now() });
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        s.pending = None;
        s.open = Some(o);
    });
    paint(hwnd);
    crate::frame::start(hwnd, SLIDE);
}

/// The previews of `windows` (task button `task`'s) laid out and their thumbnails made, shown at
/// once, with the glass read behind every place their frame can take.
fn prepare(hwnd: HWND, task: usize, windows: Vec<HWND>) -> Option<Open> {
    let (titles, dpi, button, bar_top, monitor, color, clear) = with_app(|app| {
        if !app.aero_glass() {
            return None;
        }
        let titles = windows
            .iter()
            .map(|&w| app.windows.iter().find(|i| i.id == w as u64).map(|i| i.title.clone()).unwrap_or_default())
            .collect::<Vec<_>>();
        Some((titles, app.seven_menu_dpi()?, app.button_rect(task)?, app.bar_top(), app.monitor, app.seven_color, app.seven_transparency))
    })
    .flatten()?;
    let bar = crate::bar::BAR_HWND.load(std::sync::atomic::Ordering::SeqCst) as HWND;
    // A thumbnail of each window, and the size of what it shows.
    let mut thumbs = Vec::new();
    let mut client_only = Vec::new();
    let mut sizes = Vec::new();
    for &w in &windows {
        let mut id = 0isize;
        // SAFETY: our window shows another program's window; DWM owns the thumbnail until unregistered.
        if unsafe { DwmRegisterThumbnail(hwnd, w, &mut id) } < 0 {
            id = 0;
        }
        let mut r = RECT::default();
        // SAFETY: plain queries on another program's window.
        let minimized = unsafe { IsIconic(w) != 0 || GetClientRect(w, &mut r) == 0 };
        let size = if minimized || r.right <= 0 || r.bottom <= 0 {
            let mut s = SIZE::default();
            // SAFETY: a thumbnail of ours and an out-pointer.
            if id != 0 && unsafe { DwmQueryThumbnailSourceSize(id, &mut s) } >= 0 { (s.cx, s.cy) } else { (1, 1) }
        } else {
            (r.right, r.bottom)
        };
        client_only.push(!minimized);
        thumbs.push(id);
        sizes.push(size);
    }
    let screen = Rect::new(monitor.left, monitor.top, monitor.right - monitor.left, monitor.bottom - monitor.top);
    let Some(layout) = preview::layout(dpi, &sizes, button, bar_top, screen) else {
        unregister(&thumbs);
        return None;
    };
    // The strip every frame stands in at this size (the tallest frame's, the screen's width): the
    // same size each time, so its magnifier stays (`glass::behind`), and both places of a slide.
    let g = layout.geo;
    let tallest = g.above + g.max_h + g.below;
    let glass_at = Rect::new(screen.x, bar_top - preview::GAP - tallest, screen.w, tallest + preview::sunk(g.dpi, 0));
    // Never waited for: until the glass's thread has read it (`WM_GLASS`), the last glass read
    // for the same strip, else the opaque colour. The previews are drawn at Windows 7's measured
    // size in the screen's own pixels at every size (DWM lays the thumbnails there): above size 2
    // they are not enlarged with the bar, and their glass is the screen's own (factor 1).
    let Some((glass, ready)) = crate::glass::glass_over(bar, hwnd, WM_GLASS, glass_at, &monitor, color, clear, Scale::ONE) else {
        unregister(&thumbs);
        return None;
    };
    let glass = match LAST_GLASS.take() {
        Some((at, last)) if !ready && at == glass_at => last,
        _ => reflected(glass, glass_at, &monitor),
    };
    LAST_GLASS.set(Some((glass_at, glass.clone())));
    let side = layout.geo.icon;
    let icons = windows
        .iter()
        .map(|&w| with_app(|app| app.classic_window_picture(w as u64, side)).flatten().or_else(|| window_list::small_icon_at(w, side)))
        .collect();
    let in_front = window_list::active_window();
    let front = windows.iter().map(|&w| w == in_front).collect();
    Some(Open {
        task,
        windows,
        thumbs,
        client_only,
        layout,
        titles,
        icons,
        front,
        glass,
        glass_at,
        slide: None,
        regroup: None,
        under: None,
        held: None,
        on_button: true,
        on_previews: false,
        tracking: false,
        fade_at: Instant::now(),
        fading_out: false,
        alpha: 255,
    })
}

/// Takes the previews away at once (a press on the bar, a window brought forward from them), and
/// any peek (`peek.rs`) with them.
pub fn close() {
    crate::peek::end();
    let (hwnd, open) = STATE.with(|s| {
        let mut s = s.borrow_mut();
        s.pending = None;
        // Hidden below: nothing is on the screen to hit any more.
        s.presented = None;
        (s.hwnd, s.open.take())
    });
    if hwnd.is_null() {
        return;
    }
    // SAFETY: our own window and its timers.
    unsafe {
        KillTimer(hwnd, SHOW);
        KillTimer(hwnd, HIDE);
        crate::frame::stop(hwnd, FADE);
        KillTimer(hwnd, SWITCH);
        crate::frame::stop(hwnd, SLIDE);
        if let Some(o) = open {
            unregister(&o.thumbs);
            if let Some(slide) = &o.slide {
                unregister(&slide.thumbs);
            }
            if o.held.is_some() {
                ReleaseCapture();
            }
            ShowWindow(hwnd, SW_HIDE);
        }
    }
}

fn unregister(thumbs: &[isize]) {
    for &t in thumbs.iter().filter(|&&t| t != 0) {
        // SAFETY: a thumbnail of ours.
        unsafe { DwmUnregisterThumbnail(t) };
    }
}

/// Paints the previews at their share now, and lays each window's thumbnail over its place.
fn paint(hwnd: HWND) {
    let Some((window, over_black, coverage, alpha, shown_now)) = STATE.with(|s| {
        let s = s.borrow();
        let o = s.open.as_ref()?;
        let shown: Vec<Shown> = (0..o.windows.len())
            .map(|i| Shown { title: &o.titles[i], icon: o.icons[i].as_ref(), front: o.front[i] })
            .collect();
        let (now, _) = o.now();
        let (w, h) = (now.window.w, now.window.h);
        let pointer = if o.slide.is_some() { Pointer::default() } else { o.pointer() };
        // The glass behind the frame where it stands now (inside what was read: `prepare`).
        let at = Rect::new(now.window.x + now.frame.x - o.glass_at.x, now.window.y + now.frame.y - o.glass_at.y, now.frame.w, now.frame.h);
        let mut glass = Framebuffer::new(now.frame.w, now.frame.h, 0);
        let (x0, y0) = (at.x.max(0), at.y.max(0));
        let part = Rect::new(x0, y0, at.right().min(o.glass.width) - x0, at.bottom().min(o.glass.height) - y0);
        glass.blit_part(&o.glass, part, x0 - at.x, y0 - at.y);
        let draw = |fb: &mut Framebuffer| preview::paint(fb, &now, &glass, &shown, pointer);
        let coverage = crate::layered::coverage_of(w, h, draw);
        let mut over_black = Framebuffer::new(w, h, 0xFF00_0000);
        draw(&mut over_black);
        let shown_now = preview::Presented { layout: now.clone(), windows: o.windows.iter().map(|&w| w as isize).collect(), close_drawn: o.slide.is_none() };
        Some((now.window, over_black, coverage, o.alpha, shown_now))
    }) else {
        return;
    };
    crate::layered::present_faded(hwnd, window, &over_black, &coverage, alpha);
    // Noted once presented: the mouse goes by what the screen shows (fifth round, item 6).
    STATE.with(|s| s.borrow_mut().presented = Some(shown_now));
    thumbnails(alpha);
}

/// The window whose entry the screen shows at (x, y) of the previews, and whether on its close
/// button as drawn (`Presented::hit`), from the last frame presented.
fn hit(s: &State, x: i32, y: i32) -> Option<(HWND, bool)> {
    s.presented.as_ref()?.hit(x, y).map(|(w, on_close)| (w as HWND, on_close))
}

/// Lays each thumbnail over its place at the share `alpha`.
fn thumbnails(alpha: u8) {
    STATE.with(|s| {
        let s = s.borrow();
        let Some(o) = s.open.as_ref() else { return };
        let (now, slid) = o.now();
        let share = |of: f32| (f32::from(alpha) * of).round() as u8;
        let new = now.entries.iter().map(|e| e.picture);
        lay(&o.thumbs, new, &o.client_only, share(slid));
        if let Some(slide) = &o.slide {
            lay(&slide.thumbs, preview::pictures_in(&slide.from, &now).into_iter(), &slide.client_only, share(1.0 - slid));
        }
    });
}

/// Lays thumbnails `thumbs` over `places` (the window's pixels) at the share `alpha`.
fn lay(thumbs: &[isize], places: impl Iterator<Item = Rect>, client_only: &[bool], alpha: u8) {
    for ((&t, p), &client_only) in thumbs.iter().zip(places).zip(client_only) {
        if t == 0 {
            continue;
        }
        let props = DWM_THUMBNAIL_PROPERTIES {
            dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE | DWM_TNP_OPACITY | DWM_TNP_SOURCECLIENTAREAONLY,
            rcDestination: RECT { left: p.x, top: p.y, right: p.right(), bottom: p.bottom() },
            opacity: alpha,
            fVisible: 1,
            fSourceClientAreaOnly: i32::from(client_only),
            ..Default::default()
        };
        // SAFETY: a thumbnail of ours and its properties.
        unsafe { DwmUpdateThumbnailProperties(t, &props) };
    }
}

/// The whole window and its thumbnails at the share `alpha`, moved where the fade puts it (the
/// picture kept: a repaint each step costs frames).
fn set_alpha(hwnd: HWND, alpha: u8) {
    if let Some(at) = STATE.with(|s| s.borrow().open.as_ref().map(|o| o.now().0.window)) {
        // SAFETY: our own window, moved without taking the focus.
        unsafe { SetWindowPos(hwnd, null_mut(), at.x, at.y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) };
    }
    crate::layered::fade(hwnd, alpha);
    thumbnails(alpha);
}

/// One step of a fade; the end of a fade out takes the previews away.
fn fade_step(hwnd: HWND) {
    let step = STATE.with(|s| {
        let mut s = s.borrow_mut();
        let o = s.open.as_mut()?;
        let ms = o.fade_at.elapsed().as_millis().min(10_000) as u32;
        let alpha = if o.fading_out { preview::fade_out(ms) } else { preview::fade_in(ms) };
        o.alpha = alpha;
        Some((alpha, if o.fading_out { alpha == 0 } else { alpha == 255 }, o.fading_out, o.slide.is_some() || o.regroup.is_some()))
    });
    let Some((alpha, done, out, moving)) = step else {
        crate::frame::stop(hwnd, FADE);
        return;
    };
    if done && out {
        close();
        return;
    }
    // While they slide or regroup, the slide's timer paints them.
    if !moving {
        set_alpha(hwnd, alpha);
    }
    if done {
        crate::frame::stop(hwnd, FADE);
    }
}

impl Open {
    /// The previews where they stand now (on their way from another button's while they slide),
    /// and how far they slid (1: not sliding).
    fn now(&self) -> (Layout, f32) {
        let (mut l, p) = match (&self.slide, &self.regroup) {
            (Some(s), _) => {
                let p = preview::slid(s.at.elapsed().as_secs_f32() * 1000.0);
                (preview::between(&s.from, &self.layout, p), p)
            }
            (None, Some((from, was, at))) => {
                (preview::regroup(from, &self.layout, was, preview::regrouped(at.elapsed().as_secs_f32() * 1000.0)), 1.0)
            }
            (None, None) => (self.layout.clone(), 1.0),
        };
        // Below their place while they fade (rising in, sinking out).
        l.window.y += preview::sunk(l.geo.dpi, self.alpha);
        (l, p)
    }

    /// The pointer as the previews show it: the entry it is on (while the button is held, the one
    /// it went down on, pressed while the pointer is still on that part).
    fn pointer(&self) -> Pointer {
        let held = self.held.and_then(|(w, on_close)| Some((self.windows.iter().position(|&x| x == w)?, on_close)));
        match held {
            Some((entry, on_close)) => Pointer { entry: Some(entry), on_close, down: self.under == held },
            None => Pointer { entry: self.under.map(|u| u.0), on_close: self.under.is_some_and(|u| u.1), down: false },
        }
    }

    /// `hit`'s window as this row's entry (None: not one of the windows shown now).
    fn entry_of(&self, hit: Option<(HWND, bool)>) -> Option<(usize, bool)> {
        let (w, on_close) = hit?;
        Some((self.windows.iter().position(|&x| x == w)?, on_close))
    }
}

/// The pointer is at (x, y) on the previews (None: it left them).
fn pointer_at(hwnd: HWND, at: Option<(i32, i32)>) {
    let changed = STATE.with(|s| {
        let mut s = s.borrow_mut();
        let seen = at.and_then(|(x, y)| hit(&s, x, y));
        let o = s.open.as_mut()?;
        o.on_previews = at.is_some();
        let before = o.pointer();
        o.under = o.entry_of(seen);
        // Not while they slide: the entries move under the pointer.
        let window = o.under.filter(|_| o.slide.is_none()).map(|u| o.windows[u.0]);
        Some((o.pointer() != before, window))
    });
    let Some((changed, window)) = changed else { return };
    match window {
        Some(w) => crate::peek::rest(crate::peek::Target::Window(w)),
        None => crate::peek::leave(false),
    }
    if changed {
        paint(hwnd);
    }
}

/// The left button went down (true) or up on the previews at (x, y): each event finds the window
/// whose entry the screen shows under it, from the last frame PRESENTED (`hit`; an outside review
/// of 2026-12-12, finding 25, and its fifth round, item 6: the layout worked out from the clock, or
/// a new row taken before its first frame, could differ from what was on the screen); the press
/// keeps the window itself, and the release acts on it only when the same window's same part is
/// under the pointer.
fn button(hwnd: HWND, down: bool, x: i32, y: i32) {
    let act = STATE.with(|s| {
        let mut s = s.borrow_mut();
        let seen = hit(&s, x, y);
        let o = s.open.as_mut()?;
        o.under = o.entry_of(seen);
        if down {
            o.held = seen;
            return None;
        }
        let held = o.held.take()?;
        // A window gone meanwhile (closed since the frame showed it) is not acted on.
        (seen == Some(held) && o.windows.contains(&held.0)).then_some(held)
    });
    // SAFETY: our own window's capture.
    unsafe {
        if down {
            SetCapture(hwnd);
        } else {
            ReleaseCapture();
        }
    }
    match act {
        // The close button: the window is asked to close; once it went, the bar's refresh takes
        // its entry away (`windows_changed`).
        Some((w, true)) => {
            window_list::window_command(w, WindowCommand::Close);
            paint(hwnd);
        }
        Some((w, false)) => {
            close();
            window_list::activate(w);
        }
        None => paint(hwnd),
    }
}

/// The bar's windows changed: if a window of the shown button closed or opened, the previews take
/// its windows, closing up or opening out (`preview::regroup`); the last gone, they go at once.
pub fn windows_changed() {
    crate::peek::check();
    let Some(shown) = STATE.with(|s| s.borrow().open.as_ref().map(|o| o.windows.clone())) else { return };
    let task = with_app(|app| app.groups.iter().position(|g| g.windows.iter().any(|&id| shown.contains(&(id as HWND))))).flatten();
    let Some(task) = task else { return close() };
    let windows = group_windows(task);
    if windows == shown {
        STATE.with(|s| {
            if let Some(o) = s.borrow_mut().open.as_mut() {
                o.task = task;
            }
        });
        return;
    }
    let hwnd = window();
    let Some(mut old) = STATE.with(|s| s.borrow_mut().open.take()) else { return };
    let from = old.now().0;
    let from = Layout { window: Rect { y: from.window.y - preview::sunk(from.geo.dpi, old.alpha), ..from.window }, ..from };
    let was = windows.iter().map(|w| old.windows.iter().position(|o| o == w)).collect();
    unregister(&old.thumbs);
    if let Some(slide) = old.slide.take() {
        unregister(&slide.thumbs);
    }
    if old.held.is_some() {
        // SAFETY: our own window's capture.
        unsafe { ReleaseCapture() };
    }
    let Some(mut o) = prepare(hwnd, task, windows) else {
        // SAFETY: our own window.
        unsafe { ShowWindow(hwnd, SW_HIDE) };
        return close();
    };
    o.alpha = old.alpha;
    o.fading_out = old.fading_out;
    o.fade_at = old.fade_at;
    o.on_button = old.on_button;
    o.on_previews = old.on_previews;
    o.tracking = old.tracking;
    o.regroup = Some((from, was, Instant::now()));
    STATE.with(|s| s.borrow_mut().open = Some(o));
    paint(hwnd);
    crate::frame::start(hwnd, SLIDE);
}

/// The previews' window procedure.
pub unsafe extern "system" fn preview_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
        WM_GLASS => {
            glass_arrived(hwnd);
            return 0;
        }
        WM_TIMER if wparam == SHOW => {
            // SAFETY: our own window's timer.
            unsafe { KillTimer(hwnd, SHOW) };
            let rested = STATE.with(|s| s.borrow().pending);
            if let Some(t) = rested.filter(|&t| crate::bar::resting_task() == Some(t)) {
                show(t);
            }
            return 0;
        }
        WM_TIMER if wparam == HIDE => {
            // SAFETY: our own window's timers.
            unsafe {
                KillTimer(hwnd, HIDE);
                crate::frame::start(hwnd, FADE);
            }
            STATE.with(|s| {
                if let Some(o) = s.borrow_mut().open.as_mut() {
                    o.fading_out = true;
                    o.fade_at = Instant::now();
                }
            });
            return 0;
        }
        WM_TIMER if wparam == FADE => {
            fade_step(hwnd);
            return 0;
        }
        WM_TIMER if wparam == SWITCH => {
            // SAFETY: our own window's timer.
            unsafe { KillTimer(hwnd, SWITCH) };
            let rested = STATE.with(|s| s.borrow().pending);
            if let Some(t) = rested.filter(|&t| crate::bar::resting_task() == Some(t)) {
                slide_to(t);
            }
            return 0;
        }
        WM_TIMER if wparam == SLIDE => {
            let ended = STATE.with(|s| {
                let mut s = s.borrow_mut();
                let o = s.open.as_mut()?;
                if o.slide.is_none() {
                    let over = o.regroup.as_ref().is_none_or(|r| r.2.elapsed().as_secs_f32() * 1000.0 >= preview::REGROUP_MS);
                    if over {
                        o.regroup = None;
                    }
                    // Over: no slide to end, and the timer goes (as when nothing shows).
                    return if over { None } else { Some(None) };
                }
                let over = o.slide.as_ref().is_some_and(|sl| sl.at.elapsed().as_secs_f32() * 1000.0 >= preview::SLIDE_MS);
                Some(if over { o.slide.take() } else { None })
            });
            match ended {
                Some(Some(old)) => {
                    unregister(&old.thumbs);
                    crate::frame::stop(hwnd, SLIDE);
                }
                Some(None) => {}
                None => crate::frame::stop(hwnd, SLIDE),
            }
            paint(hwnd);
            return 0;
        }
        WM_MOUSEMOVE => {
            let tracking = STATE.with(|s| s.borrow_mut().open.as_mut().map(|o| std::mem::replace(&mut o.tracking, true)));
            if tracking == Some(false) {
                let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                // SAFETY: a valid request on our own window.
                unsafe { TrackMouseEvent(&mut t) };
            }
            stay(hwnd);
            let (x, y) = point(lparam);
            pointer_at(hwnd, Some((x, y)));
            return 0;
        }
        WM_MOUSELEAVE => {
            let on_button = STATE.with(|s| {
                let mut s = s.borrow_mut();
                let o = s.open.as_mut()?;
                o.tracking = false;
                Some(o.on_button)
            });
            pointer_at(hwnd, None);
            if on_button == Some(false) {
                // SAFETY: our own window's timer.
                unsafe { SetTimer(hwnd, HIDE, preview::HIDE_AFTER_MS, None) };
            }
            return 0;
        }
        WM_LBUTTONDOWN => {
            let (x, y) = point(lparam);
            button(hwnd, true, x, y);
            return 0;
        }
        WM_LBUTTONUP => {
            let (x, y) = point(lparam);
            button(hwnd, false, x, y);
            return 0;
        }
        WM_CAPTURECHANGED => {
            STATE.with(|s| {
                if let Some(o) = s.borrow_mut().open.as_mut() {
                    o.held = None;
                }
            });
        }
        _ => {}
    }
    // SAFETY: default handling.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}
