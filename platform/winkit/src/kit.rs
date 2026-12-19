//! The control kit's window host: one Win32 window class for every core-drawn window with
//! controls (the bar's Run, Shut Down, Log Off, Taskbar Properties, Date/Time Properties and
//! Bevel95 Setup; a program's main window and its dialogs). The window describes itself as a
//! `bevel_core::kit::Form`; the shared `Controller` turns the mouse and keys into changes; this
//! module owns the Win32 side: creating, painting and closing the window, mouse capture while a
//! button is held, moving the window by its title bar, the blinking caret, and turning Windows'
//! messages into the kit's keys.
//!
//! Each window keeps its own state here (`Hosted`): its form, what it paints with (`Look`: the
//! theme, the fonts and the size, handed over when it opens, so painting never waits for anyone)
//! and anything else it needs. One window of each kind at a time; `with`, `update` and `close`
//! find it by kind. While a window handles a message its state is lifted out of the list, so
//! Windows calling us again meanwhile (a modal loop, a nested message) finds nothing and gets
//! Windows' default; the Win32 calls that can do that (capture, moving the window, carrying out
//! a button) are made after the state is back.
//!
//! Three kinds of window (`Kind`): the bar's own (above every window, no taskbar button), a
//! program's main window (a taskbar button, can be minimized, shows whether it is in front),
//! and a program's dialog (above its owner, which cannot be used meanwhile).

use std::any::{Any, TypeId};
use std::cell::{Cell, RefCell};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicU32, Ordering};

use bevel_core::fb::{Framebuffer, Icon};
use bevel_core::kit::{Button, Controller, Effect, Form, Key, Mods};
use bevel_core::scale::Scale;
use bevel_core::text::{Font, Fonts};
use bevel_core::theme::Theme;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, CombineRgn, CreateBitmap, CreateRectRgn, DeleteObject, EndPaint, GetMonitorInfoW, InvalidateRect,
    MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST, PAINTSTRUCT, RGN_OR, SetWindowRgn,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::GetCurrentProcessId;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    EnableWindow, GetKeyState, ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VK_CONTROL, VK_DELETE, VK_DOWN, VK_END, VK_ESCAPE, VK_F4,
    VK_HOME, VK_LEFT, VK_MENU, VK_NEXT, VK_PRIOR, VK_RETURN, VK_RIGHT, VK_SHIFT, VK_SPACE, VK_TAB, VK_UP,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GWL_STYLE, GetWindowLongW, HTBOTTOM, HTBOTTOMLEFT, HTBOTTOMRIGHT, HTCLIENT, HTLEFT, HTRIGHT, HTTOP, HTTOPLEFT,
    HTTOPRIGHT, IDC_HELP, IsZoomed, LoadCursorW, MINMAXINFO, SIZE_MAXIMIZED, SIZE_RESTORED, SPI_SETWORKAREA,
    SW_MAXIMIZE, SW_RESTORE, SetCursor, WM_DISPLAYCHANGE, WM_EXITSIZEMOVE, WM_SETTINGCHANGE,
    WM_GETMINMAXINFO, WM_MOVE, WM_NCACTIVATE, WM_NCCALCSIZE, WM_NCHITTEST, WM_SETCURSOR, WS_MAXIMIZEBOX, WS_THICKFRAME,
    CreateIconIndirect, CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyWindow, FindWindowExW, GetCaretBlinkTime,
    GetClassNameW, GetWindowPlacement, GetWindowRect, GetWindowThreadProcessId, HICON, HTCAPTION, ICON_BIG, ICON_SMALL,
    ICONINFO, IsIconic, SetWindowPlacement, WINDOWPLACEMENT,
    KillTimer, PostMessageW, RegisterWindowMessageW, SC_KEYMENU, SIZE_MINIMIZED, SW_SHOW, SWP_NOACTIVATE,
    SWP_NOZORDER, SendMessageW, SetForegroundWindow, SetTimer, SetWindowPos, ShowWindow, WA_CLICKACTIVE, WA_INACTIVE, WM_ACTIVATE,
    WM_CAPTURECHANGED, WM_CHAR, WM_CLOSE, WM_ENDSESSION, WM_QUERYENDSESSION, WM_ERASEBKGND, WM_KEYDOWN, WM_KILLFOCUS, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN,
    WM_LBUTTONUP, WM_MBUTTONDBLCLK, WM_MBUTTONDOWN, WM_MBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCLBUTTONDOWN,
    WM_PAINT, WM_RBUTTONDBLCLK, WM_RBUTTONDOWN, WM_RBUTTONUP, WM_SETFOCUS, WM_SETICON, WM_SIZE, WM_SYSCHAR,
    WM_SHOWWINDOW, WM_SYSCOMMAND, WM_SYSKEYDOWN, WM_TIMER, WM_APPCOMMAND, WM_XBUTTONUP, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_MINIMIZEBOX,
    WS_POPUP, WS_SYSMENU, WM_WINDOWPOSCHANGING,
};

use crate::log::{log, log_win32};
use crate::perf::{self, Metric};
use crate::util::{point, take_focus, wide};

mod paint;
#[cfg(test)]
mod paint_tests;

pub const KIT_CLASS: &str = "Bevel95Window";
/// The caret's blink timer; a window's own timers use other ids.
const CARET: usize = 1;
/// Windows' message for the pointer leaving a window (WM_MOUSELEAVE; in windows-sys it sits
/// with the common controls, which this crate does not otherwise need).
const WM_MOUSELEAVE: u32 = 0x02A3;
/// The message the bar posts to every kit window of other programs when its look or size
/// changed (`tell_programs_look_changed`); registered by name, so every program knows it.
const LOOK_CHANGED_NAME: &str = "Bevel95.LookChanged";

/// A window kind the host can show: its form and whatever else it keeps.
pub trait Hosted: Sized + 'static {
    type F: Form;
    fn form(&self) -> &Self::F;
    fn form_mut(&mut self) -> &mut Self::F;
    /// Carries out a button (OK, Apply, the title bar's "?" and "X", ...). Called with nothing
    /// borrowed, so it may close the window or change it with `update`.
    fn activate(part: <Self::F as Form>::Part);
    /// Handles a user close request (Alt+F4 or WM_CLOSE). A dialog can treat it as Cancel.
    fn request_close() {
        close::<Self>();
    }
    /// A WM_CLOSE sent from outside the window's own keys and clicks (Setup closing the copy's open
    /// programs, install.ps1, End Task, the bar leaving a style): by default the same as
    /// `request_close`. A window that asks a question for its own close (Program Manager's Exit
    /// Windows) closes quietly here instead.
    fn close_from_outside() {
        Self::request_close();
    }
    /// Windows asks whether the session may end (WM_QUERYENDSESSION). False: not yet (unsaved work;
    /// the window asks the person itself, after this returns). Called with the window borrowed.
    fn query_end_session(&mut self) -> bool {
        true
    }
    /// The Windows session ends (WM_ENDSESSION with wParam true): the program's state is written now,
    /// as its window may never see `closing`. Called with the window borrowed; nothing may be asked.
    fn session_ending(&mut self) {}
    /// The window's own timers: (id, milliseconds); id 1 is the caret's.
    fn timers() -> &'static [(usize, u32)] {
        &[]
    }
    /// Whether timer `id` needs to run now: asked after every message the window handled; a timer
    /// not needed rests until it is again (`rest_timers`). Default: always.
    fn timer_needed(&self, _id: usize) -> bool {
        true
    }
    /// One of its timers ran out. True if what it shows changed.
    fn timer(&mut self, _id: usize) -> bool {
        false
    }
    /// The window was made and is about to be shown for the first time (its picture can be had:
    /// `picture`).
    fn created(_hwnd: HWND) {}
    /// The window may show a secret (a Wi-Fi key, its characters shown): every picture painted of
    /// it is overwritten once it is on the screen, and none is kept (`scrub`).
    fn holds_secret() -> bool {
        false
    }
    /// The window is about to go (it still exists: a program notes where it was).
    fn closing(&mut self, _hwnd: HWND) {}
    /// The window is gone (and with it anything it showed besides).
    fn closed(&mut self) {}
    /// A program's main window was minimized, or brought back.
    fn minimized(&mut self, _minimized: bool) {}
    /// A resizable program's client size in logical pixels, including its painted frame.
    fn resized(&mut self, _size: (i32, i32), _maximized: bool) {}
    /// A move/resize finished or the available desktop changed. The host is released
    /// before this callback, so a window can fit its contents to its new work area.
    fn placement_changed(_hwnd: HWND) {}
    /// Smallest size Windows lets the user drag a resizable program to, in logical pixels.
    fn minimum_size(&self) -> (i32, i32) {
        (120, 60)
    }
    /// The bar's look or size changed: a program reads its settings again and calls
    /// `retheme_with`. Called with nothing borrowed.
    fn look_changed() {}
    /// The person's input changed what the form shows (a key, a click, a letter): a window that
    /// needs something read for it (Display Properties' monitor) asks for it here. Called with
    /// the window borrowed: it must not open, close or update windows.
    fn input_changed(&mut self) {}
}

/// What a window paints with.
#[derive(Clone)]
pub struct Look {
    pub theme: &'static Theme,
    pub regular: Font,
    pub bold: Font,
    /// The size (1 = original pixels; a quarter step between whole numbers is drawn as its way
    /// says: `bevel_core::scale`), through which all of the window's geometry goes.
    pub scale: Scale,
    /// Vista/7's Aero frame goes around the window (`aero_frame`, lot 6)
    /// when the form paints a classic frame over its whole picture:
    /// which era's, and the glass colour (the colorization colour made
    /// opaque by the caller; the host does not capture what is behind
    /// the window, so no transparency). `None`: the classic frame, or
    /// XP's Luna under the XP style.
    pub aero: Option<AeroLook>,
}

/// The Aero frame a look asks for (see `Look::aero`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AeroLook {
    pub era: bevel_core::aero_frame::Era,
    pub glass: u32,
    /// Real glass over the captured backdrop (`backdrop` +
    /// `aero_frame::compose_glass`) with the person's `glass_*`
    /// controls; disabled: the opaque simulated frame.
    pub settings: bevel_core::glass::Settings,
}

impl AeroLook {
    /// The Aero frame of a bar style, with `glass` the colorization
    /// colour made opaque; `None` for the classic and XP styles.
    pub fn of(style: bevel_core::theme::BarStyle, glass: u32) -> Option<AeroLook> {
        use bevel_core::{aero_frame::Era, theme::BarStyle};
        match style {
            BarStyle::Vista => Some(AeroLook { era: Era::Vista, glass, settings: Default::default() }),
            BarStyle::Seven => Some(AeroLook { era: Era::Seven, glass, settings: Default::default() }),
            _ => None,
        }
    }
}

impl Look {
    pub fn fonts(&self) -> Fonts<'_> {
        Fonts { regular: &self.regular, bold: &self.bold }
    }
}

/// How a window sits among the others.
pub enum Kind {
    /// One of the bar's own windows: above every window, no taskbar button.
    Tool,
    /// A program's main window: it has a taskbar button, can be minimized, and shows these
    /// pictures there and in Alt+Tab (16×16 and 32×32).
    Program { small: Option<Icon>, big: Option<Icon> },
    /// A program whose form follows the native sizing border and maximize/restore commands.
    ResizableProgram { small: Option<Icon>, big: Option<Icon> },
    /// A program's dialog: it stays above `owner`, which cannot be used until it is closed.
    Dialog { owner: HWND },
    /// A modeless dialog stays above its program while the user continues working in either window.
    Owned { owner: HWND },
}

type PartOf<H> = <<H as Hosted>::F as Form>::Part;
/// What is left to do after a message.
type Todo<H> = Vec<Later<Effect<PartOf<H>>>>;

/// One open window: its kind's state, the controller, and what it paints with.
struct Host<H: Hosted> {
    hwnd: HWND,
    hosted: H,
    ctl: Controller<PartOf<H>>,
    look: Look,
    caret_on: bool,
    /// A dialog's owner (enabled again when the dialog closes).
    /// Only a modal dialog disables and re-enables its owner.
    modal_owner: HWND,
    /// The icons made for a program's window (destroyed with it).
    icons: [HICON; 2],
    resizable: bool,
    /// Windows was asked to say when the pointer leaves the window.
    leave_armed: bool,
    /// Where the form's top left corner is in the window, and the window's size (1× pixels):
    /// (0, 0) and the form's size, unless an open drop-down list reaches past the form's edges
    /// (`Form::drop_rect`); then the window is that much bigger and shaped by a region to the
    /// form and the list.
    origin: (i32, i32),
    extent: (i32, i32),
    /// An era frame goes around this window: Windows XP's Luna (the look
    /// is XP's style's) or Vista/7's Aero (`Look::aero`), and the form
    /// paints a classic window frame over its whole picture. The classic
    /// picture is then displaced inside the window (`displacement`):
    /// Luna down only, Aero sideways and down with rows below too.
    luna: bool,
    aero: bool,
    /// A resizable Aero window is maximized now (its displacement has
    /// no sides or bottom; kept here because the frame record lags a
    /// resize by one painting).
    aero_maximized: bool,
    /// The era caption button under the pointer, and the one a press on
    /// the era caption holds.
    frame_hot: Option<bevel_core::window::TitleButton>,
    frame_held: Option<bevel_core::window::TitleButton>,
    /// What the form's classic frame showed at its last painting (the
    /// era frame is drawn and hit from it).
    frame_rec: RefCell<Option<bevel_core::luna::Record>>,
    /// Under XP's style (the kit's Luna skin, `luna_controls`): where the pointer is on the form, for
    /// the controls' hot states, and the part under it (a change paints the window again; nothing
    /// else, no timer).
    hot_at: Option<(i32, i32)>,
    hot_part: Option<PartOf<H>>,
    /// The hot area inside that part (`Form::hot_area`), for a part with several.
    hot_area: Option<bevel_core::fb::Rect>,
    /// Storage for this window, distinct from whether a partial repaint is valid.
    buffers: paint::Buffers,
    parts: RefCell<Vec<bevel_core::fb::Rect>>,
    uses_parts: Cell<bool>,
}

/// Overwrites a picture's pixels with zeros in a way the compiler keeps (a window that showed a
/// secret: `Hosted::holds_secret`).
fn scrub(fb: &mut Framebuffer) {
    for p in fb.pixels.iter_mut() {
        // SAFETY: a valid, exclusive reference to the pixel.
        unsafe { std::ptr::write_volatile(p, 0) };
    }
    std::sync::atomic::compiler_fence(std::sync::atomic::Ordering::SeqCst);
}

/// Whether an era frame goes around `form` painted with `look`, and the
/// classic frame it paints: a dry painting at 1x, recorded
/// (`luna::record`). XP's Luna under the XP style; Vista/7's Aero
/// (`bevel_core::aero_frame`, measured lot 5, composed here lot 6,
/// 2026-12-16) when the look asks for it. Only a form that paints a
/// classic frame over its whole picture gets one: a window that paints
/// its own era frame (the 7 property sheets) records no such frame and
/// is left alone.
fn frame_of<F: Form>(form: &F, look: &Look, secret: bool) -> Option<bevel_core::luna::Record> {
    if look.theme.bar_style != bevel_core::theme::BarStyle::Xp && look.aero.is_none() {
        return None;
    }
    let (w, h) = form.size();
    let mut fb = Framebuffer::new(w.max(1), h.max(1), 0);
    let ((), recs) = bevel_core::luna::record(|| form.paint(&mut fb, look.theme, &look.fonts()));
    if secret {
        scrub(&mut fb);
    }
    bevel_core::luna::window_frame(recs, (w, h))
}

/// The displacement an era frame record gives a window painted with
/// `look`: Luna down only, Aero sideways and down; (0, 0, 0) without
/// a frame. `maximized` says a resizable Aero window's state now.
fn displacement_of(rec: Option<&bevel_core::luna::Record>, look: &Look, resizable: bool, maximized: bool) -> (i32, i32, i32) {
    let Some(rec) = rec else { return (0, 0, 0) };
    if look.theme.bar_style == bevel_core::theme::BarStyle::Xp {
        (0, rec.taller(), 0)
    } else if look.aero.is_some() {
        let kind = if resizable {
            if maximized { bevel_core::luna::Kind::Maximized } else { bevel_core::luna::Kind::Sizable }
        } else {
            rec.kind
        };
        bevel_core::aero_frame::displacement(kind)
    } else {
        (0, 0, 0)
    }
}

thread_local! {
    /// The screen pixels an era frame adds round each window that has
    /// one, (sideways, above, below): `classic_rect`.
    static FRAME_BY: RefCell<Vec<(HWND, (i32, i32, i32))>> = const { RefCell::new(Vec::new()) };
}

fn note_frame(hwnd: HWND, disp: (i32, i32, i32)) {
    FRAME_BY.with(|t| {
        let mut t = t.borrow_mut();
        t.retain(|(h, _)| *h != hwnd);
        if disp != (0, 0, 0) {
            t.push((hwnd, disp));
        }
    });
}

/// A window's rectangle as it would be with the classic frame (`r`
/// shrunk by the pixels the era frame adds round it): what a program
/// remembers of its window, so that a size remembered in one look
/// neither shrinks nor grows the window's contents in the other. The
/// window's top-left corner stays where it is.
pub fn classic_rect(hwnd: HWND, r: RECT) -> RECT {
    let (dx, dy, bottom) = FRAME_BY.with(|t| t.borrow().iter().find(|(h, _)| *h == hwnd).map_or((0, 0, 0), |(_, d)| *d));
    RECT { right: r.right - 2 * dx, bottom: r.bottom - dy - bottom, ..r }
}

/// The rectangle the window must cover, in the form's coordinates: the
/// form displaced by the era frame's `disp` (sideways, above, below)
/// and its open list.
fn bounds<F: Form>(form: &F, disp: (i32, i32, i32)) -> bevel_core::fb::Rect {
    let (dx, dy, bottom) = disp;
    let (w, h) = form.size();
    let own = bevel_core::fb::Rect::new(-dx, -dy, w + 2 * dx, h + dy + bottom);
    let Some(d) = form.drop_rect() else { return own };
    let (x0, y0) = (d.x.min(own.x), d.y.min(own.y));
    let (x1, y1) = (d.right().max(own.right()), d.bottom().max(own.bottom()));
    bevel_core::fb::Rect::new(x0, y0, x1 - x0, y1 - y0)
}

/// What must happen once the window's state is back in the list.
enum Later<P> {
    Effect(P),
    Repaint,
    /// Only this part of the window (screen pixels) is painted again (`Form::take_dirty`).
    RepaintPart(RECT),
    RestartCaret,
    /// An open list came or went: the window grows or shrinks around it (`reshape`).
    Reshape,
    /// Maximized or restored under an era frame: its corners come or go (`shape`).
    Shape,
}

impl<H: Hosted> Host<H> {
    /// What the window covers now, in the form's coordinates.
    fn bounds_now(&self) -> bevel_core::fb::Rect {
        bevel_core::fb::Rect::new(-self.origin.0, -self.origin.1, self.extent.0, self.extent.1)
    }

    fn relayout(&mut self) {
        let _layout = perf::timer(Metric::Layout);
        let fonts = Fonts { regular: &self.look.regular, bold: &self.look.bold };
        self.hosted.form_mut().layout(&fonts);
    }

    /// How far the era frame displaces the classic picture in the
    /// window: (sideways, down, extra rows below). Luna down only
    /// (`Record::taller`); Aero sideways and down
    /// (`aero_frame::displacement`), by the frame kind the window has
    /// now (a resizable one maximized or not, `aero_maximized`).
    fn displacement(&self) -> (i32, i32, i32) {
        if !self.luna && !self.aero {
            return (0, 0, 0);
        }
        displacement_of(self.frame_rec.borrow().as_ref(), &self.look, self.resizable, self.aero_maximized)
    }


    /// Finds whether an era frame goes around the window (at the start
    /// and after a change of look).
    fn find_frame(&mut self) {
        let rec = frame_of(self.hosted.form(), &self.look, H::holds_secret());
        self.luna = rec.is_some() && self.look.theme.bar_style == bevel_core::theme::BarStyle::Xp;
        self.aero = rec.is_some() && !self.luna && self.look.aero.is_some();
        *self.frame_rec.borrow_mut() = rec;
        if !self.luna && !self.aero {
            (self.frame_hot, self.frame_held) = (None, None);
        }
    }

    /// Whether the window is the plain case partial repaints serve: no
    /// era frame, no open list, the window exactly the form.
    fn plain(&self) -> bool {
        let form = self.hosted.form();
        !self.luna && !self.aero && self.origin == (0, 0) && self.extent == form.size() && form.drop_rect().is_none()
    }

    /// The screen pixels a 1x part of the form covers on the window (`Scale::dirty`, cut at the
    /// window's edges).
    fn screen_part(&self, r: bevel_core::fb::Rect) -> Option<bevel_core::fb::Rect> {
        let s = self.look.scale;
        let (w, h) = self.hosted.form().size();
        let d = s.dirty(r);
        let (x0, y0) = (d.x.max(0), d.y.max(0));
        let (x1, y1) = (d.right().min(s.len(w)), d.bottom().min(s.len(h)));
        (x1 > x0 && y1 > y0).then(|| bevel_core::fb::Rect::new(x0, y0, x1 - x0, y1 - y0))
    }

    /// Only these parts of the form (1×) are painted again (a blink of the caret, the status bar's
    /// help): into the kept picture by `Form::paint_part` when the window is the plain case and has
    /// one, else Windows is asked for just their screen pixels (`paint` then enlarges and copies only
    /// those). The redraw job of 2026-12-06: these used to paint the whole window.
    fn repaint_parts(&self, parts: &[bevel_core::fb::Rect]) -> Todo<H> {
        self.uses_parts.set(true);
        let kept = self.buffers.valid && self.plain();
        let s = self.look.scale;
        let (ox, oy) = self.origin;
        let (ew, eh) = (s.len(self.extent.0), s.len(self.extent.1));
        let mut later = Vec::new();
        for &r in parts {
            let d = s.dirty(bevel_core::fb::Rect::new(r.x + ox, r.y + oy, r.w, r.h));
            let (x0, y0, x1, y1) = (d.x.max(0), d.y.max(0), d.right().min(ew), d.bottom().min(eh));
            if x1 <= x0 || y1 <= y0 {
                continue;
            }
            if kept {
                self.parts.borrow_mut().push(r);
            }
            later.push(Later::RepaintPart(RECT { left: x0, top: y0, right: x1, bottom: y1 }));
        }
        later
    }

    /// Whether what Windows is about to have painted is exactly the waiting parts (nothing else
    /// was uncovered or invalidated meanwhile).
    fn update_is_parts(&self, hwnd: HWND) -> bool {
        use windows_sys::Win32::Graphics::Gdi::{EqualRgn, GetUpdateRgn};
        let parts = self.parts.borrow();
        if !self.uses_parts.get() || parts.is_empty() {
            return false;
        }
        // SAFETY: regions made and deleted here; our own window.
        unsafe {
            let want = CreateRectRgn(0, 0, 0, 0);
            for r in parts.iter().filter_map(|&r| self.screen_part(r)) {
                let one = CreateRectRgn(r.x, r.y, r.right(), r.bottom());
                CombineRgn(want, want, one, RGN_OR);
                DeleteObject(one);
            }
            let update = CreateRectRgn(0, 0, 0, 0);
            GetUpdateRgn(hwnd, update, 0);
            let same = EqualRgn(want, update) != 0;
            DeleteObject(want);
            DeleteObject(update);
            same
        }
    }

    /// Handles one message; returns its answer (`None`: Windows' default) and what to do after.
    fn message(&mut self, msg: u32, wparam: WPARAM, lparam: LPARAM) -> (Option<LRESULT>, Todo<H>) {
        let s = self.look.scale;
        let (ox, oy) = self.origin;
        // The pointer in the form's 1× coordinates; a point on the window's picture (`extent`
        // 1× pixels) stays on it, also on its last screen column and row between whole sizes.
        let (ew, eh) = self.extent;
        let on_form = move |x: i32, y: i32| (s.old_in(x, ew) - ox, s.old_in(y, eh) - oy);
        let at = |lparam: LPARAM| {
            let (x, y) = point(lparam);
            on_form(x, y)
        };
        // The era caption (XP's Luna, Vista/7's Aero): its buttons light
        // under the pointer, and a press on it goes to the form at its
        // classic caption (`luna::classic_point`, `aero_frame::classic_point`),
        // so that dragging, the double click, the icon's menu and the
        // buttons do what they did.
        let mut frame_repaint = false;
        let lparam = match self.frame_rec.borrow().as_ref().filter(|_| self.luna || self.aero) {
            Some(rec) if matches!(msg, WM_LBUTTONDOWN | WM_LBUTTONDBLCLK | WM_LBUTTONUP | WM_MOUSEMOVE | WM_RBUTTONDOWN | WM_RBUTTONUP | WM_RBUTTONDBLCLK) => {
                use bevel_core::{aero_frame, luna};
                let (x, y) = at(lparam);
                // The pointer in the composed window's coordinates (the
                // form's, un-displaced by the frame record's own
                // displacement, which its buttons were placed by).
                let (rdx, rdy, _) = if self.aero { aero_frame::displacement(rec.kind) } else { (0, rec.taller(), 0) };
                let aero_era = self.look.aero.map(|a| a.era);
                let caption = match aero_era {
                    Some(era) if self.aero => aero_frame::record_in_caption(era, rec, x + rdx, y + rdy)
                        || aero_frame::record_button_at(era, rec, x + rdx, y + rdy).is_some(),
                    _ => luna::in_caption(rec, y),
                };
                let under = if !caption {
                    None
                } else {
                    match aero_era {
                        Some(era) if self.aero => aero_frame::record_button_at(era, rec, x + rdx, y + rdy)
                            .filter(|b| b.enabled)
                            .map(|b| match b.button {
                                aero_frame::Button::Help => bevel_core::window::TitleButton::Help,
                                aero_frame::Button::Minimize => bevel_core::window::TitleButton::Minimize,
                                aero_frame::Button::Maximize | aero_frame::Button::Restore => bevel_core::window::TitleButton::Maximize,
                                aero_frame::Button::Close => bevel_core::window::TitleButton::Close,
                            }),
                        _ => luna::button_at(rec, rec.size.0, x, y + rec.taller()).filter(|b| b.enabled).map(|b| b.button),
                    }
                };
                let hot = if self.frame_held.is_some() { under.filter(|b| Some(*b) == self.frame_held) } else { under };
                if hot != self.frame_hot {
                    self.frame_hot = hot;
                    frame_repaint = true;
                }
                if msg == WM_LBUTTONDOWN && under.is_some() {
                    self.frame_held = under;
                }
                let mapped = match self.frame_held {
                    // A held button: its classic middle while the pointer is on it, else away.
                    Some(b) => {
                        let classic = rec.buttons.iter().find(|c| c.button == b).map(|c| (c.rect.x + c.rect.w / 2, c.rect.y + c.rect.h / 2));
                        if under == Some(b) { classic } else { Some((-100, -100)) }
                    }
                    None if caption => Some(match aero_era {
                        Some(era) if self.aero => aero_frame::classic_point(era, rec, x + rdx, y + rdy),
                        _ => luna::classic_point(rec, x, y),
                    }),
                    // XP's taller menu bar: the classic menu bar's row.
                    // (Aero's menu bar is the classic one displaced, so
                    // the pointer is already on it in form coordinates.)
                    None if self.luna => luna::menu_bar_row(rec, y).map(|row| (x, row)),
                    None => None,
                };
                if msg == WM_LBUTTONUP {
                    self.frame_held = None;
                }
                match mapped {
                    Some((mx, my)) => {
                        let (px, py) = (s.at(mx + ox), s.at(my + oy));
                        ((py as u16 as usize) << 16 | px as u16 as usize) as LPARAM
                    }
                    None => lparam,
                }
            }
            _ => lparam,
        };
        if msg == WM_MOUSELEAVE && self.frame_hot.take().is_some() {
            frame_repaint = true;
        }
        let at = |lparam: LPARAM| {
            let (x, y) = point(lparam);
            on_form(x, y)
        };
        let disp = self.displacement();
        let mut frame_shape = false;
        let form = self.hosted.form_mut();
        let (answer, effects, changed) = match msg {
            WM_NCHITTEST if self.resizable => {
                let mut r = RECT::default();
                // SAFETY: the window receiving the hit test and a valid rectangle.
                let hit = unsafe {
                    if IsZoomed(self.hwnd) == 0 && GetWindowRect(self.hwnd, &mut r) != 0 {
                        resize_hit(&r, point(lparam), s.len(if self.aero { bevel_core::aero_frame::BORDER } else { 4 }))
                    } else {
                        HTCLIENT
                    }
                };
                (Some(hit as LRESULT), Vec::new(), false)
            }
            WM_GETMINMAXINFO if self.resizable => {
                let (min_w, min_h) = self.hosted.minimum_size();
                // SAFETY: Windows supplies MINMAXINFO for this message. Override its padded
                // native frame bounds because this form draws to the very edge of the window.
                unsafe {
                    let limits = &mut *(lparam as *mut MINMAXINFO);
                    limits.ptMinTrackSize.x = s.len(min_w.max(1) + 2 * disp.0);
                    limits.ptMinTrackSize.y = s.len(min_h.max(1) + disp.1 + disp.2);
                    let monitor = MonitorFromWindow(self.hwnd, MONITOR_DEFAULTTONEAREST);
                    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
                    if GetMonitorInfoW(monitor, &mut info) != 0 {
                        // The work area, never the whole screen (issue 59: `bevel_core::maximized`);
                        // `keep_maximized_in_place` has the final word.
                        let screen = edges(info.rcMonitor);
                        let place = bevel_core::maximized::place(screen, edges(info.rcWork));
                        let ((x, y), (w, h)) = bevel_core::maximized::min_max(place, screen);
                        limits.ptMaxPosition.x = x;
                        limits.ptMaxPosition.y = y;
                        limits.ptMaxSize.x = w;
                        limits.ptMaxSize.y = h;
                    }
                }
                (Some(0), Vec::new(), false)
            }
            // A press on the window while it is disabled (HTERROR): a file window of Windows' open
            // for it comes forward (the review of 2026-12-01, finding 15); Windows still beeps.
            WM_SETCURSOR if (lparam as u32 & 0xffff) == 0xfffe && matches!((lparam as u32) >> 16, WM_LBUTTONDOWN | WM_RBUTTONDOWN) => {
                crate::file_window::bring_forward();
                return (None, Vec::new());
            }
            WM_SETCURSOR if (lparam as u32 & 0xffff) == HTCLIENT && form.context_help() => {
                // SAFETY: IDC_HELP is a shared system cursor.
                unsafe { SetCursor(LoadCursorW(null_mut(), IDC_HELP)) };
                return (Some(1), Vec::new());
            }
            // The form's own pointer over its places (a header's divider, a text field, a link).
            WM_SETCURSOR if (lparam as u32 & 0xffff) == HTCLIENT => {
                let mut p = windows_sys::Win32::Foundation::POINT::default();
                // SAFETY: plain queries about our own window and the pointer.
                let ok = unsafe {
                    windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut p) != 0
                        && windows_sys::Win32::Graphics::Gdi::ScreenToClient(self.hwnd, &mut p) != 0
                };
                let (x, y) = on_form(p.x, p.y);
                let era = bevel_core::era_assets::PackEra::of(self.look.theme.era, self.look.theme.bar_style);
                if ok && crate::pointer::show_at_era(form.pointer(x, y), s.quarters(), Some(era)) {
                    return (Some(1), Vec::new());
                }
                return (None, Vec::new());
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                let (x, y) = at(lparam);
                form.mouse_mods(mods());
                let handled = if msg == WM_LBUTTONDBLCLK { form.double_click(x, y) } else { None };
                (Some(0), handled.unwrap_or_else(|| self.ctl.mouse_down(form, x, y)), true)
            }
            WM_MOUSEMOVE => {
                let (x, y) = at(lparam);
                // The kit's Luna and Aero skins: a control under the pointer shows its hot state; the window
                // is painted again only when the part under the pointer changes.
                let mut hot_changed = false;
                if self.look.theme.colors.luna || self.look.theme.colors.aero {
                    self.hot_at = Some((x, y));
                    let part = form.hit(x, y);
                    let area = form.hot_area(x, y);
                    hot_changed = part != self.hot_part || area != self.hot_area;
                    self.hot_part = part;
                    self.hot_area = area;
                }
                let changed = self.ctl.mouse_move(form, x, y) || hot_changed;
                let pending = form.pending();
                if !std::mem::replace(&mut self.leave_armed, true) {
                    let mut track =
                        TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: self.hwnd, dwHoverTime: 0 };
                    // SAFETY: a correctly sized struct for our own window.
                    unsafe { TrackMouseEvent(&mut track) };
                }
                (Some(0), pending, changed)
            }
            WM_MOUSELEAVE => {
                self.leave_armed = false;
                self.hot_at = None;
                self.hot_area = None;
                let was_hot = self.hot_part.take().is_some();
                (Some(0), Vec::new(), form.pointer_left() || was_hot)
            }
            WM_LBUTTONUP => {
                let (x, y) = at(lparam);
                (Some(0), self.ctl.mouse_up(form, x, y), true)
            }
            WM_RBUTTONDOWN | WM_RBUTTONDBLCLK | WM_RBUTTONUP | WM_MBUTTONDOWN | WM_MBUTTONDBLCLK | WM_MBUTTONUP => {
                let (x, y) = at(lparam);
                let button = if matches!(msg, WM_RBUTTONDOWN | WM_RBUTTONDBLCLK | WM_RBUTTONUP) {
                    Button::Right
                } else {
                    Button::Middle
                };
                let down = !matches!(msg, WM_RBUTTONUP | WM_MBUTTONUP);
                (Some(0), self.ctl.button(form, button, down, x, y), true)
            }
            // Another window took the mouse (never this window itself: it only lets go), or
            // Windows took it away for no window (Alt+Tab, the Windows key, a message box) while
            // a part was held: the part is let go (brief 90). The kit's own letting go is not.
            WM_CAPTURECHANGED if mouse_taken(lparam, OWN_RELEASE.with(Cell::get)) => {
                if lparam == 0 && self.ctl.holding() {
                    static TAKEN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
                    let kind = std::any::type_name::<H>().rsplit("::").next().unwrap_or("?");
                    crate::log::counted(&TAKEN, &format!("kit: Windows took the mouse away while a part was held ({kind}); it was let go"));
                }
                self.ctl.lost_capture(form);
                (Some(0), Vec::new(), true)
            }
            WM_MOUSEWHEEL => {
                let notches = i32::from((wparam >> 16) as u16 as i16) / 120;
                if notches != 0 {
                    form.wheel(notches);
                }
                (Some(0), Vec::new(), notches != 0)
            }
            // The mouse's side buttons and a keyboard's browser keys (GitHub issue 50): Back and
            // Forward where the window has them. Taken (TRUE, so Windows makes no WM_APPCOMMAND of
            // the button and passes nothing on) only when the form takes it; never while a part is
            // held. A WM_APPCOMMAND is taken only for this window itself, not for a child window of
            // its own (a web page's: the page goes back and forward itself).
            WM_XBUTTONUP | WM_APPCOMMAND => {
                let way = if msg == WM_XBUTTONUP {
                    bevel_core::kit::Browse::of_xbutton((wparam >> 16) as u16)
                } else if wparam as HWND == self.hwnd {
                    bevel_core::kit::Browse::of_app_command((lparam as usize >> 16) as u16)
                } else {
                    None
                };
                match way.filter(|_| !self.ctl.holding()).and_then(|w| form.browse(w)) {
                    Some(effects) => (Some(1), effects, true),
                    None => (None, Vec::new(), false),
                }
            }
            // The menu key opens the focused text field's menu (brief 95).
            WM_KEYDOWN if wparam == 0x5D && form.field_menu(false).is_some() => (Some(0), vec![Effect::FieldMenuKey], true),
            WM_KEYDOWN => (Some(0), self.ctl.key(form, key_of(wparam as u16), key_mods()), true),
            WM_CHAR => {
                let effects = char::from_u32(wparam as u32).map(|ch| form.typed(ch)).unwrap_or_default();
                (Some(0), effects, true)
            }
            // Alt+letter.
            WM_SYSCHAR => {
                let effects = char::from_u32(wparam as u32).map(|ch| self.ctl.access(form, ch)).unwrap_or_default();
                (Some(0), effects, true)
            }
            // Shift+F10 (a system key) opens the focused text field's menu (brief 95).
            WM_SYSKEYDOWN if wparam == 0x79 && mods().shift && form.field_menu(false).is_some() => {
                (Some(0), vec![Effect::FieldMenuKey], true)
            }
            WM_SYSKEYDOWN => {
                let (handled, effects) = self.ctl.alt_key_with_mods(form, key_of(wparam as u16), mods());
                // Painted afresh even when the key stays Windows' own: Alt going down may have
                // made a menu bar show its access keys.
                (handled.then_some(0), effects, true)
            }
            // Alt alone or F10 (Windows turns both into this): a window with a menu bar.
            WM_SYSCOMMAND if (wparam & 0xFFF0) as u32 == SC_KEYMENU && lparam == 0 => {
                (Some(0), form.menu_key(), true)
            }
            WM_TIMER if wparam == CARET => {
                // (No caret shown: nothing to paint; the timer is stopped after this message,
                // `caret_follow`.)
                if !form.has_caret() {
                    return (Some(0), Vec::new());
                }
                self.caret_on = !self.caret_on;
                form.blink(self.caret_on);
                // Only what the blink changed, when the form knows it (Notepad names it as a
                // changed part; most forms give the caret's rectangle); else the whole window.
                let parts = form.take_dirty().or_else(|| form.caret_rect().map(|r| vec![r]));
                return match parts {
                    Some(parts) => (Some(0), self.repaint_parts(&parts)),
                    None => (Some(0), vec![Later::Repaint]),
                };
            }
            WM_TIMER => {
                let changed = self.hosted.timer(wparam);
                if !changed {
                    return (Some(0), Vec::new());
                }
                // A form that names the parts its timer changed (Paint's Airbrush, held still)
                // gets only those painted again, as after an event; every other form as before.
                let dirty = self.hosted.form_mut().take_dirty();
                if let Some(parts) = dirty.clone()
                    && self.uses_parts.get()
                    && self.buffers.valid
                    && self.plain()
                {
                    let mut later = Vec::new();
                    for r in parts {
                        if let Some(p) = self.screen_part(r) {
                            self.parts.borrow_mut().push(r);
                            later.push(Later::RepaintPart(RECT { left: p.x, top: p.y, right: p.right(), bottom: p.bottom() }));
                        }
                    }
                    return (Some(0), later);
                }
                // A form that is not kept and names its parts (the 7 style's sheets, a pulsing
                // button): only those screen pixels are painted again. Under Windows 7's dialog
                // look only: every other form (Notepad's, Paint's) as before.
                if let Some(parts) = dirty.filter(|_| !self.uses_parts.get() && self.look.theme.colors.aero) {
                    return (Some(0), self.repaint_parts(&parts));
                }
                self.relayout();
                return (Some(0), vec![Later::Repaint]);
            }
            WM_SETFOCUS | WM_KILLFOCUS => {
                self.caret_on = msg == WM_SETFOCUS;
                form.blink(self.caret_on);
                // The keyboard went to a window inside this one (the browser's page view): the
                // form's own field lets go of it (brief 125). Windows may name no window (0) when
                // the keyboard goes to the web engine's window of another process; then this
                // window still being the one in front tells it (the review of brief 126, 9).
                if msg == WM_KILLFOCUS {
                    use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, IsChild};
                    // SAFETY: plain queries about window handles (any may be gone).
                    let named_child = (wparam != 0).then(|| unsafe { IsChild(self.hwnd, wparam as HWND) } != 0);
                    // SAFETY: as above.
                    let still_in_front = unsafe { GetForegroundWindow() } == self.hwnd;
                    if keyboard_went_inside(named_child, still_in_front) {
                        form.keyboard_to_child();
                    }
                }
                (None, Vec::new(), true)
            }
            // In front or not (a program's title bar shows it). One of this window's own menus
            // taking the focus leaves it looking in front, as Windows' menus do.
            WM_ACTIVATE => {
                let how = (wparam & 0xFFFF) as u32;
                let active = how != WA_INACTIVE || crate::menu::is_ours(lparam as HWND, self.hwnd);
                form.set_active(active);
                if how == WA_CLICKACTIVE {
                    form.activated_by_click();
                }
                (None, Vec::new(), true)
            }
            WM_SIZE => {
                let minimized = wparam as u32 == SIZE_MINIMIZED;
                if minimized {
                    // Nothing is shown: the pictures are given back (`paint::Buffers`).
                    self.release_pictures();
                }
                self.hosted.minimized(minimized);
                if self.resizable && !minimized {
                    let w = i32::from(lparam as u16);
                    let h = i32::from((lparam >> 16) as u16);
                    // Maximized or restored, an Aero frame's displacement
                    // changes with it (no sides or bottom maximized):
                    // the window keeps the size Windows gave it and the
                    // form takes what is left inside the frame.
                    self.aero_maximized = wparam as u32 == SIZE_MAXIMIZED;
                    let disp = self.displacement();
                    // Round up: a non-integral last row or column is clipped by the client DC.
                    // The era frame's pixels round the form are not the form's.
                    let form = (s.old_cover(w) - 2 * disp.0, s.old_cover(h) - disp.1 - disp.2);
                    self.hosted.resized(form, wparam as u32 == SIZE_MAXIMIZED);
                    if self.luna || self.aero {
                        // Origin and extent follow the new displacement
                        // here, so no reshape moves the window Windows
                        // just placed (maximized, the work area's).
                        let b = bounds(self.hosted.form(), disp);
                        self.origin = (-b.x, -b.y);
                        self.extent = (b.w, b.h);
                    } else if !s.is_whole() && self.origin == (0, 0) {
                        // Between whole numbers the form's picture is a part-pixel wider than
                        // the window: the window keeps the size Windows gave it (fitting it to
                        // the picture would grow it again at every step, a maximized window
                        // past the work area).
                        self.extent = self.hosted.form().size();
                    }
                }
                // Maximized or not: XP's frame's corners come or go (`shape`).
                frame_shape = self.luna && !minimized;
                (None, Vec::new(), self.resizable && !minimized)
            }
            WM_MOVE if self.resizable => {
                let (x, y) = point(lparam);
                form.set_screen(s.old(x) + ox, s.old(y) + oy);
                (None, Vec::new(), true)
            }
            // Windows is ending (shutting down, signing out): a window holding a person's unsaved work
            // may say not yet and ask (Notepad); every other window lets it end, as Windows' default.
            WM_QUERYENDSESSION => {
                let ok = self.hosted.query_end_session();
                return (Some(LRESULT::from(ok)), Vec::new());
            }
            // The session does end (wParam true): the window's last word (Program Manager saves its
            // groups); nothing is asked, nothing closes here.
            WM_ENDSESSION if wparam != 0 => {
                self.hosted.session_ending();
                return (Some(0), Vec::new());
            }
            // Hidden: as minimized, the pictures are given back; Windows' default still runs.
            WM_SHOWWINDOW if wparam == 0 => {
                self.release_pictures();
                return (None, Vec::new());
            }
            WM_CLOSE => {
                CLOSE_FROM_OUTSIDE.with(|c| c.set(true));
                (Some(0), vec![Effect::Close], false)
            }
            _ => return (None, Vec::new()),
        };
        let mut later: Vec<_> = effects.into_iter().map(Later::Effect).collect();
        // A key or a click shows the caret afresh (Windows restarts its blinking then).
        if matches!(msg, WM_KEYDOWN | WM_CHAR | WM_SYSCHAR | WM_LBUTTONDOWN) && self.hosted.form().has_caret() {
            later.push(Later::RestartCaret);
        }
        if changed {
            self.hosted.input_changed();
            self.relayout();
            let reshape = bounds(self.hosted.form(), self.displacement()) != self.bounds_now();
            if reshape {
                later.push(Later::Reshape);
            }
            // Only the parts the form names, when it names them (Paint's canvas): painted,
            // enlarged and copied alone (`paint_parts`); the first time the whole window, which
            // then is kept.
            match self.hosted.form_mut().take_dirty() {
                Some(parts) if !reshape && !frame_repaint => {
                    let first = !self.uses_parts.replace(true) || !self.buffers.valid;
                    if first {
                        later.push(Later::Repaint);
                    } else {
                        for r in parts {
                            if let Some(p) = self.screen_part(r) {
                                self.parts.borrow_mut().push(r);
                                later.push(Later::RepaintPart(RECT { left: p.x, top: p.y, right: p.right(), bottom: p.bottom() }));
                            }
                        }
                    }
                }
                _ => later.push(Later::Repaint),
            }
        } else if frame_repaint {
            later.push(Later::Repaint);
        }
        if frame_shape {
            later.push(Later::Shape);
        }
        (answer, later)
    }
}

/// Screen coordinates can be negative on monitors left of or above the primary.
fn resize_hit(r: &RECT, (x, y): (i32, i32), border: i32) -> u32 {
    let left = x < r.left + border;
    let right = x >= r.right - border;
    let top = y < r.top + border;
    let bottom = y >= r.bottom - border;
    match (left, right, top, bottom) {
        (true, _, true, _) => HTTOPLEFT,
        (true, _, _, true) => HTBOTTOMLEFT,
        (_, true, true, _) => HTTOPRIGHT,
        (_, true, _, true) => HTBOTTOMRIGHT,
        (true, _, _, _) => HTLEFT,
        (_, true, _, _) => HTRIGHT,
        (_, _, true, _) => HTTOP,
        (_, _, _, true) => HTBOTTOM,
        _ => HTCLIENT,
    }
}

/// The hosted windows, one per kind; `None` while one is handling a message.
struct Slot {
    hwnd: HWND,
    kind: TypeId,
    host: Option<Box<dyn Any>>,
}

thread_local! {
    static WINDOWS: RefCell<Vec<Slot>> = const { RefCell::new(Vec::new()) };
    /// The close being carried out came as a WM_CLOSE (`Hosted::close_from_outside`).
    static CLOSE_FROM_OUTSIDE: Cell<bool> = const { Cell::new(false) };
}

thread_local! {
    /// For kinds with several windows open at once (a program's folder windows): the one the
    /// calls by kind act on now. Set while one of them handles a message (`message`) and by
    /// `scope`; otherwise the first of its kind.
    static CURRENT: RefCell<Vec<(TypeId, HWND)>> = const { RefCell::new(Vec::new()) };
}

fn current(kind: TypeId) -> Option<HWND> {
    CURRENT.with(|c| c.borrow().iter().rev().find(|(k, _)| *k == kind).map(|&(_, h)| h))
}

/// The window of `kind` the calls by kind act on: the current one if it is still open, else the
/// first of its kind.
fn chosen(slots: &[Slot], kind: TypeId) -> Option<usize> {
    let cur = current(kind);
    slots.iter().position(|s| s.kind == kind && Some(s.hwnd) == cur).or_else(|| slots.iter().position(|s| s.kind == kind))
}

/// While it lives, `hwnd` is the window of its kind the calls by kind act on.
struct Scope;

impl Scope {
    fn enter(kind: TypeId, hwnd: HWND) -> Scope {
        CURRENT.with(|c| c.borrow_mut().push((kind, hwnd)));
        Scope
    }
}

impl Drop for Scope {
    fn drop(&mut self) {
        CURRENT.with(|c| {
            c.borrow_mut().pop();
        });
    }
}

/// Runs `f` with `hwnd` (a window of kind `H`) as the one `with`, `update`, `close` and the rest
/// act on: for kinds with several windows open at once.
pub fn scope<H: Hosted, R>(hwnd: HWND, f: impl FnOnce() -> R) -> R {
    let _scope = Scope::enter(TypeId::of::<H>(), hwnd);
    f()
}

/// Every open window of kind `H`.
pub fn windows<H: Hosted>() -> Vec<HWND> {
    let kind = TypeId::of::<H>();
    WINDOWS.with(|w| w.borrow().iter().filter(|s| s.kind == kind).map(|s| s.hwnd).collect())
}

/// Lifts the window of kind `H` out of the list, runs `f` on it and puts it back.
fn lift<H: Hosted, R>(f: impl FnOnce(&mut Host<H>) -> R) -> Option<R> {
    let kind = TypeId::of::<H>();
    let (hwnd, mut boxed) = WINDOWS.with(|w| {
        let mut w = w.borrow_mut();
        let at = chosen(&w, kind)?;
        let slot = &mut w[at];
        slot.host.take().map(|h| (slot.hwnd, h))
    })?;
    let result = boxed.downcast_mut::<Host<H>>().map(f);
    WINDOWS.with(|w| {
        if let Some(slot) = w.borrow_mut().iter_mut().find(|s| s.kind == kind && s.hwnd == hwnd) {
            slot.host = Some(boxed);
        }
    });
    result
}

/// Runs `f` on the open window of kind `H` (nothing is laid out or repainted).
pub fn with<H: Hosted, R>(f: impl FnOnce(&mut H) -> R) -> Option<R> {
    lift::<H, R>(|host| f(&mut host.hosted))
}

/// Changes the open window of kind `H`, lays it out again and repaints it.
pub fn update<H: Hosted>(f: impl FnOnce(&mut H)) {
    if let Some(hwnd) = lift::<H, HWND>(|host| {
        f(&mut host.hosted);
        host.relayout();
        host.hwnd
    }) {
        reshape::<H>(hwnd);
        // SAFETY: our own window.
        unsafe { InvalidateRect(hwnd, null(), 0) };
        caret_follow::<H>(hwnd);
    }
}

/// Changes the open window of kind `H` where `f` says what it changed: `Some(parts)` (1× pixels of
/// the form): only those are painted again, and nothing when there are none (nothing is laid out
/// again: for a change that moves nothing, such as the status bar's help); `None`: as `update`.
pub fn update_parts<H: Hosted>(f: impl FnOnce(&mut H) -> Option<Vec<bevel_core::fb::Rect>>) {
    let Some((hwnd, later)) = lift::<H, _>(|host| {
        let later = match f(&mut host.hosted) {
            Some(parts) => Some(host.repaint_parts(&parts)),
            None => {
                host.relayout();
                None
            }
        };
        (host.hwnd, later)
    }) else {
        return;
    };
    match later {
        Some(later) => carry_out::<H>(hwnd, later),
        None => {
            reshape::<H>(hwnd);
            // SAFETY: our own window.
            unsafe { InvalidateRect(hwnd, null(), 0) };
        }
    }
    caret_follow::<H>(hwnd);
}

/// Fits the window of kind `H` to its form and its open list (`Form::drop_rect`): bigger and
/// shaped by a region to the two while the list is open, the form's own size again once it has
/// closed. The form stays where it is on the screen.
fn reshape<H: Hosted>(hwnd: HWND) {
    let Some((old, new, s)) = lift::<H, _>(|host| {
        let old = host.bounds_now();
        let new = bounds(host.hosted.form(), host.displacement());
        host.origin = (-new.x, -new.y);
        host.extent = (new.w, new.h);
        (old, new, host.look.scale)
    }) else {
        return;
    };
    if old == new {
        return;
    }
    let mut r = RECT::default();
    // SAFETY: our own window.
    unsafe {
        GetWindowRect(hwnd, &mut r);
        // The form's corner stays on the same screen pixel.
        let (x, y) = (r.left + s.at(-old.x) - s.at(-new.x), r.top + s.at(-old.y) - s.at(-new.y));
        SetWindowPos(hwnd, null_mut(), x, y, s.len(new.w), s.len(new.h), SWP_NOZORDER | SWP_NOACTIVATE | windows_sys::Win32::UI::WindowsAndMessaging::SWP_NOREDRAW);
    }
    shape::<H>(hwnd);
}

/// Shapes the window by a region: to the form and its open list while a list reaches past the
/// form, and under XP's frame (XP folder windows) to the frame's cut top corners (`luna::CORNER`) unless
/// maximized; none otherwise. Aero's round top corners are cut the
/// same way (2026-12-19).
fn hosted_cuts<H: Hosted>() -> Vec<(i32, i32, i32)> {
    lift::<H, _>(|host| host.hosted.form().cut_rows()).unwrap_or_default()
}

fn shape<H: Hosted>(hwnd: HWND) {
    let cuts = hosted_cuts::<H>();
    let Some((s, (ox, oy), (w, h), disp, luna, drop, past, aero)) = lift::<H, _>(|host| {
        let (w, h) = host.hosted.form().size();
        let disp = host.displacement();
        let own = bevel_core::fb::Rect::new(-disp.0, -disp.1, w + 2 * disp.0, h + disp.1 + disp.2);
        let past = bounds(host.hosted.form(), disp) != own;
        (host.look.scale, host.origin, (w, h), disp, host.luna, host.hosted.form().drop_rect(), past, host.aero)
    }) else {
        return;
    };
    let dy = disp.1;
    // SAFETY: our own window; regions are made here and handed to Windows (which then owns
    // them) or deleted.
    unsafe {
        let corners = luna && dy > 0 && IsZoomed(hwnd) == 0;
        // Aero's round top corners, cut like Luna's (2026-12-19; the
        // insets are DWM's corner arc at 1x, provisional to a pixel).
        let aero_corners = aero && IsZoomed(hwnd) == 0;
        let drop = drop.filter(|_| past);
        let region = if !corners && !aero_corners && !past && cuts.is_empty() {
            null_mut()
        } else {
            let top = oy - dy;
            let own = if corners {
                // The cut corners in screen pixels: XP's own at size 1 and in the exact way, the
                // caption master's smooth arc above size 1 in the upscaled way (`luna::corner_insets`).
                let (left, right, y0) = (s.at(ox), s.at(ox + w), s.at(top));
                // Each cut row: its screen rows and the first and last screen column shown.
                let rows: Vec<(i32, i32, i32, i32)> = if s.quarters() > 4 && bevel_core::luna::upscaled() {
                    bevel_core::luna::corner_insets(s).iter().enumerate().map(|(k, &(l, r))| (y0 + k as i32, y0 + k as i32 + 1, left + l, right - r)).collect()
                } else {
                    bevel_core::luna::CORNER.iter().enumerate().map(|(k, &inset)| (s.at(top + k as i32), s.at(top + k as i32 + 1), s.at(ox + inset), s.at(ox + w - inset))).collect()
                };
                let rest = CreateRectRgn(left, rows.last().map_or(y0, |r| r.1), right, s.at(oy + h));
                for &(ya, yb, xa, xb) in &rows {
                    let line = CreateRectRgn(xa, ya, xb, yb);
                    CombineRgn(rest, rest, line, RGN_OR);
                    DeleteObject(line);
                }
                rest
            } else if aero_corners && cuts.is_empty() && !past {
                const INSETS: [i32; 6] = [5, 3, 2, 1, 1, 0];
                let (left, right) = (s.at(ox - disp.0), s.at(ox + w + disp.0));
                let rest = CreateRectRgn(left, s.at(top + INSETS.len() as i32), right, s.at(oy + h + disp.2));
                for (k, &inset) in INSETS.iter().enumerate() {
                    let line = CreateRectRgn(s.at(ox - disp.0 + inset), s.at(top + k as i32), s.at(ox + w + disp.0 - inset), s.at(top + k as i32 + 1));
                    CombineRgn(rest, rest, line, RGN_OR);
                    DeleteObject(line);
                }
                rest
            } else if !cuts.is_empty() {
                // Windows 7's round corners: the whole form, each cut row narrowed.
                let rest = CreateRectRgn(0, 0, 0, 0);
                let mut row = 0;
                for &(v, x0, x1) in cuts.iter().chain([(h, 0, w)].iter()) {
                    if v > row {
                        let band = CreateRectRgn(s.at(ox), s.at(oy + row), s.at(ox + w), s.at(oy + v));
                        CombineRgn(rest, rest, band, RGN_OR);
                        DeleteObject(band);
                    }
                    if v < h {
                        let line = CreateRectRgn(s.at(ox + x0), s.at(oy + v), s.at(ox + x1), s.at(oy + v + 1));
                        CombineRgn(rest, rest, line, RGN_OR);
                        DeleteObject(line);
                    }
                    row = v + 1;
                }
                rest
            } else {
                // The form and the era frame round it.
                CreateRectRgn(s.at(ox - disp.0), s.at(top), s.at(ox + w + disp.0), s.at(oy + h + disp.2))
            };
            if let Some(d) = drop {
                let list = CreateRectRgn(s.at(d.x + ox), s.at(d.y + oy), s.at(d.right() + ox), s.at(d.bottom() + oy));
                CombineRgn(own, own, list, RGN_OR);
                DeleteObject(list);
            }
            own
        };
        if SetWindowRgn(hwnd, region, 1) == 0 {
            log_win32("SetWindowRgn (a window's shape)");
            if !region.is_null() {
                DeleteObject(region);
            }
        }
        InvalidateRect(hwnd, null(), 0);
    }
}

/// The open window of kind `H`'s whole picture as it would be painted now, in screen pixels, the
/// pointer not on it (its alpha the form's: a window opening or closing is drawn from it). Not for
/// windows under an era frame (XP's Luna, Vista/7's Aero): theirs is the classic picture.
pub fn picture<H: Hosted>() -> Option<bevel_core::fb::Framebuffer> {
    lift::<H, _>(|host| {
        let form = host.hosted.form();
        let (w, h) = form.size();
        let mut fb = bevel_core::fb::Framebuffer::new(w, h, 0xFF00_0000);
        bevel_core::luna_controls::with_hot(None, || form.paint(&mut fb, host.look.theme, &host.look.fonts()));
        // Its shape (`Form::cut_rows`): what is cut off is see-through.
        for (v, x0, x1) in form.cut_rows() {
            for x in (0..x0).chain(x1..w) {
                fb.set(x, v, 0);
            }
        }
        if host.look.scale.whole_number() == Some(1) {
            fb
        } else {
            let big = host.look.scale.enlarge(&fb);
            if H::holds_secret() {
                scrub(&mut fb);
            }
            big
        }
    })
}

/// The open window of kind `H`.
pub fn hwnd<H: Hosted>() -> Option<HWND> {
    let kind = TypeId::of::<H>();
    WINDOWS.with(|w| {
        let w = w.borrow();
        chosen(&w, kind).map(|i| w[i].hwnd)
    })
}

/// Where the form of the open window of kind `H` lies in the window (1x pixels): (0, 0), or
/// displaced by an era frame (Luna down, Aero sideways and down) or past an open list.
pub fn origin_of<H: Hosted>() -> (i32, i32) {
    lift::<H, _>(|host| host.origin).unwrap_or((0, 0))
}

/// What the open window of kind `H` paints with (a copy).
pub fn look_of<H: Hosted>() -> Option<Look> {
    lift::<H, Look>(|host| host.look.clone())
}

/// Registers the kit's window class (once; the bar and Bevel95 Setup both call it).
pub fn ensure_class() {
    static DONE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if DONE.swap(true, Ordering::SeqCst) {
        return;
    }
    let name = wide(KIT_CLASS);
    let class = windows_sys::Win32::UI::WindowsAndMessaging::WNDCLASSEXW {
        cbSize: size_of::<windows_sys::Win32::UI::WindowsAndMessaging::WNDCLASSEXW>() as u32,
        style: windows_sys::Win32::UI::WindowsAndMessaging::CS_DBLCLKS,
        lpfnWndProc: Some(kit_proc),
        // SAFETY: our own module; a system cursor.
        hInstance: unsafe { GetModuleHandleW(null()) },
        hCursor: unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::LoadCursorW(
                null_mut(),
                windows_sys::Win32::UI::WindowsAndMessaging::IDC_ARROW,
            )
        },
        lpszClassName: name.as_ptr(),
        ..Default::default()
    };
    // SAFETY: a fully initialized class description (the name is copied by Windows).
    if unsafe { windows_sys::Win32::UI::WindowsAndMessaging::RegisterClassExW(&class) } == 0 {
        log_win32("RegisterClassExW(kit)");
    }
}

/// Runs Windows' messages until the window of kind `H` is closed (for Bevel95 Setup, which
/// comes before the bar and its message loop, and for a program's main window).
pub fn run_until_closed<H: Hosted>() {
    let mut msg = windows_sys::Win32::UI::WindowsAndMessaging::MSG::default();
    let _session = perf::Session::start();
    while hwnd::<H>().is_some() {
        // SAFETY: the standard message loop.
        unsafe {
            if windows_sys::Win32::UI::WindowsAndMessaging::GetMessageW(&mut msg, null_mut(), 0, 0) <= 0 {
                break;
            }
            let _event = perf::event(&msg, false);
            windows_sys::Win32::UI::WindowsAndMessaging::TranslateMessage(&msg);
            windows_sys::Win32::UI::WindowsAndMessaging::DispatchMessageW(&msg);
        }
    }
}

/// Runs the message loop while `alive` says so (looked at after every message): a program whose
/// windows are of several kinds (the folder windows and their Properties windows).
pub fn run_while(alive: impl Fn() -> bool) {
    let mut msg = windows_sys::Win32::UI::WindowsAndMessaging::MSG::default();
    while alive() {
        // SAFETY: the standard message loop.
        unsafe {
            if windows_sys::Win32::UI::WindowsAndMessaging::GetMessageW(&mut msg, null_mut(), 0, 0) <= 0 {
                break;
            }
            let _event = perf::event(&msg, true);
            windows_sys::Win32::UI::WindowsAndMessaging::TranslateMessage(&msg);
            windows_sys::Win32::UI::WindowsAndMessaging::DispatchMessageW(&msg);
        }
    }
}

/// Opens one of the bar's own windows (`Kind::Tool`) of kind `H` with the look, fonts and
/// size given; `place` gets its size in screen pixels and says where it goes. An open one of
/// the same kind is closed first.
pub fn open_with<H: Hosted>(
    hosted: H,
    theme: &'static Theme,
    regular: Font,
    bold: Font,
    scale: Scale,
    place: impl FnOnce(i32, i32) -> (i32, i32),
) -> Option<HWND> {
    open_as(Kind::Tool, hosted, Look { theme, regular, bold, scale, aero: None }, place)
}

/// Opens a window of kind `H` as `kind` says, painting with `look`; `place` gets its size in
/// screen pixels and says where it goes. An open one of the same kind is closed first.
pub fn open_as<H: Hosted>(
    kind: Kind,
    hosted: H,
    look: Look,
    place: impl FnOnce(i32, i32) -> (i32, i32),
) -> Option<HWND> {
    close::<H>();
    open_another(kind, hosted, look, place)
}

/// Opens one more window of kind `H` (the others of its kind stay open: a program's folder
/// windows), as `open_as` does. The calls by kind reach it while it handles its messages and in a
/// `scope` of it.
pub fn open_another<H: Hosted>(
    kind: Kind,
    mut hosted: H,
    look: Look,
    place: impl FnOnce(i32, i32) -> (i32, i32),
) -> Option<HWND> {
    ensure_class();
    register::<H>();
    let scale = look.scale;
    {
        let _layout = perf::timer(Metric::Layout);
        hosted.form_mut().layout(&look.fonts());
    }
    // The era frame (XP's Luna, Vista/7's Aero): the window bigger
    // than the form by the frame's displacement round it.
    let rec = frame_of(hosted.form(), &look, H::holds_secret());
    let resizable = matches!(kind, Kind::ResizableProgram { .. });
    let disp = displacement_of(rec.as_ref(), &look, resizable, false);
    let (w, h) = hosted.form().size();
    let (w, h) = (scale.len(w + 2 * disp.0), scale.len(h + disp.1 + disp.2));
    let (x, y) = place(w, h);
    hosted.form_mut().set_screen(scale.old(x) + disp.0, scale.old(y) + disp.1);
    let class = wide(KIT_CLASS);
    let title = wide(hosted.form().title());
    let (ex_style, style, owner) = match &kind {
        Kind::Tool => (WS_EX_TOOLWINDOW | WS_EX_TOPMOST, WS_POPUP, null_mut()),
        Kind::Program { .. } => (WS_EX_APPWINDOW, WS_POPUP | WS_MINIMIZEBOX | WS_SYSMENU, null_mut()),
        Kind::ResizableProgram { .. } => (
            WS_EX_APPWINDOW, WS_POPUP | WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_THICKFRAME | WS_SYSMENU, null_mut(),
        ),
        Kind::Dialog { owner } | Kind::Owned { owner } => (0, WS_POPUP, *owner),
    };
    // SAFETY: a registered class; top-level so it gets its own focus.
    let hwnd = unsafe {
        CreateWindowExW(ex_style, class.as_ptr(), title.as_ptr(), style, x, y, w, h, owner, null_mut(), GetModuleHandleW(null()), null())
    };
    if hwnd.is_null() {
        log_win32("CreateWindowExW(kit window)");
        return None;
    }
    let mut icons: [HICON; 2] = [null_mut(); 2];
    if let Kind::Program { small, big } | Kind::ResizableProgram { small, big } = &kind {
        install_icons(hwnd, &mut icons, [small.as_ref(), big.as_ref()], look.theme.colors.luna);
    }
    let modal_owner = if matches!(kind, Kind::Dialog { .. }) { owner } else { null_mut() };
    let (fw, fh) = hosted.form().size();
    let luna = rec.is_some() && look.theme.bar_style == bevel_core::theme::BarStyle::Xp;
    let aero = rec.is_some() && !luna && look.aero.is_some();
    let mut host = Host {
        hwnd,
        hosted,
        ctl: Controller::default(),
        look,
        caret_on: true,
        modal_owner,
        icons,
        resizable,
        leave_armed: false,
        origin: (disp.0, disp.1),
        extent: (fw + 2 * disp.0, fh + disp.1 + disp.2),
        luna,
        aero,
        aero_maximized: false,
        frame_hot: None,
        frame_held: None,
        frame_rec: RefCell::new(rec),
        hot_at: None,
        hot_part: None,
        hot_area: None,
        buffers: paint::Buffers::default(),
        parts: RefCell::new(Vec::new()),
        uses_parts: Cell::new(false),
    };
    host.relayout();
    WINDOWS.with(|w| w.borrow_mut().push(Slot { hwnd, kind: TypeId::of::<H>(), host: Some(Box::new(host)) }));
    let _scope = Scope::enter(TypeId::of::<H>(), hwnd);
    note_frame(hwnd, (scale.len(disp.0), scale.len(disp.1), scale.len(disp.2)));
    if disp != (0, 0, 0) || !hosted_cuts::<H>().is_empty() {
        shape::<H>(hwnd);
    }
    H::created(hwnd);
    // SAFETY: our own window and timers; a dialog's owner waits for it.
    unsafe {
        for &(id, ms) in H::timers() {
            SetTimer(hwnd, id, ms, None);
        }
        if !modal_owner.is_null() {
            EnableWindow(modal_owner, 0);
        }
        ShowWindow(hwnd, SW_SHOW);
        take_focus(hwnd);
    }
    caret_follow::<H>(hwnd);
    Some(hwnd)
}

/// Closes the open window of kind `H`, if any.
pub fn close<H: Hosted>() {
    let kind = TypeId::of::<H>();
    let slot = WINDOWS.with(|w| {
        let mut w = w.borrow_mut();
        let at = chosen(&w, kind)?;
        Some(w.remove(at))
    });
    let Some(slot) = slot else {
        return;
    };
    // (While it handles a message its state is lifted out: it is dropped there.)
    let mut host = slot.host;
    let mut host = host.as_mut().and_then(|h| h.downcast_mut::<Host<H>>());
    if let Some(host) = host.as_mut() {
        host.hosted.closing(slot.hwnd);
    }
    let (owner, icons) = host.as_ref().map_or((null_mut(), [null_mut(); 2]), |h| (h.modal_owner, h.icons));
    stop_caret(slot.hwnd);
    // SAFETY: our own windows, timers and icons. A dialog's owner is usable again before the
    // dialog goes, so that Windows brings the owner to the front and not some other program.
    unsafe {
        for &(id, _) in H::timers() {
            KillTimer(slot.hwnd, id);
        }
        RESTING.with(|r| r.borrow_mut().retain(|&(h, _)| h != slot.hwnd as usize));
        if !owner.is_null() {
            EnableWindow(owner, 1);
        }
        DestroyWindow(slot.hwnd);
        if !owner.is_null() {
            SetForegroundWindow(owner);
        }
        for icon in icons {
            if !icon.is_null() {
                DestroyIcon(icon);
            }
        }
    }
    if let Some(host) = host {
        host.hosted.closed();
    }
    note_frame(slot.hwnd, (0, 0, 0));
}

/// After the look or the size changed: the open window of kind `H` paints with `look` from now
/// on, laid out again; `place` says where it goes now (given its size in screen pixels and
/// where it is).
pub fn retheme_with<H: Hosted>(look: Look, place: impl FnOnce(i32, i32, RECT) -> (i32, i32)) {
    let scale = look.scale;
    let Some((hwnd, w, h, disp)) = lift::<H, _>(|host| {
        host.buffers = paint::Buffers::default();
        host.look = Look { scale, ..look };
        host.relayout();
        // The era frame comes or goes with the look.
        host.find_frame();
        let disp = host.displacement();
        let (w, h) = host.hosted.form().size();
        (host.origin, host.extent) = ((disp.0, disp.1), (w + 2 * disp.0, h + disp.1 + disp.2));
        (host.hwnd, scale.len(w + 2 * disp.0), scale.len(h + disp.1 + disp.2), disp)
    }) else {
        return;
    };
    note_frame(hwnd, (scale.len(disp.0), scale.len(disp.1), scale.len(disp.2)));
    let now = window_rect(hwnd);
    let (x, y) = place(w, h, now);
    lift::<H, ()>(|host| host.hosted.form_mut().set_screen(scale.old(x) + disp.0, scale.old(y) + disp.1));
    move_window(hwnd, x, y, w, h);
    reshape::<H>(hwnd);
    shape::<H>(hwnd);
}

/// After a change of the form's size (a game's bigger field): the window takes the new size,
/// its top-left corner where it was.
pub fn resize<H: Hosted>() {
    let Some((hwnd, w, h, dx, dy)) = lift::<H, _>(|host| {
        host.relayout();
        host.find_frame();
        let (w, h) = host.hosted.form().size();
        let s = host.look.scale;
        let disp = host.displacement();
        let old_origin = host.origin;
        host.origin = (disp.0, disp.1);
        host.extent = (w + 2 * disp.0, h + disp.1 + disp.2);
        // The form's corner stays where it was on the screen.
        (host.hwnd, s.len(host.extent.0), s.len(host.extent.1), s.at(old_origin.0) - s.at(disp.0), s.at(old_origin.1) - s.at(disp.1))
    }) else {
        return;
    };
    let now = window_rect(hwnd);
    move_window(hwnd, now.left + dx, now.top + dy, w, h);
    reshape::<H>(hwnd);
}

/// Uses Windows' saved placement so restoring a maximized program returns it to its last
/// manually sized rectangle. WM_SIZE updates the form after the placement changes.
pub fn toggle_maximize<H: Hosted>() {
    if let Some(hwnd) = hwnd::<H>() {
        // SAFETY: our own program window, with no host borrowed during the synchronous resize.
        unsafe { ShowWindow(hwnd, if IsZoomed(hwnd) != 0 { SW_RESTORE } else { SW_MAXIMIZE }) };
    }
}

/// Where a window is on the screen; for a minimized one, where it comes back to when restored
/// (Windows keeps a minimized window far off the screen).
fn window_rect(hwnd: HWND) -> RECT {
    let mut r = RECT::default();
    // SAFETY: our own window; correctly sized out-structs.
    unsafe {
        if IsIconic(hwnd) != 0 {
            let mut placement = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
            GetWindowPlacement(hwnd, &mut placement);
            return placement.rcNormalPosition;
        }
        GetWindowRect(hwnd, &mut r);
    }
    r
}

/// Gives a window its place and size and has it painted again. A minimized window stays
/// minimized and takes them when it is restored. (Windows counts that place from the corner of
/// the screen's work area; with the taskbar at the bottom, as Bevel95's is, that is the
/// screen's own corner.)
fn move_window(hwnd: HWND, x: i32, y: i32, w: i32, h: i32) {
    // SAFETY: our own window; a placement read back from Windows with only its rectangle changed.
    unsafe {
        if IsIconic(hwnd) != 0 {
            let mut placement = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
            if GetWindowPlacement(hwnd, &mut placement) != 0 {
                placement.rcNormalPosition = RECT { left: x, top: y, right: x + w, bottom: y + h };
                if SetWindowPlacement(hwnd, &placement) == 0 {
                    log_win32("SetWindowPlacement (a minimized window's new size)");
                }
            }
            return;
        }
        SetWindowPos(hwnd, null_mut(), x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
        InvalidateRect(hwnd, null(), 0);
    }
}

/// The message that tells a program's windows that the bar's look or size changed.
fn look_changed_message() -> u32 {
    static MESSAGE: AtomicU32 = AtomicU32::new(0);
    let known = MESSAGE.load(Ordering::Relaxed);
    if known != 0 {
        return known;
    }
    let name = wide(LOOK_CHANGED_NAME);
    // SAFETY: a valid null-terminated string.
    let message = unsafe { RegisterWindowMessageW(name.as_ptr()) };
    MESSAGE.store(message, Ordering::Relaxed);
    message
}

/// Called by the bar after its look or size changed (and was saved): every kit window of
/// another program hears of it, all with one stamp, and each kind of window follows it once
/// (`first_look`), reading the settings again.
pub fn tell_programs_look_changed() {
    let (class, message, stamp) = (wide(KIT_CLASS), look_changed_message(), next_look_stamp());
    // SAFETY: plain calls; `after` is null or a window this loop just found; the message carries
    // no pointers and is posted, so no program is waited for.
    unsafe {
        let ours = GetCurrentProcessId();
        let mut after: HWND = null_mut();
        loop {
            after = FindWindowExW(null_mut(), after, class.as_ptr(), null());
            if after.is_null() {
                break;
            }
            let mut process = 0;
            GetWindowThreadProcessId(after, &mut process);
            if process != ours {
                PostMessageW(after, message, stamp, 0);
            }
        }
    }
}

/// Switches a running program's taskbar and Alt+Tab icons to the current look.
pub fn set_program_icons<H: Hosted>(small: &Icon, big: &Icon) {
    lift::<H, _>(|host| install_icons(host.hwnd, &mut host.icons, [Some(small), Some(big)], host.look.theme.colors.luna));
}

/// `luna`: under the XP style Calculator's, Minesweeper's and Solitaire's classic pictures are given
/// as XP's own (`luna_controls::program_icon`), for the taskbar and Alt+Tab.
fn install_icons(hwnd: HWND, handles: &mut [HICON; 2], pictures: [Option<&Icon>; 2], luna: bool) {
    for ((slot, picture), which) in handles.iter_mut().zip(pictures).zip([ICON_SMALL, ICON_BIG]) {
        let xp = picture.filter(|_| luna).and_then(bevel_core::luna_controls::program_icon);
        if let Some(icon) = xp.as_ref().or(picture).and_then(icon_handle) {
            // SAFETY: this window receives our new handle before the old handle is destroyed.
            unsafe {
                SendMessageW(hwnd, WM_SETICON, which as usize, icon as LPARAM);
                if !slot.is_null() {
                    DestroyIcon(*slot);
                }
            }
            *slot = icon;
        }
    }
}

/// A Windows icon from a picture (for a program's taskbar button and Alt+Tab); `None` if
/// Windows would not make it. The caller destroys it.
fn icon_handle(icon: &Icon) -> Option<HICON> {
    let (w, h) = (icon.width, icon.height);
    if w <= 0 || h <= 0 {
        return None;
    }
    // The color picture as Windows wants it: straight alpha is fine for opaque or see-through
    // pixels (the pictures have no half-transparent ones); the mask marks the see-through ones.
    let color: Vec<u32> = icon.pixels.iter().map(|&p| if p >> 24 == 0 { 0 } else { p }).collect();
    let stride = (w as usize).div_ceil(16) * 2;
    let mut mask = vec![0u8; stride * h as usize];
    for (i, &p) in icon.pixels.iter().enumerate() {
        if p >> 24 == 0 {
            let (x, y) = (i % w as usize, i / w as usize);
            mask[y * stride + x / 8] |= 0x80 >> (x % 8);
        }
    }
    // SAFETY: both bitmaps are made from buffers of exactly the size their format needs, and are
    // deleted once the icon has its own copies.
    unsafe {
        let color_bitmap = CreateBitmap(w, h, 1, 32, color.as_ptr().cast());
        let mask_bitmap = CreateBitmap(w, h, 1, 1, mask.as_ptr().cast());
        let info = ICONINFO { fIcon: 1, xHotspot: 0, yHotspot: 0, hbmMask: mask_bitmap, hbmColor: color_bitmap };
        let handle = if color_bitmap.is_null() || mask_bitmap.is_null() { null_mut() } else { CreateIconIndirect(&info) };
        if !color_bitmap.is_null() {
            DeleteObject(color_bitmap);
        }
        if !mask_bitmap.is_null() {
            DeleteObject(mask_bitmap);
        }
        if handle.is_null() {
            log_win32("CreateIconIndirect (a program's window icon)");
            return None;
        }
        Some(handle)
    }
}

thread_local! {
    /// The windows whose caret timer runs now (`caret_follow`).
    static BLINKING: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
}

/// Shows the caret and starts its blinking afresh, at Windows' rate (unless blinking is off).
fn restart_caret(hwnd: HWND) {
    // SAFETY: a plain query; our own window's timer.
    unsafe {
        KillTimer(hwnd, CARET);
        let blink = GetCaretBlinkTime();
        if blink != 0 && blink != u32::MAX {
            SetTimer(hwnd, CARET, blink, None);
        }
    }
    BLINKING.with(|b| {
        let mut b = b.borrow_mut();
        if !b.contains(&(hwnd as usize)) {
            b.push(hwnd as usize);
        }
    });
}

/// The caret's timer runs only while a caret is really shown: the form has one (a text field or a
/// rename box with the keyboard) and the window has the keyboard. Started (the caret on, afresh)
/// when that begins, stopped when it ends; asked after every message the window handled and after
/// `update`. Before the redraw job of 2026-12-06 every kit window ran it from its opening and was
/// painted whole at each blink, caret or not.
fn caret_follow<H: Hosted>(hwnd: HWND) {
    // SAFETY: a plain query.
    let focused = unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::GetFocus() } == hwnd;
    let Some(caret) = lift::<H, bool>(|host| host.hosted.form().has_caret()) else { return };
    let need = focused && caret;
    let running = BLINKING.with(|b| b.borrow().contains(&(hwnd as usize)));
    if need && !running {
        let turned_on = lift::<H, bool>(|host| {
            let was = host.caret_on;
            host.caret_on = true;
            host.hosted.form_mut().blink(true);
            !was
        });
        if turned_on == Some(true) {
            // SAFETY: our own window.
            unsafe { InvalidateRect(hwnd, null(), 0) };
        }
        restart_caret(hwnd);
    } else if !need && running {
        stop_caret(hwnd);
    }
}

/// Stops a window's caret timer.
fn stop_caret(hwnd: HWND) {
    // SAFETY: our own window's timer.
    unsafe { KillTimer(hwnd, CARET) };
    BLINKING.with(|b| b.borrow_mut().retain(|&h| h != hwnd as usize));
}

thread_local! {
    /// What a program asked to be told after every message one of this thread's kit windows
    /// handled (`after_each_message`), and whether it is being told now.
    static AFTER_MESSAGE: Cell<Option<fn()>> = const { Cell::new(None) };
    static TELLING: Cell<bool> = const { Cell::new(false) };
}

/// `f` is called after every message any kit window of this thread handled (not WM_PAINT), never
/// within itself: a program that keeps a timer only while it needs it looks again then (the folder
/// windows' tick, the redraw job of 2026-12-06).
pub fn after_each_message(f: fn()) {
    AFTER_MESSAGE.with(|a| a.set(Some(f)));
}

thread_local! {
    static ACTIVATION_SEEN: Cell<bool> = const { Cell::new(false) };
}

/// Whether one of this thread's kit windows heard WM_ACTIVATE, WM_NCACTIVATE or WM_ACTIVATEAPP since
/// the last call: the windows in front may be changing (the folder program looks at its windows'
/// active state for a moment then: the review of 2026-12-06, finding 3).
pub fn activation_seen() -> bool {
    ACTIVATION_SEEN.with(|a| a.replace(false))
}

fn tell_after_message() {
    let Some(f) = AFTER_MESSAGE.with(Cell::get) else { return };
    if TELLING.with(|t| t.replace(true)) {
        return;
    }
    f();
    TELLING.with(|t| t.set(false));
}

/// Windows' virtual key as the kit's key.
fn key_of(vk: u16) -> Key {
    match vk {
        VK_TAB => Key::Tab,
        VK_RETURN => Key::Enter,
        VK_ESCAPE => Key::Escape,
        VK_SPACE => Key::Space,
        VK_UP => Key::Up,
        VK_DOWN => Key::Down,
        VK_LEFT => Key::Left,
        VK_RIGHT => Key::Right,
        VK_HOME => Key::Home,
        VK_END => Key::End,
        VK_PRIOR => Key::PageUp,
        VK_NEXT => Key::PageDown,
        VK_DELETE => Key::Delete,
        VK_F4 => Key::F4,
        VK_SHIFT | VK_CONTROL | VK_MENU => Key::Modifier,
        other => Key::Other(other),
    }
}

/// Shift and Ctrl as held now (the mouse's Ctrl+click and Shift+click, and keys with Alt: there
/// Alt is part of the shortcut).
fn mods() -> Mods {
    // SAFETY: plain queries.
    unsafe { Mods { shift: GetKeyState(i32::from(VK_SHIFT)) < 0, ctrl: GetKeyState(i32::from(VK_CONTROL)) < 0 } }
}

/// Shift and Ctrl for a key without Alt (WM_KEYDOWN): Ctrl counts only while Alt is up
/// (`bevel_core::kit::shortcut_ctrl`, brief 97). AltGr is Ctrl and Alt together, and many
/// keyboards type letters with it (Polish ą ć ł ż ź, the Hungarian and Czech @): such a letter is
/// a letter, never Ctrl+X, C, V, Z, A or L, in a field or on the person's files.
fn key_mods() -> Mods {
    // SAFETY: a plain query.
    let alt = unsafe { GetKeyState(i32::from(VK_MENU)) } < 0;
    let held = mods();
    Mods { ctrl: bevel_core::kit::shortcut_ctrl(held.ctrl, alt), ..held }
}

/// The clipboard's text, if it has any (`crate::clipboard::text`: a few tries, never in tests).
pub fn clipboard_text() -> Option<String> {
    crate::clipboard::text()
}

thread_local! {
    /// The kit is letting go of the mouse itself (`own_release`): the WM_CAPTURECHANGED that
    /// Windows sends meanwhile is not the mouse taken away.
    static OWN_RELEASE: Cell<bool> = const { Cell::new(false) };
}

/// Lets go of this thread's mouse capture, as the kit's own doing.
fn own_release() {
    OWN_RELEASE.with(|r| r.set(true));
    // SAFETY: releasing our own capture.
    unsafe { ReleaseCapture() };
    OWN_RELEASE.with(|r| r.set(false));
}

/// Whether a WM_CAPTURECHANGED (`new_holder`: its lParam, the window that takes the mouse, or 0)
/// takes the mouse from a held part: another window took it, or Windows took it for none while
/// the kit was not letting go itself.
fn mouse_taken(new_holder: LPARAM, own_release: bool) -> bool {
    new_holder != 0 || !own_release
}

/// Carries out what a message left to do, with the window's state back in the list.
fn carry_out<H: Hosted>(hwnd: HWND, later: Todo<H>) {
    for item in later {
        match item {
            Later::Repaint => {
                // SAFETY: our own window.
                unsafe { InvalidateRect(hwnd, null(), 0) };
            }
            Later::RepaintPart(r) => {
                // SAFETY: our own window and a rectangle that lives through the call.
                unsafe { InvalidateRect(hwnd, &r, 0) };
            }
            Later::Reshape => reshape::<H>(hwnd),
            Later::Shape => shape::<H>(hwnd),
            Later::RestartCaret => {
                lift::<H, ()>(|host| {
                    host.caret_on = true;
                    host.hosted.form_mut().blink(true);
                });
                restart_caret(hwnd);
            }
            Later::Effect(Effect::Capture) => {
                // SAFETY: our own window; capture shows us the release even off the button.
                unsafe { SetCapture(hwnd) };
            }
            Later::Effect(Effect::Release) => own_release(),
            Later::Effect(Effect::MoveWindow) => {
                // SAFETY: the standard way to drag a borderless window by its title bar; then
                // where it went (Windows 98's title bar gradient follows the position).
                let mut r = RECT::default();
                own_release();
                unsafe {
                    SendMessageW(hwnd, WM_NCLBUTTONDOWN, HTCAPTION as usize, 0);
                    GetWindowRect(hwnd, &mut r);
                }
                let (scale, (ox, oy)) = lift::<H, _>(|host| (host.look.scale, host.origin)).unwrap_or((Scale::ONE, (0, 0)));
                update::<H>(|h| h.form_mut().set_screen(scale.old(r.left) + ox, scale.old(r.top) + oy));
            }
            Later::Effect(Effect::Paste) => {
                if let Some(text) = clipboard_text() {
                    update::<H>(|h| h.form_mut().paste(&text));
                }
            }
            // Cut or Copy: the person asked for it (brief 95); the text is never logged.
            Later::Effect(Effect::Copy) => {
                if let Some(text) = with::<H, _>(|h| h.form_mut().take_copy()).flatten() {
                    crate::clipboard::set_text(hwnd, &text);
                }
            }
            Later::Effect(Effect::FieldMenu) => field_menu::<H>(hwnd, false),
            Later::Effect(Effect::FieldMenuKey) => field_menu::<H>(hwnd, true),
            Later::Effect(Effect::Activate(part)) => H::activate(part),
            Later::Effect(Effect::Close) => {
                if CLOSE_FROM_OUTSIDE.with(|c| c.replace(false)) {
                    H::close_from_outside();
                } else {
                    H::request_close();
                }
            }
        }
    }
}

/// Opens the focused text field's right-click menu (brief 95): Windows' edit-box menu drawn by the
/// look's own popup menu (`menu::track`), at the pointer, or below the field when opened from the
/// keyboard (`Form::field_menu_at`); the chosen entry goes back to the form, and what it leaves
/// to do (Copy, Paste) is carried out here.
fn field_menu<H: Hosted>(hwnd: HWND, keyboard: bool) {
    let has_text = crate::clipboard::has_text();
    let Some((mut menu, at, look, origin)) =
        lift::<H, _>(|host| Some((host.hosted.form().field_menu(has_text)?, host.hosted.form().field_menu_at(), host.look.clone(), host.origin)))
            .flatten()
    else {
        return;
    };
    // Opened by the mouse, Windows 2000 underlined no access keys (95 and 98 always do; the
    // Reference PCs' captures, compared exactly).
    if !keyboard {
        menu.show_keys = look.theme.era.always_shows_keys();
    }
    let mut p = windows_sys::Win32::Foundation::POINT::default();
    let at = match at.filter(|_| keyboard) {
        Some((x, y)) => {
            let mut r = RECT::default();
            // SAFETY: our own window.
            unsafe { GetWindowRect(hwnd, &mut r) };
            (r.left + look.scale.len(origin.0 + x), r.top + look.scale.len(origin.1 + y))
        }
        None => {
            // SAFETY: a plain query.
            unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut p) };
            (p.x, p.y)
        }
    };
    let above = keyboard.then_some(at.1);
    let request = crate::menu::Request { owner: hwnd, menu, style: bevel_core::paint::MenuStyle::Popup, at, above, titles: &[] };
    let ended = crate::menu::track(&look, request);
    if let crate::menu::Outcome::Chosen(index) = ended.outcome {
        let effects = with::<H, _>(|h| h.form_mut().field_menu_chosen(index)).unwrap_or_default();
        update::<H>(|_| {});
        carry_out::<H>(hwnd, effects.into_iter().map(Later::Effect).collect());
    }
    if let Some(msg) = ended.pending {
        crate::menu::dispatch(&msg);
    }
}

/// What the window procedure needs of a window kind, without knowing it.
struct KnownKind {
    id: TypeId,
    message: fn(HWND, u32, WPARAM, LPARAM) -> Option<LRESULT>,
    look_changed: fn(),
    /// After a change of look: what follows every other message (ollow_all).
    follow: fn(),
    /// The stamp of the last change of look this kind followed (`tell_programs_look_changed`;
    /// 0: none yet): each window of the kind hears the message, the kind follows it once.
    last_look: Cell<usize>,
}

/// Whether a change of look stamped `stamp` is new to a kind that last followed `last` (and notes
/// it): every window of the kind gets the message, and the kind's `look_changed` updates all its
/// windows, so only the first message of a stamp is followed (an outside review of 2026-12-12,
/// fifth round, item 8: ten folder windows made a hundred retheme passes). A message without a
/// stamp (0, an older bar's) is always followed.
fn first_look(last: &Cell<usize>, stamp: usize) -> bool {
    stamp == 0 || last.replace(stamp) != stamp
}

/// A new stamp for one change of look: this process's id and a count, never 0.
fn next_look_stamp() -> usize {
    static COUNT: AtomicU32 = AtomicU32::new(0);
    // SAFETY: a plain query.
    let pid = unsafe { GetCurrentProcessId() } as usize;
    (pid << 32) | (COUNT.fetch_add(1, Ordering::Relaxed).wrapping_add(1).max(1) as usize)
}

thread_local! {
    static KINDS: RefCell<Vec<KnownKind>> = const { RefCell::new(Vec::new()) };
}

/// Makes window kind `H` known to the window procedure (once, before its first `open`).
pub fn register<H: Hosted>() {
    let id = TypeId::of::<H>();
    KINDS.with(|k| {
        let mut k = k.borrow_mut();
        if !k.iter().any(|kind| kind.id == id) {
            k.push(KnownKind { id, message: message::<H>, look_changed: H::look_changed, follow: follow_all::<H>, last_look: Cell::new(0) });
        }
    });
}

/// One message to a window of kind `H`.
fn message<H: Hosted>(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
    // This window is the one of its kind every call by kind acts on while it handles this.
    let _scope = Scope::enter(TypeId::of::<H>(), hwnd);
    if msg == WM_PAINT {
        let _kit_paint = perf::timer(Metric::KitPaint);
        let mut ps = PAINTSTRUCT::default();
        // Asked before BeginPaint, which empties the update region.
        let exact = lift::<H, bool>(|host| host.update_is_parts(hwnd)).unwrap_or(false);
        // SAFETY: paired BeginPaint/EndPaint on our own window.
        let hdc = unsafe { BeginPaint(hwnd, &mut ps) };
        // A minimized window shows nothing: it paints nothing, so its pictures stay given back.
        // SAFETY: a plain query of our own window.
        if unsafe { IsIconic(hwnd) } == 0 {
            lift::<H, ()>(|host| {
                host.paint(exact, ps.rcPaint, |fb, src, x, y| crate::util::blit_region(hdc, fb, src, x, y));
            });
        }
        // SAFETY: see above.
        unsafe { EndPaint(hwnd, &ps) };
        return Some(0);
    }
    if msg == WM_ERASEBKGND {
        return Some(1);
    }
    let (answer, later) = lift::<H, _>(|host| host.message(msg, wparam, lparam))?;
    carry_out::<H>(hwnd, later);
    rest_timers::<H>(hwnd);
    caret_follow::<H>(hwnd);
    tell_after_message();
    if matches!(msg, WM_EXITSIZEMOVE | WM_DISPLAYCHANGE)
        || (msg == WM_SETTINGCHANGE && wparam as u32 == SPI_SETWORKAREA)
        || (msg == WM_SIZE && wparam as u32 == SIZE_RESTORED)
    {
        H::placement_changed(hwnd);
    }
    answer
}

/// After a change of look, for every window of kind `H`: its own timers and its caret follow what
/// it needs now, as after any message it handled (`message`).
fn follow_all<H: Hosted>() {
    for hwnd in windows::<H>() {
        let _scope = Scope::enter(TypeId::of::<H>(), hwnd);
        rest_timers::<H>(hwnd);
        caret_follow::<H>(hwnd);
    }
}

thread_local! {
    /// The windows' own timers that rest now (window, timer id): stopped because their window does
    /// not need them (`Hosted::timer_needed`).
    static RESTING: RefCell<Vec<(usize, usize)>> = const { RefCell::new(Vec::new()) };
}

/// After every message a window of kind `H` handled: each of its own timers runs only while the
/// window needs it (the audit of 2026-12-02, finding 8: Calculator's, Minesweeper's and
/// Solitaire's ran all the time, whatever happened). Anything that makes a timer needed comes
/// through a message to the window (a click, a key, a command), so it starts again at once.
fn rest_timers<H: Hosted>(hwnd: HWND) {
    if H::timers().is_empty() {
        return;
    }
    let Some(needed) = lift::<H, Vec<(usize, u32, bool)>>(|host| H::timers().iter().map(|&(id, ms)| (id, ms, host.hosted.timer_needed(id))).collect())
    else {
        return;
    };
    for (id, ms, need) in needed {
        let key = (hwnd as usize, id);
        let running = !RESTING.with(|r| r.borrow().contains(&key));
        match bevel_core::idle_tick::change(running, need) {
            Some(true) => {
                // SAFETY: our own window's timer.
                unsafe { SetTimer(hwnd, id, ms, None) };
                RESTING.with(|r| r.borrow_mut().retain(|k| *k != key));
            }
            Some(false) => {
                // SAFETY: our own window's timer.
                unsafe { KillTimer(hwnd, id) };
                RESTING.with(|r| r.borrow_mut().push(key));
            }
            None => {}
        }
    }
}

thread_local! {
    /// The program window of this thread that last took the person's input (`kit_proc`): the
    /// clipboard's owner for a Cut.
    static CUT_OWNER: Cell<usize> = const { Cell::new(0) };
}

/// The core's clipboard writer for Cut (`bevel_core::edit::set_clipboard_writer`): the text on the
/// clipboard for the window that took the input, true when it is there. A Cut takes its text away
/// only then (an outside audit of 2026-12-03). The text is never logged.
fn cut_writer(text: &str) -> bool {
    let owner = CUT_OWNER.with(Cell::get);
    owner != 0 && crate::clipboard::set_text(owner as HWND, text)
}

/// For a window outside the kit with a field of the core's (the classic desktop's rename box):
/// a Cut that follows writes the clipboard for `owner` first and takes the text away only then.
pub fn cut_for(owner: HWND) {
    CUT_OWNER.with(|o| o.set(owner as usize));
    bevel_core::edit::set_clipboard_writer(Some(cut_writer));
}

/// The window procedure of every kit window.
///
/// # Safety
/// Called by Windows as the window procedure of `KIT_CLASS` windows.
pub unsafe extern "system" fn kit_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // Windows asks for the client bounds during CreateWindowExW, before the host is
    // registered. A sizing frame enables native resizing, but the form paints its pixels.
    // SAFETY: read the style of the window whose procedure Windows is calling.
    if msg == WM_NCCALCSIZE && unsafe { GetWindowLongW(hwnd, GWL_STYLE) } as u32 & WS_THICKFRAME != 0 {
        return 0;
    }
    // A maximized window with a sizing frame goes exactly to its screen's work area, never the
    // whole screen (issue 59), whatever Windows made of WM_GETMINMAXINFO; handled on as before.
    // SAFETY: read the style of the window whose procedure Windows is calling.
    if msg == WM_WINDOWPOSCHANGING && unsafe { GetWindowLongW(hwnd, GWL_STYLE) } as u32 & WS_THICKFRAME != 0 {
        keep_maximized_in_place(hwnd, lparam);
    }
    // Come forward among the windows (a click, a dialog shown): the bar's Monitor Lines go back
    // above it (`on_top`; brief 102). Handled on as before.
    if msg == windows_sys::Win32::UI::WindowsAndMessaging::WM_WINDOWPOSCHANGED {
        crate::on_top::pos_changed(lparam);
    }
    let kind = WINDOWS.with(|w| w.borrow().iter().find(|s| s.hwnd == hwnd).map(|s| s.kind));
    // A window of this thread hears of an activation (`activation_seen`).
    if kind.is_some() && matches!(msg, WM_ACTIVATE | WM_NCACTIVATE | windows_sys::Win32::UI::WindowsAndMessaging::WM_ACTIVATEAPP) {
        ACTIVATION_SEEN.with(|a| a.set(true));
    }
    // The person's input reaches one of this thread's windows: a Cut it leads to puts its text on
    // the clipboard for that window's program window (`cut_writer`).
    if kind.is_some()
        && matches!(msg, WM_KEYDOWN | WM_SYSKEYDOWN | WM_CHAR | WM_SYSCHAR | WM_LBUTTONDOWN | WM_RBUTTONDOWN | windows_sys::Win32::UI::WindowsAndMessaging::WM_COMMAND)
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{GA_ROOTOWNER, GetAncestor};
        // SAFETY: a plain query of the window Windows is calling about.
        let root = unsafe { GetAncestor(hwnd, GA_ROOTOWNER) };
        CUT_OWNER.with(|o| o.set(if root.is_null() { hwnd } else { root } as usize));
        bevel_core::edit::set_clipboard_writer(Some(cut_writer));
    }
    let known = kind.and_then(|id| {
        KINDS.with(|k| k.borrow().iter().find(|kind| kind.id == id).map(|kind| (kind.message, kind.look_changed, kind.follow)))
    });
    if let Some((_, look_changed, follow)) = known
        && msg >= 0xC000
        && msg == look_changed_message()
    {
        // Once per change of look and kind, however many of its windows hear it (`first_look`).
        let first = kind.is_some_and(|id| KINDS.with(|k| k.borrow().iter().find(|x| x.id == id).is_some_and(|x| first_look(&x.last_look, wparam))));
        if first {
            look_changed();
            // What follows every other message follows this one too (the review of 2026-12-06,
            // finding 2: a folder window's tree rows left to read waited for the next message).
            follow();
            tell_after_message();
        }
        return 0;
    }
    if let Some(answer) = known.and_then(|(handle, _, _)| handle(hwnd, msg, wparam, lparam)) {
        return answer;
    }
    if msg == WM_PAINT && kind.is_some() {
        log("a kit window could not paint (its state was busy); it paints again next time");
    }
    // A sizing frame's window going behind or coming to the front (a menu of its own taking
    // the focus and giving it back, say): Windows' default handling would paint today's sizing
    // frame, in the system's 3-D colors, over the window's outer pixels until the form paints
    // again, a visible flash at the edges. lParam -1 keeps the default handling (the answer
    // that lets the activation change) without that painting: the form draws every pixel
    // itself and shows its own active or inactive title bar.
    // SAFETY: read the style of the window whose procedure Windows is calling.
    let lparam = if msg == WM_NCACTIVATE && unsafe { GetWindowLongW(hwnd, GWL_STYLE) } as u32 & WS_THICKFRAME != 0 {
        -1
    } else {
        lparam
    };
    // SAFETY: default handling for everything else.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

/// A rectangle as the core's rules take it.
fn edges(r: RECT) -> bevel_core::start_failure::Edges {
    bevel_core::start_failure::Edges { left: r.left, top: r.top, right: r.right, bottom: r.bottom }
}

/// WM_WINDOWPOSCHANGING (`lparam` its WINDOWPOS) for a kit window with a sizing frame: while it is
/// maximized, any change of its place or size puts it at `bevel_core::maximized::place` for the
/// screen it is going to (GitHub issue 59). Windows reads WM_GETMINMAXINFO's answer as if for the
/// main screen and adjusts it for others, and a window whose state was busy at that moment got
/// Windows' own default (the whole screen for a window without a caption); this is the one place
/// that decides, in the screen's own pixels. A window being restored or minimized is not maximized
/// any more when this comes, and a change of its place among the windows alone is left as it is.
fn keep_maximized_in_place(hwnd: HWND, lparam: LPARAM) {
    use windows_sys::Win32::Graphics::Gdi::MonitorFromRect;
    use windows_sys::Win32::UI::WindowsAndMessaging::{SWP_NOMOVE, SWP_NOSIZE, WINDOWPOS};
    if lparam == 0 {
        return;
    }
    // SAFETY: Windows passes a WINDOWPOS with WM_WINDOWPOSCHANGING, valid and writable during the
    // message; plain queries of our own window and of the screens.
    unsafe {
        if IsZoomed(hwnd) == 0 || IsIconic(hwnd) != 0 {
            return;
        }
        let pos = &mut *(lparam as *mut WINDOWPOS);
        if pos.flags & SWP_NOMOVE != 0 && pos.flags & SWP_NOSIZE != 0 {
            return;
        }
        let mut now = RECT::default();
        GetWindowRect(hwnd, &mut now);
        let (x, y) = if pos.flags & SWP_NOMOVE != 0 { (now.left, now.top) } else { (pos.x, pos.y) };
        let (w, h) = if pos.flags & SWP_NOSIZE != 0 { (now.right - now.left, now.bottom - now.top) } else { (pos.cx, pos.cy) };
        let going = RECT { left: x, top: y, right: x + w.max(1), bottom: y + h.max(1) };
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        if GetMonitorInfoW(MonitorFromRect(&going, MONITOR_DEFAULTTONEAREST), &mut info) == 0 {
            return;
        }
        let place = bevel_core::maximized::place(edges(info.rcMonitor), edges(info.rcWork));
        pos.x = place.left;
        pos.y = place.top;
        pos.cx = place.width();
        pos.cy = place.height();
        pos.flags &= !(SWP_NOMOVE | SWP_NOSIZE);
    }
}

/// Whether `hwnd` is a window of this class (any program's).
pub fn is_kit_window(hwnd: HWND) -> bool {
    let mut buf = [0u16; 64];
    // SAFETY: the buffer length is passed.
    let n = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) }.max(0) as usize;
    String::from_utf16_lossy(&buf[..n]) == KIT_CLASS
}

/// Whether the keyboard, leaving the kit window (WM_KILLFOCUS), went to a window inside it:
/// `named_child` is whether the window Windows named is a child (`None`: Windows named none, as
/// it may when the web engine of another process takes the keyboard), `still_in_front` whether
/// the kit window is still the one in front (the keyboard then stayed inside it).
fn keyboard_went_inside(named_child: Option<bool>, still_in_front: bool) -> bool {
    named_child.unwrap_or(still_in_front)
}

#[cfg(test)]
mod focus_tests {
    use super::keyboard_went_inside;

    #[test]
    fn the_field_lets_go_when_the_keyboard_goes_into_the_window() {
        // The review of brief 126, 9: a named child, or no window named while the kit window
        // stays in front (WebView2's window), is inside; another program's window is not.
        assert!(keyboard_went_inside(Some(true), true));
        assert!(keyboard_went_inside(Some(true), false));
        assert!(keyboard_went_inside(None, true), "no window named, still in front: the page took it");
        assert!(!keyboard_went_inside(None, false), "another program came in front: the field keeps it");
        assert!(!keyboard_went_inside(Some(false), true), "a window outside");
    }
}

#[cfg(test)]
mod look_tests {
    use super::*;

    struct Folders;
    struct Other;

    thread_local! {
        static FOLLOWED: Cell<(u32, u32)> = const { Cell::new((0, 0)) };
    }

    fn folders_followed() {
        FOLLOWED.with(|f| f.set((f.get().0 + 1, f.get().1)));
    }

    fn other_followed() {
        FOLLOWED.with(|f| f.set((f.get().0, f.get().1 + 1)));
    }

    fn no_message(_: HWND, _: u32, _: WPARAM, _: LPARAM) -> Option<LRESULT> {
        None
    }

    fn nothing() {}

    /// The fifth round's item 8: ten windows of one kind (a program's folder windows) and one of
    /// another each hear the change of look (the window procedure, as Windows calls it for the
    /// posted message); each kind's `look_changed`, which updates all its windows, runs ONCE per
    /// change, and again for the next change. No window is made: the windows are entries of the
    /// kit's own table, the kinds registered as `register` does.
    #[test]
    fn a_change_of_look_updates_each_kind_once_however_many_windows() {
        let kinds = [(TypeId::of::<Folders>(), folders_followed as fn()), (TypeId::of::<Other>(), other_followed as fn())];
        KINDS.with(|k| {
            for (id, look_changed) in kinds {
                k.borrow_mut().push(KnownKind { id, message: no_message, look_changed, follow: nothing, last_look: Cell::new(0) });
            }
        });
        let windows: Vec<HWND> = (0..11).map(|n| (0x7000_0000usize + n * 16) as HWND).collect();
        WINDOWS.with(|w| {
            for (n, &hwnd) in windows.iter().enumerate() {
                let kind = if n < 10 { kinds[0].0 } else { kinds[1].0 };
                w.borrow_mut().push(Slot { hwnd, kind, host: None });
            }
        });
        let message = look_changed_message();
        let tell = |stamp: usize| {
            for &hwnd in &windows {
                // SAFETY: the kit's procedure, called as Windows would for a posted message; these
                // windows are table entries only, and the message touches no window.
                assert_eq!(unsafe { kit_proc(hwnd, message, stamp, 0) }, 0);
            }
        };
        let first = next_look_stamp();
        tell(first);
        assert_eq!(FOLLOWED.with(Cell::get), (1, 1), "each kind once for eleven windows");
        let second = next_look_stamp();
        assert_ne!(first, second);
        tell(second);
        assert_eq!(FOLLOWED.with(Cell::get), (2, 2), "and once again for the next change");
        // An older bar's message carries no stamp: followed every time, as before.
        tell(0);
        assert_eq!(FOLLOWED.with(Cell::get), (12, 3));
        WINDOWS.with(|w| w.borrow_mut().retain(|s| !windows.contains(&s.hwnd)));
        KINDS.with(|k| k.borrow_mut().retain(|x| x.id != kinds[0].0 && x.id != kinds[1].0));
    }
}

#[cfg(test)]
mod capture_tests {
    use super::mouse_taken;

    /// A held part is let go when another window takes the mouse, and when Windows takes it for
    /// no window (Alt+Tab, the Windows key, a message box); not when the kit lets go itself
    /// (brief 90).
    #[test]
    fn a_held_part_is_let_go_when_windows_takes_the_mouse() {
        assert!(mouse_taken(0x1234, false), "another window took it");
        assert!(mouse_taken(0x1234, true), "another window, even while the kit lets go");
        assert!(mouse_taken(0, false), "Windows took it for no window");
        assert!(!mouse_taken(0, true), "the kit's own letting go");
    }
}
