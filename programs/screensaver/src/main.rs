//! The screen savers' Windows side. The savers themselves (the catalogue, the settings,
//! the animation) are `bevel_core::screensaver`; the Screen Saver page, the Settings
//! dialog and every decision behind registration are `bevel_core::display::saver`.
//! This program is only the host: windows, a timer, and the classic arguments.
//!
//! - `/s` — full screen on every monitor, cursor hidden, until the mouse really moves
//!   or a key or button is pressed. One borderless topmost window of our own per
//!   monitor; nothing of the system's is touched.
//! - `/p <hwnd>` — the preview: a child window filling the parent window given (the
//!   little monitor in Display Properties), living and dying with it.
//! - `/c`, or no argument — the chosen saver's Settings dialog.
//!
//! A saver slug after the switch (`/p 1234 mystify`) names which saver, so Display
//! Properties can preview and configure the one selected on its page before Apply;
//! Windows itself, starting the registered saver, passes only the classic switch and
//! the chosen saver is read from screensaver.txt in the data folder. Registering as
//! the user's screen saver is the Display page's opt-in (off by default, confirmed,
//! undoable there); this program never writes the registry and never replaces a
//! system `.scr` file. A password or lock on return is Windows' business only.
#![windows_subsystem = "windows"]

use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::time::Instant;

use bevel_core::display::saver::{self, ConfigPart, Mode, SaverConfig, SaverSettings};
use bevel_core::display::{self, Picture};
use bevel_core::fb::Framebuffer;
use bevel_core::screensaver::{Saver, SaverEra, SaverId};
use bevel_core::theme::Theme;
use bevel_winkit::kit::{self, Hosted, Kind};
use bevel_winkit::log::{data_dir, log};
use bevel_winkit::look;
use bevel_winkit::util::wide;
use windows_sys::Win32::Foundation::{GetLastError, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::core::BOOL;
use windows_sys::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BeginPaint, DIB_RGB_COLORS, EndPaint, EnumDisplayMonitors, GetMonitorInfoW,
    HDC, HMONITOR, InvalidateRect, MONITORINFO, PAINTSTRUCT, SRCCOPY, StretchDIBits,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Shell::FOLDERID_Pictures;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GWLP_USERDATA, GetClientRect, GetCursorPos,
    GetMessageW, GetWindowLongPtrW, IsWindow, KillTimer, MSG, PostQuitMessage, RegisterClassExW, SW_SHOW, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SetCursor, SetForegroundWindow, SetTimer, SetWindowLongPtrW, SetWindowPos,
    ShowCursor, ShowWindow, TranslateMessage, WM_ACTIVATEAPP, WM_CLOSE, WM_DESTROY, WM_KEYDOWN, WM_LBUTTONDOWN,
    WM_MBUTTONDOWN, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_PAINT, WM_RBUTTONDOWN, WM_SETCURSOR, WM_SIZE, WM_SYSKEYDOWN,
    WM_TIMER, WNDCLASSEXW, WS_CHILD, WS_EX_TOPMOST, WS_POPUP, WS_VISIBLE,
};

/// The animation timer (the kit keeps id 1 for a text field's caret).
const TICK: usize = 2;
/// About thirty frames a second, as the classic savers ran.
const TICK_MS: u32 = 33;
/// How far the mouse must really move, in screen pixels, to end a full-screen run
/// (the first move only marks where it started: starting the saver is not a move).
const MOUSE_THRESHOLD: i32 = 10;

fn settings_path() -> PathBuf {
    data_dir().join(saver::FILE)
}

fn load_settings() -> SaverSettings {
    SaverSettings::parse(&bevel_winkit::state_file::load(&settings_path()).text().unwrap_or_default())
}

/// Changes screensaver.txt: read again, changed, written whole; a file that cannot
/// be read is never replaced (`state_file::change`).
fn save_settings(change: impl FnOnce(&mut SaverSettings)) {
    let path = settings_path();
    let result = bevel_winkit::state_file::change(&path, "", |text| {
        let mut settings = SaverSettings::parse(text);
        change(&mut settings);
        settings.to_text()
    });
    if let Err(e) = result
        && !bevel_winkit::state_file::is_read_only(&e)
    {
        log(&format!("screen saver: could not save {}: {e}", bevel_winkit::log::path_kind(&path)));
    }
}

/// The pictures for the Photos saver: the person's Pictures folder, first ones by
/// name, decoded by Windows (GDI+ through winkit) and shrunk to `max_side`. The core
/// never reads files; it only sequences what it is handed. None readable: the
/// saver's own placeholder shows.
fn photos(max_side: i32, most: usize) -> Vec<Framebuffer> {
    let Some(folder) = bevel_winkit::shell::known_folder(&FOLDERID_Pictures) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = std::fs::read_dir(&folder)
        .map(|entries| {
            entries
                .filter_map(|entry| entry.ok().map(|e| e.path()))
                .filter(|path| {
                    path.extension()
                        .and_then(|e| e.to_str())
                        .is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "jpg" | "jpeg" | "png" | "bmp" | "gif"))
                })
                .collect()
        })
        .unwrap_or_default();
    files.sort();
    let mut pictures = Vec::new();
    for path in files {
        if pictures.len() >= most {
            break;
        }
        let Ok(bytes) = bevel_winkit::picture_file::load_file(&path) else { continue };
        let Ok(picture) = bevel_winkit::picture_file::read_owned(std::borrow::Cow::Owned(bytes)) else { continue };
        if picture.width <= 0 || picture.height <= 0 || i64::from(picture.width) * i64::from(picture.height) > 24_000_000 {
            continue;
        }
        pictures.push(shrunk(&picture, max_side));
    }
    if !pictures.is_empty() {
        log(&format!("screen saver: Photos shows {} pictures from the Pictures folder", pictures.len()));
    }
    pictures
}

/// A picture as a framebuffer of at most `max_side` on its longer side (never grown).
fn shrunk(picture: &Picture, max_side: i32) -> Framebuffer {
    let longer = picture.width.max(picture.height);
    let (w, h) = if longer > max_side {
        (
            (picture.width * max_side / longer).max(1),
            (picture.height * max_side / longer).max(1),
        )
    } else {
        (picture.width, picture.height)
    };
    let small = display::stretched(bevel_core::theme::Era::Win2000, picture, w, h);
    let mut fb = Framebuffer::new(w, h, 0xFF00_0000);
    for (dst, src) in fb.pixels.iter_mut().zip(&small.pixels) {
        *dst = src | 0xFF00_0000;
    }
    fb
}

/// Starts a saver with the person's settings for it (and their pictures, for Photos).
fn start_saver(id: SaverId, seed: u64, settings: &SaverSettings, preview: bool) -> Saver {
    let mut saver = Saver::new(id, seed, settings.config(id));
    if id == SaverId::Photos {
        let (max_side, most) = if preview { (320, 8) } else { (1280, 16) };
        saver.set_photos(photos(max_side, most));
    }
    saver
}

// ---- the full-screen and preview surfaces ----

#[derive(Clone, Copy, PartialEq, Eq)]
enum SurfaceKind {
    Full,
    Preview,
}

/// One monitor's (or the preview's) running saver.
struct Surface {
    kind: SurfaceKind,
    saver: Saver,
    theme: &'static Theme,
    fb: Framebuffer,
    last: Instant,
    /// Where the mouse was first seen (full screen only).
    mouse_from: Option<POINT>,
    /// The preview's parent window, whose death ends the preview.
    parent: HWND,
}

impl Surface {
    /// The framebuffer for a client of `w` x `h`: the preview paints at its own size;
    /// a full screen paints at most 960 across and is scaled up, as the classic
    /// savers' low resolution was (and so a 4K monitor stays cheap to paint).
    fn frame_size(&self, w: i32, h: i32) -> (i32, i32) {
        let (w, h) = (w.max(1), h.max(1));
        if self.kind == SurfaceKind::Preview {
            return (w, h);
        }
        let factor = ((w + 959) / 960).max(1);
        ((w / factor).max(1), (h / factor).max(1))
    }

    fn resize(&mut self, w: i32, h: i32) {
        let (fw, fh) = self.frame_size(w, h);
        if (self.fb.width, self.fb.height) != (fw, fh) {
            self.fb = Framebuffer::new(fw, fh, 0xFF00_0000);
            self.saver.paint(&mut self.fb, Some(self.theme));
        }
    }

    fn tick(&mut self, hwnd: HWND) {
        if self.kind == SurfaceKind::Preview && unsafe { IsWindow(self.parent) } == 0 {
            // SAFETY: our own window; its parent is gone, so the preview goes too.
            unsafe { DestroyWindow(hwnd) };
            return;
        }
        let now = Instant::now();
        let dt = now.duration_since(self.last).as_secs_f32();
        self.last = now;
        self.saver.step(dt);
        self.saver.paint(&mut self.fb, Some(self.theme));
        // SAFETY: our own window; the whole client is repainted.
        unsafe { InvalidateRect(hwnd, null(), 0) };
    }

    fn present(&self, hdc: HDC, client: &RECT) {
        if self.fb.width <= 0 || self.fb.height <= 0 {
            return;
        }
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: self.fb.width,
                biHeight: -self.fb.height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..Default::default()
            },
            ..Default::default()
        };
        // SAFETY: `fb.pixels` holds width*height 32-bit pixels matching `info`.
        unsafe {
            StretchDIBits(
                hdc,
                0,
                0,
                client.right - client.left,
                client.bottom - client.top,
                0,
                0,
                self.fb.width,
                self.fb.height,
                self.fb.pixels.as_ptr().cast(),
                &info,
                DIB_RGB_COLORS,
                SRCCOPY,
            );
        }
    }
}

/// The surface of a window, from its user data (null before it is set, and after
/// WM_DESTROY took it).
fn surface_of(hwnd: HWND) -> *mut Surface {
    // SAFETY: our own window class; the value is the Box pointer set at creation.
    unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut Surface }
}

unsafe extern "system" fn surface_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let surface = surface_of(hwnd);
    match msg {
        WM_TIMER if wparam == TICK => {
            if !surface.is_null() {
                // SAFETY: the Box lives until WM_DESTROY, on this thread.
                unsafe { (*surface).tick(hwnd) };
            }
            0
        }
        WM_PAINT => {
            let mut paint = PAINTSTRUCT::default();
            // SAFETY: our own window; BeginPaint/EndPaint pair.
            unsafe {
                let hdc = BeginPaint(hwnd, &mut paint);
                if !surface.is_null() {
                    let mut client = RECT::default();
                    GetClientRect(hwnd, &mut client);
                    (*surface).present(hdc, &client);
                }
                EndPaint(hwnd, &paint);
            }
            0
        }
        WM_SIZE => {
            if !surface.is_null() {
                let (w, h) = ((lparam & 0xFFFF) as i32, ((lparam >> 16) & 0xFFFF) as i32);
                // SAFETY: as above.
                unsafe { (*surface).resize(w, h) };
            }
            0
        }
        WM_SETCURSOR => {
            // Full screen: no cursor. The preview keeps the parent's.
            if !surface.is_null() && unsafe { (*surface).kind } == SurfaceKind::Full {
                // SAFETY: hiding our own window's cursor.
                unsafe { SetCursor(null_mut()) };
                return 1;
            }
            // SAFETY: the default handling for everything else.
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_MOUSEMOVE => {
            if !surface.is_null() && unsafe { (*surface).kind } == SurfaceKind::Full {
                let mut at = POINT::default();
                // SAFETY: a plain query into a local.
                unsafe { GetCursorPos(&mut at) };
                // SAFETY: as above.
                let surface = unsafe { &mut *surface };
                match surface.mouse_from {
                    None => surface.mouse_from = Some(at),
                    Some(from) if (at.x - from.x).abs() + (at.y - from.y).abs() > MOUSE_THRESHOLD => {
                        // SAFETY: our own window.
                        unsafe { DestroyWindow(hwnd) };
                    }
                    Some(_) => {}
                }
            }
            0
        }
        WM_KEYDOWN | WM_SYSKEYDOWN | WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_MOUSEWHEEL => {
            if !surface.is_null() && unsafe { (*surface).kind } == SurfaceKind::Full {
                // SAFETY: our own window; any input ends the saver, as the classics did.
                unsafe { DestroyWindow(hwnd) };
            }
            0
        }
        WM_ACTIVATEAPP => {
            // Alt-Tab away: the saver ends rather than lurking behind.
            if wparam == 0 && !surface.is_null() && unsafe { (*surface).kind } == SurfaceKind::Full {
                // SAFETY: our own window.
                unsafe { DestroyWindow(hwnd) };
            }
            0
        }
        WM_CLOSE => {
            // SAFETY: our own window.
            unsafe { DestroyWindow(hwnd) };
            0
        }
        WM_DESTROY => {
            // SAFETY: our own window and timer; the Box is taken back exactly once.
            unsafe {
                KillTimer(hwnd, TICK);
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                if !surface.is_null() {
                    drop(Box::from_raw(surface));
                }
                PostQuitMessage(0);
            }
            0
        }
        // SAFETY: the default handling for everything else.
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

const SURFACE_CLASS: &str = "BevelFrutiviaScreenSaver";

fn register_surface_class() -> bool {
    let name = wide(SURFACE_CLASS);
    let class = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        lpfnWndProc: Some(surface_proc),
        // SAFETY: this program's own instance handle.
        hInstance: unsafe { GetModuleHandleW(null()) },
        lpszClassName: name.as_ptr(),
        ..Default::default()
    };
    // SAFETY: a fully initialized class description (the name is copied by Windows).
    if unsafe { RegisterClassExW(&class) } == 0 {
        // Already registered by an earlier surface of this process is fine.
        // SAFETY: reads this thread's last error.
        let error = unsafe { GetLastError() };
        if error != 1410 {
            // ERROR_CLASS_ALREADY_EXISTS
            log(&format!("screen saver: RegisterClassExW error {error}"));
            return false;
        }
    }
    true
}

/// Makes one surface window and starts its timer. `rect` is where it stands (a
/// monitor's rectangle, or the preview parent's client area).
fn open_surface(kind: SurfaceKind, rect: RECT, parent: HWND, surface: Surface) -> Option<HWND> {
    if !register_surface_class() {
        return None;
    }
    let (ex_style, style) = match kind {
        SurfaceKind::Full => (WS_EX_TOPMOST, WS_POPUP | WS_VISIBLE),
        SurfaceKind::Preview => (0, WS_CHILD | WS_VISIBLE),
    };
    let class = wide(SURFACE_CLASS);
    let title = wide("Bevel Frutivia Screen Saver");
    // SAFETY: terminated strings that live through the call; no create parameter
    // (the surface is attached right after, before the window is shown).
    let hwnd = unsafe {
        CreateWindowExW(
            ex_style,
            class.as_ptr(),
            title.as_ptr(),
            style,
            rect.left,
            rect.top,
            rect.right - rect.left,
            rect.bottom - rect.top,
            parent,
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        )
    };
    if hwnd.is_null() {
        // SAFETY: reads this thread's last error.
        log(&format!("screen saver: CreateWindowExW error {}", unsafe { GetLastError() }));
        return None;
    }
    let mut surface = Box::new(surface);
    surface.resize(rect.right - rect.left, rect.bottom - rect.top);
    // SAFETY: our own window; the Box is reclaimed in WM_DESTROY.
    unsafe {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(surface) as isize);
        SetTimer(hwnd, TICK, TICK_MS, None);
        ShowWindow(hwnd, SW_SHOW);
    }
    Some(hwnd)
}

fn message_loop() {
    let mut msg = MSG::default();
    // SAFETY: the standard loop on this thread's queue.
    unsafe {
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

/// Every monitor's rectangle, the main one first; the main screen alone when
/// Windows says nothing.
fn monitors() -> Vec<RECT> {
    unsafe extern "system" fn each(monitor: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> BOOL {
        // SAFETY: `data` is the Vec of `monitors`, alive for the whole enumeration.
        let found = unsafe { &mut *(data as *mut Vec<(bool, RECT)>) };
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        // SAFETY: a monitor Windows just named; a valid out-struct.
        if unsafe { GetMonitorInfoW(monitor, &mut info) } != 0 {
            found.push((info.dwFlags & 1 != 0, info.rcMonitor)); // MONITORINFOF_PRIMARY
        }
        1
    }
    let mut found: Vec<(bool, RECT)> = Vec::new();
    // SAFETY: the callback only touches `found`, which outlives the call.
    unsafe { EnumDisplayMonitors(null_mut(), null(), Some(each), &mut found as *mut _ as LPARAM) };
    found.sort_by_key(|(main, _)| !*main);
    let rects: Vec<RECT> = found.into_iter().map(|(_, r)| r).collect();
    if rects.is_empty() { vec![look::main_screen().0] } else { rects }
}

/// `/s`: the saver full screen on every monitor until input ends it.
fn run_full(id: SaverId, settings: &SaverSettings, theme: &'static Theme) {
    let seed = settings.seed;
    // The next run starts from the next seed, so two runs in a row differ.
    save_settings(|settings| settings.seed = saver::next_seed(seed));
    let mut windows = Vec::new();
    for (i, rect) in monitors().into_iter().enumerate() {
        let surface = Surface {
            kind: SurfaceKind::Full,
            saver: start_saver(id, seed.wrapping_add(i as u64), settings, false),
            theme,
            fb: Framebuffer::new(1, 1, 0xFF00_0000),
            last: Instant::now(),
            mouse_from: None,
            parent: null_mut(),
        };
        if let Some(hwnd) = open_surface(SurfaceKind::Full, rect, null_mut(), surface) {
            windows.push(hwnd);
        }
    }
    if windows.is_empty() {
        log("screen saver: no window could be made");
        return;
    }
    log(&format!(
        "screen saver: {} full screen on {} monitor(s)",
        bevel_core::screensaver::info(id).name,
        windows.len()
    ));
    // SAFETY: our own windows; the cursor is hidden for the run and put back after.
    unsafe {
        ShowCursor(0);
        SetForegroundWindow(windows[0]);
        SetWindowPos(windows[0], null_mut(), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
    }
    message_loop();
    // SAFETY: pairs the ShowCursor above.
    unsafe { ShowCursor(1) };
}

/// `/p <hwnd>`: the preview inside the parent window given.
fn run_preview(id: SaverId, parent: usize, settings: &SaverSettings, theme: &'static Theme) {
    let parent = parent as HWND;
    // SAFETY: a plain query; a stale handle simply says no.
    if parent.is_null() || unsafe { IsWindow(parent) } == 0 {
        log("screen saver: /p without a parent window; nothing to preview in");
        return;
    }
    let mut client = RECT::default();
    // SAFETY: the parent window Windows named; a valid out-struct.
    unsafe { GetClientRect(parent, &mut client) };
    if client.right <= client.left || client.bottom <= client.top {
        client = RECT { left: 0, top: 0, right: 152, bottom: 112 };
    }
    let surface = Surface {
        kind: SurfaceKind::Preview,
        saver: start_saver(id, settings.seed, settings, true),
        theme,
        fb: Framebuffer::new(1, 1, 0xFF00_0000),
        last: Instant::now(),
        mouse_from: None,
        parent,
    };
    if open_surface(SurfaceKind::Preview, client, parent, surface).is_some() {
        message_loop();
    }
}

// ---- the Settings dialog (`/c`) ----

struct ConfigHost {
    form: SaverConfig,
}

impl Hosted for ConfigHost {
    type F = SaverConfig;

    fn form(&self) -> &SaverConfig {
        &self.form
    }
    fn form_mut(&mut self) -> &mut SaverConfig {
        &mut self.form
    }
    fn activate(part: ConfigPart) {
        match part {
            ConfigPart::Ok => {
                if let Some((id, config)) = kit::with::<ConfigHost, _>(|host| host.form.take()) {
                    save_settings(|settings| {
                        settings.chosen = Some(id);
                        settings.set_config(id, config);
                    });
                    log(&format!("screen saver: {} chosen, its settings saved", bevel_core::screensaver::info(id).name));
                }
                kit::close::<ConfigHost>();
            }
            ConfigPart::Cancel | ConfigPart::TitleClose => kit::close::<ConfigHost>(),
            _ => {}
        }
    }
    fn timers() -> &'static [(usize, u32)] {
        &[(TICK, 50)]
    }
    fn timer(&mut self, id: usize) -> bool {
        if id == TICK {
            self.form.step(0.05);
            true
        } else {
            false
        }
    }
    /// The bar changed its look or size: the dialog follows the size and colours.
    fn look_changed() {
        let (_era, paints) = look::load();
        kit::retheme_with::<ConfigHost>(paints, |_w, _h, now| (now.left, now.top));
    }
}

/// `/c`, or no argument: the Settings dialog.
fn run_configure(chosen: Option<SaverId>, settings: SaverSettings) {
    let (era, paints) = look::load();
    let saver_era = SaverEra::from_look(era, look::bar_style());
    let form = SaverConfig::new(era, saver_era, settings, chosen);
    let kind = Kind::Program { small: Some(saver::program_icon(16)), big: Some(saver::program_icon(32)) };
    let work = look::main_screen().0;
    let centered = |w: i32, h: i32| {
        (
            (work.left + (work.right - work.left - w) / 2).max(work.left),
            (work.top + (work.bottom - work.top - h) / 2).max(work.top),
        )
    };
    if kit::open_as(kind, ConfigHost { form }, paints, centered).is_none() {
        log("screen saver: its Settings window could not be made");
        return;
    }
    kit::run_until_closed::<ConfigHost>();
}

fn main() {
    // Where this run keeps its data, decided once, before anything is read or logged.
    let Some(args) = bevel_winkit::log::program_start() else {
        return;
    };
    // Never Bevel95's own folder as the working folder (decisions.md, "Folder windows").
    bevel_winkit::shell::start_in_profile();
    bevel_winkit::log::started();
    // A panic on a worker thread closes the windows: none is left looking alive.
    bevel_winkit::panic::install(bevel_winkit::panic::close_windows_after);
    bevel_winkit::font::extra::install();
    look::dpi_aware();

    let settings = load_settings();
    let (_era, paints) = look::load();
    match saver::parse_args(&args) {
        Mode::Run(named) => match named.or(settings.chosen) {
            Some(id) => run_full(id, &settings, paints.theme),
            None => log("screen saver: /s with no saver chosen; nothing runs (Display Properties, Screen Saver page)"),
        },
        Mode::Preview { parent, saver: named } => match named.or(settings.chosen) {
            Some(id) => run_preview(id, parent, &settings, paints.theme),
            None => log("screen saver: /p with no saver chosen; nothing to preview"),
        },
        Mode::Configure(named) => run_configure(named.or(settings.chosen), settings),
    }
}

