//! The prototype's X11 windows: the bar as a dock along the bottom of the screen
//! and its Start menu (plus the Programs cascade) as override-redirect popups
//! above it, all painted by the core and put on screen with `XPutImage`. It
//! talks to libX11 directly (a handful of calls), so the prototype pulls in no
//! windowing crate; a shipped build will decide between this, xcb and
//! Wayland's layer-shell (see README.md).
//!
//! Real data (v2): the Start menu lists the system's `.desktop` programs
//! (`apps`) and choosing one launches it; the Programs / All Programs entry
//! opens a cascade with every program. The task buttons are the window
//! manager's windows, read the EWMH way (`_NET_CLIENT_LIST`, `_NET_WM_NAME`,
//! `_NET_ACTIVE_WINDOW`, `_NET_WM_STATE`, `_NET_WM_ICON`), refreshed on
//! `PropertyNotify` and a slow poll; clicking a task activates its window
//! (a `_NET_ACTIVE_WINDOW` client message) or iconifies it when already
//! active. The clock ticks once a minute. The tray is the session's real
//! StatusNotifier items over D-Bus (`tray`), the bar acting as watcher
//! when nobody else does; the demo tray stands only with no bus or no
//! items, and says so in the log. Program pictures are the apps' real
//! icons from the icon theme (`icons`).
//!
//! Input: real mouse motion/button and keyboard events. Hover lights the
//! XP/Vista/7 parts the core tracks (`Bar::pointer`); the classic looks do
//! not light up under the pointer, as the originals did not. Clicking Start
//! (or the orb, or pressing Super) opens the era's Start menu; hovering
//! Programs opens its cascade; arrows move the highlight, Right opens the
//! cascade, Left/Esc closes it first, Enter or a click chooses. While the
//! menu is open the pointer and keyboard are grabbed, the way real menus do
//! it, so a click anywhere else reaches the menu and closes it.
//!
//! Residence (v4): the bar reserves its strip the EWMH way
//! (`_NET_WM_STRUT_PARTIAL` plus the legacy `_NET_WM_STRUT`, on all desktops,
//! skip-taskbar/pager, sticky), on the monitor `--monitor` names (XRandR,
//! loaded at run time; the whole screen when XRandR is not there to ask),
//! so maximized windows stop above it. `WM_NORMAL_HINTS` pins position/size
//! with SouthWest gravity, `_NET_WM_STATE_ABOVE` keeps it over the desktop's
//! own panel, and a ConfigureNotify re-anchor puts it back if KWin moves it.
//! `--no-strut` turns the reservation
//! off. The strut arithmetic itself is `src/strut.rs`, unit-tested.
//!
//! `--selftest` drives the same event path with synthetic XTest input and
//! screenshots each step, which is how input is proved under Xvfb. Xvfb has
//! no window manager, so nobody maintains `_NET_CLIENT_LIST` there: in
//! selftest mode only, the bar also plays a minimal EWMH window manager
//! (client list, active window, iconify) so the real reading/activation
//! path is what gets exercised. On a real desktop the window manager does
//! that job and the stub never runs.

use std::ffi::{c_char, c_int, c_uchar, c_uint, c_ulong, c_void, CString};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI32, Ordering};
use std::time::{Duration, Instant};

use bevel_core::fb::{Framebuffer, Icon, Rect};
use bevel_core::layout::BarLayout;
use bevel_core::paint::{Bar, Pinned, Task, TaskState};
use bevel_core::theme::BarStyle;

use crate::apps::{self, DesktopApp};
use crate::shell::{clean_label, hit_bar, pointer_part, step_hover, BarHit};
use crate::startmenu::MenuAction;
use crate::tray::{Tray, TrayClick};
use crate::strut::Monitor;
use crate::{demo, icons, render_bar_state, render_cascade, render_context_menu, render_menu, strut, tray, write_png, Look, MenuRender};

type Display = c_void;
type Window = c_ulong;
type Atom = c_ulong;
type Gc = *mut c_void;
type Visual = c_void;

#[repr(C)]
struct XWindowAttributes {
    x: c_int,
    y: c_int,
    width: c_int,
    height: c_int,
    border_width: c_int,
    depth: c_int,
    visual: *mut Visual,
    root: Window,
    class: c_int,
    bit_gravity: c_int,
    win_gravity: c_int,
    backing_store: c_int,
    backing_planes: c_ulong,
    backing_pixel: c_ulong,
    save_under: c_int,
    colormap: c_ulong,
    map_installed: c_int,
    map_state: c_int,
    all_event_masks: i64,
    your_event_mask: i64,
    do_not_propagate_mask: i64,
    override_redirect: c_int,
    screen: *mut c_void,
}

/// libX11's `XSetWindowAttributes` (only `override_redirect` is set, for menus).
#[repr(C)]
struct XSetWindowAttributes {
    background_pixmap: c_ulong,
    background_pixel: c_ulong,
    border_pixmap: c_ulong,
    border_pixel: c_ulong,
    bit_gravity: c_int,
    win_gravity: c_int,
    backing_store: c_int,
    backing_planes: c_ulong,
    backing_pixel: c_ulong,
    save_under: c_int,
    event_mask: i64,
    do_not_propagate_mask: i64,
    override_redirect: c_int,
    colormap: c_ulong,
    cursor: c_ulong,
}

/// The head of libX11's `XImage` (the function table after it is not touched).
#[repr(C)]
struct XImage {
    width: c_int,
    height: c_int,
    xoffset: c_int,
    format: c_int,
    data: *mut c_char,
    byte_order: c_int,
    bitmap_unit: c_int,
    bitmap_bit_order: c_int,
    bitmap_pad: c_int,
    depth: c_int,
    bytes_per_line: c_int,
    bits_per_pixel: c_int,
    red_mask: c_ulong,
    green_mask: c_ulong,
    blue_mask: c_ulong,
    obdata: *mut c_char,
}

#[link(name = "X11")]
unsafe extern "C" {
    fn XOpenDisplay(name: *const c_char) -> *mut Display;
    fn XCloseDisplay(display: *mut Display) -> c_int;
    fn XDefaultRootWindow(display: *mut Display) -> Window;
    fn XDefaultScreen(display: *mut Display) -> c_int;
    fn XGetWindowAttributes(display: *mut Display, window: Window, attrs: *mut XWindowAttributes) -> c_int;
    fn XCreateSimpleWindow(
        display: *mut Display,
        parent: Window,
        x: c_int,
        y: c_int,
        width: c_uint,
        height: c_uint,
        border_width: c_uint,
        border: c_ulong,
        background: c_ulong,
    ) -> Window;
    fn XDestroyWindow(display: *mut Display, window: Window) -> c_int;
    fn XChangeWindowAttributes(display: *mut Display, window: Window, valuemask: c_ulong, attrs: *mut XSetWindowAttributes) -> c_int;
    fn XStoreName(display: *mut Display, window: Window, name: *const c_char) -> c_int;
    fn XInternAtom(display: *mut Display, name: *const c_char, only_if_exists: c_int) -> Atom;
    fn XChangeProperty(
        display: *mut Display,
        window: Window,
        property: Atom,
        type_: Atom,
        format: c_int,
        mode: c_int,
        data: *const c_uchar,
        nelements: c_int,
    ) -> c_int;
    fn XGetWindowProperty(
        display: *mut Display,
        window: Window,
        property: Atom,
        long_offset: i64,
        long_length: i64,
        delete: c_int,
        req_type: Atom,
        actual_type: *mut Atom,
        actual_format: *mut c_int,
        nitems: *mut c_ulong,
        bytes_after: *mut c_ulong,
        prop: *mut *mut c_uchar,
    ) -> c_int;
    fn XDeleteProperty(display: *mut Display, window: Window, property: Atom) -> c_int;
    fn XFree(data: *mut c_void) -> c_int;
    fn XSelectInput(display: *mut Display, window: Window, mask: i64) -> c_int;
    fn XMapWindow(display: *mut Display, window: Window) -> c_int;
    fn XMoveResizeWindow(display: *mut Display, window: Window, x: c_int, y: c_int, width: c_uint, height: c_uint) -> c_int;
    fn XUnmapWindow(display: *mut Display, window: Window) -> c_int;
    fn XRaiseWindow(display: *mut Display, window: Window) -> c_int;
    fn XQueryPointer(display: *mut Display, window: Window, root_return: *mut Window, child_return: *mut Window, root_x: *mut c_int, root_y: *mut c_int, win_x: *mut c_int, win_y: *mut c_int, mask_return: *mut c_uint) -> c_int;
    fn XIconifyWindow(display: *mut Display, window: Window, screen: c_int) -> c_int;
    fn XSendEvent(display: *mut Display, window: Window, propagate: c_int, event_mask: i64, event: *mut [u8; 192]) -> c_int;
    fn XCreateGC(display: *mut Display, drawable: Window, valuemask: c_ulong, values: *mut c_void) -> Gc;
    fn XSetForeground(display: *mut Display, gc: Gc, foreground: c_ulong) -> c_int;
    fn XFillRectangle(display: *mut Display, drawable: Window, gc: Gc, x: c_int, y: c_int, width: c_uint, height: c_uint) -> c_int;
    fn XCreateImage(
        display: *mut Display,
        visual: *mut Visual,
        depth: c_uint,
        format: c_int,
        offset: c_int,
        data: *mut c_char,
        width: c_uint,
        height: c_uint,
        bitmap_pad: c_int,
        bytes_per_line: c_int,
    ) -> *mut XImage;
    fn XPutImage(
        display: *mut Display,
        drawable: Window,
        gc: Gc,
        image: *mut XImage,
        src_x: c_int,
        src_y: c_int,
        dst_x: c_int,
        dst_y: c_int,
        width: c_uint,
        height: c_uint,
    ) -> c_int;
    fn XGetImage(
        display: *mut Display,
        drawable: Window,
        x: c_int,
        y: c_int,
        width: c_uint,
        height: c_uint,
        plane_mask: c_ulong,
        format: c_int,
    ) -> *mut XImage;
    fn XDestroyImage(image: *mut XImage) -> c_int;
    fn XFlush(display: *mut Display) -> c_int;
    fn XSync(display: *mut Display, discard: c_int) -> c_int;
    fn XPending(display: *mut Display) -> c_int;
    fn XNextEvent(display: *mut Display, event: *mut [u8; 192]) -> c_int;
    fn XGrabPointer(
        display: *mut Display,
        grab_window: Window,
        owner_events: c_int,
        event_mask: c_uint,
        pointer_mode: c_int,
        keyboard_mode: c_int,
        confine_to: Window,
        cursor: c_ulong,
        time: c_ulong,
    ) -> c_int;
    fn XUngrabPointer(display: *mut Display, time: c_ulong) -> c_int;
    fn XGrabKeyboard(display: *mut Display, grab_window: Window, owner_events: c_int, pointer_mode: c_int, keyboard_mode: c_int, time: c_ulong) -> c_int;
    fn XUngrabKeyboard(display: *mut Display, time: c_ulong) -> c_int;
    fn XGrabKey(
        display: *mut Display,
        keycode: c_int,
        modifiers: c_uint,
        grab_window: Window,
        owner_events: c_int,
        pointer_mode: c_int,
        keyboard_mode: c_int,
    ) -> c_int;
    fn XSetInputFocus(display: *mut Display, focus: Window, revert_to: c_int, time: c_ulong) -> c_int;
    fn XKeysymToKeycode(display: *mut Display, keysym: c_ulong) -> c_uchar;
    fn XGetAtomName(display: *mut Display, atom: Atom) -> *mut c_char;
    fn XLookupKeysym(event: *mut [u8; 192], index: c_int) -> c_ulong;
    fn XSetErrorHandler(handler: Option<extern "C" fn(*mut Display, *mut c_void) -> c_int>) -> Option<extern "C" fn(*mut Display, *mut c_void) -> c_int>;
}

// Synthetic input for `--selftest` only: libXtst is loaded at run time
// (dlopen), so the bar itself never links it and a machine without the XTest
// library still runs the bar; only `--selftest` needs it.
type FakeMotion = unsafe extern "C" fn(*mut Display, c_int, c_int, c_int, c_ulong) -> c_int;
type FakeButton = unsafe extern "C" fn(*mut Display, c_uint, c_int, c_ulong) -> c_int;
type FakeKey = unsafe extern "C" fn(*mut Display, c_uint, c_int, c_ulong) -> c_int;

struct XTest {
    motion: FakeMotion,
    button: FakeButton,
    key: FakeKey,
}

unsafe extern "C" {
    fn dlopen(filename: *const c_char, flag: c_int) -> *mut c_void;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
    fn kill(pid: i32, sig: i32) -> i32;
}

fn load_xtest() -> Result<XTest, String> {
    // SAFETY: plain dlopen/dlsym; the library stays loaded for the process, and
    // each symbol is transmuted to the signature libXtst documents for it.
    unsafe {
        let handle = dlopen(c"libXtst.so.6".as_ptr(), 1); // RTLD_LAZY
        if handle.is_null() {
            return Err("--selftest needs libXtst.so.6 (the XTest library), which was not found".into());
        }
        let sym = |name: &std::ffi::CStr| -> Result<*mut c_void, String> {
            let ptr = dlsym(handle, name.as_ptr());
            if ptr.is_null() {
                Err(format!("libXtst has no {}", name.to_string_lossy()))
            } else {
                Ok(ptr)
            }
        };
        Ok(XTest {
            motion: std::mem::transmute::<*mut c_void, FakeMotion>(sym(c"XTestFakeMotionEvent")?),
            button: std::mem::transmute::<*mut c_void, FakeButton>(sym(c"XTestFakeButtonEvent")?),
            key: std::mem::transmute::<*mut c_void, FakeKey>(sym(c"XTestFakeKeyEvent")?),
        })
    }
}

// Monitors for the strut: libXrandr is loaded at run time (dlopen), like
// libXtst, so a machine without it still runs the bar (on the whole
// screen as one monitor, and the log says so).
/// libXrandr's `XRRMonitorInfo`.
#[repr(C)]
struct XrrMonitorInfo {
    name: Atom,
    primary: c_int,
    automatic: c_int,
    noutput: c_int,
    x: c_int,
    y: c_int,
    width: c_int,
    height: c_int,
    mwidth: c_int,
    mheight: c_int,
    outputs: *mut c_ulong,
}

type GetMonitors = unsafe extern "C" fn(*mut Display, Window, c_int, *mut c_int) -> *mut XrrMonitorInfo;
type FreeMonitors = unsafe extern "C" fn(*mut XrrMonitorInfo);

/// The monitors XRandR reports, or `None` when libXrandr is missing or
/// answers nothing (the caller falls back to the whole screen).
unsafe fn randr_monitors(display: *mut Display, root: Window) -> Option<Vec<Monitor>> {
    // SAFETY: plain dlopen/dlsym; the library stays loaded for the process,
    // the monitor array is libXrandr's and freed with its own free, and
    // each name string is libX11's, freed with XFree after copying out.
    unsafe {
        let handle = dlopen(c"libXrandr.so.2".as_ptr(), 1); // RTLD_LAZY
        if handle.is_null() {
            return None;
        }
        let get: GetMonitors = std::mem::transmute(dlsym(handle, c"XRRGetMonitors".as_ptr()));
        let free: FreeMonitors = std::mem::transmute(dlsym(handle, c"XRRFreeMonitors".as_ptr()));
        if get as usize == 0 || free as usize == 0 {
            return None;
        }
        let mut count: c_int = 0;
        let infos = get(display, root, 1, &mut count);
        if infos.is_null() || count <= 0 {
            return None;
        }
        let mut monitors = Vec::new();
        for i in 0..count as isize {
            let info = &*infos.offset(i);
            if info.width <= 0 || info.height <= 0 {
                continue;
            }
            let name_ptr = XGetAtomName(display, info.name);
            let name = if name_ptr.is_null() {
                format!("monitor-{i}")
            } else {
                let name = std::ffi::CStr::from_ptr(name_ptr).to_string_lossy().into_owned();
                XFree(name_ptr as *mut c_void);
                name
            };
            monitors.push(Monitor {
                name,
                x: info.x,
                y: info.y,
                width: info.width,
                height: info.height,
                primary: info.primary != 0,
            });
        }
        free(infos);
        (!monitors.is_empty()).then_some(monitors)
    }
}

const Z_PIXMAP: c_int = 2;
const KEY_PRESS_MASK: i64 = 1 << 0;
const BUTTON_PRESS_MASK: i64 = 1 << 2;
const BUTTON_RELEASE_MASK: i64 = 1 << 3;
const ENTER_WINDOW_MASK: i64 = 1 << 4;
const LEAVE_WINDOW_MASK: i64 = 1 << 5;
const POINTER_MOTION_MASK: i64 = 1 << 6;
const EXPOSURE_MASK: i64 = 1 << 15;
const STRUCTURE_NOTIFY_MASK: i64 = 1 << 17;
const SUBSTRUCTURE_NOTIFY_MASK: i64 = 1 << 19;
const SUBSTRUCTURE_REDIRECT_MASK: i64 = 1 << 20;
const PROPERTY_CHANGE_MASK: i64 = 1 << 22;
const XA_ATOM: Atom = 4;
const XA_CARDINAL: Atom = 6;
const XA_WINDOW: Atom = 33;
const XA_STRING: Atom = 31;
const XA_WM_NAME: Atom = 39;
const XA_WM_CLASS: Atom = 67;
const PROP_MODE_REPLACE: c_int = 0;
const CW_OVERRIDE_REDIRECT: c_ulong = 1 << 9;
const GRAB_MODE_ASYNC: c_int = 1;
const ANY_MODIFIER: c_uint = 1 << 15;
const CURRENT_TIME: c_ulong = 0;

const KEY_PRESS: i32 = 2;
const BUTTON_PRESS: i32 = 4;
const BUTTON_RELEASE: i32 = 5;
const MOTION_NOTIFY: i32 = 6;
const LEAVE_NOTIFY: i32 = 8;
const EXPOSE: i32 = 12;
const DESTROY_NOTIFY: i32 = 17;
const UNMAP_NOTIFY: i32 = 18;
const MAP_NOTIFY: i32 = 19;
const PROPERTY_NOTIFY: i32 = 28;
const CLIENT_MESSAGE: i32 = 33;
const CONFIGURE_NOTIFY: i32 = 22;
const XA_WM_NORMAL_HINTS: Atom = 40;
const MOD1_MASK: c_uint = 1 << 3;
const MOD4_MASK: c_uint = 1 << 6;
const KEYSYM_B: c_ulong = 0x62;

const KEYSYM_ESCAPE: c_ulong = 0xFF1B;
const KEYSYM_RETURN: c_ulong = 0xFF0D;
const KEYSYM_LEFT: c_ulong = 0xFF51;
const KEYSYM_UP: c_ulong = 0xFF52;
const KEYSYM_RIGHT: c_ulong = 0xFF53;
const KEYSYM_DOWN: c_ulong = 0xFF54;
const KEYSYM_SUPER_L: c_ulong = 0xFFEB;
const KEYSYM_SUPER_R: c_ulong = 0xFFEC;

/// X errors (a refused Super grab on a desktop that already owns it, a window
/// that died while its properties were being read, say) are counted instead
/// of killing the bar, libX11's default.
static X_ERRORS: AtomicI32 = AtomicI32::new(0);
extern "C" fn count_error(_display: *mut Display, _event: *mut c_void) -> c_int {
    X_ERRORS.fetch_add(1, Ordering::Relaxed);
    0
}

/// One X event's fields the bar routes on, read out of libX11's `XEvent`
/// union (the button, motion and key events share this layout; the
/// map/unmap/destroy events put the child window at offset 40, a
/// PropertyNotify its atom there, a ClientMessage its type at 40 and its
/// data longs from 56).
struct Event {
    kind: i32,
    window: Window,
    window2: Window,
    x: i32,
    y: i32,
    x_root: i32,
    y_root: i32,
    /// The button number, or the keycode for a key event.
    code: u32,
    /// ClientMessage: the message type atom. PropertyNotify: the atom.
    atom: Atom,
    /// ClientMessage data longs.
    data: [i64; 2],
    /// ConfigureNotify geometry (x, y, width, height at offsets 48..64).
    cfg: [i32; 4],
}

fn parse_event(raw: &[u8; 192]) -> Event {
    let i32_at = |at: usize| i32::from_ne_bytes(raw[at..at + 4].try_into().unwrap());
    let u64_at = |at: usize| u64::from_ne_bytes(raw[at..at + 8].try_into().unwrap());
    Event {
        kind: i32_at(0),
        window: u64_at(32),
        window2: u64_at(40),
        x: i32_at(64),
        y: i32_at(68),
        x_root: i32_at(72),
        y_root: i32_at(76),
        code: u32::from_ne_bytes(raw[84..88].try_into().unwrap()),
        atom: u64_at(40),
        data: [u64_at(56) as i64, u64_at(64) as i64],
        cfg: [i32_at(48), i32_at(52), i32_at(56), i32_at(60)],
    }
}

/// The EWMH atoms the bar reads and writes, interned once.
#[derive(Clone, Copy)]
struct Atoms {
    client_list: Atom,
    active_window: Atom,
    wm_name: Atom,
    utf8_string: Atom,
    wm_icon: Atom,
    wm_state: Atom,
    state_hidden: Atom,
    state_demands: Atom,
    state_skip_taskbar: Atom,
    window_type: Atom,
    type_dock: Atom,
    type_desktop: Atom,
    type_normal: Atom,
    type_popup_menu: Atom,
    strut_partial: Atom,
    strut: Atom,
    wm_desktop: Atom,
    state_skip_pager: Atom,
    state_above: Atom,
    showing_desktop: Atom,
    state_sticky: Atom,
    wm_change_state: Atom,
    wm_delete_window: Atom,
    wm_protocols: Atom,
}

impl Atoms {
    unsafe fn intern(display: *mut Display) -> Atoms {
        // SAFETY: plain XInternAtom calls on the live display.
        unsafe {
            let one = |name: &std::ffi::CStr| XInternAtom(display, name.as_ptr(), 0);
            Atoms {
                client_list: one(c"_NET_CLIENT_LIST"),
                active_window: one(c"_NET_ACTIVE_WINDOW"),
                wm_name: one(c"_NET_WM_NAME"),
                utf8_string: one(c"UTF8_STRING"),
                wm_icon: one(c"_NET_WM_ICON"),
                wm_state: one(c"_NET_WM_STATE"),
                state_hidden: one(c"_NET_WM_STATE_HIDDEN"),
                state_demands: one(c"_NET_WM_STATE_DEMANDS_ATTENTION"),
                state_skip_taskbar: one(c"_NET_WM_STATE_SKIP_TASKBAR"),
                window_type: one(c"_NET_WM_WINDOW_TYPE"),
                type_dock: one(c"_NET_WM_WINDOW_TYPE_DOCK"),
                type_desktop: one(c"_NET_WM_WINDOW_TYPE_DESKTOP"),
                type_normal: one(c"_NET_WM_WINDOW_TYPE_NORMAL"),
                type_popup_menu: one(c"_NET_WM_WINDOW_TYPE_POPUP_MENU"),
                strut_partial: one(c"_NET_WM_STRUT_PARTIAL"),
                strut: one(c"_NET_WM_STRUT"),
                wm_desktop: one(c"_NET_WM_DESKTOP"),
                state_skip_pager: one(c"_NET_WM_STATE_SKIP_PAGER"),
                state_above: one(c"_NET_WM_STATE_ABOVE"),
                showing_desktop: one(c"_NET_SHOWING_DESKTOP"),
                state_sticky: one(c"_NET_WM_STATE_STICKY"),
                wm_change_state: one(c"WM_CHANGE_STATE"),
                wm_delete_window: one(c"WM_DELETE_WINDOW"),
                wm_protocols: one(c"WM_PROTOCOLS"),
            }
        }
    }
}

/// Reads a property as raw bytes with its type and format, or `None` when the
/// window does not carry it (or died while being asked; the X error is
/// counted, not fatal). At most about a megabyte is read: `_NET_WM_ICON` of a
/// generous app is the biggest thing here.
unsafe fn get_property(display: *mut Display, window: Window, property: Atom) -> Option<(Atom, i32, Vec<u8>)> {
    // SAFETY: plain XGetWindowProperty on the live display; the returned
    // buffer is libX11's and freed with XFree after copying out.
    unsafe {
        let (mut actual_type, mut actual_format, mut nitems, mut bytes_after) = (0 as Atom, 0 as c_int, 0 as c_ulong, 0 as c_ulong);
        let mut prop: *mut c_uchar = std::ptr::null_mut();
        let status = XGetWindowProperty(
            display,
            window,
            property,
            0,
            1 << 18, // 256K longs = 2 MB on 64-bit, plenty for an icon
            0,
            0, // AnyPropertyType
            &mut actual_type,
            &mut actual_format,
            &mut nitems,
            &mut bytes_after,
            &mut prop,
        );
        if status != 0 || actual_type == 0 {
            if !prop.is_null() {
                XFree(prop as *mut c_void);
            }
            return None;
        }
        let bytes = if actual_format == 32 {
            nitems as usize * 8 // format-32 items come back as longs
        } else if actual_format == 16 {
            nitems as usize * 2
        } else {
            nitems as usize
        };
        let data = if prop.is_null() || bytes == 0 {
            Vec::new()
        } else {
            std::slice::from_raw_parts(prop, bytes).to_vec()
        };
        if !prop.is_null() {
            XFree(prop as *mut c_void);
        }
        Some((actual_type, actual_format, data))
    }
}

/// A format-32 property (windows, atoms, cardinals) as longs.
unsafe fn get_longs(display: *mut Display, window: Window, property: Atom) -> Vec<u64> {
    // SAFETY: as `get_property`.
    match unsafe { get_property(display, window, property) } {
        Some((_, 32, data)) => data.chunks_exact(8).map(|c| u64::from_ne_bytes(c.try_into().unwrap())).collect(),
        _ => Vec::new(),
    }
}

/// A text property (`_NET_WM_NAME` UTF-8, `WM_NAME`/`WM_CLASS` bytes).
unsafe fn get_text(display: *mut Display, window: Window, property: Atom) -> Option<String> {
    // SAFETY: as `get_property`.
    let (_, _, data) = unsafe { get_property(display, window, property) }?;
    let text = String::from_utf8_lossy(&data).trim_end_matches('\0').to_string();
    (!text.is_empty()).then_some(text)
}

/// Writes a format-32 property (the selftest's window-manager stub and the
/// test window's icon are the writers; the bar itself writes none).
unsafe fn set_longs(display: *mut Display, window: Window, property: Atom, type_: Atom, values: &[u64]) {
    // SAFETY: plain XChangeProperty; the buffer outlives the call.
    unsafe {
        XChangeProperty(
            display,
            window,
            property,
            type_,
            32,
            PROP_MODE_REPLACE,
            values.as_ptr() as *const c_uchar,
            values.len() as c_int,
        );
    }
}

/// Sends a ClientMessage to the root window the EWMH way (the window manager
/// is listening with SubstructureRedirect/Notify on the root).
unsafe fn send_root_message(display: *mut Display, root: Window, window: Window, type_: Atom, data: [i64; 3]) {
    let mut raw = [0u8; 192];
    raw[0..4].copy_from_slice(&CLIENT_MESSAGE.to_ne_bytes());
    raw[32..40].copy_from_slice(&window.to_ne_bytes());
    raw[40..48].copy_from_slice(&type_.to_ne_bytes());
    raw[48..52].copy_from_slice(&32i32.to_ne_bytes());
    for (i, value) in data.iter().enumerate() {
        raw[56 + i * 8..64 + i * 8].copy_from_slice(&value.to_ne_bytes());
    }
    // SAFETY: plain XSendEvent with a well-formed ClientMessage buffer.
    unsafe {
        XSendEvent(display, root, 0, SUBSTRUCTURE_REDIRECT_MASK | SUBSTRUCTURE_NOTIFY_MASK, &mut raw);
        XFlush(display);
    }
}

/// One window the window manager lists, as the bar shows it.
#[derive(Clone, Debug, PartialEq)]
struct WinInfo {
    window: Window,
    title: String,
    active: bool,
    hidden: bool,
    demands: bool,
    icon16: Option<Icon>,
    icon32: Option<Icon>,
}

/// The window's own picture at `size` from `_NET_WM_ICON` (a run of
/// width/height/ARGB images; the closest size at or above the ask wins, else
/// the largest), shrunk or stretched to a square. `None` when the window
/// offers no icon: the caller falls back to the core's generic picture.
fn icon_from(data: &[u64], size: i32) -> Option<Icon> {
    let mut images: Vec<(i32, i32, usize)> = Vec::new(); // (w, h, pixel offset)
    let mut at = 0usize;
    while at + 2 <= data.len() {
        let (w, h) = (data[at] as i32, data[at + 1] as i32);
        if w <= 0 || h <= 0 || w > 1024 || h > 1024 || at + 2 + (w * h) as usize > data.len() {
            break;
        }
        images.push((w, h, at + 2));
        at += 2 + (w * h) as usize;
    }
    let (w, h, offset) = images
        .iter()
        .filter(|(w, h, _)| *w >= size && *h >= size)
        .min_by_key(|(w, h, _)| w * h)
        .or_else(|| images.iter().max_by_key(|(w, h, _)| w * h))
        .copied()?;
    let mut pixels = Vec::with_capacity((size * size) as usize);
    for y in 0..size {
        for x in 0..size {
            let sx = x * w / size;
            let sy = y * h / size;
            let mut argb = data[offset + (sy * w + sx) as usize] as u32;
            if argb >> 24 == 0 && argb & 0x00FF_FFFF != 0 {
                argb |= 0xFF00_0000; // some apps leave alpha zero on opaque icons
            }
            pixels.push(argb);
        }
    }
    Some(Icon { width: size, height: size, pixels })
}

/// Reads the window manager's window list. The bar's own windows and the
/// desktop/dock kinds are not tasks, and neither is a window that asks to
/// skip the taskbar.
unsafe fn read_windows(display: *mut Display, root: Window, atoms: &Atoms, own: &[Window]) -> Vec<WinInfo> {
    // SAFETY: plain property reads on the live display; windows that die
    // mid-read answer with counted X errors and empty properties.
    unsafe {
        let active = get_longs(display, root, atoms.active_window).first().copied().unwrap_or(0);
        let mut windows = Vec::new();
        for window in get_longs(display, root, atoms.client_list) {
            if window == 0 || own.contains(&window) {
                continue;
            }
            let kinds = get_longs(display, window, atoms.window_type);
            if kinds.contains(&atoms.type_dock) || kinds.contains(&atoms.type_desktop) {
                continue;
            }
            let state = get_longs(display, window, atoms.wm_state);
            if state.contains(&atoms.state_skip_taskbar) {
                continue;
            }
            let title = get_text(display, window, atoms.wm_name)
                .or_else(|| get_text(display, window, XA_WM_NAME))
                .or_else(|| {
                    get_text(display, window, XA_WM_CLASS)
                        .and_then(|class| class.split('\0').nth(1).map(str::to_string))
                        .filter(|c| !c.is_empty())
                })
                .unwrap_or_else(|| "(untitled)".into());
            let icon_data = get_longs(display, window, atoms.wm_icon);
            windows.push(WinInfo {
                window,
                title,
                active: window == active,
                hidden: state.contains(&atoms.state_hidden),
                demands: state.contains(&atoms.state_demands),
                icon16: icon_from(&icon_data, 16),
                icon32: icon_from(&icon_data, 32),
            });
        }
        windows
    }
}

/// Reads the whole root window back into a framebuffer (the prototype's screenshot:
/// it proves what the server actually shows, bar and menu included).
unsafe fn screenshot_root(display: *mut Display, root: Window, width: i32, height: i32) -> Result<Framebuffer, String> {
    // SAFETY: called with a live display and the root window's real size.
    let image = unsafe { XGetImage(display, root, 0, 0, width as c_uint, height as c_uint, !0, Z_PIXMAP) };
    if image.is_null() {
        return Err("XGetImage of the root window failed".into());
    }
    // SAFETY: `image` is libX11's, with `data` holding height rows of bytes_per_line.
    let fb = unsafe {
        let (w, h, bpl, bpp) = ((*image).width, (*image).height, (*image).bytes_per_line, (*image).bits_per_pixel);
        if bpp != 32 {
            XDestroyImage(image);
            return Err(format!("root window is {bpp} bits per pixel; the prototype expects 32"));
        }
        let mut fb = Framebuffer::new(w, h, 0xFF00_0000);
        for y in 0..h {
            for x in 0..w {
                let at = (y * bpl + x * 4) as isize;
                // The server's 32-bit pixel value, little-endian on every Linux
                // platform this targets: 0x00RRGGBB under the usual masks.
                let value = std::ptr::read_unaligned((*image).data.offset(at) as *const u32);
                fb.set(x, y, 0xFF00_0000 | (value & 0x00FF_FFFF));
            }
        }
        XDestroyImage(image);
        fb
    };
    Ok(fb)
}

/// Puts a painted framebuffer on a window. The framebuffer's pixels are
/// `0xAARRGGBB` values; on a little-endian machine that is the byte order X
/// expects for the usual 24/32-bit visual.
unsafe fn present(display: *mut Display, window: Window, gc: Gc, visual: *mut Visual, depth: i32, fb: &Framebuffer) {
    // SAFETY: plain libX11 calls on the live display; the pixel buffer is a local
    // copy that outlives the XPutImage, and the image is detached from it before
    // destroying so libX11 does not free Rust's buffer.
    unsafe {
        let mut pixels = fb.pixels.clone();
        let image = XCreateImage(
            display,
            visual,
            depth as c_uint,
            Z_PIXMAP,
            0,
            pixels.as_mut_ptr() as *mut c_char,
            fb.width as c_uint,
            fb.height as c_uint,
            32,
            0,
        );
        if image.is_null() {
            return;
        }
        (*image).byte_order = 0; // LSBFirst
        XPutImage(display, window, gc, image, 0, 0, 0, 0, fb.width as c_uint, fb.height as c_uint);
        (*image).data = std::ptr::null_mut();
        XDestroyImage(image);
        XFlush(display);
    }
}

/// One open menu's window and where it stands on the screen. The stack is
/// the root Start menu, then its Programs cascade when open.
struct MenuWindow {
    window: Window,
    gc: Gc,
    render: MenuRender,
    hover: Option<usize>,
    x: i32,
    y: i32,
    /// The root entry this menu cascades from (`None` for the root itself).
    from: Option<usize>,
    /// The bar's right-click menu, not the Start menu.
    context: bool,
}

impl MenuWindow {
    fn contains(&self, x_root: i32, y_root: i32) -> bool {
        x_root >= self.x && y_root >= self.y && x_root < self.x + self.render.fb.width && y_root < self.y + self.render.fb.height
    }
    /// The entry under a screen point, if it can be highlighted.
    fn hit(&self, x_root: i32, y_root: i32, scale: i32) -> Option<usize> {
        self.render.layout.hit(&self.render.menu, self.render.style, (x_root - self.x) / scale, (y_root - self.y) / scale)
    }
}

/// Everything the event loop routes between.
struct Shell {
    look: Look,
    scale: i32,
    screen_w: i32,
    screen_h: i32,
    bar_window: Window,
    bar_gc: Gc,
    /// Where the bar stands on the screen (its monitor's bottom edge).
    bar_x: i32,
    bar_y: i32,
    bar_w: i32,
    bar_h: i32,
    bar: Bar,
    layout: BarLayout,
    menus: Vec<MenuWindow>,
    /// The real programs the menu lists and launches.
    apps: Vec<DesktopApp>,
    /// The window manager's windows, as last read (the task buttons).
    windows: Vec<WinInfo>,
    /// The last program launched from the menu and its pid (the selftest
    /// asserts it is alive; the log names it).
    last_launch: Option<(String, u32)>,
    /// The real notification area (StatusNotifier host/watcher).
    tray: Tray,
    /// Which tray items stand on the bar now, left to right (indices into
    /// `tray.items()`), for click routing; empty while the demo tray shows.
    tray_visible: Vec<usize>,
    /// The attention blink's phase, flipped by the loop while an item
    /// needs attention.
    attention_phase: bool,
    /// Auto-hide on (menu entry or Super+Alt+B): the bar slides below
    /// the bottom edge leaving a 2px strip; hovering the edge reveals
    /// it, leaving hides it again. The shortcut toggles auto-hide off
    /// and pins the bar visible, so it can never stay stuck hidden
    /// (Athrio's 18/12/2026 report: unmapped bar never came back).
    auto_hide: bool,
    /// Slid away right now (auto-hide on and pointer elsewhere).
    hidden: bool,
    /// When the pointer left the bar area while auto-hide revealed it.
    away_since: Option<Instant>,
    no_strut: bool,
    monitor: Monitor,
}

impl Shell {
    /// Repaints the bar from its live state and refreshes the layout input
    /// hit-tests against.
    unsafe fn paint_bar(&mut self, display: *mut Display, visual: *mut Visual, depth: i32) {
        let (fb, layout) = render_bar_state(self.look, self.bar_w / self.scale, self.scale, &self.bar);
        self.layout = layout;
        // SAFETY: the bar window and GC are live for the whole run.
        unsafe { present(display, self.bar_window, self.bar_gc, visual, depth, &fb) };
    }

    /// Repaints every open menu with its current hover. The root menu keeps
    /// its Programs entry highlighted while the cascade stands, as the
    /// originals did.
    unsafe fn paint_menus(&mut self, display: *mut Display, visual: *mut Visual, depth: i32) {
        let room = self.bar_y / self.scale;
        for depth_at in 0..self.menus.len() {
            let (window, gc, hover, from, context) = {
                let m = &self.menus[depth_at];
                (m.window, m.gc, m.hover, m.from, m.context)
            };
            let render = if context {
                render_context_menu(self.look, hover, self.scale).expect("context menu in a generic flavor")
            } else if from.is_none() {
                render_menu(self.look, &self.apps, room, hover, self.scale)
            } else {
                // The cascade's place was decided when it opened; repainting
                // re-lays it out at the same parent/entry so the picture and
                // the hit rects stay the ones on screen.
                let parent = &self.menus[0];
                let parent_rect = Rect::new(parent.x, parent.y, parent.render.fb.width, parent.render.fb.height);
                let r = parent.render.layout.rects[from.unwrap()];
                let entry_rect = Rect::new(
                    parent.x + r.x * self.scale,
                    parent.y + r.y * self.scale,
                    r.w * self.scale,
                    r.h * self.scale,
                );
                render_cascade(
                    self.look,
                    &self.apps,
                    Rect::new(0, 0, self.screen_w, self.screen_h),
                    parent_rect,
                    entry_rect,
                    hover,
                    self.scale,
                )
                .0
            };
            self.menus[depth_at].render = render;
            // SAFETY: the menu windows and GCs are live while open.
            unsafe { present(display, window, gc, visual, depth, &self.menus[depth_at].render.fb) };
        }
    }

    /// Rebuilds the bar's tasks from `windows`, keeping the transient state
    /// (Start pressed, pointer, tray box) the person is in the middle of.
    fn rebuild_bar(&mut self) {
        let generic16 = crate::fallback_icon(self.look, 16);
        let tasks: Vec<Task> = self
            .windows
            .iter()
            .map(|w| Task {
                title: w.title.clone(),
                icon: Some(w.icon16.clone().unwrap_or_else(|| generic16.clone())),
                state: if w.active {
                    TaskState::Active
                } else if w.demands {
                    TaskState::Flashing
                } else {
                    TaskState::Normal
                },
            })
            .collect();
        let big_icons: Vec<Option<Icon>> = self
            .windows
            .iter()
            .map(|w| Some(w.icon32.clone().unwrap_or_else(|| crate::fallback_icon(self.look, 32))))
            .collect();
        // The 7 style's pinned slots: the first real programs, until pinning
        // is a setting of its own. Clicking one launches it.
        let pinned: Vec<Pinned> = self
            .apps
            .iter()
            .take(3)
            .map(|app| Pinned {
                icon: icons::program_icon(app.icon.as_deref(), 32, true)
                    .or_else(|| Some(crate::fallback_icon(self.look, 32))),
                task: None,
            })
            .collect();
        let (start_pressed, pointer, pointer_down, tray_box_open) =
            (self.bar.start_pressed, self.bar.pointer, self.bar.pointer_down, self.bar.tray_box_open);
        self.bar = demo::bar_with_tasks(self.look, tasks, big_icons, pinned);
        self.bar.start_pressed = start_pressed;
        self.bar.pointer = pointer;
        self.bar.pointer_down = pointer_down;
        self.bar.tray_box_open = tray_box_open;
        // The real tray replaces the demo pictures the moment an item
        // stands; the arrow/box state doubles as the overflow expansion.
        self.tray_visible = tray::apply(&mut self.bar, self.look, self.tray.items(), tray_box_open, self.attention_phase);
    }

    /// Drives the tray connection; repaints when its visible state changes.
    unsafe fn poll_tray(&mut self, display: *mut Display, visual: *mut Visual, depth: i32) {
        if self.tray.poll() {
            self.rebuild_bar();
            // SAFETY: as `paint_bar`.
            unsafe { self.paint_bar(display, visual, depth) };
        }
    }

    /// Re-reads the window list; repaints only when it actually changed.
    unsafe fn refresh_windows(&mut self, display: *mut Display, root: Window, atoms: &Atoms, visual: *mut Visual, depth: i32) {
        let own: Vec<Window> = std::iter::once(self.bar_window).chain(self.menus.iter().map(|m| m.window)).collect();
        // SAFETY: plain property reads on the live display.
        let windows = unsafe { read_windows(display, root, atoms, &own) };
        if windows != self.windows {
            let titles: Vec<&str> = windows.iter().map(|w| w.title.as_str()).collect();
            println!("windows now: [{}]", titles.join(", "));
            self.windows = windows;
            self.rebuild_bar();
            // SAFETY: as `paint_bar`.
            unsafe { self.paint_bar(display, visual, depth) };
        }
    }

    /// The clock's minute tick: repaints when the shown time changes.
    unsafe fn tick_clock(&mut self, display: *mut Display, visual: *mut Visual, depth: i32) {
        if crate::pack_changed() {
            // A pack was built from the person's ISO: the era reflects it now.
            println!("era pack changed; reloading the era from it");
            self.rebuild_bar();
            // SAFETY: as `paint_bar`.
            unsafe { self.paint_bar(display, visual, depth) };
        }
        let (clock, date) = demo::clock_and_date();
        if clock != self.bar.clock || date != self.bar.date {
            self.bar.clock = clock;
            self.bar.date = date;
            // SAFETY: as `paint_bar`.
            unsafe { self.paint_bar(display, visual, depth) };
        }
    }

    /// Creates one popup menu window at (x, y) showing `render`.
    unsafe fn menu_window(&self, display: *mut Display, root: Window, render: MenuRender, x: i32, y: i32, from: Option<usize>, atoms: &Atoms) -> MenuWindow {
        let (w, h) = (render.fb.width, render.fb.height);
        // SAFETY: plain libX11 calls on the live display; the window is
        // destroyed when its menu closes.
        unsafe {
            let window = XCreateSimpleWindow(display, root, x, y, w as c_uint, h as c_uint, 0, 0, 0);
            let mut attrs: XSetWindowAttributes = std::mem::zeroed();
            attrs.override_redirect = 1;
            XChangeWindowAttributes(display, window, CW_OVERRIDE_REDIRECT, &mut attrs);
            let title = CString::new(format!("Bevel Frutivia Start menu ({})", self.look.title())).unwrap();
            XStoreName(display, window, title.as_ptr());
            XChangeProperty(
                display,
                window,
                atoms.window_type,
                XA_ATOM,
                32,
                PROP_MODE_REPLACE,
                &atoms.type_popup_menu as *const Atom as *const c_uchar,
                1,
            );
            XSelectInput(
                display,
                window,
                EXPOSURE_MASK | POINTER_MOTION_MASK | BUTTON_PRESS_MASK | BUTTON_RELEASE_MASK | KEY_PRESS_MASK | LEAVE_WINDOW_MASK,
            );
            XMapWindow(display, window);
            XRaiseWindow(display, window);
            let gc = XCreateGC(display, window, 0, std::ptr::null_mut());
            MenuWindow { window, gc, render, hover: None, x, y, from, context: false }
        }
    }

    unsafe fn open_menu(&mut self, display: *mut Display, root: Window, atoms: &Atoms, visual: *mut Visual, depth: i32) {
        if !self.menus.is_empty() {
            return;
        }
        let room = self.bar_y / self.scale;
        let render = render_menu(self.look, &self.apps, room, None, self.scale);
        let (w, h) = (render.fb.width, render.fb.height);
        let x = (self.bar_x + self.layout.start.x * self.scale).clamp(0, (self.screen_w - w).max(0));
        let y = (self.bar_y - h).max(0);
        // SAFETY: plain libX11 calls; the grab is released in `close_menus`.
        unsafe {
            let menu = self.menu_window(display, root, render, x, y, None, atoms);
            // Grab pointer and keyboard as real menus do: every click reaches
            // the root menu first (owner-events off), so a click outside
            // closes the stack and a click on the bar is routed by its root
            // coordinates; Esc and the arrows reach it too.
            let mask = (BUTTON_PRESS_MASK | BUTTON_RELEASE_MASK | POINTER_MOTION_MASK) as c_uint;
            let grabbed = XGrabPointer(display, menu.window, 0, mask, GRAB_MODE_ASYNC, GRAB_MODE_ASYNC, 0, 0, CURRENT_TIME);
            let keys = XGrabKeyboard(display, menu.window, 0, GRAB_MODE_ASYNC, GRAB_MODE_ASYNC, CURRENT_TIME);
            XSetInputFocus(display, menu.window, 2, CURRENT_TIME);
            if grabbed != 0 || keys != 0 {
                println!("menu grab refused (pointer {grabbed}, keyboard {keys}); clicks outside may not close it");
            }
            self.menus.push(menu);
            self.bar.start_pressed = true;
            self.paint_bar(display, visual, depth);
            self.paint_menus(display, visual, depth);
            XSync(display, 0);
        }
        println!("Start menu opened ({}, {} real programs)", self.look.title(), self.apps.len());
        if self.look.frutivia { crate::frutivia::play_click(); }
    }

    /// Opens the bar's right-click menu at bar-local `x` (Add ISOs at any
    /// time in the generic flavors; the Frutivia flavor has none).
    unsafe fn open_context_menu(&mut self, display: *mut Display, root: Window, atoms: &Atoms, visual: *mut Visual, depth: i32, x: i32) {
        if !self.menus.is_empty() {
            return;
        }
        let Some(render) = render_context_menu(self.look, None, self.scale) else {
            println!("bar right-click: no context menu in the Frutivia flavor (it never asks for ISOs)");
            return;
        };
        let (w, h) = (render.fb.width, render.fb.height);
        let x = (self.bar_x + x).clamp(0, (self.screen_w - w).max(0));
        let y = (self.bar_y - h).max(0);
        // SAFETY: as `open_menu` (grab, focus, paint).
        unsafe {
            let mut menu = self.menu_window(display, root, render, x, y, None, atoms);
            menu.context = true;
            let mask = (BUTTON_PRESS_MASK | BUTTON_RELEASE_MASK | POINTER_MOTION_MASK) as c_uint;
            XGrabPointer(display, menu.window, 0, mask, GRAB_MODE_ASYNC, GRAB_MODE_ASYNC, 0, 0, CURRENT_TIME);
            XGrabKeyboard(display, menu.window, 0, GRAB_MODE_ASYNC, GRAB_MODE_ASYNC, CURRENT_TIME);
            XSetInputFocus(display, menu.window, 2, CURRENT_TIME);
            self.menus.push(menu);
            self.paint_menus(display, visual, depth);
            XSync(display, 0);
        }
        println!("bar context menu opened (Add ISOs / Adicionar ISOs)");
    }

    /// Opens the Programs cascade from root entry `entry`.
    unsafe fn open_cascade(&mut self, display: *mut Display, root: Window, atoms: &Atoms, visual: *mut Visual, depth: i32, entry: usize) {
        if self.menus.len() != 1 {
            return;
        }
        let parent = &self.menus[0];
        let parent_rect = Rect::new(parent.x, parent.y, parent.render.fb.width, parent.render.fb.height);
        let r = parent.render.layout.rects[entry];
        let entry_rect = Rect::new(parent.x + r.x * self.scale, parent.y + r.y * self.scale, r.w * self.scale, r.h * self.scale);
        let (render, x, y) = render_cascade(
            self.look,
            &self.apps,
            Rect::new(0, 0, self.screen_w, self.screen_h),
            parent_rect,
            entry_rect,
            None,
            self.scale,
        );
        // SAFETY: as `open_menu`; the grab stays on the root menu.
        unsafe {
            let cascade = self.menu_window(display, root, render, x, y, Some(entry), atoms);
            self.menus[0].hover = Some(entry);
            self.menus.push(cascade);
            self.paint_menus(display, visual, depth);
            XSync(display, 0);
        }
        println!("Programs cascade opened ({} programs)", self.apps.len());
    }

    unsafe fn close_cascade(&mut self, display: *mut Display, visual: *mut Visual, depth: i32, why: &str) {
        if self.menus.len() < 2 {
            return;
        }
        let cascade = self.menus.pop().unwrap();
        // SAFETY: the cascade window is live until destroyed here.
        unsafe {
            XDestroyWindow(display, cascade.window);
            XFlush(display);
        }
        // SAFETY: as `paint_menus`.
        unsafe { self.paint_menus(display, visual, depth) };
        println!("Programs cascade closed ({why})");
    }

    unsafe fn close_menus(&mut self, display: *mut Display, visual: *mut Visual, depth: i32, why: &str) {
        if self.menus.is_empty() {
            return;
        }
        // SAFETY: the menu windows are live until destroyed here; the grabs
        // are released before they go.
        unsafe {
            XUngrabPointer(display, CURRENT_TIME);
            XUngrabKeyboard(display, CURRENT_TIME);
            for menu in self.menus.drain(..) {
                XDestroyWindow(display, menu.window);
            }
            XFlush(display);
        }
        self.bar.start_pressed = false;
        // SAFETY: as `paint_bar`.
        unsafe { self.paint_bar(display, visual, depth) };
        println!("Start menu closed ({why})");
    }

    /// Chooses entry `i` of the menu at stack depth `at`.
    unsafe fn choose(&mut self, display: *mut Display, root: Window, atoms: &Atoms, visual: *mut Visual, depth: i32, at: usize, i: usize) {
        let Some(menu) = self.menus.get(at) else { return };
        let Some(entry) = menu.render.menu.entries.get(i) else { return };
        if !entry.choosable() {
            println!("menu entry {:?} is grayed out; nothing happens", clean_label(&entry.label));
            return;
        }
        let label = clean_label(&entry.label);
        match menu.render.actions.get(i).cloned().unwrap_or(MenuAction::None) {
            MenuAction::Programs => {
                // SAFETY: as `open_cascade`/`close_cascade`.
                unsafe {
                    if self.menus.len() > 1 {
                        self.close_cascade(display, visual, depth, "Programs clicked again");
                    } else {
                        self.open_cascade(display, root, atoms, visual, depth, i);
                    }
                }
            }
            MenuAction::Launch(app_at) => {
                let app = self.apps.get(app_at).cloned();
                // SAFETY: as `close_menus`.
                unsafe { self.close_menus(display, visual, depth, "program chosen") };
                if let Some(app) = app {
                    self.launch(&app);
                }
            }
            MenuAction::Fixed(name) => {
                // SAFETY: as `close_menus`.
                unsafe { self.close_menus(display, visual, depth, "entry chosen") };
                if !crate::actions::run(&name) {
                    println!("menu choice: {name:?} (no Linux meaning mapped yet; logged only)");
                }
            }
            MenuAction::ToggleBar => {
                // SAFETY: as `close_menus`/`toggle_bar`.
                unsafe {
                    self.close_menus(display, visual, depth, "hide bar chosen");
                    self.toggle_bar(display, &atoms);
                }
            }
            MenuAction::AddIsos => {
                // SAFETY: as `close_menus`.
                unsafe { self.close_menus(display, visual, depth, "add ISOs chosen") };
                #[cfg(feature = "generic")]
                crate::iso_setup::spawn_request();
            }
            MenuAction::None => println!("menu choice: {label:?} (nothing behind it)"),
        }
    }

    /// Launches a real program, detached; the log names it and its pid, and
    /// a failure is a log line, never a crash.
    fn launch(&mut self, app: &DesktopApp) {
        match apps::launch(app) {
            Ok(child) => {
                println!("launched {:?} (pid {}, Exec {:?}{})", app.name, child.id(), app.exec, if app.terminal { ", in a terminal" } else { "" });
                self.last_launch = Some((app.name.clone(), child.id()));
                // The child is detached in its own session; dropping the
                // handle does not kill it, and the bar never waits on it.
                drop(child);
            }
            Err(e) => println!("launch failed: {e}"),
        }
    }

    /// Slides the bar back to the anchored bottom edge + restores strut.
    unsafe fn show_bar(&mut self, display: *mut Display, atoms: &Atoms, why: &str) {
        // SAFETY: plain libX11 calls on the live bar window.
        unsafe {
            self.hidden = false;
            self.away_since = None;
            XMoveResizeWindow(display, self.bar_window, self.bar_x, self.bar_y, self.bar_w as c_uint, self.bar_h as c_uint);
            XMapWindow(display, self.bar_window);
            XRaiseWindow(display, self.bar_window);
            if !self.no_strut && !self.auto_hide {
                let partial = strut::strut_partial(self.screen_h, &self.monitor, self.bar_h);
                let legacy = strut::strut_legacy(self.screen_h, &self.monitor, self.bar_h);
                set_longs(display, self.bar_window, atoms.strut_partial, XA_CARDINAL, &partial.map(u64::from));
                set_longs(display, self.bar_window, atoms.strut, XA_CARDINAL, &legacy.map(u64::from));
            }
            XFlush(display);
            println!("bar shown at ({}, {}) ({why})", self.bar_x, self.bar_y);
        }
    }

    /// Slides the bar below the bottom edge, leaving a 2px strip the
    /// pointer can hover to reveal it again; strut withdrawn. Never
    /// unmaps: an unmapped bar has no edge to hover and the shortcut
    /// alone left Athrio stuck with no bar (18/12/2026).
    unsafe fn hide_bar(&mut self, display: *mut Display, atoms: &Atoms, why: &str) {
        // SAFETY: plain libX11 calls on the live bar window.
        unsafe {
            self.hidden = true;
            self.away_since = None;
            XDeleteProperty(display, self.bar_window, atoms.strut_partial);
            XDeleteProperty(display, self.bar_window, atoms.strut);
            let strip_y = self.monitor.bottom() - 2;
            XMoveResizeWindow(display, self.bar_window, self.bar_x, strip_y, self.bar_w as c_uint, self.bar_h as c_uint);
            XMapWindow(display, self.bar_window);
            XRaiseWindow(display, self.bar_window);
            XFlush(display);
            println!("bar auto-hidden ({why}); hover the bottom edge or Super+Alt+B brings it back");
        }
    }

    /// Menu entry / Super+Alt+B: toggles auto-hide itself. Turning it
    /// on slides the bar away (hover reveals); turning it off pins the
    /// bar visible. Either way the state can never stick hidden.
    unsafe fn toggle_bar(&mut self, display: *mut Display, atoms: &Atoms) {
        if self.auto_hide {
            self.auto_hide = false;
            // SAFETY: as `show_bar`.
            unsafe { self.show_bar(display, atoms, "auto-hide off, pinned") };
        } else {
            self.auto_hide = true;
            // SAFETY: as `hide_bar`.
            unsafe { self.hide_bar(display, atoms, "auto-hide on") };
        }
    }

    /// Auto-hide pointer poll (loop tick): hovering the bottom edge
    /// reveals the bar; leaving the bar area for 600ms hides it again.
    /// Menus open keep it revealed.
    unsafe fn poll_auto_hide(&mut self, display: *mut Display, root: Window, atoms: &Atoms, visual: *mut Visual, depth: i32) {
        if !self.auto_hide {
            return;
        }
        let (mut rr, mut child, mut rx, mut ry, mut wx, mut wy, mut mask) =
            (0 as Window, 0 as Window, 0, 0, 0, 0, 0 as c_uint);
        // SAFETY: plain libX11 query on the root window.
        let ok = unsafe {
            XQueryPointer(display, root, &mut rr, &mut child, &mut rx, &mut ry, &mut wx, &mut wy, &mut mask)
        };
        if ok == 0 {
            return;
        }
        let bottom = self.monitor.bottom();
        if self.hidden {
            if ry >= bottom - 2 {
                // SAFETY: as `show_bar`/`paint_bar`.
                unsafe {
                    self.show_bar(display, atoms, "edge hover");
                    self.paint_bar(display, visual, depth);
                }
            }
        } else if self.menus.is_empty() && ry < self.bar_y - 4 {
            match self.away_since {
                None => self.away_since = Some(Instant::now()),
                Some(since) if since.elapsed() >= Duration::from_millis(600) => {
                    // SAFETY: as `hide_bar`.
                    unsafe { self.hide_bar(display, atoms, "pointer left") };
                }
                _ => {}
            }
        } else {
            self.away_since = None;
        }
    }

    /// A button press on the bar at bar-local point (x, y) in screen
    /// pixels (the caller converts from root coordinates when needed).
    /// `button` is the X button: 1 left, 2 middle, 3 right — the tray
    /// forwards all three; the rest of the bar answers the left one.
    unsafe fn bar_press(&mut self, display: *mut Display, root: Window, atoms: &Atoms, visual: *mut Visual, depth: i32, x: i32, y: i32, button: u32) {
        let hit = hit_bar(&self.layout, x / self.scale, y / self.scale);
        if !self.menus.is_empty() {
            // SAFETY: as `close_menus`/`open_menu`.
            unsafe {
                if hit == BarHit::Start {
                    self.close_menus(display, visual, depth, "Start clicked again");
                    return;
                }
                self.close_menus(display, visual, depth, "clicked on the bar");
            }
        }
        if button == 3 && !matches!(hit, BarHit::Tray(_)) {
            // The bar's right-click menu (Add ISOs at any time, generic flavors).
            // SAFETY: as `open_menu`.
            unsafe { self.open_context_menu(display, root, atoms, visual, depth, x) };
            return;
        }
        if button != 1 && !matches!(hit, BarHit::Tray(_)) {
            println!("bar button {button} on {hit:?} (only the tray answers it yet)");
            return;
        }
        match hit {
            BarHit::Start => {
                // SAFETY: as `open_menu`.
                unsafe { self.open_menu(display, root, atoms, visual, depth) };
            }
            BarHit::Task(i) => {
                if let Some(win) = self.windows.get(i).cloned() {
                    // SAFETY: plain EWMH client message / iconify on the live display.
                    unsafe {
                        if win.active {
                            println!("task {:?} iconified (it was active)", win.title);
                            XIconifyWindow(display, win.window, XDefaultScreen(display));
                            XFlush(display);
                        } else {
                            println!("task {:?} activated", win.title);
                            // _NET_ACTIVE_WINDOW: source 1 (application), no
                            // timestamp, no currently-active window named.
                            send_root_message(display, root, win.window, atoms.active_window, [1, 0, 0]);
                            XRaiseWindow(display, win.window);
                            XFlush(display);
                        }
                    }
                }
            }
            BarHit::Pinned(i) => {
                if let Some(app) = self.apps.get(i).cloned() {
                    println!("pinned program {:?} clicked; launching", app.name);
                    self.launch(&app);
                }
            }
            BarHit::Tray(i) => {
                if let Some(&item_at) = self.tray_visible.get(i) {
                    let click = match button {
                        2 => TrayClick::SecondaryActivate,
                        3 => TrayClick::ContextMenu,
                        _ => TrayClick::Activate,
                    };
                    // Screen coordinates, as the protocol asks.
                    self.tray.click(item_at, click, self.bar_x + x, self.bar_y + y);
                } else {
                    let name = demo::tray_names(self.look).get(i).copied().unwrap_or("tray icon");
                    println!("tray icon {name:?} clicked (demo tray: no StatusNotifier item stands)");
                }
            }
            BarHit::TrayArrow => {
                self.bar.tray_box_open = !self.bar.tray_box_open;
                println!("hidden-icons arrow clicked; tray overflow {}", if self.bar.tray_box_open { "open" } else { "closed" });
                self.rebuild_bar();
                // SAFETY: as `paint_bar`.
                unsafe { self.paint_bar(display, visual, depth) };
            }
            BarHit::Clock => println!("clock clicked: {} {}", self.bar.clock, self.bar.date),
            BarHit::ShowDesktop => {
                // _NET_SHOWING_DESKTOP toggle to the root, as EWMH asks;
                // window managers without it simply ignore the message.
                println!("Show desktop clicked (_NET_SHOWING_DESKTOP toggle)");
                // SAFETY: plain client message on the live display.
                unsafe { send_root_message(display, root, root, atoms.showing_desktop, [2, 0, 0]) };
            }
            BarHit::Empty => {}
        }
    }
}

/// The selftest's minimal EWMH window manager (Xvfb has none): it keeps
/// `_NET_CLIENT_LIST` and `_NET_ACTIVE_WINDOW` on the root, honors activation
/// and iconify client messages, and tracks mapping. Only `--selftest` runs
/// it; on a real desktop the window manager does this job.
struct WmStub {
    clients: Vec<Window>,
}

impl WmStub {
    unsafe fn publish(&self, display: *mut Display, root: Window, atoms: &Atoms) {
        // SAFETY: plain property writes on the live display.
        unsafe { set_longs(display, root, atoms.client_list, XA_WINDOW, &self.clients) };
    }

    unsafe fn set_active(&self, display: *mut Display, root: Window, atoms: &Atoms, window: Window) {
        // SAFETY: as `publish`.
        unsafe { set_longs(display, root, atoms.active_window, XA_WINDOW, &[window]) };
    }

    unsafe fn activate(&mut self, display: *mut Display, root: Window, atoms: &Atoms, window: Window) {
        // SAFETY: plain libX11 calls on the live display.
        unsafe {
            XDeleteProperty(display, window, atoms.wm_state);
            XMapWindow(display, window);
            XRaiseWindow(display, window);
            XSetInputFocus(display, window, 2, CURRENT_TIME);
            self.set_active(display, root, atoms, window);
            XFlush(display);
        }
        println!("wm-stub: activated window {window:#x}");
    }

    /// Handles one root-child event; returns true when it was the stub's.
    unsafe fn handle(&mut self, display: *mut Display, root: Window, atoms: &Atoms, own: &[Window], event: &Event) -> bool {
        // SAFETY: plain libX11 calls on the live display; windows that died
        // answer with counted X errors.
        unsafe {
            match event.kind {
                MAP_NOTIFY => {
                    let window = event.window2;
                    if window == 0 || own.contains(&window) {
                        return true;
                    }
                    let mut attrs: XWindowAttributes = std::mem::zeroed();
                    if XGetWindowAttributes(display, window, &mut attrs) == 0 || attrs.override_redirect != 0 {
                        return true; // menus and other override-redirect windows are not clients
                    }
                    let is_new = !self.clients.contains(&window);
                    let was_hidden = get_longs(display, window, atoms.wm_state).contains(&atoms.state_hidden);
                    if is_new {
                        self.clients.push(window);
                        self.publish(display, root, atoms);
                        println!("wm-stub: client {window:#x} mapped; list is now {} window(s)", self.clients.len());
                    }
                    // A re-map of a window already standing (activation maps
                    // it again) is not a new arrival to focus.
                    if is_new || was_hidden {
                        self.activate(display, root, atoms, window);
                    }
                    true
                }
                UNMAP_NOTIFY => {
                    let window = event.window2;
                    // An iconified window unmaps but stays a client; one that
                    // unmaps for any other reason leaves the list.
                    let hidden = get_longs(display, window, atoms.wm_state).contains(&atoms.state_hidden);
                    if !hidden && self.clients.contains(&window) {
                        self.clients.retain(|&w| w != window);
                        self.publish(display, root, atoms);
                        if get_longs(display, root, atoms.active_window).first() == Some(&window) {
                            self.set_active(display, root, atoms, 0);
                        }
                        println!("wm-stub: client {window:#x} unmapped and left the list");
                    }
                    true
                }
                DESTROY_NOTIFY => {
                    let window = event.window2;
                    if self.clients.contains(&window) {
                        self.clients.retain(|&w| w != window);
                        self.publish(display, root, atoms);
                        if get_longs(display, root, atoms.active_window).first() == Some(&window) {
                            self.set_active(display, root, atoms, 0);
                        }
                        println!("wm-stub: client {window:#x} destroyed");
                    }
                    true
                }
                CLIENT_MESSAGE if event.atom == atoms.active_window => {
                    let window = event.window;
                    if self.clients.contains(&window) {
                        self.activate(display, root, atoms, window);
                    }
                    true
                }
                CLIENT_MESSAGE if event.atom == atoms.wm_change_state && event.data[0] == 3 => {
                    // WM_CHANGE_STATE with IconicState: XIconifyWindow's ask.
                    let window = event.window;
                    if self.clients.contains(&window) {
                        set_longs(display, window, atoms.wm_state, XA_ATOM, &[atoms.state_hidden]);
                        XUnmapWindow(display, window);
                        if get_longs(display, root, atoms.active_window).first() == Some(&window) {
                            self.set_active(display, root, atoms, 0);
                        }
                        XFlush(display);
                        println!("wm-stub: client {window:#x} iconified");
                    }
                    true
                }
                _ => false,
            }
        }
    }
}

/// `--test-window <title>`: a plain X11 window with a title and an icon, the
/// program the selftest launches from the menu (so the proof needs no xterm
/// or xclock on the machine). It stays until killed or told to close.
pub fn test_window(title: &str) -> Result<(), String> {
    // SAFETY: plain libX11 calls on the display opened here; the window is
    // destroyed before the display closes.
    unsafe {
        XSetErrorHandler(Some(count_error));
        let display = XOpenDisplay(std::ptr::null());
        if display.is_null() {
            return Err("cannot open the X display (is $DISPLAY set? try xvfb-run)".into());
        }
        let root = XDefaultRootWindow(display);
        let atoms = Atoms::intern(display);
        let window = XCreateSimpleWindow(display, root, 120, 90, 420, 300, 1, 0x000000, 0xFFF4E0);
        XStoreName(display, window, CString::new(title).unwrap().as_ptr());
        XChangeProperty(
            display,
            window,
            atoms.wm_name,
            atoms.utf8_string,
            8,
            PROP_MODE_REPLACE,
            title.as_ptr(),
            title.len() as c_int,
        );
        let class = b"bevel-test-window\0Bevel Test Window\0";
        XChangeProperty(display, window, XA_WM_CLASS, XA_STRING, 8, PROP_MODE_REPLACE, class.as_ptr(), class.len() as c_int);
        set_longs(display, window, atoms.window_type, XA_ATOM, &[atoms.type_normal]);
        set_longs(display, window, atoms.wm_protocols, XA_ATOM, &[atoms.wm_delete_window]);
        // _NET_WM_ICON: a 32x32 and a 16x16 picture, an aqua field with a
        // purple bevel square, so the bar's task icon is visibly the
        // window's own and not the generic fallback.
        let mut icon_data: Vec<u64> = Vec::new();
        for size in [32u64, 16] {
            icon_data.push(size);
            icon_data.push(size);
            for y in 0..size {
                for x in 0..size {
                    let border = x < 2 || y < 2 || x >= size - 2 || y >= size - 2;
                    let inner = x >= size / 4 && x < 3 * size / 4 && y >= size / 4 && y < 3 * size / 4;
                    icon_data.push(if border {
                        0xFF40_20A0
                    } else if inner {
                        0xFF80_40D0
                    } else {
                        0xFF40_C8D8
                    });
                }
            }
        }
        set_longs(display, window, atoms.wm_icon, XA_ATOM, &icon_data);
        XSelectInput(display, window, EXPOSURE_MASK | STRUCTURE_NOTIFY_MASK);
        XMapWindow(display, window);
        let gc = XCreateGC(display, window, 0, std::ptr::null_mut());
        XSync(display, 0);
        println!("test window {title:?} mapped (window {window:#x}, pid {})", std::process::id());
        let deadline = Instant::now() + Duration::from_secs(180);
        loop {
            while XPending(display) > 0 {
                let mut raw = [0u8; 192];
                XNextEvent(display, &mut raw);
                let event = parse_event(&raw);
                if event.kind == EXPOSE {
                    XSetForeground(display, gc, 0xFFF4E0);
                    XFillRectangle(display, window, gc, 0, 0, 420, 300);
                    XSetForeground(display, gc, 0x8040D0);
                    XFillRectangle(display, window, gc, 60, 60, 300, 180);
                    XSetForeground(display, gc, 0x40C8D8);
                    XFillRectangle(display, window, gc, 90, 90, 240, 120);
                    XFlush(display);
                }
                if event.kind == CLIENT_MESSAGE && event.data[0] as Atom == atoms.wm_delete_window {
                    XDestroyWindow(display, window);
                    XCloseDisplay(display);
                    return Ok(());
                }
            }
            if Instant::now() >= deadline {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        XDestroyWindow(display, window);
        XCloseDisplay(display);
        Ok(())
    }
}

/// One scripted `--selftest` step, driven by XTest so it travels the real
/// event path (grabs included).
enum Step {
    ClickStart,
    Screenshot(&'static str),
    /// Hover the root menu's Programs / All Programs entry (opens cascade).
    HoverPrograms,
    AssertCascade(bool, &'static str),
    /// Click the test program in the cascade (launches it for real).
    ClickCascadeTestApp,
    AssertMenu(bool, &'static str),
    /// The launched window stands on the bar and its process is alive.
    AssertTaskPresent,
    /// The bar window carries its residence properties, read back.
    AssertResidence,
    /// A real StatusNotifier item stands on the bar (or none does).
    AssertTray(bool, &'static str),
    /// Click the first tray icon.
    ClickTray,
    /// The fake item's log contains this line's start.
    AssertTrayLog(&'static str),
    /// Stop the fake tray item; it must leave the bar.
    KillFakeTray,
    /// Click the launched window's task button.
    ClickTask,
    AssertActive(bool, &'static str),
    Key(c_ulong, &'static str),
    Finish,
}

pub fn run(
    look: Look,
    scale: i32,
    seconds: u64,
    screenshot: Option<&Path>,
    selftest: Option<&Path>,
    apps: Vec<DesktopApp>,
    monitor_want: Option<&str>,
    no_strut: bool,
) -> Result<(), String> {
    // SAFETY: every call below is a plain libX11/XTest call on the display opened
    // here; pointers handed over are to live locals/buffers for the call's
    // duration, and windows are destroyed before the display closes.
    let xtest = match selftest {
        Some(_) => Some(load_xtest()?),
        None => None,
    };
    // SAFETY: as above; `xtest`'s function pointers are libXtst's own.
    unsafe {
        XSetErrorHandler(Some(count_error));
        let display = XOpenDisplay(std::ptr::null());
        if display.is_null() {
            return Err("cannot open the X display (is $DISPLAY set? try xvfb-run)".into());
        }
        let root = XDefaultRootWindow(display);
        let screen = XDefaultScreen(display);
        let atoms = Atoms::intern(display);
        let mut attrs: XWindowAttributes = std::mem::zeroed();
        if XGetWindowAttributes(display, root, &mut attrs) == 0 {
            XCloseDisplay(display);
            return Err("cannot read the root window's size".into());
        }
        let (screen_w, screen_h, depth, visual) = (attrs.width, attrs.height, attrs.depth, attrs.visual);
        let scale = crate::resolve_scale(scale, screen_w, screen_h);
        println!("scale: {scale}x on a {screen_w}x{screen_h} screen (--scale auto|1|2 overrides)");

        // Which monitor the bar stands on: XRandR's answer, or the whole
        // screen when there is no XRandR to ask.
        let monitors = randr_monitors(display, root);
        let (monitor, monitor_note) = match &monitors {
            Some(list) => {
                let names: Vec<String> = list
                    .iter()
                    .map(|m| format!("{} {}x{}+{}+{}{}", m.name, m.width, m.height, m.x, m.y, if m.primary { " (primary)" } else { "" }))
                    .collect();
                println!("monitors (XRandR): {}", names.join(", "));
                let (chosen, note) = strut::choose(list, monitor_want);
                (chosen.clone(), note)
            }
            None => {
                println!("monitors: libXrandr not available; the whole screen is one monitor");
                (Monitor::whole_screen(screen_w, screen_h), None)
            }
        };
        if let Some(note) = monitor_note {
            println!("monitor: {note}");
        }
        println!("bar monitor: {} ({}x{} at {},{})", monitor.name, monitor.width, monitor.height, monitor.x, monitor.y);

        // The bar's first painting already carries the real window list.
        let mut shell = Shell {
            look,
            scale,
            screen_w,
            screen_h,
            bar_window: 0,
            bar_gc: std::ptr::null_mut(),
            bar_x: monitor.x,
            bar_y: 0,
            bar_w: monitor.width,
            bar_h: 0,
            bar: demo::bar(look),
            layout: render_bar_state(look, screen_w / scale, scale, &demo::bar(look)).1,
            menus: Vec::new(),
            apps,
            windows: Vec::new(),
            last_launch: None,
            tray: Tray::new(),
            tray_visible: Vec::new(),
            attention_phase: false,
            auto_hide: false,
            hidden: false,
            away_since: None,
            no_strut,
            monitor: monitor.clone(),
        };
        shell.windows = read_windows(display, root, &atoms, &[]);
        shell.rebuild_bar();
        let (fb, layout) = render_bar_state(look, monitor.width / scale, scale, &shell.bar);
        shell.layout = layout;
        let (bar_w, bar_h) = (fb.width.min(monitor.width), fb.height);
        shell.bar_w = bar_w;
        shell.bar_h = bar_h;
        shell.bar_y = monitor.bottom() - bar_h;
        let window = XCreateSimpleWindow(display, root, shell.bar_x, shell.bar_y, bar_w as c_uint, bar_h as c_uint, 0, 0, 0);
        shell.bar_window = window;
        let title = CString::new(format!("Bevel Frutivia ({})", look.title())).unwrap();
        XStoreName(display, window, title.as_ptr());
        // Residence, set before mapping so the window manager sees it whole:
        // a dock on all desktops, out of the taskbar and pager, sticky, and
        // reserving its strip with _NET_WM_STRUT_PARTIAL (plus the legacy
        // _NET_WM_STRUT for window managers that only read that), so
        // maximized windows stop above the bar. --no-strut leaves the strip
        // unreserved (the bar then floats over maximized windows).
        set_longs(display, window, atoms.window_type, XA_ATOM, &[atoms.type_dock]);
        // WM_CLASS + _NET_WM_NAME so KWin/Plasma rules and task managers
        // know this window, and WM_NORMAL_HINTS pinning position and size
        // (USPosition|USSize|PMinSize|PMaxSize|PBaseSize|PWinGravity,
        // SouthWest gravity): without the hints KWin treated the dock as
        // a free window and parked it mid-screen beside the Plasma panel
        // (Athrio's 2026-12-17 Frutivia report). The ConfigureNotify
        // handler below re-anchors if a WM still moves it.
        {
            let class = b"bevel-frutivia\0BevelFrutivia\0";
            XChangeProperty(display, window, XA_WM_CLASS, XA_STRING, 8, PROP_MODE_REPLACE, class.as_ptr(), class.len() as c_int);
            let name = title.as_bytes();
            XChangeProperty(display, window, atoms.wm_name, atoms.utf8_string, 8, PROP_MODE_REPLACE, name.as_ptr(), name.len() as c_int);
            let hints: [u64; 18] = [
                1 | 2 | 16 | 32 | 256 | 512,
                shell.bar_x as u64,
                shell.bar_y as u64,
                bar_w as u64,
                bar_h as u64,
                bar_w as u64,
                bar_h as u64,
                bar_w as u64,
                bar_h as u64,
                0,
                0,
                0,
                0,
                0,
                0,
                bar_w as u64,
                bar_h as u64,
                7, // SouthWestGravity
            ];
            set_longs(display, window, XA_WM_NORMAL_HINTS, XA_WM_NORMAL_HINTS, &hints);
        }
        set_longs(display, window, atoms.wm_desktop, XA_CARDINAL, &[0xFFFF_FFFF]);
        set_longs(
            display,
            window,
            atoms.wm_state,
            XA_ATOM,
            &[atoms.state_skip_taskbar, atoms.state_skip_pager, atoms.state_sticky, atoms.state_above],
        );
        if no_strut {
            println!("strut: off (--no-strut); the strip is not reserved");
        } else {
            let partial = strut::strut_partial(screen_h, &monitor, bar_h);
            let legacy = strut::strut_legacy(screen_h, &monitor, bar_h);
            set_longs(display, window, atoms.strut_partial, XA_CARDINAL, &partial.map(u64::from));
            set_longs(display, window, atoms.strut, XA_CARDINAL, &legacy.map(u64::from));
            println!(
                "strut: _NET_WM_STRUT_PARTIAL bottom={} over x {}..={} (legacy bottom={}); maximized windows stop above the bar",
                partial[3], partial[10], partial[11], legacy[3]
            );
        }
        XSelectInput(
            display,
            window,
            EXPOSURE_MASK
                | STRUCTURE_NOTIFY_MASK
                | POINTER_MOTION_MASK
                | BUTTON_PRESS_MASK
                | BUTTON_RELEASE_MASK
                | KEY_PRESS_MASK
                | LEAVE_WINDOW_MASK
                | ENTER_WINDOW_MASK,
        );
        // Watch the root for the window list changing under us. In selftest
        // mode also watch its children, to play the window manager (Xvfb has
        // none); on a real desktop SubstructureNotify is not selected.
        let root_mask = PROPERTY_CHANGE_MASK | if selftest.is_some() { SUBSTRUCTURE_NOTIFY_MASK } else { 0 };
        XSelectInput(display, root, root_mask);
        let mut wm_stub = selftest.map(|_| WmStub { clients: Vec::new() });
        if let Some(stub) = &wm_stub {
            stub.publish(display, root, &atoms);
            stub.set_active(display, root, &atoms, 0);
        }
        XMapWindow(display, window);
        let gc = XCreateGC(display, window, 0, std::ptr::null_mut());
        shell.bar_gc = gc;
        present(display, window, gc, visual, depth, &fb);
        XSync(display, 0);
        println!(
            "{} bar on X11: {}x{} dock at ({}, {}) on monitor {} of a {}x{} screen (depth {}), {} real programs, {} window(s) on the bar; click Start, or press Super",
            look.title(),
            bar_w,
            bar_h,
            shell.bar_x,
            shell.bar_y,
            monitor.name,
            screen_w,
            screen_h,
            depth,
            shell.apps.len(),
            shell.windows.len()
        );

        // Super opens the menu from anywhere, grabbed on the root window. A
        // desktop that already owns Super refuses (counted X error, no crash);
        // the bar then still opens by clicking Start.
        let errors_before = X_ERRORS.load(Ordering::Relaxed);
        for keysym in [KEYSYM_SUPER_L, KEYSYM_SUPER_R] {
            let keycode = XKeysymToKeycode(display, keysym);
            if keycode != 0 {
                XGrabKey(display, keycode as c_int, ANY_MODIFIER, root, 1, GRAB_MODE_ASYNC, GRAB_MODE_ASYNC);
            }
        }
        XSync(display, 0);
        if X_ERRORS.load(Ordering::Relaxed) > errors_before {
            println!("Super key grab refused (another program owns it); Start still opens by click");
        } else {
            println!("Super key grabbed on the root window");
        }
        // Super+Alt+B: the global show/hide toggle (the Bevel95-style
        // shortcut Athrio asked for), grabbed with the lock-key variants
        // so NumLock/CapsLock do not defeat it.
        let toggle_keycode = XKeysymToKeycode(display, KEYSYM_B);
        if toggle_keycode != 0 {
            for extra in [0, 1 << 1, 1 << 4, (1 << 1) | (1 << 4)] {
                XGrabKey(display, toggle_keycode as c_int, MOD4_MASK | MOD1_MASK | extra, root, 1, GRAB_MODE_ASYNC, GRAB_MODE_ASYNC);
            }
            println!("Super+Alt+B grabbed: show/hide the bar");
        }

        if let Some(path) = screenshot {
            // Give the tray a moment to settle so the picture shows the
            // real items, not the demo tray it started with.
            let settle = Instant::now();
            while settle.elapsed() < Duration::from_millis(2000) {
                shell.poll_tray(display, visual, depth);
                if shell.tray.items().iter().any(|i| !i.title.is_empty()) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            shell.refresh_windows(display, root, &atoms, visual, depth);
            shell.paint_bar(display, visual, depth);
            XSync(display, 0);
            let shot = screenshot_root(display, root, screen_w, screen_h)?;
            write_png(&shot, path)?;
            println!("screenshot {}x{} -> {}", shot.width, shot.height, path.display());
        }

        // The selftest script: open the menu, hover Programs (cascade),
        // launch the test program from the cascade, prove its window stands
        // on the bar, minimize it from its task button, bring it back,
        // reopen with Super, close with Esc. Screenshots at each step.
        // The fake StatusNotifier item, when a session bus exists to meet
        // on: it registers with the bar's watcher, stands on the bar,
        // takes a click, then is stopped and must leave. Without a bus
        // the tray steps are skipped and said so, never silently passed.
        let mut fake_tray: Option<std::process::Child> = None;
        let tray_steps = if let Some(folder) = selftest {
            if shell.tray.connected() {
                let log = folder.join("tray-fake.log");
                let _ = std::fs::remove_file(&log);
                match std::env::current_exe().and_then(|exe| {
                    std::process::Command::new(exe).arg("--fake-tray-item").arg(&log).spawn()
                }) {
                    Ok(child) => {
                        println!("selftest: fake tray item started (pid {})", child.id());
                        fake_tray = Some(child);
                        true
                    }
                    Err(e) => {
                        println!("selftest: cannot start the fake tray item: {e}; tray steps skipped");
                        false
                    }
                }
            } else {
                println!("selftest: no session bus; tray steps skipped (run under dbus-run-session to prove them)");
                false
            }
        } else {
            false
        };
        let tray_offset: u64 = if tray_steps { 5700 } else { 0 };
        let mut steps: Vec<(u64, Step)> = if tray_steps {
            vec![
                (2500, Step::AssertTray(true, "fake StatusNotifier item stands on the bar")),
                (2600, Step::Screenshot("tray-item")),
                (3100, Step::ClickTray),
                (3600, Step::AssertTrayLog("Activate")),
                (4100, Step::KillFakeTray),
                (5100, Step::AssertTray(false, "item left the bar when its program exited")),
                (5200, Step::Screenshot("tray-gone")),
            ]
        } else {
            Vec::new()
        };
        if selftest.is_some() {
            steps.extend(vec![
                (300, Step::AssertResidence),
                (500, Step::ClickStart),
                (1000, Step::AssertMenu(true, "menu opened by clicking Start")),
                (1100, Step::Screenshot("menu-open")),
                (1600, Step::HoverPrograms),
                (2200, Step::AssertCascade(true, "Programs cascade opened by hover")),
                (2300, Step::Screenshot("cascade-open")),
                (2800, Step::ClickCascadeTestApp),
                (3400, Step::AssertMenu(false, "menu closed by launching a program")),
                (4000, Step::AssertTaskPresent),
                (4100, Step::Screenshot("launched-window")),
                (4600, Step::ClickTask),
                (5200, Step::AssertActive(false, "window minimized from its task button")),
                (5300, Step::Screenshot("window-minimized")),
                (5800, Step::ClickTask),
                (6400, Step::AssertActive(true, "window activated from its task button")),
                (6500, Step::Screenshot("window-active")),
                (7000, Step::Key(KEYSYM_SUPER_L, "Super")),
                (7500, Step::AssertMenu(true, "menu opened by Super")),
                (7600, Step::Screenshot("menu-super")),
                (8100, Step::Key(KEYSYM_ESCAPE, "Esc")),
                (8600, Step::AssertMenu(false, "menu closed by Esc")),
                (8700, Step::Screenshot("menu-closed")),
                (9200, Step::Finish),
            ].into_iter().map(|(at, step)| (at + tray_offset, step)));
        }
        let started = Instant::now();
        let mut next_step = 0usize;
        let mut failures: Vec<String> = Vec::new();
        let mut last_poll = Instant::now();
        let mut last_blink = Instant::now();

        let deadline = (seconds > 0).then(|| Instant::now() + Duration::from_secs(seconds));
        'events: loop {
            // Scripted synthetic input, when its time comes.
            while next_step < steps.len() && started.elapsed() >= Duration::from_millis(steps[next_step].0) {
                let step = &steps[next_step].1;
                next_step += 1;
                let centre = |r: Rect, shell: &Shell| {
                    (shell.bar_x + (r.x + r.w / 2) * shell.scale, shell.bar_y + (r.y + r.h / 2) * shell.scale)
                };
                let click_at = |display: *mut Display, x: i32, y: i32| {
                    (xtest.as_ref().unwrap().motion)(display, screen, x, y, 0);
                    (xtest.as_ref().unwrap().button)(display, 1, 1, 0);
                    (xtest.as_ref().unwrap().button)(display, 1, 0, 0);
                    XFlush(display);
                };
                match step {
                    Step::AssertResidence => {
                        let partial_type = get_property(display, shell.bar_window, atoms.strut_partial).map(|(t, _, _)| t);
                        let partial = get_longs(display, shell.bar_window, atoms.strut_partial);
                        let legacy = get_longs(display, shell.bar_window, atoms.strut);
                        let desktop = get_longs(display, shell.bar_window, atoms.wm_desktop);
                        let state = get_longs(display, shell.bar_window, atoms.wm_state);
                        let kinds = get_longs(display, shell.bar_window, atoms.window_type);
                        let want_partial: Vec<u64> =
                            strut::strut_partial(screen_h, &monitor, shell.bar_h).map(u64::from).to_vec();
                        let ok = partial_type == Some(XA_CARDINAL) && partial == want_partial
                            && legacy == strut::strut_legacy(screen_h, &monitor, shell.bar_h).map(u64::from).to_vec()
                            && desktop.len() == 1 && desktop[0] as u32 == 0xFFFF_FFFF // format-32 reads sign-extend
                            && state.contains(&atoms.state_skip_taskbar)
                            && state.contains(&atoms.state_skip_pager)
                            && state.contains(&atoms.state_sticky)
                            && kinds.contains(&atoms.type_dock);
                        if ok {
                            println!(
                                "SELFTEST PASS: residence properties read back (strut partial bottom={} x {}..={}, all desktops, skip-taskbar/pager, sticky, dock)",
                                partial[3], partial[10], partial[11]
                            );
                        } else {
                            failures.push(format!(
                                "residence properties: partial={partial:?} want={want_partial:?} legacy={legacy:?} desktop={desktop:?} state={state:?} type={kinds:?}"
                            ));
                            println!("SELFTEST FAIL: residence properties read back: partial={partial:?} want={want_partial:?} legacy={legacy:?} desktop={desktop:?} state={state:?} type={kinds:?}");
                        }
                    }
                    Step::ClickStart => {
                        let (x, y) = centre(shell.layout.start, &shell);
                        println!("selftest: clicking Start at ({x}, {y})");
                        click_at(display, x, y);
                    }
                    Step::HoverPrograms => {
                        if let Some(root_menu) = shell.menus.first() {
                            if let Some(i) = root_menu.render.actions.iter().position(|a| *a == MenuAction::Programs) {
                                let r = root_menu.render.layout.rects[i];
                                let (x, y) = (root_menu.x + (r.x + r.w / 2) * scale, root_menu.y + (r.y + r.h / 2) * scale);
                                println!("selftest: hovering Programs at ({x}, {y})");
                                (xtest.as_ref().unwrap().motion)(display, screen, x, y, 0);
                                XFlush(display);
                            } else {
                                failures.push("root menu has no Programs entry".into());
                                println!("SELFTEST FAIL: root menu has no Programs entry");
                            }
                        } else {
                            failures.push("menu was not open for the hover step".into());
                            println!("SELFTEST FAIL: menu was not open for the hover step");
                        }
                    }
                    Step::ClickCascadeTestApp => {
                        if let Some(cascade) = shell.menus.get(1) {
                            let target = cascade
                                .render
                                .menu
                                .entries
                                .iter()
                                .position(|e| clean_label(&e.label) == "Bevel Test Window");
                            if let Some(i) = target {
                                let r = cascade.render.layout.rects[i];
                                let (x, y) = (cascade.x + (r.x + r.w / 2) * scale, cascade.y + (r.y + r.h / 2) * scale);
                                println!("selftest: clicking \"Bevel Test Window\" in the cascade at ({x}, {y})");
                                click_at(display, x, y);
                            } else {
                                failures.push("cascade has no Bevel Test Window entry".into());
                                println!("SELFTEST FAIL: cascade has no Bevel Test Window entry");
                            }
                        } else {
                            failures.push("cascade was not open for the launch step".into());
                            println!("SELFTEST FAIL: cascade was not open for the launch step");
                        }
                    }
                    Step::AssertTaskPresent => {
                        shell.refresh_windows(display, root, &atoms, visual, depth);
                        let present = shell.windows.iter().any(|w| w.title == "Bevel Test Window");
                        let alive = shell
                            .last_launch
                            .as_ref()
                            .is_some_and(|(name, pid)| name == "Bevel Test Window" && kill(*pid as i32, 0) == 0);
                        if present && alive {
                            println!("SELFTEST PASS: launched window stands on the bar and its process is alive");
                        } else {
                            failures.push(format!("launched window on the bar: present={present}, process alive={alive}"));
                            println!("SELFTEST FAIL: launched window on the bar: present={present}, process alive={alive}");
                        }
                    }
                    Step::ClickTask => {
                        shell.refresh_windows(display, root, &atoms, visual, depth);
                        let at = shell.windows.iter().position(|w| w.title == "Bevel Test Window");
                        match at.and_then(|i| shell.layout.tasks.get(i.wrapping_sub(shell.layout.first_task)).copied().map(|r| (i, r))) {
                            Some((i, r)) => {
                                let (x, y) = centre(r, &shell);
                                println!("selftest: clicking task {i} (\"Bevel Test Window\") at ({x}, {y})");
                                click_at(display, x, y);
                            }
                            None => {
                                failures.push("no task button for the launched window".into());
                                println!("SELFTEST FAIL: no task button for the launched window");
                            }
                        }
                    }
                    Step::AssertActive(want, what) => {
                        shell.refresh_windows(display, root, &atoms, visual, depth);
                        let active = shell.windows.iter().any(|w| w.title == "Bevel Test Window" && w.active && !w.hidden);
                        if active == *want {
                            println!("SELFTEST PASS: {what}");
                        } else {
                            failures.push((*what).to_string());
                            println!("SELFTEST FAIL: {what} (active={active})");
                        }
                    }
                    Step::Key(keysym, name) => {
                        let keycode = XKeysymToKeycode(display, *keysym);
                        println!("selftest: pressing {name} (keycode {keycode})");
                        (xtest.as_ref().unwrap().key)(display, keycode as c_uint, 1, 0);
                        (xtest.as_ref().unwrap().key)(display, keycode as c_uint, 0, 0);
                        XFlush(display);
                    }
                    Step::Screenshot(name) => {
                        if let Some(folder) = selftest {
                            shell.refresh_windows(display, root, &atoms, visual, depth);
                            shell.paint_bar(display, visual, depth);
                            shell.paint_menus(display, visual, depth);
                            XSync(display, 0);
                            let path: PathBuf = folder.join(format!("selftest-{}-{name}.png", look.slug));
                            match screenshot_root(display, root, screen_w, screen_h).and_then(|shot| write_png(&shot, &path)) {
                                Ok(()) => println!("selftest screenshot -> {}", path.display()),
                                Err(e) => {
                                    failures.push(format!("screenshot {name}: {e}"));
                                    println!("SELFTEST FAIL: screenshot {name}: {e}");
                                }
                            }
                        }
                    }
                    Step::AssertMenu(open, what) => {
                        if (!shell.menus.is_empty()) == *open {
                            println!("SELFTEST PASS: {what}");
                        } else {
                            failures.push((*what).to_string());
                            println!("SELFTEST FAIL: {what}");
                        }
                    }
                    Step::AssertCascade(open, what) => {
                        if (shell.menus.len() > 1) == *open {
                            println!("SELFTEST PASS: {what}");
                        } else {
                            failures.push((*what).to_string());
                            println!("SELFTEST FAIL: {what}");
                        }
                    }
                    Step::AssertTray(want, what) => {
                        shell.poll_tray(display, visual, depth);
                        let present = !shell.tray_visible.is_empty();
                        if present == *want {
                            println!("SELFTEST PASS: {what}");
                        } else {
                            failures.push((*what).to_string());
                            println!("SELFTEST FAIL: {what} (visible={}, items={})", shell.tray_visible.len(), shell.tray.items().len());
                        }
                    }
                    Step::ClickTray => {
                        shell.poll_tray(display, visual, depth);
                        shell.rebuild_bar();
                        shell.paint_bar(display, visual, depth);
                        match shell.layout.tray.first().copied() {
                            Some(r) => {
                                let (x, y) = centre(r, &shell);
                                println!("selftest: clicking the tray icon at ({x}, {y})");
                                click_at(display, x, y);
                            }
                            None => {
                                failures.push("no tray icon to click".into());
                                println!("SELFTEST FAIL: no tray icon to click");
                            }
                        }
                    }
                    Step::AssertTrayLog(want) => {
                        let log = selftest.map(|f| f.join("tray-fake.log"));
                        let text = log.as_ref().and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default();
                        if text.lines().any(|line| line.starts_with(want)) {
                            println!("SELFTEST PASS: fake tray item received {want}");
                        } else {
                            failures.push(format!("fake tray item log has no {want:?}: {text:?}"));
                            println!("SELFTEST FAIL: fake tray item log has no {want:?}");
                        }
                    }
                    Step::KillFakeTray => {
                        if let Some(child) = &mut fake_tray {
                            println!("selftest: stopping the fake tray item (pid {})", child.id());
                            kill(child.id() as i32, 15);
                        }
                    }
                    Step::Finish => break 'events,
                }
            }

            while XPending(display) > 0 {
                let mut raw = [0u8; 192];
                XNextEvent(display, &mut raw);
                let event = parse_event(&raw);
                // The selftest's window-manager stub sees root-child events
                // first (it maintains the properties the bar then reads).
                if let Some(stub) = &mut wm_stub {
                    let own: Vec<Window> =
                        std::iter::once(shell.bar_window).chain(shell.menus.iter().map(|m| m.window)).collect();
                    if stub.handle(display, root, &atoms, &own, &event) {
                        shell.refresh_windows(display, root, &atoms, visual, depth);
                        continue;
                    }
                }
                if event.kind == PROPERTY_NOTIFY && event.window == root {
                    if event.atom == atoms.client_list || event.atom == atoms.active_window {
                        shell.refresh_windows(display, root, &atoms, visual, depth);
                    }
                    continue;
                }
                let on_bar = event.window == shell.bar_window;
                let menu_at = shell.menus.iter().position(|m| m.window == event.window);
                match event.kind {
                    EXPOSE => {
                        if on_bar {
                            shell.paint_bar(display, visual, depth);
                        } else if menu_at.is_some() {
                            shell.paint_menus(display, visual, depth);
                        }
                    }
                    MOTION_NOTIFY => {
                        if !shell.menus.is_empty() {
                            // The grab reports motion to the root menu with
                            // root coordinates; route by where the pointer
                            // stands: cascade first, then the root menu.
                            let (x, y) = (event.x_root, event.y_root);
                            let mut changed = false;
                            if shell.menus.len() > 1 && shell.menus[1].contains(x, y) {
                                let hover = shell.menus[1].hit(x, y, scale);
                                if shell.menus[1].hover != hover {
                                    shell.menus[1].hover = hover;
                                    if let Some(i) = hover {
                                        println!("cascade hover: {:?}", clean_label(&shell.menus[1].render.menu.entries[i].label));
                                    }
                                    changed = true;
                                }
                            } else if shell.menus[0].contains(x, y) {
                                let hover = shell.menus[0].hit(x, y, scale);
                                if shell.menus[0].hover != hover {
                                    shell.menus[0].hover = hover;
                                    if let Some(i) = hover {
                                        println!("menu hover: {:?}", clean_label(&shell.menus[0].render.menu.entries[i].label));
                                    }
                                    changed = true;
                                    // Hovering Programs opens its cascade;
                                    // hovering anything else closes it, as
                                    // the originals did.
                                    let on_programs = hover.is_some_and(|i| {
                                        shell.menus[0].render.actions.get(i) == Some(&MenuAction::Programs)
                                    });
                                    if on_programs && shell.menus.len() == 1 {
                                        shell.open_cascade(display, root, &atoms, visual, depth, hover.unwrap());
                                        changed = false; // open_cascade painted
                                    } else if !on_programs && shell.menus.len() > 1 {
                                        shell.close_cascade(display, visual, depth, "hovered another entry");
                                        changed = false;
                                    }
                                }
                            } else if shell.menus.len() > 1 && shell.menus[1].hover.is_some() {
                                shell.menus[1].hover = None;
                                changed = true;
                            }
                            if changed {
                                shell.paint_menus(display, visual, depth);
                            }
                        } else if on_bar && look.style != BarStyle::Classic {
                            // Hover glow is the XP/Vista/7 styles' own; the
                            // classic looks stay still under the pointer, as
                            // the originals did.
                            let hit = hit_bar(&shell.layout, event.x / scale, event.y / scale);
                            let part = pointer_part(hit);
                            if shell.bar.pointer != part {
                                shell.bar.pointer = part;
                                shell.paint_bar(display, visual, depth);
                            }
                        }
                    }
                    LEAVE_NOTIFY if on_bar => {
                        if shell.bar.pointer.is_some() {
                            shell.bar.pointer = None;
                            shell.bar.pointer_down = false;
                            shell.paint_bar(display, visual, depth);
                        }
                    }
                    BUTTON_PRESS if event.code == 1 || (on_bar && shell.menus.is_empty() && (event.code == 2 || event.code == 3)) => {
                        if !shell.menus.is_empty() {
                            let (x, y) = (event.x_root, event.y_root);
                            if shell.menus.len() > 1 && shell.menus[1].contains(x, y) {
                                if let Some(i) = shell.menus[1].hit(x, y, scale) {
                                    shell.choose(display, root, &atoms, visual, depth, 1, i);
                                }
                            } else if shell.menus[0].contains(x, y) {
                                if let Some(i) = shell.menus[0].hit(x, y, scale) {
                                    shell.choose(display, root, &atoms, visual, depth, 0, i);
                                }
                            } else if y >= shell.bar_y && x >= shell.bar_x && x < shell.bar_x + shell.bar_w {
                                // A click on the bar while the menu is open:
                                // Start toggles shut, anything else closes the
                                // menu and then acts, as the originals did.
                                let (bar_x, bar_y) = (x - shell.bar_x, y - shell.bar_y);
                                let hit = hit_bar(&shell.layout, bar_x / scale, bar_y / scale);
                                if hit == BarHit::Start {
                                    shell.close_menus(display, visual, depth, "Start clicked again");
                                } else {
                                    shell.close_menus(display, visual, depth, "clicked on the bar");
                                    shell.bar_press(display, root, &atoms, visual, depth, bar_x, bar_y, 1);
                                }
                            } else {
                                // The grab reports clicks outside the menu here.
                                shell.close_menus(display, visual, depth, "clicked outside");
                            }
                        } else if on_bar {
                            shell.bar.pointer_down = true;
                            shell.bar_press(display, root, &atoms, visual, depth, event.x, event.y, event.code);
                            shell.bar.pointer_down = false;
                        }
                    }
                    BUTTON_RELEASE if event.code == 1 && on_bar => {
                        if shell.bar.pointer_down {
                            shell.bar.pointer_down = false;
                            shell.paint_bar(display, visual, depth);
                        }
                    }
                    CONFIGURE_NOTIFY if event.window == shell.bar_window && !shell.hidden => {
                        // A WM (KWin beside the Plasma panel) moved or
                        // resized the dock: put it back on the bottom edge.
                        let [x, y, w, h] = event.cfg;
                        if (x, y, w, h) != (shell.bar_x, shell.bar_y, shell.bar_w, shell.bar_h) {
                            println!("bar moved to ({x}, {y}) {w}x{h} by the window manager; re-anchoring to ({}, {}) {}x{}", shell.bar_x, shell.bar_y, shell.bar_w, shell.bar_h);
                            XMoveResizeWindow(display, shell.bar_window, shell.bar_x, shell.bar_y, shell.bar_w as c_uint, shell.bar_h as c_uint);
                            XRaiseWindow(display, shell.bar_window);
                            XFlush(display);
                        }
                    }
                    KEY_PRESS => {
                        let keysym = XLookupKeysym(&mut raw, 0);
                        match keysym {
                            KEYSYM_ESCAPE if shell.menus.len() > 1 => {
                                shell.close_cascade(display, visual, depth, "Esc");
                            }
                            KEYSYM_ESCAPE if !shell.menus.is_empty() => {
                                shell.close_menus(display, visual, depth, "Esc");
                            }
                            KEYSYM_B if {
                                let state = u32::from_ne_bytes(raw[80..84].try_into().unwrap());
                                state & (MOD4_MASK | MOD1_MASK) == (MOD4_MASK | MOD1_MASK)
                            } => {
                                if !shell.menus.is_empty() {
                                    shell.close_menus(display, visual, depth, "toggle shortcut");
                                }
                                shell.toggle_bar(display, &atoms);
                                if !shell.hidden {
                                    shell.paint_bar(display, visual, depth);
                                }
                            }
                            KEYSYM_SUPER_L | KEYSYM_SUPER_R => {
                                if shell.menus.is_empty() {
                                    shell.open_menu(display, root, &atoms, visual, depth);
                                } else {
                                    shell.close_menus(display, visual, depth, "Super");
                                }
                            }
                            KEYSYM_UP | KEYSYM_DOWN if !shell.menus.is_empty() => {
                                let dir = if keysym == KEYSYM_DOWN { 1 } else { -1 };
                                let at = shell.menus.len() - 1;
                                let menu = &mut shell.menus[at];
                                menu.hover = step_hover(&menu.render.menu, menu.render.style, menu.hover, dir);
                                shell.paint_menus(display, visual, depth);
                            }
                            KEYSYM_RIGHT if shell.menus.len() == 1 => {
                                if let Some(i) = shell.menus[0].hover {
                                    if shell.menus[0].render.actions.get(i) == Some(&MenuAction::Programs) {
                                        shell.open_cascade(display, root, &atoms, visual, depth, i);
                                        if let Some(cascade) = shell.menus.get_mut(1) {
                                            cascade.hover =
                                                step_hover(&cascade.render.menu, cascade.render.style, None, 1);
                                        }
                                        shell.paint_menus(display, visual, depth);
                                    }
                                }
                            }
                            KEYSYM_LEFT if shell.menus.len() > 1 => {
                                shell.close_cascade(display, visual, depth, "Left");
                            }
                            KEYSYM_RETURN if !shell.menus.is_empty() => {
                                let at = shell.menus.len() - 1;
                                if let Some(i) = shell.menus[at].hover {
                                    shell.choose(display, root, &atoms, visual, depth, at, i);
                                }
                            }
                            _ => {}
                        }
                    }
                    _ => {}
                }
            }
            // The minute tick and a slow window-list poll (PropertyNotify is
            // the fast path; the poll catches window managers that change
            // titles or state without touching the root properties we watch).
            shell.tick_clock(display, visual, depth);
            shell.poll_tray(display, visual, depth);
            shell.poll_auto_hide(display, root, &atoms, visual, depth);
            if shell.tray.items().iter().any(|i| i.needs_attention()) && last_blink.elapsed() >= Duration::from_millis(700) {
                last_blink = Instant::now();
                shell.attention_phase = !shell.attention_phase;
                shell.rebuild_bar();
                shell.paint_bar(display, visual, depth);
            }
            if last_poll.elapsed() >= Duration::from_millis(500) {
                last_poll = Instant::now();
                shell.refresh_windows(display, root, &atoms, visual, depth);
            }
            if deadline.is_some_and(|d| Instant::now() >= d) {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        if !shell.menus.is_empty() {
            shell.close_menus(display, visual, depth, "exiting");
        }
        // The selftest's launched program is the proof's own; do not leave
        // it standing on the screen after the proof.
        if let Some(child) = &mut fake_tray {
            kill(child.id() as i32, 15);
            let _ = child.wait();
        }
        if selftest.is_some() {
            if let Some((name, pid)) = &shell.last_launch {
                if kill(*pid as i32, 15) == 0 {
                    println!("selftest: stopped the launched {name:?} (pid {pid})");
                }
            }
        }
        XCloseDisplay(display);
        if failures.is_empty() {
            if selftest.is_some() {
                println!("SELFTEST OK ({})", look.title());
            }
            Ok(())
        } else {
            Err(format!("selftest failures: {}", failures.join("; ")))
        }
    }
}
