//! The Windows 3.1 style's minimized windows (2026-12-10; decisions.md, "Windows 3.1 look"): which
//! windows show as icons on the desktop and in which order, with their pictures and titles, handed
//! to the desktop's thread (`desktop::set_win31_icons`). In 3.1 only a MINIMIZED window had an icon:
//! an open one is reached by the Task List and Alt+Tab. The order is the order the windows were
//! minimized in (3.1 put a newly minimized window in the first free place; Bevel95 keeps the icons
//! lined up from the bottom-left, so a restored window's place is taken by the next).

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use bevel_core::fb::Icon;
use bevel_core::window_icons::ClassicWindow;

use crate::desktop::Win31Icon;

/// The minimized windows in the order they were minimized.
static ORDER: Mutex<Vec<u64>> = Mutex::new(Vec::new());
/// What the desktop was last handed (window, title, whether it had its own picture, the picture's
/// fingerprint).
static SHOWN: Mutex<Vec<(u64, String, bool, u64)>> = Mutex::new(Vec::new());

/// One window of the bar's list as the 3.1 desktop needs it (`bar::win31_icons`).
pub struct Read31 {
    pub id: u64,
    pub title: String,
    /// The program file's whole path.
    pub path: String,
    pub class: String,
    /// The classic looks' kind (`window_icons::classify`: Notepad, File Explorer's places).
    pub kind: Option<ClassicWindow>,
    /// The window's own large picture.
    pub big: Option<Icon>,
    pub minimized: bool,
}

/// Each window's Store-app identity, read once (`window_list::app_id`).
static APP_IDS: Mutex<Option<HashMap<u64, Option<String>>>> = Mutex::new(None);

/// The reduced pictures of programs 3.1 did not have, by the file (or Store app) they were read
/// from: the file's largest picture, box-filtered to 32 x 32 and brought into the 16 colors
/// (`win31::reduce`). `None`: the file has no picture of its own. Read off the bar's thread
/// (`read_pictures`), once per file while the 3.1 style lasts.
static FILE_PICTURES: Mutex<Option<HashMap<String, Option<Icon>>>> = Mutex::new(None);
/// The files waiting to be read, and whether the reading thread runs.
static WANTED: Mutex<Vec<String>> = Mutex::new(Vec::new());
static READING: AtomicBool = AtomicBool::new(false);
/// The windows' own pictures reduced, by window and the source's fingerprint (a window whose file
/// has none, or while its file is read).
static WINDOW_PICTURES: Mutex<Option<HashMap<u64, (u64, Icon)>>> = Mutex::new(None);

/// A live test's seam (2026-12-10, as `BEVEL95_TEST_NOTIFY_ONLY`): `BEVEL95_TEST_ICONS_ONLY=1` in a
/// portable copy (only there) makes the 3.1 desktop show only the minimized windows of the copy's
/// own programs (their files inside its folder), so a live try never shows or photographs another
/// program's window title. The copy's folder, when on.
pub fn test_own_only() -> Option<String> {
    static ON: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    ON.get_or_init(|| {
        let dir = std::env::var("BEVEL95_TEST_ICONS_ONLY")
            .is_ok_and(|v| v == "1")
            .then(crate::portable_links::portable_folder)
            .flatten()
            .map(|p| p.display().to_string());
        if dir.is_some() {
            crate::log::log("Windows 3.1: a live test's seam: only the copy's own programs' windows as icons (BEVEL95_TEST_ICONS_ONLY, a portable copy)");
        }
        dir
    })
    .clone()
}

/// Whether the file `path` lies inside folder `dir` (letters' case ignored).
pub fn is_inside(path: &str, dir: &str) -> bool {
    let dir = dir.trim_end_matches(['\\', '/']);
    path.len() > dir.len() && path.is_char_boundary(dir.len()) && path[..dir.len()].eq_ignore_ascii_case(dir) && matches!(path.as_bytes()[dir.len()], b'\\' | b'/')
}

/// A picture's fingerprint (FNV-1a over its size and pixels).
fn fingerprint(icon: &Icon) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for v in [icon.width as u32, icon.height as u32].into_iter().chain(icon.pixels.iter().copied()) {
        h = (h ^ u64::from(v)).wrapping_mul(0x0000_0100_0000_01B3);
    }
    h
}

/// The file whose picture stands for a window of `path` with Store identity `app`: the Store app
/// (the shell's "shell:AppsFolder\<id>") when there is one, else the program file; none for a frame
/// window without an identity (its file's picture is the frame host's, not the app's).
fn picture_file(path: &str, app: Option<&str>) -> Option<String> {
    if let Some(id) = app.filter(|a| bevel_core::programs::is_store_app(a)) {
        return Some(format!("{}{id}", bevel_core::programs::APP_PREFIX));
    }
    let file = path.rsplit(['\\', '/']).next().unwrap_or("");
    (!path.is_empty() && !file.eq_ignore_ascii_case("ApplicationFrameHost.exe")).then(|| path.to_string())
}

/// The reduced picture of `file`, as far as it is read: `Some(None)` read and without one, `None`
/// not read yet (it is then wanted).
fn file_picture(file: &str) -> Option<Option<Icon>> {
    let known = FILE_PICTURES.lock().ok().and_then(|k| k.as_ref().and_then(|k| k.get(file).cloned()));
    if known.is_none()
        && let Ok(mut w) = WANTED.lock()
        && !w.iter().any(|f| f == file)
    {
        w.push(file.to_string());
    }
    known
}

/// Reads the wanted files' pictures on a thread of its own (a file on a network place that does not
/// answer would otherwise hold the bar), then hands the icons to the desktop again.
fn read_pictures() {
    if WANTED.lock().map(|w| w.is_empty()).unwrap_or(true) || READING.swap(true, Ordering::SeqCst) {
        return;
    }
    let spawned = bevel_winkit::worker::spawn("windows 3.1 pictures", || {
        bevel_winkit::com::init();
        loop {
            let next = WANTED.lock().ok().and_then(|mut w| (!w.is_empty()).then(|| w.remove(0)));
            let Some(file) = next else { break };
            // The largest picture (256, else 48) averaged down to 32 (`read_icon_at`), else the
            // shell's own 32 x 32 for a program with nothing larger.
            let source = crate::window_list::read_icon_at(&file, 32).or_else(|| crate::window_list::read_big_icon(&file));
            let reduced = source.map(|s| bevel_core::win31::reduce::reduce(&s, 32));
            if let Ok(mut k) = FILE_PICTURES.lock() {
                k.get_or_insert_with(HashMap::new).insert(file, reduced);
            }
        }
        READING.store(false, Ordering::SeqCst);
        // The next look (a third of a second) hands the new pictures over.
        if let Ok(mut s) = SHOWN.lock() {
            s.clear();
        }
    });
    if let Err(e) = spawned {
        READING.store(false, Ordering::SeqCst);
        crate::log::log(&format!("Windows 3.1: could not read the minimized windows' pictures: {e}"));
    }
}

/// The order of the icons now: `before`'s still minimized windows in their order, then the newly
/// minimized ones (in the window list's order).
pub fn order(before: &[u64], minimized: &[u64]) -> Vec<u64> {
    let mut out: Vec<u64> = before.iter().copied().filter(|w| minimized.contains(w)).collect();
    out.extend(minimized.iter().copied().filter(|w| !before.contains(w)));
    out
}

/// A program's picture as 3.1 showed it, for Bevel95's own programs that stand in for 3.1's
/// (Program Manager, File Manager, Notepad, Paintbrush, Calculator, Minesweeper, Solitaire): the
/// 3.1 program's own icon, by the program file's name.
pub fn own_picture(program_path: &str) -> Option<Icon> {
    let file = program_path.rsplit(['\\', '/']).next().unwrap_or("").to_ascii_lowercase();
    let name = match file.as_str() {
        "progman.exe" => "program/progman",
        "folders.exe" => "program/winfile",
        "notepad.exe" => "program/notepad",
        "paint.exe" => "program/pbrush",
        "calculator.exe" => "program/calc",
        "minefield.exe" => "program/winmine",
        "solitaire.exe" => "program/sol",
        _ => return None,
    };
    bevel_core::win31::program_picture(name)
}

/// 3.1's picture of a program without one of its own.
fn plain_window() -> Icon {
    bevel_core::win31::program_picture("program/window").unwrap_or(Icon { width: 32, height: 32, pixels: vec![0; 1024] })
}

/// A window's picture on the 3.1 desktop, in this order (decisions.md, "Windows 3.1 look", the
/// pictures' rule): (a) Bevel95's own program's 3.1 picture; (b) a program of today's Windows that
/// 3.1 had: 3.1's own picture (`win31::pictures::for_window`: by program file, class, Store identity
/// or File Explorer's kind of place, never the title); (c) any other program: its file's largest
/// picture reduced well (`win31::reduce`, read off this thread: `read_pictures`), while that is read
/// or when the file has none the window's own large picture reduced the same way; else 3.1's plain
/// window picture. The flag: the picture is the window's own or its program's, not the plain one.
fn picture(w: &Read31, app: Option<&str>) -> (Icon, bool) {
    if let Some(p) = own_picture(&w.path) {
        return (p, true);
    }
    let known = bevel_core::win31::pictures::Known { program: &w.path, class: &w.class, app, kind: w.kind };
    if let Some(p) = bevel_core::win31::pictures::for_window(known).and_then(bevel_core::win31::program_picture) {
        return (p, true);
    }
    if let Some(file) = picture_file(&w.path, app)
        && let Some(Some(p)) = file_picture(&file)
    {
        return (p, true);
    }
    match &w.big {
        Some(big) => {
            let print = fingerprint(big);
            let mut store = WINDOW_PICTURES.lock().ok();
            let cached = store.as_mut().and_then(|s| s.get_or_insert_with(HashMap::new).get(&w.id).filter(|(f, _)| *f == print).map(|(_, p)| p.clone()));
            let p = cached.unwrap_or_else(|| {
                let p = bevel_core::win31::reduce::reduce(big, 32);
                if let Some(s) = store.as_mut() {
                    s.get_or_insert_with(HashMap::new).insert(w.id, (print, p.clone()));
                }
                p
            });
            (p, true)
        }
        None => (plain_window(), false),
    }
}

/// The bar's windows read afresh (`bar::refresh`): under the 3.1 style the minimized ones go to
/// the desktop as icons when anything about them changed.
pub fn windows_read(windows: &[Read31]) {
    let minimized: Vec<u64> = windows.iter().filter(|w| w.minimized).map(|w| w.id).collect();
    let now = {
        let Ok(mut order) = ORDER.lock() else { return };
        *order = self::order(&order, &minimized);
        order.clone()
    };
    // Each minimized window's Store identity, read once (a read of its own properties, or of its
    // process's package); forgotten with the window.
    let ids: HashMap<u64, Option<String>> = {
        let mut store = APP_IDS.lock().ok();
        let map = store.as_mut().map(|s| s.get_or_insert_with(HashMap::new));
        match map {
            Some(map) => {
                let alive: HashSet<u64> = windows.iter().map(|w| w.id).collect();
                map.retain(|id, _| alive.contains(id));
                for id in &now {
                    map.entry(*id).or_insert_with(|| crate::window_list::app_id(*id as windows_sys::Win32::Foundation::HWND));
                }
                map.clone()
            }
            None => HashMap::new(),
        }
    };
    if let Ok(mut s) = WINDOW_PICTURES.lock()
        && let Some(s) = s.as_mut()
    {
        s.retain(|id, _| now.contains(id));
    }
    let icons: Vec<Win31Icon> = now
        .iter()
        .filter_map(|id| windows.iter().find(|w| w.id == *id))
        .map(|w| {
            let (picture, own) = picture(w, ids.get(&w.id).and_then(|a| a.as_deref()));
            Win31Icon { window: w.id, title: w.title.clone(), picture, own }
        })
        .collect();
    read_pictures();
    let shown: Vec<(u64, String, bool, u64)> = icons.iter().map(|i| (i.window, i.title.clone(), i.own, fingerprint(&i.picture))).collect();
    let changed = SHOWN.lock().map(|mut s| std::mem::replace(&mut *s, shown.clone()) != shown).unwrap_or(true);
    if changed {
        crate::desktop::set_win31_icons(icons);
    }
}

/// Program Manager was started for this stretch of the 3.1 style. It is started when the style
/// comes up with Bevel95's bar in charge (`style_came_up`: the bar's start, a switch into the style,
/// the way back from Windows' taskbar); the stretch ends with a switch to Windows' taskbar or the
/// style's end (`stretch_ended`), so the next one starts it again (the review's finding 2).
static PROGMAN_STARTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The look at the style that came up (`check`): since when, the process started (as a number: a
/// handle travels between threads so), and whether Program Manager's window was seen.
struct Look31 {
    since: std::time::Instant,
    process: Option<isize>,
    started: bool,
    seen: bool,
}

static LOOK: std::sync::Mutex<Option<Look31>> = std::sync::Mutex::new(None);

/// This copy's Program Manager window, if it runs: a Bevel95 window titled "Program Manager" whose
/// process is this copy's progman.exe.
pub fn progman_window() -> Option<windows_sys::Win32::Foundation::HWND> {
    use windows_sys::Win32::UI::WindowsAndMessaging::FindWindowExW;
    let own = crate::start_menu::companion_program("progman.exe")?.display().to_string();
    let (class, title) = (crate::util::wide(bevel_winkit::kit::KIT_CLASS), crate::util::wide(bevel_core::progman::TITLE));
    let mut after = std::ptr::null_mut();
    loop {
        // SAFETY: terminated strings; the previous window is only a cursor.
        let window = unsafe { FindWindowExW(std::ptr::null_mut(), after, class.as_ptr(), title.as_ptr()) };
        if window.is_null() {
            return None;
        }
        after = window;
        if crate::window_list::program_path(window).eq_ignore_ascii_case(&own) {
            return Some(window);
        }
    }
}

/// The 3.1 style came up with Bevel95's bar in charge (`ours`): Program Manager is started when
/// `session::should_start_progman` says so, and the look at the style begins (`check`).
pub fn style_came_up(ours: bool) {
    use std::sync::atomic::Ordering;
    let present = progman_window().is_some();
    let start = bevel_core::win31::session::should_start_progman(true, ours, PROGMAN_STARTED.load(Ordering::SeqCst), present);
    if !ours {
        return;
    }
    if let Ok(mut l) = LOOK.lock() {
        close_process(l.take());
        *l = Some(Look31 { since: std::time::Instant::now(), process: None, started: start, seen: present });
    }
    // A Program Manager kept from before (this bar started again while it stayed open) asks for
    // the Notification Area list only when it starts or its look changes: it is taken as asking.
    if present {
        crate::notify_group::adopt_running();
    }
    if !start {
        return;
    }
    PROGMAN_STARTED.store(true, Ordering::SeqCst);
    let Some(path) = crate::start_menu::companion_program("progman.exe") else {
        crate::log::log("Windows 3.1: Program Manager's program file is missing");
        return;
    };
    let path = path.display().to_string();
    let spawned = bevel_winkit::worker::spawn("start Program Manager", move || {
        let process = launch_with_process(&path);
        if let Ok(mut l) = LOOK.lock()
            && let Some(look) = l.as_mut()
        {
            look.process = process;
        } else if let Some(p) = process {
            close_process_handle(p);
        }
    });
    match spawned {
        Ok(_) => crate::log::log("Windows 3.1: Program Manager is started"),
        Err(e) => crate::log::log(&format!("Windows 3.1: could not start Program Manager: {e}")),
    }
}

/// Starts `path` (with the portable flag of a portable copy) and keeps its process to look at.
fn launch_with_process(path: &str) -> Option<isize> {
    use windows_sys::Win32::UI::Shell::{SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};
    let (verb, file) = (crate::util::wide("open"), crate::util::wide(path));
    let flag = crate::log::flag_for(std::path::Path::new(path)).map(crate::util::wide);
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOASYNC | SEE_MASK_NOCLOSEPROCESS,
        lpVerb: verb.as_ptr(),
        lpFile: file.as_ptr(),
        lpParameters: flag.as_ref().map_or(std::ptr::null(), |f| f.as_ptr()),
        nShow: windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL,
        ..Default::default()
    };
    // SAFETY: a correctly sized structure whose strings live through the call.
    if unsafe { ShellExecuteExW(&mut info) } == 0 {
        crate::log::log("Windows 3.1: Program Manager could not be started (ShellExecuteEx failed)");
        return None;
    }
    (!info.hProcess.is_null()).then_some(info.hProcess as isize)
}

fn close_process_handle(p: isize) {
    // SAFETY: a process handle ShellExecuteEx gave this process, closed once.
    unsafe { windows_sys::Win32::Foundation::CloseHandle(p as windows_sys::Win32::Foundation::HANDLE) };
}

fn close_process(look: Option<Look31>) {
    if let Some(p) = look.and_then(|l| l.process) {
        close_process_handle(p);
    }
}

/// One look at the style that came up (the bar's tick, every 2 s, while Bevel95 is in charge under
/// 3.1): None while there is nothing to judge; else `session::judge`'s verdict (after Fine or Fail
/// no more looks).
pub fn check() -> Option<bevel_core::win31::session::Verdict> {
    use bevel_core::win31::session::{self, Facts, ProgmanProcess, Verdict};
    let mut l = LOOK.lock().ok()?;
    let look = l.as_mut()?;
    if progman_window().is_some() {
        look.seen = true;
    }
    let process = match look.process {
        // SAFETY: a live process handle of ours; a zero-time wait only asks.
        Some(p) => {
            if unsafe { windows_sys::Win32::System::Threading::WaitForSingleObject(p as windows_sys::Win32::Foundation::HANDLE, 0) } == 0 {
                ProgmanProcess::Ended
            } else {
                ProgmanProcess::Alive
            }
        }
        // Not started by this look (its window was there already, or it was started earlier in this
        // stretch): counted as alive while it may yet show its window.
        None if !look.started => ProgmanProcess::Alive,
        None => ProgmanProcess::NotStarted,
    };
    let facts = Facts {
        desktop_up: crate::desktop::is_up(),
        progman_file: crate::start_menu::companion_program("progman.exe").is_some(),
        process,
        window_seen: look.seen,
        seconds: look.since.elapsed().as_secs() as u32,
    };
    let verdict = session::judge(facts);
    if verdict != Verdict::Wait {
        close_process(l.take());
    }
    Some(verdict)
}

/// The stretch of the 3.1 style ends (a switch to Windows' taskbar, the style's end): the next
/// stretch starts Program Manager again, and no look is pending.
pub fn stretch_ended() {
    PROGMAN_STARTED.store(false, std::sync::atomic::Ordering::SeqCst);
    if let Ok(mut l) = LOOK.lock() {
        close_process(l.take());
    }
}

/// The person left the 3.1 style: this copy's Program Manager is asked to close quietly (a
/// WM_CLOSE from outside: no question, its groups saved when ticked; `Hosted::close_from_outside`).
pub fn close_progman_quietly() {
    if let Some(w) = progman_window() {
        // SAFETY: a posted message to this copy's Program Manager.
        unsafe { windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(w, windows_sys::Win32::UI::WindowsAndMessaging::WM_CLOSE, 0, 0) };
        crate::log::log("Windows 3.1: the style ended; Program Manager is asked to close");
    }
}

/// What `window` is now, for the Task List and an icon's system menu (`session::Target`): its
/// process and that process's start; None when the window is gone or its process cannot be read.
pub fn target_of(window: u64) -> Option<bevel_core::win31::session::Target> {
    use windows_sys::Win32::Foundation::{CloseHandle, FILETIME};
    use windows_sys::Win32::System::Threading::{GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
    use windows_sys::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;
    let hwnd = window as windows_sys::Win32::Foundation::HWND;
    if !crate::window_list::exists(hwnd) {
        return None;
    }
    let mut pid = 0;
    // SAFETY: plain queries on any window and its process; the handle is closed.
    unsafe {
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == 0 {
            return None;
        }
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return None;
        }
        let (mut created, mut a, mut b, mut c) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
        let read = GetProcessTimes(process, &mut created, &mut a, &mut b, &mut c) != 0;
        CloseHandle(process);
        read.then(|| bevel_core::win31::session::Target {
            window,
            process: pid,
            started: (u64::from(created.dwHighDateTime) << 32) | u64::from(created.dwLowDateTime),
        })
    }
}

/// Whether `remembered` is still the window it was (`session::same_target`); if not, nothing is done.
pub fn still(remembered: Option<bevel_core::win31::session::Target>) -> bool {
    remembered.is_some_and(|t| bevel_core::win31::session::same_target(t, target_of(t.window)))
}

/// The 3.1 style ended: nothing is remembered for the next time.
pub fn forget() {
    stretch_ended();
    crate::desktop::clear_win31_icons();
    if let Ok(mut o) = ORDER.lock() {
        o.clear();
    }
    if let Ok(mut s) = SHOWN.lock() {
        s.clear();
    }
    // The pictures read for the style go with it (read again the next time).
    if let Ok(mut s) = APP_IDS.lock() {
        *s = None;
    }
    if let Ok(mut s) = FILE_PICTURES.lock() {
        *s = None;
    }
    if let Ok(mut s) = WINDOW_PICTURES.lock() {
        *s = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_keep_the_order_of_minimizing() {
        assert_eq!(order(&[], &[5, 3]), vec![5, 3]);
        assert_eq!(order(&[3, 5], &[5, 3, 9]), vec![3, 5, 9], "a new one goes last");
        assert_eq!(order(&[3, 5, 9], &[9, 3]), vec![3, 9], "a restored one leaves its place");
    }

    /// The body of `fn name` in the bar's source (to its first line that is a lone `}`).
    fn body_of<'a>(source: &'a str, name: &str) -> &'a str {
        let start = source.find(&format!("fn {name}(")).expect("the function is there");
        let rest = &source[start..];
        &rest[..rest.find("\n}\n").expect("its end")]
    }

    #[test]
    fn leaving_3_1_reserves_the_strip_with_the_stand_in_down() {
        // The live try of 2026-12-10: asked through the notification area's stand-in, Explorer kept the
        // whole screen as the work area after 3.1; the way back from Windows' taskbar did it right.
        // The order is the core's `reserve_with_stand_in_down`, tested by behaviour there
        // (`an_owed_reservation_is_asked_with_the_stand_in_down`); here only that both paths use it
        // with the bar's own calls in its places.
        let source = include_str!("bar.rs");
        let body = body_of(source, "set_era_saving");
        assert!(body.contains("let leaving_31 = was_31 && !style.is_bar_less()"));
        assert!(body.contains("    if leaving_31 {\n        reserve_afresh(bar);\n"));
        let afresh = body_of(source, "reserve_afresh");
        let (down, stop, register, again, start) = (
            afresh.find("reserve_with_stand_in_down(").expect("the core's order"),
            afresh.find("tray::stop()").expect("the stand-in goes"),
            afresh.find("appbar::register(bar, WM_APPBAR.id())").expect("the bar registers"),
            afresh.find("reposition_anew(bar)").expect("the strip is asked for"),
            afresh.find("tray::start(bar, placed)").expect("the stand-in comes back"),
        );
        assert!(down < stop && stop < register && register < again && again < start);
        assert!(body_of(source, "settle_owed").contains("reserve_afresh(bar)"), "the tick's settling goes the same way");
    }

    #[test]
    fn the_fallback_leaves_no_mark_so_the_next_start_tries_3_1_again() {
        let body = body_of(include_str!("bar.rs"), "win31_fallback");
        assert!(!body.contains("failsafe::bar_failed"), "the message says the next start tries 3.1 again");
        assert!(bevel_core::win31::session::fallback_message(false).contains("The next start tries the Windows 3.1 look again"));
    }

    #[test]
    fn bevel95s_own_programs_show_3_1s_pictures() {
        assert!(own_picture("C:\\x\\Bevel95\\programs\\progman.exe").is_some());
        assert!(own_picture("C:\\x\\Bevel95\\programs\\folders.exe").is_some());
        assert!(own_picture("C:\\Program Files\\Other\\other.exe").is_none());
    }

    fn read(path: &str, class: &str, kind: Option<ClassicWindow>, big: Option<Icon>) -> Read31 {
        Read31 { id: 7, title: String::new(), path: path.into(), class: class.into(), kind, big, minimized: true }
    }

    #[test]
    fn programs_3_1_had_show_3_1s_own_picture() {
        let notepad = bevel_core::win31::program_picture("program/notepad").unwrap();
        // Windows' own Notepad (2026-12-10: the person's "Was there no notepad icon that already came with 3.1?").
        assert_eq!(picture(&read("C:\\Windows\\System32\\notepad.exe", "Notepad", Some(ClassicWindow::Notepad), None), None), (notepad.clone(), true));
        // Today's Calculator, a Store app in a frame window: by its identity.
        let calc = bevel_core::win31::program_picture("program/calc").unwrap();
        let frame = read("C:\\Windows\\System32\\ApplicationFrameHost.exe", "ApplicationFrameWindow", None, None);
        assert_eq!(picture(&frame, Some("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App")), (calc, true));
        // A folder window: File Manager.
        let winfile = bevel_core::win31::program_picture("program/winfile").unwrap();
        assert_eq!(picture(&read("C:\\Windows\\explorer.exe", "CabinetWClass", Some(ClassicWindow::Folder), None), None), (winfile, true));
        // A frame window without an identity has no file to read; without a picture: 3.1's plain one.
        assert_eq!(picture_file("C:\\Windows\\System32\\ApplicationFrameHost.exe", None), None);
        assert!(!picture(&frame, None).1);
    }

    #[test]
    fn another_programs_own_picture_is_reduced_into_the_16_colors() {
        let soft = Icon { width: 48, height: 48, pixels: (0..48 * 48).map(|k| 0xFF00_0000 | ((k as u32 * 977) & 0xFF_FFFF)).collect() };
        let (p, own) = picture(&read("", "SomeClass", None, Some(soft)), None);
        assert!(own);
        assert_eq!((p.width, p.height), (32, 32));
        assert!(p.pixels.iter().all(|&px| px == 0 || bevel_core::colors16::index(px).is_some()));
    }

    #[test]
    fn the_seam_knows_the_copys_own_programs() {
        assert!(is_inside("C:\\scratch\\copy\\programs\\notepad.exe", "C:\\scratch\\copy"));
        assert!(is_inside("c:\\SCRATCH\\copy\\bevel95.exe", "C:\\scratch\\copy\\"));
        assert!(!is_inside("C:\\scratch\\copy2\\notepad.exe", "C:\\scratch\\copy"));
        assert!(!is_inside("C:\\Windows\\notepad.exe", "C:\\scratch\\copy"));
        assert!(!is_inside("", "C:\\scratch\\copy"));
    }

    #[test]
    fn a_store_apps_picture_is_read_from_its_identity() {
        let id = "Microsoft.WindowsStore_8wekyb3d8bbwe!App";
        assert_eq!(picture_file("C:\\Windows\\System32\\ApplicationFrameHost.exe", Some(id)), Some(format!("shell:AppsFolder\\{id}")));
        assert_eq!(picture_file("C:\\Program Files\\Other\\other.exe", None), Some("C:\\Program Files\\Other\\other.exe".to_string()));
        assert_eq!(picture_file("", None), None);
    }
}
