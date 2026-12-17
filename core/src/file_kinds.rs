//! Kinds of file as the look's own Windows knew them: a file whose ending that Windows knew by
//! itself shows that Windows' picture and Type name; every other file keeps today's (the shell's).
//!
//! What a file shows is decided in one place, [`decide`]: the look's picture (`Choice::Look`), the
//! file's own picture where it has one, else the look's picture of a program
//! (`Choice::OwnOrProgram`: programs and screen savers, as all three Windows drew a program without
//! an icon of its own), or today's (`Choice::Today`: every kind the look did not know, and the kinds
//! whose picture was the file's own: icons, cursors, shortcuts). Its Type name is the look's for
//! every kind the look knew, today's for the rest. (The other rule considered, every file the look
//! did not know showing the look's unknown page, would change only `decide`; it is not built: the
//! owner chose this one on 2026-11-23, "Things can't have no icons, so if no old icons, then
//! they'll need new ones".)
//!
//! A known kind needs no question to the shell: its picture is here, found by its ending while the
//! window paints, so a folder of thousands of text files shows its pictures with its names. The
//! tables are the Reference PCs' own (`tables.rs`); the pictures are Windows' and kept in bevel-art
//! (`art/src/file_icons.rs`); this module chooses and draws them.

use crate::art::{Depth as ArtDepth, Place};

use crate::art::{self, Look};
use crate::colors16::Depth;
use crate::fb::Icon;
use crate::theme::Era;

mod tables;

/// What a look's table says of a kind's picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shown {
    /// The picture of that name in the look's sheet ("shell32-152": the file and its icon group).
    Fixed(&'static str),
    /// A program's own picture, or the look's program picture when it has none (.exe, .scr).
    Program,
    /// The file's own picture (icons, cursors, shortcuts): today's shell shows those.
    Own,
    /// The file's own picture where it names one, else the look's picture of that name (an
    /// Internet Shortcut with its own `IconFile`, as a Steam game's: issue 8, brief 100).
    OwnOrFixed(&'static str),
}

/// Which of the look's pictures an item shows (`desktop_icons::Picture::Kind`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Its kind's, found by the ending of its name (the item's id) when it is drawn.
    Ending,
    /// The look's picture of a program (shell32's program picture: the same group in all three).
    Program,
}

/// Where an item's picture comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    /// The look's own (no question to the shell).
    Look(Kind),
    /// The file's own picture if it has one (read from the shell off the window's thread), else
    /// the look's program picture.
    OwnOrProgram,
    /// The file's own picture if it has one (the shell's picture of the file is not the one it
    /// gives its kind), else the look's picture of its kind (brief 100: a file's own picture wins).
    OwnOrLook,
    /// Today's picture from the shell.
    Today,
}

/// What a file shows: its picture's source and, where the look knew its kind, the look's Type name
/// (`None`: today's).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Decision {
    pub picture: Choice,
    pub type_name: Option<&'static str>,
}

/// The one place where it is decided what a file of `file_name` shows in `era` (the rule: a kind
/// the look knew by itself shows the look's picture and name, every other file today's).
pub fn decide(era: Era, file_name: &str) -> Decision {
    let Some((type_name, shown)) = ending(file_name).and_then(|e| known(era, &e)) else {
        // A kind the look did not know: today's picture and name.
        return Decision { picture: Choice::Today, type_name: None };
    };
    let picture = match shown {
        Shown::Fixed(_) => Choice::Look(Kind::Ending),
        Shown::Program => Choice::OwnOrProgram,
        Shown::Own => Choice::Today,
        Shown::OwnOrFixed(_) => Choice::OwnOrLook,
    };
    Decision { picture, type_name: Some(type_name) }
}

/// Whether a file of a kind that may carry its own picture (`Choice::OwnOrLook`: an Internet
/// Shortcut) names one: its `IconFile` (the one line asked of the file; `None`: no such line) holds
/// something (brief 100, issue 8). The shell cannot tell: for an Internet Shortcut without a picture
/// of its own it answers with today's browser's picture, not its kind's.
///
/// Only a file on a drive of this PC counts (`X:\...` or `X:/...`; the review before 0.1.6,
/// W4): a network share (`\\server\...`, `//server/...`, `\\?\...`), anything with a scheme
/// (`http:`, `https:`, `ftp:`, `file:` ...) or a path without a drive is not, so that a shortcut
/// someone sends never makes Bevel95 ask Windows to reach another computer for a picture; such a
/// shortcut shows the look's Internet Shortcut picture. (The platform also refuses a drive
/// letter that is a network drive: `shell::names_own_picture`.)
pub fn names_own_picture(icon_file: Option<&str>) -> bool {
    icon_file.is_some_and(|f| local_drive_path(f.trim()).is_some())
}

/// The drive letter of `path` if it is a whole path on a drive (`X:\...` or `X:/...`, with no
/// other colon: a stream or a scheme), else None.
pub fn local_drive_path(path: &str) -> Option<char> {
    let mut chars = path.chars();
    let (letter, colon, slash) = (chars.next()?, chars.next()?, chars.next()?);
    let rest: String = chars.collect();
    (letter.is_ascii_alphabetic() && colon == ':' && (slash == '\\' || slash == '/') && !rest.is_empty() && !rest.contains(':'))
        .then(|| letter.to_ascii_uppercase())
}

/// A file name's ending as Windows found it (`PathFindExtension`): what follows the last dot, if
/// that holds no space; lower case. `None` without one ("noext", "a.", "a.b c").
pub fn ending(file_name: &str) -> Option<String> {
    let dot = file_name.rfind('.')?;
    let e = &file_name[dot + 1..];
    (!e.is_empty() && !e.contains(' ')).then(|| e.to_ascii_lowercase())
}

/// The last part of a path (an item's id), or the whole of it. A Recycle Bin item's id carries its
/// Date Deleted after a `|` (never in a path: `winkit::recycle::id_of`), which is no part of its
/// name: until 2026-12-09 it was read as part of the ending ("txt|1339..."), no kind matched, and
/// every file of a kind with the look's own picture showed no picture in the Recycle Bin's window.
fn file_name_of(id: &str) -> &str {
    let id = id.split('|').next().unwrap_or(id);
    id.rsplit(['\\', '/']).next().unwrap_or(id)
}

/// The look's plain picture for a file of no known kind (shell32's group 1 in all three Windows,
/// "unknown file type"): what a file shows whenever its own or its kind's picture cannot be had,
/// never an empty place (2026-12-09).
pub const UNKNOWN: &str = "shell32-1";

/// `UNKNOWN`'s picture in `era` at `depth`.
pub fn plain(era: Era, depth: Depth, small: bool) -> Option<Icon> {
    named(era, depth, UNKNOWN, small)
}

/// The ending of an item's id (`id`: its path, or a Recycle Bin item's id): the last one of its
/// name only, never anything after the Recycle Bin's `|` mark.
pub fn ending_of_id(id: &str) -> Option<String> {
    ending(file_name_of(id))
}

/// `picture`, never nothing for a file (2026-12-09, the person's "sure on 14 xp"): a kind the look
/// does not know shows the plain picture for an unknown file; a program's ending asked for by its
/// kind shows the look's program picture.
pub fn picture_or_plain(era: Era, depth: Depth, kind: Kind, id: &str, small: bool) -> Option<Icon> {
    picture(era, depth, kind, id, small).or_else(|| {
        if kind != Kind::Ending {
            return None;
        }
        match ending_of_id(id).and_then(|e| known(era, &e)) {
            None => plain(era, depth, small),
            Some((_, Shown::Program)) => named(era, depth, PROGRAM, small),
            Some(_) => None,
        }
    })
}

fn table(era: Era) -> &'static [(&'static str, &'static str, Shown)] {
    match era {
        Era::Win95 => tables::WIN95,
        Era::Win98 => tables::WIN98,
        Era::Win2000 => tables::WIN2000,
    }
}

/// What `era`'s table says of `ending` (lower case): its Type name and its picture.
pub fn known(era: Era, ending: &str) -> Option<(&'static str, Shown)> {
    table(era).iter().find(|(e, ..)| *e == ending).map(|&(_, name, shown)| (name, shown))
}

/// The look's program picture (shell32's group 3 in all three Windows: a program without an icon
/// of its own, an MS-DOS program, a .com).
pub const PROGRAM: &str = "shell32-3";

/// The look's picture for an item (`id`: its path) of kind `kind`, 32×32 or (`small`) 16×16, as it
/// shows at `depth` (at 256 and 16 colors Windows 98 and 2000 showed the 16-color images). `None`
/// if the look does not know the kind (the look changed since the item was read: its reader reads
/// it again).
pub fn picture(era: Era, depth: Depth, kind: Kind, id: &str, small: bool) -> Option<Icon> {
    let name = match kind {
        Kind::Program => PROGRAM,
        Kind::Ending => match known(era, &ending(file_name_of(id))?)?.1 {
            Shown::Fixed(name) | Shown::OwnOrFixed(name) => name,
            _ => return None,
        },
    };
    named(era, depth, name, small)
}

const SHEET_95: art::Pic = art::pic("file-icons/sheet", Look::Win95);
const SHEET_98: art::Pic = art::pic("file-icons/sheet", Look::Win98);
const SHEET_2000: art::Pic = art::pic("file-icons/sheet", Look::Win2000);
const TRUE_95: &[Place] = art::places("file-icons/places", Look::Win95);
const TRUE_98: &[Place] = art::places("file-icons/places", Look::Win98);
const TRUE_2000: &[Place] = art::places("file-icons/places", Look::Win2000);
const SIXTEEN_98: &[Place] = art::places_at("file-icons/places", Look::Win98, ArtDepth::Sixteen);
const SIXTEEN_2000: &[Place] = art::places_at("file-icons/places", Look::Win2000, ArtDepth::Sixteen);

fn sheet(era: Era, depth: Depth) -> (&'static [u8], &'static [Place]) {
    match (era, depth.reduced()) {
        (Era::Win95, _) => (SHEET_95.bytes(), TRUE_95),
        (Era::Win98, false) => (SHEET_98.bytes(), TRUE_98),
        (Era::Win98, true) => (SHEET_98.bytes(), SIXTEEN_98),
        (Era::Win2000, false) => (SHEET_2000.bytes(), TRUE_2000),
        (Era::Win2000, true) => (SHEET_2000.bytes(), SIXTEEN_2000),
    }
}

/// The picture called `name` ("shell32-152") in `era`'s sheet at `depth`.
pub fn named(era: Era, depth: Depth, name: &str, small: bool) -> Option<Icon> {
    let (sheet, places) = sheet(era, depth);
    let size = if small { 16 } else { 32 };
    let &(_, at, w, h) = places.iter().find(|&&(n, _, w, _)| w == size && n.strip_prefix(name).is_some_and(|rest| rest.starts_with('/')))?;
    decode(sheet.get(at..)?, w, h)
}

/// One picture of a sheet (art/src/file_icons.rs says how it is kept).
fn decode(bytes: &[u8], w: i32, h: i32) -> Option<Icon> {
    let n = usize::from(*bytes.first()?);
    let colors = bytes.get(1..1 + 3 * n)?;
    let count = (w * h) as usize;
    let data = &bytes[1 + 3 * n..];
    let index = |k: usize| -> Option<usize> {
        Some(if n <= 15 {
            let b = *data.get(k / 2)?;
            usize::from(if k.is_multiple_of(2) { b >> 4 } else { b & 0x0F })
        } else {
            usize::from(*data.get(k)?)
        })
    };
    let mut pixels = Vec::with_capacity(count);
    for k in 0..count {
        let i = index(k)?;
        pixels.push(if i == 0 {
            0
        } else {
            let c = colors.get(3 * (i - 1)..3 * i)?;
            0xFF00_0000 | u32::from(c[0]) << 16 | u32::from(c[1]) << 8 | u32::from(c[2])
        });
    }
    Some(Icon { width: w, height: h, pixels })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ERAS: [Era; 3] = [Era::Win95, Era::Win98, Era::Win2000];

    #[test]
    fn each_look_knows_its_own_kinds() {
        for era in ERAS {
            assert_eq!(known(era, "txt"), Some(("Text Document", Shown::Fixed("shell32-152"))), "{era:?}");
            assert_eq!(known(era, "ini"), Some(("Configuration Settings", Shown::Fixed("shell32-151"))));
            assert_eq!(known(era, "bat"), Some(("MS-DOS Batch File", Shown::Fixed("shell32-153"))));
            assert_eq!(known(era, "dll"), Some(("Application Extension", Shown::Fixed("shell32-154"))));
            assert_eq!(known(era, "com"), Some(("MS-DOS Application", Shown::Fixed(PROGRAM))));
            assert_eq!(known(era, "exe"), Some(("Application", Shown::Program)));
            assert_eq!(known(era, "ico"), Some(("Icon", Shown::Own)));
            assert_eq!(known(era, "lnk"), Some(("Shortcut", Shown::Own)));
            assert_eq!(known(era, "url"), Some(("Internet Shortcut", Shown::OwnOrFixed("url-102"))));
            // Not known to any of them (or only as a MIME type, with the unknown page).
            for e in ["pdf", "docx", "mp4", "zip", "json", "md", "7z"] {
                assert_eq!(known(era, e), None, "{era:?} {e}");
            }
        }
        // Each look its own pictures and names.
        assert_eq!(known(Era::Win95, "hlp").map(|k| k.1), Some(Shown::Fixed("winhlp32-4001")));
        assert_eq!(known(Era::Win2000, "hlp").map(|k| k.1), Some(Shown::Fixed("shell32-24")));
        assert_eq!(known(Era::Win95, "avi").map(|k| k.0), Some("Movie Clip (AVI)"));
        assert_eq!(known(Era::Win98, "avi").map(|k| k.0), Some("Video Clip"));
        assert_eq!(known(Era::Win98, "htm").map(|k| k.0), Some("Microsoft HTML Document 4.0"));
        assert_eq!(known(Era::Win2000, "htm").map(|k| k.0), Some("Microsoft HTML Document 5.0"));
        assert_eq!(known(Era::Win2000, "bmp").map(|k| k.1), Some(Shown::Fixed("mspaint-2")));
        // 2000's fonts show the file's own picture (its font handler).
        assert_eq!(known(Era::Win95, "ttf").map(|k| k.1), Some(Shown::Fixed("shell32-156")));
        assert_eq!(known(Era::Win2000, "ttf").map(|k| k.1), Some(Shown::Own));
    }

    #[test]
    fn an_ending_only_another_look_knew() {
        for (e, only) in [("log", Era::Win2000), ("cmd", Era::Win2000), ("ocx", Era::Win2000), ("msi", Era::Win2000), ("theme", Era::Win98)] {
            for era in ERAS {
                assert_eq!(known(era, e).is_some(), era == only, "{e} in {era:?}");
            }
        }
        for e in ["chm", "cab", "js", "vbs"] {
            assert!(known(Era::Win95, e).is_none() && known(Era::Win98, e).is_some() && known(Era::Win2000, e).is_some(), "{e}");
        }
        assert_eq!(decide(Era::Win95, "setup.log"), Decision { picture: Choice::Today, type_name: None });
        assert_eq!(decide(Era::Win2000, "setup.log"), Decision { picture: Choice::Look(Kind::Ending), type_name: Some("Text Document") });
    }

    #[test]
    fn endings_as_windows_found_them() {
        assert_eq!(ending("notes.txt").as_deref(), Some("txt"));
        assert_eq!(ending("NOTES.TXT").as_deref(), Some("txt"));
        assert_eq!(ending("Notes.TxT").as_deref(), Some("txt"));
        assert_eq!(ending("a.b.txt").as_deref(), Some("txt"), "the last dot");
        assert_eq!(ending("report.txt.zip").as_deref(), Some("zip"));
        assert_eq!(ending(".txt").as_deref(), Some("txt"), "a name that is only an ending");
        assert_eq!(ending("noext"), None);
        assert_eq!(ending("a."), None);
        assert_eq!(ending("version 1.2 notes"), None, "a space after the dot: no ending");
        assert_eq!(ending("caf\u{e9}.T\u{c9}X"), Some("t\u{c9}x".to_string()), "only ASCII letters change case");
        for era in ERAS {
            assert_eq!(decide(era, "NOTES.TXT"), decide(era, "notes.txt"));
            assert_eq!(decide(era, "noext"), Decision { picture: Choice::Today, type_name: None });
            assert_eq!(decide(era, "a.b.txt").type_name, Some("Text Document"));
            assert_eq!(decide(era, "report.txt.zip"), Decision { picture: Choice::Today, type_name: None });
        }
        assert_eq!(file_name_of("C:\\L\\a.txt"), "a.txt");
        assert_eq!(file_name_of("a.txt"), "a.txt");
    }

    /// 2026-12-09 (a person's Recycle Bin window in the 2000 look: a text file with no picture):
    /// the kind is decided by the last ending only, a program's own picture is asked for only when
    /// the last ending is a program's, a Recycle Bin item's id (its Date Deleted after a `|`) gives
    /// its kind's picture, and a file whose kind cannot be had has the plain picture to fall back on.
    #[test]
    fn the_last_ending_decides_and_a_picture_is_always_there() {
        use crate::theme::Depth;
        for era in ERAS {
            let text = decide(era, "x.txt");
            for name in ["a.exe.txt", "bevel95-test.com.txt", "x.lnk.txt", "a.com.txt"] {
                assert_eq!(decide(era, name), text, "{era:?} {name}: a text file, never a program");
            }
            assert_eq!(decide(era, "setup.com.zip"), decide(era, "x.zip"));
            assert_eq!(decide(era, "a.txt.exe").picture, Choice::OwnOrProgram, "the last ending a program's");
            for name in ["a.", "noext", "a.exe."] {
                assert_eq!(decide(era, name).picture, Choice::Today, "{name}: no ending");
            }
            for depth in [Depth::TrueColor, Depth::TwoFiftySix, Depth::Sixteen] {
                // A Recycle Bin item: the shell's parsing name of its own file, which keeps the
                // original's last ending, and its Date Deleted.
                let bin = "::recycle-bin C:\\$Recycle.Bin\\S-1-5-21\\$RAB12CD.txt|133981234567890000";
                assert_eq!(picture(era, depth, Kind::Ending, bin, false), picture(era, depth, Kind::Ending, "C:\\x\\a.txt", false));
                assert!(picture(era, depth, Kind::Ending, bin, true).is_some(), "{era:?} {depth:?}: its kind's picture");
                assert!(picture(era, depth, Kind::Ending, "C:\\x\\bevel95-test.com.txt", false).is_some());
                for small in [false, true] {
                    assert!(plain(era, depth, small).is_some(), "{era:?} {depth:?}: the plain picture");
                    for id in ["C:\\x\\a.qqqz", "C:\\x\\noext", "C:\\x\\a.", "::recycle-bin C:\\$Recycle.Bin\\S\\$R1.qqqz|1"] {
                        assert_eq!(picture_or_plain(era, depth, Kind::Ending, id, small), plain(era, depth, small), "{id}: never nothing");
                    }
                    let text = "C:\\x\\a.txt";
                    assert_eq!(picture_or_plain(era, depth, Kind::Ending, text, small), picture(era, depth, Kind::Ending, text, small));
                    let exe = "C:\\x\\Setup.exe";
                    assert_eq!(picture_or_plain(era, depth, Kind::Ending, exe, small), picture(era, depth, Kind::Program, exe, small), "a program's");
                }
            }
        }
        assert_eq!(file_name_of("::recycle-bin C:\\$Recycle.Bin\\S\\$R1.txt|1"), "$R1.txt");
        assert_eq!(ending_of_id("::recycle-bin C:\\$Recycle.Bin\\S\\$R1.TXT|133"), Some("txt".to_string()));
        assert_eq!(crate::xp_icons::for_file("::recycle-bin C:\\$Recycle.Bin\\S\\$R1.txt|133", false), Some(crate::xp_icons::XpIcon::Text), "XP's window too");
        assert_eq!(file_name_of("C:\\x\\a.txt"), "a.txt");
    }

    #[test]
    fn the_one_deciding_place() {
        for era in ERAS {
            assert_eq!(decide(era, "a.txt"), Decision { picture: Choice::Look(Kind::Ending), type_name: Some("Text Document") });
            assert_eq!(decide(era, "a.exe"), Decision { picture: Choice::OwnOrProgram, type_name: Some("Application") });
            assert_eq!(decide(era, "a.scr"), Decision { picture: Choice::OwnOrProgram, type_name: Some("Screen Saver") });
            assert_eq!(decide(era, "a.ico"), Decision { picture: Choice::Today, type_name: Some("Icon") });
            assert_eq!(decide(era, "a.lnk"), Decision { picture: Choice::Today, type_name: Some("Shortcut") });
            // Issue 8 (brief 100): an Internet Shortcut keeps a picture of its own (a Steam game's),
            // and one without shows the old kind's picture; its Type name stays the look's.
            assert_eq!(decide(era, "Game.url"), Decision { picture: Choice::OwnOrLook, type_name: Some("Internet Shortcut") });
            assert!(names_own_picture(Some("C:\\Program Files (x86)\\Steam\\steam\\games\\game.ico")), "its own picture");
            assert!(!names_own_picture(None), "no IconFile line: the kind's picture");
            assert!(!names_own_picture(Some("  ")), "an empty IconFile: the kind's picture");
            // The review before 0.1.6, W4: only a file on a drive of this PC.
            assert!(names_own_picture(Some("c:/Games/Steam/game.ICO")), "forward slashes, a drive");
            assert!(names_own_picture(Some("  D:\\GAMES\\X.EXE  ")), "upper case, spaces around");
            for far in [
                "\\\\server\\share\\game.ico",
                "//server/share/game.ico",
                "\\\\?\\C:\\game.ico",
                "\\\\?\\UNC\\server\\share\\game.ico",
                "http://example.com/game.ico",
                "HTTPS://example.com/game.ico",
                "ftp://example.com/game.ico",
                "file:///C:/game.ico",
                "file://server/share/game.ico",
                "C:\\game.ico:stream",
                "game.ico",
                "\\game.ico",
                "C:game.ico",
                "C:\\",
            ] {
                assert!(!names_own_picture(Some(far)), "{far}: the kind's picture, Windows not asked");
            }
            assert!(picture(era, Depth::TrueColor, Kind::Ending, "C:\\Desktop\\Game.url", false).is_some(), "the kind's picture for one without");
            assert_eq!(decide(era, "a.pdf"), Decision { picture: Choice::Today, type_name: None });
        }
    }

    #[test]
    fn every_picture_is_there_at_every_depth() {
        let fives = |v: u32| (v & 0xF8) | (v >> 5) == v;
        let sixteen = [0x000000, 0x800000, 0x008000, 0x808000, 0x000080, 0x800080, 0x008080, 0xC0C0C0, 0x808080, 0xFF0000, 0x00FF00, 0xFFFF00, 0x0000FF, 0xFF00FF, 0x00FFFF, 0xFFFFFF];
        for era in ERAS {
            let mut names: Vec<&str> = table(era).iter().filter_map(|&(_, _, s)| if let Shown::Fixed(n) = s { Some(n) } else { None }).collect();
            names.push(PROGRAM);
            names.push("shell32-1");
            for name in names {
                for depth in [Depth::TrueColor, Depth::TwoFiftySix, Depth::Sixteen] {
                    for small in [false, true] {
                        let icon = named(era, depth, name, small).unwrap_or_else(|| panic!("{era:?} {name} {depth:?} {small}"));
                        let size = if small { 16 } else { 32 };
                        assert_eq!((icon.width, icon.height, icon.pixels.len()), (size, size, (size * size) as usize));
                        assert!(icon.pixels.iter().any(|&p| p >> 24 == 0xFF), "{era:?} {name}: something is drawn");
                        assert!(icon.pixels.iter().all(|&p| p == 0 || p >> 24 == 0xFF), "see-through or not");
                        for &p in icon.pixels.iter().filter(|&&p| p != 0) {
                            let c = p & 0xFF_FFFF;
                            if era == Era::Win95 || depth.reduced() {
                                assert!(sixteen.contains(&c), "{era:?} {name} {depth:?}: {c:06X} is one of the 16");
                            } else if era == Era::Win2000 {
                                assert!(fives(c >> 16) && fives((c >> 8) & 0xFF) && fives(c & 0xFF), "{name}: {c:06X} through 5 bits");
                            }
                        }
                    }
                }
            }
        }
        // Every place lies inside its sheet.
        for (sheet, places) in [(SHEET_95, TRUE_95), (SHEET_98, TRUE_98), (SHEET_98, SIXTEEN_98), (SHEET_2000, TRUE_2000), (SHEET_2000, SIXTEEN_2000)] {
            for &(name, at, w, h) in places {
                assert!(at < sheet.len() && decode(&sheet[at..], w, h).is_some(), "{name}");
            }
        }
        assert!(named(Era::Win98, Depth::TrueColor, "no-such-picture", false).is_none());
        assert!(named(Era::Win98, Depth::TrueColor, "shell32-15", false).is_none(), "a name is matched whole");
    }

    #[test]
    fn an_items_picture_by_its_ending() {
        let t = picture(Era::Win98, Depth::TrueColor, Kind::Ending, "C:\\L\\Notes.TXT", false).unwrap();
        assert_eq!(Some(t), named(Era::Win98, Depth::TrueColor, "shell32-152", false));
        assert!(picture(Era::Win95, Depth::TrueColor, Kind::Ending, "C:\\L\\setup.log", false).is_none(), "95 did not know .log");
        assert!(picture(Era::Win95, Depth::TrueColor, Kind::Ending, "C:\\L\\a.exe", false).is_none(), "a program is Kind::Program");
        let p = picture(Era::Win2000, Depth::Sixteen, Kind::Program, "C:\\L\\a.exe", true).unwrap();
        assert_eq!(p.width, 16);
    }
}
