//! 3D Pinball's Windows side. The game itself (physics, table, missions,
//! ranks, board, menus, high scores) is `bevel_core::pinball`; the window
//! host, the menus and the look come from `bevel_winkit`, shared with the
//! bar and the other games. It keeps what it remembers in pinball.txt in
//! Bevel95's data folder (%LOCALAPPDATA% on a normal install).
//!
//! The shared window host reports key presses, not releases, so the held
//! keys (Z and / or the Shifts for the flippers, Space for the plunger) are
//! polled here on the game clock with GetAsyncKeyState, only while this
//! window is in front, and told to the form (`set_held`).
#![windows_subsystem = "windows"]

mod sound;

use std::path::PathBuf;

use bevel_core::pinball::window::{self, Command, Event, Part, PinballWindow, Statistics, TITLE};
use bevel_winkit::kit::{self, Hosted, Kind};
use bevel_winkit::log::{data_dir, log};
use bevel_winkit::look;
use bevel_winkit::menu;
use bevel_winkit::state_file::{self, Read};
use bevel_winkit::util::wide;
use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromRect};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LSHIFT, VK_OEM_2, VK_RSHIFT, VK_SPACE};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, GetForegroundWindow, GetWindowThreadProcessId, IsIconic, SW_MINIMIZE, SW_RESTORE,
    SetForegroundWindow, ShowWindow,
};

/// The game clock's timer (the host keeps id 1 for a text field's caret):
/// about sixty frames a second, the physics' pace.
const CLOCK: usize = 2;
const TICK_MS: u32 = 16;

struct GameWindow {
    minimized: bool,
    form: PinballWindow,
}

impl Hosted for GameWindow {
    type F = PinballWindow;

    fn form(&self) -> &PinballWindow {
        &self.form
    }
    fn form_mut(&mut self) -> &mut PinballWindow {
        &mut self.form
    }
    fn activate(part: Part) {
        match part {
            Part::Minimize => {
                if let Some(hwnd) = kit::hwnd::<GameWindow>() {
                    // SAFETY: our own window.
                    unsafe { ShowWindow(hwnd, SW_MINIMIZE) };
                }
            }
            Part::Close => kit::close::<GameWindow>(),
            Part::Menu(first) => menu_bar(first),
            Part::Icon => window_menu(false, false),
            Part::TitleMenu => window_menu(true, false),
            Part::KeyMenu => window_menu(false, true),
            Part::Ask(command) => run(command),
            Part::Maximize | Part::Board => {}
        }
    }
    fn timers() -> &'static [(usize, u32)] {
        &[(CLOCK, TICK_MS)]
    }
    fn timer_needed(&self, id: usize) -> bool {
        id != CLOCK || (self.form.clock_running() && !self.minimized)
    }
    fn timer(&mut self, id: usize) -> bool {
        if id != CLOCK {
            return false;
        }
        // The held keys, polled only while this window is in front: a flipper
        // key held in another program must not play this table.
        let front = kit::hwnd::<GameWindow>().is_some_and(|hwnd| {
            // SAFETY: comparing two window handles; nothing is read through them.
            unsafe { GetForegroundWindow() == hwnd }
        });
        let down = |vk: u16| front && unsafe { GetAsyncKeyState(i32::from(vk)) } < 0;
        self.form.set_held(
            down(u16::from(b'Z')) || down(VK_LSHIFT),
            down(VK_OEM_2) || down(VK_RSHIFT),
            down(VK_SPACE),
        );
        let changed = self.form.tick(TICK_MS);
        drain(&mut self.form);
        changed
    }
    /// The clock stands still while the window is minimized.
    fn minimized(&mut self, minimized: bool) {
        self.minimized = minimized;
    }
    /// Input (a move, a key) may have queued sounds or a statistics change.
    fn input_changed(&mut self) {
        drain(&mut self.form);
    }
    fn closing(&mut self, _hwnd: HWND) {
        save(&self.form);
    }
    /// The bar changed its look or size: the game follows.
    fn look_changed() {
        let (era, paints) = look::load();
        let changed = kit::with::<GameWindow, _>(|game| {
            let changed = game.form.era != era;
            game.form.set_era(era);
            changed
        });
        if changed == Some(true) {
            kit::set_program_icons::<GameWindow>(&window::program_icon(16), &window::program_icon(32));
        }
        kit::retheme_with::<GameWindow>(paints, |w, h, now| on_screen((now.left, now.top), w, h));
    }
}

/// Plays the queued sounds and writes the settings when they changed.
fn drain(form: &mut PinballWindow) {
    for event in form.take_events() {
        match event {
            Event::Cue(cue) => sound::play(cue),
            Event::SettingsChanged => save(form),
        }
    }
}

fn settings_path() -> PathBuf {
    data_dir().join("pinball.txt")
}

/// pinball.txt holds a handful of short lines; a larger file is not ours.
const AT_MOST: u64 = 64 * 1024;

fn save(form: &PinballWindow) {
    let path = settings_path();
    let existing = match state_file::read_at_most(&path, AT_MOST) {
        Read::Text(text) => text,
        Read::Missing => String::new(),
        Read::Unreadable(why) => {
            log(&format!("3D Pinball: pinball.txt is kept as it is, not saved over: {why}"));
            return;
        }
    };
    if let Err(error) = state_file::save(&path, &form.settings_merged_into(&existing))
        && !state_file::is_read_only(&error)
    {
        log(&format!("3D Pinball: could not save pinball.txt: {error}"));
    }
}

/// Carries out a menu command (or F1/F2).
fn run(command: Command) {
    let mut done = false;
    kit::update::<GameWindow>(|game| {
        done = game.form.command(command);
        drain(&mut game.form);
    });
    if done {
        return;
    }
    match command {
        Command::NewGame => kit::update::<GameWindow>(|game| {
            game.form.new_game();
            drain(&mut game.form);
        }),
        Command::Exit => kit::close::<GameWindow>(),
        _ => {}
    }
}

fn menu_bar(first: usize) {
    let bar = menu::MenuBar {
        count: window::MENUS.len(),
        title_rect: PinballWindow::title_rect,
        menu: |form, title| (form.era, form.menu(title)),
        show_menu: PinballWindow::show_menu,
        back_to_bar: PinballWindow::back_to_bar,
        reached_by_keyboard: PinballWindow::reached_by_keyboard,
        selection: None,
    };
    if let Some(choice) = menu::track_bar::<GameWindow>(first, bar)
        && let Some(command) = window::command_at(choice.title, choice.row)
    {
        run(command);
    }
}

fn window_menu(at_pointer: bool, keyboard: bool) {
    menu::track_window::<GameWindow>(Part::Icon, |form| form.era, at_pointer, keyboard);
}

/// The kind of this game's mark of its copy (`copy::mark`).
const COPY_MARK: &str = "3D Pinball";

/// If this copy's 3D Pinball is already running, its window comes forward
/// instead of a second game (Minesweeper's way).
fn already_running() -> bool {
    let (class, title) = (wide(kit::KIT_CLASS), wide(TITLE));
    let mut after = std::ptr::null_mut();
    // SAFETY: null-terminated strings; `after` is null or a window this loop just found; the
    // window found is only shown and brought forward.
    unsafe {
        let found = loop {
            after = FindWindowExW(std::ptr::null_mut(), after, class.as_ptr(), title.as_ptr());
            if after.is_null() {
                return false;
            }
            let mut pid = 0;
            if GetWindowThreadProcessId(after, &mut pid) != 0 && bevel_winkit::copy::is_of_this_copy(COPY_MARK, pid) {
                break after;
            }
        };
        if IsIconic(found) != 0 {
            ShowWindow(found, SW_RESTORE);
        }
        SetForegroundWindow(found);
        true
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

fn on_screen(at: (i32, i32), w: i32, h: i32) -> (i32, i32) {
    let work = work_area(&RECT { left: at.0, top: at.1, right: at.0 + w, bottom: at.1 + h });
    (at.0.min(work.right - w).max(work.left), at.1.min(work.bottom - h).max(work.top))
}

fn main() {
    // Where this run keeps its data, decided once, before anything is read or logged.
    if bevel_winkit::log::program_start().is_none() {
        return;
    }
    // Never Bevel95's own folder as the working folder.
    bevel_winkit::shell::start_in_profile();
    bevel_winkit::log::started();
    // A panic on a worker thread closes the windows: none is left looking alive.
    bevel_winkit::panic::install(bevel_winkit::panic::close_windows_after);
    bevel_winkit::font::extra::install();
    look::dpi_aware();
    if already_running() {
        return;
    }
    let _mark = bevel_winkit::copy::mark(COPY_MARK);
    let (era, paints) = look::load();
    let mut form = PinballWindow::new(era, Statistics::default(), true);
    form.apply_settings(&state_file::load_at_most(&settings_path(), AT_MOST).text().unwrap_or_default());
    let kind = Kind::Program { small: Some(window::program_icon(16)), big: Some(window::program_icon(32)) };
    let work = look::main_screen().0;
    let centered = |w: i32, h: i32| {
        on_screen((work.left + (work.right - work.left - w) / 2, work.top + (work.bottom - work.top - h) / 2), w, h)
    };
    if kit::open_as(kind, GameWindow { minimized: false, form }, paints, centered).is_none() {
        log("3D Pinball: its window could not be made");
        return;
    }
    kit::run_until_closed::<GameWindow>();
}
