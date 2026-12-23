//! Windows 7's volume flyout (`bevel_core::seven::volume`), which a click on the speaker opens under
//! the 7 style instead of the classic volume control: the default device's volume and mute, its
//! meter while it plays, its picture (a click opens Windows' Sound window on Playback) and
//! "Mixer" (Windows' volume mixer). It works as the classic control does (volume_popup.rs, which
//! hands its openings and closings here under the 7 style): it takes the keyboard focus, the slider's
//! keys, the wheel, a held click beside the thumb repeating, changes made elsewhere followed; it
//! closes when anything else is pressed. Under Aero it wears DWM's frame and shadow over the glass
//! behind it, as the box of hidden icons (tray_box.rs), whose machinery it follows.
//!
//! Not shown (shortcut: Windows 7's tooltips over the picture and the mute button, the focus
//! rectangle after Tab, the sound Windows 7 played when the volume was let go; upgrade if they are
//! wanted).

use std::cell::RefCell;
use std::ptr::{null, null_mut};
use std::sync::atomic::Ordering;
use std::time::Instant;

use bevel_core::fb::{Framebuffer, Rect};
use bevel_core::paint::PointerPart;
use bevel_core::scale::Scale;
use bevel_core::seven::volume::{self, Part, State, VolumeLayout};
use bevel_core::seven::{Dpi, flyout, overflow};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{BeginPaint, EndPaint, InvalidateRect, PAINTSTRUCT, ScreenToClient};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::WM_MOUSELEAVE;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VK_DOWN, VK_END, VK_ESCAPE, VK_HOME, VK_LEFT, VK_NEXT,
    VK_PRIOR, VK_RETURN, VK_RIGHT, VK_UP,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetCursorPos, GetForegroundWindow, IsWindow, KillTimer, PostMessageW, SW_SHOW,
    SetForegroundWindow, SetTimer, ShowWindow, WA_INACTIVE, WM_ACTIVATE, WM_CAPTURECHANGED, WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONDOWN,
    WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_PAINT, WM_RBUTTONDOWN, WM_TIMER, WS_EX_LAYERED, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_POPUP,
};

use crate::bar::{BAR_HWND, WM_VOLUME_CHANGED, with_app};
use crate::log::log_win32;
use crate::util::{blit, point, take_focus, wide};
use crate::{audio, volume_popup};

pub const SEVEN_VOLUME_CLASS: &str = "Bevel95SevenVolume";

/// Timers: the meter and changes made elsewhere; the buttons' fades; a held click beside the thumb.
const POLL: usize = 1;
const POLL_MS: u32 = 30;
const GLOW: usize = 2;
const REPEAT: usize = 3;
const REPEAT_FIRST_MS: u32 = 400;
const REPEAT_MS: u32 = 100;
/// An arrow key (and a third of a wheel notch) and a page: Windows 7's slider's 1% and 20%.
const LINE: f32 = 0.01;
const PAGE: f32 = 0.2;
/// The buttons' boxes, as the bar's notification icons' (`seven_bar::tray_boxes`).
const DEVICE: PointerPart = PointerPart::TrayIcon(0);
const MUTE: PointerPart = PointerPart::TrayIcon(1);

struct Open {
    hwnd: HWND,
    volume: audio::Volume,
    meter: Option<audio::Meter>,
    layout: VolumeLayout,
    /// How much the flyout's picture is enlarged (as the box of hidden icons').
    factor: Scale,
    /// The window on the screen (under Aero the shadow is round it).
    rect: Rect,
    aero: Option<Aero>,
    previous: HWND,
    shown: State,
    /// The part under the pointer, whether WM_MOUSELEAVE is armed, the part the left button went
    /// down on, where on the thumb it took hold (rows from its top).
    hover: Option<Part>,
    tracking: bool,
    pressed: Option<Part>,
    grab: Option<i32>,
    glow: Vec<(PointerPart, f32, i32)>,
    glow_at: Instant,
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

/// Opens the flyout over the speaker under the 7 style (returns false otherwise: the classic
/// control opens instead).
pub fn open(owner: HWND) -> bool {
    let Some((dpi, factor, centre, bar_top, screen)) = crate::bar::seven_flyout_anchor(true) else {
        return false;
    };
    close(false);
    let Some(volume) = audio::Volume::open() else {
        return true;
    };
    let aero = crate::bar::tray_aero_now();
    let (layout, rect, aero) = laid_out(dpi, factor, centre, bar_top, screen, aero);
    let at = if aero.is_some() { crate::layered::shadowed(rect, factor) } else { rect };
    let class = wide(SEVEN_VOLUME_CLASS);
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
        log_win32("CreateWindowExW(Windows 7 volume)");
        return true;
    }
    if aero.is_some() {
        crate::glass::leave_out(hwnd);
    }
    let meter = audio::Meter::open();
    let shown = State { level: volume.level(), muted: volume.muted(), peak: meter.as_ref().map_or(0.0, audio::Meter::peak), ..State::default() };
    OPEN.with(|cell| {
        *cell.borrow_mut() = Some(Open {
            hwnd,
            volume,
            meter,
            layout,
            factor,
            rect,
            aero,
            previous,
            shown,
            hover: None,
            tracking: false,
            pressed: None,
            grab: None,
            glow: Vec::new(),
            glow_at: Instant::now(),
        })
    });
    repaint(hwnd);
    // SAFETY: our own window.
    unsafe {
        ShowWindow(hwnd, SW_SHOW);
        take_focus(hwnd);
        SetTimer(hwnd, POLL, POLL_MS, None);
    }
    crate::monitor_lines::raise();
    true
}

/// The flyout's layout and window (screen pixels): with `aero`, DWM's frame and the glass behind
/// it; else, or when the screen cannot be read, the Basic flyout.
fn laid_out(dpi: Dpi, factor: Scale, centre: i32, bar_top: i32, screen: Rect, aero: bool) -> (VolumeLayout, Rect, Option<Aero>) {
    let placed = |l: &VolumeLayout, bottom: i32| {
        let (w, h) = (factor.len(l.width), factor.len(l.height));
        let (x, y) = overflow::place(centre, bottom, w, h, screen);
        Rect::new(x, y, w, h)
    };
    if aero {
        // (above size 2 the frame, its gap and its glass at the flyout's 1x pixels, enlarged with
        // it: `present`)
        let layout = volume::layout(dpi, flyout::border(dpi));
        let rect = placed(&layout, bar_top - factor.len(overflow::aero_gap(dpi)));
        let glass = with_app(|app| (app.monitor, app.seven_color, app.seven_transparency)).and_then(|(monitor, color, clear)| {
            crate::glass::bare_glass_at(BAR_HWND.load(Ordering::SeqCst) as HWND, rect, &monitor, color, clear, factor)
        });
        if let Some((glass, read)) = glass {
            return (layout, rect, Some(Aero { glass, read, monitor: screen }));
        }
    }
    let layout = volume::layout(dpi, 1);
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
        volume::part_at(&o.layout, o.shown.level, x, y)
    })
    .flatten()
}

/// The flyout shows its change, and the bar's speaker too.
fn refresh(hwnd: HWND) {
    repaint(hwnd);
    // SAFETY: only posts to our own bar.
    unsafe { PostMessageW(BAR_HWND.load(Ordering::SeqCst) as HWND, WM_VOLUME_CHANGED, 0, 0) };
}

fn set_level(hwnd: HWND, level: f32) {
    let changed = with_open(|o| {
        let level = level.clamp(0.0, 1.0);
        let changed = (o.shown.level - level).abs() > f32::EPSILON;
        if changed {
            o.volume.set_level(level);
            o.shown.level = level;
        }
        changed
    });
    if changed == Some(true) {
        refresh(hwnd);
    }
}

fn step(hwnd: HWND, by: f32) {
    if let Some(level) = with_open(|o| o.shown.level) {
        // From the step the slider stands on (the volume may lie between two).
        set_level(hwnd, ((level * 100.0).round() + by * 100.0) / 100.0);
        crate::bar::ding_volume();
    }
}

fn toggle_mute(hwnd: HWND) {
    with_open(|o| {
        o.shown.muted = !o.shown.muted;
        o.volume.set_muted(o.shown.muted);
    });
    refresh(hwnd);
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
    with_open(|o| {
        o.pressed = Some(part);
        if part == Part::Thumb {
            let (_, ly) = in_layout(o, x, y);
            o.grab = Some(ly - volume::thumb_at(&o.layout, o.shown.level).y);
        }
    });
    match part {
        Part::Above => step(hwnd, PAGE),
        Part::Below => step(hwnd, -PAGE),
        _ => {}
    }
    // SAFETY: our own window: the pointer is followed until the button comes up.
    unsafe {
        SetCapture(hwnd);
        if matches!(part, Part::Above | Part::Below) {
            SetTimer(hwnd, REPEAT, REPEAT_FIRST_MS, None);
        }
    }
    repaint(hwnd);
}

fn mouse_move(hwnd: HWND, x: i32, y: i32) {
    let arm = with_open(|o| !std::mem::replace(&mut o.tracking, true)).unwrap_or(false);
    if arm {
        let mut track = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
        // SAFETY: a correctly sized struct for our own window.
        unsafe { TrackMouseEvent(&mut track) };
    }
    if let Some(Some((grab, top))) = with_open(|o| o.grab.map(|g| (g, in_layout(o, x, y).1))) {
        let level = with_open(|o| volume::level_at(&o.layout, top - grab)).unwrap_or(0.0);
        set_level(hwnd, level);
        return;
    }
    let part = part_at(x, y);
    if with_open(|o| std::mem::replace(&mut o.hover, part) != part).unwrap_or(false) {
        glow_step(hwnd, true);
    }
}

fn mouse_up(hwnd: HWND, x: i32, y: i32) {
    let Some(pressed) = with_open(|o| {
        o.grab = None;
        o.pressed.take()
    }) else {
        return;
    };
    // SAFETY: our own window and timer.
    unsafe {
        KillTimer(hwnd, REPEAT);
        ReleaseCapture();
    }
    let over = part_at(x, y);
    match pressed {
        Some(Part::Mute) if over == Some(Part::Mute) => toggle_mute(hwnd),
        Some(Part::Device) if over == Some(Part::Device) => {
            close(false);
            volume_popup::open_sound_page(0);
        }
        Some(Part::Mixer) if over == Some(Part::Mixer) => {
            close(false);
            volume_popup::open_mixer();
        }
        _ => {
            repaint(hwnd);
            crate::bar::ding_volume();
        }
    }
}

/// A held click beside the thumb repeats while the thumb has not reached the pointer.
fn repeat(hwnd: HWND) {
    // SAFETY: our own window's timer, set again at the faster rate.
    unsafe { SetTimer(hwnd, REPEAT, REPEAT_MS, None) };
    let mut at = POINT::default();
    // SAFETY: valid out-pointers; converts to our window's coordinates.
    unsafe {
        GetCursorPos(&mut at);
        ScreenToClient(hwnd, &mut at);
    }
    let held = with_open(|o| o.pressed).flatten();
    if matches!(held, Some(Part::Above | Part::Below)) && part_at(at.x, at.y) == held {
        step(hwnd, if held == Some(Part::Above) { PAGE } else { -PAGE });
    }
}

/// The slider's keys: Up and Left louder, Down and Right softer, Page Up and Down a page, Home the
/// loudest, End silent; Esc and Enter close.
fn key(hwnd: HWND, vk: u16) {
    match vk {
        VK_UP | VK_LEFT => step(hwnd, LINE),
        VK_DOWN | VK_RIGHT => step(hwnd, -LINE),
        VK_PRIOR => step(hwnd, PAGE),
        VK_NEXT => step(hwnd, -PAGE),
        VK_HOME => set_level(hwnd, 1.0),
        VK_END => set_level(hwnd, 0.0),
        VK_ESCAPE | VK_RETURN => {
            close(true);
        }
        _ => {}
    }
}

/// The meter, and volume changes made elsewhere (not while the thumb is held). If Windows refused it
/// the focus, the flyout closes once another window comes to the front.
fn poll(hwnd: HWND) {
    // SAFETY: a plain query.
    let front = unsafe { GetForegroundWindow() };
    if with_open(|o| front != o.hwnd && front != o.previous).unwrap_or(false) {
        close(false);
        return;
    }
    let changed = with_open(|o| {
        let before = o.shown;
        if o.grab.is_none() {
            o.shown.level = o.volume.level();
            o.shown.muted = o.volume.muted();
        }
        o.shown.peak = o.meter.as_ref().map_or(0.0, audio::Meter::peak);
        let rows = |s: &State| (volume::thumb_at(&o.layout, s.level), s.muted, (s.peak * 1000.0) as i32);
        (rows(&before) != rows(&o.shown), before.level != o.shown.level || before.muted != o.shown.muted)
    });
    match changed {
        Some((true, true)) => refresh(hwnd),
        Some((true, false)) => repaint(hwnd),
        _ => {}
    }
}

/// The boxes' part under the pointer.
fn box_part(o: &Open) -> Option<PointerPart> {
    match o.hover {
        Some(Part::Device) => Some(DEVICE),
        Some(Part::Mute) => Some(MUTE),
        _ => None,
    }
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

/// What the face shows now: the boxes in their states (pressed while the button is held with the
/// pointer on it), the thumb hot under the pointer or held, "Mixer" underlined under the pointer.
fn state(o: &Open) -> State {
    let held = o.pressed.filter(|&p| o.hover == Some(p));
    let down = matches!(held, Some(Part::Device | Part::Mute));
    let boxes = bevel_core::seven_bar::tray_boxes(2, box_part(o), down, &o.glow);
    State {
        device: boxes[0],
        mute: boxes[1],
        thumb_hot: o.grab.is_some() || o.hover == Some(Part::Thumb),
        mixer_hot: o.hover == Some(Part::Mixer),
        ..o.shown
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
            volume::paint_aero(fb, &o.layout, &a.glass, on_screen, (f.old_cover(a.monitor.w), f.old_cover(a.monitor.h)), &s);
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
        volume::paint(&mut fb, &o.layout, &state(o));
        let big = o.factor.enlarge(&fb);
        blit(hdc, &big, big.width);
    });
    // SAFETY: see above.
    unsafe { EndPaint(hwnd, &ps) };
}

pub unsafe extern "system" fn seven_volume_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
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
        // A right-click in the shadow closes it, as a press anywhere else.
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
            with_open(|o| {
                o.grab = None;
                o.pressed = None;
            });
            return 0;
        }
        WM_MOUSEWHEEL => {
            let notches = f32::from((wparam >> 16) as u16 as i16) / 120.0;
            step(hwnd, notches * 3.0 * LINE);
            return 0;
        }
        WM_TIMER if wparam == POLL => {
            poll(hwnd);
            return 0;
        }
        WM_TIMER if wparam == GLOW => {
            glow_step(hwnd, false);
            return 0;
        }
        WM_TIMER if wparam == REPEAT => {
            repeat(hwnd);
            return 0;
        }
        WM_KEYDOWN => {
            key(hwnd, wparam as u16);
            return 0;
        }
        // Another window got the focus (a press elsewhere): close, without taking it back.
        WM_ACTIVATE if (wparam & 0xFFFF) as u32 == WA_INACTIVE => {
            close(false);
            return 0;
        }
        _ => {}
    }
    // SAFETY: default handling for everything else.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}
