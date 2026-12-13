//! What a restore of Windows' taskbar found, in the log's words (2026-12-06, a person's report on
//! 0.1.13: the watchdog wrote "Windows taskbar restored" whatever had happened, and their taskbar
//! did not come back). After Windows' taskbar windows are asked to show, the Windows side looks
//! (`explorer::restore_checked`): is Explorer's taskbar there, are its windows visible, is it set to
//! hide itself; the line says what was found. Nothing private: Bevel95's own words and numbers.

/// What the restore itself did about the setting (`explorer::Restored`, without Windows types).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Setting {
    /// No record: Bevel95 had not changed the setting (or its record is gone).
    NoRecord,
    /// Put back as recorded and read back; the record is gone.
    PutBack,
    /// The record stays: Explorer's taskbar was not there.
    KeptNoTaskbar,
    /// The record stays: Bevel95's own notification area (or another program's taskbar) was in the
    /// way, so the setting was only asked for.
    KeptInTheWay,
    /// The record stays: Windows' taskbar did not take the setting.
    KeptNotTaken,
    /// The record stays: the first taskbar window did not answer in time, so nothing was asked.
    KeptNoAnswer,
}

/// What was seen after the windows were asked to show (the last of a few looks).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Looked {
    /// Explorer's own taskbar window is there.
    pub explorer: bool,
    /// Every one of Windows' taskbar windows is visible.
    pub visible: bool,
    /// Windows' taskbar is set to hide itself (auto-hide), when it could be read.
    pub autohide: Option<bool>,
}

/// The outcome, as the log names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Restored and seen: the setting put back as recorded, the windows visible.
    RestoredAndSeen,
    /// Restored and seen, and set to hide itself as it was before Bevel95: no record (an earlier
    /// restore put it back and removed it), but auto-hide is known to be the person's own setting
    /// (the review of 2026-12-06, S6: the watchdog wrote "not seen" and advice to untick it).
    RestoredOwnAutoHide,
    /// Nothing to restore: no record, the windows visible, not set to hide itself.
    NothingToRestore,
    /// Asked, but not seen as it should be, and why.
    NotSeen(Why),
}

/// Why a restore was not seen as it should be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// Explorer's taskbar is not there (Explorer not running, or restarting).
    ExplorerNotRunning,
    /// The windows were asked to show but are not visible.
    WindowsNotVisible,
    /// Set to hide itself, and Bevel95 holds no record of having switched that on: left as it is.
    AutoHideWithoutRecord,
    /// The record stays (`Setting::Kept...`).
    RecordKept(Setting),
}

/// What is known of the person's own setting besides the record.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Known {
    /// Auto-hide is the person's own setting: a start found it on with no record of Bevel95's
    /// (the per-user note `windows-taskbar-seen.txt`, removed again by a start that finds it off).
    pub own_autohide: bool,
}

/// Whether what was seen is as it should be (the looks stop then).
pub fn settled(setting: Setting, looked: Looked, known: Known) -> bool {
    matches!(outcome(setting, looked, known), Outcome::RestoredAndSeen | Outcome::RestoredOwnAutoHide | Outcome::NothingToRestore)
}

/// The outcome of a restore that did `setting` and then saw `looked`, with what is `known`.
pub fn outcome(setting: Setting, looked: Looked, known: Known) -> Outcome {
    if !looked.explorer {
        return Outcome::NotSeen(Why::ExplorerNotRunning);
    }
    match setting {
        Setting::KeptNoTaskbar | Setting::KeptInTheWay | Setting::KeptNotTaken | Setting::KeptNoAnswer => {
            return Outcome::NotSeen(Why::RecordKept(setting));
        }
        Setting::NoRecord | Setting::PutBack => {}
    }
    if !looked.visible {
        return Outcome::NotSeen(Why::WindowsNotVisible);
    }
    match setting {
        Setting::PutBack => Outcome::RestoredAndSeen,
        _ if looked.autohide == Some(true) && known.own_autohide => Outcome::RestoredOwnAutoHide,
        _ if looked.autohide == Some(true) => Outcome::NotSeen(Why::AutoHideWithoutRecord),
        _ => Outcome::NothingToRestore,
    }
}

/// How many times a restore looks at Windows' taskbar after asking its windows to show, and how
/// long apart: at most about a second (the show is posted, Explorer takes it in a moment).
pub const LOOKS: usize = 10;
pub const LOOK_PAUSE: std::time::Duration = std::time::Duration::from_millis(100);

/// What a check needs to see of Windows' taskbar: the seam the tests replace (the bar's
/// `explorer::Live`, restore-taskbar.exe's own).
pub trait View {
    /// Explorer's own taskbar window is there.
    fn explorer(&self) -> bool;
    /// Every one of Windows' taskbar windows is visible.
    fn visible(&self) -> bool;
    /// Set to hide itself, when that can be read from Explorer itself.
    fn autohide(&self) -> Option<bool>;
    fn pause(&self) {}
}

/// Looks at most `looks` times until what is seen is as it should be after a restore that did
/// `setting` (`settled`); the last look counts.
pub fn look_with(view: &dyn View, setting: Setting, known: Known, looks: usize) -> Looked {
    let mut last = Looked { explorer: false, visible: false, autohide: None };
    for i in 0..looks.max(1) {
        if i > 0 {
            view.pause();
        }
        let explorer = view.explorer();
        let visible = explorer && view.visible();
        last = Looked { explorer, visible, autohide: if visible { view.autohide() } else { None } };
        if settled(setting, last, known) {
            break;
        }
    }
    last
}

/// The words for the log.
pub fn words(o: Outcome) -> String {
    match o {
        Outcome::RestoredAndSeen => "restored and seen (its own setting put back and read back, its windows visible)".into(),
        Outcome::RestoredOwnAutoHide => "restored and seen (the taskbar hides itself, as before Bevel95)".into(),
        Outcome::NothingToRestore => "nothing to restore (no record of a change by Bevel95), and its windows are visible".into(),
        Outcome::NotSeen(why) => format!("asked to show, but not seen: {}", why_words(why)),
    }
}

fn why_words(why: Why) -> &'static str {
    match why {
        Why::ExplorerNotRunning => "Windows Explorer's taskbar is not there (Explorer is not running, or restarting); a restart of Windows Explorer in Task Manager brings it back",
        Why::WindowsNotVisible => "its windows are not visible; a restart of Windows Explorer in Task Manager brings them back",
        Why::AutoHideWithoutRecord => {
            "it is set to hide itself (auto-hide), and Bevel95 holds no record of having switched that on, so it is left as it is: it shows when the pointer touches the screen's edge. To show it always: Settings > Personalization > Taskbar > Taskbar behaviors, untick \"Automatically hide the taskbar\""
        }
        Why::RecordKept(Setting::KeptNoTaskbar) => "Windows Explorer's taskbar was not there, so its setting was not put back; the record stays for the next restore",
        Why::RecordKept(Setting::KeptInTheWay) => "a notification area was in the way, so its setting was only asked for; the record stays for the next restore",
        Why::RecordKept(Setting::KeptNoAnswer) => {
            "the taskbar window Windows asks first (Windows' taskbar, or a notification area in front of it) did not answer in time, so its setting was not asked for; the record stays for the next restore"
        }
        Why::RecordKept(_) => "Windows' taskbar did not take its setting; the record stays for the next restore",
    }
}

/// The watchdog's words for a bar whose window went before its process ended: what is true of
/// the process (the person's report: "still finishes a file job" was written on every ordinary
/// exit that took more than one look to end).
pub fn process_words(finishing_file_job: bool) -> &'static str {
    if finishing_file_job { "its process is finishing a copy or move of files and ends by itself" } else { "its process had not ended yet" }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SEEN: Looked = Looked { explorer: true, visible: true, autohide: Some(false) };

    fn outcome(setting: Setting, looked: Looked) -> Outcome {
        super::outcome(setting, looked, Known::default())
    }

    fn settled(setting: Setting, looked: Looked) -> bool {
        super::settled(setting, looked, Known::default())
    }

    /// S6: a person whose own setting is auto-hide gets no false alarm: an exit that leaves it on
    /// and the taskbar visible (sliding) is "restored and seen", with no advice to untick anything,
    /// and the looks stop at once. Without that knowledge the plain words stay.
    #[test]
    fn the_persons_own_auto_hide_is_no_alarm() {
        let own = Known { own_autohide: true };
        let sliding = Looked { autohide: Some(true), ..SEEN };
        assert_eq!(super::outcome(Setting::NoRecord, sliding, own), Outcome::RestoredOwnAutoHide);
        assert!(super::settled(Setting::NoRecord, sliding, own), "the one-second wait is skipped");
        let w = words(Outcome::RestoredOwnAutoHide);
        assert_eq!(w, "restored and seen (the taskbar hides itself, as before Bevel95)");
        assert!(!w.contains("untick") && !w.contains("not seen"));
        // Still a failure where one is: Explorer gone, windows hidden, a record kept.
        assert_eq!(super::outcome(Setting::NoRecord, Looked { visible: false, ..sliding }, own), Outcome::NotSeen(Why::WindowsNotVisible));
        assert_eq!(super::outcome(Setting::NoRecord, Looked { explorer: false, visible: false, autohide: None }, own), Outcome::NotSeen(Why::ExplorerNotRunning));
        assert_eq!(super::outcome(Setting::KeptNotTaken, sliding, own), Outcome::NotSeen(Why::RecordKept(Setting::KeptNotTaken)));
        // Auto-hide off: nothing to restore, known or not.
        assert_eq!(super::outcome(Setting::NoRecord, SEEN, own), Outcome::NothingToRestore);
        assert_eq!(outcome(Setting::NoRecord, sliding), Outcome::NotSeen(Why::AutoHideWithoutRecord));
    }

    /// Each outcome the log tells.
    #[test]
    fn each_outcome_has_its_words() {
        assert_eq!(outcome(Setting::PutBack, SEEN), Outcome::RestoredAndSeen);
        assert_eq!(outcome(Setting::PutBack, Looked { autohide: Some(true), ..SEEN }), Outcome::RestoredAndSeen, "the person's own auto-hide, put back");
        assert_eq!(outcome(Setting::NoRecord, SEEN), Outcome::NothingToRestore);
        assert_eq!(outcome(Setting::NoRecord, Looked { autohide: None, ..SEEN }), Outcome::NothingToRestore);
        assert_eq!(outcome(Setting::NoRecord, Looked { autohide: Some(true), ..SEEN }), Outcome::NotSeen(Why::AutoHideWithoutRecord));
        assert_eq!(outcome(Setting::NoRecord, Looked { explorer: false, visible: false, autohide: None }), Outcome::NotSeen(Why::ExplorerNotRunning));
        assert_eq!(outcome(Setting::PutBack, Looked { visible: false, ..SEEN }), Outcome::NotSeen(Why::WindowsNotVisible));
        assert_eq!(outcome(Setting::KeptNoTaskbar, Looked { explorer: false, ..SEEN }), Outcome::NotSeen(Why::ExplorerNotRunning));
        for kept in [Setting::KeptInTheWay, Setting::KeptNotTaken, Setting::KeptNoAnswer] {
            assert_eq!(outcome(kept, SEEN), Outcome::NotSeen(Why::RecordKept(kept)));
        }
        assert!(words(Outcome::NotSeen(Why::RecordKept(Setting::KeptNoAnswer))).contains("did not answer in time"));
        assert!(settled(Setting::PutBack, SEEN) && settled(Setting::NoRecord, SEEN));
        assert!(!settled(Setting::PutBack, Looked { visible: false, ..SEEN }));
        assert!(words(Outcome::RestoredAndSeen).starts_with("restored and seen"));
        assert!(words(Outcome::NothingToRestore).starts_with("nothing to restore"));
        let auto = words(Outcome::NotSeen(Why::AutoHideWithoutRecord));
        assert!(auto.starts_with("asked to show, but not seen: it is set to hide itself") && auto.contains("untick \"Automatically hide the taskbar\""), "{auto}");
        assert!(words(Outcome::NotSeen(Why::ExplorerNotRunning)).contains("Explorer is not running"));
        assert!(words(Outcome::NotSeen(Why::WindowsNotVisible)).contains("not visible"));
        assert!(!words(Outcome::RestoredAndSeen).contains("file job"));
        assert_eq!(process_words(false), "its process had not ended yet");
        assert!(process_words(true).contains("copy or move"));
    }
}
