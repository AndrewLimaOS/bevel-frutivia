//! The record of Windows' taskbar's own auto-hide setting, and putting it back: the reading and
//! deciding shared by the bar (`platform/win/src/explorer.rs`: its exit, the watchdog, `--restore`,
//! Remove) and `restore-taskbar.exe` (`programs/taskbar-restore`, 2026-12-06: the way back that
//! needs no other file of Bevel95's). Moved here from explorer.rs without a change of behaviour;
//! the Windows calls stay with each program (the seam `Taskbar`).
//!
//! Bevel95 switches Windows' taskbar to auto-hide while its own bar runs (or the Windows taskbar
//! would keep its strip of the screen). Before it does, it writes the setting it found to
//! `%LOCALAPPDATA%\Bevel95\windows-taskbar-state.txt` (`STATE_FILE`, one number: ABM_GETSTATE's
//! bits), under one named lock for every Bevel95 process (`RECORD_LOCK`). Every way back puts the
//! setting back from that record, reads it back from Windows' taskbar, and only then removes the
//! record (`restore_with`). A record that cannot be understood means "auto-hide off" (Windows' own
//! default: what can never leave auto-hide on by Bevel95's doing). No record: Bevel95 did not
//! change the setting, and an auto-hide found on then is the person's own.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::state_text;

/// The record's file name, in the per-user folder `%LOCALAPPDATA%\Bevel95`.
pub const STATE_FILE: &str = "windows-taskbar-state.txt";

/// The per-user note that a start once found Windows' taskbar set to hide itself with no record of
/// Bevel95's: the person's own setting is auto-hide (the review of 2026-12-06, S6).
pub const SEEN_FILE: &str = "windows-taskbar-seen.txt";

/// The note a portable copy of 0.1.13 or before kept of the installed copy's record it had restored
/// from: the record's time and content, in the portable folder. No longer written, still read.
pub const USED_NOTE: &str = "windows-taskbar-used.txt";

/// The one named lock around the record in every Bevel95 process (the third safety review of
/// 2026-11-18, C2): the bar's hide and restore, the panic hook's, the watchdog's, `--restore`'s,
/// Remove's and restore-taskbar.exe's.
pub const RECORD_LOCK: &str = "Local\\Bevel95 taskbar record";
/// How long a hide or a restore waits for the lock: then a restore goes on without it, a hide does
/// nothing that time.
pub const RECORD_WAIT: Duration = Duration::from_secs(1);

/// The window class of Bevel95's bar, of every copy: a second process asks a running bar to give
/// the taskbar back and end by posting WM_CLOSE to the window of this class (`--restore`,
/// restore-taskbar.exe).
pub const BAR_CLASS: &str = "Bevel95Bar";

/// The bar's place: one bar of any copy at a time holds this named mutex while it runs (the bar's
/// `take_place`); the watcher reads it to tell that a new bar has taken over.
pub const PLACE_NAME: &str = "Local\\Bevel95.Bar";

/// A window property on Bevel95's own hidden "Shell_TrayWnd" (the notification area's stand-in):
/// every Bevel95 process uses it to tell that window from Windows' taskbar, which has the same class.
pub const STAND_IN_MARK: &str = "Bevel95.StandIn";

/// ABM_GETSTATE's auto-hide bit (`ABS_AUTOHIDE`).
pub const AUTOHIDE: u32 = 1;

/// How many times the setting is asked for and read back before a restore gives up.
pub const TRIES: usize = 3;

/// The first "Shell_TrayWnd" as Windows finds it (`FindWindowExW(null, null, "Shell_TrayWnd", null)`,
/// no window skipped): the window every SHAppBarMessage is sent to, without a time limit. It can be
/// Explorer's taskbar, a Bevel95 stand-in (this bar's own, or that of a hung bar left alive for its
/// file job), or another program's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum First {
    /// No such window: SHAppBarMessage finds nothing to wait on.
    Nothing,
    /// A window: one of Bevel95's stand-ins (`STAND_IN_MARK`) or not, and counted as hung by Windows
    /// (IsHungAppWindow: no message taken for 5 s) or not.
    Window { stand_in: bool, hung: bool },
}

/// How long the first "Shell_TrayWnd" is given to answer a WM_NULL (SendMessageTimeoutW with
/// SMTO_ABORTIFHUNG) before anything that waits on it is asked: `stand_in` for a Bevel95 stand-in,
/// `other` for Explorer's (or another program's) taskbar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Waits {
    pub stand_in: Duration,
    pub other: Duration,
}

/// Before a restore's or a hide's calls. A stand-in (a bar's own window, which answers at once while
/// its bar is well) gets a second. Explorer gets five: a merely slow Explorer (busy at an exit or a
/// sign-out) is asked as before; Windows itself counts a window that took no message for 5 s as not
/// responding (IsHungAppWindow, SMTO_ABORTIFHUNG), so a longer wait would gain nothing. Run out, the
/// setting is not asked and the record stays (`Kept::NoAnswer`): the bar's exit code then leaves the
/// restore to its watcher, which tries again for a while (`decide::needs_explorer`).
pub const RESTORE_WAITS: Waits = Waits { stand_in: Duration::from_secs(1), other: Duration::from_secs(5) };
/// Before a look at the setting (the outcome's check after a restore, the bar's look at its strip):
/// a look may be repeated, so each waits little.
pub const LOOK_WAITS: Waits = Waits { stand_in: Duration::from_millis(200), other: Duration::from_millis(200) };

/// Whether the first "Shell_TrayWnd" `first` answers now, so that a call which waits on it without a
/// limit may follow (a review of round 2 of the repairs after an outside review of 2026-12-12: the
/// probe had asked the first window that is NOT a stand-in, so a hung bar's stand-in, the very window
/// SHAppBarMessage talks to, was never asked). No window: yes, nothing to wait on. Counted as hung by
/// Windows: no, and nothing is sent. Otherwise `ask` sends WM_NULL with the wait for its kind and says
/// whether it was answered in time.
pub fn first_answers_by(first: First, waits: Waits, ask: impl FnOnce(Duration) -> bool) -> bool {
    match first {
        First::Nothing => true,
        First::Window { hung: true, .. } => false,
        First::Window { stand_in, hung: false } => ask(if stand_in { waits.stand_in } else { waits.other }),
    }
}

/// A place where a record can be.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    pub path: PathBuf,
    /// The per-user place (the one a hide writes); else an old place of a copy's own folder, only
    /// read until a restore removes it.
    pub shared: bool,
}

/// The places of one run's records (`places_for`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Places {
    /// The per-user place first, then an old place of the copy's own.
    pub list: Vec<Place>,
    /// Whether this run's data folder is known (only then is a record written: the bar's hide).
    pub known: bool,
    /// An older portable copy's note of the installed copy's record it used, if this copy has a
    /// folder of its own.
    pub note: Option<PathBuf>,
}

/// Where the records can be for a copy whose own folder is `own` (a portable copy's, or the folder
/// beside the program while the data folder is not known; `None` for the installed copy), with
/// `installed` the per-user folder `%LOCALAPPDATA%\Bevel95`: the per-user place first (written and
/// removed), then the copy's own old place when that is another folder (read and removed). The note
/// of a used record is read in the copy's own folder.
pub fn places_for(own: Option<&Path>, installed: &Path, known: bool) -> Places {
    let own = own.filter(|own| !same_folder(own, installed));
    let mut list = vec![Place { path: installed.join(STATE_FILE), shared: true }];
    if let Some(own) = own {
        list.push(Place { path: own.join(STATE_FILE), shared: false });
    }
    Places { list, known, note: own.map(|own| own.join(USED_NOTE)) }
}

/// Whether two folders are the same by their names (case aside, an ending backslash aside).
pub fn same_folder(a: &Path, b: &Path) -> bool {
    a.as_os_str().to_string_lossy().trim_end_matches('\\').eq_ignore_ascii_case(b.as_os_str().to_string_lossy().trim_end_matches('\\'))
}

/// What one record says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Record {
    /// The taskbar's state (ABM_GETSTATE) before Bevel95 changed it.
    Original(u32),
    /// A file is there but says nothing usable (empty or cut short by a power cut, unreadable):
    /// Bevel95 may have changed the setting, and the original is not known.
    NotUnderstood,
}

/// What a record's text says: one number, else not understood.
pub fn understand(text: &str) -> Record {
    text.trim().parse::<u32>().map_or(Record::NotUnderstood, Record::Original)
}

/// A record found at a place, with when it was written (the oldest is the true original).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub place: Place,
    pub record: Record,
    pub written: SystemTime,
    /// What the file holds, as the note of a used record keeps it (`used_note`).
    pub content: String,
}

/// The records at `places` (missing ones left out).
pub fn find(places: &[Place]) -> Vec<Found> {
    places
        .iter()
        .filter_map(|place| {
            let (record, content) = match state_text::read(&place.path) {
                state_text::Read::Missing => return None,
                state_text::Read::Text(text) => (understand(&text), text.trim().to_string()),
                state_text::Read::Unreadable(_) => (Record::NotUnderstood, "(unreadable)".to_string()),
            };
            let written = fs::metadata(&place.path).and_then(|m| m.modified()).unwrap_or(UNIX_EPOCH);
            Some(Found { place: place.clone(), record, written, content })
        })
        .collect()
}

/// The note's text for record `f`: when it was written (100-ns steps since 1970) and what it says.
pub fn used_note(f: &Found) -> String {
    let at = f.written.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos() / 100);
    format!("{at}\n{}\n", f.content)
}

/// The records that count: the per-user record that an older portable copy noted as restored from
/// already (the same time and content) no longer does for that copy. A record written later
/// (another time) counts again. A copy's own old record always counts.
pub fn counted(found: Vec<Found>, note: Option<&str>) -> Vec<Found> {
    found.into_iter().filter(|f| !f.place.shared || note.is_none_or(|n| n != used_note(f))).collect()
}

/// The records that count at `places` (`find`, then `counted` with the old note, if any).
pub fn find_counted(places: &Places) -> Vec<Found> {
    let note = places.note.as_deref().and_then(|p| state_text::read(p).text());
    counted(find(&places.list), note.as_deref())
}

/// The original state the records know: the oldest understood one.
pub fn known_original(found: &[Found]) -> Option<u32> {
    found
        .iter()
        .filter_map(|f| match f.record {
            Record::Original(v) => Some((f.written, v)),
            Record::NotUnderstood => None,
        })
        .min_by_key(|(written, _)| *written)
        .map(|(_, v)| v)
}

/// What a hide does about the setting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HidePlan {
    /// The original is recorded already: auto-hide may be switched on.
    Recorded,
    /// No record anywhere: record the current state first (in the per-user place).
    Record,
    /// Only records that cannot be understood: the original is not known, so the setting is
    /// left alone (the Windows taskbar then still reserves its strip).
    LeaveAlone,
}

pub fn hide_plan(found: &[Found]) -> HidePlan {
    if known_original(found).is_some() {
        HidePlan::Recorded
    } else if found.is_empty() {
        HidePlan::Record
    } else {
        HidePlan::LeaveAlone
    }
}

/// What a restore does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RestorePlan {
    /// No record: Bevel95 did not change the setting.
    Nothing,
    /// Put the setting back: to the recorded original, or, when only records that cannot be
    /// understood exist, to auto-hide off (Windows' own default: what cannot leave auto-hide on
    /// by Bevel95's doing); then remove every record that counted (the per-user one and an old one
    /// of the copy's own folder), whichever copy wrote it: a record is spent once the setting it
    /// names is back.
    Restore { original: Option<u32>, remove: Vec<PathBuf> },
}

pub fn restore_plan(found: &[Found]) -> RestorePlan {
    if found.is_empty() {
        return RestorePlan::Nothing;
    }
    let remove = found.iter().map(|f| f.place.path.clone()).collect();
    RestorePlan::Restore { original: known_original(found), remove }
}

/// The setting a restore asks for: the recorded `original`, or, when it cannot be understood,
/// auto-hide off with the other bits as they are `now`.
pub fn wanted(original: Option<u32>, now: impl FnOnce() -> u32) -> u32 {
    original.unwrap_or_else(|| now() & !AUTOHIDE)
}

/// What a restore needs of Windows' taskbar: the seam the tests replace (a person's own auto-hide
/// setting is never changed by a test).
pub trait Taskbar {
    /// Explorer's taskbar window is there.
    fn present(&self) -> bool;
    /// Bevel95's own stand-in is the first "Shell_TrayWnd", so SHAppBarMessage reaches it rather
    /// than Explorer: it passes the call on with a 2-second limit, and an answer through it cannot
    /// be trusted (it says 0 when Explorer did not answer in time).
    fn stand_in_in_the_way(&self) -> bool;
    /// The taskbar's state bits (ABM_GETSTATE).
    fn state(&self) -> u32;
    /// The state bits only when the answer is certainly Explorer's: None when it may be a message
    /// not taken (through a stand-in whose passing-on ran out of time it reads 0, which looks like
    /// "auto-hide off") or another program's taskbar answered. What is recorded as the person's own
    /// setting comes from here (an outside review of 2026-12-12, finding 20). By default `state`.
    fn state_known(&self) -> Option<u32> {
        Some(self.state())
    }
    /// Sets them (ABM_SETSTATE, the documented call).
    fn set_state(&self, state: u32);
    /// The first "Shell_TrayWnd" (the one SHAppBarMessage sends to, without a time limit), found as
    /// Windows finds it with no window skipped, answers now (`first_answers_by`). A bar left alive by
    /// `--restore` for its file job may be hung, its stand-in with it: then no call that waits on
    /// that window is made, and the record stays for a later restore. `restore_with` asks this right
    /// before EVERY `state`, `state_known` and `set_state`. No default: every taskbar says how it
    /// is proven (restore-taskbar.exe's had none, and so answered yes for any window).
    fn first_answers(&self) -> bool;
    /// A short wait before looking again.
    fn pause(&self) {}
}

/// Why a restore kept the record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kept {
    /// Explorer's taskbar was not found (Explorer down or restarting).
    NoTaskbar,
    /// Bevel95's own stand-in was in the way: the setting was asked for, but the record stays
    /// until a restore that reaches Explorer itself and sees it took.
    StandIn,
    /// Explorer's taskbar was told, but read back otherwise.
    NotTaken,
    /// The first "Shell_TrayWnd" (a hung bar's stand-in, or a hung or too slow Explorer) did not
    /// answer in time (`first_answers`): nothing was asked of it.
    NoAnswer,
}

/// What a restore did about the setting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Restored {
    /// No record: Bevel95 had not changed the setting.
    Nothing,
    /// The setting is as the record says (put back and read back, or it was already), and the
    /// records were retired.
    PutBack,
    /// The record stays, for the next restore. `autohide`: what the person's own setting is (for
    /// the words that say how to set it by hand).
    Kept { why: Kept, autohide: bool },
}

/// What a restore did, in the report's terms (`taskbar_report`).
pub fn setting_of(r: Restored) -> crate::taskbar_report::Setting {
    use crate::taskbar_report::Setting;
    match r {
        Restored::Nothing => Setting::NoRecord,
        Restored::PutBack => Setting::PutBack,
        Restored::Kept { why: Kept::NoTaskbar, .. } => Setting::KeptNoTaskbar,
        Restored::Kept { why: Kept::StandIn, .. } => Setting::KeptInTheWay,
        Restored::Kept { why: Kept::NotTaken, .. } => Setting::KeptNotTaken,
        Restored::Kept { why: Kept::NoAnswer, .. } => Setting::KeptNoAnswer,
    }
}

/// The record's decision carried out through the seam `taskbar` (the caller holds the lock): the
/// setting is put back and READ BACK, and the records are retired only once it took or was found
/// already right (the audit of 2026-12-02, findings 1 and 2: the record was removed even when the
/// call went nowhere). Through Bevel95's own stand-in the setting is asked for, but the record
/// stays. `log` gets Bevel95's own words of what happened. Never panics.
pub fn restore_with(taskbar: &dyn Taskbar, places: &Places, log: &dyn Fn(&str)) -> Restored {
    let RestorePlan::Restore { original, remove } = restore_plan(&find_counted(places)) else {
        return Restored::Nothing;
    };
    if !taskbar.present() {
        // Keep the records: whoever restores next (the watchdog's next look, `--restore` later,
        // the next start) can still use them.
        log("restore: the Windows taskbar window was not found; setting not restored yet");
        return Restored::Kept { why: Kept::NoTaskbar, autohide: original.is_some_and(|o| o & AUTOHIDE != 0) };
    }
    // A first "Shell_TrayWnd" that does not answer (a hung bar's stand-in): every SHAppBarMessage
    // would wait on it for ever, so nothing is asked of it; Windows' taskbar windows are shown all
    // the same (by the caller, posted), and the record stays for a later restore to settle. Asked
    // again right before EVERY call below that waits on that window (`answers`): the window
    // SHAppBarMessage reaches is always one just proven to answer.
    let answers = || taskbar.first_answers();
    let unanswered = |autohide: bool| {
        log("restore: the first taskbar window (a notification area or taskbar that does not answer) was not asked; \
             the record of the auto-hide setting stays until a restore reaches Windows' taskbar itself");
        Restored::Kept { why: Kept::NoAnswer, autohide }
    };
    if !answers() {
        return unanswered(original.is_some_and(|o| o & AUTOHIDE != 0));
    }
    // The original, or when it cannot be understood auto-hide off (Windows' default; the other
    // bits as they are). The taskbar is asked for its bits only then: at the session's end every
    // call through the stand-in may take two seconds (the review of 2026-12-03, C2).
    let wanted = wanted(original, || taskbar.state());
    let autohide = wanted & AUTOHIDE != 0;
    if taskbar.stand_in_in_the_way() {
        if !answers() {
            return unanswered(autohide);
        }
        taskbar.set_state(wanted);
        log(&format!(
            "restore: asked for the Windows taskbar's original state ({wanted}) through Bevel95's own notification area; \
             the record stays until a restore reaches Windows' taskbar itself"
        ));
        return Restored::Kept { why: Kept::StandIn, autohide };
    }
    let mut took = false;
    for i in 0..TRIES {
        if i > 0 {
            taskbar.pause();
        }
        if !answers() {
            return unanswered(autohide);
        }
        taskbar.set_state(wanted);
        if !answers() {
            return unanswered(autohide);
        }
        if taskbar.state() & AUTOHIDE == wanted & AUTOHIDE {
            took = true;
            break;
        }
    }
    if !took {
        log(&format!("restore: Windows' taskbar did not take its original state ({wanted}) after {TRIES} tries; the record stays"));
        return Restored::Kept { why: Kept::NotTaken, autohide };
    }
    match original {
        Some(original) => log(&format!("restored the Windows taskbar's original state ({original}), and read it back")),
        None => log("restore: the record of the Windows taskbar's original state could not be understood; its auto-hide \
                     setting is switched off (Windows' default), and the record is removed"),
    }
    // Every record that counted is spent now, the per-user one and an old one of the copy's own
    // folder alike, whichever copy wrote it (also while this run's data folder is not known: they
    // are Bevel95's own files by their name, the sixth safety review of 2026-11-18, B1).
    for path in remove {
        if let Err(e) = fs::remove_file(&path) && e.kind() != std::io::ErrorKind::NotFound {
            log(&format!("restore: could not remove the record ({e})"));
        }
    }
    Restored::PutBack
}

/// How long the bar's own ordinary exit (Exit, Restart, an update's or `--restore`'s close) waits for
/// a busy Explorer when its restore found the first taskbar window not answering (`Kept::NoAnswer`):
/// with no watcher (its start or handshake failed) or after the watcher's own time, auto-hide would
/// otherwise stay on until the next start (the fourth round of the repairs after the outside review
/// of 2026-12-12, 2). Looked at every `EXIT_LOOK`.
pub const EXIT_WAIT: Duration = Duration::from_secs(12);
pub const EXIT_LOOK: Duration = Duration::from_millis(250);

/// Whether the bar's exit waits for Explorer (`wait_at_exit`): only after a restore that kept the
/// record because the first taskbar window did not answer, and only at an ordinary exit: never at
/// the session's end (Windows allows a few seconds there) nor after a panic (the hook's rules).
pub fn waits_at_exit(restored: Restored, ordinary: bool) -> bool {
    ordinary && matches!(restored, Restored::Kept { why: Kept::NoAnswer, .. })
}

/// What one more restore at the exit came to (`wait_at_exit`'s `again`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Again {
    /// Done under the record's lock, with no bar holding the place.
    Done(Restored),
    /// A new bar holds the place (asked under the lock): the record is its own now.
    NewBar,
    /// The record's lock was not had in time (another restore or a new bar's hide runs): looked at
    /// again on the next look.
    Busy,
}

/// What the wait at the exit came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AtExit {
    /// One more restore ran and did this (no longer `Kept::NoAnswer`).
    Restored(Restored),
    /// A new bar took the place: nothing more (its `hide` took the record over as it is).
    NewBar,
    /// The first taskbar window did not answer within `EXIT_WAIT`: the record stays (the watcher,
    /// if any, `--restore` or the next start settles it).
    NotAnswered,
}

/// The wait: every `EXIT_LOOK` (`pause`) until `now` passes `EXIT_WAIT`, whether the first taskbar
/// window answers (`answers`: Windows' hung count at once, then a short WM_NULL); when it does, the
/// restore once more (`again`), which acts only under the record's lock and only while no bar holds
/// the place. A restore that still met no answer, or the lock not had, is looked at again.
pub fn wait_at_exit(
    mut now: impl FnMut() -> Duration,
    mut answers: impl FnMut() -> bool,
    mut again: impl FnMut() -> Again,
    mut pause: impl FnMut(),
) -> AtExit {
    while now() < EXIT_WAIT {
        if answers() {
            match again() {
                Again::Done(Restored::Kept { why: Kept::NoAnswer, .. }) | Again::Busy => {}
                Again::Done(restored) => return AtExit::Restored(restored),
                Again::NewBar => return AtExit::NewBar,
            }
        }
        pause();
    }
    AtExit::NotAnswered
}

/// The give-back's order wherever Bevel95 lets go of Windows' taskbar for good (the bar's end, the
/// could-not-start box, the panic hook on the bar's own thread): Windows' taskbar windows shown
/// FIRST (`show`: posted calls, nothing waits), Bevel95's stand-in stopped (`stop`, so the calls
/// below reach Explorer), the strip asked back (`remove`, which waits on the first taskbar window
/// without a limit) only right after that window answered (`answers`; else `skipped`: the appbar
/// goes with the bar's window), then the setting put back (`restore`, which proves the window
/// before each call itself). One function for every path, so the order is tested by behaviour
/// (the fifth round of the repairs after the outside review of 2026-12-12 replaced checks of the
/// source text by `the_give_back_shows_first_and_asks_only_an_answering_taskbar`).
pub fn give_back<R>(
    show: impl FnOnce(),
    stop: impl FnOnce(),
    answers: impl FnOnce() -> bool,
    remove: impl FnOnce(),
    skipped: impl FnOnce(),
    restore: impl FnOnce() -> R,
) -> R {
    show();
    stop();
    if answers() {
        remove();
    } else {
        skipped();
    }
    restore()
}

/// What the bar still owes Windows' taskbar while it runs (an outside review of 2026-12-12, fifth
/// round, item 4): an appbar call skipped because the first taskbar window did not answer (`strip`:
/// the strip given back while switched to Windows' taskbar, or the reservation while Bevel95's bar
/// is in charge), and, while switched, the person's own auto-hide setting a restore could not put
/// back for want of an answer (`setting`). `looks`: how many looks found something owed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Owed {
    pub strip: bool,
    pub setting: bool,
    pub looks: u32,
}

/// How many looks in a row (one every 2 s on the bar's tick) are made at once; after that one in
/// every `OWED_LATER` (30 s): a restore that finds no taskbar logs a line each time.
pub const OWED_SOON: u32 = 30;
pub const OWED_LATER: u32 = 15;

impl Owed {
    pub fn any(&self) -> bool {
        self.strip || self.setting
    }

    /// Whether this look is made (`OWED_SOON`, then every `OWED_LATER`-th).
    pub fn due(&self) -> bool {
        self.looks < OWED_SOON || self.looks.is_multiple_of(OWED_LATER)
    }
}

/// Whether a restore that did `restored` leaves the setting owed: only when the taskbar did not
/// answer or was not there (a restart): a restore that reached it and was refused, or went through
/// a stand-in, is the record's to settle at the bar's end, as before.
pub fn setting_owed(restored: Restored) -> bool {
    matches!(restored, Restored::Kept { why: Kept::NoAnswer | Kept::NoTaskbar, .. })
}

/// One look on the bar's tick at what is owed (`owed`), with `ours` whether Bevel95's bar is in
/// charge: nothing unless something is owed, the look is due, and the first taskbar window answers
/// now (`answers`, the quick probe, asked right before each step). In charge: the strip asked for
/// again (`place`, true when every call went out); the setting is the hide's then, never owed.
/// Switched: the strip given back (`remove`, true when it went out), then the setting put back
/// (`restore`). Windows' taskbar is already shown on that path (posted, by the switch); nothing here
/// waits longer than the probe before a call.
pub fn settle(
    mut owed: Owed,
    ours: bool,
    mut answers: impl FnMut() -> bool,
    place: impl FnOnce() -> bool,
    remove: impl FnOnce() -> bool,
    restore: impl FnOnce() -> Restored,
) -> Owed {
    if ours {
        owed.setting = false;
    }
    if !owed.any() {
        return Owed::default();
    }
    let due = owed.due();
    owed.looks = owed.looks.saturating_add(1);
    if !due || !answers() {
        return owed;
    }
    // Proven just now; after the strip's call, proven again before the restore.
    let mut proven = true;
    if owed.strip {
        owed.strip = !(if ours { place() } else { remove() });
        proven = false;
    }
    if owed.setting && (proven || answers()) {
        owed.setting = setting_owed(restore());
    }
    if !owed.any() {
        return Owed::default();
    }
    owed
}

/// The bar's reservation asked for afresh with Bevel95's notification-area stand-in DOWN, so that it
/// goes to Explorer itself (2026-12-10: asked through the stand-in after an ABM_REMOVE, Explorer kept
/// the whole screen as the work area, and corrections through the stand-in changed nothing): the
/// stand-in stopped (`stop`), the bar registered (`register`), the strip placed (`place`, its answer
/// returned), the stand-in started again (`start`, which asks the programs for their icons again).
/// Leaving the 3.1 look and the tick's settling of an owed reservation (`settle`'s `place`, the sixth
/// round of the repairs after the outside review of 2026-12-12, item 1) both go this way.
pub fn reserve_with_stand_in_down<R>(stop: impl FnOnce(), register: impl FnOnce(), place: impl FnOnce() -> R, start: impl FnOnce()) -> R {
    stop();
    register();
    let placed = place();
    start();
    placed
}

/// A taskbar that takes every change, starting from the state it is given (Setup's test mode,
/// restore-taskbar.exe's test mode, and the tests): Windows' own is never touched.
#[derive(Default)]
pub struct Pretend(pub std::cell::Cell<u32>);

impl Taskbar for Pretend {
    fn present(&self) -> bool {
        true
    }
    fn stand_in_in_the_way(&self) -> bool {
        false
    }
    fn state(&self) -> u32 {
        self.0.get()
    }
    fn set_state(&self, value: u32) {
        self.0.set(value);
    }
    /// No window of Windows': nothing to wait on.
    fn first_answers(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The record's text: one number, anything else not understood (the bar's and
    /// restore-taskbar.exe's one reading).
    #[test]
    fn a_record_is_one_number() {
        assert_eq!(understand("0\n"), Record::Original(0));
        assert_eq!(understand(" 3 \r\n"), Record::Original(3));
        for bad in ["", "\n", "2x", "-1", "one"] {
            assert_eq!(understand(bad), Record::NotUnderstood, "{bad:?}");
        }
        assert_eq!(wanted(Some(1), || unreachable!()), 1);
        assert_eq!(wanted(None, || AUTOHIDE | 2), 2, "not understood: auto-hide off, the rest as it is");
    }

    /// The places: the per-user one first; a copy's own folder only when it is another folder.
    #[test]
    fn the_per_user_place_comes_first() {
        let installed = Path::new("C:\\P\\AppData\\Local\\Bevel95");
        let p = places_for(Some(Path::new("c:\\p\\appdata\\local\\bevel95\\")), installed, true);
        assert_eq!((p.list.len(), p.note.clone()), (1, None), "the installed copy: one place");
        let p = places_for(Some(Path::new("D:\\Tools\\Bevel95")), installed, false);
        assert_eq!(p.list[0], Place { path: installed.join(STATE_FILE), shared: true });
        assert_eq!(p.list[1], Place { path: Path::new("D:\\Tools\\Bevel95").join(STATE_FILE), shared: false });
        assert_eq!(p.note, Some(Path::new("D:\\Tools\\Bevel95").join(USED_NOTE)));
        assert!(!p.known);
    }

    /// A review of round 2 of the repairs after an outside review of 2026-12-12: the rule for the
    /// first "Shell_TrayWnd" (no window skipped). None: nothing asked, yes. Hung by Windows' count:
    /// no, nothing sent (a stand-in or not). Otherwise asked, with the wait of its kind.
    #[test]
    fn the_first_window_is_asked_with_the_wait_of_its_kind_and_a_hung_one_never() {
        let waits = Waits { stand_in: Duration::from_millis(100), other: Duration::from_millis(900) };
        let never = |_: Duration| -> bool { panic!("nothing is sent") };
        assert!(first_answers_by(First::Nothing, waits, never));
        for stand_in in [false, true] {
            assert!(!first_answers_by(First::Window { stand_in, hung: true }, waits, never), "hung: not asked");
        }
        let asked = std::cell::Cell::new(None);
        let ask = |answer: bool| {
            let asked = &asked;
            move |d: Duration| {
                asked.set(Some(d));
                answer
            }
        };
        assert!(first_answers_by(First::Window { stand_in: true, hung: false }, waits, ask(true)));
        assert_eq!(asked.get(), Some(waits.stand_in));
        assert!(!first_answers_by(First::Window { stand_in: false, hung: false }, waits, ask(false)));
        assert_eq!(asked.get(), Some(waits.other));
        assert!(LOOK_WAITS.stand_in <= RESTORE_WAITS.stand_in && LOOK_WAITS.other <= RESTORE_WAITS.other);
        // A slow Explorer at an exit is waited for as long as Windows waits before it calls a window
        // not responding (5 s), a stand-in a second.
        assert_eq!((RESTORE_WAITS.stand_in, RESTORE_WAITS.other), (Duration::from_secs(1), Duration::from_secs(5)));
    }

    /// A taskbar that counts its proofs: every call that waits on the first window must come right
    /// after a `first_answers` that said yes (the review of round 2), and `answers_for` says how many
    /// proofs say yes before the window stops answering.
    struct Proving {
        answers_for: usize,
        proofs: std::cell::Cell<usize>,
        proven: std::cell::Cell<bool>,
        in_the_way: bool,
        takes: bool,
        state: std::cell::Cell<u32>,
        calls: std::cell::Cell<usize>,
    }

    impl Proving {
        fn new(state: u32, answers_for: usize) -> Proving {
            Proving {
                answers_for,
                proofs: 0.into(),
                proven: false.into(),
                in_the_way: false,
                takes: true,
                state: state.into(),
                calls: 0.into(),
            }
        }
        fn spend(&self) {
            assert!(self.proven.replace(false), "a call that waits on the first window without a proof right before it");
            self.calls.set(self.calls.get() + 1);
        }
    }

    impl Taskbar for Proving {
        fn present(&self) -> bool {
            true
        }
        fn stand_in_in_the_way(&self) -> bool {
            self.in_the_way
        }
        fn state(&self) -> u32 {
            self.spend();
            self.state.get()
        }
        fn set_state(&self, value: u32) {
            self.spend();
            if self.takes && !self.in_the_way {
                self.state.set(value);
            }
        }
        fn first_answers(&self) -> bool {
            self.proofs.set(self.proofs.get() + 1);
            let yes = self.proofs.get() <= self.answers_for;
            self.proven.set(yes);
            yes
        }
    }

    /// Every SHAppBarMessage of a restore comes right after a proof that the first window answers;
    /// a window that stops answering midway is asked nothing more, and the record stays.
    #[test]
    fn every_call_of_a_restore_comes_right_after_a_proof() {
        let dir = std::env::temp_dir().join(format!("bevel95-core-record-proof-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let places = places_for(None, &dir, true);
        let record = dir.join(STATE_FILE);
        // Answers throughout: put back and read back, each call proven.
        fs::write(&record, "0\n").unwrap();
        let t = Proving::new(AUTOHIDE, usize::MAX);
        assert_eq!(restore_with(&t, &places, &|_| {}), Restored::PutBack);
        assert_eq!((t.state.get(), t.calls.get()), (0, 2), "one set, one read back");
        assert!(!record.exists());
        // A record not understood asks the bits first: proven too.
        fs::write(&record, "x\n").unwrap();
        let t = Proving::new(AUTOHIDE | 2, usize::MAX);
        assert_eq!(restore_with(&t, &places, &|_| {}), Restored::PutBack);
        assert_eq!(t.state.get(), 2);
        // Stops answering after each number of proofs: never a call without one, the record kept.
        // (Seven proofs in all when it is never taken: the first, then a set and a read three times.)
        for n in 0..8 {
            fs::write(&record, "0\n").unwrap();
            let t = Proving { takes: false, ..Proving::new(AUTOHIDE, n) };
            let r = restore_with(&t, &places, &|_| {});
            assert_eq!(r, Restored::Kept { why: if n >= 7 { Kept::NotTaken } else { Kept::NoAnswer }, autohide: false }, "{n}");
            assert!(record.exists(), "{n}");
        }
        // Through a stand-in: the one call proven.
        let t = Proving { in_the_way: true, ..Proving::new(AUTOHIDE, usize::MAX) };
        assert_eq!(restore_with(&t, &places, &|_| {}), Restored::Kept { why: Kept::StandIn, autohide: false });
        assert_eq!(t.calls.get(), 1);
        let t = Proving { in_the_way: true, ..Proving::new(AUTOHIDE, 1) };
        assert_eq!(restore_with(&t, &places, &|_| {}), Restored::Kept { why: Kept::NoAnswer, autohide: false });
        assert_eq!(t.calls.get(), 0, "it stopped answering: nothing asked");
        // A record kept for want of an answer is told as such, and the bar's exit code leaves the
        // restore to its watcher (which tries again: `decide::needs_explorer`).
        let kept = Restored::Kept { why: Kept::NoAnswer, autohide: false };
        assert_eq!(setting_of(kept), crate::taskbar_report::Setting::KeptNoAnswer);
        assert_eq!(crate::taskbar_watch::exit_code_after(kept), 0);
        fs::remove_dir_all(dir).unwrap();
    }

    /// The bar's own exit and a busy Explorer (the fourth round of the repairs after the outside
    /// review of 2026-12-12, 2): only `Kept::NoAnswer` at an ordinary exit waits; the wait looks
    /// every 250 ms for at most 12 s by the clock, restores once more as soon as the first window
    /// answers, stops for a new bar, looks again when the lock was busy or the answer went again.
    #[test]
    fn the_exit_waits_for_a_busy_explorer_and_restores_once_it_answers() {
        let no_answer = Restored::Kept { why: Kept::NoAnswer, autohide: false };
        assert!(waits_at_exit(no_answer, true));
        assert!(!waits_at_exit(no_answer, false), "the session's end or a panic: never");
        for other in [
            Restored::Nothing,
            Restored::PutBack,
            Restored::Kept { why: Kept::NoTaskbar, autohide: false },
            Restored::Kept { why: Kept::StandIn, autohide: true },
            Restored::Kept { why: Kept::NotTaken, autohide: false },
        ] {
            assert!(!waits_at_exit(other, true), "{other:?}");
        }
        assert_eq!((EXIT_WAIT, EXIT_LOOK), (Duration::from_secs(12), Duration::from_millis(250)));
        let clock = std::cell::Cell::new(Duration::ZERO);
        let now = || clock.get();
        let pause = || clock.set(clock.get() + EXIT_LOOK);
        // Explorer answers after 3 s: restored then, once.
        let agains = std::cell::Cell::new(0);
        let got = wait_at_exit(now, || clock.get() >= Duration::from_secs(3), || {
            agains.set(agains.get() + 1);
            Again::Done(Restored::PutBack)
        }, pause);
        assert_eq!((got, agains.get(), clock.get()), (AtExit::Restored(Restored::PutBack), 1, Duration::from_secs(3)));
        // Never answers: 12 s by the clock (48 looks), nothing restored, the record kept.
        clock.set(Duration::ZERO);
        let got = wait_at_exit(now, || false, || panic!("not asked of a taskbar that does not answer"), pause);
        assert_eq!((got, clock.get()), (AtExit::NotAnswered, EXIT_WAIT));
        // A new bar took the place: stop at once.
        clock.set(Duration::ZERO);
        assert_eq!(wait_at_exit(now, || true, || Again::NewBar, || panic!("no look after a new bar")), AtExit::NewBar);
        // The lock busy, then the answer gone again inside the restore, then done.
        clock.set(Duration::ZERO);
        let seq = std::cell::RefCell::new(vec![Again::Done(Restored::PutBack), Again::Done(no_answer), Again::Busy]);
        let got = wait_at_exit(now, || true, || seq.borrow_mut().pop().unwrap(), pause);
        assert_eq!((got, clock.get()), (AtExit::Restored(Restored::PutBack), EXIT_LOOK * 2));
        // Explorer gone meanwhile (its window missing): that restore's answer ends the wait; the
        // watcher waits for a missing Explorer.
        clock.set(Duration::ZERO);
        let gone = Restored::Kept { why: Kept::NoTaskbar, autohide: false };
        assert_eq!(wait_at_exit(now, || true, || Again::Done(gone), pause), AtExit::Restored(gone));
        // Each look is quick: the answer's probe waits 200 ms at most (`LOOK_WAITS`).
        assert!(LOOK_WAITS.other < EXIT_LOOK && LOOK_WAITS.stand_in < EXIT_LOOK);
    }

    /// The give-back's order (`give_back`, used by the bar's end, the could-not-start box and the
    /// panic hook on the bar's thread): shown first, the stand-in stopped, the strip asked back only
    /// right after a proof that answered, the setting last; a taskbar that does not answer is never
    /// asked for the strip, and the setting is still put back (the restore proves its own calls).
    #[test]
    fn the_give_back_shows_first_and_asks_only_an_answering_taskbar() {
        use std::cell::RefCell;
        for answers in [true, false] {
            let steps = RefCell::new(Vec::new());
            let step = |s: &'static str| steps.borrow_mut().push(s);
            let restored = give_back(
                || step("show"),
                || step("stop"),
                || {
                    step("probe");
                    answers
                },
                || step("remove"),
                || step("skipped"),
                || {
                    step("restore");
                    Restored::PutBack
                },
            );
            assert_eq!(restored, Restored::PutBack);
            let want: &[&str] = if answers { &["show", "stop", "probe", "remove", "restore"] } else { &["show", "stop", "probe", "skipped", "restore"] };
            assert_eq!(steps.take(), want, "answers: {answers}");
        }
    }

    /// The sixth round's item 1: an owed reservation settled while the bar is in charge goes to
    /// Explorer itself, as leaving 3.1 does: the stand-in down around the register and the placing,
    /// up again after; the placing's answer is the settling's.
    #[test]
    fn an_owed_reservation_is_asked_with_the_stand_in_down() {
        use std::cell::RefCell;
        let steps = RefCell::new(Vec::new());
        let step = |s: &'static str| steps.borrow_mut().push(s);
        let owed = Owed { strip: true, setting: false, looks: 0 };
        let after = settle(
            owed,
            true,
            || true,
            || {
                reserve_with_stand_in_down(
                    || step("stand-in down"),
                    || step("register"),
                    || {
                        step("place");
                        true
                    },
                    || step("stand-in up"),
                )
            },
            || panic!("nothing given back while in charge"),
            || panic!("no restore while in charge"),
        );
        assert_eq!(after, Owed::default());
        assert_eq!(*steps.borrow(), ["stand-in down", "register", "place", "stand-in up"]);
        // A placing that is still owed (its calls not answered) stays owed, the stand-in up again all the same.
        steps.borrow_mut().clear();
        let after = settle(owed, true, || true, || reserve_with_stand_in_down(|| step("down"), || step("register"), || false, || step("up")), || true, || {
            Restored::PutBack
        });
        assert!(after.strip);
        assert_eq!(*steps.borrow(), ["down", "register", "up"]);
    }

    /// The fifth round's item 4: what the switch to Windows' taskbar left owed (the strip not given
    /// back, the setting not put back, both for want of an answer) is settled on the tick, one look
    /// every 2 s, only when the first taskbar window answers, the strip before the setting, and
    /// never lost: a restore that still meets no answer leaves the setting owed, the next look tries
    /// again; after `OWED_SOON` looks only every `OWED_LATER`-th. In charge, only the strip.
    #[test]
    fn what_the_switch_left_owed_is_settled_once_the_taskbar_answers() {
        use std::cell::RefCell;
        let no_answer = Restored::Kept { why: Kept::NoAnswer, autohide: false };
        let both = Owed { strip: true, setting: true, looks: 0 };
        assert!(setting_owed(no_answer) && setting_owed(Restored::Kept { why: Kept::NoTaskbar, autohide: true }));
        assert!(!setting_owed(Restored::PutBack) && !setting_owed(Restored::Nothing));
        assert!(!setting_owed(Restored::Kept { why: Kept::StandIn, autohide: false }), "the bar's end settles that one");
        let calls = RefCell::new(Vec::new());
        let look = |owed: Owed, ours: bool, answers: bool, removed: bool, restored: Restored| {
            settle(
                owed,
                ours,
                || {
                    calls.borrow_mut().push("probe");
                    answers
                },
                || {
                    calls.borrow_mut().push("place");
                    removed
                },
                || {
                    calls.borrow_mut().push("remove");
                    removed
                },
                || {
                    calls.borrow_mut().push("restore");
                    restored
                },
            )
        };
        // Explorer does not answer: nothing but the probe, everything still owed.
        let after = look(both, false, false, true, Restored::PutBack);
        assert_eq!((after.strip, after.setting, after.looks), (true, true, 1));
        assert_eq!(calls.take(), ["probe"]);
        // It answers, but the restore meets no answer inside: the strip settled, the setting still owed.
        let after = look(after, false, true, true, no_answer);
        assert_eq!((after.strip, after.setting), (false, true));
        assert_eq!(calls.take(), ["probe", "remove", "probe", "restore"], "the strip first, each after a probe");
        // The next look puts it back: nothing owed any more, the count afresh.
        assert_eq!(look(after, false, true, true, Restored::PutBack), Owed::default());
        assert_eq!(calls.take(), ["probe", "restore"]);
        // The strip's call skipped again (no answer inside it): still owed.
        assert!(look(Owed { strip: true, setting: false, looks: 0 }, false, true, false, Restored::PutBack).strip);
        calls.take();
        // In charge: the reservation asked for again; a setting is never owed then.
        assert_eq!(look(both, true, true, true, no_answer), Owed::default());
        assert_eq!(calls.take(), ["probe", "place"]);
        // Nothing owed: nothing asked at all.
        assert_eq!(look(Owed::default(), false, true, true, Restored::PutBack), Owed::default());
        assert!(calls.take().is_empty());
        // Many looks: at once at first, then one in every OWED_LATER.
        let mut owed = Owed { strip: false, setting: true, looks: 0 };
        let mut restores = 0;
        for _ in 0..OWED_SOON + 3 * OWED_LATER {
            owed = look(owed, false, true, true, no_answer);
            restores += calls.take().iter().filter(|c| **c == "restore").count() as u32;
        }
        assert!(owed.setting, "never given up: still owed");
        assert_eq!(restores, OWED_SOON + 3, "then one in every OWED_LATER looks");
    }
}
