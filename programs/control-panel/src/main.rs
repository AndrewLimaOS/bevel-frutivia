//! The classic Control Panel's Windows side. The Panel itself (the catalogue of applets for
//! each look, the icon grid, XP's categories, Vista's and 7's list) is
//! `bevel_core::control_panel`; the window host and the look come from `bevel_winkit`, shared
//! with the bar and the games, as Calculator's host does it.
//!
//! Opening an applet never touches the registry or a system file; it only asks Windows to show
//! a settings page:
//!
//! - an applet Bevel95 has its own window for (Display, Add/Remove Programs, Date/Time,
//!   Taskbar) launches the sibling program of that name beside this one when it is there, and
//!   otherwise opens today's real equivalent (`OwnScreen::fallback`);
//! - a real applet opens through `control.exe` (by canonical name or `.cpl`), an `ms-settings:`
//!   page, or a system program resolved in the system folder, all with ShellExecuteW;
//! - an applet that is gone from today's Windows says so in a message box.
//!
//! It draws in the look Bevel95 is set to (3.1, 95, 98, 2000, XP, Vista or 7) and follows the
//! bar when the look changes. An argument naming an applet id (`control-panel.exe mouse`)
//! preselects it. Several can be open at once, as the real one allowed.
#![windows_subsystem = "windows"]

use std::ptr::null_mut;

use bevel_core::applet_screens::{self, AppletWindow, RegValue, Screen, Settings};
use bevel_core::control_panel::{self, Action, Applet, ControlPanelWindow, Look, OwnScreen, Part, Real};
use bevel_winkit::kit::{self, Hosted, Kind};
use bevel_winkit::log::log;
use bevel_winkit::look;
use bevel_winkit::menu;
use bevel_winkit::shell::system_program;
use bevel_winkit::util::wide;
use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromRect};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_ICONINFORMATION, MB_OK, MessageBoxW, SW_MINIMIZE, SW_SHOWNORMAL, ShowWindow};

/// The Control Panel window.
struct Panel {
    form: ControlPanelWindow,
}

impl Hosted for Panel {
    type F = ControlPanelWindow;

    fn form(&self) -> &ControlPanelWindow {
        &self.form
    }
    fn form_mut(&mut self) -> &mut ControlPanelWindow {
        &mut self.form
    }
    fn activate(part: Part) {
        match part {
            Part::Minimize => {
                if let Some(hwnd) = kit::hwnd::<Panel>() {
                    // SAFETY: our own window.
                    unsafe { ShowWindow(hwnd, SW_MINIMIZE) };
                }
            }
            Part::Close => kit::close::<Panel>(),
            Part::Icon => menu::track_window::<Panel>(Part::Icon, |form| form.look().era(), false, false),
            Part::ToggleView => kit::update::<Panel>(|panel| panel.form.toggle_view()),
            Part::Back => kit::update::<Panel>(|panel| panel.form.go_back()),
            Part::Breadcrumb => kit::update::<Panel>(|panel| panel.form.go_home()),
            Part::Open => open_selected(),
            Part::Maximize | Part::Search | Part::Item(_) | Part::ScrollUp | Part::ScrollDown | Part::ScrollTrack | Part::ScrollThumb => {}
        }
    }
    /// The bar changed its look or size: the Panel becomes that look's Control Panel.
    fn look_changed() {
        let (era, paints) = look::load();
        let look = Look::of(era, look::bar_style());
        kit::update::<Panel>(|panel| {
            panel.form.set_look(look);
            // The era's own icons from the person's pack (lot 10).
            panel.form.set_pack_icons(bevel_winkit::era_pack::control_panel_icons(look));
        });
        kit::set_program_icons::<Panel>(&control_panel::program_icon(16), &control_panel::program_icon(32));
        kit::retheme_with::<Panel>(paints, |w, h, now| on_screen((now.left, now.top), w, h));
    }
}

/// Starts `file` with `params` through the shell, as a double-click would. False when Windows
/// could not start it. `file` is a whole path (a system program, a sibling program) or an
/// `ms-settings:` address; never a bare name the working folder could shadow.
fn shell_execute(file: &str, params: Option<&str>) -> bool {
    let owner = kit::hwnd::<Panel>().unwrap_or(null_mut());
    let (verb, file_w) = (wide("open"), wide(file));
    let params_w = params.map(wide);
    let params_ptr = params_w.as_ref().map_or(std::ptr::null(), |p| p.as_ptr());
    // SAFETY: terminated strings that live through the call; no working folder is named, so the
    // started program inherits this one's (the profile folder, `start_in_profile`).
    let result = unsafe { ShellExecuteW(owner, verb.as_ptr(), file_w.as_ptr(), params_ptr, std::ptr::null(), SW_SHOWNORMAL) };
    if result as usize <= 32 {
        log(&format!("Control Panel: could not start {file} (ShellExecute error {})", result as usize));
        return false;
    }
    true
}

/// Opens today's real settings page `real` names.
fn open_real(real: Real) -> bool {
    match real {
        Real::ControlName(name) => shell_execute(&system_program("control.exe"), Some(&format!("/name {name}"))),
        Real::ControlArgs(args) => shell_execute(&system_program("control.exe"), Some(args)),
        Real::MsSettings(page) => shell_execute(&format!("ms-settings:{page}"), None),
        Real::SystemProgram(program) => shell_execute(&system_program(program), None),
    }
}

fn tell(message: &str, icon: u32) {
    let owner: HWND = kit::hwnd::<Panel>().unwrap_or(null_mut());
    // SAFETY: our own window (or none) and terminated strings that live through the call.
    unsafe { MessageBoxW(owner, wide(message).as_ptr(), wide(control_panel::TITLE).as_ptr(), MB_OK | icon) };
}

/// Carries out the selected applet's action.
fn open_selected() {
    let Some(applet) = kit::with::<Panel, _>(|panel| panel.form.selected_applet().copied()).flatten() else {
        return;
    };
    open_applet(applet);
}

fn open_applet(applet: Applet) {
    // Lot 4's own screens open in this program, in the Panel's look.
    if let Action::Own(screen) = applet.action
        && let Some(screen) = match screen {
            OwnScreen::Mouse => Some(Screen::Mouse),
            OwnScreen::Keyboard => Some(Screen::Keyboard),
            OwnScreen::Sounds => Some(Screen::Sounds),
            OwnScreen::Accessibility => Some(Screen::Accessibility),
            _ => None,
        }
    {
        open_applet_screen(screen);
        return;
    }
    match applet.action {
        Action::Own(screen) => {
            // Bevel95's own window, when a sibling program of that name stands beside this
            // one; until those windows are split out of the bar, today's real equivalent.
            let sibling = std::env::current_exe().ok().and_then(|exe| exe.parent().map(|dir| dir.join(screen.sibling_exe())));
            let launched = sibling.filter(|path| path.is_file()).is_some_and(|path| shell_execute(&path.to_string_lossy(), None));
            if !launched && !open_real(screen.fallback()) {
                tell(&format!("{} could not be opened.\n\nWindows could not start {}.", applet.name, screen.fallback().describe()), MB_ICONERROR);
            }
        }
        Action::Real(real) => {
            if !open_real(real) {
                tell(&format!("{} could not be opened.\n\nWindows could not start {}.", applet.name, real.describe()), MB_ICONERROR);
            }
        }
        Action::Unavailable(why) => {
            log(&format!("Control Panel: {} is unavailable ({why})", applet.name));
            tell(&format!("{} is not available on this computer.\n\n{why}.", applet.name), MB_ICONINFORMATION);
        }
    }
}

/// The part of the screen a window may use, of the screen nearest `wanted`.
fn work_area(wanted: &RECT) -> RECT {
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    // SAFETY: a valid rectangle and out-pointer.
    if unsafe { GetMonitorInfoW(MonitorFromRect(wanted, MONITOR_DEFAULTTONEAREST), &mut info) } == 0 {
        return look::main_screen().0;
    }
    info.rcWork
}

/// Where a window of `w` by `h` goes that wants to be at `at`: there, moved onto the nearest
/// screen if part of it would be off it.
fn on_screen(at: (i32, i32), w: i32, h: i32) -> (i32, i32) {
    let work = work_area(&RECT { left: at.0, top: at.1, right: at.0 + w, bottom: at.1 + h });
    (at.0.min(work.right - w).max(work.left), at.1.min(work.bottom - h).max(work.top))
}

fn main() {
    // Where this run keeps its data, decided once, before anything is read or logged.
    let Some(args) = bevel_winkit::log::program_start() else {
        return;
    };
    // Never Bevel95's own folder as the working folder (decisions.md, "Folder windows").
    bevel_winkit::shell::start_in_profile();
    bevel_winkit::log::started();
    // A panic on a worker thread closes the windows: none is left looking alive (decisions.md).
    bevel_winkit::panic::install(bevel_winkit::panic::close_windows_after);
    bevel_winkit::font::extra::install();
    look::dpi_aware();
    let (era, paints) = look::load();
    let look = Look::of(era, look::bar_style());
    let mut form = ControlPanelWindow::new(look);
    form.set_pack_icons(bevel_winkit::era_pack::control_panel_icons(look));
    // An argument naming an applet id preselects it (the Start menu's route can use it).
    if let Some(id) = args.first()
        && let Some(at) = control_panel::catalog(look).iter().position(|applet| applet.id == id)
    {
        if form.view() == control_panel::View::Categories {
            form.toggle_view();
        }
        form.select(at);
    }
    let kind = Kind::Program { small: Some(control_panel::program_icon(16)), big: Some(control_panel::program_icon(32)) };
    let work = look::main_screen().0;
    let centered = |w: i32, h: i32| {
        on_screen((work.left + (work.right - work.left - w) / 2, work.top + (work.bottom - work.top - h) / 2), w, h)
    };
    if kit::open_as(kind, Panel { form }, paints, centered).is_none() {
        log("Control Panel: its window could not be made");
        return;
    }
    kit::run_until_closed::<Panel>();
}

// ---- Lot 4: the Mouse, Keyboard, Sounds and Accessibility screens ----
//
// The screens and their write plans are the core's (`applet_screens`): per-user values
// under HKCU\Control Panel only, never HKLM, never a system file. This host reads the
// person's values, asks before writing anything, writes the plan, and tells Windows the
// setting changed (SystemParametersInfo) where Windows listens for it.

use windows_sys::Win32::Foundation::ERROR_SUCCESS;
use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SZ, RegCloseKey, RegCreateKeyExW,
    RegGetValueW, RegSetValueExW, RRF_RT_REG_SZ,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    IDYES, MB_ICONQUESTION, MB_YESNO, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE, SPI_SETDOUBLECLICKTIME, SPI_SETKEYBOARDDELAY,
    SPI_SETKEYBOARDSPEED, SPI_SETMOUSE, SPI_SETMOUSESPEED, SPI_SETSNAPTODEFBUTTON, SPI_SETWHEELSCROLLLINES,
    SystemParametersInfoW,
};

/// A string value under HKCU, if it is there.
fn read_sz(key: &str, name: &str) -> Option<String> {
    let (key_w, name_w) = (wide(key), wide(name));
    let mut bytes = 512u32;
    let mut buf = vec![0u16; 256];
    // SAFETY: terminated strings and a buffer sized as told.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key_w.as_ptr(),
            if name.is_empty() { std::ptr::null() } else { name_w.as_ptr() },
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buf.as_mut_ptr().cast(),
            &mut bytes,
        )
    };
    if status != ERROR_SUCCESS {
        return None;
    }
    let len = (bytes as usize / 2).min(buf.len());
    let text: Vec<u16> = buf[..len].iter().copied().take_while(|c| *c != 0).collect();
    Some(String::from_utf16_lossy(&text))
}

fn read_i32(key: &str, name: &str) -> Option<i32> {
    read_sz(key, name)?.trim().parse().ok()
}

/// The person's settings for `screen`, as read (defaults where a value is not there).
fn read_settings(screen: Screen) -> Settings {
    let mouse = "Control Panel\\Mouse";
    let desktop = "Control Panel\\Desktop";
    let keyboard = "Control Panel\\Keyboard";
    let settings = Settings::from_read(screen, |id| match id {
        "swap_buttons" => read_i32(mouse, "SwapMouseButtons"),
        "double_click_speed" => read_i32(mouse, "DoubleClickSpeed"),
        "pointer_speed" => read_i32(mouse, "MouseSensitivity"),
        "enhance_pointer" => read_i32(mouse, "MouseSpeed"),
        "snap_to" => read_i32(mouse, "SnapToDefaultButton"),
        "pointer_trails" => read_i32(mouse, "MouseTrails"),
        "wheel_lines" => read_i32(desktop, "WheelScrollLines"),
        "repeat_delay" => read_i32(keyboard, "KeyboardDelay"),
        "repeat_rate" => read_i32(keyboard, "KeyboardSpeed"),
        "cursor_blink" => read_i32(desktop, "CursorBlinkRate").filter(|v| *v > 0),
        "scheme" => read_sz("AppEvents\\Schemes", "").map(|name| i32::from(name.eq_ignore_ascii_case(".None"))),
        "sticky_keys" => flag_on("Control Panel\\Accessibility\\StickyKeys"),
        "filter_keys" => flag_on("Control Panel\\Accessibility\\FilterKeys"),
        "toggle_keys" => flag_on("Control Panel\\Accessibility\\ToggleKeys"),
        "sound_sentry" => flag_on("Control Panel\\Accessibility\\SoundSentry"),
        "high_contrast" => flag_on("Control Panel\\Accessibility\\HighContrast"),
        "mouse_keys" => flag_on("Control Panel\\Accessibility\\MouseKeys"),
        _ => None,
    });
    if screen == Screen::Accessibility {
        let flags = [
            ("sticky_keys", "Control Panel\\Accessibility\\StickyKeys"),
            ("filter_keys", "Control Panel\\Accessibility\\FilterKeys"),
            ("toggle_keys", "Control Panel\\Accessibility\\ToggleKeys"),
            ("sound_sentry", "Control Panel\\Accessibility\\SoundSentry"),
            ("high_contrast", "Control Panel\\Accessibility\\HighContrast"),
            ("mouse_keys", "Control Panel\\Accessibility\\MouseKeys"),
        ]
        .iter()
        .filter_map(|(id, key)| read_sz(key, "Flags").and_then(|v| v.trim().parse::<i64>().ok()).map(|flags| (*id, flags)))
        .collect();
        settings.with_flags(flags)
    } else {
        settings
    }
}

fn flag_on(key: &str) -> Option<i32> {
    read_sz(key, "Flags")?.trim().parse::<i64>().ok().map(|flags| i32::from(flags & 1 == 1))
}

/// Writes one planned value under HKCU. False when Windows refused it.
fn write_value(key: &str, name: &str, value: &RegValue) -> bool {
    let key_w = wide(key);
    let mut handle: HKEY = null_mut();
    // SAFETY: a terminated path and a valid out-pointer.
    let status = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            key_w.as_ptr(),
            0,
            std::ptr::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE | KEY_READ,
            std::ptr::null(),
            &mut handle,
            null_mut(),
        )
    };
    if status != ERROR_SUCCESS {
        log(&format!("Control Panel: could not open HKCU\\{key} to write (error {status})"));
        return false;
    }
    let name_w = wide(name);
    let (kind, bytes): (u32, Vec<u8>) = match value {
        RegValue::Sz(text) => {
            let mut wide_text = wide(text);
            wide_text.push(0);
            (REG_SZ, wide_text.iter().flat_map(|c| c.to_le_bytes()).collect())
        }
        RegValue::Dword(number) => (4, number.to_le_bytes().to_vec()),
    };
    // SAFETY: the key just opened; the name (or none, for the default value) and the bytes
    // live through the call.
    let status = unsafe {
        RegSetValueExW(handle, if name.is_empty() { std::ptr::null() } else { name_w.as_ptr() }, 0, kind, bytes.as_ptr(), bytes.len() as u32)
    };
    // SAFETY: the key opened above.
    unsafe { RegCloseKey(handle) };
    if status != ERROR_SUCCESS {
        log(&format!("Control Panel: could not write HKCU\\{key} value {name} (error {status})"));
        return false;
    }
    true
}

/// Tells Windows a setting changed, where it listens for that one.
fn tell_windows(screen: Screen, settings: &Settings) {
    let flags = SPIF_UPDATEINIFILE | SPIF_SENDCHANGE;
    let mut spi = |action: u32, param: u32| {
        // SAFETY: documented actions with plain numbers.
        unsafe { SystemParametersInfoW(action, param, null_mut(), flags) };
    };
    match screen {
        Screen::Mouse => {
            if let Some(speed) = settings.value("pointer_speed") {
                // SAFETY: SPI_SETMOUSESPEED takes the speed itself as pvParam.
                unsafe { SystemParametersInfoW(SPI_SETMOUSESPEED, 0, speed as usize as *mut std::ffi::c_void, flags) };
            }
            spi(SPI_SETMOUSE, 0);
            if let Some(ms) = settings.value("double_click_speed") {
                spi(SPI_SETDOUBLECLICKTIME, ms.max(0) as u32);
            }
            if let Some(on) = settings.value("snap_to") {
                spi(SPI_SETSNAPTODEFBUTTON, on.max(0) as u32);
            }
            if let Some(lines) = settings.value("wheel_lines") {
                spi(SPI_SETWHEELSCROLLLINES, lines.max(0) as u32);
            }
        }
        Screen::Keyboard => {
            if let Some(delay) = settings.value("repeat_delay") {
                spi(SPI_SETKEYBOARDDELAY, delay.max(0) as u32);
            }
            if let Some(rate) = settings.value("repeat_rate") {
                spi(SPI_SETKEYBOARDSPEED, rate.max(0) as u32);
            }
        }
        Screen::Sounds | Screen::Accessibility => {}
    }
}

/// One applet screen's window.
struct AppletHost {
    form: AppletWindow,
}

impl Hosted for AppletHost {
    type F = AppletWindow;
    fn form(&self) -> &AppletWindow {
        &self.form
    }
    fn form_mut(&mut self) -> &mut AppletWindow {
        &mut self.form
    }
    fn activate(part: applet_screens::Part) {
        match part {
            applet_screens::Part::Cancel | applet_screens::Part::TitleClose => kit::close::<AppletHost>(),
            applet_screens::Part::RealSettings => {
                let screen = kit::with::<AppletHost, _>(|h| h.form.screen());
                if let Some(screen) = screen
                    && !open_real(screen.real())
                {
                    tell(&format!("{} could not be opened.", screen.real().describe()), MB_ICONERROR);
                }
            }
            applet_screens::Part::Ok => {
                if apply_applet() {
                    kit::close::<AppletHost>();
                }
            }
            applet_screens::Part::Apply => {
                apply_applet();
            }
            _ => {}
        }
    }
}

/// Applies what changed, after asking: the confirmation names every change. True when there
/// was nothing to do or the person said yes and it was written.
fn apply_applet() -> bool {
    let Some((screen, changes, plan)) =
        kit::with::<AppletHost, _>(|h| (h.form.screen(), h.form.settings.change_words(), h.form.settings.write_plan()))
    else {
        return true;
    };
    if plan.is_empty() {
        return true;
    }
    let owner = kit::hwnd::<AppletHost>().unwrap_or(null_mut());
    let text = format!(
        "Apply these changes to your own settings?\n\n{}\n\nThey are written under your user account only (HKCU); no system file is touched.",
        changes.join("\n")
    );
    // SAFETY: our own window and terminated strings.
    let answer = unsafe {
        MessageBoxW(owner, wide(&text).as_ptr(), wide(screen.title(Look::Seven)).as_ptr(), MB_YESNO | MB_ICONQUESTION)
    };
    if answer != IDYES {
        return false;
    }
    let mut all = true;
    for write in &plan {
        all &= write_value(write.key, write.name, &write.value);
    }
    if all {
        kit::update::<AppletHost>(|h| {
            h.form.settings.applied();
            tell_windows(screen, &h.form.settings);
        });
    } else {
        tell("Some settings could not be written. Nothing else was changed.", MB_ICONERROR);
    }
    all
}

fn open_applet_screen(screen: Screen) {
    let (era, paints) = look::load();
    let look = Look::of(era, look::bar_style());
    let form = AppletWindow::new(look, read_settings(screen));
    let owner = kit::hwnd::<Panel>().unwrap_or(null_mut());
    let work = look::main_screen().0;
    let centered = move |w: i32, h: i32| on_screen((work.left + (work.right - work.left - w) / 2, work.top + (work.bottom - work.top - h) / 2), w, h);
    let kind = if owner.is_null() {
        Kind::Program { small: Some(control_panel::program_icon(16)), big: Some(control_panel::program_icon(32)) }
    } else {
        Kind::Dialog { owner }
    };
    if kit::open_another(kind, AppletHost { form }, paints, centered).is_none() {
        log("Control Panel: an applet screen could not be made");
    }
}
