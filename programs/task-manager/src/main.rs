//! Task Manager's Windows side. The window (Windows 7 and Windows 10 styles)
//! is `bevel_core::task_manager`; this host reads the real machine once a
//! second (`host_data`: Toolhelp32 processes with CPU and working sets,
//! system CPU and memory, services, the person's own startup entries) and
//! carries out End Task only after an explicit confirmation — and never for
//! a critical system process, which it refuses with a clear warning instead.
//! The style is remembered in task-manager.txt in the data folder; an
//! argument of `7` or `10` chooses it for this run.
#![windows_subsystem = "windows"]

mod host_data;

use std::path::PathBuf;
use std::ptr::null_mut;

use bevel_core::task_manager::{self, Command, EndTaskWarning, Part, Style, TaskManagerWindow};
use bevel_winkit::kit::{self, Hosted, Kind};
use bevel_winkit::log::{data_dir, log};
use bevel_winkit::{look, menu, state_file};
use bevel_winkit::util::wide;
use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromRect};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    MB_ICONERROR, MB_ICONINFORMATION, MB_ICONWARNING, MB_OK, MB_YESNO, MessageBoxW, SW_MINIMIZE, SW_SHOWNORMAL,
    ShowWindow,
};

/// The one-second refresh timer (1 is the kit's caret).
const REFRESH: usize = 2;

struct Manager {
    form: TaskManagerWindow,
    sampler: host_data::Sampler,
}

impl Hosted for Manager {
    type F = TaskManagerWindow;

    fn form(&self) -> &TaskManagerWindow {
        &self.form
    }
    fn form_mut(&mut self) -> &mut TaskManagerWindow {
        &mut self.form
    }
    fn activate(part: Part) {
        match part {
            Part::Minimize => {
                if let Some(hwnd) = kit::hwnd::<Manager>() {
                    // SAFETY: our own window.
                    unsafe { ShowWindow(hwnd, SW_MINIMIZE) };
                }
            }
            Part::Close => kit::close::<Manager>(),
            Part::Menu(first) => menu_bar(first),
            Part::Icon => menu::track_window::<Manager>(Part::Icon, |form| form.era(), false, false),
            Part::EndTask => end_task(),
            Part::OpenMsConfig => open_msconfig(),
            Part::Ask(command) => run(command),
            _ => {}
        }
    }
    fn timers() -> &'static [(usize, u32)] {
        &[(REFRESH, 1000)]
    }
    fn timer(&mut self, id: usize) -> bool {
        if id != REFRESH {
            return false;
        }
        let (snapshot, cpu_total) = self.sampler.snapshot();
        self.form.set_snapshot(snapshot, cpu_total);
        true
    }
    fn look_changed() {
        let (era, paints) = look::load();
        kit::with::<Manager, _>(|manager| manager.form.set_era(era));
        kit::set_program_icons::<Manager>(&task_manager::program_icon(16), &task_manager::program_icon(32));
        kit::retheme_with::<Manager>(paints, |w, h, now| on_screen((now.left, now.top), w, h));
    }
}

fn owner() -> HWND {
    kit::hwnd::<Manager>().unwrap_or(null_mut())
}

fn tell(message: &str, icon: u32) {
    // SAFETY: our own window (or none) and terminated strings.
    unsafe { MessageBoxW(owner(), wide(message).as_ptr(), wide(task_manager::TITLE).as_ptr(), MB_OK | icon) };
}

fn run(command: Command) {
    match command {
        Command::Exit => kit::close::<Manager>(),
        Command::Refresh => refresh_now(),
        Command::Style(style) => {
            kit::update::<Manager>(|manager| manager.form.set_style(style));
            save_style(style);
        }
        Command::About => tell(
            "Windows Task Manager\n\nBevel Frutivia's recreation in the Windows 7 and \
             Windows 10 styles, reading the real processes of this computer. \
             No Microsoft code or assets.",
            MB_ICONINFORMATION,
        ),
    }
}

fn menu_bar(first: usize) {
    let menu = menu::MenuBar {
        count: task_manager::MENUS.len(),
        title_rect: TaskManagerWindow::title_rect,
        menu: |form, title| (form.era(), form.menu(title)),
        show_menu: TaskManagerWindow::show_menu,
        back_to_bar: TaskManagerWindow::back_to_bar,
        reached_by_keyboard: TaskManagerWindow::reached_by_keyboard,
        selection: None,
    };
    if let Some(choice) = menu::track_bar::<Manager>(first, menu)
        && let Some(command) = kit::with::<Manager, _>(|manager| manager.form.command_at(choice.title, choice.row)).flatten()
    {
        run(command);
    }
}

fn refresh_now() {
    kit::update::<Manager>(|manager| {
        let (snapshot, cpu_total) = manager.sampler.snapshot();
        manager.form.set_snapshot(snapshot, cpu_total);
    });
}

/// End Task / End Process: confirm first, refuse critical system processes
/// outright, and report what Windows said.
fn end_task() {
    let Some(intent) = kit::with::<Manager, _>(|manager| manager.form.end_task_intent()).flatten() else {
        return;
    };
    // SAFETY: a plain query about this process.
    if intent.pid == unsafe { windows_sys::Win32::System::Threading::GetCurrentProcessId() } {
        tell("That is this Task Manager itself.\n\nClose its window instead; it will not end itself.", MB_ICONINFORMATION);
        return;
    }
    if intent.warning == EndTaskWarning::CriticalSystemProcess {
        log(&format!("Task Manager: ending {} (pid {}) was refused: a critical system process", intent.name, intent.pid));
        tell(
            &format!(
                "\"{}\" is a critical system process.\n\n{}\n\nIt will not be ended from here.",
                intent.name,
                intent.warning.message()
            ),
            MB_ICONWARNING,
        );
        return;
    }
    let question = format!("End \"{}\" (pid {})?\n\n{}", intent.name, intent.pid, intent.warning.message());
    // SAFETY: our own window and terminated strings.
    let answer = unsafe {
        MessageBoxW(owner(), wide(&question).as_ptr(), wide(task_manager::TITLE).as_ptr(), MB_YESNO | MB_ICONWARNING)
    };
    if answer != 6 {
        // IDYES
        return;
    }
    match host_data::end_process(intent.pid) {
        Ok(()) => {
            log(&format!("Task Manager: {} (pid {}) was ended after confirmation", intent.name, intent.pid));
            kit::update::<Manager>(|manager| {
                manager.form.set_status_note(format!("\"{}\" was ended.", intent.name));
                let (snapshot, cpu_total) = manager.sampler.snapshot();
                manager.form.set_snapshot(snapshot, cpu_total);
            });
        }
        Err(code) => {
            log(&format!("Task Manager: {} (pid {}) could not be ended (error {code})", intent.name, intent.pid));
            tell(
                &format!(
                    "\"{}\" could not be ended.\n\nWindows refused (error {code}). It may belong to another user or to the system.",
                    intent.name
                ),
                MB_ICONERROR,
            );
        }
    }
}

/// Startup tab: changing entries lives in MSConfig, beside this program.
fn open_msconfig() {
    let sibling = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join("msconfig.exe")));
    let launched = sibling.filter(|path| path.is_file()).is_some_and(|path| {
        let (verb, file) = (wide("open"), wide(&path.to_string_lossy()));
        let params = wide("Startup");
        // SAFETY: terminated strings that live through the call.
        let result = unsafe { ShellExecuteW(owner(), verb.as_ptr(), file.as_ptr(), params.as_ptr(), std::ptr::null(), SW_SHOWNORMAL) };
        result as usize > 32
    });
    if !launched {
        tell(
            "MSConfig (msconfig.exe) was not found beside Task Manager.\n\nStartup entries are changed there, with confirmation.",
            MB_ICONINFORMATION,
        );
    }
}

fn style_path() -> PathBuf {
    data_dir().join("task-manager.txt")
}

fn save_style(style: Style) {
    let text = match style {
        Style::Win7 => "style win7\n",
        Style::Win10 => "style win10\n",
    };
    if let Err(e) = state_file::save(&style_path(), text)
        && !state_file::is_read_only(&e)
    {
        log(&format!("Task Manager: could not save {}: {e}", bevel_winkit::log::path_kind(&style_path())));
    }
}

fn saved_style() -> Option<Style> {
    let text = state_file::load(&style_path()).text()?;
    if text.contains("win10") {
        Some(Style::Win10)
    } else if text.contains("win7") {
        Some(Style::Win7)
    } else {
        None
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
    // The style: an argument wins, then the remembered one, then the look's
    // own (Vista/7 looks get the 7 style; the rest start in the 10 style).
    let style = match args.first().map(String::as_str) {
        Some("7") => Style::Win7,
        Some("10") => Style::Win10,
        _ => saved_style().unwrap_or(match look::bar_style() {
            bevel_core::theme::BarStyle::Seven | bevel_core::theme::BarStyle::Vista => Style::Win7,
            _ => Style::Win10,
        }),
    };
    let mut sampler = host_data::Sampler::new();
    let mut form = TaskManagerWindow::new(era, style);
    let (snapshot, cpu_total) = sampler.snapshot();
    form.set_snapshot(snapshot, cpu_total);
    let kind = Kind::Program { small: Some(task_manager::program_icon(16)), big: Some(task_manager::program_icon(32)) };
    let work = look::main_screen().0;
    let centered = |w: i32, h: i32| {
        on_screen((work.left + (work.right - work.left - w) / 2, work.top + (work.bottom - work.top - h) / 2), w, h)
    };
    if kit::open_as(kind, Manager { form, sampler }, paints, centered).is_none() {
        log("Task Manager: its window could not be made");
        return;
    }
    kit::run_until_closed::<Manager>();
}
