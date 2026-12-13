//! What the bar and its watcher share (2026-12-08): the watcher is `restore-taskbar.exe --watch
//! <bar pid> <bar window> <copy>`, started by the bar at its start (through a short-lived launcher, so
//! it is not the bar's child). It waits for the bar's process to end (or its window to go while the
//! process stays) and then brings Windows' taskbar back unless the bar did so itself or a new bar has
//! taken over (`programs/taskbar-restore/src/decide.rs`, the table). It never starts anything, and
//! nothing restarts it.
//!
//! The command line holds numbers and one fixed word only: nothing private (`<copy>` is the copy's
//! fingerprint, 16 hexadecimal digits, `bevel_winkit::copy`).
//!
//! **The handshake** (the review of 2026-12-08, 3): once the watcher holds the bar's process and has
//! checked the window it was given, it sets the named event `signal_name(copy, pid)`, which the bar
//! made before starting it. So the bar knows whether it is watched.

use crate::taskbar_record::Restored;

/// The fixed word that puts restore-taskbar.exe in its watch mode.
pub const WATCH: &str = "--watch";

/// The bar's exit code after an ordinary end in which it gave Windows' taskbar back itself (its own
/// restore put the record back, or found none): the watcher then does nothing. Any other end (killed,
/// crashed, a record its restore had to keep) leaves the restore to the watcher. A number no other
/// end of the bar gives (0 after a stuck panic or a refused start, 1 when ended by Task Manager or
/// `--restore`, Windows' exception codes after a crash).
pub const GAVE_BACK: u32 = 950;

/// The exit code a bar ends with after its own restore did `restored`: `GAVE_BACK` unless the record
/// had to be kept (Explorer not there, the setting not taken, a notification area in the way).
pub fn exit_code_after(restored: Restored) -> u32 {
    match restored {
        Restored::Kept { .. } => 0,
        Restored::Nothing | Restored::PutBack => GAVE_BACK,
    }
}

/// What the watcher is told.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Watch {
    /// The bar's process id.
    pub bar_pid: u32,
    /// The bar's window, as a number (checked to be the bar's; its strip is given back by it).
    pub bar_window: usize,
    /// The copy's fingerprint (16 lowercase hexadecimal digits), for the handshake's name.
    pub copy: String,
}

/// The arguments the launcher gives restore-taskbar.exe.
pub fn arguments(w: &Watch) -> String {
    format!("{WATCH} {} {} {}", w.bar_pid, w.bar_window, w.copy)
}

/// The handshake's event: the copy and the bar's pid.
pub fn signal_name(copy: &str, pid: u32) -> String {
    format!("Local\\Bevel95.Watching.{copy}.{pid}")
}

/// Whether `s` is a copy's fingerprint: 16 lowercase hexadecimal digits.
fn is_copy(s: &str) -> bool {
    s.len() == 16 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// How restore-taskbar.exe was started (the review of 2026-12-08, 4: the person's mode only with no
/// argument at all; anything else does nothing).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Start {
    /// No argument: the person's mode (the exit shortcut).
    Person,
    /// The watch mode, understood.
    Watch(Watch),
    /// `--watch` with anything not understood: nothing at all.
    BadWatch,
    /// Any other argument: nothing at all (never the person's mode, which closes the bar).
    Unknown,
}

/// The start's kind from the arguments (after the program's name).
pub fn parse(args: &[String]) -> Start {
    match args.first().map(String::as_str) {
        None => Start::Person,
        Some(WATCH) => {
            let rest = &args[1..];
            if rest.len() != 3 || !is_copy(&rest[2]) {
                return Start::BadWatch;
            }
            let pid = rest[0].parse::<u32>().ok().filter(|&p| p != 0);
            let window = rest[1].parse::<usize>().ok().filter(|&w| w != 0);
            match (pid, window) {
                (Some(bar_pid), Some(bar_window)) => Start::Watch(Watch { bar_pid, bar_window, copy: rest[2].clone() }),
                _ => Start::BadWatch,
            }
        }
        Some(_) => Start::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::taskbar_record::Kept;

    fn args(s: &str) -> Vec<String> {
        s.split_whitespace().map(String::from).collect()
    }

    #[test]
    fn the_watch_arguments_are_numbers_and_one_word() {
        let w = Watch { bar_pid: 4242, bar_window: 0x1_0a2c, copy: "0123456789abcdef".into() };
        assert_eq!(arguments(&w), "--watch 4242 68140 0123456789abcdef");
        assert_eq!(parse(&args(&arguments(&w))), Start::Watch(w));
        assert_eq!(signal_name("0123456789abcdef", 42), "Local\\Bevel95.Watching.0123456789abcdef.42");
    }

    /// The person's mode only with no argument; `--watch` not understood and any other argument do
    /// nothing (the review of 2026-12-08, 4: an older form, a future one, a typo never close the bar).
    #[test]
    fn only_no_argument_is_the_persons_mode() {
        assert_eq!(parse(&[]), Start::Person);
        for unknown in ["--restore", "x", "/watch", "--WATCH 1 2 0123456789abcdef", "-watch", "x --watch 1 2 0123456789abcdef", "--portable-copy"] {
            assert_eq!(parse(&args(unknown)), Start::Unknown, "{unknown}");
        }
        assert_eq!(parse(&["".to_string()]), Start::Unknown);
        for bad in [
            "--watch",
            "--watch 12",
            "--watch 12 34",
            "--watch 12 34 0123456789abcdef extra",
            "--watch 0 34 0123456789abcdef",
            "--watch 12 0 0123456789abcdef",
            "--watch -1 34 0123456789abcdef",
            "--watch a 34 0123456789abcdef",
            "--watch 12 b 0123456789abcdef",
            "--watch 12 34 0123456789ABCDEF",
            "--watch 12 34 0123456789abcde",
            "--watch 12 34 0123456789abcdeg",
        ] {
            assert_eq!(parse(&args(bad)), Start::BadWatch, "{bad}");
        }
    }

    #[test]
    fn the_bar_says_it_gave_the_taskbar_back_only_when_it_did() {
        assert_eq!(exit_code_after(Restored::PutBack), GAVE_BACK);
        assert_eq!(exit_code_after(Restored::Nothing), GAVE_BACK);
        for why in [Kept::NoTaskbar, Kept::NotTaken, Kept::StandIn, Kept::NoAnswer] {
            for autohide in [false, true] {
                assert_eq!(exit_code_after(Restored::Kept { why, autohide }), 0, "{why:?}");
            }
        }
        // Not a code another end of the bar gives.
        for other in [0, 1, 2, 3, 95, 101, 0xC000_0409] {
            assert_ne!(GAVE_BACK, other);
        }
    }
}
