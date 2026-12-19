//! Spider Solitaire's Windows side. The game itself (rules, difficulties,
//! board, menus, statistics) is `bevel_core::spider`; the window host, the
//! menus and the look come from `bevel_winkit`, shared with the bar and the
//! other games. It keeps what it remembers in spider.txt in Bevel95's data
//! folder (%LOCALAPPDATA% on a normal install).
#![windows_subsystem = "windows"]

mod sound;

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use bevel_core::spider::window::{self, Command, Event, Part, SpiderWindow, TITLE};
use bevel_core::spider::{Game, Statistics};
use bevel_winkit::kit::{self, Hosted, Kind};
use bevel_winkit::log::{data_dir, log};
use bevel_winkit::look;
use bevel_winkit::menu;
use bevel_winkit::state_file::{self, Read};
use bevel_winkit::util::wide;
use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromRect};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, GetWindowThreadProcessId, IsIconic, SW_MINIMIZE, SW_RESTORE, SetForegroundWindow, ShowWindow,
};

/// The game clock's timer (the host keeps id 1 for a text field's caret).
const CLOCK: usize = 2;

struct GameWindow {
    minimized: bool,
    form: SpiderWindow,
}

impl Hosted for GameWindow {
    type F = SpiderWindow;

    fn form(&self) -> &SpiderWindow {
        &self.form
    }
    fn form_mut(&mut self) -> &mut SpiderWindow {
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
        &[(CLOCK, 1000)]
    }
    fn timer_needed(&self, id: usize) -> bool {
        id != CLOCK || (self.form.clock_running() && !self.minimized)
    }
    fn timer(&mut self, id: usize) -> bool {
        id == CLOCK && self.form.tick_second()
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
            game.form.vista7 = matches!(
                paints.theme.bar_style,
                bevel_core::theme::BarStyle::Vista | bevel_core::theme::BarStyle::Seven
            );
            changed
        });
        if changed == Some(true) {
            kit::set_program_icons::<GameWindow>(&window::program_icon(16), &window::program_icon(32));
        }
        kit::retheme_with::<GameWindow>(paints, |w, h, now| on_screen((now.left, now.top), w, h));
    }
}

/// Plays the queued sounds and writes the settings when they changed.
fn drain(form: &mut SpiderWindow) {
    for event in form.take_events() {
        match event {
            Event::Cue(cue) => sound::play(cue),
            Event::SettingsChanged => save(form),
        }
    }
}

fn settings_path() -> PathBuf {
    data_dir().join("spider.txt")
}

/// spider.txt holds a handful of short lines; a larger file is not ours.
const AT_MOST: u64 = 64 * 1024;

fn save(form: &SpiderWindow) {
    let path = settings_path();
    let existing = match state_file::read_at_most(&path, AT_MOST) {
        Read::Text(text) => text,
        Read::Missing => String::new(),
        Read::Unreadable(why) => {
            log(&format!("Spider Solitaire: spider.txt is kept as it is, not saved over: {why}"));
            return;
        }
    };
    if let Err(error) = state_file::save(&path, &form.settings_merged_into(&existing))
        && !state_file::is_read_only(&error)
    {
        log(&format!("Spider Solitaire: could not save spider.txt: {error}"));
    }
}

fn seed() -> u64 {
    // BEVEL95_SPIDER_SEED fixes the first deal for tests, as Hearts' does.
    std::env::var("BEVEL95_SPIDER_SEED")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or_else(|| {
            SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64)
                ^ u64::from(std::process::id())
        })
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
            game.form.new_game(seed());
            drain(&mut game.form);
        }),
        Command::Difficulty(difficulty) => kit::update::<GameWindow>(|game| {
            game.form.set_difficulty(difficulty, seed());
            drain(&mut game.form);
        }),
        Command::Exit => kit::close::<GameWindow>(),
        _ => {}
    }
}

fn menu_bar(first: usize) {
    let bar = menu::MenuBar {
        count: window::MENUS.len(),
        title_rect: SpiderWindow::title_rect,
        menu: |form, title| (form.era, form.menu(title)),
        show_menu: SpiderWindow::show_menu,
        back_to_bar: SpiderWindow::back_to_bar,
        reached_by_keyboard: SpiderWindow::reached_by_keyboard,
        selection: None,
    };
    let vista7 = kit::with::<GameWindow, _>(|game| game.form.vista7).unwrap_or(false);
    if let Some(choice) = menu::track_bar::<GameWindow>(first, bar)
        && let Some(command) = window::command_at(choice.title, choice.row, vista7)
    {
        run(command);
    }
}

fn window_menu(at_pointer: bool, keyboard: bool) {
    menu::track_window::<GameWindow>(Part::Icon, |form| form.era, at_pointer, keyboard);
}

/// The kind of this game's mark of its copy (`copy::mark`).
const COPY_MARK: &str = "Spider Solitaire";

/// If this copy's Spider Solitaire is already running, its window comes
/// forward instead of a second game (Minesweeper's way).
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
    // The first game is dealt at the difficulty the settings remember.
    let settings = state_file::load_at_most(&settings_path(), AT_MOST).text().unwrap_or_default();
    let difficulty = window::saved_difficulty(&settings);
    let mut form = SpiderWindow::new(era, Game::new(difficulty, seed()), Statistics::default(), true);
    form.apply_settings(&settings);
    form.vista7 = matches!(
        paints.theme.bar_style,
        bevel_core::theme::BarStyle::Vista | bevel_core::theme::BarStyle::Seven
    );
    let kind = Kind::Program { small: Some(window::program_icon(16)), big: Some(window::program_icon(32)) };
    let work = look::main_screen().0;
    let centered = |w: i32, h: i32| {
        on_screen((work.left + (work.right - work.left - w) / 2, work.top + (work.bottom - work.top - h) / 2), w, h)
    };
    if kit::open_as(kind, GameWindow { minimized: false, form }, paints, centered).is_none() {
        log("Spider Solitaire: its window could not be made");
        return;
    }
    kit::run_until_closed::<GameWindow>();
}
