//! Paint's File menu on the Windows side: New, Open, Save, Save As, the recent files, Exit and the
//! window's X, and a file given on the command line (decisions.md, "Paint", step 5).
//!
//! - A changed picture is never left without 98's question "Save changes to untitled?" (Yes saves
//!   first and goes on only if the save worked; No goes on; Cancel, Esc and its X stay).
//! - Windows 11's own Open and Save As windows (`winkit::file_window`) and every file read or
//!   written run on a thread of their own (`winkit::off_thread`): Paint's window never freezes on
//!   a slow drive; it is disabled meanwhile, so nothing changes the picture under a save.
//! - Saving is writing a person's file (`winkit::document::write_document`): under a temporary
//!   name in the same folder, then put in place by Windows' ReplaceFileW (the old file's
//!   attributes, permissions and streams kept), so a failed save leaves the old file whole. Over
//!   an existing file only after Windows' own Save As window asked, or Save to a 24-bit bitmap
//!   Paint opened or saved (a JPEG, PNG, GIF or another bitmap goes to Save As). A file that
//!   could not be read never becomes a blank picture: the picture shown stays and a message says
//!   why.
//! - The log gets no file names (the log's rule).

use std::cell::{Cell, RefCell};
use std::path::Path;

use bevel_core::paint_app::question::{Answer, Part as QPart, SaveQuestion};
use bevel_core::paint_app::{bmp, file};
use bevel_winkit::confirm::{self, Place};
use bevel_winkit::file_window::{self, Ask};
use bevel_winkit::kit::{self, Hosted, Kind};
use bevel_winkit::log::log;
use bevel_winkit::picture_file::{self, Refused};
use bevel_winkit::document::{self, Refusal};
use bevel_winkit::off_thread;
use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetWindowRect, SetWindowTextW};

use crate::Paint;

/// What comes after the picture is left (once saved or not).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum After {
    New,
    Open,
    OpenPath(String),
    Exit,
}

thread_local! {
    /// What waits for the open question's answer.
    static ASKED: RefCell<Option<After>> = const { RefCell::new(None) };
    /// A file window, a reading or a saving is under way: other file commands wait.
    static BUSY: Cell<bool> = const { Cell::new(false) };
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
    /// Gone without an answer (Alt+F4, Paint closing): nothing of it is done.
    fn closed(&mut self) {
        ASKED.with(|a| a.borrow_mut().take());
    }
}

fn hwnd() -> Option<HWND> {
    kit::hwnd::<Paint>()
}

/// The place for a question or message: over Paint, in the middle of its screen's work area.
fn place() -> Option<Place> {
    let owner = hwnd()?;
    let look = kit::look_of::<Paint>()?;
    let era = kit::with::<Paint, _>(|p| p.form.era)?;
    Some(Place { look, era, kind: Kind::Dialog { owner }, work: crate::work_area(&window_rect(owner)) })
}

fn window_rect(hwnd: HWND) -> RECT {
    let mut r = RECT::default();
    // SAFETY: our own window and a local out-rectangle.
    unsafe { GetWindowRect(hwnd, &mut r) };
    r
}

/// Paint's message box: the look's error picture, `text` and OK.
pub(crate) fn message(text: &str) {
    if let Some(place) = place() {
        confirm::show_message(place, "Paint", text);
    }
}

/// The window's own title follows the picture's name (the taskbar shows it).
pub fn show_title() {
    let (Some(hwnd), Some(title)) = (hwnd(), kit::with::<Paint, _>(|p| bevel_winkit::util::wide(bevel_core::kit::Form::title(&p.form)))) else {
        return;
    };
    // SAFETY: our own window and a NUL-terminated title.
    unsafe { SetWindowTextW(hwnd, title.as_ptr()) };
}

/// Paint's window takes no input while a file window, a reading or a saving runs.
fn hold(busy: bool) {
    BUSY.with(|b| b.set(busy));
    if let Some(hwnd) = hwnd() {
        off_thread::hold_window(hwnd, busy);
    }
}

fn busy() -> bool {
    BUSY.with(Cell::get)
}

/// Leaves the picture for `after`: when it changed, 98's question first.
pub fn leave_then(after: After, by_keyboard: bool) {
    if busy() || !kit::windows::<Asking>().is_empty() {
        return;
    }
    let Some((modified, text)) = kit::with::<Paint, _>(|p| (p.form.modified(), p.form.save_question())) else { return };
    if !modified {
        go(after);
        return;
    }
    let Some(place) = place() else { return };
    let form = SaveQuestion::new(place.era, &text, by_keyboard);
    let work = place.work;
    ASKED.with(|a| *a.borrow_mut() = Some(after));
    let opened = kit::open_as(place.kind, Asking { form }, place.look, |w, h| {
        (work.left + (work.right - work.left - w) / 2, work.top + (work.bottom - work.top - h) / 2)
    });
    if opened.is_none() {
        log("Paint: the question could not open; the picture stays");
        ASKED.with(|a| a.borrow_mut().take());
    }
}

/// Goes on to `after` (the picture saved, or not to be).
fn go(after: After) {
    match after {
        After::New => {
            kit::update::<Paint>(|p| p.form.new_picture());
            show_title();
        }
        After::Open => open_window(),
        After::OpenPath(path) => read(path),
        After::Exit => crate::really_close(),
    }
}

/// What the file windows ask: over Paint, in the last picture's folder.
fn ask(title: &str, kinds: &[(&str, &str)], name: &str, extension: Option<&str>) -> Option<Ask> {
    let owner = hwnd()?;
    let folder = kit::with::<Paint, _>(|p| p.settings.folder.clone()).flatten();
    Some(Ask {
        title: title.into(),
        kinds: kinds.iter().map(|&(a, b)| (a.into(), b.into())).collect(),
        folder,
        name: name.into(),
        extension: extension.map(Into::into),
        over: window_rect(owner),
    })
}

/// File > Open: Windows' Open window, then the file read.
fn open_window() {
    let Some(ask) = ask("Open", &file::OPEN_KINDS, "", None) else { return };
    hold(true);
    let started = off_thread::run("paint open window", move || file_window::open(&ask), |chosen| match chosen {
        Some(path) => read(path),
        None => hold(false),
    });
    if !started {
        hold(false);
    }
}

/// Reads the picture at `path` (Bevel95's reader: BMP, JPEG, PNG, GIF) on a thread of its own;
/// a picture larger than 4096 x 4096 or unreadable is refused with a plain message, and the
/// picture shown stays.
pub fn read(path: String) {
    read_as(path, false);
}

/// Edit > Paste From...: Windows' Open window, then the picture read and pasted as a floating
/// selection (Paint's own reader, its limits and messages as Open's).
pub fn paste_from() {
    if busy() {
        return;
    }
    let Some(ask) = ask("Paste From", &file::OPEN_KINDS, "", None) else { return };
    hold(true);
    let started = off_thread::run("paint paste-from window", move || file_window::open(&ask), |chosen| match chosen {
        Some(path) => read_as(path, true),
        None => hold(false),
    });
    if !started {
        hold(false);
    }
}

/// Edit > Copy To...: Windows' Save As window, then the selection written as 98's 24-bit bitmap
/// (through the same whole-file writing as Save); the picture's own file and title stay.
pub fn copy_to() {
    if busy() {
        return;
    }
    let Some(bytes) = kit::with::<Paint, _>(|p| p.form.selection_content().map(|s| bmp::write24(&s))).flatten() else { return };
    let Some(ask) = ask("Copy To", &file::SAVE_KINDS, "", Some("bmp")) else { return };
    hold(true);
    // As Save As: an existing file that is not a bitmap (or cannot be read to tell) is never written
    // over with one (an outside review of 2026-12-12, finding 16: Copy To wrote a bitmap into any
    // file the person confirmed, a photo among them). Read on the window's thread of its own.
    // What the name holds right after the window closed (`document::look_at_chosen`, fifth round,
    // item 3): a new name is written only as a new file, an existing one only while unchanged.
    let work = move || file_window::save(&ask).map(|p| (looked_at(&p), p));
    let started = off_thread::run("paint copy-to window", work, move |chosen| {
        let Some((looked, path)) = chosen else { return hold(false) };
        let found = match may_write(&path, looked) {
            Ok(found) => found,
            Err(words) => {
                hold(false);
                log("Paint: Copy To onto a name Windows cannot keep, or an existing file that is not a bitmap (or cannot be read just now), was refused");
                return message(&words);
            }
        };
        let writing = path.clone();
        let started = off_thread::run(
            "paint copy to",
            move || document::write_chosen(Path::new(&writing), &bytes, found),
            move |result| {
                hold(false);
                let _ = committed(&path, result, "a selection");
            },
        );
        if !started {
            hold(false);
        }
    });
    if !started {
        hold(false);
    }
}

/// Reads the picture at `path`: opened as the picture, or (`paste`) pasted as a selection.
fn read_as(path: String, paste: bool) {
    hold(true);
    let reading = path.clone();
    let started = off_thread::run(
        "paint read",
        move || {
            // Whether Save may write the picture back (a plain 24-bit bitmap), and the picture,
            // refused by its size before it is decoded.
            let bytes = picture_file::load_file(Path::new(&reading))?;
            let plain = picture_file::is_plain_bmp24(&bytes);
            // A bitmap's own print size, kept on Save and Save As (an outside audit of 2026-12-03).
            let resolution = bmp::resolution_of(&bytes).unwrap_or(bmp::Resolution::DEFAULT);
            picture_file::read_owned_within(std::borrow::Cow::Owned(bytes), bevel_core::paint_app::settings::MAX_SIDE).map(|p| (p, plain, resolution))
        },
        move |result| {
            hold(false);
            let refused = match result {
                Ok((picture, plain, resolution)) => match file::canvas_of(picture.width, picture.height, &picture.pixels) {
                    Some(canvas) if paste => {
                        kit::update::<Paint>(|p| {
                            p.form.paste_picture(canvas);
                            p.settings.folder = file::folder_of(&path);
                        });
                        return;
                    }
                    Some(canvas) => {
                        kit::update::<Paint>(|p| {
                            p.form.opened(canvas, &path, plain);
                            p.form.resolution = resolution;
                            p.settings.folder = file::folder_of(&path);
                        });
                        show_title();
                        return;
                    }
                    None => Refused::TooLarge,
                },
                Err(why) => why,
            };
            match refused {
                Refused::TooLarge => {
                    log("Paint: a picture larger than Paint takes was not opened");
                    message(file::TOO_LARGE);
                }
                Refused::Unreadable => {
                    log("Paint: a file could not be read as a picture; the picture shown stays");
                    message(file::CANNOT_READ);
                }
            }
        },
    );
    if !started {
        hold(false);
    }
}

/// File > Save: to the picture's file when Paint may write it back (a plain 24-bit bitmap, or a
/// file Paint saved), else through Save As, as if the picture had no file (a JPEG, PNG, GIF or
/// another bitmap is never overwritten with a 24-bit bitmap: the review of 2026-12-01, 1); then
/// `after`.
pub fn save(after: Option<After>) {
    if busy() {
        return;
    }
    match kit::with::<Paint, _>(|p| p.form.save_in_place().then(|| p.form.path.clone()).flatten()).flatten() {
        Some(path) => write(path, after, None),
        None => save_as(after),
    }
}

/// File > Save As: Windows' Save As window (it adds ".bmp" when no extension is typed and asks
/// itself before a file that exists is chosen); the path used exactly as it comes back; then the
/// picture written, then `after`.
pub fn save_as(after: Option<After>) {
    if busy() {
        return;
    }
    let name = kit::with::<Paint, _>(|p| p.form.save_as_name()).unwrap_or_default();
    let Some(ask) = ask("Save As", &file::SAVE_KINDS, &name, Some("bmp")) else { return };
    hold(true);
    // Whether the chosen file exists and is not a bitmap (its name's ending, or its bytes) is read
    // on the window's thread of its own, not Paint's.
    // And what the name holds right after the window closed (`document::look_at_chosen`, fifth
    // round, item 3): the write then makes only a new file, or replaces only that version.
    let work = move || file_window::save(&ask).map(|p| (looked_at(&p), p));
    let started = off_thread::run("paint save window", work, move |chosen| match chosen {
        // A name Windows cannot keep, an existing file of another kind (a photo's own name typed
        // in) or one that cannot be read just now: refused (`may_write`).
        Some((looked, path)) => match may_write(&path, looked) {
            Err(words) => {
                hold(false);
                log("Paint: Save As onto a name Windows cannot keep, or an existing file that is not a bitmap (or cannot be read just now), was refused");
                message(&words);
            }
            Ok(found) => write(path, after, Some(found)),
        },
        None => hold(false),
    });
    if !started {
        hold(false);
    }
}

/// What Save As and Copy To read of the chosen name on the Save As window's own thread: what kind
/// of file is there (`not_a_bitmap`) and what the write may expect (`document::look_at_chosen`).
fn looked_at(path: &str) -> (Target, document::Chosen) {
    (not_a_bitmap(Path::new(path)), document::look_at_chosen(Path::new(path)))
}

/// Whether Paint may write a bitmap at `path` as the Save As window gave it (`looked`: `looked_at`):
/// a name Windows cannot keep (the review of 2026-12-01, 6), an existing file of another kind or
/// one that cannot be read just now (the review of 2026-12-02, finding 12; an outside review of
/// 2026-12-12, finding 16) is refused with its words; else what the write expects at the name
/// (`document::write_chosen`). Save As and Copy To both decide here.
fn may_write(path: &str, looked: (Target, document::Chosen)) -> Result<document::Chosen, String> {
    if document::bad_name(path) {
        return Err(file::bad_name(path));
    }
    match refusal(looked.0, path) {
        Some(words) => Err(words),
        None => Ok(looked.1),
    }
}

/// What is at `path`: nothing, a bitmap, or a file that is not one: its name does not end in .bmp or .dib,
/// or its first bytes are not a bitmap's ("BM"), as Open judges a file by its bytes. A file that
/// exists but cannot be opened to tell is never written over on a guess, and is its own answer
/// (`Target::CannotTell`); only a missing file is free (an outside review of 2026-12-12, finding 16).
fn not_a_bitmap(path: &Path) -> Target {
    use std::io::Read;
    if path.is_dir() {
        return Target::OtherKind;
    }
    let mut f = match std::fs::File::open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Target::Free,
        // Held by another program just now (or not readable): never written over on a guess, and
        // said so truly (a review of round 1 of the repairs after an outside review of 2026-12-12).
        Err(_) => return Target::CannotTell,
    };
    let named = path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("bmp") || e.eq_ignore_ascii_case("dib"));
    let mut head = [0u8; 2];
    let bitmap = f.read_exact(&mut head).is_ok() && &head == b"BM";
    if named && bitmap { Target::Bitmap } else { Target::OtherKind }
}

/// What Save As and Copy To find at the chosen name (`not_a_bitmap`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
    /// No file there.
    Free,
    /// A bitmap: written over (Windows' Save As window asked first).
    Bitmap,
    /// A file of another kind, or a folder: never written over.
    OtherKind,
    /// A file that cannot be opened to tell just now (another program holds it): not written.
    CannotTell,
}

/// What Paint says when the chosen file cannot be read to tell what it is (Bevel95's words,
/// PROVISIONAL).
fn cannot_tell_words(path: &str) -> String {
    let name = Path::new(path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    format!("Paint cannot read {name} just now (another program may have it open), so it cannot tell whether it is a bitmap and does not write over it.\n\nTry again in a moment, or save the picture under another name.")
}

/// The refusal's words for `target` at `path`, or None when Paint may write there.
fn refusal(target: Target, path: &str) -> Option<String> {
    match target {
        Target::Free | Target::Bitmap => None,
        Target::OtherKind => Some(other_kind_words(path)),
        Target::CannotTell => Some(cannot_tell_words(path)),
    }
}

/// What Paint says when Save As names an existing file of another kind (Bevel95's words).
fn other_kind_words(path: &str) -> String {
    let p = Path::new(path);
    let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let stem = p.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    format!("Paint saves pictures as 24-bit bitmaps, and {name} is a file of another kind, so Paint does not write over it.\n\nSave the picture under another name, such as {stem}.bmp.")
}

/// Writes the picture as 98's 24-bit bitmap to `path` (a temporary name, then put in place);
/// on success the title names it, it is unchanged from now on, and `after` follows; on a failure
/// the old file is as it was, a message says so, and `after` does not follow. `chosen`: Save As's
/// look at the name when its window closed (`document::write_chosen`); None for Save in place.
fn write(path: String, after: Option<After>, chosen: Option<document::Chosen>) {
    // Everything unfinished is ended first (a Polygon, a Curve, a floating selection, a text box):
    // the file has what the window shows.
    // With the picture's own print size: an opened bitmap's as its file had it, else 96 dpi.
    let Some(bytes) = kit::with::<Paint, _>(|p| {
        p.form.finish_all();
        bmp::write24_at(&p.form.picture, p.form.resolution)
    }) else {
        return;
    };
    kit::update::<Paint>(|_| {});
    hold(true);
    let writing = path.clone();
    let started = off_thread::run(
        "paint save",
        move || match chosen {
            Some(found) => document::write_chosen(Path::new(&writing), &bytes, found),
            None => match document::write_document(Path::new(&writing), &bytes) {
                Ok(()) => document::Commit::Saved(None),
                Err(r) => document::Commit::Refused(r),
            },
        },
        move |result| {
            hold(false);
            if committed(&path, result, "a picture") {
                kit::update::<Paint>(|p| {
                    p.form.saved_as(&path);
                    p.settings.folder = file::folder_of(&path);
                });
                show_title();
                if let Some(after) = after {
                    go(after);
                }
            }
        },
    );
    if !started {
        hold(false);
    }
}

/// What a save came to (`result`), said when it is not saved: true when the file holds the bytes
/// (a version another program wrote at the very last moment is kept beside it, and said).
fn committed(path: &str, result: document::Commit, what: &str) -> bool {
    let name = Path::new(path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    match result {
        document::Commit::Saved(_) => true,
        document::Commit::SavedBesideAChange { kept, .. } => {
            message(&format!(
                "Another program changed the {name} file just as Paint saved it. Your picture is saved under that name, and the other program's version is kept beside it as '{kept}'."
            ));
            true
        }
        document::Commit::Refused(why) => {
            refused(path, why, what);
            false
        }
        // Bevel95's own words (PROVISIONAL): Windows' Save As window asked about what was there
        // while it was open; what came after it closed is never written over.
        document::Commit::Appeared => {
            log(&format!("Paint: {what} was not written: another program made a file of the chosen name after Save As closed"));
            message(&format!("Another program made a file named {name} after you chose that name, so Paint has not written over it.\n\nChoose the name again to decide whether to replace it."));
            false
        }
        document::Commit::Changed => {
            log(&format!("Paint: {what} was not written: the chosen file changed after Save As closed"));
            message(&format!("The {name} file was changed by another program after you chose it, so Paint has not written over it.\n\nChoose the name again."));
            false
        }
        document::Commit::Unknown => {
            log(&format!("Paint: {what} was not written: the chosen file could not be read just now"));
            message(&cannot_tell_words(path));
            false
        }
    }
}

/// A save refused or failed: the log (no name) and the plain message; the file is as it was.
fn refused(path: &str, why: Refusal, what: &str) {
    match why {
        Refusal::ReadOnly => message(&file::read_only(path)),
        Refusal::SeveralNames => {
            log(&format!("Paint: {what} was not saved over a file with several names (hard links)"));
            message(&file::several_names(path));
        }
        Refusal::BadName => message(&file::bad_name(path)),
        Refusal::Failed(code) => {
            log(&format!("Paint: {what} could not be saved (error {code:?}); the file on the disk is as it was"));
            message(file::CANNOT_SAVE);
        }
        // Windows left neither copy under the name: both kept beside it, both named (the review of
        // 2026-12-02, finding 2).
        Refusal::Parted { old, new } => {
            log(&format!("Paint: {what} went wrong part way; both copies are kept beside the name"));
            let name = path.rsplit(['\\', '/']).next().unwrap_or(path);
            message(&Refusal::parted_words(name, &old, &new));
        }
    }
}

/// A reading or saving thread stopped inside Paint (a panic, logged by the panic rule without its
/// message): the window is given back, the picture shown stays and a message says so, so the
/// picture can still be saved (the review of 2026-12-01, 7).
pub fn work_failed() {
    hold(false);
    message(file::WORK_FAILED);
}

/// A file given on the command line ("Open with", a double-click on a picture): opened at the
/// start. Made whole against the folder Paint was started in, before the working folder becomes
/// the profile (the review of 2026-12-01, 8).
pub fn from_command_line() -> Option<String> {
    // A path that is not text is no path to keep (never a lossy one).
    let arg = std::env::args_os().skip(1).filter_map(|a| a.into_string().ok()).find(|a| !a.starts_with("--") && !a.is_empty())?;
    std::path::absolute(&arg).ok().and_then(|p| p.into_os_string().into_string().ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The review of 2026-12-02, finding 12: Save As writes a bitmap only into a new name or an
    /// existing bitmap (by its name's ending and its bytes).
    #[test]
    fn save_as_writes_only_over_a_bitmap() {
        let dir = bevel_winkit::log::data_dir().join("paint-tests").join("save-as");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = |name: &str, bytes: &[u8]| {
            let p = dir.join(name);
            std::fs::write(&p, bytes).unwrap();
            p
        };
        assert_eq!(not_a_bitmap(&dir.join("new.bmp")), Target::Free, "a new name");
        assert_eq!(not_a_bitmap(&dir.join("new.jpg")), Target::Free, "a new name of any kind");
        assert_eq!(not_a_bitmap(&file("old.bmp", b"BM rest")), Target::Bitmap);
        assert_eq!(not_a_bitmap(&file("old.DIB", b"BM rest")), Target::Bitmap);
        assert_eq!(not_a_bitmap(&file("holiday.jpg", b"\xFF\xD8\xFF")), Target::OtherKind);
        assert_eq!(not_a_bitmap(&file("photo.bmp", b"\xFF\xD8\xFF")), Target::OtherKind, "a JPEG named .bmp: judged by its bytes");
        assert_eq!(not_a_bitmap(&file("odd.jpg", b"BM rest")), Target::OtherKind, "a .jpg name is never written as a bitmap");
        assert!(other_kind_words("C:\\x\\holiday.jpg").contains("holiday.bmp"));
        // An outside review of 2026-12-12, finding 16 (the check Copy To now shares): a file that
        // exists but cannot be opened to tell is never taken for a free name.
        let held = file("held.bmp", b"BM rest");
        {
            use std::os::windows::fs::OpenOptionsExt;
            let _h = std::fs::OpenOptions::new().read(true).share_mode(0).open(&held).unwrap();
            assert_eq!(not_a_bitmap(&held), Target::CannotTell, "held by another program: not known, not written over");
            // Said truly (a review of round 1 of the repairs after an outside review of
            // 2026-12-12): not "a file of another kind".
            let words = refusal(Target::CannotTell, &held.to_string_lossy()).unwrap();
            assert!(words.contains("cannot read held.bmp just now") && !words.contains("another kind"));
        }
        assert_eq!(not_a_bitmap(&held), Target::Bitmap);
        assert_eq!(not_a_bitmap(&dir), Target::OtherKind, "a folder");
        assert_eq!(refusal(Target::Bitmap, "x.bmp"), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Copy To and Save As decide by the same steps before they write a bitmap (an outside review of
    /// 2026-12-12, finding 16; the fifth round replaced a check of the source text by this): driven
    /// on real files as the two do it (`looked_at` on the window's thread, `may_write`, then
    /// `document::write_chosen`): a photo, a file held by another program and a name Windows cannot
    /// keep are refused and stay as they were; a bitmap is replaced; a new name is made, but not
    /// over a file another program made after the choice.
    #[test]
    fn copy_to_and_save_as_write_only_over_a_bitmap() {
        let dir = std::env::temp_dir().join("bevel95-paint-copy-to-test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let s = |p: &std::path::Path| p.to_string_lossy().into_owned();
        let bitmap = bmp::write24(&bevel_core::paint_app::picture::Picture::new(2, 2, 0x00FF_FFFF));
        let copy_to = |path: &str| may_write(path, looked_at(path)).map(|found| document::write_chosen(Path::new(path), &bitmap, found));
        // A photo under its own name: refused, its bytes stay.
        let photo = dir.join("photo.jpg");
        std::fs::write(&photo, b"\xFF\xD8\xFF\xE0 a photo").unwrap();
        assert!(copy_to(&s(&photo)).is_err());
        assert_eq!(std::fs::read(&photo).unwrap(), b"\xFF\xD8\xFF\xE0 a photo");
        // A file named .bmp that is not a bitmap: refused too.
        let fake = dir.join("fake.bmp");
        std::fs::write(&fake, b"not a bitmap").unwrap();
        assert!(copy_to(&s(&fake)).is_err());
        assert_eq!(std::fs::read(&fake).unwrap(), b"not a bitmap");
        // Held by another program just now: refused, said so.
        let held = dir.join("held.bmp");
        std::fs::write(&held, &bitmap).unwrap();
        {
            use std::os::windows::fs::OpenOptionsExt;
            let _h = std::fs::OpenOptions::new().read(true).share_mode(0).open(&held).unwrap();
            let words = copy_to(&s(&held)).unwrap_err();
            assert!(words.contains("cannot read"), "{words}");
        }
        // A name Windows cannot keep.
        assert!(copy_to(&s(&dir.join("CON.bmp"))).is_err());
        // A bitmap: replaced (Windows' Save As window asked).
        let old = dir.join("old.bmp");
        std::fs::write(&old, &bitmap[..]).unwrap();
        assert!(matches!(copy_to(&s(&old)), Ok(document::Commit::Saved(_))));
        // A new name: made.
        let new = dir.join("new.bmp");
        assert!(matches!(copy_to(&s(&new)), Ok(document::Commit::Saved(_))));
        assert_eq!(std::fs::read(&new).unwrap(), bitmap);
        // A new name, and another program makes the file after the choice: not written over.
        let late = dir.join("late.bmp");
        let looked = looked_at(&s(&late));
        std::fs::write(&late, b"BM another program's").unwrap();
        let found = may_write(&s(&late), looked).unwrap();
        assert_eq!(document::write_chosen(&late, &bitmap, found), document::Commit::Appeared);
        assert_eq!(std::fs::read(&late).unwrap(), b"BM another program's");
        let _ = std::fs::remove_dir_all(&dir);
    }
}