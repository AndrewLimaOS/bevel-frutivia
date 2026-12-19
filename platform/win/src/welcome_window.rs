//! The first-launch welcome over the running bar (`bevel_core::welcome`; decisions.md, "The
//! first-launch welcome"): opened by the bar at a first start (no settings.txt of Bevel95's, or a
//! fresh portable copy's), one of the bar's own windows (above the others, no taskbar button, not
//! modal), in the bar's look; it follows the bar when the look, size or desktop changes.
//!
//! **The hold**: from the first start until the welcome's OK every save of settings.txt the bar
//! makes (the Theme, Size and desktop paths the welcome's clicks go through, the bar's menus)
//! changes a text kept in memory (`hold_change`), never the file. OK writes the file once, through
//! the settings' own safe write; a write that fails keeps the hold and the window (OK tries again);
//! a bar that ends before OK has written nothing, so the welcome shows again at the next start.
//! Start with Windows' Run entry, the Windows key and the check for a new version take effect only
//! at OK, and no check is made while the hold lasts (`update_check::hold`). The windows that change
//! settings themselves (Bevel95 Settings, Taskbar Properties, Date/Time and Display Properties) do
//! not open while the welcome is open (`in_the_way`): the welcome comes forward instead.
//!
//! The owner's trial (`bevel95.exe --welcome`, `WM_BAR_WELCOME` 1): the same window over the
//! settings in force, the hold starting from the file as it is; OK saves as at a first start, the
//! title's X and Esc put the look, size and desktop back and leave the welcome's own lines of the
//! file as they were (`welcome::put_back_keys`).

use std::sync::Mutex;

use bevel_core::config;
use bevel_core::scale::Scale;
use bevel_core::theme::{BarStyle, Era};
use bevel_core::welcome::{self, Answers, Change, Part, Welcome, WelcomeWindow};
use bevel_winkit::state_file;
use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromRect};
use windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW;

use crate::bar::{BAR_HWND, WM_BAR_COMMAND, WM_BAR_SIZE, WM_BAR_THEME, with_app};
use crate::kit::{self, Hosted};
use crate::log::{data_dir, log};
use crate::util::take_focus;

/// The settings held in memory while the welcome is to show or open (None: saves go to the file).
static HELD: Mutex<Option<String>> = Mutex::new(None);

/// A first start's default size was lowered once to fit the welcome (`welcome::first_size`).
static LOWERED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn held_text() -> std::sync::MutexGuard<'static, Option<String>> {
    HELD.lock().unwrap_or_else(|e| e.into_inner())
}

/// Whether the bar's saves are held now.
pub fn held() -> bool {
    held_text().is_some()
}

/// The hold begins with `text`; the check for a new version waits meanwhile (W1).
fn begin_hold(text: String) {
    // Bevel95's other programs show what is held, as if it were saved (`preview`; nothing on disk).
    bevel_winkit::preview::publish(&text);
    *held_text() = Some(text);
    crate::update_check::hold(true);
}

/// The hold ends (OK written, or the trial closed): the check for a new version counts its first
/// delay from now, and the other programs read settings.txt again (OK wrote what they were shown).
fn end_hold() {
    held_text().take();
    bevel_winkit::preview::withdraw();
    crate::update_check::hold(false);
}

/// A save of settings.txt (`bar::change_settings`): while held, `f` changes the held text and None
/// is returned (nothing to write); else `f` comes back to be written as ever. A held change is
/// shown to the other programs at once (`preview`), before the bar tells them the look changed.
pub fn hold_change<F: FnOnce(&str) -> String>(f: F) -> Option<F> {
    let mut held = held_text();
    match held.as_mut() {
        Some(text) => {
            *text = f(text);
            bevel_winkit::preview::publish(text);
            None
        }
        None => Some(f),
    }
}

/// At the bar's start: whether this is a first start (`welcome::wanted` on `path`, the bar's
/// settings.txt). Then the hold begins with the settings the bar starts on (the welcome's look),
/// returned; else None and nothing is held. A file that cannot be read is never a first start.
pub fn first_start(path: &std::path::Path) -> Option<String> {
    let text = match state_file::load(path) {
        state_file::Read::Text(text) => Some(text),
        state_file::Read::Missing => None,
        state_file::Read::Unreadable(_) => return None,
    };
    if !welcome::wanted(text.as_deref()) {
        return None;
    }
    let start = welcome::starting_text(text.as_deref().unwrap_or(config::DEFAULT_FILE));
    begin_hold(start.clone());
    Some(start)
}

/// The welcome's OK: the held settings with `answers` in written to `path` once. Written, the hold
/// ends and the text written comes back; a write that fails keeps the hold as it was (nothing later
/// writes the defaults over the person's choices; the review of 2026-12-05, W3), and OK can try again.
fn write_held(path: &std::path::Path, answers: &Answers) -> Result<String, std::io::Error> {
    let Some(held) = held_text().clone() else {
        return Err(std::io::Error::other("nothing was held"));
    };
    let text = welcome::settings_text(answers, &held);
    state_file::change_settings(path, |_| text.clone())?;
    end_hold();
    Ok(text)
}

/// What the owner's trial puts back at X.
#[derive(Clone)]
struct TrialStart {
    era: Era,
    style: BarStyle,
    scale: Scale,
    desktop: bool,
    /// The style settings.txt said (after a failed style it differs from `style`).
    saved_style: BarStyle,
    /// settings.txt as it was.
    text: String,
    /// The look's mouse pointers' setting as it was (previewed meanwhile, put back by X).
    pointers: Option<bool>,
}

/// The window, while it is open.
pub struct WelcomeHost {
    form: WelcomeWindow,
    /// The owner's trial: what it found.
    before: Option<TrialStart>,
}

impl Hosted for WelcomeHost {
    type F = WelcomeWindow;
    fn form(&self) -> &WelcomeWindow {
        &self.form
    }
    fn form_mut(&mut self) -> &mut WelcomeWindow {
        &mut self.form
    }
    fn activate(part: Part) {
        match part {
            Part::Ok => finish(true),
            Part::Cancel => finish(false),
            // (The title's X comes as OK or Cancel: `WelcomeWindow::release`.)
            Part::TitleClose => {}
            // The look's mouse pointers previewed at once, as the look is (saved only at OK).
            Part::Pointers => {
                if let Some(choice) = kit::with::<WelcomeHost, _>(|h| h.form.welcome.answers.pointers) {
                    crate::pointers::set_setting(choice.setting);
                    if choice.retry {
                        crate::pointers::retry();
                    }
                    crate::bar::sync_pointers();
                }
            }
            part => {
                let change = kit::with::<WelcomeHost, _>(|h| h.form.welcome.change_of(part)).flatten();
                if let Some(change) = change {
                    ask_bar(change);
                }
            }
        }
    }
    /// Alt+F4: as the title's X.
    fn request_close() {
        let trial = kit::with::<WelcomeHost, _>(|h| h.form.welcome.trial).unwrap_or(false);
        finish(!trial);
    }
}

/// Sends the bar the message its menu sends for the same choice (posted: the bar carries it out
/// as it would the menu's, then the window follows it, `look_changed`).
fn ask_bar(change: Change) {
    let bar = BAR_HWND.load(std::sync::atomic::Ordering::SeqCst) as HWND;
    let (message, wparam, lparam) = match change {
        Change::Look(index) => (WM_BAR_THEME.id(), index, 0),
        Change::Size(size) => {
            let (wparam, lparam) = crate::bar::size_message(size);
            (WM_BAR_SIZE.id(), wparam, lparam)
        }
        Change::Desktop(command) => (WM_BAR_COMMAND.id(), command.code(), 0),
    };
    // SAFETY: posting to our own bar window.
    unsafe { PostMessageW(bar, message, wparam, lparam) };
}

/// The open window of the bar's own that changes settings itself (Bevel95 Settings, Taskbar
/// Properties, Date/Time Properties, Display Properties and its two small windows), if any.
fn settings_window() -> Option<HWND> {
    kit::hwnd::<crate::properties_window::SheetHost<true>>()
        .or_else(kit::hwnd::<crate::properties_window::SheetHost<false>>)
        .or_else(kit::hwnd::<crate::datetime_window::DateTimeHost>)
        .or_else(kit::hwnd::<crate::display_window::PatternHost>)
        .or_else(kit::hwnd::<crate::display_window::ItemsHost>)
        .or_else(kit::hwnd::<crate::display_window::DisplayHost>)
}

/// A window that changes settings is about to open: while the welcome is open it does not (one
/// place decides the settings until OK; the review of 2026-12-05, W4), and the welcome comes
/// forward instead. True when it is in the way.
pub fn in_the_way() -> bool {
    let Some(hwnd) = kit::hwnd::<WelcomeHost>() else {
        return false;
    };
    log("welcome: a window that changes settings waits until the welcome's OK; the welcome came forward");
    take_focus(hwnd);
    true
}

/// Opens the welcome: at a first start (`trial` false: only while the first start's hold is on),
/// or the owner's trial over the settings in force (`trial` true). An open one comes forward.
pub fn open(trial: bool) {
    if let Some(hwnd) = kit::hwnd::<WelcomeHost>() {
        take_focus(hwnd);
        return;
    }
    let Some((era, style, scale, desktop)) = crate::bar::shown_look() else {
        return;
    };
    let path = data_dir().join("settings.txt");
    // The sizes the Size row lists: those at which the welcome fits the bar's screen's work area.
    let listed = work_area().map_or(welcome::SIZES.len(), |w| welcome::sizes_that_fit(w.right - w.left, w.bottom - w.top));
    let (welcome, before) = if trial {
        if held() {
            return;
        }
        // A window that changes settings is open: the trial waits for it (it comes forward), so
        // that the welcome is the one place deciding them while it is open (W4).
        if let Some(hwnd) = settings_window() {
            log("welcome: the trial was not opened (a window that changes settings is open; it came forward)");
            take_focus(hwnd);
            return;
        }
        // The hold starts from the file as it is; one that cannot be read is not tried on.
        let text = match state_file::load(&path) {
            state_file::Read::Text(text) => text,
            state_file::Read::Missing => config::DEFAULT_FILE.to_string(),
            state_file::Read::Unreadable(_) => {
                log("welcome: the trial was not opened (settings.txt cannot be read)");
                return;
            }
        };
        let settings = config::parse(&text).0;
        let saved_style = crate::bar::saved_style().unwrap_or(settings.bar_style);
        begin_hold(text.clone());
        let answers = Answers {
            era: settings.era,
            style,
            desktop,
            windows_key: with_app(|app| app.windows_key).unwrap_or(settings.windows_key),
            start_with_windows: crate::autostart::is_on(),
            update_check: crate::update_check::enabled(),
            pointers: bevel_core::properties::PointerChoice::new(crate::pointers::setting(), crate::pointers::facts()),
        };
        let pointers = crate::pointers::setting();
        // A size the row does not list shows none chosen and is kept unless another is clicked.
        (Welcome::trial(answers, scale).with_sizes(listed), Some(TrialStart { era, style, scale, desktop, saved_style, text, pointers }))
    } else {
        if !held() {
            return;
        }
        // The bar's default size lowered to the largest listed one when it is not listed: the bar
        // changes size first (the Size menu's path, held), then the welcome opens (asked once).
        if let Some(lower) = welcome::first_size(scale, listed)
            && !LOWERED.swap(true, std::sync::atomic::Ordering::SeqCst)
        {
            log(&format!("welcome: size {} does not fit the screen's work area; lowered to {}", scale.label(), lower.label()));
            ask_bar(Change::Size(lower));
            let bar = BAR_HWND.load(std::sync::atomic::Ordering::SeqCst) as HWND;
            // SAFETY: posting to our own bar window, after the size change.
            unsafe { PostMessageW(bar, crate::bar::WM_BAR_WELCOME.id(), 0, 0) };
            return;
        }
        let mut answers = Answers { era: if style.is_later() { welcome::START_ERA } else { era }, style, desktop, ..Answers::default() };
        // The pointers box shows what holds on this PC (Windows' pointer settings, read only).
        answers.pointers.facts = crate::pointers::facts();
        (Welcome::new(answers, scale).with_sizes(listed), None)
    };
    // The line about the desktop's exit shortcut (2026-12-06): only when this copy's exit shortcut
    // is on the desktop now, for the installed copy as for a portable one (the review of
    // 2026-12-06, finding 10); the window is laid out for the lines it shows either way.
    let exit_shortcut = std::env::current_exe().is_ok_and(|exe| crate::install::exit_link_on_desktop(&exe));
    let welcome = welcome.with_exit_shortcut(exit_shortcut);
    let Some(form) = with_app(|app| WelcomeWindow::new(welcome, &app.fonts().regular.clone())) else {
        return;
    };
    if let Some(hwnd) = kit::open(WelcomeHost { form, before }, placed_on_screen) {
        take_focus(hwnd);
        log(if trial { "welcome: opened (the owner's trial: nothing is saved unless OK is pressed)" } else { "welcome: opened" });
        // A style that failed last time (`failsafe`): its message over the welcome, so that the
        // welcome does not hide it (W6).
        if !trial && crate::bar::told_failure() {
            crate::confirm_window::message("Bevel95", &crate::failsafe::message());
        }
    } else {
        // Never stuck holding: without its window the settings are written as they stand (a write
        // that fails keeps holding until the bar ends: the welcome then shows at the next start).
        log("welcome: its window could not be opened; the settings are written as they stand");
        if !trial {
            if write_held(&path, &Answers::default()).is_ok() {
                crate::failsafe::clear();
            }
        } else {
            end_hold();
        }
    }
}

/// The work area of the bar's screen.
fn work_area() -> Option<RECT> {
    let monitor = with_app(|app| app.monitor)?;
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    // SAFETY: plain queries with a valid rectangle and an initialized MONITORINFO.
    let ok = unsafe { GetMonitorInfoW(MonitorFromRect(&monitor, MONITOR_DEFAULTTONEAREST), &mut info) } != 0;
    Some(if ok { info.rcWork } else { monitor })
}

/// In the middle of the bar's screen's work area, and inside it (W7). The Size row lists only the
/// sizes at which the welcome fits (`welcome::sizes_that_fit`); a window still taller or wider than
/// the work area (1x on a very small screen, or a size the bar's menus chose meanwhile) keeps its
/// top-left corner in it: the title bar shows, so it can be dragged, and Enter and Esc work as ever.
fn placed_on_screen(w: i32, h: i32) -> (i32, i32) {
    work_area().map_or((0, 0), |work| placed(work, w, h))
}

/// `placed_on_screen` for the work area `work`.
fn placed(work: RECT, w: i32, h: i32) -> (i32, i32) {
    let x = work.left + (work.right - work.left - w) / 2;
    let y = work.top + (work.bottom - work.top - h) / 2;
    (x.min(work.right - w).max(work.left), y.min(work.bottom - h).max(work.top))
}

/// OK (`ok`), or the owner's trial closed without it.
fn finish(ok: bool) {
    let Some((answers, before)) = kit::with::<WelcomeHost, _>(|h| (h.form.welcome.answers, h.before.clone())) else {
        return;
    };
    let path = data_dir().join("settings.txt");
    if !ok {
        kit::close::<WelcomeHost>();
        if let Some(t) = before {
            crate::bar::put_back_look(t.era, t.style, t.scale, t.desktop, t.saved_style);
            crate::pointers::set_setting(t.pointers);
            crate::bar::sync_pointers();
            // The welcome's own lines as they were; what the bar's menus changed meanwhile stays,
            // so the file agrees with the bar (W4, W5). The failsafe mark is left as it was.
            let held = held_text().clone().unwrap_or_else(|| t.text.clone());
            let back = welcome::put_back_keys(&held, &t.text);
            if back != t.text
                && let Err(e) = state_file::change_settings(&path, |_| back.clone())
                && !state_file::already_logged(&e)
            {
                log(&format!("welcome: the trial's other changes could not be saved ({e})"));
            }
        }
        end_hold();
        log("welcome: the owner's trial closed without OK; its choices put back");
        // The other programs read settings.txt again, as it now is.
        kit::tell_programs_look_changed();
        return;
    }
    match write_held(&path, &answers) {
        Ok(_) => log(&format!(
            "welcome: OK; settings.txt written (look {}, style {}, desktop {}, Windows key {}, update check {})",
            answers.era.setting(),
            answers.style.setting(),
            if answers.desktop { "yes" } else { "no" },
            answers.windows_key.setting(),
            if answers.update_check { "yes" } else { "no" }
        )),
        Err(e) => {
            // The hold and the window stay; OK tries again (W3). A bar that ends meanwhile has
            // written nothing, so the welcome shows again at its next start.
            if !state_file::already_logged(&e) {
                log(&format!("welcome: settings.txt could not be written ({e}); the welcome stays"));
            }
            crate::confirm_window::message(
                bevel_core::about::NAME,
                concat!(
                    bevel_core::product_name!(),
                    " could not save your choices in its settings.txt, so nothing was saved yet. Click OK in the welcome to try again. If it still cannot, ",
                    bevel_core::product_name!(),
                    " asks again at its next start."
                ),
            );
            return;
        }
    }
    kit::close::<WelcomeHost>();
    // What settings.txt says now; a look was chosen and saved: the mark of a failed style goes.
    crate::bar::set_saved_style(answers.style);
    crate::failsafe::clear();
    crate::bar::set_windows_key(answers.windows_key);
    if crate::update_check::enabled() != answers.update_check {
        crate::update_check::set_enabled(answers.update_check);
    }
    // Start with Windows' Run entry: only now.
    if crate::autostart::is_on() != answers.start_with_windows {
        crate::autostart::set(answers.start_with_windows);
    }
    // Bevel95's other programs read the look from settings.txt: now it is there.
    kit::tell_programs_look_changed();
    // Then the ISO request, when it stands (2026-12-19).
    crate::iso_setup::maybe_open();
}

/// The bar's look, size or desktop changed: the open welcome shows it, in the new look, in the
/// middle of the screen.
pub fn look_changed() {
    if kit::hwnd::<WelcomeHost>().is_none() {
        return;
    }
    let Some((era, style, scale, desktop)) = crate::bar::shown_look() else {
        return;
    };
    kit::update::<WelcomeHost>(|h| h.form.welcome.follow(era, style, scale, desktop));
    kit::retheme::<WelcomeHost>(placed_on_screen);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The preview goes at every end of the hold (`end_hold`) and of the bar's life as a bar (the
    /// review of 2026-12-08, A1): the bar's window's end withdraws it before the place is given up,
    /// and `main` withdraws it again before a file job may keep the process without windows.
    #[test]
    fn the_preview_goes_with_the_hold_and_with_the_bar() {
        let me = include_str!("welcome_window.rs");
        let end = &me[me.find("fn end_hold()").unwrap()..];
        assert!(end[..end.find("\n}\n").unwrap()].contains("bevel_winkit::preview::withdraw()"));
        let bar = include_str!("bar.rs");
        let destroy = &bar[bar.find("fn on_destroy(").unwrap()..];
        let destroy = &destroy[..destroy.find("\n}\n").unwrap()];
        let (w, g) = (destroy.find("bevel_winkit::preview::withdraw()").expect("withdrawn in on_destroy"), destroy.find("give_up_place()").unwrap());
        assert!(w < g, "before the place is given up");
        let main = include_str!("main.rs");
        let runs: Vec<_> = main.match_indices("let code = bar::run();").map(|(i, _)| i).collect();
        assert_eq!(runs.len(), 2, "the bar's two starts (a start, a Restart's --after)");
        for at in runs {
            let rest = &main[at..];
            let (w, f) = (rest.find("bevel_winkit::preview::withdraw();").unwrap(), rest.find("finish_file_jobs();").unwrap());
            assert!(w < f, "withdrawn before a file job may keep the process");
        }
    }

    /// Nothing is written before OK: a first start holds every save and holds the check for a new
    /// version back (W1); the bar ending before OK (the hold dropped) leaves no settings.txt, so the
    /// next start is a first start again; a write that fails keeps the hold and the check held (W3);
    /// OK writes the held settings with the answers once and lets the check go.
    #[test]
    fn ending_before_ok_writes_nothing() {
        let dir = std::env::temp_dir().join(format!("Bevel95 test welcome {}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.txt");
        let start = first_start(&path).expect("no settings.txt: a first start");
        assert!(crate::update_check::held(), "no check for a new version while the welcome holds (W1)");
        assert_eq!(config::parse(&start).0.era, Era::Win98, "the bar starts in the welcome's look");
        // The bar's own saves (a size, the desktop) are held, not written.
        assert!(hold_change(|t: &str| config::with_setting(t, "scale", "3")).is_none());
        assert!(hold_change(|t: &str| config::with_setting(t, "desktop", "no")).is_none());
        assert!(!path.exists(), "nothing written while held");
        // The other programs see what is held, as if saved (JOB 1 of 2026-12-08).
        let shown = bevel_winkit::preview::text().expect("the held settings are shown to the programs");
        assert_eq!(Some(shown.clone()), held_text().clone());
        assert_eq!(config::parse(&shown).0.scale, Some(Scale::whole(3)));
        // The bar ends before OK.
        end_hold();
        assert!(!path.exists());
        assert_eq!(bevel_winkit::preview::text(), None, "nothing left behind");
        assert!(!crate::update_check::held());
        assert!(hold_change(|t: &str| t.to_string()).is_some(), "saves go to the file again");
        // The next start is a first start again; OK's write fails (a folder where the file
        // belongs): still held, nothing goes to the file, the choices are kept (W3).
        first_start(&path).expect("again a first start");
        assert!(hold_change(|t: &str| config::with_setting(t, "scale", "3")).is_none());
        std::fs::create_dir_all(&path).unwrap();
        let answers = Answers::default();
        assert!(write_held(&path, &answers).is_err());
        assert!(held() && crate::update_check::held(), "a failed write keeps holding");
        assert!(hold_change(|t: &str| config::with_setting(t, "colors", "16")).is_none(), "a later save is held too, never written as defaults");
        std::fs::remove_dir_all(&path).unwrap();
        // OK again: written.
        let shown = bevel_winkit::preview::text().expect("still shown while the write failed");
        assert!(shown.contains("colors = 16"));
        let written = write_held(&path, &answers).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), written);
        assert!(!held() && !crate::update_check::held());
        assert_eq!(bevel_winkit::preview::text(), None, "after OK the programs read the file");
        // What the programs were shown is what OK saved: no second change at OK.
        let (was, now) = (config::parse(&shown).0, config::parse(&written).0);
        assert_eq!((was.era, was.bar_style, was.scale, was.colors), (now.era, now.bar_style, now.scale, now.colors));
        let settings = config::parse(&written).0;
        assert_eq!((settings.era, settings.scale), (Era::Win98, Some(Scale::whole(3))));
        assert!(written.contains("colors = 16"), "the save made while the write failed is in");
        assert!(first_start(&path).is_none(), "never again after OK");
        // A fresh portable copy's file: the welcome shows; OK takes its line away.
        std::fs::write(&path, welcome::portable_file()).unwrap();
        first_start(&path).expect("a fresh portable copy");
        write_held(&path, &answers).unwrap();
        assert!(first_start(&path).is_none());
        assert!(!std::fs::read_to_string(&path).unwrap().contains("welcome"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// W7: inside the work area at every size; taller or wider than it, the top-left corner (the
    /// title bar) stays in it. 1920 x 1080 with a 40-pixel taskbar: the welcome's 344 x 393 at 1x to 4x.
    #[test]
    fn the_welcome_stays_on_the_screen() {
        let work = RECT { left: 0, top: 0, right: 1920, bottom: 1040 };
        for n in 1..=4 {
            let (w, h) = (344 * n, 393 * n);
            let (x, y) = placed(work, w, h);
            assert!(x >= work.left && y >= work.top, "{n}x: ({x}, {y})");
            if h <= 1040 {
                assert!(y + h <= work.bottom && x + w <= work.right, "{n}x fits whole");
            } else {
                assert_eq!(y, work.top, "{n}x: the title bar at the top of the work area");
            }
        }
        // Since 2026-12-05 the row lists only the sizes at which the welcome fits: on this screen
        // 1x and 2x, each placed whole inside the work area.
        let listed = welcome::sizes_that_fit(1920, 1040);
        assert_eq!(listed, 2);
        for n in 1..=listed as i32 {
            let (w, h) = welcome::tallest_size(listed);
            let (x, y) = placed(work, w * n, h * n);
            assert!(x >= work.left && y >= work.top && x + w * n <= work.right && y + h * n <= work.bottom, "{n}x");
        }
        // A second screen to the left, its work area below a top bar.
        let work = RECT { left: -1366, top: 30, right: 0, bottom: 768 };
        assert_eq!(placed(work, 688, 786), (-1027, 30));
    }
}
