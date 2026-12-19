//! The Windows Vista/7 Games Explorer's Windows side (lot 10,
//! 2026-12-17). The window is `bevel_core::games_explorer`; this host
//! lists the recreated games, marks the ones installed beside it (and
//! a detected classic install where the catalog knows one), hands the
//! window the era pack's game icons/boxes, and launches the chosen
//! game: a recreated sibling program, or the detected install itself.
//! Nothing here touches a system file.
#![windows_subsystem = "windows"]

use bevel_core::games_explorer::{GamesExplorerWindow, GamesLook, Part, default_rows_for, detect_paths, game_slug, sibling_exe};
use bevel_core::theme::BarStyle;
use bevel_winkit::kit::{self, Hosted, Kind};
use bevel_winkit::log::log;
use bevel_winkit::{era_pack, look, menu};
use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromRect};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::{SW_MINIMIZE, SW_SHOWNORMAL, ShowWindow};

struct Games {
    form: GamesExplorerWindow,
}

impl Hosted for Games {
    type F = GamesExplorerWindow;

    fn form(&self) -> &GamesExplorerWindow {
        &self.form
    }
    fn form_mut(&mut self) -> &mut GamesExplorerWindow {
        &mut self.form
    }
    fn activate(part: Part) {
        match part {
            Part::Minimize => {
                if let Some(hwnd) = kit::hwnd::<Games>() {
                    // SAFETY: our own window.
                    unsafe { ShowWindow(hwnd, SW_MINIMIZE) };
                }
            }
            Part::Close => kit::close::<Games>(),
            Part::Icon => menu::track_window::<Games>(Part::Icon, |form| form.look().era(), false, false),
            Part::Open => open_selected(),
            Part::Maximize | Part::Search | Part::Item(_) => {}
        }
    }
    fn look_changed() {
        let (era, paints) = look::load();
        let games_look = games_look(era);
        kit::update::<Games>(|games| {
            games.form.set_look(games_look);
            games.form.set_pack_icons(pack_icons(games_look));
            games.form.set_rows(rows());
        });
        kit::set_program_icons::<Games>(
            &bevel_core::games_explorer::program_icon(16),
            &bevel_core::games_explorer::program_icon(32),
        );
        kit::retheme_with::<Games>(paints, |w, h, now| on_screen((now.left, now.top), w, h));
    }
}

fn games_look(_era: bevel_core::theme::Era) -> GamesLook {
    if look::bar_style() == BarStyle::Vista { GamesLook::Vista } else { GamesLook::Seven }
}

/// The rows, marking a game detected where its recreated sibling (or
/// the catalog's known classic install) is really there.
fn rows() -> Vec<bevel_core::games_explorer::GameRow> {
    let beside = std::env::current_exe().ok().and_then(|exe| exe.parent().map(std::path::Path::to_path_buf));
    default_rows_for(games_look(bevel_core::theme::Era::Win2000), |game| {
        beside.as_ref().is_some_and(|dir| {
            sibling_exe(game.id).is_some_and(|exe| dir.join(exe).is_file())
                || detect_paths(game).iter().any(|path| std::path::Path::new(path).is_file())
        })
    })
}

fn pack_icons(look: GamesLook) -> bevel_core::era_icons::PackIcons {
    let era = match look {
        GamesLook::Vista => bevel_core::era_assets::PackEra::Vista,
        GamesLook::Seven => bevel_core::era_assets::PackEra::Seven,
    };
    let mut names: Vec<String> = vec!["icons/games-explorer".to_string()];
    for game in bevel_core::win7games::CATALOG {
        names.push(bevel_core::era_icons::game_name(game_slug(game.id)));
    }
    era_pack::pack_icons(era, names.iter().map(String::as_str))
}

fn open_selected() {
    let Some(game) = kit::with::<Games, _>(|games| games.form.selected_game()).flatten() else {
        return;
    };
    let beside = std::env::current_exe().ok().and_then(|exe| exe.parent().map(std::path::Path::to_path_buf));
    // A detected classic install first (it is the person's own copy),
    // then the recreated sibling beside this program.
    let target = detect_paths(game)
        .iter()
        .map(std::path::PathBuf::from)
        .find(|path| path.is_file())
        .or_else(|| beside.and_then(|dir| sibling_exe(game.id).map(|exe| dir.join(exe))).filter(|path| path.is_file()));
    let Some(target) = target else {
        log(&format!("Games Explorer: {} is not installed here", game.name));
        return;
    };
    let owner = kit::hwnd::<Games>().unwrap_or(std::ptr::null_mut());
    let (verb, file) = (bevel_winkit::util::wide("open"), bevel_winkit::util::wide(&target.to_string_lossy()));
    // SAFETY: terminated strings that live through the call.
    let result = unsafe { ShellExecuteW(owner, verb.as_ptr(), file.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL) };
    if result as usize <= 32 {
        log(&format!("Games Explorer: could not start {} (ShellExecute error {})", game.name, result as usize));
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
    let Some(_args) = bevel_winkit::log::program_start() else {
        return;
    };
    bevel_winkit::shell::start_in_profile();
    bevel_winkit::log::started();
    bevel_winkit::panic::install(bevel_winkit::panic::close_windows_after);
    bevel_winkit::font::extra::install();
    look::dpi_aware();
    let (era, paints) = look::load();
    let games_look = games_look(era);
    let mut form = GamesExplorerWindow::new(games_look, rows());
    form.set_pack_icons(pack_icons(games_look));
    let kind = Kind::Program {
        small: Some(bevel_core::games_explorer::program_icon(16)),
        big: Some(bevel_core::games_explorer::program_icon(32)),
    };
    let work = look::main_screen().0;
    let centered = |w: i32, h: i32| {
        on_screen((work.left + (work.right - work.left - w) / 2, work.top + (work.bottom - work.top - h) / 2), w, h)
    };
    if kit::open_as(kind, Games { form }, paints, centered).is_none() {
        log("Games Explorer: its window could not be made");
        return;
    }
    kit::run_until_closed::<Games>();
}
