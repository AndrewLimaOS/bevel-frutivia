//! restore-taskbar.exe: the way back to Windows' own taskbar that needs no other file of Bevel95's
//! (2026-12-06). The desktop's exit shortcut ("Exit Bevel95 - Return to Windows 11") points at it,
//! so the way back still works when an antivirus program has removed bevel95.exe.
//!
//! **The person's mode** (no argument at all): it does only the opposite of hiding, in this order
//! (`decide`):
//! 1. A running bar of Bevel95 (any copy's) is asked to end, as `bevel95.exe --restore` asks it
//!    (WM_CLOSE to the window of the bar's class: its own exit gives the taskbar back); a short,
//!    bounded wait; no process is ever ended by force.
//! 2. `bevel95.exe --restore` beside this program, when it is there and starts, does the whole,
//!    proven work; when it ends with 0 and no record of Bevel95's is left, nothing more is done.
//! 3. Otherwise the minimal restore here (`restore::restore_here`): under the record's lock, the
//!    record of Windows' taskbar's own auto-hide setting put back and read back by the bar's own code
//!    (`taskbar_record`), the record removed once it took (kept when not); with no record auto-hide is
//!    left as it is. Then Windows' taskbar windows are shown and looked at.
//!
//! It writes nothing but the record's removal, keeps no log and shows no window unless Windows'
//! taskbar could not be brought back: then one plain message box. A second start while one runs
//! waits a few seconds for it, then does the work itself. Every call that could wait on a hung window
//! is bounded (`restore::RESTORE_WAIT`).
//!
//! **The watch mode** (2026-12-08, `watch.rs`): `--watch <bar pid> <bar window> <copy>`, started by the
//! bar at its start (through `bevel95.exe --watcher-launch`, so it is not the bar's child): the watcher
//! that until then lived in bevel95.exe as its watchdog. No window, no process started, nothing
//! restarts it.
//!
//! **Any other argument** (the review of 2026-12-08, 4): nothing at all, exit code 2 (an argument the
//! program does not know never closes the bar); `--watch` with what it does not understand: nothing,
//! exit code 8.
//!
//! The released program has no test mode: with Bevel95's test switch (`BEVEL95_SETUP_TEST`) set it
//! ends at once with `decide::REFUSED`, touching nothing. Only a build for the trials
//! (`--features test-seam`, `seam.rs`) has one, inside an explicit scratch folder: no running bar
//! is asked, Windows' taskbar is never touched (a stand-in taskbar answers), no box shows, and the
//! exit code tells: 0 back, 1 the box would show.
#![windows_subsystem = "windows"]

mod decide;
mod restore;
#[cfg(feature = "test-seam")]
mod seam;
mod watch;

use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};

use bevel_core::taskbar_record as record;
use bevel_core::taskbar_report::Known;
use bevel_core::taskbar_watch::Start;
use decide::{Mode, Program, Step, Then};
use restore::wide;

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, HWND, WAIT_OBJECT_0};
use windows_sys::Win32::System::Threading::{
    CreateProcessW, GetExitCodeProcess, OpenProcess, PROCESS_INFORMATION, PROCESS_SYNCHRONIZE, STARTUPINFOW, WaitForSingleObject,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GetWindowThreadProcessId, IsWindow, MB_ICONWARNING, MB_OK, MB_SETFOREGROUND, MessageBoxW, PostMessageW, WM_CLOSE,
};

/// The build stamp every program of Bevel95 carries (as `bevel_winkit::STAMP`): `tools\release.ps1`
/// checks the version and the commit in each file, and the bar checks it before it starts this
/// program in its watch mode (the review of 2026-12-08, 4).
static STAMP: &str = concat!(
    "\0Bevel95 build stamp ",
    env!("CARGO_PKG_VERSION"),
    " ",
    env!("BEVEL95_BUILD"),
    " ",
    env!("BEVEL95_BUILD_TIME"),
    "\0"
);

/// One of these programs at a time: a second waits a few seconds for the first (its box may be
/// showing), then goes on and does the work itself (the record's lock keeps two restores apart, and
/// a second restore finds nothing left to do).
const ONE_AT_A_TIME: &str = "Local\\Bevel95 restore-taskbar";
const ONE_WAIT: Duration = Duration::from_secs(3);
/// How long a running bar is given to close its window, and then its process to end (as
/// `--restore`'s own waits).
const BAR_WINDOW_WAIT: Duration = Duration::from_secs(3);
const BAR_PROCESS_WAIT: Duration = Duration::from_secs(2);
/// How long `bevel95.exe --restore` is waited for. Its own waits, counted (2026-12-12): the bar's
/// window 3 s; then its process 2 s (window gone) or, ended by force, 5 s; the record's lock 1 s; the
/// restore's proofs that the first taskbar window answers, up to seven of 5 s each (one before the
/// question, then one before each set and each read, three tries) = 35 s, and two pauses of 0.2 s;
/// the look afterwards, ten looks of a 0.2 s proof with 0.1 s between = 2.9 s. In all 47.3 s at the
/// very worst (an Explorer that answers every proof just within its 5 s); a busy Explorer that does
/// not answer the first proof ends it after about 14 s.
const PROGRAM_WAIT: Duration = Duration::from_secs(50);

fn main() {
    std::hint::black_box(STAMP);
    // SAFETY: a plain setting of this process, before any window.
    unsafe {
        windows_sys::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(windows_sys::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    let test_switch = std::env::var_os("BEVEL95_SETUP_TEST").is_some();
    let dir = std::env::current_exe().ok().and_then(|exe| exe.parent().map(Path::to_path_buf));
    let local = local_dir();
    #[cfg(feature = "test-seam")]
    let scratch = seam::scratch_ok(&local, dir.as_deref());
    #[cfg(not(feature = "test-seam"))]
    let scratch = false;
    let mode = decide::mode(cfg!(feature = "test-seam"), test_switch, scratch);
    if mode == Mode::Refuse {
        std::process::exit(decide::REFUSED);
    }
    // The person's mode only with no argument at all; the watch mode (2026-12-08) started by the bar;
    // anything else: nothing.
    let args: Vec<String> = std::env::args().skip(1).collect();
    match bevel_core::taskbar_watch::parse(&args) {
        Start::Person => {}
        Start::Watch(w) => std::process::exit(watch::run(mode, &w, dir.as_deref(), &local)),
        Start::BadWatch => std::process::exit(decide::WATCH_BAD_ARGUMENTS),
        Start::Unknown => std::process::exit(decide::UNKNOWN_ARGUMENTS),
    }
    let _one = one_at_a_time();
    let program = dir.as_ref().map(|d| d.join(bevel_core::package::BAR));
    let real = mode == Mode::Real;
    // In the test mode neither a running bar nor a bevel95.exe is ever started or asked: both would
    // act on the real taskbar. Only the restore here is tried there, against the stand-in.
    let bar = if real { bar_window() } else { None };
    let program_there = real && program.as_ref().is_some_and(|p| p.is_file());
    let mut ran = Program::Missing;
    for step in decide::opening(bar.is_some(), program_there) {
        match step {
            Step::AskBarToEnd => ask_bar_to_end(bar.unwrap_or(null_mut())),
            Step::RunProgram => ran = program.as_deref().map_or(Program::Missing, run_restore),
        }
    }
    // The person's own mouse pointers back when the session's mark says Bevel95's may still be on (a
    // bar that was killed); without the mark Windows is not asked (another program's stay).
    if real {
        restore::give_back_pointers();
    }
    let installed = local.join("Bevel95");
    let places = record::places_for(dir.as_deref(), &installed, false);
    if decide::after_program(ran, !record::find_counted(&places).is_empty()) == Then::Done {
        return;
    }
    let known = Known { own_autohide: installed.join(record::SEEN_FILE).is_file() };
    let outcome = restore::restore_here(mode, restore::Guard::Person, places, known, None, restore::RESTORE_WAIT).map(|(_, outcome)| outcome);
    let tell = decide::tell_after(outcome);
    if tell && real {
        let (text, title) = (wide(decide::COULD_NOT), wide(bevel_core::about::NAME));
        // SAFETY: valid null-terminated strings; no owner window.
        unsafe { MessageBoxW(null_mut(), text.as_ptr(), title.as_ptr(), MB_OK | MB_ICONWARNING | MB_SETFOREGROUND) };
    }
    // (A restore still waiting on a hung window ends with the process; the locks it holds are
    // released by Windows then, and the next restore takes them.)
    std::process::exit(i32::from(tell));
}

/// %LOCALAPPDATA%, whose `Bevel95` folder holds Bevel95's record, as every Bevel95 program finds it
/// (`bevel_winkit::log::installed_dir`).
fn local_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir)
}

/// This program's own lock, held until the process ends, waited for at most `ONE_WAIT`. None: another
/// one still runs (its box may be showing); this one goes on all the same (the review of 2026-12-06,
/// finding 7: a second click had ended without trying).
fn one_at_a_time() -> Option<HANDLE> {
    restore::hold(ONE_AT_A_TIME, ONE_WAIT)
}

/// The window of Bevel95's running bar, any copy's.
fn bar_window() -> Option<HWND> {
    let class = wide(record::BAR_CLASS);
    // SAFETY: a valid class name.
    let bar = unsafe { FindWindowW(class.as_ptr(), null()) };
    (!bar.is_null()).then_some(bar)
}

/// Asks the bar to end as `bevel95.exe --restore` does (its own exit gives the taskbar back), and
/// waits a short, bounded time for its window and then its process. Never ends it by force.
fn ask_bar_to_end(bar: HWND) {
    // SAFETY: plain calls; a stale handle is harmless to them; the process handle is closed.
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(bar, &mut pid);
        PostMessageW(bar, WM_CLOSE, 0, 0);
        let started = Instant::now();
        while IsWindow(bar) != 0 && started.elapsed() < BAR_WINDOW_WAIT {
            std::thread::sleep(Duration::from_millis(50));
        }
        if pid != 0 {
            let process = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
            if !process.is_null() {
                WaitForSingleObject(process, BAR_PROCESS_WAIT.as_millis() as u32);
                CloseHandle(process);
            }
        }
    }
}

/// Runs `program --restore` and waits for it, bounded (it is never ended by force).
fn run_restore(program: &Path) -> Program {
    let app = wide(&program.display().to_string());
    let mut line = wide(&format!("\"{}\" --restore", program.display()));
    let startup = STARTUPINFOW { cb: size_of::<STARTUPINFOW>() as u32, ..Default::default() };
    let mut info = PROCESS_INFORMATION::default();
    // SAFETY: valid null-terminated strings (the command line writable, as CreateProcessW asks);
    // both handles it gives are closed.
    unsafe {
        if CreateProcessW(app.as_ptr(), line.as_mut_ptr(), null(), null(), 0, 0, null(), null(), &startup, &mut info) == 0 {
            return Program::CouldNotStart;
        }
        CloseHandle(info.hThread);
        let ended = WaitForSingleObject(info.hProcess, PROGRAM_WAIT.as_millis() as u32) == WAIT_OBJECT_0;
        let mut code = 0;
        let got = GetExitCodeProcess(info.hProcess, &mut code) != 0;
        CloseHandle(info.hProcess);
        if !ended || !got { Program::TimedOut } else { Program::Ended(code) }
    }
}

#[cfg(test)]
mod tests {
    /// `bevel95.exe --restore` is waited for longer than its own waits can add up to (the fourth round
    /// of the repairs after the outside review of 2026-12-12, 3: the comment said about 12 s).
    #[test]
    fn the_restore_program_is_waited_for_longer_than_its_worst_case() {
        use bevel_core::taskbar_record::{LOOK_WAITS, RECORD_WAIT, RESTORE_WAITS, TRIES};
        use bevel_core::taskbar_report::{LOOK_PAUSE, LOOKS};
        use std::time::Duration;
        // platform/win/src/main.rs `restore_command`: 60 looks of 50 ms at the window, then 2 s (gone)
        // or 5 s (ended by force) at the process.
        let bar = Duration::from_millis(60 * 50) + Duration::from_secs(5);
        let proofs = RESTORE_WAITS.other * (1 + 2 * TRIES as u32) + Duration::from_millis(200) * (TRIES as u32 - 1);
        let look = LOOK_WAITS.other * LOOKS as u32 + LOOK_PAUSE * (LOOKS as u32 - 1);
        let sum = bar + RECORD_WAIT + proofs + look;
        assert_eq!(sum, Duration::from_millis(47_300));
        assert!(super::PROGRAM_WAIT >= sum, "{:?} < {sum:?}", super::PROGRAM_WAIT);
    }
}
