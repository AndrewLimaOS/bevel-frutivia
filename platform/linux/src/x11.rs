//! The prototype's X11 windows: the bar as a dock along the bottom of the screen
//! and its Start menu as an override-redirect popup above it, both painted by the
//! core and put on screen with `XPutImage`. It talks to libX11 directly (a handful
//! of calls), so the prototype pulls in no windowing crate; a shipped build will
//! decide between this, xcb and Wayland's layer-shell (see README.md).
//!
//! Input (v1): real mouse motion/button and keyboard events. Hover lights the
//! XP/Vista/7 parts the core tracks (`Bar::pointer`); the classic looks do not
//! light up under the pointer, as the originals did not. Clicking Start (or the
//! orb, or pressing Super) opens the era's Start menu; hovering highlights its
//! entries, the arrow keys move the highlight, Enter or a click chooses (logged,
//! nothing is launched yet), Esc, Super, Start again or a click outside closes.
//! Task buttons toggle their active state; tray and clock clicks are logged.
//! While the menu is open the pointer and keyboard are grabbed, the way real
//! menus do it, so a click anywhere else reaches the menu and closes it.
//!
//! `--selftest` drives the same event path with synthetic XTest input and
//! screenshots each step, which is how input is proved under Xvfb.

use std::ffi::{c_char, c_int, c_uchar, c_uint, c_ulong, c_void, CString};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI32, Ordering};
use std::time::{Duration, Instant};

use bevel_core::fb::Framebuffer;
use bevel_core::layout::BarLayout;
use bevel_core::paint::{Bar, TaskState};
use bevel_core::theme::BarStyle;

use crate::shell::{clean_label, hit_bar, pointer_part, step_hover, BarHit};
use crate::{demo, render_bar_state, render_menu, write_png, Look, MenuRender};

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

/// libX11's `XSetWindowAttributes` (only `override_redirect` is set, for the menu).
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
    fn XSelectInput(display: *mut Display, window: Window, mask: i64) -> c_int;
    fn XMapWindow(display: *mut Display, window: Window) -> c_int;
    fn XRaiseWindow(display: *mut Display, window: Window) -> c_int;
    fn XCreateGC(display: *mut Display, drawable: Window, valuemask: c_ulong, values: *mut c_void) -> Gc;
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

const Z_PIXMAP: c_int = 2;
const KEY_PRESS_MASK: i64 = 1 << 0;
const BUTTON_PRESS_MASK: i64 = 1 << 2;
const BUTTON_RELEASE_MASK: i64 = 1 << 3;
const ENTER_WINDOW_MASK: i64 = 1 << 4;
const LEAVE_WINDOW_MASK: i64 = 1 << 5;
const POINTER_MOTION_MASK: i64 = 1 << 6;
const EXPOSURE_MASK: i64 = 1 << 15;
const STRUCTURE_NOTIFY_MASK: i64 = 1 << 17;
const XA_ATOM: Atom = 4;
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

const KEYSYM_ESCAPE: c_ulong = 0xFF1B;
const KEYSYM_RETURN: c_ulong = 0xFF0D;
const KEYSYM_UP: c_ulong = 0xFF52;
const KEYSYM_DOWN: c_ulong = 0xFF54;
const KEYSYM_SUPER_L: c_ulong = 0xFFEB;
const KEYSYM_SUPER_R: c_ulong = 0xFFEC;

/// X errors (a refused Super grab on a desktop that already owns it, say) are
/// counted instead of killing the bar, libX11's default.
static X_ERRORS: AtomicI32 = AtomicI32::new(0);
extern "C" fn count_error(_display: *mut Display, _event: *mut c_void) -> c_int {
    X_ERRORS.fetch_add(1, Ordering::Relaxed);
    0
}

/// One X event's fields the bar routes on, read out of libX11's `XEvent` union
/// (the button, motion and key events share this layout).
struct Event {
    kind: i32,
    window: Window,
    x: i32,
    y: i32,
    x_root: i32,
    y_root: i32,
    /// The button number, or the keycode for a key event.
    code: u32,
}

fn parse_event(raw: &[u8; 192]) -> Event {
    let i32_at = |at: usize| i32::from_ne_bytes(raw[at..at + 4].try_into().unwrap());
    let u64_at = |at: usize| u64::from_ne_bytes(raw[at..at + 8].try_into().unwrap());
    Event {
        kind: i32_at(0),
        window: u64_at(32),
        x: i32_at(64),
        y: i32_at(68),
        x_root: i32_at(72),
        y_root: i32_at(76),
        code: u32::from_ne_bytes(raw[84..88].try_into().unwrap()),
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

/// The open Start menu's window and where it stands on the screen.
struct MenuWindow {
    window: Window,
    gc: Gc,
    render: MenuRender,
    hover: Option<usize>,
    x: i32,
    y: i32,
}

/// Everything the event loop routes between.
struct Shell {
    look: Look,
    scale: i32,
    screen_w: i32,
    screen_h: i32,
    bar_window: Window,
    bar_gc: Gc,
    bar_h: i32,
    bar: Bar,
    layout: BarLayout,
    menu: Option<MenuWindow>,
}

impl Shell {
    /// Repaints the bar from its live state and refreshes the layout input
    /// hit-tests against.
    unsafe fn paint_bar(&mut self, display: *mut Display, visual: *mut Visual, depth: i32) {
        let (fb, layout) = render_bar_state(self.look, self.screen_w / self.scale, self.scale, &self.bar);
        self.layout = layout;
        // SAFETY: the bar window and GC are live for the whole run.
        unsafe { present(display, self.bar_window, self.bar_gc, visual, depth, &fb) };
    }

    /// Repaints the open menu with its current hover.
    unsafe fn paint_menu(&mut self, display: *mut Display, visual: *mut Visual, depth: i32) {
        if let Some(menu) = &mut self.menu {
            let room = (self.screen_h - self.bar_h) / self.scale;
            menu.render = render_menu(self.look, room, menu.hover, self.scale);
            // SAFETY: the menu window and GC are live while the menu is open.
            unsafe { present(display, menu.window, menu.gc, visual, depth, &menu.render.fb) };
        }
    }

    unsafe fn open_menu(&mut self, display: *mut Display, root: Window, visual: *mut Visual, depth: i32) {
        if self.menu.is_some() {
            return;
        }
        let room = (self.screen_h - self.bar_h) / self.scale;
        let render = render_menu(self.look, room, None, self.scale);
        let (w, h) = (render.fb.width, render.fb.height);
        let x = (self.layout.start.x * self.scale).clamp(0, (self.screen_w - w).max(0));
        let y = (self.screen_h - self.bar_h - h).max(0);
        // SAFETY: plain libX11 calls on the live display; the menu window is
        // destroyed in `close_menu`, its GC with it.
        unsafe {
            let window = XCreateSimpleWindow(display, root, x, y, w as c_uint, h as c_uint, 0, 0, 0);
            let mut attrs: XSetWindowAttributes = std::mem::zeroed();
            attrs.override_redirect = 1;
            XChangeWindowAttributes(display, window, CW_OVERRIDE_REDIRECT, &mut attrs);
            let title = CString::new(format!("Bevel Frutivia Start menu ({})", self.look.title())).unwrap();
            XStoreName(display, window, title.as_ptr());
            let type_atom = XInternAtom(display, c"_NET_WM_WINDOW_TYPE".as_ptr(), 0);
            let menu_atom = XInternAtom(display, c"_NET_WM_WINDOW_TYPE_POPUP_MENU".as_ptr(), 0);
            XChangeProperty(display, window, type_atom, XA_ATOM, 32, PROP_MODE_REPLACE, &menu_atom as *const Atom as *const c_uchar, 1);
            XSelectInput(
                display,
                window,
                EXPOSURE_MASK | POINTER_MOTION_MASK | BUTTON_PRESS_MASK | BUTTON_RELEASE_MASK | KEY_PRESS_MASK | LEAVE_WINDOW_MASK,
            );
            XMapWindow(display, window);
            XRaiseWindow(display, window);
            let gc = XCreateGC(display, window, 0, std::ptr::null_mut());
            // Grab pointer and keyboard as real menus do: every click reaches
            // the menu first (owner-events off), so a click outside closes it
            // and a click on the bar is routed by its root coordinates; Esc
            // and the arrows reach it too.
            let mask = (BUTTON_PRESS_MASK | BUTTON_RELEASE_MASK | POINTER_MOTION_MASK) as c_uint;
            let grabbed = XGrabPointer(display, window, 0, mask, GRAB_MODE_ASYNC, GRAB_MODE_ASYNC, 0, 0, CURRENT_TIME);
            let keys = XGrabKeyboard(display, window, 0, GRAB_MODE_ASYNC, GRAB_MODE_ASYNC, CURRENT_TIME);
            XSetInputFocus(display, window, 2, CURRENT_TIME);
            if grabbed != 0 || keys != 0 {
                println!("menu grab refused (pointer {grabbed}, keyboard {keys}); clicks outside may not close it");
            }
            self.menu = Some(MenuWindow { window, gc, render, hover: None, x, y });
            self.bar.start_pressed = true;
            self.paint_bar(display, visual, depth);
            self.paint_menu(display, visual, depth);
            XSync(display, 0);
        }
        println!("Start menu opened ({})", self.look.title());
    }

    unsafe fn close_menu(&mut self, display: *mut Display, visual: *mut Visual, depth: i32, why: &str) {
        let Some(menu) = self.menu.take() else { return };
        // SAFETY: the menu window is live until destroyed here; the grabs are
        // released before it goes.
        unsafe {
            XUngrabPointer(display, CURRENT_TIME);
            XUngrabKeyboard(display, CURRENT_TIME);
            XDestroyWindow(display, menu.window);
            XFlush(display);
        }
        self.bar.start_pressed = false;
        // SAFETY: as `paint_bar`.
        unsafe { self.paint_bar(display, visual, depth) };
        println!("Start menu closed ({why})");
    }

    /// Chooses menu entry `i`: logged, menu closed, nothing launched yet.
    unsafe fn choose(&mut self, display: *mut Display, visual: *mut Visual, depth: i32, i: usize) {
        let Some(menu) = &self.menu else { return };
        let Some(entry) = menu.render.menu.entries.get(i) else { return };
        if !entry.choosable() {
            println!("menu entry {:?} is grayed out; nothing happens", clean_label(&entry.label));
            return;
        }
        let label = clean_label(&entry.label);
        let submenu = entry.kind == bevel_core::paint::EntryKind::Submenu;
        // SAFETY: as `close_menu`.
        unsafe { self.close_menu(display, visual, depth, "entry chosen") };
        if submenu {
            println!("menu choice: {label:?} (submenu; cascades are not in the prototype yet)");
        } else {
            println!("menu choice: {label:?} (logged only; nothing is launched yet)");
        }
    }

    /// A left-button press on the bar at screen point (x_root, y_root).
    unsafe fn bar_press(&mut self, display: *mut Display, root: Window, visual: *mut Visual, depth: i32, x: i32, y: i32) {
        let hit = hit_bar(&self.layout, x / self.scale, y / self.scale);
        if self.menu.is_some() {
            // SAFETY: as `close_menu`/`open_menu`.
            unsafe {
                if hit == BarHit::Start {
                    self.close_menu(display, visual, depth, "Start clicked again");
                    return;
                }
                self.close_menu(display, visual, depth, "clicked on the bar");
            }
        }
        match hit {
            BarHit::Start => {
                // SAFETY: as `open_menu`.
                unsafe { self.open_menu(display, root, visual, depth) };
            }
            BarHit::Task(i) => {
                let was_active = self.bar.tasks.get(i).is_some_and(|t| t.state == TaskState::Active);
                for task in &mut self.bar.tasks {
                    task.state = TaskState::Normal;
                }
                if let Some(task) = self.bar.tasks.get_mut(i) {
                    task.state = if was_active { TaskState::Normal } else { TaskState::Active };
                    println!("task {:?} {}", task.title, if was_active { "minimized (demo state)" } else { "activated (demo state)" });
                }
                // SAFETY: as `paint_bar`.
                unsafe { self.paint_bar(display, visual, depth) };
            }
            BarHit::Pinned(i) => println!("pinned program {} clicked (not running; logged only)", i + 1),
            BarHit::Tray(i) => {
                let name = demo::tray_names(self.look).get(i).copied().unwrap_or("tray icon");
                println!("tray icon {name:?} clicked (logged only)");
            }
            BarHit::TrayArrow => {
                self.bar.tray_box_open = !self.bar.tray_box_open;
                println!("hidden-icons arrow clicked; tray box {}", if self.bar.tray_box_open { "open" } else { "closed" });
                // SAFETY: as `paint_bar`.
                unsafe { self.paint_bar(display, visual, depth) };
            }
            BarHit::Clock => println!("clock clicked: {} {}", self.bar.clock, self.bar.date),
            BarHit::ShowDesktop => println!("Show desktop clicked (logged only)"),
            BarHit::Empty => {}
        }
    }
}

/// One scripted `--selftest` step, driven by XTest so it travels the real event
/// path (grabs included).
enum Step {
    ClickStart,
    Screenshot(&'static str),
    HoverMenuItem,
    Key(c_ulong, &'static str),
    ClickMenuItem,
    ClickTask,
    AssertMenu(bool, &'static str),
    Finish,
}

pub fn run(look: Look, scale: i32, seconds: u64, screenshot: Option<&Path>, selftest: Option<&Path>) -> Result<(), String> {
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
        let mut attrs: XWindowAttributes = std::mem::zeroed();
        if XGetWindowAttributes(display, root, &mut attrs) == 0 {
            XCloseDisplay(display);
            return Err("cannot read the root window's size".into());
        }
        let (screen_w, screen_h, depth, visual) = (attrs.width, attrs.height, attrs.depth, attrs.visual);

        let bar = demo::bar(look);
        let (fb, layout) = render_bar_state(look, screen_w / scale, scale, &bar);
        let (bar_w, bar_h) = (fb.width.min(screen_w), fb.height);
        let window = XCreateSimpleWindow(display, root, 0, screen_h - bar_h, bar_w as c_uint, bar_h as c_uint, 0, 0, 0);
        let title = CString::new(format!("Bevel Frutivia ({})", look.title())).unwrap();
        XStoreName(display, window, title.as_ptr());
        // _NET_WM_WINDOW_TYPE_DOCK: a panel, not a normal window, to any window
        // manager that asks. (Reserving the strip with _NET_WM_STRUT_PARTIAL is a
        // next step; under Xvfb there is no window manager to honor either.)
        let type_atom = XInternAtom(display, c"_NET_WM_WINDOW_TYPE".as_ptr(), 0);
        let dock_atom = XInternAtom(display, c"_NET_WM_WINDOW_TYPE_DOCK".as_ptr(), 0);
        XChangeProperty(display, window, type_atom, XA_ATOM, 32, PROP_MODE_REPLACE, &dock_atom as *const Atom as *const c_uchar, 1);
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
        XMapWindow(display, window);
        let gc = XCreateGC(display, window, 0, std::ptr::null_mut());
        present(display, window, gc, visual, depth, &fb);
        XSync(display, 0);
        println!(
            "{} bar on X11: {}x{} dock at the bottom of a {}x{} screen (depth {}); click Start, or press Super",
            look.title(),
            bar_w,
            bar_h,
            screen_w,
            screen_h,
            depth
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

        let mut shell = Shell {
            look,
            scale,
            screen_w,
            screen_h,
            bar_window: window,
            bar_gc: gc,
            bar_h,
            bar,
            layout,
            menu: None,
        };

        if let Some(path) = screenshot {
            std::thread::sleep(Duration::from_millis(300));
            shell.paint_bar(display, visual, depth);
            XSync(display, 0);
            let shot = screenshot_root(display, root, screen_w, screen_h)?;
            write_png(&shot, path)?;
            println!("screenshot {}x{} -> {}", shot.width, shot.height, path.display());
        }

        // The selftest script: click Start, look, hover an entry, look, Esc,
        // look, Super, look, choose an entry, look, click a task, look.
        let steps: Vec<(u64, Step)> = if selftest.is_some() {
            vec![
                (500, Step::ClickStart),
                (1000, Step::AssertMenu(true, "menu opened by clicking Start")),
                (1100, Step::Screenshot("menu-open")),
                (1600, Step::HoverMenuItem),
                (2100, Step::Screenshot("menu-hover")),
                (2600, Step::Key(KEYSYM_ESCAPE, "Esc")),
                (3100, Step::AssertMenu(false, "menu closed by Esc")),
                (3200, Step::Screenshot("menu-closed")),
                (3700, Step::Key(KEYSYM_SUPER_L, "Super")),
                (4200, Step::AssertMenu(true, "menu opened by Super")),
                (4300, Step::Screenshot("menu-super")),
                (4800, Step::ClickMenuItem),
                (5300, Step::AssertMenu(false, "menu closed by choosing an entry")),
                (5400, Step::Screenshot("after-choice")),
                (5900, Step::ClickTask),
                (6400, Step::Screenshot("after-task")),
                (6900, Step::Finish),
            ]
        } else {
            Vec::new()
        };
        let started = Instant::now();
        let mut next_step = 0usize;
        let mut failures: Vec<String> = Vec::new();

        let deadline = (seconds > 0).then(|| Instant::now() + Duration::from_secs(seconds));
        'events: loop {
            // Scripted synthetic input, when its time comes.
            while next_step < steps.len() && started.elapsed() >= Duration::from_millis(steps[next_step].0) {
                let step = &steps[next_step].1;
                next_step += 1;
                let centre = |r: bevel_core::fb::Rect, shell: &Shell| {
                    ((r.x + r.w / 2) * shell.scale, shell.screen_h - shell.bar_h + (r.y + r.h / 2) * shell.scale)
                };
                let click_at = |display: *mut Display, x: i32, y: i32| {
                    (xtest.as_ref().unwrap().motion)(display, screen, x, y, 0);
                    (xtest.as_ref().unwrap().button)(display, 1, 1, 0);
                    (xtest.as_ref().unwrap().button)(display, 1, 0, 0);
                    XFlush(display);
                };
                match step {
                    Step::ClickStart => {
                        let (x, y) = centre(shell.layout.start, &shell);
                        println!("selftest: clicking Start at ({x}, {y})");
                        click_at(display, x, y);
                    }
                    Step::HoverMenuItem | Step::ClickMenuItem => {
                        if let Some(menu) = &shell.menu {
                            // The entry a person would aim at: Programs where the
                            // menu has it, else the first selectable entry (Run...
                            // on the classic looks is chosen on the second visit).
                            let entries = &menu.render.menu.entries;
                            let hover_target = entries
                                .iter()
                                .position(|e| clean_label(&e.label).contains("Programs"))
                                .or_else(|| step_hover(&menu.render.menu, menu.render.style, None, 1));
                            let choose_target = entries
                                .iter()
                                .position(|e| clean_label(&e.label).starts_with("Run"))
                                .or_else(|| step_hover(&menu.render.menu, menu.render.style, None, 1));
                            let target = if matches!(step, Step::HoverMenuItem) { hover_target } else { choose_target };
                            if let Some(i) = target {
                                let r = menu.render.layout.rects[i];
                                let (x, y) = (menu.x + (r.x + r.w / 2) * scale, menu.y + (r.y + r.h / 2) * scale);
                                println!(
                                    "selftest: {} menu entry {:?} at ({x}, {y})",
                                    if matches!(step, Step::HoverMenuItem) { "hovering" } else { "clicking" },
                                    clean_label(&entries[i].label)
                                );
                                if matches!(step, Step::HoverMenuItem) {
                                    (xtest.as_ref().unwrap().motion)(display, screen, x, y, 0);
                                    XFlush(display);
                                } else {
                                    click_at(display, x, y);
                                }
                            }
                        } else {
                            failures.push("menu was not open for the hover/choose step".into());
                            println!("SELFTEST FAIL: menu was not open for the hover/choose step");
                        }
                    }
                    Step::Key(keysym, name) => {
                        let keycode = XKeysymToKeycode(display, *keysym);
                        println!("selftest: pressing {name} (keycode {keycode})");
                        (xtest.as_ref().unwrap().key)(display, keycode as c_uint, 1, 0);
                        (xtest.as_ref().unwrap().key)(display, keycode as c_uint, 0, 0);
                        XFlush(display);
                    }
                    Step::ClickTask => {
                        if let Some(&r) = shell.layout.tasks.first() {
                            let (x, y) = centre(r, &shell);
                            println!("selftest: clicking the first task button at ({x}, {y})");
                            click_at(display, x, y);
                        }
                    }
                    Step::Screenshot(name) => {
                        if let Some(folder) = selftest {
                            shell.paint_bar(display, visual, depth);
                            shell.paint_menu(display, visual, depth);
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
                        if shell.menu.is_some() == *open {
                            println!("SELFTEST PASS: {what}");
                        } else {
                            failures.push((*what).to_string());
                            println!("SELFTEST FAIL: {what}");
                        }
                    }
                    Step::Finish => break 'events,
                }
            }

            while XPending(display) > 0 {
                let mut raw = [0u8; 192];
                XNextEvent(display, &mut raw);
                let event = parse_event(&raw);
                let on_bar = event.window == shell.bar_window;
                let on_menu = shell.menu.as_ref().is_some_and(|m| m.window == event.window);
                match event.kind {
                    EXPOSE => {
                        if on_bar {
                            shell.paint_bar(display, visual, depth);
                        } else if on_menu {
                            shell.paint_menu(display, visual, depth);
                        }
                    }
                    MOTION_NOTIFY if on_bar => {
                        // Hover glow is the XP/Vista/7 styles' own; the classic
                        // looks stay still under the pointer, as the originals did.
                        if look.style != BarStyle::Classic {
                            let hit = hit_bar(&shell.layout, event.x / scale, event.y / scale);
                            let part = pointer_part(hit);
                            if shell.bar.pointer != part {
                                shell.bar.pointer = part;
                                shell.paint_bar(display, visual, depth);
                            }
                        }
                    }
                    MOTION_NOTIFY if on_menu => {
                        if let Some(menu) = &mut shell.menu {
                            let hover = menu.render.layout.hit(&menu.render.menu, menu.render.style, event.x / scale, event.y / scale);
                            if menu.hover != hover {
                                menu.hover = hover;
                                if let Some(i) = hover {
                                    println!("menu hover: {:?}", clean_label(&menu.render.menu.entries[i].label));
                                }
                                shell.paint_menu(display, visual, depth);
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
                    LEAVE_NOTIFY if on_menu => {
                        if let Some(menu) = &mut shell.menu {
                            if menu.hover.is_some() {
                                menu.hover = None;
                                shell.paint_menu(display, visual, depth);
                            }
                        }
                    }
                    BUTTON_PRESS if event.code == 1 => {
                        if on_menu {
                            let inside = shell.menu.as_ref().is_some_and(|m| {
                                event.x >= 0 && event.y >= 0 && event.x < m.render.fb.width && event.y < m.render.fb.height
                            });
                            if inside {
                                let chosen = shell.menu.as_ref().and_then(|m| {
                                    m.render.layout.hit(&m.render.menu, m.render.style, event.x / scale, event.y / scale)
                                });
                                if let Some(i) = chosen {
                                    shell.choose(display, visual, depth, i);
                                }
                            } else if event.y_root >= shell.screen_h - shell.bar_h {
                                // A click on the bar while the menu is open:
                                // Start toggles shut, anything else closes the
                                // menu and then acts, as the originals did.
                                let hit = hit_bar(&shell.layout, event.x_root / scale, (event.y_root - (shell.screen_h - shell.bar_h)) / scale);
                                if hit == BarHit::Start {
                                    shell.close_menu(display, visual, depth, "Start clicked again");
                                } else {
                                    shell.close_menu(display, visual, depth, "clicked on the bar");
                                    shell.bar_press(display, root, visual, depth, event.x_root, event.y_root - (shell.screen_h - shell.bar_h));
                                }
                            } else {
                                // The grab reports clicks outside the menu here.
                                shell.close_menu(display, visual, depth, "clicked outside");
                            }
                        } else if on_bar {
                            shell.bar.pointer_down = true;
                            shell.bar_press(display, root, visual, depth, event.x, event.y);
                            shell.bar.pointer_down = false;
                        } else if shell.menu.is_some() {
                            shell.close_menu(display, visual, depth, "clicked outside");
                        }
                    }
                    BUTTON_RELEASE if event.code == 1 && on_bar => {
                        if shell.bar.pointer_down {
                            shell.bar.pointer_down = false;
                            shell.paint_bar(display, visual, depth);
                        }
                    }
                    KEY_PRESS => {
                        let keysym = XLookupKeysym(&mut raw, 0);
                        match keysym {
                            KEYSYM_ESCAPE if shell.menu.is_some() => {
                                shell.close_menu(display, visual, depth, "Esc");
                            }
                            KEYSYM_SUPER_L | KEYSYM_SUPER_R => {
                                if shell.menu.is_some() {
                                    shell.close_menu(display, visual, depth, "Super");
                                } else {
                                    shell.open_menu(display, root, visual, depth);
                                }
                            }
                            KEYSYM_UP | KEYSYM_DOWN if shell.menu.is_some() => {
                                let dir = if keysym == KEYSYM_DOWN { 1 } else { -1 };
                                if let Some(menu) = &mut shell.menu {
                                    menu.hover = step_hover(&menu.render.menu, menu.render.style, menu.hover, dir);
                                }
                                shell.paint_menu(display, visual, depth);
                            }
                            KEYSYM_RETURN if shell.menu.is_some() => {
                                if let Some(i) = shell.menu.as_ref().and_then(|m| m.hover) {
                                    shell.choose(display, visual, depth, i);
                                }
                            }
                            _ => {}
                        }
                    }
                    _ => {}
                }
            }
            if deadline.is_some_and(|d| Instant::now() >= d) {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        if shell.menu.is_some() {
            shell.close_menu(display, visual, depth, "exiting");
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
