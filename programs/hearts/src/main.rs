//! The Windows host for Hearts (The Microsoft Hearts Network of Windows 95 and 98): its window,
//! menus, dialogs, sounds and Help book. It plays against the computer only and has no network
//! code of any kind.
#![windows_subsystem = "windows"]

mod dialogs;
mod instance;
mod menu;
mod settings;
mod sound;

use bevel_core::hearts::dialogs::Kind as DialogKind;
use bevel_core::hearts::menu::Command;
use bevel_core::hearts::state::State;
use bevel_core::hearts::table::{Event, HeartsWindow, Part, SIZE};
use bevel_core::hearts::{self, art, help};
use bevel_core::theme::Era;
use bevel_winkit::help::{HelpViewer, Target};
use bevel_winkit::kit::{self, Hosted, Kind};
use bevel_winkit::log::{log, log_win32};
use bevel_winkit::look;
use bevel_winkit::util::wide;
use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromRect};
use windows_sys::Win32::System::SystemInformation::GetTickCount;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CW_USEDEFAULT, CreateWindowExW, DestroyWindow, GetWindowRect, KillTimer, MB_ICONERROR, MB_OK, MessageBoxW,
    SW_MINIMIZE, SetTimer, ShowWindow, WS_EX_NOACTIVATE, WS_OVERLAPPEDWINDOW,
};

/// The game's clock: every 15 ms (the cards' slides and the trick's pause).
const TICK: usize = 2;
const TICK_MS: u32 = 15;

struct Game {
    form: HeartsWindow,
    state: State,
    help: HelpViewer,
    minimized: bool,
    scale: bevel_core::scale::Scale,
}

impl Game {
    fn save(&self) {
        if let Err(error) = settings::save(&self.state) {
            log(&format!("Hearts: could not save hearts.txt: {error}"));
        }
    }
}

impl Hosted for Game {
    type F = HeartsWindow;

    fn form(&self) -> &HeartsWindow {
        &self.form
    }
    fn form_mut(&mut self) -> &mut HeartsWindow {
        &mut self.form
    }

    fn activate(part: Part) {
        match part {
            Part::Menu(index) => menu::bar(index),
            Part::Icon => menu::system(false, false),
            Part::KeyMenu => menu::system(false, true),
            Part::TitleMenu => menu::system(true, false),
            Part::Ask(command) => run(command, true),
            Part::Close => kit::close::<Game>(),
            Part::Minimize => {
                if let Some(hwnd) = kit::hwnd::<Game>() {
                    // SAFETY: this is our own top-level window.
                    unsafe { ShowWindow(hwnd, SW_MINIMIZE) };
                }
            }
            Part::Maximize | Part::Table | Part::Button => {}
        }
    }

    fn minimized(&mut self, minimized: bool) {
        self.minimized = minimized;
    }

    fn look_changed() {
        let (era, paints) = load_look();
        // The sheet or question owed after a hand comes back in the new look (`dialogs::show_owed`).
        dialogs::close();
        let changed = kit::with::<Game, _>(|game| {
            game.help.close();
            game.scale = paints.scale;
            let changed = game.form.era != era;
            game.form.set_era(era);
            game.form.set_vista7(matches!(
                paints.theme.bar_style,
                bevel_core::theme::BarStyle::Vista | bevel_core::theme::BarStyle::Seven
            ));
            changed
        });
        if changed == Some(true) {
            kit::set_program_icons::<Game>(&art::icon(era, 16), &art::icon(era, 32));
        }
        kit::retheme_with::<Game>(paints, |w, h, old| on_screen(old.left, old.top, w, h));
    }

    fn closing(&mut self, hwnd: HWND) {
        // SAFETY: the timer, if present, belongs to the window that is closing.
        unsafe { KillTimer(hwnd, TICK) };
        self.help.close();
        dialogs::close();
    }
}

/// The game's clock: moves the cards on, then does what the game asks (a sound, the score sheet).
unsafe extern "system" fn tick(_hwnd: HWND, _: u32, _: usize, _: u32) {
    let mut events = Vec::new();
    let mut sound_on = false;
    let mut idle = false;
    let changed = kit::with::<Game, _>(|game| {
        let changed = !game.minimized && game.form.tick(TICK_MS);
        events = game.form.take_events();
        sound_on = game.form.sound;
        idle = !game.minimized && !game.form.menu_open;
        changed
    });
    if changed == Some(true) {
        kit::update::<Game>(|_| {});
    }
    for event in events {
        match event {
            Event::Sound(cue) if sound_on => sound::play(cue),
            Event::Sound(_) => {}
            Event::HandOver => {}
        }
    }
    // The score sheet after a hand, and the question at the game's end, whenever they are owed
    // and not up (the game's state decides, not one window: the review of 2026-12-05, F1).
    if idle {
        dialogs::show_owed();
    }
}

fn run(command: Command, keyboard: bool) {
    match command {
        Command::NewGame => kit::update::<Game>(|g| g.form.new_game()),
        Command::Options => dialogs::open(DialogKind::Options, keyboard),
        Command::Sound => kit::update::<Game>(|g| {
            g.form.sound = !g.form.sound;
            g.state.sound = g.form.sound;
            g.save();
        }),
        Command::Score | Command::Statistics => dialogs::score(),
        Command::ChangeAppearance => {}
        Command::Deck(deck) => kit::update::<Game>(|g| g.form.appearance.deck = deck),
        Command::Background(background) => {
            kit::update::<Game>(|g| g.form.appearance.background = background)
        }
        Command::Exit => kit::close::<Game>(),
        Command::Quote => dialogs::open(DialogKind::Quote, keyboard),
        Command::About => dialogs::open(DialogKind::About { memory: String::new() }, keyboard),
        Command::HelpTopics => {
            let Some(owner) = kit::hwnd::<Game>() else { return };
            if let Some(Err(error)) = kit::with::<Game, _>(|g| {
                let era = g.form.era;
                g.help.show(owner, era, g.scale, help::catalog(era), Target::Contents)
            }) {
                log(&format!("Hearts: Help could not open: {error}"));
                let message = wide(&format!("Cannot open Help for Hearts.\n\n{error}"));
                // SAFETY: our owner HWND and terminated strings lasting through MessageBox.
                unsafe { MessageBoxW(owner, message.as_ptr(), wide("Hearts").as_ptr(), MB_OK | MB_ICONERROR) };
            }
        }
    }
}

/// The bar's look as Hearts shows it: 95's under 95, otherwise 98's frame, letters, menus,
/// dialogs and Help, never 2000's or the XP and 7 styles' (`hearts::shown_era`; only Hearts asks,
/// so every other program follows the bar as before). Colours and size as the bar's.
fn load_look() -> (Era, kit::Look) {
    let (era, paints) = look::load();
    let shown = hearts::shown_era(era);
    // (Under the XP and 7 styles the bar's era is 2000: `look::load`.)
    if shown == era {
        return (era, paints);
    }
    (shown, look::for_look(shown, look::colors(), paints.scale))
}

fn work_area(rect: &RECT) -> RECT {
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    // SAFETY: rect and info both refer to valid data on the current thread.
    if unsafe { GetMonitorInfoW(MonitorFromRect(rect, MONITOR_DEFAULTTONEAREST), &mut info) } == 0 {
        return look::main_screen().0;
    }
    info.rcWork
}

fn on_screen(x: i32, y: i32, w: i32, h: i32) -> (i32, i32) {
    let work = work_area(&RECT { left: x, top: y, right: x.saturating_add(w), bottom: y.saturating_add(h) });
    (x.min(work.right - w).max(work.left), y.min(work.bottom - h).max(work.top))
}

/// Where Windows' cascade puts a new window (Solitaire's way: asked with an invisible window).
fn default_origin(w: i32, h: i32) -> (i32, i32) {
    let mut rect = RECT::default();
    // SAFETY: a predefined window class and no owner, child, menu or user data; the handle never
    // leaves this thread and is destroyed before the game window opens.
    unsafe {
        let window = CreateWindowExW(
            WS_EX_NOACTIVATE,
            wide("STATIC").as_ptr(),
            std::ptr::null(),
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            0,
            w,
            h,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null(),
        );
        if !window.is_null() {
            let read = GetWindowRect(window, &mut rect) != 0;
            DestroyWindow(window);
            if read {
                return on_screen(rect.left, rect.top, w, h);
            }
        }
    }
    let work = look::main_screen().0;
    (work.left, work.top)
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
    let (era, paints) = load_look();
    if instance::existing() {
        return;
    }
    let state = settings::load();
    // SAFETY: this query takes no pointers.
    let seed = std::env::var("BEVEL95_HEARTS_SEED")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or_else(|| u64::from(unsafe { GetTickCount() }));
    let names = [state.name.clone(), state.names[0].clone(), state.names[1].clone(), state.names[2].clone()];
    let mut form = HeartsWindow::new(era, names, state.speed, state.sound, seed);
    form.set_vista7(matches!(
        paints.theme.bar_style,
        bevel_core::theme::BarStyle::Vista | bevel_core::theme::BarStyle::Seven
    ));
    let kind = Kind::Program { small: Some(art::icon(era, 16)), big: Some(art::icon(era, 32)) };
    let scale = paints.scale;
    let game = Game { form, state, help: HelpViewer::default(), minimized: false, scale };
    let Some(hwnd) = kit::open_as(kind, game, paints, |w, h| default_origin(w.max(SIZE.0), h.max(SIZE.1))) else {
        log("Hearts: could not open its main window");
        return;
    };
    instance::ready(hwnd);
    // SAFETY: the timer is ours and stopped when the window closes.
    if unsafe { SetTimer(hwnd, TICK, TICK_MS, Some(tick)) } == 0 {
        log_win32("Hearts game clock");
    }
    dialogs::open(DialogKind::Welcome, false);
    kit::run_until_closed::<Game>();
}
