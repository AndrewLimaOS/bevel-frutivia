//! The look's own question before the owner's files are deleted (`bevel_core::delete_confirm`):
//! Confirm File Delete, Confirm Folder Delete, Confirm Multiple File Delete, before files go to
//! the Recycle Bin and before the Recycle Bin is emptied. Only Yes hands the work to Windows' file
//! machinery (`file_ops`); No, Esc and the title bar's X do nothing. Also the look's "Rename"
//! warning before a rename changes a file's extension (`RenameWarningHost`). Shared by the bar
//! (the classic desktop) and the folder windows; each says where the window goes and how it sits
//! among the others.

use std::cell::{Cell, RefCell};

use bevel_core::delete_confirm::{ConfirmWindow, Part, Question};
use bevel_core::desktop::ItemKind;
use bevel_core::rename_warning::{self, Part as WarningPart, RenameWarning};
use bevel_core::theme::Era;
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, HWND_MESSAGE, PostMessageW, RegisterClassW, WM_APP, WNDCLASSW,
};

use crate::file_ops::{self, Target};
use crate::kit::{self, Hosted, Kind, Look};
use crate::file_ops::log;
use crate::util::{rect_h, rect_w};

/// What Yes does.
enum Pending {
    Delete(Vec<Target>),
    /// Empty Recycle Bin: the ids of the items the question named, and where to ask again when
    /// the Recycle Bin holds something else at Yes (`empty_after_yes`).
    EmptyRecycleBin(Vec<String>, Option<Box<Place>>),
    /// Undo Copy: the copies still as they were made go to the Recycle Bin; then the look's
    /// message names those changed since (left), where the question was.
    UndoCopy(Vec<bevel_core::drag::Made>, Vec<bevel_core::drag::Left>, Option<Box<Place>>, Box<crate::undo::Asking>),
    /// The asker's own action (`ask_then`), carried out on this thread after Yes.
    Then(Box<dyn FnOnce()>),
    /// The asker's two actions (`ask_choice`): the first after Yes, the second after any other
    /// end (No, Esc, the X, closed without an answer).
    Choice(Box<dyn FnOnce()>, Box<dyn FnOnce()>),
}

thread_local! {
    static PENDING: RefCell<Option<Pending>> = const { RefCell::new(None) };
}

pub struct ConfirmHost {
    form: ConfirmWindow,
}

impl Hosted for ConfirmHost {
    type F = ConfirmWindow;
    fn form(&self) -> &ConfirmWindow {
        &self.form
    }
    fn form_mut(&mut self) -> &mut ConfirmWindow {
        &mut self.form
    }
    fn activate(part: Part) {
        let pending = PENDING.with(|p| p.borrow_mut().take());
        kit::close::<ConfirmHost>();
        if let Some(Pending::Choice(yes, no)) = pending {
            if part == Part::Yes {
                yes();
            } else {
                log("a question was answered No");
                no();
            }
            return;
        }
        if part != Part::Yes {
            log("the delete question was answered No");
            return;
        }
        match pending {
            Some(Pending::Delete(targets)) => file_ops::delete(targets),
            Some(Pending::EmptyRecycleBin(asked, again)) => empty_after_yes(asked, again),
            Some(Pending::UndoCopy(take, left, place, asking)) => {
                crate::undo::delete_copies(take, !left.is_empty(), *asking);
                if let Some(place) = place.filter(|_| !left.is_empty()).map(|p| *p) {
                    let (title, text) = bevel_core::drag::copies_left(place.era, &left);
                    show_message(place, &title, &text);
                }
            }
            Some(Pending::Then(yes)) => yes(),
            Some(Pending::Choice(..)) | None => {}
        }
    }
    fn request_close() {
        Self::activate(Part::No);
    }
    fn closed(&mut self) {
        drop_pending();
    }
}

/// A question closed without an answer: its action goes with it; a choice's other action
/// (`ask_choice`) is carried out, as after No.
fn drop_pending() {
    if let Some(Pending::Choice(_, no)) = PENDING.with(|p| p.borrow_mut().take()) {
        no();
    }
}

/// A new question's action takes the place of an open one's: the open question is closed first
/// (`close_open`, whose `closed` drops its own action), and only then is the new action stored.
/// The other way round, the closing took the new action and the new question's Yes did nothing
/// (the safety review of 2026-11-18, C1).
fn take_over(pending: Pending, close_open: impl FnOnce()) {
    close_open();
    PENDING.with(|p| *p.borrow_mut() = Some(pending));
}

/// Where a question goes and how it sits: the program's look, the window kind (the bar's own
/// windows stay above all; a folder window's question belongs to that window) and the screen's
/// work area it is centered in.
pub struct Place {
    pub look: Look,
    pub era: Era,
    pub kind: Kind,
    pub work: RECT,
}

impl Place {
    /// The same place for a second window (a message after a question); None for a program's
    /// own main window kinds, which carry pictures (no question goes there).
    fn again(&self) -> Option<Place> {
        let kind = match self.kind {
            Kind::Tool => Kind::Tool,
            Kind::Dialog { owner } => Kind::Dialog { owner },
            Kind::Owned { owner } => Kind::Owned { owner },
            Kind::Program { .. } | Kind::ResizableProgram { .. } => return None,
        };
        Some(Place { look: self.look.clone(), era: self.era, kind, work: self.work })
    }
}

/// Opens the question in the middle of the work area. Under the XP style a question that sends to
/// the Recycle Bin shows it as it is, full or empty: read on a thread of its own first, as for
/// Empty Recycle Bin (`ask_empty`).
fn ask(place: Place, question: Question, pending: Pending, by_keyboard: bool) {
    if !(place.look.theme.colors.luna && question.to_bin()) {
        return open(place, question, pending, by_keyboard, false);
    }
    let started = crate::off_thread::run("recycle bin picture", file_ops::recycle_bin_count, move |n: i64| {
        open(place, question, pending, by_keyboard, n > 0);
    });
    if !started {
        log("a delete question: the Recycle Bin could not be read off the window's thread; no question");
    }
}

fn open(place: Place, question: Question, pending: Pending, by_keyboard: bool, bin_full: bool) {
    take_over(pending, kit::close::<ConfirmHost>);
    let mut form = ConfirmWindow::new(place.era, question, by_keyboard);
    form.bin_full = bin_full;
    let work = place.work;
    let opened = kit::open_as(place.kind, ConfirmHost { form }, place.look, |w, h| {
        (work.left + (rect_w(&work) - w) / 2, work.top + (rect_h(&work) - h) / 2)
    });
    if opened.is_none() {
        drop_pending();
    }
}

/// Delete on the selected icons: the look's question for one file, one folder or several items.
/// The look's own icons are never deleted (their menus have no Delete; a key leaves them out).
pub fn ask_delete(place: Place, targets: Vec<Target>, by_keyboard: bool) {
    let files: Vec<Target> = targets.into_iter().filter(|t| t.is_file()).collect();
    let question = match files.as_slice() {
        [] => return,
        [one] if one.kind == ItemKind::Folder => Question::Folder(one.name.clone()),
        [one] => Question::File(one.name.clone()),
        several => Question::Several(several.len()),
    };
    ask(place, question, Pending::Delete(files), by_keyboard);
}

/// The look's question `question`; Yes carries out `yes` (on this thread, after the window has
/// closed; it should check once more that what it acts on is still what the question named), No,
/// Esc and the X do nothing.
pub fn ask_then(place: Place, question: Question, by_keyboard: bool, yes: Box<dyn FnOnce()>) {
    ask(place, question, Pending::Then(yes), by_keyboard);
}

/// The look's question `question`; Yes carries out `yes`, every other end carries out `no`: No,
/// Esc, the X, and a close without an answer (`close_asked`, a new question in its place). Both
/// run on this thread, `no` possibly while a window is being closed: it should only post what is
/// to be done (the bar's Size question, which posts its answer to the bar).
pub fn ask_choice(place: Place, question: Question, by_keyboard: bool, yes: Box<dyn FnOnce()>, no: Box<dyn FnOnce()>) {
    ask(place, question, Pending::Choice(yes, no), by_keyboard);
}

/// Closes the open question if it is an asker's own (`ask_then`, `ask_choice`), without an
/// answer: its action is dropped first, so nothing of it is done (a choice's `no` is). A question
/// of another kind (Delete, Empty Recycle Bin, Undo Copy) is left open. For the bar at its end and
/// at a change of look or colors (the second review before 0.1.2, B2: Quick Launch's questions
/// outlived the bar and its look).
pub fn close_asked() {
    if !PENDING.with(|p| matches!(*p.borrow(), Some(Pending::Then(_) | Pending::Choice(..)))) {
        return;
    }
    drop_pending();
    log("a question was closed without an answer (its program closed it); nothing was done");
    kit::close::<ConfirmHost>();
}

/// Empty Recycle Bin: the look's question (one item by its name, several by their number). The
/// Recycle Bin is read on a thread of its own, never on the window's (the audit of 2026-12-02,
/// finding 6: it read every drive letter there, and a network drive whose server is away held the
/// bar or the desktop for its network timeout); the question comes when the answer is in.
///
/// The question remembers the ids of the items it named; at Yes the Recycle Bin is read again and
/// emptied only when it holds exactly those (`recycle::empty_if_unchanged`, as the Recycle Bin's own
/// window does); if anything came, went or was replaced while the question was open, nothing is
/// emptied and the question is asked again with what it holds now; a Recycle Bin that cannot be
/// read stops (an outside review of 2026-12-12, finding 1: the desktop's Yes emptied whatever the
/// Recycle Bin held by then, every drive's).
pub fn ask_empty(place: Place, by_keyboard: bool) {
    // Read whole or not at all (an outside review of 2026-12-12, fifth round, item 1): a question
    // asked about part of the Recycle Bin is never the ground for emptying it.
    let started = crate::off_thread::run("recycle bin question", crate::recycle::read_whole, move |items: Option<Vec<crate::recycle::BinItem>>| {
        match items {
            Some(items) => ask_empty_items(place, items.into_iter().map(|b| (b.id, b.name)).collect(), by_keyboard),
            None => {
                log("Empty Recycle Bin: the Recycle Bin could not be read whole; no question, the message instead");
                show_message(place, crate::recycle::UNREAD_TITLE, crate::recycle::UNREAD_TEXT);
            }
        }
    });
    if !started {
        log("Empty Recycle Bin: the Recycle Bin could not be read off the window's thread; no question");
    }
}

/// The question naming `items` (ids and names); nothing to ask when there are none.
fn ask_empty_items(place: Place, items: Vec<(String, String)>, by_keyboard: bool) {
    let Some(question) = empty_question(&items) else { return };
    let asked = items.into_iter().map(|(id, _)| id).collect();
    let again = place.again().map(Box::new);
    ask(place, question, Pending::EmptyRecycleBin(asked, again), by_keyboard);
}

/// The question for a Recycle Bin holding `items` (ids and names): one by its name, several by
/// their number; None when it is empty.
fn empty_question(items: &[(String, String)]) -> Option<Question> {
    match items {
        [] => None,
        [(_, name)] => Some(Question::EmptyOne(name.clone())),
        many => Some(Question::EmptySeveral(many.len())),
    }
}

/// What Yes to Empty Recycle Bin runs on a file job's thread: the real one reads the Recycle Bin
/// again and empties it only when unchanged; the tests put a fake in its place and never empty
/// this PC's.
type EmptyJob = fn(&[String]) -> crate::recycle::EmptyAnswer;

fn real_empty_job(asked: &[String]) -> crate::recycle::EmptyAnswer {
    crate::recycle::empty_if_unchanged(asked, 0)
}

thread_local! {
    static EMPTY_JOB: Cell<EmptyJob> = const { Cell::new(real_empty_job) };
}

/// Yes to Empty Recycle Bin: on a counted file job's thread, emptied only if the Recycle Bin still
/// holds exactly `asked`; changed: the question again (where `again` says) with what it holds now.
fn empty_after_yes(asked: Vec<String>, again: Option<Box<Place>>) {
    let job = EMPTY_JOB.with(Cell::get);
    let started = file_ops::on_thread_then(
        "desktop empty bin",
        move || {
            let answer = job(&asked);
            if matches!(answer, crate::recycle::EmptyAnswer::Emptied(_)) {
                crate::undo::after_bin_change();
            }
            answer
        },
        move |answer| match (answer, again) {
            (crate::recycle::EmptyAnswer::Changed(now), Some(place)) => ask_empty_items(*place, now, false),
            (crate::recycle::EmptyAnswer::Unread, Some(place)) => show_message(*place, crate::recycle::UNREAD_TITLE, crate::recycle::UNREAD_TEXT),
            _ => {}
        },
    );
    if !started {
        log("Empty Recycle Bin: not started; nothing emptied");
    }
}

thread_local! {
    /// The extension warning was answered (so its closing does not answer No a second time).
    static WARNING_ANSWERED: Cell<bool> = const { Cell::new(false) };
    /// Who hears the answer of the warning that is open.
    static WARNING_ANSWER: Cell<Option<fn(bool)>> = const { Cell::new(None) };
}

/// The look's "Rename" message box before a rename changes a file's extension
/// (`bevel_core::rename_warning`). Its answer goes to the function given to `ask_rename` (the
/// rename box waits under it): Yes renames, No opens the box again.
pub struct RenameWarningHost {
    form: RenameWarning,
}

impl RenameWarningHost {
    fn answer(yes: bool) {
        if WARNING_ANSWERED.with(|a| a.replace(true)) {
            return;
        }
        log(if yes { "the extension warning was answered Yes" } else { "the extension warning was answered No" });
        if let Some(answered) = WARNING_ANSWER.with(Cell::take) {
            answered(yes);
        }
    }
}

impl Hosted for RenameWarningHost {
    type F = RenameWarning;
    fn form(&self) -> &RenameWarning {
        &self.form
    }
    fn form_mut(&mut self) -> &mut RenameWarning {
        &mut self.form
    }
    fn activate(part: WarningPart) {
        if part == WarningPart::Close {
            return; // grayed, as in Windows' message box
        }
        Self::answer(part == WarningPart::Yes);
        kit::close::<RenameWarningHost>();
    }
    /// Alt+F4 does nothing in a Yes/No message box.
    fn request_close() {}
    /// Gone without an answer (the program closing): the rename box opens again, nothing renamed.
    fn closed(&mut self) {
        Self::answer(false);
    }
}

/// Whether an extension warning is open and waiting for its answer (a second rename's question
/// then waits: `ask_rename`).
pub fn rename_warning_waiting() -> bool {
    WARNING_ANSWER.with(Cell::get).is_some()
}

/// Opens the extension warning where USER put a message box on the screen `screen` (the main
/// screen's whole rectangle), at the size `look.scale`. `by_keyboard`: the name was taken with
/// Enter. `answered` hears Yes or No (No also when the warning could not open).
pub fn ask_rename(look: Look, era: Era, kind: Kind, screen: RECT, by_keyboard: bool, answered: fn(bool)) {
    // One warning at a time (an outside review of 2026-12-12, finding 29): a second rename's
    // warning replaced the first, whose rename box was left waiting for ever. The second waits: it
    // is answered No at once (its box opens again with the name typed, nothing renamed), and the
    // first keeps its question and its answer.
    if rename_warning_waiting() {
        log("an extension warning is already open for another rename: this one waits (its box opens again, nothing renamed)");
        answered(false);
        return;
    }
    let scale = look.scale;
    // (An open one would be closed by `open_as`: it must not answer for this one.)
    WARNING_ANSWERED.with(|a| a.set(true));
    let form = RenameWarning::new(era, by_keyboard);
    let opened = kit::open_as(kind, RenameWarningHost { form }, look, |w, h| {
        let (x, y) = rename_warning::place((rect_w(&screen), rect_h(&screen)), (w, h));
        // The rule's fixed parts (7 and 17 pixels at 1x) grow with the size.
        (screen.left + x + (scale.len(7) - 7) / 2, screen.top + y + (scale.len(17) - 17) / 2)
    });
    WARNING_ANSWERED.with(|a| a.set(false));
    WARNING_ANSWER.with(|a| a.set(Some(answered)));
    if opened.is_none() {
        log("the extension warning could not open; nothing renamed");
        RenameWarningHost::answer(false);
    }
}

thread_local! {
    /// Where Undo's question or message goes while its checks are read on a thread of their own
    /// (`undo`); Some while they run.
    static UNDO_WAITING: RefCell<Option<Place>> = const { RefCell::new(None) };
    /// This thread's message-only window that hears when Undo's checks are known.
    static BACK: Cell<HWND> = const { Cell::new(null_mut()) };
}

/// Undo's checks are known: lparam holds a `Box<Option<Plan>>`.
const WM_UNDO_KNOWN: u32 = WM_APP + 0x95;
const BACK_CLASS: &str = "Bevel95UndoBack";

/// This thread's message-only window for Undo's answer (made at the first Undo).
fn back_window() -> Option<HWND> {
    let h = BACK.with(Cell::get);
    if !h.is_null() {
        return Some(h);
    }
    static REGISTERED: std::sync::Once = std::sync::Once::new();
    let name = crate::util::wide(BACK_CLASS);
    REGISTERED.call_once(|| {
        let class = WNDCLASSW {
            lpfnWndProc: Some(back_proc),
            // SAFETY: our own module.
            hInstance: unsafe { GetModuleHandleW(null()) },
            lpszClassName: name.as_ptr(),
            ..Default::default()
        };
        // SAFETY: a fully initialized class description (the name is copied by Windows).
        if unsafe { RegisterClassW(&class) } == 0 {
            crate::log::log_win32("RegisterClassW(undo answer)");
        }
    });
    // SAFETY: a message-only window of the class just registered, on this thread.
    let h = unsafe {
        CreateWindowExW(0, name.as_ptr(), null(), 0, 0, 0, 0, 0, HWND_MESSAGE, null_mut(), GetModuleHandleW(null()), null())
    };
    if h.is_null() {
        crate::log::log_win32("CreateWindowExW(undo answer)");
        return None;
    }
    BACK.with(|b| b.set(h));
    Some(h)
}

unsafe extern "system" fn back_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if msg == WM_UNDO_KNOWN && lparam != 0 {
        // SAFETY: made by Box::into_raw in `undo` and posted once.
        let plan = unsafe { Box::from_raw(lparam as *mut Option<crate::undo::Plan>) };
        if let Some(place) = UNDO_WAITING.with(|w| w.borrow_mut().take()) {
            undo_known(place, *plan);
        }
        return 0;
    }
    // SAFETY: the default for every other message.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

/// Undo (Edit > Undo, Ctrl+Z, the toolbar's Undo, the desktop's menu): the last step taken back;
/// a copy after the look's question ("Are you sure you want to delete 'x'?", the Reference PCs);
/// a step that cannot be done gets the look's message and changes nothing. The checks (the
/// list's lock, Undo Copy's proofs) are read on a thread of their own, so the window never
/// waits; the question or message comes once they are known. An Undo while the last one is still
/// being checked does nothing (it would reach the step before).
pub fn undo(place: Place) {
    if UNDO_WAITING.with(|w| w.borrow().is_some()) {
        log("Undo: the last Undo is still being checked; this one did nothing");
        return;
    }
    let Some(back) = back_window() else {
        log("Undo: no window to hear the answer; nothing was done");
        return;
    };
    UNDO_WAITING.with(|w| *w.borrow_mut() = Some(place));
    let back = back as usize; // a window's id travels to the thread as a number
    let started = crate::undo::undo_off_thread(move |plan| {
        let raw = Box::into_raw(Box::new(plan));
        // SAFETY: posting to this program's own window; the box is taken back if not posted.
        if unsafe { PostMessageW(back as HWND, WM_UNDO_KNOWN, 0, raw as LPARAM) } == 0 {
            crate::log::log_win32("Undo: the answer could not be posted");
            drop(unsafe { Box::from_raw(raw) });
        }
    });
    if !started {
        UNDO_WAITING.with(|w| w.borrow_mut().take());
    }
}

/// Undo's checks are known (on the window's thread again): the look's question or message.
fn undo_known(place: Place, plan: Option<crate::undo::Plan>) {
    match plan {
        Some(crate::undo::Plan::AskDelete { take, left, asking }) => {
            let question = match take.as_slice() {
                [] => {
                    // Every copy left was changed since it was made: only the message, and the
                    // list is emptied (no question was answered No).
                    asking.without_question();
                    if !left.is_empty() {
                        let (title, text) = bevel_core::drag::copies_left(place.era, &left);
                        show_message(place, &title, &text);
                    }
                    return;
                }
                [one] => Question::EmptyOne(name_of(&one.path)),
                several => Question::EmptySeveral(several.len()),
            };
            let again = place.again().map(Box::new);
            ask(place, question, Pending::UndoCopy(take, left, again, Box::new(asking)), false);
        }
        Some(crate::undo::Plan::Failed(step)) => {
            let (title, text) = bevel_core::drag::undo_failed(place.era, &step);
            show_message(place, &title, &text);
        }
        Some(crate::undo::Plan::FromTemp { left, others_back }) => {
            let (title, text) = bevel_core::drag::undo_from_temp(place.era, &left, others_back);
            show_message(place, &title, &text);
        }
        Some(crate::undo::Plan::LeftInBin(n)) => {
            let (title, text) = bevel_core::drag::undo_left_in_bin(place.era, n);
            show_message(place, &title, &text);
        }
        _ => {}
    }
}

fn name_of(path: &str) -> String {
    std::path::Path::new(path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// A drop on the Recycle Bin in the 98 look: its Delete question first (95 and 2000 asked
/// nothing: the caller sends the files at once).
pub fn ask_recycle(place: Place, paths: Vec<String>) {
    let targets: Vec<Target> = paths
        .into_iter()
        .map(|p| {
            let folder = std::path::Path::new(&p).is_dir();
            let name = crate::shell::display_name(&p).unwrap_or_else(|| name_of(&p));
            Target { id: p, name, kind: if folder { ItemKind::Folder } else { ItemKind::File } }
        })
        .collect();
    ask_delete(place, targets, false);
}

/// Windows' message box with the error picture and OK (`DiskBox::message`).
pub struct MessageHost {
    form: bevel_core::disk_box::DiskBox,
}

impl Hosted for MessageHost {
    type F = bevel_core::disk_box::DiskBox;
    fn form(&self) -> &Self::F {
        &self.form
    }
    fn form_mut(&mut self) -> &mut Self::F {
        &mut self.form
    }
    fn activate(_part: bevel_core::disk_box::Part) {
        kit::close::<MessageHost>();
    }
    /// Gone (OK, Esc, the X, the program closing): who waits for it hears so.
    fn closed(&mut self) {
        if let Some(then) = MESSAGE_THEN.with(Cell::take) {
            then();
        }
    }
}

thread_local! {
    /// Who waits for the open message to go (`show_message_then`).
    static MESSAGE_THEN: Cell<Option<fn()>> = const { Cell::new(None) };
}

/// `show_message`, and `then` runs once the message has gone (also if it could not open).
pub fn show_message_then(place: Place, title: &str, text: &str, then: fn()) {
    show_message(place, title, text);
    if kit::windows::<MessageHost>().is_empty() {
        then();
    } else {
        MESSAGE_THEN.with(|t| t.set(Some(then)));
    }
}

/// A typed name that cannot be a file's name (`bevel_core::rename_warning::bad_name`): the look's
/// message; `then` runs once it has gone (the rename box opens again).
pub fn bad_name(place: Place, then: fn()) {
    log("the name typed holds a character a file name cannot have: the look's message, the box stays");
    let (title, text) = bevel_core::rename_warning::bad_name_message(place.era);
    show_message_then(place, &title, &text, then);
}

/// Shows the look's message box `title` / `text` in the middle of the work area.
pub fn show_message(place: Place, title: &str, text: &str) {
    let screen_w = place.look.scale.old_fit(rect_w(&place.work));
    let form = bevel_core::disk_box::DiskBox::message(place.era, title, text, screen_w, &place.look.regular);
    let work = place.work;
    if kit::open_as(place.kind, MessageHost { form }, place.look, |w, h| (work.left + (rect_w(&work) - w) / 2, work.top + (rect_h(&work) - h) / 2))
        .is_none()
    {
        log("a message could not open");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two folder windows' renames each ask the extension warning (an outside review of 2026-12-12,
    /// finding 29): the second waits (answered No at once: its box opens again, nothing renamed),
    /// and the first keeps its question; its answer still reaches it. No window is opened here: the
    /// first warning stands in as its waiting answer.
    #[test]
    fn a_second_rename_warning_waits_for_the_first() {
        thread_local! {
            static HEARD: RefCell<Vec<(&'static str, bool)>> = const { RefCell::new(Vec::new()) };
        }
        fn first(yes: bool) {
            HEARD.with(|h| h.borrow_mut().push(("first", yes)));
        }
        fn second(yes: bool) {
            HEARD.with(|h| h.borrow_mut().push(("second", yes)));
        }
        WARNING_ANSWERED.with(|a| a.set(false));
        WARNING_ANSWER.with(|a| a.set(Some(first)));
        assert!(rename_warning_waiting());
        let look = crate::look::for_look(Era::Win98, bevel_core::colors16::Depth::TrueColor, bevel_core::scale::Scale::ONE);
        ask_rename(look, Era::Win98, Kind::Tool, RECT { left: 0, top: 0, right: 800, bottom: 600 }, false, second);
        assert_eq!(HEARD.with(|h| h.borrow().clone()), [("second", false)], "the second waits");
        assert!(rename_warning_waiting(), "the first still waits for its answer");
        RenameWarningHost::answer(true);
        assert_eq!(HEARD.with(|h| h.borrow().clone()), [("second", false), ("first", true)], "the first's answer reaches it");
        assert!(!rename_warning_waiting());
    }

    /// A Delete question is open and a second question comes (another Delete, Undo Copy's):
    /// opening it closes the first (its `closed`), and the second's Yes must still have its action.
    #[test]
    fn a_second_question_keeps_its_own_action() {
        PENDING.with(|p| *p.borrow_mut() = Some(Pending::Delete(Vec::new())));
        take_over(Pending::EmptyRecycleBin(Vec::new(), None), drop_pending);
        let left = PENDING.with(|p| p.borrow_mut().take());
        assert!(matches!(left, Some(Pending::EmptyRecycleBin(..))), "the new question's action is the one waiting");
    }

    /// Empty Recycle Bin's question names the items by their ids, and its Yes hands exactly those
    /// ids to the emptying that reads the Recycle Bin again (an outside review of 2026-12-12,
    /// finding 1: the desktop's Yes emptied whatever the Recycle Bin held by then). A fake stands
    /// in for the emptying: this PC's Recycle Bin is never read or emptied here.
    #[test]
    fn empty_recycle_bins_yes_empties_only_what_the_question_named() {
        use crate::recycle::EmptyAnswer;
        use windows_sys::Win32::UI::WindowsAndMessaging::{DispatchMessageW, GetMessageW, MSG, TranslateMessage};
        static SEEN: std::sync::Mutex<Vec<Vec<String>>> = std::sync::Mutex::new(Vec::new());
        fn fake(asked: &[String]) -> EmptyAnswer {
            SEEN.lock().unwrap().push(asked.to_vec());
            EmptyAnswer::Changed(vec![("::bin b".into(), "B".into())])
        }
        assert!(empty_question(&[]).is_none(), "nothing to ask about an empty Recycle Bin");
        assert_eq!(empty_question(&[("::bin a".into(), "A".into())]), Some(Question::EmptyOne("A".into())));
        assert_eq!(empty_question(&[("1".into(), "A".into()), ("2".into(), "B".into())]), Some(Question::EmptySeveral(2)));

        EMPTY_JOB.with(|j| j.set(fake));
        PENDING.with(|p| *p.borrow_mut() = Some(Pending::EmptyRecycleBin(vec!["::bin a".into()], None)));
        ConfirmHost::activate(Part::Yes);
        let mut msg = MSG::default();
        while crate::off_thread::waiting() {
            // SAFETY: this thread's own message loop.
            unsafe {
                GetMessageW(&mut msg, null_mut(), 0, 0);
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        EMPTY_JOB.with(|j| j.set(real_empty_job));
        assert_eq!(*SEEN.lock().unwrap(), vec![vec!["::bin a".to_string()]], "the emptying was given the ids asked about");
        assert!(PENDING.with(|p| p.borrow().is_none()), "a changed Recycle Bin with nowhere to ask: no new action");
    }

    /// Nothing in the programs empties the Recycle Bin but the checked way (`recycle::empty_checked`
    /// through `empty_if_unchanged`): a guard of the sources, so no second unchecked emptying comes
    /// back (it failed before: `file_ops::empty_recycle_bin`).
    #[test]
    fn the_recycle_bin_is_emptied_only_the_checked_way() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
        let mut found = Vec::new();
        for dir in ["platform", "programs", "core"] {
            let mut stack = vec![root.join(dir)];
            while let Some(d) = stack.pop() {
                let Ok(entries) = std::fs::read_dir(&d) else { continue };
                for e in entries.flatten() {
                    let p = e.path();
                    if p.is_dir() {
                        if !p.ends_with("tests") && !p.ends_with("target") {
                            stack.push(p);
                        }
                    } else if p.extension().is_some_and(|x| x == "rs") {
                        let text = std::fs::read_to_string(&p).unwrap_or_default();
                        // Only the code before a file's own tests counts.
                        let code = text.split("#[cfg(test)]").next().unwrap_or("");
                        for (n, line) in code.lines().enumerate() {
                            if line.contains("SHEmptyRecycleBinW(") {
                                found.push(format!("{}:{}", p.display(), n + 1));
                            }
                        }
                    }
                }
            }
        }
        assert_eq!(found.len(), 1, "one emptying, in recycle::empty_if_unchanged: {found:?}");
        assert!(found[0].contains("recycle.rs"), "{found:?}");
    }

    /// The bar closes an asker's question (Quick Launch's) at its end or a change of look: its
    /// action is dropped and never run, also when Yes would come after; other questions stay.
    #[test]
    fn an_askers_question_closed_by_its_program_does_nothing() {
        use std::rc::Rc;
        let done = Rc::new(Cell::new(false));
        let flag = done.clone();
        PENDING.with(|p| *p.borrow_mut() = Some(Pending::Then(Box::new(move || flag.set(true)))));
        close_asked();
        assert!(PENDING.with(|p| p.borrow().is_none()), "its action is gone");
        // A Yes arriving late (a click already queued) finds nothing to do.
        ConfirmHost::activate(Part::Yes);
        assert!(!done.get(), "nothing was done");

        PENDING.with(|p| *p.borrow_mut() = Some(Pending::EmptyRecycleBin(Vec::new(), None)));
        close_asked();
        assert!(matches!(PENDING.with(|p| p.borrow_mut().take()), Some(Pending::EmptyRecycleBin(..))), "another kind of question stays");
    }

    /// A choice (the bar's Size question): Yes runs only its first action; No, the X and every
    /// close without an answer (its program closing it, a new question in its place) only its
    /// second, once.
    #[test]
    fn a_choice_runs_yes_or_else_no_exactly_once() {
        use std::rc::Rc;
        let set = |yes: &Rc<Cell<u32>>, no: &Rc<Cell<u32>>| {
            let (y, n) = (yes.clone(), no.clone());
            PENDING.with(|p| {
                *p.borrow_mut() =
                    Some(Pending::Choice(Box::new(move || y.set(y.get() + 1)), Box::new(move || n.set(n.get() + 1))))
            });
        };
        let ends: [(&str, fn()); 5] = [
            ("yes", || ConfirmHost::activate(Part::Yes)),
            ("no", || ConfirmHost::activate(Part::No)),
            ("the X", ConfirmHost::request_close),
            ("closed by its program", close_asked),
            // (The new question's action does nothing: it is taken away before anything runs.)
            ("a new question in its place", || take_over(Pending::Then(Box::new(|| {})), drop_pending)),
        ];
        for (what, end) in ends {
            let (yes, no) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
            set(&yes, &no);
            end();
            PENDING.with(|p| p.borrow_mut().take());
            // Anything later (a click already queued) finds nothing more to do.
            ConfirmHost::activate(Part::Yes);
            drop_pending();
            let want = if what == "yes" { (1, 0) } else { (0, 1) };
            assert_eq!((yes.get(), no.get()), want, "{what}");
        }
    }
}
