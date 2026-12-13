//! Starting an item with Windows' "runas" or "runasuser" verb (GitHub issue 51; the rules are
//! `bevel_core::elevate`'s): Ctrl+Shift while starting, and the item menus' "Run as administrator"
//! and "Run as different user". Windows shows its OWN prompt (its elevation prompt, its
//! administrator sign-in box on a standard account, its box asking for another account): nothing
//! here sees or handles a password. A prompt the person cancels is not an error: no message.
//!
//! Every start goes through one place, `start_with`, the seam a live test sees instead of Windows:
//! with `BEVEL95_TEST_ELEVATION` set, a portable copy only writes what it would start, and with
//! which verb, into its own `elevation-test.txt` and starts nothing (`test_record`). An installed
//! copy never takes it.
//!
//! The log names no file and no program (the log's rule): only the verb and the item's kind.

use std::path::{Path, PathBuf};
use std::ptr::null;
use std::time::Duration;

use bevel_core::elevate::{self, Ended, Runs, Verb};
use windows_sys::Win32::Foundation::{GetLastError, HWND};
use windows_sys::Win32::UI::Shell::{SEE_MASK_NOASYNC, SHELLEXECUTEINFOW, ShellExecuteExW};
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

use crate::log::log;
use crate::util::wide;

/// How long a menu about to open waits for a shortcut's target (`runs_within`); a local shortcut
/// answers in a few milliseconds, one on a place that does not answer is not offered the entry.
pub const MENU_PATIENCE: Duration = Duration::from_millis(400);

/// What `path` is for the verbs, a shortcut read on this thread (only what it names: nothing is
/// resolved). COM must be usable here; never on a window's thread (`runs_within`).
pub fn runs_now(path: &str) -> Runs {
    if elevate::is_program_file(path) {
        return Runs::Program;
    }
    if !bevel_core::folder::shortcut::is_shortcut(path) {
        return Runs::Other;
    }
    let target = match crate::shortcut::link_target(path) {
        Some(crate::shortcut::Link::Path { path, folder: false }) => Some(path),
        _ => None,
    };
    elevate::runs(path, target.as_deref())
}

/// `runs_now`, a shortcut read on a thread of its own and waited for at most `patience` (a menu
/// about to open asks it on its window's thread): a shortcut that takes longer counts as
/// `Runs::Other` (no entry offered); its reading thread ends by itself later.
pub fn runs_within(path: &str, patience: Duration) -> Runs {
    if elevate::is_program_file(path) {
        return Runs::Program;
    }
    if !bevel_core::folder::shortcut::is_shortcut(path) {
        return Runs::Other;
    }
    let (tx, rx) = std::sync::mpsc::channel();
    let link = path.to_string();
    let spawned = crate::worker::spawn("elevate shortcut reading", move || {
        // An empty drive fails the reading instead of bringing up Windows' "no disk" box.
        // SAFETY: a plain setting of this thread; the old mode is not needed.
        unsafe {
            windows_sys::Win32::System::Diagnostics::Debug::SetThreadErrorMode(
                windows_sys::Win32::System::Diagnostics::Debug::SEM_FAILCRITICALERRORS,
                std::ptr::null_mut(),
            )
        };
        crate::com::init();
        let _ = tx.send(runs_now(&link));
    });
    if let Err(e) = spawned {
        log(&format!("elevate: could not start reading a shortcut: {e}"));
        return Runs::Other;
    }
    rx.recv_timeout(patience).unwrap_or_else(|_| {
        log("elevate: a shortcut's target did not answer in time; Run as administrator is not offered on it");
        Runs::Other
    })
}

/// Starts `target` with `asked` when it can be started that way (`elevate::verb_for`: a program
/// file or a shortcut to one; another user only for a program file), in its own folder as Explorer
/// starts it; `None` when it cannot (or `asked` is the default command): nothing was started and the
/// caller starts it its usual way. Reads a shortcut and waits for Windows: never on a window's
/// thread; COM is made usable here.
pub fn try_start(target: &str, asked: Verb, owner: HWND) -> Option<Ended> {
    if asked == Verb::Default {
        return None;
    }
    crate::com::init();
    let runs = runs_now(target);
    let verb = elevate::verb_for(asked, runs);
    if verb == Verb::Default {
        log(&format!("elevate: {} cannot be started {}", crate::log::target_kind(Path::new(target)), words(asked)));
        return None;
    }
    let dir = crate::shell::own_folder_of(target);
    // One of a portable copy's own programs is told where its data is, as every start tells it.
    let flag = crate::log::flag_for(Path::new(target));
    Some(start_with(target, flag, dir.as_deref(), verb, owner))
}

/// `try_start` on a thread of its own; when it starts nothing, `otherwise` runs on that thread (the
/// caller's usual way of starting the item, which must be fit for any thread).
pub fn start_or(target: String, asked: Verb, owner: usize, otherwise: impl FnOnce() + Send + 'static) {
    let spawned = crate::worker::spawn("elevated start", move || {
        if try_start(&target, asked, owner as HWND).is_none() {
            otherwise();
        }
    });
    if let Err(e) = spawned {
        log(&format!("elevate: could not start a thread for a start: {e}"));
    }
}

/// What a start asks for by the keys held as its message came (Ctrl+Shift: as administrator), read
/// on the thread whose input started it (a click, Enter, a double-click).
pub fn asked_by_keys() -> Verb {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL, VK_SHIFT};
    // SAFETY: plain queries of this thread's keyboard state.
    let (ctrl, shift) = unsafe { (GetKeyState(i32::from(VK_CONTROL)) < 0, GetKeyState(i32::from(VK_SHIFT)) < 0) };
    elevate::asked(ctrl, shift)
}

/// Whether Shift is held now (a menu opening: today's Windows then adds its extended entries, Run
/// as different user among them).
pub fn shift_held_now() -> bool {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_SHIFT};
    // SAFETY: a plain query of the keyboard.
    unsafe { GetAsyncKeyState(i32::from(VK_SHIFT)) < 0 }
}

/// The menu's offer for the selected items `targets` (their paths; anything but one file offers
/// nothing): Shift read now, a shortcut read within `MENU_PATIENCE`.
pub fn offer_for(targets: &[(String, bevel_core::desktop::ItemKind)]) -> bevel_core::elevate::Offer {
    match targets {
        [(path, bevel_core::desktop::ItemKind::File)] => {
            elevate::offer(1, runs_within(path, MENU_PATIENCE), shift_held_now())
        }
        _ => bevel_core::elevate::Offer::default(),
    }
}

/// The verb's words for the log.
fn words(verb: Verb) -> &'static str {
    match verb {
        Verb::Admin => "as administrator",
        Verb::OtherUser => "as a different user",
        Verb::Default => "as usual",
    }
}

/// The one place a start with a verb goes through: ShellExecuteEx with the verb's word, `file` with
/// `params` in `dir` (none: the person's profile stays the working folder), owned by `owner` so
/// Windows' prompt comes in front of it. Waits until Windows has started it or the person has
/// answered the prompt (SEE_MASK_NOASYNC): call it off every window's thread.
pub fn start_with(file: &str, params: Option<&str>, dir: Option<&Path>, verb: Verb, owner: HWND) -> Ended {
    if let Some(record) = test_record() {
        let line = format!("{}\t{file}\t{}\n", verb.word().unwrap_or("open"), params.unwrap_or(""));
        let written = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&record)
            .and_then(|mut f| std::io::Write::write_all(&mut f, line.as_bytes()));
        log(&format!(
            "elevate: a test's start {} was recorded, not carried out ({})",
            words(verb),
            if written.is_ok() { "written" } else { "not written" }
        ));
        return Ended::Started;
    }
    let file_w = wide(file);
    let verb_w = verb.word().map(wide);
    let params_w = params.map(wide);
    let dir_w = dir.map(|d| wide(&d.to_string_lossy()));
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOASYNC,
        hwnd: owner,
        lpVerb: verb_w.as_ref().map_or(null(), |v| v.as_ptr()),
        lpFile: file_w.as_ptr(),
        lpParameters: params_w.as_ref().map_or(null(), |p| p.as_ptr()),
        lpDirectory: dir_w.as_ref().map_or(null(), |d| d.as_ptr()),
        nShow: SW_SHOWNORMAL,
        ..Default::default()
    };
    // SAFETY: a filled structure of the size given whose strings live until the call returns.
    let ok = unsafe { ShellExecuteExW(&mut info) } != 0;
    // SAFETY: a plain query, right after the call.
    let ended = elevate::ended(ok, if ok { 0 } else { unsafe { GetLastError() } });
    log(&ended_line(file, verb, ended));
    ended
}

/// The log's line for a start with a verb that ended so: the item's kind only (`log::target_kind`:
/// no part of its path, also not inside Bevel95's folders), the verb, Windows' error number.
fn ended_line(file: &str, verb: Verb, ended: Ended) -> String {
    let kind = crate::log::target_kind(Path::new(file));
    match ended {
        Ended::Started => format!("elevate: {kind} started {}", words(verb)),
        Ended::Cancelled => format!("elevate: Windows' prompt for {kind} {} was cancelled (not an error)", words(verb)),
        Ended::Failed(e) => format!("elevate: {kind} could not be started {} (error {e})", words(verb)),
    }
}

/// A live test's seam (2026-12-11): `BEVEL95_TEST_ELEVATION` set, honoured only by a portable copy:
/// the file its starts with a verb are written into instead of being carried out (the copy's own
/// `elevation-test.txt`), so a live try never raises Windows' prompt.
fn test_record() -> Option<PathBuf> {
    static SAID: std::sync::Once = std::sync::Once::new();
    let wanted = std::env::var_os("BEVEL95_TEST_ELEVATION").is_some_and(|v| !v.is_empty());
    let taken = test_record_in(wanted, crate::log::is_portable_run(), &crate::log::data_dir());
    if taken.is_some() {
        SAID.call_once(|| log("elevate: a live test's seam is on (BEVEL95_TEST_ELEVATION, a portable copy): starts with a verb are only recorded"));
    }
    taken
}

/// `test_record` without the process: only when wanted and the copy is portable.
fn test_record_in(wanted: bool, portable: bool, data: &Path) -> Option<PathBuf> {
    (wanted && portable).then(|| data.join("elevation-test.txt"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The fifth round's item 7: a start as administrator never logs any part of its target, also
    /// not inside Bevel95's own folder (where `log::path_kind` showed the rest of the path). A
    /// document inside the (scratch) installed folder is asked to run as administrator: it is
    /// refused before anything starts, and the log, read back, holds the line without the path; the
    /// lines of a start's every end are made from such a path too.
    #[test]
    fn a_start_as_administrator_logs_no_part_of_its_target() {
        let token = "private-token-q7x";
        let target = crate::log::installed_dir().join(token).join("letter-q7x.doc");
        let target = target.to_string_lossy().into_owned();
        let log_file = crate::log::data_dir().join("bevel95.log");
        let before = std::fs::read_to_string(&log_file).unwrap_or_default().len();
        assert_eq!(try_start(&target, Verb::Admin, std::ptr::null_mut()), None, "a document is not started that way");
        let text = std::fs::read_to_string(&log_file).unwrap_or_default();
        let added = text.get(before..).unwrap_or("");
        assert!(added.contains("elevate: a .doc file cannot be started as administrator"), "the line was written: {added:?}");
        assert!(!added.contains(token) && !added.contains("letter-q7x"), "{added:?}");
        for ended in [Ended::Started, Ended::Cancelled, Ended::Failed(5)] {
            let line = ended_line(&target, Verb::Admin, ended);
            assert!(!line.contains(token) && !line.contains("letter-q7x") && !line.contains("Bevel95\\"), "{line}");
            assert!(line.contains("a .doc file"), "{line}");
        }
        assert_eq!(crate::log::target_kind(Path::new(&target)), "a .doc file");
    }

    /// The seam is taken only by a portable copy that asks for it; an installed copy never.
    #[test]
    fn only_a_portable_copy_records_instead_of_starting() {
        let data = Path::new(r"C:\scratch\copy");
        assert_eq!(test_record_in(true, true, data), Some(data.join("elevation-test.txt")));
        assert_eq!(test_record_in(true, false, data), None, "installed: never");
        assert_eq!(test_record_in(false, true, data), None, "not asked");
    }

    /// What is started with which verb: program files and shortcuts to them by the rules, documents
    /// and folders never (nothing is started here: only the decision is asked).
    #[test]
    fn the_verb_follows_what_the_item_is() {
        assert_eq!(runs_now(r"C:\no such folder\tool.exe"), Runs::Program);
        assert_eq!(runs_now(r"C:\no such folder\notes.txt"), Runs::Other);
        assert_eq!(runs_within(r"C:\no such folder\run.cmd", MENU_PATIENCE), Runs::Program);
        // A shortcut that cannot be read is no program.
        assert_eq!(runs_within(r"C:\no such folder\gone.lnk", MENU_PATIENCE), Runs::Other);
        assert_eq!(
            try_start(r"C:\no such folder\tool.exe", Verb::Default, std::ptr::null_mut()),
            None,
            "the default command is the caller's"
        );
        assert_eq!(
            try_start(r"C:\no such folder\notes.txt", Verb::Admin, std::ptr::null_mut()),
            None,
            "a document starts as usual"
        );
    }
}
