//! Notepad's File menu on the Windows side: New, Open, Save, Save As, Exit and the window's X, and a
//! file given on the command line (decisions.md, "Notepad", step 3). A text editor holds a person's
//! words and writes their files, so:
//!
//! - A file is never changed on disk unless the person chose Save (or Save As and a name).
//! - Saving writes under a temporary name in the same folder and then puts it in place through
//!   Windows' ReplaceFileW (`winkit::document::write_document`: the old file's attributes,
//!   permissions and streams kept): a failed save leaves the old file whole, and says so.
//! - Save writes the file back in its own encoding, line endings and mark (`notepad::encoding`); a
//!   file whose bytes would not come back exactly was opened read-only and Save never writes over
//!   it; a character the file's encoding cannot hold is never replaced: Save refuses and says why.
//! - Save does not write over a file another program changed since it was read or saved.
//! - Changed text is never left without 98's question (New, Open, Exit, the X, Alt+F4, the taskbar's
//!   Close, Windows ending).
//! - Reading and writing run on a thread of their own (`winkit::off_thread`): the window stays alive
//!   (its title says it is reading), the text shown stays until the new one is read.
//! - The log gets no file names and no text (the log's rule).

use std::cell::{Cell, RefCell};
use std::path::Path;

use bevel_core::notepad::encoding::{self, Ansi, Decoded, Encoding, Format, Unfaithful};
use bevel_core::paint_app::question::{Answer, Part as QPart, SaveQuestion};
use bevel_winkit::confirm::Place;
use bevel_winkit::file_window::{self, Ask};
use bevel_winkit::kit::{self, Hosted, Kind};
use bevel_winkit::log::log;
use bevel_winkit::document::{self, Refusal};
use bevel_winkit::off_thread;
use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::Globalization::{CPINFO, GetACP, GetCPInfo, MB_ERR_INVALID_CHARS, MultiByteToWideChar};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetWindowRect, SetWindowTextW};

use crate::Notepad;

/// 98's file kinds in Open and Save As.
const KINDS: [(&str, &str); 2] = [("Text Documents (*.txt)", "*.txt"), ("All Files (*.*)", "*.*")];

/// A file as read or saved: its size, last change and identity (the volume and the file's own
/// number), taken from the handle that read it (the review of 2026-12-01, finding 9). What it
/// cannot see: another program that writes the same number of bytes and then sets the old time
/// back (some copy and sync tools can), on the same file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stamp {
    len: u64,
    written: u64,
    volume: u32,
    index: u64,
}

impl Stamp {
    fn of(i: document::Identity) -> Stamp {
        Stamp { len: i.len, written: i.written, volume: i.volume, index: i.index }
    }

    /// As the document module compares versions (`Identity::same_version`; the links do not count).
    fn identity(self) -> document::Identity {
        document::Identity { len: self.len, written: self.written, volume: self.volume, index: self.index, links: 1 }
    }
}

/// A saved file's identity, read back (an antivirus may hold the new file for a moment).
fn stamp_read_back(path: &str) -> Option<document::Identity> {
    for _ in 0..5 {
        if let Some(i) = document::identity(Path::new(path)) {
            return Some(i);
        }
        std::thread::sleep(std::time::Duration::from_millis(40));
    }
    document::identity(Path::new(path))
}

/// What comes after the text is left (once saved or not).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum After {
    New,
    Open,
    Exit,
}

thread_local! {
    static ASKED: RefCell<Option<After>> = const { RefCell::new(None) };
    static BUSY: Cell<bool> = const { Cell::new(false) };
    static ANSI: RefCell<Option<Ansi>> = const { RefCell::new(None) };
}

/// The PC's ANSI code page as a table (read once): 1252 on a Western Windows; another single-byte
/// code page byte by byte from Windows; for a code page of several bytes a character (Chinese,
/// Japanese, Korean Windows) 1252, which gives every byte back as it was (PROVISIONAL: such a file
/// shows as 1252's letters).
fn pc_ansi() -> Ansi {
    if let Some(a) = ANSI.with(|a| a.borrow().clone()) {
        return a;
    }
    // SAFETY: plain queries; the out-structures are local and sized as Windows expects.
    let table = unsafe {
        let cp = GetACP();
        let mut info = CPINFO::default();
        if cp == 1252 || GetCPInfo(cp, &mut info) == 0 || info.MaxCharSize != 1 {
            if cp != 1252 {
                log(&format!("Notepad: the PC's code page {cp} is not one byte a character; ANSI files are read as code page 1252"));
            }
            Ansi::cp1252()
        } else {
            let mut chars = [None; 256];
            for (b, slot) in chars.iter_mut().enumerate() {
                let byte = b as u8;
                let mut w = [0u16; 2];
                let n = MultiByteToWideChar(cp, MB_ERR_INVALID_CHARS, &byte, 1, w.as_mut_ptr(), 2);
                if n == 1 {
                    *slot = char::from_u32(u32::from(w[0]));
                }
            }
            Ansi { number: cp, chars }
        }
    };
    ANSI.with(|a| *a.borrow_mut() = Some(table.clone()));
    table
}

/// The question's window.
pub struct Asking {
    form: SaveQuestion,
}

impl Hosted for Asking {
    type F = SaveQuestion;
    fn form(&self) -> &SaveQuestion {
        &self.form
    }
    fn form_mut(&mut self) -> &mut SaveQuestion {
        &mut self.form
    }
    fn activate(part: QPart) {
        let after = ASKED.with(|a| a.borrow_mut().take());
        kit::close::<Asking>();
        let Some(after) = after else { return };
        match part.answer() {
            Answer::Yes => save(Some(after)),
            Answer::No => go(after),
            Answer::Cancel => {}
        }
    }
    fn closed(&mut self) {
        ASKED.with(|a| a.borrow_mut().take());
    }
}

fn hwnd() -> Option<HWND> {
    kit::hwnd::<Notepad>()
}

fn place() -> Option<Place> {
    let owner = hwnd()?;
    let look = kit::look_of::<Notepad>()?;
    let era = kit::with::<Notepad, _>(|p| p.form.era)?;
    Some(Place { look, era, kind: Kind::Dialog { owner }, work: crate::work_area(&window_rect(owner)) })
}

fn window_rect(hwnd: HWND) -> RECT {
    let mut r = RECT::default();
    // SAFETY: our own window and a local out-rectangle.
    unsafe { GetWindowRect(hwnd, &mut r) };
    r
}

/// Notepad's message box: title Notepad, the warning picture, the text in lines (98's messages have
/// line breaks: Windows' own message box did them), OK.
pub(crate) fn message(text: &str) {
    let Some(place) = place() else { return };
    let form = SaveQuestion::message(place.era, text, "Notepad");
    let work = place.work;
    let opened = kit::open_another(place.kind, Telling { form }, place.look, |w, h| {
        (work.left + (work.right - work.left - w) / 2, work.top + (work.bottom - work.top - h) / 2)
    });
    if opened.is_none() {
        log("Notepad: a message could not be shown");
    }
}

/// A message's window: any answer closes it.
pub struct Telling {
    form: SaveQuestion,
}

impl Hosted for Telling {
    type F = SaveQuestion;
    fn form(&self) -> &SaveQuestion {
        &self.form
    }
    fn form_mut(&mut self) -> &mut SaveQuestion {
        &mut self.form
    }
    fn activate(_part: QPart) {
        kit::close::<Telling>();
    }
}

/// The window's own title follows the file's name (the taskbar shows it).
pub fn show_title() {
    let (Some(hwnd), Some(title)) = (hwnd(), kit::with::<Notepad, _>(|p| bevel_winkit::util::wide(bevel_core::kit::Form::title(&p.form)))) else {
        return;
    };
    // SAFETY: our own window and a NUL-terminated title.
    unsafe { SetWindowTextW(hwnd, title.as_ptr()) };
}

/// The window takes no input while a file window, a reading or a saving runs.
fn hold(busy: bool) {
    BUSY.with(|b| b.set(busy));
    if let Some(hwnd) = hwnd() {
        // Disabling takes the keyboard away; the shared hold gives it back after.
        off_thread::hold_window(hwnd, busy);
    }
}

/// Whether a file window, a reading or a saving runs (the window is held): nothing may change the
/// text meanwhile, also not the Replace window, which stays usable beside the held window.
pub(crate) fn busy() -> bool {
    BUSY.with(Cell::get)
}

/// Leaves the text for `after`: when it changed, 98's question first.
pub fn leave_then(after: After, by_keyboard: bool) {
    if busy() || !kit::windows::<Asking>().is_empty() {
        return;
    }
    let Some((modified, text)) = kit::with::<Notepad, _>(|p| (p.form.modified(), p.form.save_question())) else { return };
    if !modified {
        go(after);
        return;
    }
    let Some(place) = place() else { return };
    let form = SaveQuestion::new(place.era, &text, by_keyboard).titled("Notepad");
    let work = place.work;
    ASKED.with(|a| *a.borrow_mut() = Some(after));
    let opened = kit::open_as(place.kind, Asking { form }, place.look, |w, h| {
        (work.left + (work.right - work.left - w) / 2, work.top + (work.bottom - work.top - h) / 2)
    });
    if opened.is_none() {
        log("Notepad: the question could not open; the text stays");
        ASKED.with(|a| a.borrow_mut().take());
    }
}

fn go(after: After) {
    match after {
        After::New => {
            kit::update::<Notepad>(|p| {
                p.form.new_text();
                p.stamp = None;
            });
            show_title();
        }
        After::Open => open_window(),
        After::Exit => crate::really_close(),
    }
}

fn ask(title: &str, name: &str, extension: Option<&str>) -> Option<Ask> {
    let owner = hwnd()?;
    let folder = kit::with::<Notepad, _>(|p| p.settings.folder.clone()).flatten();
    Some(Ask {
        title: title.into(),
        kinds: KINDS.iter().map(|&(a, b)| (a.into(), b.into())).collect(),
        folder,
        name: name.into(),
        extension: extension.map(Into::into),
        over: window_rect(owner),
    })
}

fn folder_of(path: &str) -> Option<String> {
    Path::new(path).parent().map(|p| p.to_string_lossy().into_owned()).filter(|s| !s.is_empty())
}

/// File > Open: Windows' Open window, then the file read.
fn open_window() {
    let Some(ask) = ask("Open", "", None) else { return };
    hold(true);
    let started = off_thread::run("notepad open window", move || file_window::open(&ask), chosen_to_open);
    if !started {
        hold(false);
    }
}

/// The Open window's answer, with the window still held for it: a file chosen is read under that
/// same hold (`read_held`), Cancel gives the window back. Before, the chosen file went to `read`,
/// which returned at once because the window was still held, and nothing ever gave it back: the
/// window stayed disabled for good (an outside review of 2026-12-12, finding 3).
fn chosen_to_open(chosen: Option<String>) {
    match chosen {
        Some(path) => read_held(path),
        None => hold(false),
    }
}

/// Why a file was not opened.
enum NotRead {
    TooLarge,
    Missing,
    Unreadable(Option<i32>),
    /// Another program changed it while it was read.
    ChangedWhileRead,
}

/// How much memory decoding a file takes at its peak, as a multiple of the file's size (measured:
/// 482 MB for 100 MB, `notepad_big.rs`), with room to spare.
const DECODE_PEAK: usize = 6;

/// Reads the whole file and decodes it, on the reading thread. The file's stamp is taken from the
/// handle that reads it, before and after: a file changed meanwhile is not opened. Memory for the
/// bytes and for decoding's peak is asked for first: what this PC cannot hold now is refused with
/// the too-large message, not a crash (the review of 2026-12-01, finding 13; the gap: memory that
/// another program takes between that check and the decoding).
fn read_file(path: &str, ansi: &Ansi) -> Result<(Decoded, Option<Stamp>), NotRead> {
    use std::io::Read;
    let long = document::verbatim(Path::new(path)).map_err(|e| NotRead::Unreadable(e.raw_os_error()))?;
    let mut f = std::fs::File::open(&long).map_err(|e| if e.kind() == std::io::ErrorKind::NotFound { NotRead::Missing } else { NotRead::Unreadable(e.raw_os_error()) })?;
    let before = document::identity_of(&f).map(Stamp::of);
    let len = f.metadata().map_err(|e| NotRead::Unreadable(e.raw_os_error()))?.len();
    if len > bevel_core::notepad::MAX_FILE {
        return Err(NotRead::TooLarge);
    }
    {
        let mut probe: Vec<u8> = Vec::new();
        probe.try_reserve_exact((len as usize).saturating_mul(DECODE_PEAK).max(1)).map_err(|_| NotRead::TooLarge)?;
    }
    let mut bytes = Vec::new();
    bytes.try_reserve_exact(len as usize + 1).map_err(|_| NotRead::TooLarge)?;
    // Never past the limit, even for a file that grows while it is read.
    (&mut f).take(bevel_core::notepad::MAX_FILE + 1).read_to_end(&mut bytes).map_err(|e| NotRead::Unreadable(e.raw_os_error()))?;
    if bytes.len() as u64 > bevel_core::notepad::MAX_FILE {
        return Err(NotRead::TooLarge);
    }
    let after = document::identity_of(&f).map(Stamp::of);
    if before != after || after.is_some_and(|s| s.len != bytes.len() as u64) {
        return Err(NotRead::ChangedWhileRead);
    }
    Ok((encoding::decode(&bytes, ansi), after))
}

/// Why a read-only file is read-only, in plain words.
fn read_only_message(path: &str, why: Unfaithful) -> String {
    let what = match why {
        Unfaithful::Nul => "contains characters that are not text (it may be a program's file)",
        Unfaithful::Undecodable => "contains bytes that are not text in its encoding",
        Unfaithful::MixedLineEnds => "ends its lines in more than one way",
    };
    format!("The {path} file {what}.\n\nNotepad could not save it without changing those parts, so it is opened read-only: it can be read and copied, not changed.")
}

/// Reads the file at `path` on a thread of its own; refused or unreadable, the text shown stays.
pub fn read(path: String) {
    if busy() {
        return;
    }
    hold(true);
    read_held(path);
}

/// `read`, by one who already holds the window (the Open window's answer); the hold is given back
/// when the reading ends, whatever its answer, or at once when it cannot start.
fn read_held(path: String) {
    kit::update::<Notepad>(|p| p.form.set_reading(true));
    show_title();
    let ansi = pc_ansi();
    let reading = path.clone();
    let started = off_thread::run("notepad read", move || read_file(&reading, &ansi), move |result| {
        hold(false);
        match result {
            Ok((decoded, stamp)) => {
                let read_only = decoded.unfaithful;
                kit::update::<Notepad>(|p| {
                    p.form.opened(decoded, &path);
                    p.stamp = stamp;
                    p.settings.folder = folder_of(&path);
                });
                show_title();
                if let Some(why) = read_only {
                    log("Notepad: a file whose bytes would not come back exactly was opened read-only");
                    message(&read_only_message(&path, why));
                }
            }
            Err(why) => {
                kit::update::<Notepad>(|p| p.form.set_reading(false));
                show_title();
                match why {
                    NotRead::TooLarge => {
                        log("Notepad: a file over the size limit (or more than memory holds) was not opened");
                        message(&bevel_core::notepad::too_large(&path));
                    }
                    NotRead::Missing => message(&format!("Cannot find the {path} file.")),
                    NotRead::ChangedWhileRead => {
                        log("Notepad: a file changed on the disk while it was read; it was not opened");
                        message(&format!("The {path} file was changed by another program while Notepad read it.\n\nOpen it again."));
                    }
                    NotRead::Unreadable(code) => {
                        log(&format!("Notepad: a file could not be read (error {code:?}); the text shown stays"));
                        message(&format!("Cannot open the {path} file.\n\nMake sure a disk is in the drive you specified."));
                    }
                }
            }
        }
    });
    if !started {
        hold(false);
        kit::update::<Notepad>(|p| p.form.set_reading(false));
    }
}

/// File > Save: to the file's own path in its own format, or through Save As when it has none.
pub fn save(after: Option<After>) {
    if busy() {
        return;
    }
    let Some((path, read_only, stamp)) = kit::with::<Notepad, _>(|p| (p.form.path.clone(), p.form.read_only, p.stamp)) else { return };
    let Some(path) = path else { return save_as(after) };
    if read_only.is_some() {
        message(&format!("The {path} file was opened read-only, so Notepad does not save over it.\n\nUse Save As to save the text under another name."));
        return;
    }
    let Some(format) = kit::with::<Notepad, _>(|p| p.form.format) else { return };
    match encode(format) {
        // Whether another program changed the file since it was read or saved is checked on the
        // saving thread (the review of 2026-12-02, finding 13: never on the window's thread).
        Ok(bytes) => write_checked(path, bytes, format, after, stamp.map_or(How::Plain, How::Expecting)),
        Err(c) => {
            let _ = c;
            message(&format!(
                "The {path} file is saved as {}, which cannot hold some of the characters in the text.\n\nUse Save As to save it under another name as UTF-8.",
                format.encoding.name()
            ));
        }
    }
}

/// The text's bytes in `format` (the window's own thread: about 60 ms for 100 MB).
fn encode(format: Format) -> Result<Vec<u8>, encoding::CannotHold> {
    let ansi = pc_ansi();
    kit::with::<Notepad, _>(|p| {
        let mut out = Vec::with_capacity(p.form.text.bytes());
        encoding::encode_into(p.form.text.lines(), format, &ansi, &mut out).map(|()| out)
    })
    .unwrap_or_else(|| Ok(Vec::new()))
}

/// File > Save As: Windows' Save As window (it asks itself before a file that exists is chosen),
/// ".txt" added when no extension is typed; the text in its own format when that can hold it, else
/// UTF-8 (a read-only file's text: UTF-8, never over the file it came from).
pub fn save_as(after: Option<After>) {
    if busy() {
        return;
    }
    let name = kit::with::<Notepad, _>(|p| p.form.path.as_deref().and_then(|s| Path::new(s).file_name().map(|n| n.to_string_lossy().into_owned()))).flatten();
    let Some(ask) = ask("Save As", &name.unwrap_or_else(|| "*.txt".into()), Some("txt")) else { return };
    // A read-only file's own file, which Save As never writes over: whether the chosen file may be
    // that file is asked on the window's thread of its own, not Notepad's.
    let protected = kit::with::<Notepad, _>(|p| p.form.read_only.and(p.form.path.clone()).map(|own| (own, p.stamp.map(|s| (s.volume, s.index))))).flatten();
    hold(true);
    // What the chosen name holds right after the window closed (`document::look_at_chosen`): a name
    // chosen as new is then written only as a new file, an existing one only while it is the
    // version agreed to (fifth round, item 3).
    let work = move || {
        file_window::save(&ask).map(|path| {
            let same = protected.as_ref().map_or(SameFile::Other, |(own, opened)| may_be_same_file(own, *opened, &path));
            let found = document::look_at_chosen(Path::new(&path));
            (path, same, found)
        })
    };
    let started = off_thread::run("notepad save window", work, move |chosen| {
        hold(false);
        let Some((path, same_as_protected, found)) = chosen else { return };
        // The window's path exactly as it gave it; a name Windows cannot keep is refused.
        if document::bad_name(&path) {
            return message(&bad_name_message(&path));
        }
        let Some((format, read_only)) = kit::with::<Notepad, _>(|p| (p.form.format, p.form.read_only)) else { return };
        if read_only.is_some()
            && let Some(words) = protected_refusal(same_as_protected, &path)
        {
            message(&words);
            return;
        }
        let utf8 = Format { encoding: Encoding::Utf8 { mark: false }, line_end: format.line_end };
        let format = if read_only.is_some() { utf8 } else { format };
        match encode(format) {
            Ok(bytes) => write_checked(path, bytes, format, after, How::Chosen(found)),
            Err(_) => match encode(utf8) {
                Ok(bytes) => {
                    // Said, as Save says it (the review's smaller points).
                    message(&format!(
                        "The text holds characters that {} cannot hold, so Notepad saves it as UTF-8.",
                        format.encoding.name()
                    ));
                    write_checked(path, bytes, utf8, after, How::Chosen(found))
                }
                Err(_) => message("Notepad could not save this text."),
            },
        }
    });
    if !started {
        hold(false);
    }
}

/// Whether `chosen` may be the very file `own` (a read-only file's own file, never written over):
/// the same name, or the same file on the disk by another spelling (a junction, a short name, a
/// mapped drive: their volume and file number), or a file whose identity cannot be read to tell
/// (an outside review of 2026-12-12, finding 12: only the spelling was compared). A chosen file
/// that does not exist is never the own one.
///
/// `opened` is the own file's volume and number as taken from the handle that READ it (the
/// window's stamp): the file is compared by that, wherever it is now. Before, the own file's
/// identity was read again by its path at Save As, so a file another program had renamed or moved
/// meanwhile had "no original" and its new name could be written over (an outside review of
/// 2026-12-12, fifth round, item 2). Only when the opening could not note an identity is the path
/// asked again, as before.
fn may_be_same_file(own: &str, opened: Option<(u32, u64)>, chosen: &str) -> SameFile {
    if bevel_core::text::same_name(own, chosen) {
        return SameFile::Same;
    }
    let chosen_identity = document::identity(Path::new(chosen));
    if let Some(opened) = opened {
        return match chosen_identity {
            Some(b) if (b.volume, b.index) == opened => SameFile::Same,
            Some(_) => SameFile::Other,
            None if !Path::new(chosen).exists() => SameFile::Other,
            None => SameFile::CannotTell,
        };
    }
    match (document::identity(Path::new(own)), chosen_identity) {
        (Some(a), Some(b)) if (a.volume, a.index) == (b.volume, b.index) => SameFile::Same,
        (Some(_), Some(_)) => SameFile::Other,
        (_, None) if !Path::new(chosen).exists() => SameFile::Other,
        // The own file gone from its path (renamed or moved) with nothing noted at the opening:
        // the chosen file may be it under its new name.
        _ => SameFile::CannotTell,
    }
}

/// `may_be_same_file`'s answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SameFile {
    Same,
    Other,
    /// One of the two cannot be read just now (another program holds it): not saved over, and
    /// said so truly (a review of round 1 of the repairs after an outside review of 2026-12-12).
    CannotTell,
}

/// What Save As says when it refuses a name for the read-only file's sake (Bevel95's words; the
/// second PROVISIONAL), or None when it may save there.
fn protected_refusal(same: SameFile, path: &str) -> Option<String> {
    match same {
        SameFile::Other => None,
        SameFile::Same => Some(format!("The {path} file was opened read-only, so Notepad does not save over it.\n\nChoose another name.")),
        SameFile::CannotTell => Some(format!(
            "Notepad cannot read {path} just now (another program may have it open), so it cannot tell whether it is the file opened read-only, and does not save over it.\n\nTry again in a moment, or choose another name."
        )),
    }
}

/// What a save expects to find at its name.
#[derive(Clone, Copy, Debug)]
enum How {
    /// Save of a file read or saved before: it must still carry that stamp.
    Expecting(Stamp),
    /// Save As: what the name held when the Save As window closed (`document::write_chosen`).
    Chosen(document::Chosen),
    /// Save of a file whose stamp could not be noted: written as before.
    Plain,
}

/// Writes `bytes` to `path` (a temporary name, then put in place) as `how` allows; on success the
/// title names it, the text is unchanged from now on, and `after` follows; on a failure the old
/// file is as it was, a message says so, and `after` does not follow. With a stamp the file must
/// still carry it (else nothing is written): `document::write_document_expecting` (an outside
/// review of 2026-12-12, finding 10): compared under a lock every Bevel95 save of that file takes,
/// right before the write, and a version another program wrote at the very last moment is kept
/// beside the name. The text's revision is taken with its bytes (finding 11): only that revision is
/// marked saved, and what was to follow (New, Open, Exit) follows only when the text did not change
/// meanwhile.
fn write_checked(path: String, bytes: Vec<u8>, format: Format, after: Option<After>, how: How) {
    let Some(revision) = kit::with::<Notepad, _>(|p| p.form.revision()) else { return };
    hold(true);
    let writing = path.clone();
    let started = off_thread::run(
        "notepad save",
        move || match how {
            How::Expecting(expected) => document::write_document_expecting(Path::new(&writing), &bytes, expected.identity()),
            How::Chosen(found) => document::write_chosen(Path::new(&writing), &bytes, found),
            How::Plain => match document::write_document(Path::new(&writing), &bytes) {
                Ok(()) => document::Commit::Saved(stamp_read_back(&writing)),
                Err(r) => document::Commit::Refused(r),
            },
        },
        move |result| {
            hold(false);
            let mut kept = None;
            let result = match result {
                document::Commit::Saved(stamp) => Ok(stamp.map(Stamp::of)),
                document::Commit::SavedBesideAChange { kept: name, stamp } => {
                    kept = Some(name);
                    Ok(stamp.map(Stamp::of))
                }
                document::Commit::Refused(r) => Err(r),
                document::Commit::Changed if matches!(how, How::Chosen(_)) => {
                    log("Notepad: the file chosen in Save As changed on the disk after it was chosen; it was not written over");
                    return message(&format!("The {path} file was changed by another program after you chose it, so Notepad has not written over it.\n\nUse Save As again to choose."));
                }
                document::Commit::Changed => {
                    log("Notepad: the file changed on the disk since it was read; Save did not write over it");
                    return message(&format!("The {path} file has been changed by another program since Notepad read it.\n\nTo keep both, use Save As to save this text under another name."));
                }
                document::Commit::Appeared => {
                    return message(&format!("Another program made a file named {path} after you chose that name, so Notepad has not written over it.\n\nUse Save As again to choose whether to replace it."));
                }
                document::Commit::Unknown => {
                    log("Notepad: whether the file changed could not be told before saving; Save did not write over it");
                    return message(&format!("Notepad cannot read the {path} file just now, so it cannot tell whether another program changed it. The file has not been changed.\n\nTry again in a moment, or use Save As to save this text under another name."));
                }
            };
            match result {
                Ok(stamp) => {
                    let changed_meanwhile = kit::with::<Notepad, _>(|p| p.form.revision() != revision).unwrap_or(false);
                    kit::update::<Notepad>(|p| {
                        p.form.saved_revision_as(&path, format, revision);
                        p.stamp = stamp;
                        p.settings.folder = folder_of(&path);
                    });
                    show_title();
                    if let Some(kept) = &kept {
                        let name = path.rsplit(['\\', '/']).next().unwrap_or(&path).to_string();
                        message(&format!(
                            "Another program changed the {name} file just as Notepad saved it. Your text is saved under that name, and the other program's version is kept beside it as '{kept}'."
                        ));
                    }
                    if stamp.is_none() {
                        log("Notepad: a saved file's date could not be read back");
                        message(&format!("The {path} file is saved, but Notepad could not read it back to note its date, so it will not notice if another program changes it before the next Save."));
                    }
                    if changed_meanwhile {
                        log("Notepad: the text changed while it was being saved; it stays marked as changed and nothing follows the save");
                        if after.is_some() {
                            message("The text was changed while Notepad saved it. The changes made since are not saved yet: save again before you go on.");
                        }
                    } else if let Some(after) = after {
                        go(after);
                    }
                }
                Err(Refusal::Parted { old, new }) => {
                    let name = path.rsplit(['\\', '/']).next().unwrap_or(&path).to_string();
                    log("Notepad: a save went wrong part way; both copies are kept beside the name");
                    message(&Refusal::parted_words(&name, &old, &new));
                }
                Err(Refusal::ReadOnly) => {
                    message(&format!("The {path} file is read-only, so Notepad does not save over it.\n\nUse Save As to save the text under another name."));
                }
                Err(Refusal::SeveralNames) => {
                    log("Notepad: a text was not saved over a file with several names (hard links)");
                    message(&format!(
                        "The {path} file has more than one name on the disk (a hard link). Notepad does not write over such a file, so it has not been changed.\n\nUse Save As to save the text under another name."
                    ));
                }
                Err(Refusal::BadName) => message(&bad_name_message(&path)),
                Err(Refusal::Failed(code)) => {
                    log(&format!("Notepad: a file could not be saved (error {code:?}); the file on the disk is as it was"));
                    message(&format!("Cannot create the {path} file.\n\nMake sure that the path and filename are correct. The file on the disk has not been changed."));
                }
            }
        },
    );
    if !started {
        hold(false);
    }
}

/// A name Windows cannot keep (Bevel95's own words).
fn bad_name_message(path: &str) -> String {
    let name = path.rsplit(['\\', '/']).next().unwrap_or(path);
    format!("Windows cannot keep a file named \"{name}\" (a name may not end in a dot or a space, nor be a device's name such as CON or NUL).\n\nChoose another name.")
}

/// A reading or saving thread stopped inside Notepad (a panic, logged by the panic rule without its
/// message): the window is given back, the text shown stays and a message says so, so the text can
/// still be saved (the review of 2026-12-01, finding 7).
pub fn work_failed() {
    hold(false);
    kit::update::<Notepad>(|p| p.form.set_reading(false));
    show_title();
    message("Notepad could not finish reading or saving the file because of an error inside Notepad. Your text is still here: save it, under another name if need be.");
}

/// A file given on the command line: opened at the start (arguments starting with `--` are
/// Bevel95's own). Made whole against the folder Notepad was started in, before the working
/// folder becomes the profile (the review of 2026-12-01, finding 8).
pub fn from_command_line() -> Option<String> {
    let arg = std::env::args_os().skip(1).filter_map(|a| a.into_string().ok()).find(|a| !a.starts_with("--") && !a.is_empty())?;
    std::path::absolute(&arg).ok().and_then(|p| p.into_os_string().into_string().ok())
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::{DispatchMessageW, GetMessageW, MSG, TranslateMessage};

    fn answers_in() {
        let mut msg = MSG::default();
        while off_thread::waiting() {
            // SAFETY: this thread's own message loop.
            unsafe {
                GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0);
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }

    /// File > Open's answer comes while the window is held for the Open window: a chosen file is
    /// read and the window given back after, a file that cannot be read gives it back too, and so
    /// does Cancel (an outside review of 2026-12-12, finding 3: a chosen file left the window
    /// disabled for good). No Notepad window here: the hold is the flag alone.
    #[test]
    fn the_open_windows_answer_always_gives_the_window_back() {
        let dir = std::env::temp_dir().join("bevel95-notepad-open-test");
        std::fs::create_dir_all(&dir).unwrap();
        // (Not ".txt" names: `install::tests::remove_knows_every_data_file` takes those for data files.)
        let file = dir.join("a.text");
        std::fs::write(&file, b"some words\r\n").unwrap();
        let cases = [("a file chosen", Some(file.to_string_lossy().into_owned())), ("a file gone", Some(dir.join("gone.text").to_string_lossy().into_owned())), ("Cancel", None)];
        for (what, chosen) in cases {
            hold(true);
            let reads = chosen.is_some();
            chosen_to_open(chosen);
            if reads {
                assert!(off_thread::waiting(), "{what}: the file is being read");
            }
            answers_in();
            assert!(!busy(), "{what}: the window is given back");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A read-only file's own file is found by Save As under another spelling too (an outside review
    /// of 2026-12-12, finding 12: only the spelling was compared): the same file through ".." here,
    /// as through a junction; a file that does not exist, or another file, is not it.
    #[test]
    fn save_as_finds_a_read_only_files_own_file_by_any_spelling() {
        let dir = std::env::temp_dir().join("bevel95-notepad-same-file-test");
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        let own = dir.join("own.text");
        std::fs::write(&own, b"bytes that would not come back").unwrap();
        let other = dir.join("other.text");
        std::fs::write(&other, b"x").unwrap();
        let s = |p: std::path::PathBuf| p.to_string_lossy().into_owned();
        let own_s = s(own.clone());
        let spelled = format!("{}\\sub\\..\\own.text", dir.display());
        assert!(!bevel_core::text::same_name(&own_s, &spelled), "the names differ");
        // As the window has it: the stamp taken by the reading (none here: the path is asked).
        assert_eq!(may_be_same_file(&own_s, None, &spelled), SameFile::Same, "the same file by another spelling");
        assert_eq!(may_be_same_file(&own_s, None, &own_s), SameFile::Same);
        assert_eq!(may_be_same_file(&own_s, None, &s(other.clone())), SameFile::Other, "another file");
        assert_eq!(may_be_same_file(&own_s, None, &s(dir.join("new.text"))), SameFile::Other, "a new file");
        // Held by another program: not known, and said so, not "opened read-only" (a review of
        // round 1 of the repairs after an outside review of 2026-12-12).
        {
            use std::os::windows::fs::OpenOptionsExt;
            let _h = std::fs::OpenOptions::new().read(true).share_mode(0).open(&other).unwrap();
            assert_eq!(may_be_same_file(&own_s, None, &s(other.clone())), SameFile::CannotTell);
            let words = protected_refusal(SameFile::CannotTell, "C:\\x\\other.text").unwrap();
            assert!(words.contains("cannot read") && !words.contains("was opened read-only, so"));
        }
        assert_eq!(protected_refusal(SameFile::Other, "x"), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The fifth round's item 2: a file opened read-only is renamed, and then moved, by another
    /// program while Notepad shows it; Save As to its new name is still refused. The file is read
    /// by Notepad's own reading (`read_file`, which takes the stamp from its handle, as File > Open
    /// does), then renamed on the disk; Save As's check goes by that stamp. Before, the check read
    /// the identity again by the old path, found nothing there and allowed the overwrite.
    #[test]
    fn a_read_only_file_renamed_meanwhile_is_still_not_saved_over() {
        let dir = std::env::temp_dir().join("bevel95-notepad-renamed-test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("elsewhere")).unwrap();
        let s = |p: &std::path::Path| p.to_string_lossy().into_owned();
        let own = dir.join("own.text");
        // A NUL byte: decoding cannot give it back, so the file opens read-only.
        std::fs::write(&own, b"text\0more").unwrap();
        let (decoded, stamp) = read_file(&s(&own), &Ansi::cp1252()).unwrap_or_else(|_| panic!("read"));
        assert!(decoded.unfaithful.is_some(), "opened read-only");
        let opened = stamp.map(|st| (st.volume, st.index));
        assert!(opened.is_some(), "the reading noted the file's identity");
        let renamed = dir.join("renamed.text");
        std::fs::rename(&own, &renamed).unwrap();
        assert_eq!(may_be_same_file(&s(&own), opened, &s(&renamed)), SameFile::Same, "renamed: still the protected file");
        let moved = dir.join("elsewhere").join("moved.text");
        std::fs::rename(&renamed, &moved).unwrap();
        assert_eq!(may_be_same_file(&s(&own), opened, &s(&moved)), SameFile::Same, "moved: still the protected file");
        assert!(protected_refusal(SameFile::Same, &s(&moved)).is_some(), "Save As refuses it");
        // The old path itself is free now: a new file there is another file.
        assert_eq!(may_be_same_file(&s(&own), opened, &s(&own)), SameFile::Same, "the old name is still refused by its spelling");
        let other = dir.join("other.text");
        std::fs::write(&other, b"x").unwrap();
        assert_eq!(may_be_same_file(&s(&own), opened, &s(&other)), SameFile::Other, "another file may be replaced");
        assert_eq!(may_be_same_file(&s(&own), opened, &s(&dir.join("new.text"))), SameFile::Other, "a new name");
        // Without a stamp and with the original gone from its path: not told, so refused.
        assert_eq!(may_be_same_file(&s(&own), None, &s(&moved)), SameFile::CannotTell);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
