//! Setup's Update and Remove close the copy's open programs first, after asking (decisions.md,
//! "Bevel95 Setup", "Setup closes the open programs"; the window is `bevel_core::setup_close`).
//!
//! - **Which programs**: only this copy's, told by the full path of each process's program file
//!   (`dir\programs\<file>` of the copy being updated or removed), never by a name alone: another
//!   copy's programs (a portable one, a developer's build) are never touched. Setup's own process
//!   and the bar (`bevel95.exe`, closed by Update and Remove as before) are not among them. Each
//!   process is held open from the moment it is found, so its number cannot pass to another program
//!   meanwhile.
//! - **Asked first**: nothing happens without OK; Cancel leaves everything as it is.
//! - **Closed politely**: each visible, usable, unowned window of Bevel95's own window class gets
//!   WM_CLOSE, as its close box would send (a minimized one is restored first, so a question it asks
//!   is seen). A program with unsaved work (Paint, Notepad) asks the person itself; Setup waits for
//!   as long as any of these programs shows a question (one of its windows is disabled under a
//!   question, or a Windows message window of its own is up) or runs a file job (the mark
//!   `jobs::finishing_name`). No other window is closed: never Windows' progress window of a copy
//!   (that would cancel the copy), never a hidden window, never a window of another process (the web
//!   engine's helper programs end by themselves once the browser's windows are gone).
//! - **Ended by force only after a second question**: what still runs when the wait is over is named
//!   in "did not close. End it now?" (No is the default); only a Yes ends it (`TerminateProcess`),
//!   and never a program that runs a file job (it holds the mark), checked again just before. This
//!   is the only place in Setup where one of the person's programs can be ended by force.
//! - What is still open afterwards is left as it was: Update leaves it its old version and its old
//!   art file (as before), Remove refuses as before.

use std::cell::Cell;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use bevel_core::setup_close::{Closing, ClosingWindow, Job, Part, Step};
use bevel_core::theme::Era;
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, HWND, INVALID_HANDLE_VALUE, LPARAM, WAIT_TIMEOUT};

use crate::kit::{self, Hosted};
use crate::log::log;

/// How long Setup waits for the programs to close after asking them, at least.
const WAIT: Duration = Duration::from_secs(15);
/// While a program asks the person something, or runs a file job, the wait is held this long past
/// the last time that was seen.
const GRACE: Duration = Duration::from_secs(5);

/// One of the copy's programs running now, held open.
pub(crate) struct Open {
    /// Its plain name (Paint, Notepad, ...).
    pub name: &'static str,
    pub pid: u32,
    process: HANDLE,
    /// Opened with the right to end it (a program running as another user, or elevated, is not).
    can_end: bool,
}

impl Open {
    /// Whether it still runs.
    pub fn running(&self) -> bool {
        // SAFETY: a process handle this value holds.
        unsafe { windows_sys::Win32::System::Threading::WaitForSingleObject(self.process, 0) == WAIT_TIMEOUT }
    }

    /// Waits at most `limit` for it to end; true when it has.
    fn wait(&self, limit: Duration) -> bool {
        // SAFETY: a process handle this value holds.
        unsafe { windows_sys::Win32::System::Threading::WaitForSingleObject(self.process, limit.as_millis() as u32) != WAIT_TIMEOUT }
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        // SAFETY: the handle this value opened, closed once.
        unsafe { CloseHandle(self.process) };
    }
}

/// restore-taskbar.exe's plain name among the open programs (as in the copy check's message).
pub(crate) const RESTORE_NAME: &str = "Restore Windows taskbar";

/// The copy's programs whose files Setup and the installer replace while they may run: the
/// companions, then restore-taskbar.exe beside the bar (the review of 2026-12-06, finding 2: an
/// update met it in use, its message box open), as (plain name, file).
pub(crate) fn programs_of_a_copy() -> Vec<(&'static str, &'static str)> {
    crate::start_menu::companions().chain([(RESTORE_NAME, bevel_core::own_shortcuts::RESTORE_PROGRAM)]).collect()
}

/// The program file of the copy's program `file` in `dir`: a companion in `programs\`,
/// restore-taskbar.exe beside the bar.
fn program_in(dir: &Path, file: &str) -> PathBuf {
    if file.eq_ignore_ascii_case(bevel_core::own_shortcuts::RESTORE_PROGRAM) { dir.join(file) } else { dir.join("programs").join(file) }
}

/// The copy's programs (`dir\programs\<file>`, and `dir\restore-taskbar.exe`, by each process's full
/// program path) running now, in `programs_of_a_copy`'s order. Setup's own process is left out.
pub(crate) fn open_programs(dir: &Path) -> Vec<Open> {
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
    };
    use windows_sys::Win32::System::Threading::{
        OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
        QueryFullProcessImageNameW,
    };
    let companions = programs_of_a_copy();
    let me = std::process::id();
    let mut found = Vec::new();
    // SAFETY: a process snapshot walked with a correctly sized entry and closed after use; each
    // process handle is asked for its file with a sized buffer, and kept (in `Open`) or closed.
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            crate::log::log_win32("setup: CreateToolhelp32Snapshot (the open programs)");
            return Vec::new();
        }
        let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(snapshot, &mut entry) != 0;
        while more {
            let len = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(entry.szExeFile.len());
            let exe = String::from_utf16_lossy(&entry.szExeFile[..len]).to_lowercase();
            let pid = entry.th32ProcessID;
            if let Some(&(name, file)) = companions.iter().find(|(_, file)| *file == exe)
                && pid != me
            {
                let mut can_end = true;
                let mut process = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_TERMINATE, 0, pid);
                if process.is_null() {
                    can_end = false;
                    process = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
                }
                if !process.is_null() {
                    // Asked on the open handle: the program file of this very process.
                    let mut buf = vec![0u16; 1024];
                    let mut size = buf.len() as u32;
                    let ours = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut size) != 0
                        && crate::install::same_file(Path::new(&String::from_utf16_lossy(&buf[..size as usize])), &program_in(dir, file));
                    if ours {
                        found.push(Open { name, pid, process, can_end });
                    } else {
                        CloseHandle(process);
                    }
                }
            }
            more = Process32NextW(snapshot, &mut entry) != 0;
        }
        CloseHandle(snapshot);
    }
    let order = |o: &Open| companions.iter().position(|(n, _)| *n == o.name).unwrap_or(usize::MAX);
    found.sort_by_key(order);
    found
}

/// The copy's open programs a person may be asked about (2026-12-08): `open_programs` without a
/// restore-taskbar.exe that shows no window. Such a one is the bar's watcher (`restore-taskbar.exe
/// --watch`, which never shows a window and ends by itself once the bar has ended) or a restore that
/// is still working and ends by itself within seconds: neither is a program the person opened, and
/// neither is named in "these programs are open". After the bar has been closed the installer and
/// Remove wait a short, bounded time for it (`install::wait_for_restore_program`); one still there
/// then is left open, as any program.
pub(crate) fn programs_to_ask(dir: &Path) -> Vec<Open> {
    open_programs(dir).into_iter().filter(|o| !quiet_restore(o.name, || !windows_of(o.pid).is_empty())).collect()
}

/// Whether an open program named `name` is a restore-taskbar.exe without a window (`shows_window`).
fn quiet_restore(name: &str, shows_window: impl FnOnce() -> bool) -> bool {
    name == RESTORE_NAME && !shows_window()
}

/// The plain names of `programs`, each once, in order.
fn names_of<'a>(programs: impl IntoIterator<Item = &'a Open>) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for p in programs {
        if !names.iter().any(|n| n == p.name) {
            names.push(p.name.to_string());
        }
    }
    names
}

/// Setup's test mode only (`BEVEL95_SETUP_TEST`): `BEVEL95_SETUP_TEST_KEEP_OPEN=<file>` (such as
/// `calculator.exe`) makes Setup leave that program's windows unasked, so it stands for a program
/// that does not close (the second question can be tried without hanging a real program).
fn kept_open_in_test() -> Option<String> {
    crate::autostart::test_key()?;
    std::env::var("BEVEL95_SETUP_TEST_KEEP_OPEN").ok().map(|f| f.to_lowercase())
}

/// What each visible top-level window of process `pid` is: (window, Bevel95's own class, usable,
/// owned, minimized, a Windows message window, on another virtual desktop).
struct Seen {
    hwnd: HWND,
    ours: bool,
    enabled: bool,
    owned: bool,
    iconic: bool,
    message_box: bool,
    elsewhere: bool,
}

/// Whether `hwnd` is hidden by the shell from this desktop (DWM's "cloaked" by the shell): a
/// window on another virtual desktop. Any failure: no.
fn on_another_desktop(hwnd: HWND) -> bool {
    use windows_sys::Win32::Graphics::Dwm::{DWM_CLOAKED_SHELL, DWMWA_CLOAKED, DwmGetWindowAttribute};
    let mut cloaked = 0u32;
    // SAFETY: a plain query into a sized u32.
    let hr = unsafe { DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED as u32, (&mut cloaked as *mut u32).cast(), size_of::<u32>() as u32) };
    hr >= 0 && cloaked & DWM_CLOAKED_SHELL != 0
}

/// The visible top-level windows of process `pid`.
fn windows_of(pid: u32) -> Vec<Seen> {
    use windows_sys::Win32::Foundation::TRUE;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
    use windows_sys::Win32::UI::WindowsAndMessaging::{EnumWindows, GW_OWNER, GetClassNameW, GetWindow, GetWindowThreadProcessId, IsIconic, IsWindowVisible};
    struct Ask {
        pid: u32,
        seen: Vec<Seen>,
    }
    unsafe extern "system" fn each(hwnd: HWND, lparam: LPARAM) -> windows_sys::core::BOOL {
        // SAFETY: `lparam` is the `Ask` below, alive for the whole enumeration; plain queries.
        unsafe {
            let ask = &mut *(lparam as *mut Ask);
            let mut pid = 0;
            GetWindowThreadProcessId(hwnd, &mut pid);
            if pid == ask.pid && IsWindowVisible(hwnd) != 0 {
                let mut class = [0u16; 64];
                let n = GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32).max(0) as usize;
                let class = String::from_utf16_lossy(&class[..n]);
                ask.seen.push(Seen {
                    hwnd,
                    ours: class == crate::kit::KIT_CLASS,
                    enabled: IsWindowEnabled(hwnd) != 0,
                    owned: !GetWindow(hwnd, GW_OWNER).is_null(),
                    iconic: IsIconic(hwnd) != 0,
                    message_box: class == "#32770",
                    elsewhere: on_another_desktop(hwnd),
                });
            }
            TRUE
        }
    }
    let mut ask = Ask { pid, seen: Vec::new() };
    // SAFETY: the callback gets a pointer to `ask`, which outlives the call.
    unsafe { EnumWindows(Some(each), &mut ask as *mut Ask as LPARAM) };
    ask.seen
}

/// Whether process `pid` asks the person something now: one of its windows is disabled (under a
/// question it shows, as a program's save question disables its window), or a Windows message
/// window of its own is up.
fn asks_the_person(pid: u32) -> bool {
    windows_of(pid).iter().any(|w| !w.enabled || w.message_box)
}

/// How a program still open stands while Setup waits (the review of 2026-12-03, finding 5).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Standing {
    /// A main window of its own (Bevel95's class, unowned) is disabled and was never asked to close:
    /// a window of the program's own (About, Find, Page Setup, a message) was already open over it
    /// before Setup asked, so Setup could not ask it. Told apart from a question the program asks
    /// because Setup asked it to close (then the disabled window is one Setup asked).
    window_open: bool,
    /// One of its windows is on another virtual desktop (a question it asks shows there).
    elsewhere: bool,
}

/// How process `pid` stands, given the windows Setup has asked (`asked`).
fn standing(pid: u32, asked: &HashSet<usize>) -> Standing {
    let seen = windows_of(pid);
    Standing {
        window_open: seen.iter().any(|w| w.ours && !w.owned && !w.enabled && !asked.contains(&(w.hwnd as usize))),
        elsewhere: seen.iter().any(|w| w.elsewhere),
    }
}

/// The Waiting page's lists: (the programs Setup waits for, those with a window open that keeps
/// Setup from asking them), each name marked when the program has a window on another desktop.
fn waiting_lists(open: &[Open], running: &[usize], asked: &HashSet<usize>) -> (Vec<String>, Vec<String>) {
    let (mut waiting, mut held): (Vec<String>, Vec<String>) = (Vec::new(), Vec::new());
    for &i in running {
        let s = standing(open[i].pid, asked);
        let name = if s.elsewhere { bevel_core::setup_close::on_another_desktop(open[i].name) } else { open[i].name.to_string() };
        let list = if s.window_open { &mut held } else { &mut waiting };
        if !list.contains(&name) {
            list.push(name);
        }
    }
    (waiting, held)
}

/// Asks process `pid` to close, as its close boxes would: WM_CLOSE to each visible, usable,
/// unowned window of Bevel95's own class not asked before (`asked`). A minimized one is restored
/// first, so the question it may ask is seen, and the program may come to the front with it.
fn ask_to_close(pid: u32, asked: &mut HashSet<usize>) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, PostMessageW, SW_RESTORE, ShowWindowAsync, WM_CLOSE};
    for w in windows_of(pid) {
        if !w.ours || !w.enabled || w.owned || asked.contains(&(w.hwnd as usize)) {
            continue;
        }
        asked.insert(w.hwnd as usize);
        // SAFETY: a window of another process: restoring it and posting it WM_CLOSE are what its
        // own title bar would do; a window gone meanwhile makes the calls fail harmlessly. The
        // restore is posted (ShowWindowAsync), so a program whose thread waits on something (a
        // network drive that is away) cannot hold Setup's window and its waiting (an outside
        // review of 2026-12-12, finding 7: ShowWindow waited for that program's answer).
        unsafe {
            if w.iconic {
                ShowWindowAsync(w.hwnd, SW_RESTORE);
            }
            AllowSetForegroundWindow(pid);
            if PostMessageW(w.hwnd, WM_CLOSE, 0, 0) == 0 {
                crate::log::log_win32("setup: PostMessageW(WM_CLOSE) to an open program");
            }
        }
    }
}

thread_local! {
    /// The button the person pressed in the window, until it is taken.
    static ANSWER: Cell<Option<Part>> = const { Cell::new(None) };
}

/// The window asking about the open programs.
struct CloseHost {
    form: ClosingWindow,
}

impl Hosted for CloseHost {
    type F = ClosingWindow;
    fn form(&self) -> &ClosingWindow {
        &self.form
    }
    fn form_mut(&mut self) -> &mut ClosingWindow {
        &mut self.form
    }
    fn activate(part: Part) {
        ANSWER.with(|a| a.set(Some(if part == Part::TitleClose { Part::Stay } else { part })));
    }
    /// Alt+F4: as Cancel, Stop Waiting or No (the window stays until Setup closes it).
    fn request_close() {
        ANSWER.with(|a| a.set(Some(Part::Stay)));
    }
}

/// Handles this thread's messages for at most `ms` milliseconds.
fn pump(ms: u32) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{DispatchMessageW, MSG, MsgWaitForMultipleObjects, PM_REMOVE, PeekMessageW, QS_ALLINPUT, TranslateMessage};
    let mut msg = MSG::default();
    // SAFETY: a plain wait and the standard handling of this thread's messages.
    unsafe {
        MsgWaitForMultipleObjects(0, std::ptr::null(), 0, ms, QS_ALLINPUT);
        while PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

/// Waits for the person's answer in the window (its going counts as Cancel / No).
fn answer() -> Part {
    loop {
        if let Some(a) = ANSWER.with(Cell::take) {
            return a;
        }
        if kit::hwnd::<CloseHost>().is_none() {
            return Part::Stay;
        }
        pump(100);
    }
}

/// Shows `step` with `names` in the window.
fn show(step: Step, names: Vec<String>) {
    kit::update::<CloseHost>(|h| h.form.closing.show(step, names));
}

/// Shows the Waiting step with the programs waited for and those held by a window of their own.
fn show_waiting(names: Vec<String>, held: Vec<String>) {
    kit::update::<CloseHost>(|h| h.form.closing.show_waiting(names, held));
}

/// What came of `close_programs`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    /// The person chose Cancel: nothing was closed, nothing was changed.
    Cancelled,
    /// Setup goes on. `closed`: at least one of the copy's programs was closed or ended here, so a
    /// failure from now on must not say that nothing was changed (the review of 2026-12-03,
    /// finding 1).
    GoOn { closed: bool },
}

/// Before Update or Remove (`job`) of the copy in `dir`: when any of its programs is open, asks
/// in the copy's look (`era`, `look`) whether to close them, closes them politely and waits, and
/// asks again before ending what did not close. `GoOn`: Setup goes on (whatever is still open then
/// is left as it is); `Cancelled`: the person chose Cancel, nothing was changed.
pub(crate) fn close_programs(dir: &Path, job: Job, era: Era, look: impl FnOnce() -> bevel_winkit::kit::Look) -> Outcome {
    // (The bar's watcher is never among them: `programs_to_ask`.)
    let open = programs_to_ask(dir);
    if open.is_empty() {
        return Outcome::GoOn { closed: false };
    }
    let names = names_of(&open);
    log(&format!("setup: {} of the copy's programs are open: {}", open.len(), names.join(", ")));
    if cfg!(test) {
        // The tests show no window (their scratch copies run none of these programs).
        return Outcome::GoOn { closed: false };
    }
    bevel_winkit::look::dpi_aware();
    let (screen, _) = bevel_winkit::look::main_screen();
    let look = look();
    let form = ClosingWindow::new(Closing::new(job, names, era), &look.regular);
    ANSWER.with(|a| a.set(None));
    // A program's kind of window, not one above all others: a program's own question must be able
    // to come in front of it while Setup waits.
    let opened = kit::open_as(kit::Kind::Program { small: None, big: None }, CloseHost { form }, look, |w, h| {
        (screen.left + (screen.right - screen.left - w) / 2, screen.top + (screen.bottom - screen.top - h) / 2)
    });
    if opened.is_none() {
        // (CreateWindowExW's error is in the log.) Nothing is closed: Setup goes on as before this
        // window existed, the open programs left as they are.
        log("setup: the question about the open programs could not be shown; they are left as they are");
        return Outcome::GoOn { closed: false };
    }
    if answer() != Part::Go {
        kit::close::<CloseHost>();
        log("setup: cancelled at the question about the open programs; nothing was changed");
        return Outcome::Cancelled;
    }
    show_waiting(names_of(&open), Vec::new());
    let still = wait_for_close(&open);
    let (finishing, endable): (Vec<&Open>, Vec<&Open>) = still.iter().map(|&i| &open[i]).partition(|p| bevel_winkit::jobs::is_finishing(p.pid));
    for p in &finishing {
        log(&format!("setup: {} is in the middle of a file operation (a copy, move, delete or the like); it is never ended, and left as it is", own(p)));
    }
    if !endable.is_empty() {
        show(Step::EndNow, names_of(endable.iter().copied()));
        if answer() == Part::Go {
            for p in &endable {
                end(p);
            }
        } else {
            log(&format!("setup: left open, as the person answered: {}", names_of(endable.iter().copied()).join(", ")));
        }
    }
    kit::close::<CloseHost>();
    Outcome::GoOn { closed: open.iter().any(|p| !p.running()) }
}

/// Asks the programs to close and waits (decisions.md: at least `WAIT`, held while a program asks
/// the person something or runs a file job, until the person stops waiting). Returns those still
/// running (their places in `open`).
fn wait_for_close(open: &[Open]) -> Vec<usize> {
    let kept_open = kept_open_in_test();
    if let Some(seam) = &kept_open {
        log(&format!("setup: test mode: {seam} is left unasked (it stands for a program that does not close)"));
    }
    let files = programs_of_a_copy();
    let file_of = |p: &Open| files.iter().find(|(n, _)| *n == p.name).map_or("", |(_, f)| *f);
    let mut asked = HashSet::new();
    let started = Instant::now();
    let mut until = started + WAIT;
    let mut shown = (names_of(open), Vec::new());
    loop {
        let running: Vec<usize> = (0..open.len()).filter(|&i| open[i].running()).collect();
        if running.is_empty() {
            log(&format!("setup: the open programs closed after {} ms", started.elapsed().as_millis()));
            return running;
        }
        for &i in &running {
            if kept_open.as_deref() != Some(file_of(&open[i])) {
                ask_to_close(open[i].pid, &mut asked);
            }
        }
        if running.iter().any(|&i| asks_the_person(open[i].pid) || bevel_winkit::jobs::is_finishing(open[i].pid)) {
            until = until.max(Instant::now() + GRACE);
        }
        // Who is waited for, and who has a window of its own open over its main window, so that
        // Setup could not ask it (the review of 2026-12-03, finding 5): told on the page.
        let lists = waiting_lists(open, &running, &asked);
        if lists != shown {
            shown = lists.clone();
            show_waiting(lists.0, lists.1);
        }
        let still = names_of(running.iter().map(|&i| &open[i])).join(", ");
        if ANSWER.with(Cell::take) == Some(Part::Stay) || kit::hwnd::<CloseHost>().is_none() {
            log(&format!("setup: the person stopped waiting after {} ms; {still} still open", started.elapsed().as_millis()));
            return running;
        }
        if Instant::now() >= until {
            log(&format!("setup: waited {} ms; {still} did not close", started.elapsed().as_millis()));
            return running;
        }
        pump(200);
    }
}

/// The program's plain name for the log: one of Bevel95's own (`start_menu::companions`), never
/// anything of the person's.
fn own(p: &Open) -> &'static str {
    p.name
}

/// Ends `p` by force, after the person's Yes: never one that runs a file operation, never one that
/// has ended meanwhile. Waits for it to be gone. The last look at the program's mark is taken with
/// Setup's word "being ended" up (`jobs::may_end`), and the word stays up until the end is done: a
/// file operation the program starts in between is refused by the program itself, so none can be
/// cut short in the gap between the look and the end (the review of 2026-12-03, finding 3).
fn end(p: &Open) {
    if !p.running() {
        return;
    }
    if !p.can_end {
        log(&format!("setup: {} could not be ended (Windows did not give the right to end it); it is left open", own(p)));
        return;
    }
    let Some(_ending) = bevel_winkit::jobs::may_end(p.pid) else {
        log(&format!("setup: {} began a file operation (a copy, move, delete or the like); it is not ended", own(p)));
        return;
    };
    // SAFETY: the process handle `p` holds, opened with the right to end it.
    let ok = unsafe { windows_sys::Win32::System::Threading::TerminateProcess(p.process, 1) } != 0;
    if !ok {
        crate::log::log_win32("setup: TerminateProcess (an open program, after the person's Yes)");
        return;
    }
    let gone = p.wait(Duration::from_secs(5));
    log(&format!("setup: {} was ended, as the person answered{}", own(p), if gone { "" } else { " (it had not gone after 5 s)" }));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Nothing Setup does to another program's windows waits for that program's answer: they are
    /// read, and restored and asked to close by posted calls (an outside review of 2026-12-12,
    /// finding 7: a synchronous ShowWindow on a minimized program that waited on a drive held Setup).
    #[test]
    fn setup_never_waits_on_another_programs_window() {
        let text = include_str!("setup_close.rs");
        let code = text.split("#[cfg(test)]").next().unwrap();
        for waits in ["ShowWindow(", "SendMessageW(", "SetWindowPos("] {
            assert!(!code.contains(waits), "{waits} waits on the other program");
        }
    }

    /// The copy's programs are found by their full program path: a stand-in "calculator.exe" (a copy
    /// of Windows' own where.exe, which waits for nothing: ping) running from the copy's programs
    /// folder is found, held, and ended; one of the same name in another folder (another copy) is
    /// never found.
    #[test]
    fn only_this_copys_programs_are_found_and_ended() {
        let base = std::env::temp_dir().join(format!("bevel95-setup-close-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (copy, other) = (base.join("copy"), base.join("other"));
        for dir in [&copy, &other] {
            std::fs::create_dir_all(dir.join("programs")).unwrap();
            // A program that runs for a while and shows no window: Windows' own ping, renamed.
            std::fs::copy(bevel_winkit::shell::system_program("PING.EXE"), dir.join("programs").join("calculator.exe")).unwrap();
        }
        let start = |dir: &Path| {
            bevel_winkit::quiet::command(dir.join("programs").join("calculator.exe"))
                .args(["-n", "30", "127.0.0.1"])
                .stdout(std::process::Stdio::null())
                .spawn()
                .unwrap()
        };
        assert!(open_programs(&copy).is_empty(), "nothing runs yet");
        let mut theirs = start(&other);
        let mut ours = start(&copy);
        std::thread::sleep(Duration::from_millis(300));
        let found = open_programs(&copy);
        assert_eq!(found.len(), 1, "only the copy's own, not the one of the same name elsewhere");
        assert_eq!((found[0].name, found[0].pid), ("Calculator", ours.id()));
        assert!(found[0].running() && found[0].can_end);
        assert_eq!(names_of(&found), ["Calculator"]);
        assert!(!asks_the_person(found[0].pid), "no window, no question");
        end(&found[0]);
        assert!(!found[0].running(), "ended");
        assert!(ours.wait().is_ok());
        assert!(theirs.try_wait().unwrap().is_none(), "the other copy's program still runs");
        let _ = theirs.kill();
        let _ = theirs.wait();
        drop(found);
        std::fs::remove_dir_all(&base).unwrap();
    }

    /// restore-taskbar.exe beside the copy's bar is one of its open programs (the review of
    /// 2026-12-06, finding 2); one of that name in programs\ or in another copy is not.
    #[test]
    fn restore_taskbar_beside_the_bar_is_an_open_program() {
        let base = std::env::temp_dir().join(format!("bevel95-setup-close-restore-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (copy, other) = (base.join("copy"), base.join("other"));
        let file = bevel_core::own_shortcuts::RESTORE_PROGRAM;
        for place in [copy.clone(), copy.join("programs"), other.clone()] {
            std::fs::create_dir_all(&place).unwrap();
            std::fs::copy(bevel_winkit::shell::system_program("PING.EXE"), place.join(file)).unwrap();
        }
        let start = |exe: PathBuf| bevel_winkit::quiet::command(exe).args(["-n", "30", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap();
        let mut decoys = [start(copy.join("programs").join(file)), start(other.join(file))];
        std::thread::sleep(Duration::from_millis(300));
        assert!(open_programs(&copy).is_empty(), "not the copy's");
        let mut ours = start(copy.join(file));
        std::thread::sleep(Duration::from_millis(300));
        let found = open_programs(&copy);
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].name, found[0].pid), (RESTORE_NAME, ours.id()));
        drop(found);
        // Without a window (as the watcher always is) it is never one to ask the person about
        // (2026-12-08); a companion without a window still is.
        assert!(programs_to_ask(&copy).is_empty(), "a windowless restore-taskbar.exe is not asked about");
        assert!(quiet_restore(RESTORE_NAME, || false));
        assert!(!quiet_restore(RESTORE_NAME, || true), "with its message box up it is asked about");
        assert!(!quiet_restore("Calculator", || false));
        let _ = ours.kill();
        let _ = ours.wait();
        for d in &mut decoys {
            let _ = d.kill();
            let _ = d.wait();
        }
        std::fs::remove_dir_all(&base).unwrap();
    }

    /// The test seam leaves a program unasked only in Setup's test mode.
    #[test]
    fn the_keep_open_seam_needs_the_test_mode() {
        if crate::autostart::test_key().is_none() {
            assert_eq!(kept_open_in_test(), None);
        }
    }
}
