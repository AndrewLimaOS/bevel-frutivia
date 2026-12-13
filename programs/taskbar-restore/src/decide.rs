//! What restore-taskbar.exe does, decided without Windows: the table (`main.rs` carries it out with
//! thin Windows calls). The record's own rows (what is put back, when the record goes) are the
//! core's `taskbar_record::restore_with`, the same code as the bar's exit, the watchdog and
//! `bevel95.exe --restore`; the outcome's rows are the core's `taskbar_report::outcome`.
//!
//! | Bevel95's bar runs | bevel95.exe beside | it ends with | record left | then                         |
//! |--------------------|--------------------|--------------|-------------|------------------------------|
//! | yes                | yes                | 0            | no          | ask the bar to end, run it; done |
//! | no                 | yes                | 0            | no          | run it; done                 |
//! | either             | yes                | 0            | yes         | restore here                 |
//! | either             | yes                | other / cannot start / no end in time | - | restore here |
//! | yes                | no                 | -            | -           | ask the bar to end; restore here |
//! | no                 | no                 | -            | -           | restore here                 |
//!
//! "Restore here": under the record's lock, the record put back as the bar does (`restore_with`),
//! Windows' taskbar windows shown, then looked at. One message box only when the taskbar was not
//! seen back (`tell_person`).
#![forbid(unsafe_code)]

use std::path::{Component, Path};

use bevel_core::taskbar_report::{Outcome, Why};

/// How this run may act (the review of 2026-12-06, finding 1: the test mode had been compiled into
/// the released program and acted on the real places).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// The released program as the person starts it: the real bar, bevel95.exe, Windows' taskbar.
    Real,
    /// A build for the trials (`--features test-seam`) in its test mode, inside an explicit
    /// scratch folder: a stand-in taskbar, scratch records only.
    StandIn,
    /// End at once with `REFUSED`, touching nothing.
    Refuse,
}

/// The exit code of a run that refused (`Mode::Refuse`).
pub const REFUSED: i32 = 3;

/// The mode: a released program (`seam_built` false) never has a test mode, and with Bevel95's test
/// switch set (a shell left so by Setup's trials) it refuses rather than act on the real taskbar; a
/// trial build acts only in its test mode inside a scratch folder that `scratch_ok` accepted, and
/// otherwise refuses (it never acts on the real taskbar or the real records).
pub fn mode(seam_built: bool, test_switch: bool, scratch_ok: bool) -> Mode {
    match (seam_built, test_switch) {
        (false, false) => Mode::Real,
        (false, true) => Mode::Refuse,
        (true, true) if scratch_ok => Mode::StandIn,
        (true, _) => Mode::Refuse,
    }
}

/// Whether a trial build's test mode may run: the scratch folder (the test switch's value) is a
/// whole absolute path; the per-user folder (`local`, LOCALAPPDATA) and the program's own folder
/// both lie inside it; and it neither holds the real local application data folder (`real_local`,
/// as Windows knows it) nor lies inside the real `Bevel95` folder there. Unknown is refused.
#[cfg_attr(not(feature = "test-seam"), allow(dead_code))]
pub fn scratch_ok(scratch: &Path, local: &Path, exe_dir: Option<&Path>, real_local: Option<&Path>) -> bool {
    let (Some(exe_dir), Some(real_local)) = (exe_dir, real_local) else { return false };
    if [scratch, local, exe_dir, real_local].iter().any(|p| !plain(p)) {
        return false;
    }
    inside(local, scratch) && inside(exe_dir, scratch) && !inside(real_local, scratch) && !inside(scratch, &real_local.join("Bevel95"))
}

#[cfg_attr(not(feature = "test-seam"), allow(dead_code))]
/// An absolute path without `.` or `..` parts.
fn plain(p: &Path) -> bool {
    p.is_absolute() && p.components().all(|c| !matches!(c, Component::CurDir | Component::ParentDir))
}

#[cfg_attr(not(feature = "test-seam"), allow(dead_code))]
/// Whether `p` is `folder` or lies inside it (by names, case aside).
fn inside(p: &Path, folder: &Path) -> bool {
    let parts = |p: &Path| p.components().map(|c| c.as_os_str().to_string_lossy().to_lowercase()).collect::<Vec<_>>();
    let (p, folder) = (parts(p), parts(folder));
    p.len() >= folder.len() && p[..folder.len()] == folder[..]
}

/// Whether the person is told after the bounded restore here (`None`: it did not finish in time,
/// a hung window of Explorer's or of a bar that did not end: the taskbar is not known to be back).
pub fn tell_after(outcome: Option<Outcome>) -> bool {
    outcome.is_none_or(tell_person)
}

/// What comes first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Ask Bevel95's running bar (any copy's) to give the taskbar back and end, the way
    /// `bevel95.exe --restore` asks it (WM_CLOSE to the window of `BAR_CLASS`); wait a short,
    /// bounded time; never end a process.
    AskBarToEnd,
    /// Run `bevel95.exe --restore` beside this program and wait for it, bounded.
    RunProgram,
}

/// The steps before anything is decided about the record.
pub fn opening(bar_running: bool, program_there: bool) -> Vec<Step> {
    let mut steps = Vec::new();
    if bar_running {
        steps.push(Step::AskBarToEnd);
    }
    if program_there {
        steps.push(Step::RunProgram);
    }
    steps
}

/// What came of `bevel95.exe --restore`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Program {
    /// No bevel95.exe beside this program (an antivirus may have removed it).
    Missing,
    /// It is there but Windows would not start it.
    CouldNotStart,
    /// It ended with this exit code.
    Ended(u32),
    /// It did not end within the time allowed (it goes on; it is never ended by force).
    TimedOut,
}

/// After the program's step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Then {
    /// `bevel95.exe --restore` did the whole work: nothing more, no window.
    Done,
    /// Do the minimal restore here.
    RestoreHere,
}

/// Whether the program's work is enough: it ended with 0 and no record of Bevel95's is left (a
/// record still there means its restore kept it: the setting is not back).
pub fn after_program(program: Program, records_left: bool) -> Then {
    match program {
        Program::Ended(0) if !records_left => Then::Done,
        _ => Then::RestoreHere,
    }
}

/// Whether the person is told, after the restore here, that Windows' taskbar could not be brought
/// back: when Explorer's taskbar is not there, its windows are not visible, or the record had to be
/// kept (the setting could not be put back). Not for an auto-hide found on with no record: by the
/// bar's rule that is the person's own setting, left as it is, and the taskbar does show (it slides
/// in at the screen's edge).
pub fn tell_person(outcome: Outcome) -> bool {
    matches!(outcome, Outcome::NotSeen(Why::ExplorerNotRunning | Why::WindowsNotVisible | Why::RecordKept(_)))
}

// ---- The watch mode (2026-12-08): `restore-taskbar.exe --watch <bar pid> <bar window> <copy>` ----
//
// Started by the bar at its start (through its launcher). At its start it checks that the window it
// was given is the bar's (`window_is_the_bars`), then signals the bar (the handshake). It waits for
// the bar's process to end, looking at the bar's window every `WINDOW_LOOK` (`Watching`: the window
// gone and the process still there after `WINDOW_GRACE` is a restore now, then it goes on waiting),
// and decides, by the rules the watchdog inside bevel95.exe followed until then:
//
// | the bar's process ended with   | a bar holds the place now | then                                  |
// |--------------------------------|---------------------------|---------------------------------------|
// | `GAVE_BACK` (an ordinary end that gave the taskbar back) | - | nothing                       |
// | anything else, or gone before it could be opened | yes     | stay up to 30 s (`stay_while_held`): free again and the taskbar not back: restore; else nothing |
// | anything else, or gone before it could be opened | no      | restore here (below)                  |
// | (it could not be opened while it runs: other rights) | -   | nothing (it cannot be watched)        |
//
// "Restore here" in the watch mode: the bar's strip given back (ABM_REMOVE with its window, checked
// at the start to be the bar's), then the same restore as the person's start (the record put back and
// read back under the record's lock, Windows' taskbar windows shown, "TaskbarCreated" broadcast, the
// person's own mouse pointers reloaded by Windows when the session's mark says the look's pointers
// may still be on (since 2026-12-08; `restore::give_back_pointers`), looked at), at most one attempt at a time, each bounded by `RESTORE_WAIT`. When Explorer's taskbar
// is not there or does not take the setting (`needs_explorer`), it looks again every half second until
// `EXPLORER_WAIT` has passed by the clock, stops as soon as a bar holds the place, and restores once
// the taskbar is back (`wait_for_explorer`). No window ever, on failure neither; no process is
// started; the exit code tells what came of it (`watch_exit`).

use bevel_core::taskbar_record::{Kept, Restored};

/// How the watched bar's process ended, as the watcher saw it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ended {
    /// It ended with this exit code.
    Code(u32),
    /// It had ended before the watcher could open it (no such process), or its exit code could not
    /// be read.
    Gone,
    /// It could not be opened although it may run (Windows refused the right to wait on it).
    CannotWatch,
}

/// What the watcher does once the bar's process has ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Watched {
    /// Nothing: the bar gave Windows' taskbar back itself.
    GaveBack,
    /// Nothing: a bar holds the place again (a Restart's or update's new bar, or one the person
    /// started): its record and Windows' taskbar are its own.
    NewBar,
    /// Nothing: it could not be watched.
    CannotWatch,
    /// Restore here.
    Restore,
}

/// The table above. `new_bar` is asked only when the bar did not give the taskbar back.
pub fn after_end(ended: Ended, new_bar: impl FnOnce() -> bool) -> Watched {
    match ended {
        Ended::CannotWatch => Watched::CannotWatch,
        Ended::Code(bevel_core::taskbar_watch::GAVE_BACK) => Watched::GaveBack,
        Ended::Code(_) | Ended::Gone => {
            if new_bar() {
                Watched::NewBar
            } else {
                Watched::Restore
            }
        }
    }
}

/// Whether a restore found Explorer's taskbar missing, not taking the setting, or not answering in
/// time (a busy Explorer at the bar's exit: a review of round 2 of the repairs after an outside review
/// of 2026-12-12): then the watcher waits for it and tries again (`wait_for_explorer`).
pub fn needs_explorer(restored: Option<Restored>) -> bool {
    matches!(restored, None | Some(Restored::Kept { why: Kept::NoTaskbar | Kept::NotTaken | Kept::NoAnswer, .. }))
}

/// How long the watcher keeps looking for Windows' taskbar, BY THE CLOCK, from the first restore's
/// start (the review of 2026-12-08, 5: a count of looks, each with a restore of up to 10 s, could add
/// up to far more): about two minutes and ten seconds in all, a look every half second.
pub const EXPLORER_WAIT: Duration = Duration::from_secs(130);
pub const EXPLORER_LOOK: Duration = Duration::from_millis(500);

use std::time::Duration;

/// How often the watcher looks at the bar's window while it waits for the process (the review of
/// 2026-12-08, 1: the watchdog looked every 100 ms; a slower pace is enough, no busy loop).
pub const WINDOW_LOOK: Duration = Duration::from_millis(750);
/// How long the bar's window may be gone while its process still runs before the watcher restores:
/// an ordinary exit ends its process within milliseconds of its window.
pub const WINDOW_GRACE: Duration = Duration::from_secs(2);

/// The watcher's look at the bar while its process runs (the review of 2026-12-08, 1): the window
/// gone and the process still there after `WINDOW_GRACE` (a bar whose own restore kept the record,
/// then a file job or a box keeps its process) is a restore now, once; then the watcher goes on
/// waiting for the process and decides once more at its end (a second restore finds nothing).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Watching {
    gone_at: Option<Duration>,
    restored_early: bool,
}

impl Watching {
    /// At time `now` (since the watch began), the bar's window there or not: whether to restore now.
    pub fn look(&mut self, now: Duration, window_there: bool) -> bool {
        if window_there || self.restored_early {
            return false;
        }
        let gone_at = *self.gone_at.get_or_insert(now);
        if now.saturating_sub(gone_at) >= WINDOW_GRACE {
            self.restored_early = true;
            return true;
        }
        false
    }

    /// Whether the early restore was made.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn restored_early(&self) -> bool {
        self.restored_early
    }
}

/// How long the watcher stays when a bar held the place (the review of 2026-12-08, 2): about 30 s,
/// a look every second.
pub const NEW_BAR_STAY: Duration = Duration::from_secs(30);
pub const NEW_BAR_LOOK: Duration = Duration::from_secs(1);

/// What came of staying after "a bar holds the place".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stayed {
    /// Still held at the end: the new bar's own.
    StillHeld,
    /// The place came free and Windows' taskbar is back (the record gone, its windows shown): nothing.
    FreedAndBack,
    /// The place came free and Windows' taskbar is not back: restore.
    FreedNotBack,
}

/// The stay (`NEW_BAR_STAY` by the clock `now`): every look, a place free again is decided by
/// whether Windows' taskbar is back (`back`); the place still held at the end: `StillHeld`. A new
/// bar that failed or was killed before it hid or restored anything no longer leaves the old bar's
/// state with nobody restoring.
pub fn stay_while_held(
    mut now: impl FnMut() -> Duration,
    mut held: impl FnMut() -> bool,
    mut back: impl FnMut() -> bool,
    mut pause: impl FnMut(),
) -> Stayed {
    let start = now();
    loop {
        if !held() {
            return if back() { Stayed::FreedAndBack } else { Stayed::FreedNotBack };
        }
        if now().saturating_sub(start) >= NEW_BAR_STAY {
            return Stayed::StillHeld;
        }
        pause();
    }
}

/// What came of the wait for Windows' taskbar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Waited {
    /// A bar holds the place again: it takes the record over as it is.
    NewBar,
    /// The taskbar came back and the restore did this.
    Back(Restored),
    /// Not back within the limit, or back but never taking the setting: the record stays for the
    /// next start or restore.
    NotBack,
}

/// The wait for Windows' taskbar (the watchdog's rule): every look, it stops when a bar holds the
/// place, else restores once the taskbar is there (`restore`: `None` when it did not finish in time
/// or one still runs), tried again on the next look while the restore still finds it missing or not
/// taking it; it stops when the clock `now` passes `deadline` (the review of 2026-12-08, 5: by time,
/// not by a count of looks).
pub fn wait_for_explorer(
    deadline: Duration,
    mut now: impl FnMut() -> Duration,
    mut bar_running: impl FnMut() -> bool,
    mut taskbar_there: impl FnMut() -> bool,
    mut restore: impl FnMut() -> Option<Restored>,
    mut pause: impl FnMut(),
) -> Waited {
    while now() < deadline {
        if bar_running() {
            return Waited::NewBar;
        }
        if taskbar_there() {
            let restored = restore();
            if !needs_explorer(restored) {
                return restored.map_or(Waited::NotBack, Waited::Back);
            }
        }
        pause();
    }
    Waited::NotBack
}

/// The exit codes (nothing is shown; the trials read them). 2: an argument other than the watch
/// form: nothing done (never the person's mode). 8: `--watch` with what it does not understand.
pub const WATCH_GAVE_BACK: i32 = 0;
pub const UNKNOWN_ARGUMENTS: i32 = 2;
pub const WATCH_NEW_BAR: i32 = 4;
pub const WATCH_CANNOT: i32 = 5;
pub const WATCH_RESTORED: i32 = 6;
pub const WATCH_NOT_BACK: i32 = 7;
pub const WATCH_BAD_ARGUMENTS: i32 = 8;

/// The check at the watcher's start (the review of 2026-12-08, 6): the window it was given is there,
/// belongs to the pid it was given and is of the bar's class; else it cannot watch (and does not
/// signal: the bar then knows).
pub fn window_is_the_bars(window_pid: Option<u32>, class: &str, bar_pid: u32, bar_class: &str) -> bool {
    window_pid == Some(bar_pid) && class == bar_class
}

/// The exit code of a watch: what was decided, and for a restore whether Windows' taskbar was seen
/// back (`back`: the restore's outcome would not have told the person, `tell_after` false).
pub fn watch_exit(watched: Watched, back: bool) -> i32 {
    match watched {
        Watched::GaveBack => WATCH_GAVE_BACK,
        Watched::NewBar => WATCH_NEW_BAR,
        Watched::CannotWatch => WATCH_CANNOT,
        Watched::Restore if back => WATCH_RESTORED,
        Watched::Restore => WATCH_NOT_BACK,
    }
}

/// The one message box's words. PROVISIONAL.
pub const COULD_NOT: &str = "Windows' taskbar could not be brought back automatically. Restart Windows Explorer or sign \
                             out and in again; if the taskbar still hides itself, switch off 'Automatically hide the \
                             taskbar' in Settings > Personalization > Taskbar.";

#[cfg(test)]
mod tests {
    use super::*;
    use bevel_core::taskbar_record::{self as record, AUTOHIDE, Kept, Restored, STATE_FILE, Taskbar, places_for, restore_with};
    use bevel_core::taskbar_report::{self as report, Known, LOOKS, Setting, View, look_with};
    use std::cell::Cell;
    use std::fs;
    use std::path::PathBuf;

    #[test]
    fn a_released_program_never_has_a_test_mode_and_a_trial_build_never_a_real_one() {
        assert_eq!(mode(false, false, false), Mode::Real);
        assert_eq!(mode(false, false, true), Mode::Real);
        assert_eq!(mode(false, true, false), Mode::Refuse, "the released program with the test switch set");
        assert_eq!(mode(false, true, true), Mode::Refuse, "a scratch folder never makes the released program pretend");
        assert_eq!(mode(true, true, true), Mode::StandIn);
        assert_eq!(mode(true, true, false), Mode::Refuse, "a trial build outside a scratch folder");
        assert_eq!(mode(true, false, false), Mode::Refuse, "a trial build without the test switch");
        assert_eq!(mode(true, false, true), Mode::Refuse);
        assert_eq!(REFUSED, 3);
    }

    #[test]
    fn the_scratch_folder_must_hold_both_places_and_none_of_the_real_ones() {
        let p = |s: &str| PathBuf::from(s);
        let real = p(r"C:\Users\x\AppData\Local");
        let case = p(r"D:\work\probes\restore-taskbar\h1");
        let local = case.join("local");
        let copy = case.join("copy");
        assert!(scratch_ok(&case, &local, Some(&copy), Some(&real)));
        // Case and an ending backslash aside.
        assert!(scratch_ok(&p(r"d:\WORK\probes\restore-taskbar\h1\"), &local, Some(&copy), Some(&real)));
        // Under the real local folder but outside its Bevel95 (the temporary folder): allowed.
        let temp = real.join("Temp").join("rt");
        assert!(scratch_ok(&temp, &temp.join("local"), Some(&temp.join("copy")), Some(&real)));
        // The per-user folder or the program outside the scratch folder.
        assert!(!scratch_ok(&case, &real, Some(&copy), Some(&real)), "the real LOCALAPPDATA");
        assert!(!scratch_ok(&case, &local, Some(&real.join("Bevel95")), Some(&real)), "the installed copy's own folder");
        assert!(!scratch_ok(&case, &local, Some(&p(r"D:\Downloads\Bevel95")), Some(&real)), "a portable copy elsewhere");
        assert!(!scratch_ok(&case, &local, None, Some(&real)));
        // A scratch folder that holds the real folder, or lies in the real Bevel95 folder.
        assert!(!scratch_ok(&p(r"C:\"), &local, Some(&copy), Some(&real)));
        assert!(!scratch_ok(&p(r"C:\Users\x"), &p(r"C:\Users\x\s\local"), Some(&p(r"C:\Users\x\s\copy")), Some(&real)));
        let inner = real.join("Bevel95").join("t");
        assert!(!scratch_ok(&inner, &inner.join("local"), Some(&inner.join("copy")), Some(&real)));
        assert!(!scratch_ok(&real.join("Bevel95"), &real.join("Bevel95").join("l"), Some(&real.join("Bevel95")), Some(&real)));
        // Not whole paths, `..` parts, or the real folder unknown: refused.
        assert!(!scratch_ok(&p(r"h1"), &p(r"h1\local"), Some(&p(r"h1\copy")), Some(&real)));
        assert!(!scratch_ok(&case, &case.join(r"..\..\..\..\..\C\Users\x\AppData\Local"), Some(&copy), Some(&real)));
        assert!(!scratch_ok(&case, &local, Some(&copy), None));
        // A name that only begins like the scratch folder is not inside it.
        assert!(!scratch_ok(&case, &p(r"D:\work\probes\restore-taskbar\h1-other\local"), Some(&copy), Some(&real)));
    }

    #[test]
    fn a_restore_that_does_not_finish_in_time_is_told() {
        assert!(tell_after(None));
        assert!(!tell_after(Some(Outcome::RestoredAndSeen)));
        assert!(tell_after(Some(Outcome::NotSeen(Why::ExplorerNotRunning))));
    }

    #[test]
    fn the_opening_steps() {
        assert_eq!(opening(true, true), [Step::AskBarToEnd, Step::RunProgram]);
        assert_eq!(opening(false, true), [Step::RunProgram]);
        assert_eq!(opening(true, false), [Step::AskBarToEnd]);
        assert_eq!(opening(false, false), []);
    }

    #[test]
    fn the_program_is_enough_only_when_it_ended_well_and_left_no_record() {
        assert_eq!(after_program(Program::Ended(0), false), Then::Done);
        assert_eq!(after_program(Program::Ended(0), true), Then::RestoreHere, "its restore kept the record");
        for other in [Program::Ended(1), Program::Ended(101), Program::CouldNotStart, Program::TimedOut, Program::Missing] {
            for left in [false, true] {
                assert_eq!(after_program(other, left), Then::RestoreHere, "{other:?} {left}");
            }
        }
    }

    #[test]
    fn the_person_is_told_only_when_the_taskbar_is_not_back() {
        for quiet in [
            Outcome::RestoredAndSeen,
            Outcome::RestoredOwnAutoHide,
            Outcome::NothingToRestore,
            Outcome::NotSeen(Why::AutoHideWithoutRecord),
        ] {
            assert!(!tell_person(quiet), "{quiet:?}");
        }
        for told in [
            Outcome::NotSeen(Why::ExplorerNotRunning),
            Outcome::NotSeen(Why::WindowsNotVisible),
            Outcome::NotSeen(Why::RecordKept(Setting::KeptNoTaskbar)),
            Outcome::NotSeen(Why::RecordKept(Setting::KeptInTheWay)),
            Outcome::NotSeen(Why::RecordKept(Setting::KeptNotTaken)),
            Outcome::NotSeen(Why::RecordKept(Setting::KeptNoAnswer)),
        ] {
            assert!(tell_person(told), "{told:?}");
        }
        assert!(COULD_NOT.starts_with("Windows' taskbar could not be brought back automatically.") && COULD_NOT.contains("'Automatically hide the taskbar'"));
    }

    /// A taskbar for the restore here (the seam): there or not, in the way or not, taking a change
    /// or not, its windows shown or not.
    struct Fake {
        present: bool,
        in_the_way: bool,
        takes: bool,
        shows: bool,
        state: Cell<u32>,
    }

    impl Fake {
        fn new(state: u32) -> Fake {
            Fake { present: true, in_the_way: false, takes: true, shows: true, state: Cell::new(state) }
        }
    }

    impl Taskbar for Fake {
        fn present(&self) -> bool {
            self.present
        }
        fn stand_in_in_the_way(&self) -> bool {
            self.in_the_way
        }
        fn state(&self) -> u32 {
            self.state.get()
        }
        fn set_state(&self, value: u32) {
            if self.takes && !self.in_the_way {
                self.state.set(value);
            }
        }
        fn first_answers(&self) -> bool {
            true
        }
    }

    impl View for Fake {
        fn explorer(&self) -> bool {
            self.present
        }
        fn visible(&self) -> bool {
            self.shows
        }
        fn autohide(&self) -> Option<bool> {
            Some(self.state.get() & AUTOHIDE != 0)
        }
    }

    /// A scratch per-user folder and a copy's folder beside it.
    fn scratch(name: &str) -> (PathBuf, PathBuf, PathBuf) {
        let base = std::env::temp_dir().join(format!("bevel95-restore-taskbar-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let (installed, copy) = (base.join("Bevel95"), base.join("copy"));
        fs::create_dir_all(&installed).unwrap();
        fs::create_dir_all(&copy).unwrap();
        (base, installed, copy)
    }

    /// The restore here, as main.rs does it: the record put back through the seam, then looked at.
    fn here(taskbar: &Fake, installed: &std::path::Path, copy: &std::path::Path, known: Known) -> (Restored, Outcome) {
        let places = places_for(Some(copy), installed, false);
        let restored = restore_with(taskbar, &places, &|_| {});
        let setting = record::setting_of(restored);
        (restored, report::outcome(setting, look_with(taskbar, setting, known, LOOKS), known))
    }

    /// Every row of the restore here: the record's content and auto-hide's state now, Explorer there
    /// or not, the windows shown or not; what is put back, whether the record goes, and whether the
    /// person is told.
    #[test]
    fn the_restore_here_for_every_record_and_state() {
        let (base, installed, copy) = scratch("rows");
        let record = installed.join(STATE_FILE);
        let none = Known::default();
        // The record says auto-hide was off; Bevel95 left it on: put back, the record gone, no box.
        fs::write(&record, "0\n").unwrap();
        let t = Fake::new(AUTOHIDE);
        assert_eq!(here(&t, &installed, &copy, none), (Restored::PutBack, Outcome::RestoredAndSeen));
        assert_eq!(t.state.get(), 0);
        assert!(!record.exists());
        // The person's own auto-hide was on (the record says so): put back as on, no box.
        fs::write(&record, format!("{AUTOHIDE}\n")).unwrap();
        let t = Fake::new(AUTOHIDE);
        assert_eq!(here(&t, &installed, &copy, none), (Restored::PutBack, Outcome::RestoredAndSeen));
        assert_eq!(t.state.get(), AUTOHIDE);
        // A record that cannot be understood: auto-hide off, the other bits kept, the record gone.
        fs::write(&record, "").unwrap();
        let t = Fake::new(AUTOHIDE | 2);
        assert_eq!(here(&t, &installed, &copy, none).0, Restored::PutBack);
        assert_eq!(t.state.get(), 2);
        assert!(!record.exists());
        // No record, auto-hide off: nothing changed, the windows shown, no box.
        let t = Fake::new(0);
        assert_eq!(here(&t, &installed, &copy, none), (Restored::Nothing, Outcome::NothingToRestore));
        // No record, auto-hide on: left as it is (the person's own), no box; with the note that it is
        // theirs, "restored and seen".
        let t = Fake::new(AUTOHIDE);
        let (restored, outcome) = here(&t, &installed, &copy, none);
        assert_eq!((restored, outcome), (Restored::Nothing, Outcome::NotSeen(Why::AutoHideWithoutRecord)));
        assert_eq!(t.state.get(), AUTOHIDE, "never switched off without a record");
        assert!(!tell_person(outcome));
        assert_eq!(here(&t, &installed, &copy, Known { own_autohide: true }).1, Outcome::RestoredOwnAutoHide);
        // An old record in the copy's own folder (an older portable copy's) counts and goes too.
        fs::write(copy.join(STATE_FILE), "0\n").unwrap();
        let t = Fake::new(AUTOHIDE);
        assert_eq!(here(&t, &installed, &copy, none).0, Restored::PutBack);
        assert!(!copy.join(STATE_FILE).exists());
        // Explorer not there: the record kept, the person told.
        fs::write(&record, "0\n").unwrap();
        let t = Fake { present: false, shows: false, ..Fake::new(AUTOHIDE) };
        let (restored, outcome) = here(&t, &installed, &copy, none);
        assert_eq!(restored, Restored::Kept { why: Kept::NoTaskbar, autohide: false });
        assert_eq!(outcome, Outcome::NotSeen(Why::ExplorerNotRunning));
        assert!(tell_person(outcome) && record.exists());
        // A bar still in the way (it did not end): only asked, the record kept, told.
        let t = Fake { in_the_way: true, ..Fake::new(AUTOHIDE) };
        let (restored, outcome) = here(&t, &installed, &copy, none);
        assert_eq!(restored, Restored::Kept { why: Kept::StandIn, autohide: false });
        assert!(tell_person(outcome) && record.exists());
        // A taskbar that does not take the setting: kept, told.
        let t = Fake { takes: false, ..Fake::new(AUTOHIDE) };
        let (restored, outcome) = here(&t, &installed, &copy, none);
        assert_eq!(restored, Restored::Kept { why: Kept::NotTaken, autohide: false });
        assert!(tell_person(outcome) && record.exists());
        // Put back, but the windows do not show: told.
        let t = Fake { shows: false, ..Fake::new(AUTOHIDE) };
        let (restored, outcome) = here(&t, &installed, &copy, none);
        assert_eq!((restored, outcome), (Restored::PutBack, Outcome::NotSeen(Why::WindowsNotVisible)));
        assert!(tell_person(outcome));
        fs::remove_dir_all(base).unwrap();
    }

    // ---- The watch mode ----

    #[test]
    fn the_watchers_decision_for_every_end() {
        use bevel_core::taskbar_watch::GAVE_BACK;
        let never = || -> bool { panic!("not asked") };
        // An ordinary end that gave the taskbar back: nothing, and no other question.
        assert_eq!(after_end(Ended::Code(GAVE_BACK), never), Watched::GaveBack);
        // Cannot be watched (other rights): nothing.
        assert_eq!(after_end(Ended::CannotWatch, never), Watched::CannotWatch);
        // Killed (1), crashed, a stuck panic's 0, an ordinary end whose restore kept the record (0),
        // gone before it could be opened: a new bar holding the place wins, else restore.
        for ended in [Ended::Code(0), Ended::Code(1), Ended::Code(101), Ended::Code(0xC000_0409), Ended::Code(95), Ended::Gone] {
            assert_eq!(after_end(ended, || true), Watched::NewBar, "{ended:?}");
            assert_eq!(after_end(ended, || false), Watched::Restore, "{ended:?}");
        }
        // The exit codes tell each row apart; REFUSED (3) stays the test switch's.
        assert_eq!(watch_exit(Watched::GaveBack, false), WATCH_GAVE_BACK);
        assert_eq!(watch_exit(Watched::NewBar, true), WATCH_NEW_BAR);
        assert_eq!(watch_exit(Watched::CannotWatch, true), WATCH_CANNOT);
        assert_eq!(watch_exit(Watched::Restore, true), WATCH_RESTORED);
        assert_eq!(watch_exit(Watched::Restore, false), WATCH_NOT_BACK);
        let all = [WATCH_GAVE_BACK, UNKNOWN_ARGUMENTS, REFUSED, WATCH_NEW_BAR, WATCH_CANNOT, WATCH_RESTORED, WATCH_NOT_BACK, WATCH_BAD_ARGUMENTS, 1];
        for (i, c) in all.iter().enumerate() {
            assert!(!all[..i].contains(c), "{c} twice");
        }
    }

    /// The watch mode's restore rows, through the seam (never the real taskbar): the record present
    /// and auto-hide to put back, the record absent, Explorer absent (then back within the wait, or
    /// never), a restore that fails (not taken), one that did not finish in time.
    #[test]
    fn the_watchers_restore_for_every_record_and_taskbar() {
        let (base, installed, copy) = scratch("watch");
        let record = installed.join(STATE_FILE);
        let none = Known::default();
        // A clock that moves only when the wait pauses (half a second a look) or a restore takes time.
        let clock = Cell::new(Duration::ZERO);
        let now = || clock.get();
        let tick = || clock.set(clock.get() + EXPLORER_LOOK);
        let deadline = EXPLORER_WAIT;
        // Record present, auto-hide left on by Bevel95: put back, the record gone, seen back.
        fs::write(&record, "0\n").unwrap();
        let t = Fake::new(AUTOHIDE);
        let (restored, outcome) = here(&t, &installed, &copy, none);
        assert_eq!(restored, Restored::PutBack);
        assert!(!needs_explorer(Some(restored)));
        assert_eq!(watch_exit(Watched::Restore, !tell_after(Some(outcome))), WATCH_RESTORED);
        assert!(!record.exists() && t.state.get() == 0);
        // Record absent (a bar that could not write it): nothing of the setting, the windows shown.
        let t = Fake::new(0);
        let (restored, outcome) = here(&t, &installed, &copy, none);
        assert_eq!((restored, outcome), (Restored::Nothing, Outcome::NothingToRestore));
        assert_eq!(watch_exit(Watched::Restore, !tell_after(Some(outcome))), WATCH_RESTORED);
        // Explorer absent: the record kept, then the wait: back after four looks, restored.
        fs::write(&record, "0\n").unwrap();
        let down = Fake { present: false, shows: false, ..Fake::new(AUTOHIDE) };
        let (restored, _) = here(&down, &installed, &copy, none);
        assert!(needs_explorer(Some(restored)) && record.exists());
        let up = Fake::new(AUTOHIDE);
        let pauses = Cell::new(0);
        let waited = wait_for_explorer(
            deadline,
            now,
            || false,
            || pauses.get() >= 4,
            || Some(restore_with(&up, &places_for(Some(&copy), &installed, false), &|_| {})),
            || {
                pauses.set(pauses.get() + 1);
                tick()
            },
        );
        assert_eq!(waited, Waited::Back(Restored::PutBack));
        assert!(!record.exists() && up.state.get() == 0);
        // Never back: 130 s by the clock (260 looks of half a second), then the record stays.
        fs::write(&record, "0\n").unwrap();
        clock.set(Duration::ZERO);
        let waited = wait_for_explorer(deadline, now, || false, || false, || panic!("never there"), tick);
        assert_eq!((waited, clock.get()), (Waited::NotBack, EXPLORER_WAIT));
        assert!(record.exists());
        // A new bar takes the place during the wait: stop at once, the record left to it.
        clock.set(Duration::ZERO);
        let waited = wait_for_explorer(deadline, now, || true, || true, || panic!("not restored"), || {});
        assert_eq!(waited, Waited::NewBar);
        // The restore fails (the taskbar there but never taking the setting): tried on every look,
        // then not back, the record kept.
        let stubborn = Fake { takes: false, ..Fake::new(AUTOHIDE) };
        let tries = Cell::new(0);
        clock.set(Duration::ZERO);
        let waited = wait_for_explorer(
            deadline,
            now,
            || false,
            || true,
            || {
                tries.set(tries.get() + 1);
                Some(restore_with(&stubborn, &places_for(Some(&copy), &installed, false), &|_| {}))
            },
            tick,
        );
        assert_eq!((waited, tries.get()), (Waited::NotBack, 260));
        assert!(record.exists());
        // THE TIME BOUND (the review of 2026-12-08, 5): restores that each hang 10 s (the whole of
        // `RESTORE_WAIT`) end the wait by the clock, not after 260 of them: 13 tries, 130 s.
        let tries = Cell::new(0);
        clock.set(Duration::ZERO);
        let waited = wait_for_explorer(
            deadline,
            now,
            || false,
            || true,
            || {
                tries.set(tries.get() + 1);
                clock.set(clock.get() + Duration::from_secs(10));
                None
            },
            || {},
        );
        assert_eq!((waited, tries.get()), (Waited::NotBack, 13));
        assert!(clock.get() <= EXPLORER_WAIT + Duration::from_secs(10));
        // A restore that did not finish in time (a hung window): looked at again, then not back.
        assert!(needs_explorer(None));
        clock.set(Duration::ZERO);
        let waited = wait_for_explorer(Duration::from_secs(1), now, || false, || true, || None, tick);
        assert_eq!(waited, Waited::NotBack);
        assert_eq!(watch_exit(Watched::Restore, !tell_after(None)), WATCH_NOT_BACK);
        // A stand-in in the way (a bar's notification area: its bar runs) is no case for the wait.
        assert!(!needs_explorer(Some(Restored::Kept { why: Kept::StandIn, autohide: false })));
        // A first window that did not answer in time (a busy Explorer at the bar's exit): waited for
        // and tried again, as a missing one.
        assert!(needs_explorer(Some(Restored::Kept { why: Kept::NoAnswer, autohide: false })));
        fs::remove_dir_all(base).unwrap();
    }

    /// The window gone while the process stays (the review of 2026-12-08, 1): a restore after the
    /// grace, once; a window that comes back in time (it never does, but a slow look) changes nothing.
    #[test]
    fn a_window_gone_while_the_process_stays_is_restored_after_the_grace() {
        let s = |ms: u64| Duration::from_millis(ms);
        let mut w = Watching::default();
        assert!(!w.look(s(0), true) && !w.look(s(750), true), "the window there");
        assert!(!w.look(s(1500), false), "gone: the grace begins");
        assert!(!w.look(s(2250), false), "within the grace (an ordinary exit ends in milliseconds)");
        assert!(w.look(s(3500), false), "2 s gone and the process still there: restore now");
        assert!(w.restored_early());
        assert!(!w.look(s(4250), false) && !w.look(s(60_000), false), "once only");
        let mut w = Watching::default();
        assert!(!w.look(s(0), false));
        assert!(!w.look(s(1000), true), "back again (a stale look): nothing");
        assert!(!w.restored_early());
        // The pace: slow, never a busy loop; the grace longer than one look.
        assert!(WINDOW_LOOK >= s(500) && WINDOW_LOOK <= s(1000) && WINDOW_GRACE >= WINDOW_LOOK);
    }

    /// "A bar holds the place" is not the end (the review of 2026-12-08, 2): free again with the
    /// taskbar not back: restore; free and back: nothing; held all along: nothing after 30 s.
    #[test]
    fn a_held_place_is_watched_for_a_while() {
        let clock = Cell::new(Duration::ZERO);
        let now = || clock.get();
        let pause = || clock.set(clock.get() + NEW_BAR_LOOK);
        assert_eq!(stay_while_held(now, || true, || panic!("not asked while held"), pause), Stayed::StillHeld);
        assert_eq!(clock.get(), NEW_BAR_STAY);
        clock.set(Duration::ZERO);
        assert_eq!(stay_while_held(now, || clock.get() < Duration::from_secs(5), || false, pause), Stayed::FreedNotBack);
        assert_eq!(clock.get(), Duration::from_secs(5), "seen within a look");
        clock.set(Duration::ZERO);
        assert_eq!(stay_while_held(now, || clock.get() < Duration::from_secs(3), || true, pause), Stayed::FreedAndBack);
        assert!(NEW_BAR_STAY >= Duration::from_secs(20) && NEW_BAR_STAY <= Duration::from_secs(40));
    }

    /// The window the watcher was given must be the bar's (the review of 2026-12-08, 6).
    #[test]
    fn the_window_given_must_be_the_bars() {
        assert!(window_is_the_bars(Some(42), "Bevel95Bar", 42, "Bevel95Bar"));
        assert!(!window_is_the_bars(Some(43), "Bevel95Bar", 42, "Bevel95Bar"), "another process's");
        assert!(!window_is_the_bars(Some(42), "Notepad", 42, "Bevel95Bar"), "another class");
        assert!(!window_is_the_bars(None, "", 42, "Bevel95Bar"), "no such window");
    }
}
