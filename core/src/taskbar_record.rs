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
    /// The first "Shell_TrayWnd" (the one SHAppBarMessage sends to, without a time limit) answers
    /// a message within a short limit. A bar left alive by `--restore` for its file job may be hung,
    /// its stand-in with it: then no call that waits on that window is made, and the record stays
    /// for the next start. By default yes.
    fn first_answers(&self) -> bool {
        true
    }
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
    // the same (by the caller, posted), and the record stays for a later restore to settle.
    if !taskbar.first_answers() {
        log("restore: the first taskbar window (a bar's notification area that does not answer) was not asked; \
             the record of the auto-hide setting stays until a restore reaches Windows' taskbar itself");
        return Restored::Kept { why: Kept::StandIn, autohide: original.is_some_and(|o| o & AUTOHIDE != 0) };
    }
    // The original, or when it cannot be understood auto-hide off (Windows' default; the other
    // bits as they are). The taskbar is asked for its bits only then: at the session's end every
    // call through the stand-in may take two seconds (the review of 2026-12-03, C2).
    let wanted = wanted(original, || taskbar.state());
    let autohide = wanted & AUTOHIDE != 0;
    if taskbar.stand_in_in_the_way() {
        taskbar.set_state(wanted);
        log(&format!(
            "restore: asked for the Windows taskbar's original state ({wanted}) through Bevel95's own notification area; \
             the record stays until a restore reaches Windows' taskbar itself"
        ));
        return Restored::Kept { why: Kept::StandIn, autohide };
    }
    let took = (0..TRIES).any(|i| {
        if i > 0 {
            taskbar.pause();
        }
        taskbar.set_state(wanted);
        taskbar.state() & AUTOHIDE == wanted & AUTOHIDE
    });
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
}
