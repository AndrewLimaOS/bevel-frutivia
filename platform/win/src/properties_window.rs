//! The two property sheets: Taskbar Properties ("Taskbar and Start Menu Properties" in Windows
//! 2000), with Windows' own pages, and Bevel95 Settings, with everything that is Bevel95's own.
//! `bevel_core::properties` draws both and handles their keys and mouse (`PropertiesWindow`, a
//! window of the control kit); this module opens them and carries out OK, Apply and the pages'
//! buttons. Applying is the bar's job (`bar::apply_properties`).
//!
//! Both can be open at once, so each puts only its own settings into effect
//! (`Sheet::merge`), and both follow the bar when its look or size changes (`look_changed`).

use std::cell::Cell;
use std::ptr::null;
use std::sync::{Mutex, MutexGuard};
use std::time::Instant;

use bevel_core::aero_controls::Glass;
use bevel_core::fb::{Framebuffer, Rect};
use bevel_core::programs::{self, RowKind, Shown};
use bevel_core::seven::glass::Colorization;
use bevel_core::properties::{Page, Part, Properties, PropertiesWindow, Sheet, Values};
use windows_sys::Win32::UI::Shell::{SHARD_PIDL, SHAddToRecentDocs};

use crate::bar::{self, with_app};
use crate::kit::{self, Hosted};
use crate::log::log;
use crate::util::take_focus;
use crate::window_list::launch;
use crate::{autostart, start_menu};

/// One of the two windows, while it is open (one of each at a time). They are two kinds for the
/// window host and one form: `OWN` false is Taskbar Properties, true is Bevel95 Settings.
pub struct SheetHost<const OWN: bool> {
    form: PropertiesWindow,
    /// How many ticks of `LIST_TIMER` a scroll bar button of the list of programs has been
    /// held down.
    held: u32,
    /// `ANIM_TIMER`'s ticks in a row with nothing to paint since the last other message, and
    /// whether the message just handled was one of its ticks.
    idle: Cell<u32>,
    ticked: Cell<bool>,
}

/// Taskbar Properties.
pub type PropertiesHost = SheetHost<false>;
/// Bevel95 Settings.
pub type SettingsHost = SheetHost<true>;

/// Bevel95 Settings' timer for its list of programs (the window host keeps 1 for the caret):
/// it reads the list once the Programs page is showing, and keeps a held scroll bar button
/// scrolling.
const LIST_TIMER: usize = 2;
const LIST_TICK_MS: u32 = 50;
/// A held scroll bar button scrolls on after this many ticks (a quarter of a second), then at
/// every tick.
const HOLD_TICKS: u32 = 5;
/// Under the 7 style: the frames of the controls' fades, at about a 60 Hz screen's pace, and only
/// then.
const ANIM_TIMER: usize = 3;
const ANIM_MS: u32 = 15;
/// Ticks `ANIM_TIMER` runs after any other message (the paint after a pointer's move may have
/// started a fade).
const ANIM_IDLE: u32 = 2;
/// The default button's pulse (2 seconds round), in slow steps that paint only the button.
const PULSE_TIMER: usize = 4;
const PULSE_MS: u32 = 100;
/// Posted, never set: a read of the glass behind the window came back, or a window moved.
const GLASS_TIMER: usize = 5;

/// Under Aero with Enable transparency, a sheet's live glass (`ask_glass`): the window it is for,
/// a read on the glass's thread under way and another asked meanwhile, what the last glass was
/// made from (the window's place, the colour, the screen round it), and the new glass to take.
/// What a glass was made from is only the screen under the frame's four strips (`strips`): a
/// change under the client, where no glass shows, reads nothing again. `run` counts the reads in
/// a row that found a change (a video playing behind the frame): after `RUN_MOST` the sheet waits
/// for the next window event (`screen_changed`), and reads come at most every `READ_GAP_MS`.
struct Reads {
    hwnd: usize,
    pending: bool,
    again: bool,
    from: Option<(Rect, Colorization, Vec<u32>, Rect)>,
    ready: Option<Glass>,
    run: u32,
}

const NO_READS: Reads = Reads { hwnd: 0, pending: false, again: false, from: None, ready: None, run: 0 };
/// Reads in a row that found a change before the sheet waits for a window event.
const RUN_MOST: u32 = 8;
/// The least time between two reads of a sheet's glass.
const READ_GAP_MS: u64 = 50;
/// Taskbar Properties' and Bevel95 Settings'.
static READS: [Mutex<Reads>; 2] = [const { Mutex::new(NO_READS) }; 2];

fn reads<const OWN: bool>() -> MutexGuard<'static, Reads> {
    READS[usize::from(OWN)].lock().unwrap_or_else(|e| e.into_inner())
}

impl<const OWN: bool> SheetHost<OWN> {
    const SHEET: Sheet = if OWN { Sheet::Bevel95 } else { Sheet::Taskbar };

    fn new(form: PropertiesWindow) -> Self {
        SheetHost { form, held: 0, idle: Cell::new(0), ticked: Cell::new(false) }
    }

    /// Windows 7's frame round the open sheet `hwnd`: its glass where the window is now, one colour
    /// (the screen behind is not read), at the form's 1x pixels; under Basic only its round corners
    /// show it.
    fn frame_glass(&mut self, hwnd: windows_sys::Win32::Foundation::HWND) {
        let Some(old) = &self.form.seven else { return };
        let active = old.active;
        let Some((monitor, color, aero, s)) = with_app(|app| (app.monitor, app.seven_color, sheet_aero(app), app.scale)) else {
            return;
        };
        let rect = window_rect(hwnd);
        let glass = Framebuffer::new(s.old(rect.w).max(1), s.old(rect.h).max(1), color.opaque());
        let at = (s.old(rect.x - monitor.left), s.old(rect.y - monitor.top));
        let screen = (s.old(monitor.right - monitor.left), s.old(monitor.bottom - monitor.top));
        // The frame keeps whether the window is in front (`set_active`) through a new glass.
        self.form.seven = Some(Glass { glass, at, screen, basic: !aero, active, era: old.era });
    }
}

impl<const OWN: bool> Hosted for SheetHost<OWN> {
    type F = PropertiesWindow;
    fn form(&self) -> &PropertiesWindow {
        &self.form
    }
    fn form_mut(&mut self) -> &mut PropertiesWindow {
        &mut self.form
    }
    fn activate(part: Part) {
        activate::<OWN>(part);
    }
    /// Windows 7's frame: the glass is read again where the window went.
    fn placement_changed(_hwnd: windows_sys::Win32::Foundation::HWND) {
        refresh_glass::<OWN>();
    }
    /// Opens as Windows 7's windows did under the 7 style (`window_anim`).
    fn created(hwnd: windows_sys::Win32::Foundation::HWND) {
        let (seven, aero) = kit::with::<Self, _>(|h| (h.form.seven.is_some(), h.form.seven.as_ref().is_some_and(|g| !g.basic))).unwrap_or_default();
        // The picture that grows in has its frame's glass already.
        refresh_glass::<OWN>();
        crate::window_anim::opened::<Self>(hwnd, seven, aero);
    }
    fn request_close() {
        close_one::<OWN>();
    }
    fn closing(&mut self, hwnd: windows_sys::Win32::Foundation::HWND) {
        crate::glass::let_in(hwnd);
        *reads::<OWN>() = NO_READS;
    }
    fn timers() -> &'static [(usize, u32)] {
        // Only Bevel95 Settings has the list of programs.
        if OWN {
            &[(LIST_TIMER, LIST_TICK_MS), (ANIM_TIMER, ANIM_MS), (PULSE_TIMER, PULSE_MS)]
        } else {
            &[(ANIM_TIMER, ANIM_MS), (PULSE_TIMER, PULSE_MS)]
        }
    }
    fn timer_needed(&self, id: usize) -> bool {
        let seven = self.form.seven.is_some();
        match id {
            ANIM_TIMER => {
                // Any other message may have changed what a control shows: a few ticks to see.
                if !self.ticked.replace(false) {
                    self.idle.set(0);
                }
                seven && (self.idle.get() < ANIM_IDLE || self.form.animating())
            }
            PULSE_TIMER => self.form.pulse_at().is_some(),
            _ => true,
        }
    }
    fn timer(&mut self, id: usize) -> bool {
        if id == ANIM_TIMER {
            self.ticked.set(true);
            let busy = self.form.animating();
            self.idle.set(if busy { 0 } else { self.idle.get() + 1 });
            return busy;
        }
        if id == GLASS_TIMER {
            let Some(hwnd) = kit::hwnd::<Self>() else { return false };
            let ready = reads::<OWN>().ready.take();
            // A new glass is read once more, until two reads agree (what is behind may still move).
            ask_glass::<OWN>(hwnd);
            return match (ready, &mut self.form.seven) {
                (Some(glass), Some(now)) => {
                    *now = Glass { active: now.active, era: now.era, ..glass };
                    true
                }
                _ => false,
            };
        }
        if id == PULSE_TIMER {
            // A pulse's step is not an event that may have changed a control: the fades' timer
            // is not woken by it (`timer_needed`).
            self.ticked.set(true);
            // Only the button is painted again (`PropertiesWindow::take_dirty`).
            self.form.pulse_due = self.form.pulse_at().is_some();
            return self.form.pulse_due;
        }
        let p = &mut self.form.props;
        if id != LIST_TIMER || p.current_page() != Page::Programs {
            return false;
        }
        if !p.programs.loaded {
            // The page is on the screen and says it is looking; now the programs are read.
            // Their pictures come from the Start menu's store of them (read ahead soon after
            // the bar starts); only before that is done does this take more than a moment.
            let started = Instant::now();
            let rows = start_menu::program_rows(p.era);
            let took = started.elapsed().as_millis();
            log(&format!("Bevel95 Settings: its list of programs has {} rows (read in {took} ms)", rows.len()));
            p.set_programs(rows);
            return true;
        }
        match p.pressed {
            Some(part @ (Part::ScrollUp | Part::ScrollDown)) => {
                self.held += 1;
                if self.held > HOLD_TICKS {
                    let before = p.programs.top;
                    p.scroll(if part == Part::ScrollUp { -1 } else { 1 });
                    return p.programs.top != before;
                }
            }
            _ => self.held = 0,
        }
        false
    }
}

/// The settings in effect (what a window starts out showing), and the look in use.
fn current_values() -> Option<(Values, bevel_core::theme::Era)> {
    let start_with_windows = autostart::is_on();
    // A portable copy's own desktop shortcuts (brief 128): read from its record, outside the app.
    let portable = crate::portable_links::portable_folder();
    let desktop_shortcuts = portable.as_deref().is_some_and(crate::portable_links::present);
    with_app(|app| {
        let values = Values {
            options: app.options,
            start: app.start_options,
            era: app.era,
            colors: app.colors,
            scale: app.scale,
            start_with_windows,
            clock_offset: app.clock_offset,
            desktop: app.desktop,
            programs: app.programs_shown,
            windows_key: app.windows_key,
            win_e_classic: app.win_e == bevel_core::config::WinE::Classic,
            group: app.group,
            quick_search_all: app.quick_search == bevel_core::config::QuickSearch::Everything,
            battery_percent: app.battery_percent,
            update_check: crate::update_check::enabled(),
            windows_display: app.windows_display_settings,
            seven_thick: app.seven_thick_lines,
            seven_aero: app.seven_aero,
            seven_color: app.seven_color,
            seven_transparency: app.seven_transparency,
            host_sounds: app.host_sounds,
            xp_upscaled: app.xp_upscaled,
            portable: portable.is_some(),
            desktop_shortcuts,
            // Windows' pointer settings read now (only read), for the box and its line.
            pointers: bevel_core::properties::PointerChoice {
                aside: crate::pointers::aside(),
                ..bevel_core::properties::PointerChoice::new(crate::pointers::setting(), crate::pointers::facts())
            },
            monitor_lines: app.monitor_lines,
            quick_launch: app.quick_launch_setting(),
            folder_tabs: app.folder_tabs.0,
            folder_tabs_close: app.folder_tabs.1,
            bar_style: app.bar_style,
        };
        (values, app.era)
    })
}

/// Opens Taskbar Properties (or brings it forward if it is already open).
pub fn open() {
    open_sheet::<false>();
}

/// Opens Taskbar Properties on `page` (or brings it forward and turns to that page).
pub fn open_on(page: Page) {
    let Some(index) = Sheet::Taskbar.pages().iter().position(|&p| p == page) else {
        return;
    };
    open_sheet::<false>();
    kit::update::<SheetHost<false>>(|h| h.form.props.show_page(index));
}

/// Opens Bevel95 Settings (or brings it forward if it is already open).
pub fn open_settings() {
    open_sheet::<true>();
}

/// Opens Bevel95 Settings on `page` (or brings it forward and turns to that page).
pub fn open_settings_on(page: Page) {
    let Some(index) = Sheet::Bevel95.pages().iter().position(|&p| p == page) else {
        return;
    };
    open_sheet::<true>();
    kit::update::<SettingsHost>(|h| h.form.props.show_page(index));
}

fn open_sheet<const OWN: bool>() {
    // While the welcome is open it alone decides the settings (W4): it comes forward instead.
    if crate::welcome_window::in_the_way() {
        return;
    }
    if let Some(hwnd) = kit::hwnd::<SheetHost<OWN>>() {
        take_focus(hwnd);
        return;
    }
    let Some((values, era)) = current_values() else {
        return;
    };
    let sheet = SheetHost::<OWN>::SHEET;
    let mut props = Properties::new(sheet, era, values);
    props.set_iso_ready(&crate::iso_setup::ready_eras());
    if sheet == Sheet::Taskbar {
        props.documents_empty = start_menu::recent_documents(era).is_empty();
    }
    let Some(mut form) = with_app(|app| PropertiesWindow::new(props, &app.fonts())) else {
        return;
    };
    form.seven = seven_frame();
    form.motion = std::cell::RefCell::new(bevel_core::aero_motion::Motion::started());
    if kit::open_sheet(SheetHost::<OWN>::new(form), place::<OWN>).is_some() {
        log(if OWN { "opened Bevel95 Settings" } else { "opened Taskbar Properties" });
        refresh_glass::<OWN>();
    }
}

/// Under the 7 style's Aero look the sheets wear Windows 7's look (`kit::sheet_look`) and its frame
/// (`aero_controls::frame`): its glass, one colour, made at the window's size by `refresh_glass`.
/// Windows 7 Basic keeps them as they were before Aero came: no frame, Windows' own animation.
/// Aero is on as the bar has it (`App::aero_glass`, at every size: the sheets are enlarged by the
/// size in force and their glass made at their 1x pixels, `made_glass`, as at sizes 1.25 to 2).
fn seven_frame() -> Option<Glass> {
    with_app(|app| {
        // Vista's Aero too (Athrio, 2026-12-22): its sheet wears
        // Vista's glass frame, not the code-drawn classic caption.
        let era = match app.bar_style {
            bevel_core::theme::BarStyle::Seven if app.aero_glass() => bevel_core::aero_frame::Era::Seven,
            bevel_core::theme::BarStyle::Vista if app.seven_aero => bevel_core::aero_frame::Era::Vista,
            _ => return None,
        };
        Some(Glass { glass: Framebuffer::new(1, 1, app.seven_color.opaque()), at: (0, 0), screen: (1, 1), basic: false, active: true, era })
    })
    .flatten()
}

/// Whether the sheets' Aero glass is on (7's Aero, or Vista's).
fn sheet_aero(app: &crate::bar::App) -> bool {
    app.aero_glass() || (app.bar_style == bevel_core::theme::BarStyle::Vista && app.seven_aero)
}

/// Where the window `hwnd` is on the screen.
fn window_rect(hwnd: windows_sys::Win32::Foundation::HWND) -> Rect {
    let mut r = windows_sys::Win32::Foundation::RECT::default();
    // SAFETY: our own window and a rectangle that lives through the call.
    unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetWindowRect(hwnd, &mut r) };
    Rect::new(r.left, r.top, r.right - r.left, r.bottom - r.top)
}

/// Windows 7's frame round an open sheet, where it is now: one colour (`SheetHost::frame_glass`),
/// and under Aero with Enable transparency the screen behind it read (`ask_glass`). A glass read
/// already stays until the new one is ready (no flash of one colour while the window is dragged).
fn refresh_glass<const OWN: bool>() {
    let Some(hwnd) = kit::hwnd::<SheetHost<OWN>>() else { return };
    let live = live_glass();
    let read = kit::with::<SheetHost<OWN>, _>(|h| h.form.seven.as_ref().is_some_and(|g| g.glass.width > 1)).unwrap_or(false);
    if !(live && read && reads::<OWN>().from.is_some()) {
        kit::update::<SheetHost<OWN>>(|h| h.frame_glass(hwnd));
    }
    // The window moved or opened: a new run of reads may start.
    reads::<OWN>().run = 0;
    ask_glass::<OWN>(hwnd);
}

/// Whether the sheets' glass shows the screen behind them: Aero with Enable transparency. Never
/// read otherwise.
fn live_glass() -> bool {
    with_app(|app| sheet_aero(app) && app.seven_transparency).unwrap_or(false)
}

/// Has the glass's thread read the screen behind the sheet `hwnd` (`glass::read_later`), never
/// waiting for it: one read at a time (asked again meanwhile, it reads once more after), and the
/// glass made again (only the frame's strips blurred) only when the screen, the window's place or
/// the colour changed; then the window is told (`GLASS_TIMER`) and asks once more. Called when the
/// window opens or moves, the look changes, or another window moves (`glass::follow`).
fn ask_glass<const OWN: bool>(hwnd: windows_sys::Win32::Foundation::HWND) {
    // As the bar's glass: nothing read while it may not be (a fullscreen program in front, the bar
    // hidden or auto-hidden).
    if !live_glass() || !crate::glass::reading_allowed() {
        return;
    }
    let Some((monitor, color, s)) = with_app(|app| (app.monitor, app.seven_color, app.scale)) else { return };
    {
        let mut r = reads::<OWN>();
        if r.hwnd != hwnd as usize {
            *r = Reads { hwnd: hwnd as usize, ..NO_READS };
        }
        // A run of changes (something moving behind the frame): no more reads until a window
        // event (`screen_changed`) or the window's own move starts a new run.
        if r.run >= RUN_MOST {
            return;
        }
        if r.pending {
            r.again = true;
            return;
        }
        r.pending = true;
    }
    // The window itself is not in what is read.
    crate::glass::leave_out(hwnd);
    crate::glass::follow(screen_changed);
    let rect = window_rect(hwnd);
    let bar = crate::bar::BAR_HWND.load(std::sync::atomic::Ordering::SeqCst) as windows_sys::Win32::Foundation::HWND;
    let h = hwnd as usize;
    crate::glass::read_later(bar, rect, &monitor, READ_GAP_MS, move |read| {
        // What the last glass was made from, taken out of the lock: the compare and the blur run
        // without it (the window's thread takes it too).
        let from = {
            let r = reads::<OWN>();
            if r.hwnd != h {
                // The sheet closed meanwhile.
                return;
            }
            r.from.as_ref().map(|(rr, c, sig, a)| (*rr, *c, sig.clone(), *a))
        };
        let made = read.and_then(|(fb, at)| {
            let sig = strips_signature(&fb, at, rect, s);
            let same = from.as_ref().is_some_and(|(rr, c, f, a)| (*rr, *c, *a) == (rect, color, at) && *f == sig);
            (!same).then(|| (made_glass(&fb, at, rect, &monitor, color, s), (rect, color, sig, at)))
        });
        let mut r = reads::<OWN>();
        if r.hwnd != h {
            return;
        }
        r.pending = false;
        let again = std::mem::take(&mut r.again);
        let changed = made.is_some();
        if let Some((glass, from)) = made {
            r.ready = Some(glass);
            r.from = Some(from);
            r.run += 1;
        } else {
            r.run = 0;
        }
        drop(r);
        // The window takes the new glass and asks again (`ask_glass` stops a long run of changes).
        if changed || again {
            // SAFETY: a plain post to the sheet, still open (its reads are cleared as it closes).
            unsafe { windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(h as _, windows_sys::Win32::UI::WindowsAndMessaging::WM_TIMER, GLASS_TIMER, 0) };
        }
    });
}

/// A window moved, showed, hid or came to the front (`glass::follow`): each open sheet reads its
/// glass again.
fn screen_changed() {
    // A new run of reads may start.
    reads::<false>().run = 0;
    reads::<true>().run = 0;
    for hwnd in [kit::hwnd::<SheetHost<false>>(), kit::hwnd::<SheetHost<true>>()].into_iter().flatten() {
        // SAFETY: a plain post to our own window.
        unsafe { windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(hwnd, windows_sys::Win32::UI::WindowsAndMessaging::WM_TIMER, GLASS_TIMER, 0) };
    }
}

/// The screen `fb` (read at `at`) that the frame's glass at `rect` is made from: the pixels within
/// the blur's reach of its four strips, nothing under the middle of the client. Two reads with the
/// same give the same glass.
fn strips_signature(fb: &Framebuffer, at: Rect, rect: Rect, s: bevel_core::scale::Scale) -> Vec<u32> {
    use bevel_core::aero_controls::{BORDER, TOP};
    use bevel_core::seven::glass::{REACH_X, REACH_Y};
    let (top, side) = (s.len(TOP) + 1, s.len(BORDER) + 1);
    // The part of the client no strip's blur reaches, in `fb`'s pixels.
    let inner = Rect::new(
        rect.x - at.x + side + REACH_X,
        rect.y - at.y + top + REACH_Y,
        rect.w - 2 * (side + REACH_X),
        rect.h - top - side - 2 * REACH_Y,
    );
    let mut out = Vec::with_capacity(fb.pixels.len());
    for y in 0..fb.height {
        for x in 0..fb.width {
            if inner.w <= 0 || inner.h <= 0 || !inner.contains(x, y) {
                out.push(fb.get(x, y));
            }
        }
    }
    out
}

/// The sheet's glass at `rect` (screen pixels) from the screen `fb` read at `at`, at the form's
/// 1x pixels (on the glass's thread). Only the frame's strips are blurred: the client covers the
/// rest (a quarter of the work of the whole window; a pixel more each way for the enlarged
/// form's rounding).
fn made_glass(fb: &Framebuffer, at: Rect, rect: Rect, monitor: &windows_sys::Win32::Foundation::RECT, color: Colorization, s: bevel_core::scale::Scale) -> Glass {
    use bevel_core::aero_controls::{BORDER, TOP};
    let mut big = Framebuffer::new(rect.w.max(1), rect.h.max(1), color.opaque());
    let (top, side) = (s.len(TOP) + 1, s.len(BORDER) + 1);
    let strips = [
        Rect::new(0, 0, rect.w, top),
        Rect::new(0, rect.h - side, rect.w, side),
        Rect::new(0, top, side, rect.h - top - side),
        // Started on a multiple of 4: the blur across goes by the column's phase.
        Rect::new((rect.w - side) & !3, top, rect.w - ((rect.w - side) & !3), rect.h - top - side),
    ];
    for r in strips.into_iter().filter(|r| r.w > 0 && r.h > 0) {
        let part = bevel_core::seven::glass::glass(fb, rect.x + r.x - at.x, rect.y + r.y - at.y, r.w, r.h, &color);
        big.blit(&part, r.x, r.y);
    }
    // The form is drawn at 1x and enlarged: a 1x pixel's glass is the screen's under its corner.
    let (w, h) = (s.old(rect.w).max(1), s.old(rect.h).max(1));
    let pixels = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).map(|(x, y)| big.get(s.len(x).min(big.width - 1), s.len(y).min(big.height - 1)));
    let glass = Framebuffer { width: w, height: h, pixels: pixels.collect() };
    let at = (s.old(rect.x - monitor.left), s.old(rect.y - monitor.top));
    let screen = (s.old(monitor.right - monitor.left), s.old(monitor.bottom - monitor.top));
    Glass { glass, at, screen, basic: false, active: true, era: bevel_core::aero_frame::Era::Seven }
}

/// Where a window goes. Taskbar Properties: as Windows put it, at the left just above the
/// taskbar (in the v86 emulator: 2px from the screen's left edge, 4px above the bar). Bevel95
/// Settings (ours, PROVISIONAL): one step of a cascade further right and up, 22px, so that
/// neither window opens exactly over the other. Both are kept on the screen.
fn place<const OWN: bool>(w: i32, h: i32) -> (i32, i32) {
    with_app(|app| {
        let s = app.scale;
        let step = if OWN { s.len(22) } else { 0 };
        let x = app.monitor.left + s.len(2) + step;
        let y = (app.bar_top_on_screen() - s.len(4) - step - h).max(app.monitor.top);
        (x.min(app.monitor.right - w).max(app.monitor.left), y)
    })
    .unwrap_or((0, 0))
}

/// Closes the window as Windows 7's closed under Aero (`window_anim`).
fn close_one<const OWN: bool>() {
    let aero = kit::with::<SheetHost<OWN>, _>(|h| h.form.seven.as_ref().is_some_and(|g| !g.basic)).unwrap_or(false);
    crate::window_anim::close::<SheetHost<OWN>>(aero);
}

/// Closes both windows (without applying anything), and first the window that Taskbar
/// Properties' Remove... button opened over it.
pub fn close() {
    crate::remove_window::close();
    crate::own_icons_window::close();
    kit::close::<PropertiesHost>();
    kit::close::<SettingsHost>();
}

/// After a window's Apply: it shows what is now in effect, and Apply grays out again. (A new
/// look or size has reached it already, through `look_changed`.)
fn refresh_after_apply<const OWN: bool>() {
    let Some((values, era)) = current_values() else {
        return;
    };
    kit::update::<SheetHost<OWN>>(|h| {
        let p = &mut h.form.props;
        p.values = values;
        p.opened = values;
        p.follow_size();
        p.changed = false;
        p.programs.edited = false;
        follow_era(p, era);
    });
}

/// The window is drawn in `era` from now on. The pages of another look may differ: it stays on
/// the same page, the focus on that page's first control. The list of programs is read again
/// (Bevel95's own programs have each look's own pictures) and keeps its ticks.
fn follow_era(p: &mut Properties, era: bevel_core::theme::Era) {
    if p.era != era {
        p.era = era;
        p.show_page(p.page);
        p.show_keys = p.show_keys || era.always_shows_keys();
        if p.programs.loaded {
            p.refresh_programs(start_menu::program_rows(era));
        }
    }
}

/// The bar's look or size changed (from either window, or from the bar menu's Theme and Size
/// entries): both windows, if open, are drawn that way from now on, and Bevel95 Settings shows
/// the new look or size as the one chosen (so its OK or Apply does not put the old one back).
pub fn look_changed() {
    // Connect to a Network closes, cancelling a connection under way (`key_dialog`).
    crate::key_dialog::close();
    crate::remove_window::look_changed();
    crate::appwiz_window::look_changed();
    crate::own_icons_window::look_changed();
    crate::notify_window::look_changed();
    follow_bar::<false>();
    follow_bar::<true>();
    // Windows 7's frame follows Aero, its colour and transparency (no change of look).
    refresh_glass::<false>();
    refresh_glass::<true>();
}

fn follow_bar<const OWN: bool>() {
    let Some((in_effect, era)) = current_values() else {
        return;
    };
    // What the window is drawn with now (none: it is not open).
    let Some(drawn) = kit::look_of::<SheetHost<OWN>>() else {
        return;
    };
    // The bar's style is part of the look (brief 112: classic 2000 and XP draw this window alike,
    // so its pictures cannot tell; the review of brief 112, finding 1: a stale style was put back
    // at the next OK).
    let new_style = kit::with::<SheetHost<OWN>, _>(|h| h.form.props.follow_style(&in_effect)).unwrap_or(false);
    let new_look = new_style || drawn.theme.slug != bevel_core::theme::theme(era).slug;
    let (new_colors, new_size) = (drawn.theme.depth != in_effect.colors, drawn.scale != in_effect.scale);
    // Aero came or went (ticked in Settings, or the bar's size left or reached 100%): Windows 7's
    // frame and dialog look come or go with it.
    let new_frame = kit::with::<SheetHost<OWN>, _>(|h| h.form.seven.is_some()).unwrap_or(false) != seven_frame().is_some();
    if !new_look && !new_colors && !new_size && !new_frame {
        return;
    }
    kit::with::<SheetHost<OWN>, _>(|h| {
        let p = &mut h.form.props;
        // Only what changed: another choice made in the window and not applied yet stays.
        if new_look {
            p.follow_look(&in_effect);
        }
        if new_colors {
            p.values.colors = in_effect.colors;
        }
        if new_size {
            p.values.scale = in_effect.scale;
            p.follow_size();
        }
        follow_era(p, era);
        h.form.seven = seven_frame();
    });
    // Out of Windows 7's frame: Windows' own animation and corners come back for the open sheet.
    if let Some(hwnd) = kit::hwnd::<SheetHost<OWN>>()
        && kit::with::<SheetHost<OWN>, _>(|h| h.form.seven.is_none()).unwrap_or(false)
    {
        crate::window_anim::windows_animation_back(hwnd);
    }
    kit::retheme_sheet::<SheetHost<OWN>>(place::<OWN>);
}

/// Puts a window's own settings into effect; what the other window sets stays as it is in
/// effect now (not as it was when this window opened).
fn apply(p: &Properties) {
    if let Some((in_effect, _)) = current_values() {
        save_ticks(p, in_effect.programs);
        // What the window offers but the person did not change goes in as it is in effect now (an
        // outside review of 2026-12-12, findings 22 and 23).
        let chosen = p.sheet.style_chosen(p.values, p.opened);
        bar::apply_properties(p.sheet.merge_changed(p.values, p.opened, in_effect), chosen);
    }
}

/// Bevel95 Settings, with "Only the programs ticked here" chosen: the ticks go into
/// programs.txt, which the Start menu reads each time it opens. Written when a box was
/// flipped, and when the choice is new (or there is no file yet): from then on a program that
/// is installed later is one that was not ticked. With another choice the file is left as it
/// is, for the next time this one is chosen.
fn save_ticks(p: &Properties, in_effect: Shown) {
    let list = &p.programs;
    if p.sheet != Sheet::Bevel95 || p.values.programs != Shown::Ticked || !list.loaded {
        return;
    }
    if list.edited || in_effect != Shown::Ticked || start_menu::ticked_programs().is_none() {
        let mut places: Vec<&str> = programs::ticked_places(&list.rows).collect();
        // Under Windows XP's bar style Bevel95's own programs are not listed: their lines stay
        // (the review of brief 112, finding 5).
        let kept = if start_menu::own_programs_hidden() { start_menu::ticked_lines_not_listed(&list.rows) } else { Vec::new() };
        places.extend(kept.iter().map(String::as_str));
        let all = list.rows.iter().filter(|row| row.kind == RowKind::Item).count();
        log(&format!("programs: {} of {all} programs are ticked", places.len()));
        start_menu::save_ticked_programs(places, in_effect);
    }
}

/// Carries out a push button (or the title bar's buttons).
fn activate<const OWN: bool>(part: Part) {
    let Some(p) = kit::with::<SheetHost<OWN>, _>(|h| h.form.props.clone()) else {
        return;
    };
    if !p.enabled(part) {
        return;
    }
    match part {
        Part::TitleClose | Part::Cancel => close_one::<OWN>(),
        Part::TitleHelp => launch("https://support.microsoft.com/windows"),
        Part::Ok => {
            if p.changed {
                apply(&p);
            }
            close_one::<OWN>();
        }
        Part::Apply => {
            apply(&p);
            refresh_after_apply::<OWN>();
        }
        // Windows 95's Add... started the Create Shortcut wizard in the Programs folder; it
        // still exists, and makes the shortcut where it is told to (`add_shortcut`).
        Part::Add => crate::add_shortcut::start(),
        // Windows' own "Remove Shortcuts/Folders" window, over this one (`remove_window`).
        Part::Remove => crate::remove_window::open(),
        // Which of Bevel95's own desktop icons show (GitHub issue 18), over this one.
        Part::DesktopIcons => crate::own_icons_window::open(),
        // The ISOs page (Athrio, 2026-12-21): the ISO request, straight into that
        // era's picker; the pack rebuilds locally and the era reloads from it.
        Part::AddIso(i) => {
            if let Some(era) = bevel_core::iso_request::ERAS.get(i) {
                crate::iso_setup::open_for_era(*era);
            }
        }
        // Which notification icons show (GitHub issue 13), over this one.
        Part::NotifyIcons | Part::Customize => crate::notify_window::open::<OWN>(),
        Part::Advanced => match start_menu::start_menu_folder() {
            Some(dir) => launch(&dir.display().to_string()),
            None => log("Advanced...: the Start Menu folder was not found"),
        },
        // The Programs menu is always in alphabetical order here: nothing to re-sort.
        Part::ReSort => log("Re-sort: the Programs menu is always sorted"),
        Part::Clear => {
            // The documented way to empty the recent documents list (Windows' own Clear).
            // SAFETY: a null item means "clear all".
            unsafe { SHAddToRecentDocs(SHARD_PIDL as u32, null()) };
            log("Clear: emptied the recent documents list");
            kit::update::<SheetHost<OWN>>(|h| {
                let p = &mut h.form.props;
                p.documents_empty = true;
                if p.focus == Part::Clear {
                    p.focus = Part::Ok;
                }
            });
        }
        // Takes effect on OK or Apply, like the page's other choices; the button grays out.
        Part::UsePcTime => kit::update::<SheetHost<OWN>>(|h| {
            let p = &mut h.form.props;
            p.use_pc_time();
            if p.focus == Part::UsePcTime {
                p.focus = Part::Ok;
            }
        }),
        _ => {}
    }
}

/// Date/Time Properties set Bevel95's clock: an open Bevel95 Settings window shows the new
/// setting (so its OK or Apply does not put back the one it opened with).
/// An era pack was built from the person's ISO: an open Settings window's ISOs
/// page shows the new state.
pub fn iso_packs_changed() {
    let ready = crate::iso_setup::ready_eras();
    kit::update::<PropertiesHost>(|h| h.form.props.set_iso_ready(&ready));
    kit::update::<SettingsHost>(|h| h.form.props.set_iso_ready(&ready));
}

pub fn clock_offset_changed(offset: i64) {
    kit::update::<PropertiesHost>(|h| h.form.props.values.clock_offset = offset);
    kit::update::<SettingsHost>(|h| h.form.props.values.clock_offset = offset);
}

/// "Remove Shortcuts/Folders" took programs out of the Programs menu, which shows only the
/// ticked ones from now on: an open Bevel95 Settings window shows that choice and those
/// programs without their ticks (so its OK or Apply does not put them back).
pub fn programs_removed(places: &[String]) {
    kit::update::<PropertiesHost>(|h| h.form.props.programs_removed(places));
    kit::update::<SettingsHost>(|h| h.form.props.programs_removed(places));
}

/// Add...'s Create Shortcut wizard made the programs at `places`, and the Programs menu shows
/// `menu_shows` now: an open window's list (if read) is read again so they are in it, keeping
/// its ticks, and with the ticked choice in effect it shows that choice and these ticked (so its
/// OK or Apply does not take them out again).
pub fn programs_added(places: &[String], menu_shows: Shown) {
    fn follow<const OWN: bool>(places: &[String], menu_shows: Shown) {
        kit::update::<SheetHost<OWN>>(|h| {
            let p = &mut h.form.props;
            if p.programs.loaded {
                p.refresh_programs(start_menu::program_rows(p.era));
            }
            p.programs_added(places, menu_shows);
        });
    }
    follow::<false>(places, menu_shows);
    follow::<true>(places, menu_shows);
}

/// The desktop's own menu switched Bevel95's desktop off: an open Bevel95 Settings window
/// shows that (so its OK or Apply does not switch it back on).
pub fn desktop_changed(on: bool) {
    kit::update::<PropertiesHost>(|h| h.form.props.values.desktop = on);
    kit::update::<SettingsHost>(|h| h.form.props.values.desktop = on);
}

/// Quick Launch was switched on or off elsewhere (the bar's Toolbars menu, the band's Close, a
/// look whose default differs): open windows show what holds now.
pub fn quick_launch_changed(on: bool) {
    kit::update::<PropertiesHost>(|h| h.form.props.values.quick_launch = on);
    kit::update::<SettingsHost>(|h| h.form.props.values.quick_launch = on);
}

/// Monitor Lines were chosen elsewhere (the Bevel95 menus, Quick Search): open windows show what
/// holds now, so their OK or Apply does not put the old choice back (brief 102).
pub fn monitor_lines_changed(strength: bevel_core::monitor_lines::Strength) {
    kit::update::<PropertiesHost>(|h| h.form.props.values.monitor_lines = strength);
    kit::update::<SettingsHost>(|h| h.form.props.values.monitor_lines = strength);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a sheet's glass is made from: a change under the middle of its client (a video playing
    /// behind it) reads as no change; one under the frame does.
    #[test]
    fn only_the_frames_strips_count_as_a_change() {
        let s = bevel_core::scale::Scale::ONE;
        let (rect, at) = (Rect::new(100, 100, 400, 300), Rect::new(90, 93, 420, 314));
        let fb = Framebuffer::new(at.w, at.h, 0xFF10_2030);
        let base = strips_signature(&fb, at, rect, s);
        let mut middle = fb.clone();
        middle.set(at.w / 2, at.h / 2, 0xFFFF_FFFF);
        assert_eq!(strips_signature(&middle, at, rect, s), base);
        let mut edge = fb.clone();
        edge.set(rect.x - at.x + 1, rect.y - at.y + 1, 0xFFFF_FFFF);
        assert_ne!(strips_signature(&edge, at, rect, s), base);
    }
}

