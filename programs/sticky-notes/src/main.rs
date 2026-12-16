//! Sticky Notes' Windows side. The notes themselves (text, colours, positions
//! and the note window) are `bevel_core::sticky_notes`; this host keeps the
//! collection in sticky-notes.txt in Bevel95's data folder, opens one window
//! per note where the person left it, and saves after every change. Deleting
//! a note with text in it asks first; an empty note goes quietly, as the
//! classic one did. Nothing outside the data folder is touched.
#![windows_subsystem = "windows"]

use std::cell::RefCell;
use std::path::PathBuf;
use std::ptr::null_mut;

use bevel_core::sticky_notes::{self, Note, NoteWindow, Notes, Part};
use bevel_winkit::kit::{self, Hosted, Kind};
use bevel_winkit::log::{data_dir, log};
use bevel_winkit::{look, state_file};
use bevel_winkit::util::wide;
use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromRect};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetWindowRect, MB_ICONQUESTION, MB_YESNO, MessageBoxW,
};

thread_local! {
    /// The whole collection, shared by every note window of this run.
    static NOTES: RefCell<Notes> = RefCell::new(Notes::new());
}

/// One note's window.
struct Sticky {
    form: NoteWindow,
}

impl Hosted for Sticky {
    type F = NoteWindow;

    fn form(&self) -> &NoteWindow {
        &self.form
    }
    fn form_mut(&mut self) -> &mut NoteWindow {
        &mut self.form
    }
    fn activate(part: Part) {
        match part {
            Part::New => new_note(),
            Part::Delete => delete_note(),
            Part::ResizeDone => {
                sync_note();
                kit::resize::<Sticky>();
                save();
            }
            Part::Color(_) | Part::Smaller | Part::Bigger | Part::Text | Part::ResizeCorner => {}
        }
    }
    /// Alt+F4 and the window menu's Close delete the note, as the × does.
    fn request_close() {
        delete_note();
    }
    /// A close from outside (Setup, the session ending) only closes the
    /// window; the note stays saved for the next start.
    fn close_from_outside() {
        sync_note();
        save();
        kit::close::<Sticky>();
    }
    fn session_ending(&mut self) {
        sync_from(&self.form.note);
        save();
    }
    fn closing(&mut self, hwnd: HWND) {
        // Where the note sits now, in screen pixels, for the next start.
        let mut rect = RECT::default();
        // SAFETY: our own window and a valid out-pointer.
        if unsafe { GetWindowRect(hwnd, &mut rect) } != 0 {
            self.form.note.x = rect.left;
            self.form.note.y = rect.top;
        }
        sync_from(&self.form.note);
        save();
    }
    /// Every key and click: the collection and the file follow the note.
    fn input_changed(&mut self) {
        sync_from(&self.form.note);
        save();
    }
    fn look_changed() {
        let (era, paints) = look::load();
        for hwnd in kit::windows::<Sticky>() {
            kit::scope::<Sticky, _>(hwnd, || {
                kit::with::<Sticky, _>(|sticky| sticky.form.set_era(era));
                kit::retheme_with::<Sticky>(paints.clone(), |w, h, now| on_screen((now.left, now.top), w, h));
            });
        }
    }
}

fn notes_path() -> PathBuf {
    data_dir().join("sticky-notes.txt")
}

fn save() {
    let text = NOTES.with(|notes| notes.borrow().serialize());
    if let Err(e) = state_file::save(&notes_path(), &text)
        && !state_file::is_read_only(&e)
    {
        log(&format!("Sticky Notes: could not save {}: {e}", bevel_winkit::log::path_kind(&notes_path())));
    }
}

/// Copies one note (as its window has it now) into the collection.
fn sync_from(note: &Note) {
    NOTES.with(|notes| {
        let mut notes = notes.borrow_mut();
        if let Some(kept) = notes.get_mut(note.id) {
            *kept = note.clone();
        }
    });
}

/// The current window's note into the collection (called with nothing borrowed).
fn sync_note() {
    if let Some(note) = kit::with::<Sticky, _>(|sticky| sticky.form.note.clone()) {
        sync_from(&note);
    }
}

/// Opens a window for `note` where it sits, clamped onto a screen.
fn open_note(note: Note, era: bevel_core::theme::Era, paints: bevel_winkit::kit::Look) {
    let at = (note.x, note.y);
    let kind = Kind::Program { small: Some(sticky_notes::program_icon(16)), big: Some(sticky_notes::program_icon(32)) };
    let place = |w: i32, h: i32| on_screen(at, w, h);
    if kit::open_another(kind, Sticky { form: NoteWindow::new(note, era) }, paints, place).is_none() {
        log("Sticky Notes: a note window could not be made");
    }
}

/// `+`: a fresh note cascaded from the current one, opened and saved.
fn new_note() {
    sync_note();
    let id = NOTES.with(|notes| notes.borrow_mut().add());
    let note = NOTES.with(|notes| notes.borrow().get(id).cloned());
    save();
    let (Some(note), Some(paints)) = (note, kit::look_of::<Sticky>()) else {
        return;
    };
    let era = kit::with::<Sticky, _>(|sticky| sticky.form.era()).unwrap_or(bevel_core::theme::Era::Win2000);
    open_note(note, era, paints);
}

/// `×`: delete this note, asking first when it holds text. Deleting the last
/// note ends the program; the next start opens a fresh one.
fn delete_note() {
    let Some(note) = kit::with::<Sticky, _>(|sticky| sticky.form.note.clone()) else {
        return;
    };
    if !note.is_empty() {
        let owner = kit::hwnd::<Sticky>().unwrap_or(null_mut());
        let message = wide("Delete this note?\n\nIts text will be lost.");
        // SAFETY: our own window and terminated strings that live through the call.
        let answer = unsafe { MessageBoxW(owner, message.as_ptr(), wide(sticky_notes::TITLE).as_ptr(), MB_YESNO | MB_ICONQUESTION) };
        if answer != 6 {
            // IDYES
            return;
        }
    }
    NOTES.with(|notes| {
        notes.borrow_mut().delete(note.id);
    });
    save();
    kit::close::<Sticky>();
}

/// The part of the screen a window may use, of the screen nearest `wanted`.
fn work_area(wanted: &RECT) -> RECT {
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    // SAFETY: a valid rectangle and out-pointer.
    if unsafe { GetMonitorInfoW(MonitorFromRect(wanted, MONITOR_DEFAULTTONEAREST), &mut info) } == 0 {
        return look::main_screen().0;
    }
    info.rcWork
}

fn on_screen(at: (i32, i32), w: i32, h: i32) -> (i32, i32) {
    let work = work_area(&RECT { left: at.0, top: at.1, right: at.0 + w, bottom: at.1 + h });
    (at.0.min(work.right - w).max(work.left), at.1.min(work.bottom - h).max(work.top))
}

fn main() {
    if bevel_winkit::log::program_start().is_none() {
        return;
    }
    bevel_winkit::shell::start_in_profile();
    bevel_winkit::log::started();
    bevel_winkit::panic::install(bevel_winkit::panic::close_windows_after);
    bevel_winkit::font::extra::install();
    look::dpi_aware();
    let (era, paints) = look::load();
    let outcome = Notes::parse(&state_file::load(&notes_path()).text().unwrap_or_default());
    if outcome.skipped_lines > 0 {
        log(&format!("Sticky Notes: {} unreadable lines in the notes file were skipped", outcome.skipped_lines));
    }
    let mut notes = outcome.notes;
    if notes.is_empty() {
        notes.add();
    }
    let all: Vec<Note> = notes.iter().cloned().collect();
    NOTES.with(|kept| *kept.borrow_mut() = notes);
    for note in all {
        open_note(note, era, paints.clone());
    }
    if kit::windows::<Sticky>().is_empty() {
        log("Sticky Notes: no note window could be made");
        return;
    }
    // The program lives while any note window does; there is no main window.
    kit::run_while(|| !kit::windows::<Sticky>().is_empty());
}
