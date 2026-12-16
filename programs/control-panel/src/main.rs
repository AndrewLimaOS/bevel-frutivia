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

use bevel_core::control_panel::{self, Action, Applet, ControlPanelWindow, Look, Part, Real};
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
            Part::Open => open_selected(),
            Part::Maximize | Part::Item(_) | Part::ScrollUp | Part::ScrollDown | Part::ScrollTrack | Part::ScrollThumb => {}
        }
    }
    /// The bar changed its look or size: the Panel becomes that look's Control Panel.
    fn look_changed() {
        let (era, paints) = look::load();
        let look = Look::of(era, look::bar_style());
        kit::update::<Panel>(|panel| panel.form.set_look(look));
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
