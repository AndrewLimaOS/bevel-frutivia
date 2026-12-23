//! Bevel95: a Windows 95/2000-style taskbar. All Win32 code lives in this crate; drawing and
//! layout live in `bevel-core`.
//!
//! One program, several jobs, picked by the first argument:
//! - (none)                  the bar (a copy not yet set up shows Bevel95 Setup first: install.rs)
//! - `--setup`               Bevel95 Setup even for the installed copy (to remove Bevel95)
//! - `--uninstall`           Remove (the entry of 0.1.10 to 0.1.13): the installed folder's uninstaller,
//!   or Remove without one (never the running program itself)
//! - `--prepare-uninstall <folder> <answer file> [--silent]`  the uninstaller: before it deletes the files
//! - `--welcome`             the running bar shows its first-launch welcome as a trial (saved only at OK)
//! - `--restore`             emergency: close a running bar and restore the Windows taskbar
//! - `--prepare-install <folder> <answer file> [--silent]`  the installer: before it copies the files
//! - `--finish-install first|update [--silent] [--bar-was-running]`  the installer: after
//! - `--art-fits`            the installer: 0 when this bar's art file fits it (it starts nothing)
//! - `--watcher-launch <pid> <w>` internal: start the watcher, restore-taskbar.exe --watch (watcher.rs)
//! - `--after <pid>`         internal: start a bar once process <pid> has ended (restart)
//! - `--list-windows`        diagnosis: write the windows the bar would show to the log
//! - `--list-programs`       diagnosis: write counts of the Start menu's programs to the log
//! - `--list-status`         diagnosis: write what the network and battery icons would show
#![windows_subsystem = "windows"]

mod about_window;
mod add_shortcut;
mod aero_only;
mod appbar;
mod apps;
mod alt_tab;
mod appwiz_window;
mod audio;
mod autostart;
mod before_note;
mod confirm_window;
mod copy_check;
mod bar;
mod clock_flyout_window;
mod datetime_window;
mod display_window;
mod desktop;
mod desktop_items;
mod dialogs;
mod era_assets;
mod era_sounds;
mod explorer;
mod explorer_place;
mod failsafe;
mod file_ops;
mod find_window;
mod fullscreen;
mod frame;
mod gadgets;
mod glass;
mod install;
mod iso_setup;
mod installed;
mod jump_list;
mod key_dialog;
mod keys;
mod kit;
mod layered;
mod logon;
mod window_anim;
mod monitor_lines;
mod notify_group;
mod notify_window;
mod often;
mod own_icon;
mod own_icons_window;
mod peek;
// The picture reader, shared with Paint since 2026-12-01 (decisions.md, "Paint").
use bevel_winkit::picture_file;
mod pictures;
mod pointers;
mod language;
mod progress;
mod real_explorer;
mod real_tray;
mod tray_drag;
mod destinations;
mod start_search;
mod popup;
mod portable_links;
mod preview;
mod properties_window;
mod orb_cap;
mod quick_launch;
mod remove_window;
mod setup_close;
mod account_picture;
mod seven_network;
mod era_flyout;
mod seven_volume;
mod wifi;
mod seven_store;
mod start_failure;
mod start_menu;
mod status;
mod tip;
mod tray;
mod tray_box;
mod tray_choice;
mod task_list;
mod update_check;
mod volume_popup;
mod wallpaper_browse;
mod watcher;
mod welcome_window;
mod win31;
mod window_list;
mod zones;

// The Windows side every Bevel95 program shares (fonts from GDI, the log, small helpers) lives
// in `bevel-winkit`; the bar's modules reach it as `crate::font`, `crate::log`, `crate::util`.
use bevel_winkit::{font, log, util};

use std::ptr::{null, null_mut};
use std::sync::atomic::Ordering;
use std::time::Duration;

use windows_sys::Win32::Foundation::{CloseHandle, HWND};
use windows_sys::Win32::System::Threading::{
    OpenProcess, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE, TerminateProcess, WaitForSingleObject,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GetWindowThreadProcessId, IsWindow, PostMessageW, WM_CLOSE,
};

fn main() {
    // Reading a shortcut or a folder on an empty drive (a card reader, a DVD drive) never brings up
    // Windows' "There is no disk in the drive" box from the bar: the call fails instead, as in the
    // folder program (the review of 2026-12-02, finding 8).
    // SAFETY: a plain setting of this process.
    unsafe {
        windows_sys::Win32::System::Diagnostics::Debug::SetErrorMode(windows_sys::Win32::System::Diagnostics::Debug::SEM_FAILCRITICALERRORS)
    };
    // Window glass reads through the glass thread, the one thread Windows' magnifier
    // serves in this process: a second magnifier thread is what opening Bevel95
    // Settings under Vista ran into (2026-12-19, the program crashed).
    bevel_winkit::backdrop::set_reader(glass::window_behind);
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    // First of all, before anything is logged or read: where this run keeps its data, decided
    // once for the whole run (the fourth safety review of 2026-11-18, B1, B2, C2). A portable
    // bar's own starts carry `--portable-copy`; the bar's internal jobs without it are an
    // installed (or not-portable) bar's; only a start by the person reads the mark.
    let internal = args.iter().find(|a| *a != log::PORTABLE_FLAG).is_some_and(|a| matches!(a.as_str(), "--after" | "--watcher-launch"));
    // A start by a program of a portable copy itself (it has run before: no note before it).
    let flagged = args.iter().any(|a| a == log::PORTABLE_FLAG);
    let unflagged = if internal { log::Told::Installed } else { log::Told::Ask };
    // `--restore` gives Windows' taskbar back whatever else is true (the fifth safety review of
    // 2026-11-18, A1: when the settings.txt beside a copy was held, it showed a message and only
    // asked a running bar to close, so a hung bar, or a taskbar left hidden with no bar running,
    // stayed so). It decides like any start, without a message, and then always does all of
    // `restore_command`; while the data folder is not known it writes no log and no file.
    if is_restore(&args) {
        let known = log::decide_quietly(&mut args, unflagged) != log::Home::NotKnown;
        if known {
            bevel_winkit::shell::start_in_profile();
            log::started();
        }
        std::process::exit(restore_command() as i32);
    }
    if !log::decide_at_start(&mut args, unflagged) {
        // Not known (the settings.txt beside this copy is held by another program): the message
        // was shown, nothing is written. No job but `--restore` gives the screen back, and none of
        // them has taken it: the bar has not started.
        return;
    }
    // A fresh portable copy's note "Before you start" (`before_note`): its facts read now (nothing
    // written), the log held from here when it will show, the note itself just before the bar starts.
    let note = before_note::facts(flagged, &args);
    before_note::hold_log_if_shown(&note);
    // A copy started from inside a zip, or missing what it needs, says so and ends here, before the
    // art file, Setup or anything of Windows' taskbar (`copy_check`). Only the person's starts of
    // the bar ask: `--restore`, `--uninstall`, the watchdog and the installer's steps never do.
    if copy_check::checks(args.first().map(String::as_str)) && !copy_check::at_start() {
        return;
    }
    // The shared art file beside this copy (decisions.md, "The shared art file"), read whole and
    // closed at once, for the jobs that start the bar and the diagnoses; never for `--restore`
    // (above), `--uninstall` or the watchdog. Setup reads it if it is there and draws without it.
    let art = match art_need(args.first().map(String::as_str)) {
        ArtNeed::Needed => Some(bevel_winkit::art_file::load_at_start()),
        ArtNeed::Never => None,
    };
    // Never Bevel95's own folder as the working folder: what Run, an address bar or a program
    // started from the bar finds by a relative name (decisions.md, "Folder windows").
    bevel_winkit::shell::start_in_profile();
    // Characters the stored letters lack (Chinese, Japanese, Korean, Thai ...) drawn by Windows when
    // first needed; nothing is asked of Windows here (decisions.md, "Characters the old fonts do not
    // have").
    bevel_winkit::font::extra::install();
    let number = |i: usize| args.get(i).and_then(|s| s.parse::<usize>().ok()).unwrap_or(0);
    // The version and build first, for the diagnoses (`--restore` writes its own above; the bar
    // writes its own when it starts, after Setup: a first run leaves nothing behind until it has a
    // place; the watchdog's two short-lived jobs, which every start of the bar runs besides, write
    // none).
    if matches!(args.first().map(String::as_str), Some(a) if a.starts_with("--list-")) {
        // (the diagnoses read icons, some of them the art file's)
        if !art_ready(art.clone()) {
            return;
        }
        log::started();
    }
    let code = match args.first().map(String::as_str) {
        None | Some("--setup") => {
            // A panic in Setup (or in the one file's unpacking) says so too: nothing of Windows'
            // taskbar has been touched yet (decisions.md, "When Bevel95 cannot start").
            bevel_winkit::panic::install(|on_main_thread| {
                bevel_winkit::panic::close_windows_after(on_main_thread);
                start_failure::panic_before_shown(on_main_thread, bevel_core::start_failure::Taskbar::Untouched);
            });
            if !install::setup(!args.is_empty()) {
                start_failure::wait();
                return; // the installed copy runs instead, or Setup was cancelled or removed it
            }
            // The bar draws with the art file: without it, one plain message, nothing written, and
            // Windows' taskbar untouched (the bar has not started).
            if !art_ready(art) {
                return;
            }
            // A fresh portable copy's first start: "Before you start", before anything else (Windows'
            // taskbar, the bar, the desktop, the watcher, the keyboard hook, any companion, any file
            // written). Cancel ends here having changed nothing.
            if !before_note::at_start(&note) {
                return;
            }
            install_panic_hook();
            let code = bar::run();
            // The screen is given back: the check for a new version stops (review of brief 126, 5),
            // and no look preview stays published while a file job keeps the process (A1).
            update_check::stop();
            bevel_winkit::preview::withdraw();
            finish_file_jobs();
            // A box saying the bar could not start stays until it is closed.
            start_failure::wait();
            code
        }
        Some("--after") => {
            if !art_ready(art) {
                return;
            }
            watcher::wait_for_place(number(1) as u32);
            install_panic_hook();
            let code = bar::run();
            // The screen is given back: the check for a new version stops (review of brief 126, 5).
            update_check::stop();
            bevel_winkit::preview::withdraw();
            finish_file_jobs();
            start_failure::wait();
            code
        }
        Some("--uninstall") => {
            install::uninstall();
            0
        }
        // The owner's way to see the first-launch welcome again over the running bar, without
        // losing a setting: nothing is saved unless its OK is pressed (`welcome_window`).
        Some("--welcome") => show_welcome(),
        // The installer's two jobs (decisions.md, "The installer is Inno Setup"): before it copies
        // the files (run with the new bar from its temporary folder) and after.
        Some("--prepare-install") => install::prepare_install(&args),
        Some("--finish-install") => install::finish_install(&args),
        // The uninstaller's one job (Inno Setup's, before it deletes the program files): Remove's
        // questions and everything but the program files. Like `--uninstall`, it never reads the art
        // file (Windows' own message boxes; the open programs' window draws without it).
        Some("--prepare-uninstall") => install::prepare_uninstall(&args),
        // The installer's quick question after a finish step that did not get as far as the bar
        // (W8): 0 when this bar's art file fits it as the bar's own start would find it, else 1.
        // It starts nothing and writes nothing.
        Some("--art-fits") => u32::from(bevel_winkit::art_file::load_at_start().is_err()),
        Some("--list-windows") => {
            window_list::log_all();
            0
        }
        Some("--list-programs") => {
            // Windows' Store-style apps first (the bar reads them on a thread of its own).
            audio::init();
            let apps = apps::read_now();
            let icons: Vec<_> =
                apps.iter().map(|app| start_menu::file_icon(bevel_core::theme::Era::Win95, &app.target)).collect();
            // An icon of nothing but see-through pixels would show as a gap in the menu.
            let blank = icons.iter().flatten().filter(|icon| icon.pixels.iter().all(|p| p >> 24 == 0)).count();
            log::log(&format!(
                "--list-programs: {} Store-style apps, {} of them with an icon ({blank} of these blank)",
                apps.len(),
                icons.iter().flatten().count()
            ));
            // The tree's shape only: program and folder names are the user's (no private text in
            // the log, decisions.md "Milestone 1 decisions").
            let all = start_menu::all_programs();
            log::log(&format!(
                "--list-programs: the Programs tree holds {} programs in {} folders, {} levels deep",
                count_programs(&all),
                count_folders(&all),
                depth(&all)
            ));
            // What each choice of Bevel95 Settings' Programs page would show, and the page's list.
            use bevel_core::programs::Shown;
            let [everything, classic, ticked] = Shown::ALL.map(|shown| count_programs(&start_menu::programs(shown)));
            let list = match start_menu::ticked_programs() {
                Some(list) => format!("programs.txt lists {}", list.len()),
                None => "there is no programs.txt, so all count as ticked".to_string(),
            };
            log::log(&format!(
                "--list-programs: the menu shows {everything} programs with everything, {classic} with Bevel95's own \
                 classic programs, {ticked} with the ticked ones ({list})"
            ));
            let started = std::time::Instant::now();
            let rows = start_menu::program_rows(bevel_core::theme::Era::Win95);
            let pictured = rows.iter().filter(|row| row.icon.is_some()).count();
            // With a programs.txt, a listed place that is no program now is worth knowing of.
            let found = bevel_core::programs::ticked_places(&rows).count();
            log::log(&format!(
                "--list-programs: the Programs page lists {} rows, {pictured} with a picture, {found} ticked \
                 (read in {} ms)",
                rows.len(),
                started.elapsed().as_millis()
            ));
            let started = std::time::Instant::now();
            let recent = start_menu::recent_documents(bevel_core::theme::Era::Win95);
            let took = started.elapsed().as_secs_f64() * 1000.0;
            log::log(&format!("--list-programs: {} recent documents (read in {took:.1} ms)", recent.len()));
            0
        }
        Some("--list-status") => {
            audio::init();
            let mut reader = status::NetworkReader::default();
            let first = reader.read();
            std::thread::sleep(Duration::from_millis(500));
            let network = reader.read();
            log::log(&format!(
                "--list-status: network connected {}, named {}, cable {}, speed {} bps, packets sent {} received {}, \
                 data moved in half a second: sent {} received {} (first look: connected {})",
                network.connected,
                if network.name.is_empty() { "no" } else { "yes (the name is not logged)" },
                network.cable,
                network.speed_bps,
                network.sent_packets,
                network.received_packets,
                network.sending,
                network.receiving,
                first.connected
            ));
            log::log(&format!("--list-status: power {:?}", status::power()));
            // The Wi-Fi signal for 7's bars: the number only (never the network's name).
            match status::read_signal() {
                Ok(Some(q)) => log::log(&format!("--list-status: Wi-Fi signal quality {q} (7's picture: {} bars)", bevel_core::style_pictures::seven_bars(Some(q)))),
                Ok(None) => log::log("--list-status: no connected Wi-Fi interface"),
                Err(e) => log::log(&format!("--list-status: the Wi-Fi signal could not be read ({e}); 7's picture shows five bars")),
            }
            0
        }
        // The watcher's launcher (watcher.rs): a short-lived job of every bar's start. (`--watchdog`
        // and `--watchdog-launch` are gone since 2026-12-08: unknown arguments now.)
        Some("--watcher-launch") => watcher::launch(number(1) as u32, number(2), args.get(3).map_or("", String::as_str)),
        Some(other) => {
            log::log(&format!("unknown argument {}", if other.starts_with("--") && other.len() <= 24 { other } else { "(not an option of Bevel95's)" }));
            2
        }
    };
    std::process::exit(code as i32);
}

/// `bevel95 --welcome`: asks the running bar to show its welcome as the owner's trial
/// (`bar::WM_BAR_WELCOME` 1). 0 when a bar was asked, 1 when none runs.
fn show_welcome() -> u32 {
    let class = util::wide(bar::BAR_CLASS);
    // SAFETY: plain Win32 calls; a stale handle is harmless to PostMessageW.
    unsafe {
        let running = FindWindowW(class.as_ptr(), null());
        if running.is_null() {
            log::log("--welcome: no bar runs, so no welcome was shown");
            return 1;
        }
        PostMessageW(running, bar::WM_BAR_WELCOME.id(), 1, 0);
    }
    log::log("--welcome: the running bar was asked to show its welcome (the owner's trial)");
    0
}

/// What a job of this program needs of the shared art file (decisions.md, "The shared art file").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ArtNeed {
    /// The jobs that start the bar (Setup first, which draws without it) and the diagnoses
    /// (`--list-...`, which read icons): read at the start, and needed before the bar starts.
    Needed,
    /// `--restore`, `--uninstall` (Windows' own message boxes), the watchdog: never read, so they
    /// work as ever without it.
    Never,
}

/// The art file's need of the job named by the first argument.
fn art_need(first: Option<&str>) -> ArtNeed {
    match first {
        // (The installer's jobs show Setup's windows, which draw without it too.)
        None | Some("--setup" | "--after" | "--prepare-install" | "--finish-install") => ArtNeed::Needed,
        Some(diagnosis) if diagnosis.starts_with("--list-") => ArtNeed::Needed,
        _ => ArtNeed::Never,
    }
}

/// Whether the bar may start as far as its pictures go: the art file read at the start (`art`,
/// or the old one an update kept beside it), or else (Setup took the one file's own) its
/// pictures handed over all the same, or else the running program is the one file and brings
/// its own fitting art file (`install::own_art`: no dead end where the message would send the
/// person to run the very file that shows it, the review of 2026-12-03, finding 2). When none,
/// the one plain message (Windows' own box, the bar's words) and false: the process ends.
fn art_ready(art: Option<Result<(), (bevel_core::art_file::Problem, std::path::PathBuf)>>) -> bool {
    match art {
        None | Some(Ok(())) => true,
        Some(Err(_)) if bevel_core::art_file::available() => true,
        Some(Err((problem, path))) => {
            if install::own_art(&problem, &path) {
                return true;
            }
            bevel_winkit::art_file::tell(&bevel_winkit::art_file::words_for_bar(&problem, &path));
            false
        }
    }
}

/// Whether this start is `--restore` (the first argument that is not `PORTABLE_FLAG`): it then
/// goes on to `restore_command` whatever is known of the data folder.
fn is_restore(args: &[String]) -> bool {
    args.iter().find(|a| *a != log::PORTABLE_FLAG).is_some_and(|a| a == "--restore")
}

/// How many programs a Programs tree holds, in all its folders.
fn count_programs(folder: &bevel_core::programs::Folder) -> usize {
    folder.items.len() + folder.folders.iter().map(count_programs).sum::<usize>()
}

/// How many folders a Programs tree holds, at every depth.
fn count_folders(folder: &bevel_core::programs::Folder) -> usize {
    folder.folders.len() + folder.folders.iter().map(count_folders).sum::<usize>()
}

/// How many levels of folders a Programs tree has.
fn depth(folder: &bevel_core::programs::Folder) -> usize {
    folder.folders.iter().map(|f| 1 + depth(f)).max().unwrap_or(0)
}

/// The bar has ended (Exit, Restart, `--restore`, Setup, the developer's install): its windows
/// are gone, Windows' taskbar is back, and the bar has given up its place (`bar::give_up_place`:
/// its mutex, hotkeys, hooks and notification-area stand-in), so a new bar can start at once. A
/// copy, move or Undo still running on one of its threads (a drop or Paste on the classic
/// desktop; Windows' progress window and questions belong to it) keeps the process, without a
/// window, until it ends, so nothing is cut short (the safety review of 2026-11-18, A2). Nothing
/// else does: a Properties window closes with the process (the second review of 2026-11-18, B1).
/// While a file operation of it runs, the process holds the mark "finishing file jobs", which Setup
/// and install.ps1 read (`jobs::Running`; since the review of 2026-12-03, finding 2, no longer put up
/// here for good: a job that is no file operation, such as Explore, holds no mark).
/// When Windows itself ends the session, it ends the process at once: nothing can be done then.
fn finish_file_jobs() {
    use bevel_winkit::jobs;
    if !jobs::busy() {
        return;
    }
    log::log(&format!(
        "the bar's windows are gone, Windows' taskbar is back and a new bar may start; {} file job(s) run: this process, \
         without a window, stays until they end",
        jobs::running()
    ));
    let started = std::time::Instant::now();
    jobs::wait_while_busy(|| false);
    log::log(&format!("the file jobs ended after {} ms; the old bar's process ends", started.elapsed().as_millis()));
}

/// If the bar panics, on any thread, give the screen back at once (the watchdog does it again
/// afterwards). A panic on a worker thread does not end the process by itself: the bar is then
/// asked to close, the ordinary way (`on_destroy`, then `finish_file_jobs`, so a copy of files
/// still running finishes), and from the panic on Windows' taskbar is never hidden again
/// (`explorer::hide` checks `panic::happened`). The safety review of 2026-11-18, suspected 2:
/// the bar went on running with its strip given back, and its tick hid Windows' taskbar again.
///
/// On a worker thread nothing waits on the bar's own (main) thread (the audit of 2026-12-02,
/// finding 7: the hook runs before unwinding, with every lock the worker holds still held, and
/// SHAppBarMessage reaches the bar's own stand-in on the main thread): Explorer's taskbar windows
/// are shown by posted calls at once; the strip and the setting are given back on a helper thread
/// waited for at most `GIVE_BACK_WAIT` (the record stays until a restore reaches Windows' taskbar
/// itself: `on_destroy`, the watchdog); and if the bar's window is still there `STUCK_LIMIT` after
/// the panic, its thread is stuck: the process ends (exit code 0, once no copy or move of files
/// runs), and the watchdog gives everything back.
fn install_panic_hook() {
    bevel_winkit::panic::install(|on_main_thread| {
        // A bar that has given up its place (it only finishes a file job now) leaves Windows'
        // taskbar alone: a new bar may be running, and its record is its own.
        if bar::gave_up_place() {
            return;
        }
        // The Windows key and Ctrl+Esc are Windows' own again at once (the audit: they were
        // swallowed while the "could not start" box was up).
        keys::set_active(false);
        // The person's own mouse pointers back at once (a plain request: it waits on no window).
        pointers::give_back("a panic");
        let bar = bar::BAR_HWND.load(Ordering::SeqCst);
        if on_main_thread {
            // Shown first; the strip asked back only of a first taskbar window that answers (the
            // core's order, `taskbar_record::give_back`).
            // The ABM_REMOVE is sent straight after that proof (`remove_proven`: no second probe).
            bevel_core::taskbar_record::give_back(
                explorer::show_trays,
                || {},
                || bar != 0 && explorer::first_window_answers(),
                || appbar::remove_proven(bar as HWND),
                || strip_not_asked_back(bar),
                explorer::restore,
            );
        } else {
            explorer::show_trays();
            let given_back = bevel_winkit::panic::within(GIVE_BACK_WAIT, move || {
                if bar != 0 && explorer::first_window_answers() {
                    appbar::remove_proven(bar as HWND);
                } else {
                    strip_not_asked_back(bar);
                }
                explorer::restore();
            });
            if !given_back {
                log::log("the panic hook: the taskbar's setting was not given back within 3 s (the bar's own thread may be stuck); the watcher does it once the bar has ended");
            }
        }
        // Under a style other than the classic one, the next start is classic once (`failsafe`).
        failsafe::bar_failed();
        if bar != 0 {
            // SAFETY: a message posted to the bar's window (a stale handle is harmless).
            unsafe { PostMessageW(bar as HWND, WM_CLOSE, 0, 0) };
            if !on_main_thread {
                end_if_stuck(bar);
            }
        }
        // Before the bar showed: the one box saying it could not start, the screen given back
        // above first (decisions.md, "When Bevel95 cannot start").
        start_failure::panic_before_shown(on_main_thread, bevel_core::start_failure::Taskbar::GivenBack);
    });
}

/// The panic hook's line when the strip was not asked back (a bar window there, Windows' taskbar not
/// answering in time): nothing asks it again; the appbar goes with the bar's window.
fn strip_not_asked_back(bar: usize) {
    if bar != 0 {
        log::log("the panic hook: Windows' taskbar did not answer in time; its strip is not asked for back (it follows the bar's window)");
    }
}

/// How long the panic hook on a worker thread waits for the taskbar's setting to be given back.
const GIVE_BACK_WAIT: Duration = Duration::from_secs(3);
/// How long after a panic on a worker thread the bar's window may still be there before its
/// thread counts as stuck.
const STUCK_LIMIT: Duration = Duration::from_secs(10);

/// After a panic on a worker thread: when the bar's window `bar` is still there `STUCK_LIMIT`
/// later (its thread never took the WM_CLOSE: it waits on something the panicking thread held),
/// the process ends once no copy or move of files runs, with exit code 0, so the watchdog gives
/// the screen and the taskbar's setting back and starts no new bar.
fn end_if_stuck(bar: usize) {
    let started = std::thread::Builder::new().name("panic: end if stuck".into()).spawn(move || {
        std::thread::sleep(STUCK_LIMIT);
        // SAFETY: IsWindow takes any handle; ending this very process.
        unsafe {
            let mut said = false;
            while IsWindow(bar as HWND) != 0 {
                // A copy or move still runs: it is never cut off, and the stuck thread cannot give
                // Windows' taskbar back (its stand-in answers nothing). The log says how to get it
                // back now (the review of 2026-12-03, B4).
                if bevel_winkit::jobs::running() != 0 && !said {
                    said = true;
                    log::log("the bar is stuck after a panic on a worker thread while a copy or move of files runs: it ends when the job is done; the desktop shortcut \"Exit Bevel95 - Return to Windows ...\" gives Windows' taskbar back now, ending the bar and the job with it");
                }
                if bevel_winkit::jobs::running() == 0 {
                    log::log("the bar's thread did not close its window within 10 s of a panic on a worker thread: the bar ends now, and its watcher gives the screen back");
                    windows_sys::Win32::System::Threading::TerminateProcess(windows_sys::Win32::System::Threading::GetCurrentProcess(), 0);
                }
                std::thread::sleep(Duration::from_secs(1));
            }
        }
    });
    if started.is_err() {
        log::log("the panic hook could not start its look at a stuck bar");
    }
}

/// `bevel95 --restore`: asks a running bar to close (its own cleanup restores everything), ends
/// one that does not close within 3 seconds, then restores the Windows taskbar in any case, and
/// asks programs to send their notification icons to it. Every step needs no data folder; only
/// the auto-hide record does, and `explorer::restore` reads it wherever it can be, removing and
/// noting nothing while the data folder is not known (the fifth safety review of 2026-11-18, A1).
/// Its log lines are written only when the data folder is known (`log::log`).
fn restore_command() -> u32 {
    let class = util::wide(bar::BAR_CLASS);
    // SAFETY: plain Win32 calls; a stale handle is harmless to IsWindow; the process handle is
    // closed after use.
    unsafe {
        let running = FindWindowW(class.as_ptr(), null());
        if !running.is_null() {
            let mut pid = 0;
            GetWindowThreadProcessId(running, &mut pid);
            // The bar's process is held from the first look, so that what is ended below can only
            // be that same process (a number can be given to another process once it ended).
            let mut process = if pid != 0 { OpenProcess(PROCESS_TERMINATE | PROCESS_SYNCHRONIZE, 0, pid) } else { null_mut() };
            if process.is_null() && pid != 0 {
                process = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
            }
            PostMessageW(running, WM_CLOSE, 0, 0);
            for _ in 0..60 {
                if IsWindow(running) == 0 {
                    break;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            // Its window gone but its process still there: it is finishing a copy or move of
            // the owner's files (`finish_file_jobs`); Windows' taskbar is back already, the bar's
            // place is free, and the process ends by itself. It is never ended by force for that.
            if IsWindow(running) == 0 && !process.is_null() && WaitForSingleObject(process, 2000) != 0 && bevel_winkit::jobs::is_finishing(pid) {
                log::log("--restore: the bar's windows are gone; it is finishing a copy or move and ends by itself");
            }
            // A bar that does not close is hung: it is ended, or its notification area window
            // would keep taking the messages meant for Windows' taskbar. Never while a copy or move
            // of files runs in it (an outside review of 2026-12-12, finding 5: a half-done move and
            // its lost Undo step): Setup's word "being ended" (`jobs::may_end`) is held through the
            // end, so no file job can start in between; with a job running the process is left to
            // finish it, and Windows' taskbar is given back below all the same.
            if IsWindow(running) != 0 && !process.is_null() {
                let mut now = 0;
                GetWindowThreadProcessId(running, &mut now);
                let word = if now == pid { bevel_winkit::jobs::may_end(pid) } else { None };
                match hung_bar(now == pid, word.is_some()) {
                    HungBar::End => {
                        if TerminateProcess(process, 1) != 0 {
                            WaitForSingleObject(process, 5000);
                            log::log("--restore: the bar did not close within 3 seconds; ended it");
                        } else {
                            log::log_win32("--restore: TerminateProcess(the bar that did not close)");
                        }
                    }
                    HungBar::LeaveForItsJob => {
                        log::log("--restore: the bar did not close within 3 seconds, but a copy or move of files runs in it: it is not ended, so the copy is not cut off; a bar that is hung may not end by itself afterwards (Task Manager can end it once the copy is done); Windows' taskbar is shown now, and its auto-hide setting is not asked of a notification area that does not answer");
                    }
                    HungBar::Another => log::log("--restore: the bar's window now belongs to another process; nothing was ended"),
                }
                drop(word);
            }
            if !process.is_null() {
                CloseHandle(process);
            }
        }
    }
    let taskbar = explorer::restore_checked();
    tray::broadcast_taskbar_created();
    // The person's own mouse pointers, only when the session's mark says Bevel95's may be on (the
    // bar's own exit gave them back already and took the mark; a bar ended by force could not). With
    // no mark Windows is not asked: another program's pointers stay as they are.
    pointers::give_back_always();
    log::log(&format!("--restore: done; Windows' taskbar: {}", bevel_core::taskbar_report::words(taskbar)));
    0
}

/// What `--restore` does with a bar whose window is still there after its wait.
#[derive(Debug, PartialEq, Eq)]
enum HungBar {
    /// Ended by force (no file job runs, and none can start: Setup's word is held).
    End,
    /// A copy or move of files runs in it (or Windows refused the word): left to finish.
    LeaveForItsJob,
    /// The window now belongs to another process than the one first seen: nothing is ended.
    Another,
}

/// `same`: the window still belongs to the process first seen; `may_end`: `jobs::may_end` gave leave.
fn hung_bar(same: bool, may_end: bool) -> HungBar {
    match (same, may_end) {
        (false, _) => HungBar::Another,
        (true, false) => HungBar::LeaveForItsJob,
        (true, true) => HungBar::End,
    }
}

#[cfg(test)]
mod tests {
    /// A hung bar is ended by `--restore` only with Setup's leave (no copy or move of files runs in
    /// it) and only when its window still belongs to the process first seen (an outside review of
    /// 2026-12-12, finding 5). Asked of the leave for a made-up process holding the mark of a running
    /// file job: no leave, so it is left to finish.
    #[test]
    fn a_hung_bar_running_a_file_job_is_never_ended_by_restore() {
        use super::{HungBar, hung_bar};
        assert_eq!(hung_bar(true, true), HungBar::End);
        assert_eq!(hung_bar(true, false), HungBar::LeaveForItsJob);
        assert_eq!(hung_bar(false, true), HungBar::Another);
        let marked = 0xFFFF_FF60u32;
        let name: Vec<u16> = bevel_winkit::jobs::finishing_name(marked).encode_utf16().chain([0]).collect();
        // SAFETY: a null-terminated name; closed below.
        let mark = unsafe { windows_sys::Win32::System::Threading::CreateEventW(std::ptr::null(), 1, 1, name.as_ptr()) };
        assert!(!mark.is_null());
        let word = bevel_winkit::jobs::may_end(marked);
        assert_eq!(hung_bar(true, word.is_some()), HungBar::LeaveForItsJob, "a file job runs: not ended");
        drop(word);
        // SAFETY: the handle opened above.
        unsafe { windows_sys::Win32::Foundation::CloseHandle(mark) };
        let word = bevel_winkit::jobs::may_end(marked);
        assert_eq!(hung_bar(true, word.is_some()), HungBar::End, "no job: ended");
    }

    /// Every `--restore` goes to `restore_command` before the data folder can stop it (the fifth
    /// safety review of 2026-11-18, A1); no other job does.
    #[test]
    fn a_restore_is_never_stopped_by_the_data_folder() {
        let args = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert!(super::is_restore(&args(&["--restore"])));
        assert!(super::is_restore(&args(&[super::log::PORTABLE_FLAG, "--restore"])));
        for other in [&[][..], &["--setup"], &["--after", "1"], &["--uninstall"], &["x", "--restore"]] {
            assert!(!super::is_restore(&args(other)), "{other:?}");
        }
    }

    /// The shared art file is read only by the jobs that start the bar and by the diagnoses;
    /// `--restore`, `--uninstall` and the watchdog never read it, so they work without it as before
    /// (and `--restore` goes to `restore_command` before even this is asked: the test above).
    #[test]
    fn only_the_bar_needs_the_art_file() {
        use super::{ArtNeed, art_need};
        for job in [None, Some("--setup"), Some("--after"), Some("--prepare-install"), Some("--finish-install"), Some("--list-windows"), Some("--list-programs"), Some("--list-status")] {
            assert_eq!(art_need(job), ArtNeed::Needed, "{job:?}");
        }
        for job in ["--restore", "--uninstall", "--prepare-uninstall", "--watcher-launch", "--watchdog", "--other"] {
            assert_eq!(art_need(Some(job)), ArtNeed::Never, "{job}");
        }
        // Without a need nothing stops the job; a missing file stops the bar with the message.
        assert!(super::art_ready(None));
    }
}
