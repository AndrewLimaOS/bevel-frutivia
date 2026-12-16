//! The prototype's X11 window: the bar as a dock along the bottom of the screen,
//! painted by the core and put on screen with `XPutImage`. It talks to libX11
//! directly (a handful of calls), so the prototype pulls in no windowing crate;
//! a shipped build will decide between this, xcb and Wayland's layer-shell
//! (see README.md). What is here is deliberately the minimum that proves the
//! painting reaches a real window: no input handling yet, no struts reserved
//! with the window manager beyond the dock window type.

use std::ffi::{c_char, c_int, c_uchar, c_uint, c_ulong, c_void, CString};
use std::path::Path;

use bevel_core::fb::Framebuffer;

use crate::{render_bar, write_png, Look};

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
}

const Z_PIXMAP: c_int = 2;
const EXPOSURE_MASK: i64 = 1 << 15;
const STRUCTURE_NOTIFY_MASK: i64 = 1 << 17;
const XA_ATOM: Atom = 4;
const PROP_MODE_REPLACE: c_int = 0;

/// Reads the whole root window back into a framebuffer (the prototype's screenshot:
/// it proves what the server actually shows, bar included).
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

pub fn run(look: Look, scale: i32, seconds: u64, screenshot: Option<&Path>) -> Result<(), String> {
    // SAFETY: every call below is a plain libX11 call on the display opened here;
    // pointers handed over are to live locals/buffers for the call's duration, and
    // the image buffer outlives the XPutImage that reads it.
    unsafe {
        let display = XOpenDisplay(std::ptr::null());
        if display.is_null() {
            return Err("cannot open the X display (is $DISPLAY set? try xvfb-run)".into());
        }
        let root = XDefaultRootWindow(display);
        let mut attrs: XWindowAttributes = std::mem::zeroed();
        if XGetWindowAttributes(display, root, &mut attrs) == 0 {
            XCloseDisplay(display);
            return Err("cannot read the root window's size".into());
        }
        let (screen_w, screen_h, depth, visual) = (attrs.width, attrs.height, attrs.depth, attrs.visual);

        // Paint the bar for the screen's width (at 1x, then enlarged), and open a
        // dock window of exactly the painted size along the bottom edge.
        let fb = render_bar(look, screen_w / scale, scale);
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
        XSelectInput(display, window, EXPOSURE_MASK | STRUCTURE_NOTIFY_MASK);
        XMapWindow(display, window);
        let gc = XCreateGC(display, window, 0, std::ptr::null_mut());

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
            XCloseDisplay(display);
            return Err("XCreateImage failed".into());
        }
        // The framebuffer's pixels are 0xAARRGGBB values; on a little-endian
        // machine that is the byte order X expects for the usual 24/32-bit visual.
        (*image).byte_order = 0; // LSBFirst
        let paint = |display: *mut Display| {
            XPutImage(display, window, gc, image, 0, 0, 0, 0, bar_w as c_uint, bar_h as c_uint);
            XFlush(display);
        };
        paint(display);
        XSync(display, 0);
        println!(
            "{} bar on X11: {}x{} dock at the bottom of a {}x{} screen (depth {})",
            look.title(),
            bar_w,
            bar_h,
            screen_w,
            screen_h,
            depth
        );

        if let Some(path) = screenshot {
            // Let the server settle, repaint once (the first paint can race the map),
            // then read the root window back.
            std::thread::sleep(std::time::Duration::from_millis(300));
            paint(display);
            XSync(display, 0);
            let shot = screenshot_root(display, root, screen_w, screen_h)?;
            write_png(&shot, path)?;
            println!("screenshot {}x{} -> {}", shot.width, shot.height, path.display());
        }

        // Stay up for the time asked (0: until killed or the window is closed),
        // repainting on Expose. Input is not handled yet.
        let deadline = (seconds > 0).then(|| std::time::Instant::now() + std::time::Duration::from_secs(seconds));
        loop {
            while XPending(display) > 0 {
                let mut event = [0u8; 192];
                XNextEvent(display, &mut event);
                let kind = i32::from_ne_bytes(event[0..4].try_into().unwrap());
                if kind == 12 {
                    // Expose
                    paint(display);
                }
            }
            if deadline.is_some_and(|d| std::time::Instant::now() >= d) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        // The image borrows `pixels`; detach it before destroying so libX11 does
        // not free Rust's buffer.
        (*image).data = std::ptr::null_mut();
        XDestroyImage(image);
        XCloseDisplay(display);
        Ok(())
    }
}
