//! A shortcut to a folder opens Bevel95's folder window (GitHub issue 18): the rule, decided by
//! what the shortcut IS (its target as read from the shortcut, and whether that target is a
//! folder now), never by where it stands. The reading itself is the Windows side's
//! (`winkit::shortcut::folder_of`, off every window's thread); this is the platform-independent
//! table it follows.

use crate::theme::BarStyle;

/// Whether `name` (a file's name or path) is a shell shortcut (".lnk", any case). An Internet
/// shortcut (".url") is not: it opens as Windows opens it.
pub fn is_shortcut(name: &str) -> bool {
    name.len() > 4 && name.get(name.len() - 4..).is_some_and(|e| e.eq_ignore_ascii_case(".lnk"))
}

/// Whether Bevel95's own folder windows open folders under `style`: always in the classic looks
/// (95, 98, 2000); under XP's style only with `xp_folders = own` (`xp_own`); and under Vista's
/// and 7's styles always, with their own Explorer chrome (`folder::later`) -- Athrio, 2026-12-22:
/// Vista opened the 2000 Explorer and 7 opened Windows 11's, and neither is the era's Explorer.
pub fn own_folder_windows(style: BarStyle, xp_own: bool) -> bool {
    match style {
        // Under 3.1 its File Manager is Bevel95's folder window (the 95 look borrowed).
        BarStyle::Classic | BarStyle::Win31 => true,
        BarStyle::Xp => xp_own,
        BarStyle::Seven | BarStyle::Vista => true,
    }
}

/// Whether the target named in a shortcut is a folder, asked of the drive just now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    /// A folder or a drive's root (a junction or a symbolic link to one counts: it is a folder).
    Folder,
    /// A file, or nothing there (the target is gone).
    NotFolder,
    /// No answer in time (an offline network place, a drive that does not wake): unknown.
    NoAnswer,
}

/// What reading a shortcut found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Seen {
    /// The shortcut could not be read (damaged, locked, not a shortcut).
    Unreadable,
    /// Windows Installer's advertised shortcut: a program of an installed package.
    Advertised,
    /// No file system target: a special place (Control Panel, the Recycle Bin, Network) or an app.
    NoFileTarget,
    /// A file system target, whether the shortcut carries arguments, and the drive's answer.
    Target { arguments: bool, answer: Answer },
}

/// Whether a shortcut seen as `seen` opens Bevel95's folder window on its target (true) or keeps
/// opening as Windows opens it (false): only a readable, plain shortcut (no arguments) whose
/// target answered as a folder in time. Everything else keeps today's behaviour exactly.
pub fn opens_as_folder(seen: &Seen) -> bool {
    matches!(seen, Seen::Target { arguments: false, answer: Answer::Folder })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The table of decisions.md ("A shortcut to a folder"): which shortcuts open Bevel95's folder
    /// window and which keep Windows' way.
    #[test]
    fn only_a_plain_shortcut_to_a_folder_opens_as_a_folder() {
        let target = |arguments, answer| Seen::Target { arguments, answer };
        assert!(opens_as_folder(&target(false, Answer::Folder)), "a shortcut to a folder or a drive");
        assert!(!opens_as_folder(&target(true, Answer::Folder)), "with arguments: as Windows opens it");
        assert!(!opens_as_folder(&target(false, Answer::NotFolder)), "a program, a document, a target gone");
        assert!(!opens_as_folder(&target(false, Answer::NoAnswer)), "an offline network place: not waited for");
        assert!(!opens_as_folder(&Seen::NoFileTarget), "Control Panel, the Recycle Bin, Network");
        assert!(!opens_as_folder(&Seen::Advertised), "an installed package's program");
        assert!(!opens_as_folder(&Seen::Unreadable), "a damaged shortcut");
    }

    #[test]
    fn shortcuts_are_lnk_files_only() {
        assert!(is_shortcut("D:\\Links\\Games.lnk"));
        assert!(is_shortcut("GAMES.LNK"));
        assert!(!is_shortcut("Site.url"), "an Internet shortcut opens as Windows opens it");
        assert!(!is_shortcut("Games"));
        assert!(!is_shortcut(".lnk"), "a name that is only the ending");
        assert!(!is_shortcut("a.lnk.txt"));
    }

    #[test]
    fn which_styles_use_bevel95s_folder_windows() {
        assert!(own_folder_windows(BarStyle::Classic, false), "95, 98 and 2000 always");
        assert!(own_folder_windows(BarStyle::Xp, true), "XP with xp_folders = own");
        assert!(!own_folder_windows(BarStyle::Xp, false), "XP with xp_folders = windows");
        assert!(own_folder_windows(BarStyle::Seven, false), "7: our own Explorer, never Windows 11's");
        assert!(own_folder_windows(BarStyle::Vista, false), "Vista: our own Explorer, never the 2000 one");
    }
}
