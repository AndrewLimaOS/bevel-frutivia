//! System Configuration's Windows side. The window and the model are
//! `bevel_core::msconfig`; this host reads the person's own startup entries,
//! services and boot entry (`startup_host`), and writes only after an
//! explicit confirmation, only the current user's `Run` key and Startup
//! folder. Services and boot settings are never written from here.
#![windows_subsystem = "windows"]

mod startup_host;

use std::ptr::null_mut;

use bevel_core::msconfig::{self, MsConfig, MsConfigWindow, Part, ToggleIntent};
use bevel_winkit::kit::{self, Hosted, Kind};
use bevel_winkit::log::log;
use bevel_winkit::look;
use bevel_winkit::menu;
use bevel_winkit::shell::system_program;
use bevel_winkit::util::wide;
use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromRect};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    MB_ICONERROR, MB_ICONINFORMATION, MB_ICONQUESTION, MB_OK, MB_YESNO, MessageBoxW, SW_MINIMIZE, SW_SHOWNORMAL,
    ShowWindow,
};

struct Config {
    form: MsConfigWindow,
}

impl Hosted for Config {
    type F = MsConfigWindow;

    fn form(&self) -> &MsConfigWindow {
        &self.form
    }
    fn form_mut(&mut self) -> &mut MsConfigWindow {
        &mut self.form
    }
    fn activate(part: Part) {
        match part {
            Part::Minimize => {
                if let Some(hwnd) = kit::hwnd::<Config>() {
                    // SAFETY: our own window.
                    unsafe { ShowWindow(hwnd, SW_MINIMIZE) };
                }
            }
            Part::Close | Part::Ok | Part::Cancel => kit::close::<Config>(),
            Part::Icon => menu::track_window::<Config>(Part::Icon, |form| form.era(), false, false),
            Part::ToggleStartup(row) => toggle_startup(row),
            Part::ToggleService(row) => explain_service(row),
            Part::EnableAll => toggle_all(true),
            Part::DisableAll => toggle_all(false),
            Part::Launch => launch_tool(),
            _ => {}
        }
    }
    fn look_changed() {
        let (era, paints) = look::load();
        kit::with::<Config, _>(|config| config.form.set_era(era));
        kit::set_program_icons::<Config>(&msconfig::program_icon(16), &msconfig::program_icon(32));
        kit::retheme_with::<Config>(paints, |w, h, now| on_screen((now.left, now.top), w, h));
    }
}

fn owner() -> HWND {
    kit::hwnd::<Config>().unwrap_or(null_mut())
}

fn tell(message: &str, icon: u32) {
    // SAFETY: our own window (or none) and terminated strings.
    unsafe { MessageBoxW(owner(), wide(message).as_ptr(), wide(msconfig::TITLE).as_ptr(), MB_OK | icon) };
}

/// Yes/No question; true only on an explicit Yes.
fn confirm(message: &str) -> bool {
    // SAFETY: our own window (or none) and terminated strings.
    let answer = unsafe {
        MessageBoxW(owner(), wide(message).as_ptr(), wide(msconfig::TITLE).as_ptr(), MB_YESNO | MB_ICONQUESTION)
    };
    answer == 6 // IDYES
}

/// Re-reads the startup entries into the window, keeping the tab.
fn reload(note: String) {
    let entries = startup_host::read_entries();
    kit::update::<Config>(|config| {
        let mut fresh = config.form.config.clone();
        fresh.entries.clear();
        for entry in entries {
            fresh.add_entry(entry);
        }
        config.form.set_config(fresh);
        config.form.set_status_note(note);
    });
}

/// One Startup check box: confirm, write the person's own entry, report.
fn toggle_startup(row: usize) {
    let Some((intent, command)) = kit::with::<Config, _>(|config| {
        let intent = config.form.toggle_intent(row)?;
        let command = config.form.startup_at(row).map(|entry| entry.command.clone()).unwrap_or_default();
        Some((intent, command))
    })
    .flatten() else {
        return;
    };
    let question = format!("{}\n\nCommand: {command}", intent.confirmation_message());
    if !confirm(&question) {
        return;
    }
    apply_intents(vec![intent]);
}

/// Enable all / Disable all: one confirmation naming every entry, then each
/// write in turn; failures are reported, successes stand.
fn toggle_all(enabled: bool) {
    let intents = kit::with::<Config, _>(|config| {
        if enabled {
            config.form.config.request_enable_all()
        } else {
            config.form.config.request_disable_all()
        }
    })
    .unwrap_or_default();
    if intents.is_empty() {
        return;
    }
    let verb = if enabled { "Enable" } else { "Disable" };
    let names: Vec<&str> = intents.iter().take(12).map(|intent| intent.name.as_str()).collect();
    let more = if intents.len() > names.len() {
        format!("\n...and {} more", intents.len() - names.len())
    } else {
        String::new()
    };
    let question = format!(
        "{verb} {} startup items at your sign-in? This only changes your own startup entries.\n\n{}{more}",
        intents.len(),
        names.join("\n")
    );
    if !confirm(&question) {
        return;
    }
    apply_intents(intents);
}

fn apply_intents(intents: Vec<ToggleIntent>) {
    let mut done = 0;
    let mut failures: Vec<String> = Vec::new();
    for intent in &intents {
        match startup_host::apply_toggle(intent) {
            Ok(()) => done += 1,
            Err(why) => failures.push(format!("{}: {why}", intent.name)),
        }
    }
    log(&format!("MSConfig: {done} startup change(s) written, {} refused", failures.len()));
    reload(if failures.is_empty() {
        format!("{done} startup change(s) written. They take effect at your next sign-in.")
    } else {
        format!("{done} written, {} refused. See the message for why.", failures.len())
    });
    if !failures.is_empty() {
        tell(&format!("Some changes were not made:\n\n{}", failures.join("\n")), MB_ICONERROR);
    }
}

/// A Services check box: display only, and the window says so plainly.
fn explain_service(row: usize) {
    let Some(intent) = kit::with::<Config, _>(|config| config.form.service_intent(row)).flatten() else {
        return;
    };
    tell(&intent.confirmation_message(), MB_ICONINFORMATION);
}

/// Tools > Launch: the selected Windows tool, resolved in the system folder,
/// started only on this click.
fn launch_tool() {
    let Some(tool) = kit::with::<Config, _>(|config| config.form.selected_tool()).flatten() else {
        return;
    };
    let (program, params) = match tool.command.split_once(' ') {
        Some((program, params)) => (program, Some(params)),
        None => (tool.command, None),
    };
    let file = system_program(program);
    let (verb, file_w) = (wide("open"), wide(&file));
    let params_w = params.map(wide);
    let params_ptr = params_w.as_ref().map_or(std::ptr::null(), |p| p.as_ptr());
    // SAFETY: terminated strings that live through the call; the tool is a
    // whole path in the system folder, never a bare name.
    let result = unsafe { ShellExecuteW(owner(), verb.as_ptr(), file_w.as_ptr(), params_ptr, std::ptr::null(), SW_SHOWNORMAL) };
    if result as usize <= 32 {
        log(&format!("MSConfig: {} could not be started (ShellExecute error {})", tool.name, result as usize));
        tell(&format!("{} could not be started on this computer.", tool.name), MB_ICONERROR);
    }
}

fn work_area(wanted: &RECT) -> RECT {
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    // SAFETY: a valid rectangle and out-pointer.
    if unsafe { GetMonitorInfoW(MonitorFromRect(wanted, MONITOR_DEFAULTTONEAREST), &mut info) } == 0 {
        return look::main_screen().0;
    }
    info.rcWork
}

fn on_screen(at: (i32, i32), w: i32, h: i32) -> (i32, i32) {
    let work = work_area(&RECT { left: at.0, top: at.1, right: at.0 + w, bottom: at.1 + h });
    (at.0.min(work.right - w).max(work.left), at.1.min(work.bottom - h).max(work.top))
}

fn main() {
    let Some(args) = bevel_winkit::log::program_start() else {
        return;
    };
    bevel_winkit::shell::start_in_profile();
    bevel_winkit::log::started();
    bevel_winkit::panic::install(bevel_winkit::panic::close_windows_after);
    bevel_winkit::font::extra::install();
    look::dpi_aware();
    let (era, paints) = look::load();
    let mut config = MsConfig::new();
    for entry in startup_host::read_entries() {
        config.add_entry(entry);
    }
    config.services = startup_host::read_services();
    config.boot = startup_host::read_boot();
    let mut form = MsConfigWindow::new(era, config);
    // An argument naming a tab opens on it (the Start menu's route can use it).
    if let Some(arg) = args.first()
        && let Some(tab) = msconfig::Tab::ALL.iter().find(|tab| tab.label().eq_ignore_ascii_case(arg))
    {
        form.set_tab(*tab);
    }
    let kind = Kind::Program { small: Some(msconfig::program_icon(16)), big: Some(msconfig::program_icon(32)) };
    let work = look::main_screen().0;
    let centered = |w: i32, h: i32| {
        on_screen((work.left + (work.right - work.left - w) / 2, work.top + (work.bottom - work.top - h) / 2), w, h)
    };
    if kit::open_as(kind, Config { form }, paints, centered).is_none() {
        log("MSConfig: its window could not be made");
        return;
    }
    kit::run_until_closed::<Config>();
}
