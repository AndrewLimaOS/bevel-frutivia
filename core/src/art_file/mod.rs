//! Bevel95's shared art file, `bevel95.dat` (decisions.md, "The shared art file"): the large
//! pictures and letters all or several programs draw with, kept once beside `bevel95.exe` instead
//! of inside each of the eleven programs. Which pictures it holds is decided by their names, in one
//! table (`bevel_art::IN_FILE`); every other picture stays inside the programs as before.
//!
//! The Windows side reads the file whole at a program's start (`bevel_winkit::art_file`) and hands
//! the bytes here once (`install`), checked against the fingerprint this program was built with
//! (`FINGERPRINT`, worked out by `core/build.rs` from the same pictures). The core's tables name
//! such a picture by its place in the file (`Pic`); its bytes are looked up when drawn.
//!
//! The tests need no file: a build for them (the feature `builtin-art`, switched on only by the
//! dev-dependencies, as `bevel-winkit`'s `test-scratch`) takes the pictures from bevel-art itself.

pub mod format;

pub use format::Problem;

use std::sync::OnceLock;

// `FINGERPRINT` and `COUNT`: what this program expects of the file (`core/build.rs`).
include!(concat!(env!("OUT_DIR"), "/art_file_expected.rs"));

/// The file's name, beside `bevel95.exe` (a companion in `programs\` finds it one folder up).
pub const FILE_NAME: &str = "bevel95.dat";

/// The art file an update replaced, kept beside the new one under a name that carries its own
/// fingerprint, `bevel95.old.<fingerprint in 16 hex digits>.dat` (the review of 2026-12-03,
/// finding 1, and the mapped file of 2026-12-03): a program left open during the update still
/// starts once it is closed, and a program whose `FILE_NAME` does not fit tries the old file with
/// its own fingerprint (and no other) before it says so. The update renames the file aside, never
/// copies it, as programs may have it mapped; one name per fingerprint, so a file kept for an even
/// older program is never replaced by another version's. The next install or update that leaves
/// no program behind takes every such file away, and so does Remove.
pub fn old_file_name(fingerprint: u64) -> String {
    format!("{OLD_FILE_START}{fingerprint:016x}.dat")
}

/// The old art file of a file whose header is not this layout's (no fingerprint to name it by):
/// kept only for a roll-back, read by no program.
pub const OLD_FILE_OTHER: &str = "bevel95.old.other.dat";

/// How every kept old art file's name starts (`old_file_name`, `OLD_FILE_OTHER`; also the single
/// `bevel95.old.dat` of the builds that read the file whole), and ends.
pub const OLD_FILE_START: &str = "bevel95.old.";

/// Whether `name` is the name of an art file an update kept, and only the names Setup and
/// tools\install.ps1 make (the clean-up deletes what this accepts; an outside audit of 2026-12-03
/// found it took any `bevel95.old.<anything>.dat`): the fingerprint's 16 hex digits
/// (`old_file_name`), a process number (the run's own name, `OldArt::move_aside`), `OLD_FILE_OTHER`,
/// and the single `bevel95.old.dat` of the builds that read the file whole. Case aside, as Windows'
/// file names.
pub fn is_old_file_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    if lower == "bevel95.old.dat" {
        return true;
    }
    let Some(middle) = lower.strip_prefix(OLD_FILE_START).and_then(|rest| rest.strip_suffix(".dat")) else { return false };
    let fingerprint = middle.len() == 16 && middle.bytes().all(|b| b.is_ascii_hexdigit());
    let process = (1..=10).contains(&middle.len()) && middle.bytes().all(|b| b.is_ascii_digit());
    fingerprint || process || middle == "other"
}

/// What a program expects of its art file: the contents' fingerprint, the whole file's length
/// and the number of pictures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Expected {
    pub fingerprint: u64,
    pub len: u64,
    pub count: u32,
}

/// What this program expects (`core/build.rs`).
pub const EXPECTED: Expected = Expected { fingerprint: FINGERPRINT, len: LEN, count: COUNT };

/// What the program whose file is `program` expects of its art file, read from the text every
/// program carries (`MARK`; the Windows side keeps it in the file). For the maker and the pack,
/// which check the art file against the bar that was actually built rather than against their own
/// build (the review of 2026-12-03, finding 5). `None`: no such text (a program built before it).
pub fn expected_in(program: &[u8]) -> Option<Expected> {
    let start = format!("\0{}", format::MARK_START);
    // Every place the mark stands, the first that reads as one: the mark's own words, kept by the
    // program's reading code, may stand earlier with a zero byte before them (a build of 2026-12-04
    // laid its strings out so, and the art file's maker found no text).
    program.windows(start.len()).enumerate().filter(|(_, w)| *w == start.as_bytes()).find_map(|(i, _)| expected_at(program, i + start.len()))
}

/// The expected art file written at `at` (just after the mark), if the text there reads as one.
fn expected_at(program: &[u8], at: usize) -> Option<Expected> {
    let end = at + program[at..].iter().take(80).position(|&b| b == 0)?;
    let text = std::str::from_utf8(&program[at..end]).ok()?;
    let mut fields = text.split(' ');
    let fingerprint = u64::from_str_radix(fields.next()?, 16).ok()?;
    let len = fields.next()?.parse().ok()?;
    let count = fields.next()?.parse().ok()?;
    fields.next().is_none().then_some(Expected { fingerprint, len, count })
}

/// Checks `data` as the art file of a program that expects `expected` (`expected_in`).
pub fn check_for(data: &[u8], expected: &Expected) -> Result<Facts, Problem> {
    if data.len() as u64 != expected.len {
        return Err(format::wrong_length(&data[..data.len().min(format::HEADER)], data.len() as u64));
    }
    let read = format::read(data, expected.fingerprint, expected.count)?;
    Ok(Facts { stamp: read.stamp, pictures: read.pictures.len() })
}

/// Whether this build takes the pictures from bevel-art itself (a build for the tests).
pub const BUILT_IN: bool = cfg!(feature = "builtin-art");

/// A picture kept as a file's bytes: inside the program, or in the art file by its place there.
#[derive(Clone, Copy, Debug)]
pub struct Pic(Kept);

#[derive(Clone, Copy, Debug)]
enum Kept {
    Here(&'static [u8]),
    /// Its place in the file and its length.
    File(usize, usize),
}

impl Pic {
    /// A picture kept inside the program (for the core's lookups, `art::pic`).
    pub const fn here(bytes: &'static [u8]) -> Pic {
        Pic(Kept::Here(bytes))
    }

    /// The picture at `place` in the art file, `len` bytes long (for the core's lookups).
    pub const fn in_file(place: usize, len: usize) -> Pic {
        Pic(Kept::File(place, len))
    }

    /// Its bytes (from the art file read at the start, for one of the file's).
    pub fn bytes(self) -> &'static [u8] {
        match self.0 {
            Kept::Here(b) => b,
            Kept::File(place, _) => pictures()[place],
        }
    }

    /// Its length, known while the program is built.
    pub const fn len(self) -> usize {
        match self.0 {
            Kept::Here(b) => b.len(),
            Kept::File(_, len) => len,
        }
    }

    /// Whether it has no bytes (none has).
    pub const fn is_empty(self) -> bool {
        self.len() == 0
    }
}

impl std::ops::Deref for Pic {
    type Target = [u8];
    fn deref(&self) -> &[u8] {
        self.bytes()
    }
}

impl AsRef<[u8]> for Pic {
    fn as_ref(&self) -> &[u8] {
        self.bytes()
    }
}

/// The art file's pictures, once handed over (`install`).
static PICTURES: OnceLock<Vec<&'static [u8]>> = OnceLock::new();

/// The art file's pictures. A program draws none of them before its start has read the file
/// (`bevel_winkit::art_file`); the ways that run without it (Setup before anything is installed,
/// `--restore`, the messages) draw only the classic looks, which need none (`available`).
fn pictures() -> &'static [&'static [u8]] {
    #[cfg(feature = "builtin-art")]
    {
        if DENIED.with(std::cell::Cell::get) {
            panic!("a picture of {FILE_NAME} was drawn while the file is not there (a way that must work without it)");
        }
        PICTURES.get_or_init(|| bevel_art::file_entries().map(entry_bytes).collect())
    }
    #[cfg(not(feature = "builtin-art"))]
    match PICTURES.get() {
        Some(p) => p,
        None => panic!("a picture of {FILE_NAME} was drawn before the file was read (a mistake in the program)"),
    }
}

#[cfg(feature = "generic-art")]
fn entry_bytes(e: &'static bevel_art::Entry) -> &'static [u8] {
    match e.art {
        bevel_art::Art::Bytes(b) => b,
        _ => unreachable!("the art file holds only files"),
    }
}

/// Whether the art file's pictures can be drawn: the file was read (or this is a build for the
/// tests). Without it, a window under the XP style is drawn in the classic 2000 look instead
/// (`bevel_winkit::look`), so Setup can always show.
pub fn available() -> bool {
    #[cfg(feature = "builtin-art")]
    {
        !DENIED.with(std::cell::Cell::get)
    }
    #[cfg(not(feature = "builtin-art"))]
    {
        PICTURES.get().is_some()
    }
}

/// What a good art file said of itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Facts {
    /// The build stamp it was made with.
    pub stamp: String,
    /// How many pictures it holds.
    pub pictures: usize,
}

/// Checks `data` as this program's art file, without keeping it.
pub fn check(data: &[u8]) -> Result<Facts, Problem> {
    check_for(data, &EXPECTED)
}

/// Takes `data`, the whole art file (mapped by the Windows side, or the one file's own), as this
/// run's pictures, once it checked; when it does not fit, nothing of it is kept. A second call
/// keeps the first file (a run never changes its pictures: an update renaming the file aside
/// while a program runs is never seen by it). A build for the tests checks it and keeps
/// bevel-art's own pictures.
pub fn install(data: &'static [u8]) -> Result<Facts, Problem> {
    if data.len() as u64 != LEN {
        return Err(format::wrong_length(&data[..data.len().min(format::HEADER)], data.len() as u64));
    }
    let read = format::read(data, FINGERPRINT, COUNT)?;
    let facts = Facts { stamp: read.stamp, pictures: read.pictures.len() };
    #[cfg(not(feature = "builtin-art"))]
    let _ = PICTURES.set(read.pictures);
    Ok(facts)
}

/// The whole art file for this source, with the bar's build `stamp` in its header (the same source
/// and stamp give the same bytes). For the one place that makes it (`core/examples/artfile.rs`)
/// and the tests; no program calls it (it would put every picture inside that program).
pub fn build(stamp: &str) -> Vec<u8> {
    // Without `generic-art` there are no pictures to make a file of (lot 8).
    #[cfg(feature = "generic-art")]
    let pictures: Vec<&[u8]> = bevel_art::file_entries().map(entry_bytes).collect();
    #[cfg(not(feature = "generic-art"))]
    let pictures: Vec<&[u8]> = Vec::new();
    format::file(stamp, pictures.len() as u32, &format::contents(&pictures))
}

/// The plain words for a program that cannot start because of its art file `problem`; `folder` is
/// where the file belongs.
pub fn message(problem: &Problem, folder: &str) -> String {
    format!("{} Nothing was changed.", message_start(problem, folder))
}

/// The bar's words for the same: it may be started at sign-in after an earlier bar was ended
/// unexpectedly (a power cut), when Windows' taskbar may still be set to hide itself, so it does
/// not say that all is as it was; it names the way back (the review of 2026-12-03, finding 7):
/// the exit shortcut, by its name on this PC (`exit_shortcut`: `own_shortcuts::exit_name`).
pub fn message_for_bar(problem: &Problem, folder: &str, exit_shortcut: &str) -> String {
    format!(
        "{} This start changed nothing. If Windows' taskbar stays hidden (an earlier run of {name} was ended unexpectedly), the desktop shortcut \"{exit_shortcut}\" brings it back.",
        message_start(problem, folder),
        name = crate::about::NAME
    )
}

fn message_start(problem: &Problem, folder: &str) -> String {
    let what = match problem {
        Problem::Missing => format!("the file {FILE_NAME} is missing."),
        Problem::Unreadable(Some(n)) => format!("the file {FILE_NAME} could not be read (Windows' error number {n})."),
        Problem::Unreadable(None) => format!("the file {FILE_NAME} could not be read."),
        Problem::NotOurs | Problem::Damaged => format!("the file {FILE_NAME} is damaged."),
        Problem::Cut => format!("the file {FILE_NAME} is incomplete."),
        Problem::Format(_) | Problem::OtherVersion => format!("the file {FILE_NAME} belongs to another version of {}.", crate::about::NAME),
    };
    format!(
        "{name} cannot start: {what}\n\nIt holds the pictures and letters {name}'s programs draw with, and belongs next to bevel95.exe in\n{folder}\n\nRun the {name} installer again to repair it.",
        name = crate::about::NAME
    )
}

#[cfg(feature = "builtin-art")]
thread_local! {
    /// Set by `without_file` on this thread: every picture of the file is refused.
    static DENIED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Runs `f` on this thread as if the art file were not there (a build for the tests only): a
/// picture of the file drawn meanwhile fails the test, and `available` says false. Proves that a
/// way that must work without the file (Setup's windows, its messages) never needs it.
#[cfg(feature = "builtin-art")]
pub fn without_file<R>(f: impl FnOnce() -> R) -> R {
    struct Back(bool);
    impl Drop for Back {
        fn drop(&mut self) {
            DENIED.with(|d| d.set(self.0));
        }
    }
    let _back = Back(DENIED.with(|d| d.replace(true)));
    f()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// XXH64's published answers (the empty input, "abc").
    #[test]
    fn the_fingerprint_is_xxh64() {
        assert_eq!(format::fingerprint(b""), 0xEF46_DB37_51D8_E999);
        assert_eq!(format::fingerprint(b"abc"), 0x44BC_2CF5_AD77_0999);
        let long: Vec<u8> = (0..1000u32).map(|i| (i * 7) as u8).collect();
        let mut other = long.clone();
        other[999] ^= 1;
        assert_ne!(format::fingerprint(&long), format::fingerprint(&other));
    }

    /// The one place that makes the file gives the same bytes for the same source and stamp, and
    /// what it makes is what every program expects (`core/build.rs` worked it out the same way).
    #[test]
    fn the_file_is_made_the_same_every_time_and_fits_this_program() {
        let a = build("0.1.10 abcdef0 1764600000");
        let b = build("0.1.10 abcdef0 1764600000");
        assert!(a == b, "the same source gives the same bytes");
        let facts = check(&a).expect("the file made here fits this program");
        assert_eq!(facts.stamp, "0.1.10 abcdef0 1764600000");
        assert_eq!(facts.pictures, COUNT as usize);
        assert_eq!(facts.pictures, bevel_art::file_entries().count());
        assert!(a.len() > 5_000_000, "the large pictures are in it ({} bytes)", a.len());
        // Another stamp changes the header only.
        let c = build("0.1.11 1234567 1764700000");
        assert_eq!(a[format::HEADER..], c[format::HEADER..]);
        assert_eq!(check(&c).map(|f| f.pictures), Ok(COUNT as usize));
    }

    /// A file cut short, damaged, of another layout or of another version is refused, each with
    /// its own reason.
    #[test]
    fn a_bad_file_is_refused() {
        let good = build("x");
        assert_eq!(check(&good[..good.len() - 1]), Err(Problem::Cut));
        assert_eq!(check(&good[..format::HEADER - 1]), Err(Problem::Cut));
        assert_eq!(check(&good[..10]), Err(Problem::NotOurs));
        assert_eq!(check(b"MZ not an art file at all, a program perhaps, long enough to have a header of its own............................................................."), Err(Problem::NotOurs));
        let mut damaged = good.clone();
        let last = damaged.len() - 1;
        damaged[last] ^= 0x55;
        assert_eq!(check(&damaged), Err(Problem::Damaged));
        let mut longer = good.clone();
        longer.push(0);
        assert_eq!(check(&longer), Err(Problem::Damaged));
        let mut format = good.clone();
        format[16] = 2;
        assert_eq!(check(&format), Err(Problem::Format(2)));
        // Another version: a whole, sound file with other pictures.
        let other = format::file("x", 1, &format::contents(&[b"another picture"]));
        assert_eq!(check(&other), Err(Problem::OtherVersion));
    }

    /// An old art file is named by the fingerprint its header carries; every such name (and the
    /// single old name of the builds that read the file whole) is known as one.
    #[test]
    fn an_old_art_file_is_named_by_its_fingerprint() {
        let good = build("x");
        assert_eq!(format::fingerprint_in(&good[..format::HEADER]), Some(FINGERPRINT));
        assert_eq!(format::fingerprint_in(&good[..39]), None);
        assert_eq!(format::fingerprint_in(b"MZ not an art file, but long enough to be a header......"), None);
        let mut layout = good[..format::HEADER].to_vec();
        layout[16] = 2;
        assert_eq!(format::fingerprint_in(&layout), None);
        assert_eq!(old_file_name(0x0123_4567_89ab_cdef), "bevel95.old.0123456789abcdef.dat");
        assert_eq!(old_file_name(1), "bevel95.old.0000000000000001.dat");
        let own_run = format!("{OLD_FILE_START}{}.dat", 4_294_967_295u32);
        for name in [old_file_name(FINGERPRINT).as_str(), OLD_FILE_OTHER, "bevel95.old.dat", "Bevel95.OLD.0123456789ABCDEF.DAT", "bevel95.old.1234.dat", own_run.as_str()] {
            assert!(is_old_file_name(name), "{name}");
        }
        // Only the names Setup makes: anything else of that shape is someone's file, never deleted
        // (an outside audit of 2026-12-03).
        for name in [
            "bevel95.dat",
            "bevel95.old.",
            "bevel95.exe",
            "bevel95.old.dat.123.tmp",
            "settings.txt",
            "bevel95.old.backup.dat",
            "bevel95.old..dat",
            "bevel95.old.0123456789abcdeg.dat",
            "bevel95.old.0123456789abcdef0.dat",
            "bevel95.old.12345678901.dat",
            "bevel95.old.other.copy.dat",
            "bevel95.old.my pictures.dat",
            "bevel95.old.-1.dat",
        ] {
            assert!(!is_old_file_name(name), "{name}");
        }
    }

    /// The messages say what is wrong and what to do.
    #[test]
    fn the_messages_say_what_to_do() {
        for p in [Problem::Missing, Problem::Unreadable(Some(5)), Problem::Unreadable(None), Problem::NotOurs, Problem::Cut, Problem::Damaged, Problem::Format(2), Problem::OtherVersion] {
            let m = message(&p, r"C:\Some\Folder");
            assert!(m.contains("bevel95.dat") && m.contains(r"C:\Some\Folder") && m.contains("Run the Bevel95 installer again to repair it."), "{m}");
        }
        assert!(message(&Problem::Missing, "x").contains("is missing"));
        assert!(message(&Problem::OtherVersion, "x").contains("another version"));
        assert!(message(&Problem::Unreadable(Some(5)), "x").contains("error number 5"));
    }

    /// The bar's words name the way back to Windows' taskbar instead of "Nothing was changed"
    /// (finding 7 of the review of 2026-12-03).
    #[test]
    fn the_bars_message_names_the_restore_shortcut() {
        for p in [Problem::Missing, Problem::OtherVersion, Problem::Damaged] {
            let m = message_for_bar(&p, r"C:\Some\Folder", &crate::own_shortcuts::exit_name(Some(26200)));
            assert!(m.contains("Run the Bevel95 installer again to repair it.") && m.contains(r"C:\Some\Folder"), "{m}");
            assert!(m.contains("\"Exit Bevel95 - Return to Windows 11\""), "{m}");
            assert!(!m.contains("Nothing was changed"), "{m}");
            assert!(message(&p, "x").ends_with("Nothing was changed."));
        }
    }

    /// The length every program expects is the file's, and a file of another length is told from
    /// its header alone: cut, longer, another layout, not ours, or another version's (finding 6).
    #[test]
    fn a_file_of_another_length_is_told_from_its_header() {
        let good = build("x");
        assert_eq!(good.len() as u64, LEN);
        let head = &good[..format::HEADER];
        assert_eq!(format::wrong_length(head, LEN - 1), Problem::Cut);
        assert_eq!(format::wrong_length(head, LEN + 1), Problem::Damaged);
        assert_eq!(format::wrong_length(&head[..10], 10), Problem::NotOurs);
        assert_eq!(format::wrong_length(&head[..40], 40), Problem::Cut);
        assert_eq!(format::wrong_length(b"MZ and more than sixteen bytes of something else", 1 << 40), Problem::NotOurs);
        let mut other_layout = head.to_vec();
        other_layout[16] = 7;
        assert_eq!(format::wrong_length(&other_layout, 1 << 40), Problem::Format(7));
        let other = format::file("x", 1, &format::contents(&[b"another picture"]));
        assert_eq!(format::wrong_length(&other[..format::HEADER], other.len() as u64), Problem::OtherVersion);
        assert_eq!(check(&other), Err(Problem::OtherVersion));
    }

    /// The facts every program carries as text are read back as they were built (the maker and
    /// the pack read them out of the bar: finding 5), and a file is checked against them.
    #[test]
    fn the_expected_facts_are_read_out_of_a_programs_bytes() {
        let mut program = b"MZ some program bytes".to_vec();
        program.extend_from_slice(MARK.as_bytes());
        program.extend_from_slice(b"more bytes");
        assert_eq!(expected_in(&program), Some(EXPECTED));
        assert_eq!(expected_in(b"MZ a program built before the mark"), None);
        // The mark's own words, kept by the reading code, standing earlier after a zero byte: the
        // place that reads as one counts (a release build of 2026-12-04).
        let mut laid_out = b"MZ\0".to_vec();
        laid_out.extend_from_slice(format::MARK_START.as_bytes());
        laid_out.extend_from_slice(b"\0other words\0");
        laid_out.extend_from_slice(&program);
        assert_eq!(expected_in(&laid_out), Some(EXPECTED));
        let good = build("x");
        assert!(check_for(&good, &EXPECTED).is_ok());
        let other = Expected { fingerprint: FINGERPRINT ^ 1, ..EXPECTED };
        assert_eq!(check_for(&good, &other), Err(Problem::OtherVersion));
        let longer = Expected { len: LEN + 8, ..EXPECTED };
        assert_eq!(check_for(&good, &longer), Err(Problem::OtherVersion), "a whole file of another length");
    }

    /// Every picture named by the table is a file, the classic letters stay in every program, and
    /// the file holds what was measured to be large and shared.
    #[test]
    fn the_table_decides_by_name() {
        assert!(bevel_art::in_file("xp4/window/caption-active"));
        assert!(bevel_art::in_file("letters/segoe-ui-24px-cleartype"));
        assert!(!bevel_art::in_file("letters/tahoma-11px"), "the 2000 look's letters stay in every program");
        assert!(!bevel_art::in_file("letters/ms-sans-serif-11px-bold"));
        assert!(!bevel_art::in_file("start/programs"));
        for e in bevel_art::file_entries() {
            assert!(matches!(e.art, bevel_art::Art::Bytes(_)), "{}", e.what);
        }
        for (place, e) in bevel_art::file_entries().enumerate() {
            for &look in e.looks {
                assert_eq!(bevel_art::file_place(e.what, look, e.depth).map(|(p, _)| p), Some(place), "{}", e.what);
            }
        }
    }

    /// A picture of the file is refused on a thread that acts as if the file were not there.
    #[test]
    fn without_the_file_its_pictures_are_refused() {
        let pic = crate::art::pic("xp4/window/caption-active", crate::art::Look::WinXp);
        assert!(available());
        assert!(!pic.bytes().is_empty());
        let refused = std::panic::catch_unwind(|| without_file(|| pic.bytes().len()));
        assert!(refused.is_err());
        assert!(!without_file(available));
        assert!(available(), "only for the closure");
        // A picture kept in the program is drawn as ever.
        assert_eq!(without_file(|| crate::text::stored("Tahoma", 11, false).map(|f| f.height)), crate::text::stored("Tahoma", 11, false).map(|f| f.height));
    }
}
