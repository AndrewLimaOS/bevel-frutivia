//! Outlook Express's Windows side. The windows themselves (the main window, its folder list, message
//! list, preview, toolbar and menus) are `bevel_core::mail`, Windows 98's Outlook Express 4.72 as
//! measured on the owner's Reference PC; the window host, the menus and the look come from
//! `bevel_winkit` (decisions.md, "Outlook Express (the look, over a play mailbox)").
//!
//! **No mail is sent or fetched.** The windows talk to a `Store`; this program's store is the play
//! mailbox (`play.rs`), plain files in Bevel95's data folder. Every call to the store runs on a thread
//! of its own (`winkit::off_thread`), one at a time in the order asked, so the window never waits and
//! a read mark is never overtaken by the folder counts it changes.
#![windows_subsystem = "windows"]

mod compose;
mod play;
mod read;

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use bevel_core::mail::menus::{self, Command};
use bevel_core::mail::settings::Settings;
use bevel_core::mail::store::{Store, StoreError, When};
use bevel_core::mail::window::{Answer, FIRST_WINDOW, MIN_SIZE, Request};
use bevel_core::mail::{MailWindow, Part};
use bevel_core::paint::MenuStyle;
use bevel_winkit::confirm::{self, Place};
use bevel_winkit::kit::{self, Hosted, Kind};
use bevel_winkit::log::{data_dir, log};
use bevel_winkit::menu::{self, Outcome, Request as MenuRequest};
use bevel_winkit::{look, off_thread, state_file};
use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromRect};
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetWindowPlacement, GetWindowRect, IsZoomed, SW_MINIMIZE, ShowWindow, WINDOWPLACEMENT, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN,
};

/// Outlook Express's main window and what belongs to it.
pub(crate) struct Mail {
    form: MailWindow,
    settings: Settings,
    scale: bevel_core::scale::Scale,
}

type Shared = Arc<Mutex<Box<dyn Store>>>;

thread_local! {
    /// The mailbox (None when it could not be opened: the window says why).
    static STORE: RefCell<Option<Shared>> = const { RefCell::new(None) };
    /// What waits for the store, in the order asked; one call runs at a time.
    static QUEUE: RefCell<VecDeque<Request>> = const { RefCell::new(VecDeque::new()) };
    static RUNNING: Cell<bool> = const { Cell::new(false) };
}

impl Hosted for Mail {
    type F = MailWindow;

    fn form(&self) -> &MailWindow {
        &self.form
    }
    fn form_mut(&mut self) -> &mut MailWindow {
        &mut self.form
    }
    fn activate(part: Part) {
        match part {
            Part::Minimize => {
                if let Some(hwnd) = kit::hwnd::<Mail>() {
                    // SAFETY: our own window.
                    unsafe { ShowWindow(hwnd, SW_MINIMIZE) };
                }
            }
            Part::Maximize => kit::toggle_maximize::<Mail>(),
            Part::Close => kit::close::<Mail>(),
            Part::Menu(first) => menu_bar::<Mail>(first),
            Part::Icon => menu::track_window::<Mail>(Part::Icon, |f| f.era, false, false),
            Part::TitleMenu => menu::track_window::<Mail>(Part::Icon, |f| f.era, true, false),
            Part::KeyMenu => menu::track_window::<Mail>(Part::Icon, |f| f.era, false, true),
            Part::Ask(command) => run(command),
            _ => {}
        }
    }
    /// After each input: what the window asked of the store is queued and started.
    fn input_changed(&mut self) {
        let asked = self.form.take_requests();
        QUEUE.with(|q| q.borrow_mut().extend(asked));
        start_next();
    }
    fn resized(&mut self, size: (i32, i32), maximized: bool) {
        self.form.set_size(size, maximized);
    }
    fn minimum_size(&self) -> (i32, i32) {
        MIN_SIZE
    }
    fn closing(&mut self, hwnd: HWND) {
        remember_window(self, hwnd);
        save(self);
    }
    fn look_changed() {
        let (era, paints) = look::load();
        kit::with::<Mail, _>(|p| {
            p.form.set_era(era);
            p.scale = paints.scale;
        });
        kit::retheme_with::<Mail>(paints, |w, h, old| on_screen((old.left, old.top), w, h));
    }
}

/// Starts the next call to the store, when none runs.
fn start_next() {
    if RUNNING.with(Cell::get) {
        return;
    }
    let Some(request) = QUEUE.with(|q| q.borrow_mut().pop_front()) else { return };
    let Some(store) = STORE.with(|s| s.borrow().clone()) else {
        // The mailbox could not be opened: a New Message window's Save or Send is told why, so the
        // window stays with the person's words (the review of 2026-12-02, finding 7).
        let why = || StoreError::new(format!("{} Your message is still in its window.", OPEN_FAILED.with(|e| e.borrow().clone()).unwrap_or_default()));
        for r in std::iter::once(request).chain(QUEUE.with(|q| std::mem::take(&mut *q.borrow_mut()))) {
            match r {
                Request::SaveDraft { ticket, .. } => compose::saved(ticket, Err(why())),
                Request::Queue { ticket, .. } => compose::queued(ticket, Err(why())),
                _ => {}
            }
        }
        return;
    };
    RUNNING.with(|r| r.set(true));
    let started = off_thread::run(
        "mail store",
        move || {
            // The play mailbox keeps nothing in memory that a failed call could leave half done: a
            // lock poisoned by such a call is taken as it is (finding 4).
            let mut s = store.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            match request {
                Request::Folders => Answer::Folders(s.folders()),
                Request::List(id) => {
                    let r = s.envelopes(&id);
                    Answer::List(id, r)
                }
                Request::Body(id) => {
                    let r = s.body(&id);
                    Answer::Body(id, r)
                }
                Request::SetRead(id, read) => Answer::Changed(s.set_read(&id, read)),
                Request::Move(id, to) => Answer::Changed(s.move_to(&id, &to).map(|_| ())),
                Request::DeleteForever(id) => Answer::Changed(s.delete_forever(&id)),
                Request::SaveDraft { ticket, draft, replacing } => {
                    // The earlier copy goes only while it is still the words this window kept.
                    let replace = replacing.filter(|(id, d)| s.draft(id).ok().as_ref() == Some(d)).map(|(id, _)| id);
                    // Answered with the words as the store keeps them (trimmed), which the next Save and
                    // Send compare (the review of 2026-12-02, finding 5).
                    Answer::Saved(ticket, s.save_draft(&draft, replace.as_ref()).map(|id| {
                        let stored = s.draft(&id).unwrap_or(draft);
                        (id, stored)
                    }))
                }
                Request::Queue { ticket, draft, replacing } => {
                    let r = s.queue(&draft);
                    if r.is_ok()
                        && let Some((id, d)) = replacing
                        && s.draft(&id).ok().as_ref() == Some(&d)
                    {
                        let _ = s.delete_forever(&id);
                    }
                    Answer::Queued(ticket, r)
                }
                Request::OpenDraft(id) => {
                    let r = s.draft(&id);
                    Answer::OpenDraft(id, r)
                }
                // Only the messages the store itself lists in that folder go, and of them only those
                // listed when the question was asked.
                Request::EmptyFolder(folder, ids) => Answer::Changed(s.envelopes(&folder).and_then(|list| {
                    list.iter().filter(|e| ids.as_ref().is_none_or(|ids| ids.contains(&e.id))).try_for_each(|e| s.delete_forever(&e.id))
                })),
            }
        },
        |answer| {
            RUNNING.with(|r| r.set(false));
            if let Answer::Changed(Err(e)) | Answer::Folders(Err(e)) = &answer {
                log(&format!("Outlook Express: the play mailbox refused a change or a reading ({} words)", e.0.split_whitespace().count()));
            }
            match &answer {
                Answer::Saved(ticket, r) => compose::saved(*ticket, r.clone()),
                Answer::Queued(ticket, r) => compose::queued(*ticket, r.clone()),
                Answer::OpenDraft(id, Ok(d)) => compose::open(d.clone(), Some(id.clone())),
                Answer::OpenDraft(_, Err(e)) => message("Outlook Express", &e.0),
                _ => {}
            }
            kit::update::<Mail>(|m| {
                m.form.answer(answer);
                let asked = m.form.take_requests();
                QUEUE.with(|q| q.borrow_mut().extend(asked));
            });
            start_next();
            read::follow();
        },
    );
    if !started {
        RUNNING.with(|r| r.set(false));
        log("Outlook Express: a call to the play mailbox could not be started");
    }
}

/// The kind of Outlook Express's mark of its copy (`copy::mark`).
const COPY_MARK: &str = "Mail";

thread_local! {
    /// Why the mailbox could not be opened (said again at a Save or Send).
    static OPEN_FAILED: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// This copy's one Outlook Express: holds its place (a named mutex) and gives it back, or, when
/// another of this copy runs, brings its frontmost window forward and gives None. (Some(None): no
/// place could be had; this start goes on alone, logged.)
fn one_at_a_time() -> Option<Option<std::os::windows::io::OwnedHandle>> {
    use std::os::windows::io::FromRawHandle;
    use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
    use windows_sys::Win32::System::Threading::CreateMutexW;
    let name: Vec<u16> = bevel_winkit::copy::name("Local\\Bevel95.Mail").encode_utf16().chain([0]).collect();
    // SAFETY: a null-terminated name; the handle is owned by the result.
    let (raw, taken) = unsafe {
        let raw = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
        (raw, GetLastError() == ERROR_ALREADY_EXISTS)
    };
    if raw.is_null() {
        bevel_winkit::log::log_win32("CreateMutexW(Outlook Express's place)");
        return Some(None);
    }
    // SAFETY: a handle just made, owned by nothing else.
    let held = unsafe { std::os::windows::io::OwnedHandle::from_raw_handle(raw) };
    if !taken {
        return Some(Some(held));
    }
    log("Outlook Express: already running; its window was brought forward");
    bring_other_forward();
    None
}

/// The frontmost window of the other Outlook Express of this copy comes forward.
fn bring_other_forward() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowExW, GetWindowThreadProcessId, IsIconic, SW_RESTORE, SetForegroundWindow};
    let class: Vec<u16> = kit::KIT_CLASS.encode_utf16().chain([0]).collect();
    let mut after = std::ptr::null_mut();
    // SAFETY: a null-terminated class; `after` is null or a window this loop just found; the window
    // found is only shown and brought forward.
    unsafe {
        loop {
            after = FindWindowExW(std::ptr::null_mut(), after, class.as_ptr(), std::ptr::null());
            if after.is_null() {
                return;
            }
            let mut pid = 0;
            if GetWindowThreadProcessId(after, &mut pid) != 0 && pid != std::process::id() && bevel_winkit::copy::is_of_this_copy(COPY_MARK, pid) {
                if IsIconic(after) != 0 {
                    ShowWindow(after, SW_RESTORE);
                }
                SetForegroundWindow(after);
                return;
            }
        }
    }
}

/// A store call stopped inside (a panic, logged by the panic rule): the queue goes on, the windows
/// are given back with a plain message (the review of 2026-12-02, finding 4).
fn store_failed() {
    RUNNING.with(|r| r.set(false));
    log("Outlook Express: a call to the play mailbox stopped inside; the next one goes on");
    message("Outlook Express", "Outlook Express could not finish a change to the play mailbox. Your messages being written are still in their windows; try again.");
    compose::store_failed();
    start_next();
}

/// What the main window asked of the store is queued and started (after a change made from outside
/// its own input: a question's answer, the message window's buttons).
pub(crate) fn flush() {
    kit::update::<Mail>(|m| {
        let asked = m.form.take_requests();
        QUEUE.with(|q| q.borrow_mut().extend(asked));
    });
    start_next();
    read::follow();
}

fn main_place() -> Option<Place> {
    let owner = kit::hwnd::<Mail>()?;
    let look = kit::look_of::<Mail>()?;
    let era = kit::with::<Mail, _>(|m| m.form.era)?;
    let mut r = RECT::default();
    // SAFETY: our own window and a local rectangle.
    unsafe { GetWindowRect(owner, &mut r) };
    Some(Place { look, era, kind: Kind::Dialog { owner }, work: work_area(&r) })
}

/// Delete on the selected message: to Deleted Items, or, in Deleted Items, for good after 98's
/// question.
pub(crate) fn delete_selected() {
    if asking() {
        return;
    }
    let effects = kit::with::<Mail, _>(|m| m.form.command(Command::Delete)).unwrap_or_default();
    if effects.contains(&bevel_core::kit::Effect::Activate(Part::Ask(Command::Delete))) {
        // The message asked about, by its id (the review of 2026-12-02, finding 1): Yes deletes it
        // and nothing else, and only while the list still holds it.
        let Some((id, _)) = kit::with::<Mail, _>(|m| m.form.selected_message()).flatten() else { return };
        ask_forever(Box::new(move || {
            kit::update::<Mail>(|m| m.form.delete_forever(&id));
            flush();
        }));
        return;
    }
    flush();
}

thread_local! {
    /// A "delete for good?" question is open: nothing else may change what its Yes acts on (the
    /// message window's Previous, Next and Delete wait; the main window is disabled by the question).
    static ASKING: Cell<bool> = const { Cell::new(false) };
}

/// Whether a "delete for good?" question is open.
pub(crate) fn asking() -> bool {
    ASKING.with(Cell::get)
}

/// The "delete for good?" question; `yes` on Yes. While it is open `asking()` holds.
fn ask_forever(yes: Box<dyn FnOnce()>) {
    let Some(place) = main_place() else { return };
    ASKING.with(|a| a.set(true));
    let yes: Box<dyn FnOnce()> = Box::new(move || {
        ASKING.with(|a| a.set(false));
        yes();
    });
    let no: Box<dyn FnOnce()> = Box::new(|| ASKING.with(|a| a.set(false)));
    confirm::ask_choice(place, bevel_core::delete_confirm::Question::MailForever, false, yes, no);
}

/// A popup menu at the pointer over the main window; the row chosen.
fn popup(m: bevel_core::paint::Menu) -> Option<usize> {
    let (hwnd, look) = (kit::hwnd::<Mail>()?, kit::look_of::<Mail>()?);
    let mut p = windows_sys::Win32::Foundation::POINT::default();
    // SAFETY: a valid out-pointer.
    unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut p) };
    let request = MenuRequest { owner: hwnd, menu: m, style: MenuStyle::Popup, at: (p.x, p.y), above: None, titles: &[] };
    menu::track_cascade(&look, request, &|_| None, |_, _| {}).chosen.map(|(i, _)| i)
}

/// Something a New Message window asks of the store: queued with the main window's requests.
pub(crate) fn ask(r: Request) {
    QUEUE.with(|q| q.borrow_mut().push_back(r));
    start_next();
}

/// The first message put in the Outbox: said plainly, once ever (mail.txt remembers).
pub(crate) fn told_outbox() {
    let told = kit::with::<Mail, _>(|m| std::mem::replace(&mut m.settings.told_outbox, true)).unwrap_or(true);
    if !told {
        kit::with::<Mail, _>(save);
        message("Outlook Express", bevel_core::mail::store::NOT_CONNECTED);
    }
}

fn settings_path() -> std::path::PathBuf {
    data_dir().join("mail.txt")
}

fn remember_window(p: &mut Mail, hwnd: HWND) {
    let mut place = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
    // SAFETY: our own window and a correctly sized structure.
    let (read, zoomed) = unsafe { (GetWindowPlacement(hwnd, &mut place) != 0, IsZoomed(hwnd) != 0) };
    if read {
        let r = place.rcNormalPosition;
        let s = p.scale;
        p.settings.window = Some((r.left, r.top, s.old_cover(r.right - r.left), s.old_cover(r.bottom - r.top)));
    }
    p.settings.maximized = zoomed;
    p.settings.tree_w = p.form.tree_w;
    p.settings.list_h = p.form.list_h;
    p.settings.status_bar = p.form.status_bar;
}

fn save(p: &mut Mail) {
    let path = settings_path();
    if let Err(e) = state_file::save(&path, &p.settings.to_text())
        && !state_file::is_read_only(&e)
    {
        log(&format!("Outlook Express: could not save {}: {e}", bevel_winkit::log::path_kind(&path)));
    }
}

/// The part of the screen a window may use, of the screen nearest `wanted`.
pub(crate) fn work_area(wanted: &RECT) -> RECT {
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    // SAFETY: a valid rectangle and out-pointer.
    if unsafe { GetMonitorInfoW(MonitorFromRect(wanted, MONITOR_DEFAULTTONEAREST), &mut info) } == 0 {
        return look::main_screen().0;
    }
    info.rcWork
}

pub(crate) fn on_screen(at: (i32, i32), w: i32, h: i32) -> (i32, i32) {
    let work = work_area(&RECT { left: at.0, top: at.1, right: at.0.saturating_add(w), bottom: at.1.saturating_add(h) });
    (at.0.min(work.right - w).max(work.left), at.1.min(work.bottom - h).max(work.top))
}

/// The PC's local time, for a new message's date.
fn now() -> When {
    let mut t = windows_sys::Win32::Foundation::SYSTEMTIME::default();
    // SAFETY: a valid out-pointer.
    unsafe { GetLocalTime(&mut t) };
    When { year: t.wYear, month: t.wMonth as u8, day: t.wDay as u8, hour: t.wHour as u8, minute: t.wMinute as u8 }
}

/// A plain message over the window (the look's message box, OK alone).
pub(crate) fn message(title: &str, text: &str) {
    let (Some(owner), Some(look), Some(era)) = (kit::hwnd::<Mail>(), kit::look_of::<Mail>(), kit::with::<Mail, _>(|m| m.form.era)) else { return };
    let mut r = RECT::default();
    // SAFETY: our own window and a local rectangle.
    unsafe { GetWindowRect(owner, &mut r) };
    confirm::show_message(Place { look, era, kind: Kind::Dialog { owner }, work: work_area(&r) }, title, text);
}

/// What About says: plainly what this is and is not (the brief: the look over a local mailbox).
pub(crate) const ABOUT: &str = "Outlook Express, as Windows 98 showed it (version 4.72), rebuilt by Bevel95.\n\nThis is the look of Outlook Express over a local play mailbox. Real mail is not connected yet: nothing is sent and nothing arrives; a message you send waits in the Outbox. The messages are plain text files in the Mail folder of Bevel95's data folder.";

/// Carries out a command of the menus, a shortcut key or a toolbar button for the Windows side.
fn run(command: Command) {
    use bevel_core::mail::compose::Answering;
    use bevel_core::mail::store::FolderKind;
    let answering = match command {
        Command::Reply => Some(Answering::Reply),
        Command::ReplyAll => Some(Answering::ReplyAll),
        Command::Forward => Some(Answering::Forward),
        _ => None,
    };
    match command {
        Command::Exit => kit::close::<Mail>(),
        Command::About => message("About Outlook Express", ABOUT),
        Command::NewMessage => compose::open(Default::default(), None),
        _ if answering.is_some() => {
            if let (Some(how), Some(Some((e, body)))) = (answering, kit::with::<Mail, _>(|m| m.form.answer_source())) {
                compose::answer(how, &e, &body);
            }
        }
        Command::OpenMessage => match kit::with::<Mail, _>(|m| m.form.selected_message()).flatten() {
            // A draft is edited again in a New Message window.
            Some((id, FolderKind::Drafts)) => ask(Request::OpenDraft(id)),
            // Any other in its own window, once its text is here.
            Some(_) => {
                if let Some(Some((e, body))) = kit::with::<Mail, _>(|m| m.form.answer_source()) {
                    read::open(e, &body);
                }
            }
            None => {}
        },
        Command::Delete => delete_selected(),
        Command::EmptyFolder => {
            let folder = kit::with::<Mail, _>(|m| m.form.menu_folder.clone().or(m.form.current.clone())).flatten();
            if let Some(folder) = folder
                && !asking()
            {
                // The messages listed when asked (finding 1); the store deletes only those.
                let ids = kit::with::<Mail, _>(|m| m.form.listed_ids(&folder)).flatten();
                ask_forever(Box::new(move || {
                    kit::update::<Mail>(|m| m.form.empty_folder(folder, ids));
                    flush();
                }));
            }
        }
        Command::FolderMenu => {
            let Some((deleted, can_empty, folder)) = kit::with::<Mail, _>(|m| {
                let folder = m.form.menu_folder.clone();
                let deleted = folder.as_ref().is_some_and(|f| f.0 == FolderKind::Deleted.name());
                (deleted, m.form.enabled(Command::EmptyFolder), folder)
            }) else {
                return;
            };
            let (m, commands) = menus::folder_menu(deleted, can_empty);
            match popup(m).and_then(|i| commands.get(i).copied().flatten()) {
                Some(Command::FolderMenu) => {
                    if let Some(f) = folder {
                        kit::update::<Mail>(|m| m.form.open_folder(f));
                    }
                }
                Some(c) => run(c),
                None => {}
            }
            kit::with::<Mail, _>(|m| m.form.menu_folder = None);
        }
        Command::ListMenu => {
            let Some((m, commands)) = kit::with::<Mail, _>(|m| menus::list_menu(&|c| m.form.enabled(c))) else { return };
            kit::update::<Mail>(|_| {});
            if let Some(c) = popup(m).and_then(|i| commands.get(i).copied().flatten()) {
                run(c);
            }
        }
        _ => {
            let effects = kit::with::<Mail, _>(|m| m.form.command(command)).unwrap_or_default();
            if effects.iter().all(|e| matches!(e, bevel_core::kit::Effect::Activate(Part::Ask(c)) if *c == command)) {
                kit::update::<Mail>(|_| {});
            }
        }
    }
    kit::update::<Mail>(|m| {
        let asked = m.form.take_requests();
        QUEUE.with(|q| q.borrow_mut().extend(asked));
    });
    start_next();
}

/// A window with a menu bar of its own (the main window, a New Message window).
pub(crate) trait Bar: Hosted {
    fn count() -> usize;
    fn bar_show(&mut self, title: Option<usize>);
    fn bar_menu(&self, title: usize) -> bevel_core::paint::Menu;
    fn bar_rect(&self, i: usize) -> Option<bevel_core::fb::Rect>;
    fn bar_keyboard(&mut self, keyboard: bool);
    fn bar_back(&mut self, i: usize);
    /// Row `row` of title `title`'s menu was chosen (called with nothing borrowed).
    fn bar_chosen(title: usize, row: usize);
}

impl Bar for Mail {
    fn count() -> usize {
        menus::TITLES.len()
    }
    fn bar_show(&mut self, title: Option<usize>) {
        self.form.show_menu(title);
    }
    fn bar_menu(&self, title: usize) -> bevel_core::paint::Menu {
        self.form.rows_menu(self.form.menu_rows(title))
    }
    fn bar_rect(&self, i: usize) -> Option<bevel_core::fb::Rect> {
        self.form.title_rect(i)
    }
    fn bar_keyboard(&mut self, keyboard: bool) {
        self.form.reached_by_keyboard(keyboard);
    }
    fn bar_back(&mut self, i: usize) {
        self.form.back_to_bar(i);
    }
    fn bar_chosen(title: usize, row: usize) {
        if let Some(c) = menus::command(menus::rows(title), row) {
            run(c);
        }
    }
}

impl Bar for compose::Compose {
    fn count() -> usize {
        bevel_core::mail::compose::TITLES.len()
    }
    fn bar_show(&mut self, title: Option<usize>) {
        self.form.show_menu(title);
    }
    fn bar_menu(&self, title: usize) -> bevel_core::paint::Menu {
        self.form.rows_menu(self.form.menu_rows(title))
    }
    fn bar_rect(&self, i: usize) -> Option<bevel_core::fb::Rect> {
        self.form.title_rect(i)
    }
    fn bar_keyboard(&mut self, keyboard: bool) {
        self.form.reached_by_keyboard(keyboard);
    }
    fn bar_back(&mut self, i: usize) {
        self.form.back_to_bar(i);
    }
    fn bar_chosen(title: usize, row: usize) {
        use bevel_core::mail::compose;
        if let Some(c) = compose::command(compose::rows(title), row) {
            <compose_host as Hosted>::activate(compose::Part::Ask(c));
        }
    }
}

use compose::Compose as compose_host;

/// The menu bar: title `first`'s menu, then the others as the arrows or the pointer go to them
/// (as Notepad's).
pub(crate) fn menu_bar<H: Bar>(first: usize) {
    let (Some(hwnd), Some(look)) = (kit::hwnd::<H>(), kit::look_of::<H>()) else { return };
    let scale = look.scale;
    let mut title = first;
    let count = H::count();
    loop {
        let Some((m, rects)) = kit::with::<H, _>(|p| {
            p.bar_show(Some(title));
            let m = p.bar_menu(title);
            let rects: Vec<_> = (0..count).filter_map(|i| p.bar_rect(i).map(|r| (i, r))).collect();
            (m, rects)
        }) else {
            return;
        };
        kit::update::<H>(|_| {});
        let (ox, oy) = kit::origin_of::<H>();
        let mut window = RECT::default();
        // SAFETY: our hosted window and a valid out-pointer.
        unsafe { GetWindowRect(hwnd, &mut window) };
        let screen = |r: bevel_core::fb::Rect| RECT {
            left: window.left + scale.at(r.x + ox),
            top: window.top + scale.at(r.y + oy),
            right: window.left + scale.at(r.right() + ox),
            bottom: window.top + scale.at(r.bottom() + oy),
        };
        let Some(&(_, anchor)) = rects.iter().find(|&&(i, _)| i == title) else { break };
        let others: Vec<(usize, RECT)> = rects.iter().filter(|&&(i, _)| i != title).map(|&(i, r)| (i, screen(r))).collect();
        let place = screen(anchor);
        let request = MenuRequest { owner: hwnd, menu: m, style: MenuStyle::Popup, at: (place.left, place.bottom), above: Some(place.top), titles: &others };
        let end = menu::track_cascade(&look, request, &|_| None, |_, _| {});
        if let Some((i, _)) = end.chosen {
            kit::update::<H>(|p| p.bar_show(None));
            H::bar_chosen(title, i);
            return;
        }
        let ended = end.ended;
        match ended.outcome {
            Outcome::Title(other) => {
                kit::update::<H>(|p| p.bar_keyboard(false));
                title = other;
            }
            Outcome::Previous | Outcome::Next => {
                kit::update::<H>(|p| p.bar_keyboard(true));
                title = if ended.outcome == Outcome::Next { (title + 1) % count } else { (title + count - 1) % count };
            }
            Outcome::Escaped => {
                kit::update::<H>(|p| p.bar_back(title));
                return;
            }
            Outcome::Left | Outcome::Chosen(_) => break,
            Outcome::Cancelled => {
                if let Some(msg) = ended.pending {
                    let clicked = (msg.hwnd == hwnd && matches!(msg.message, WM_LBUTTONDOWN | WM_LBUTTONDBLCLK))
                        .then(|| {
                            let (x, y) = bevel_winkit::util::point(msg.lParam);
                            kit::with::<H, _>(|p| (0..count).find(|&i| p.bar_rect(i).is_some_and(|r| r.contains(scale.old(x) - ox, scale.old(y) - oy)))).flatten()
                        })
                        .flatten();
                    match clicked {
                        Some(other) if other != title => {
                            kit::update::<H>(|p| p.bar_keyboard(false));
                            title = other;
                            continue;
                        }
                        None => {
                            kit::update::<H>(|p| p.bar_show(None));
                            menu::dispatch(&msg);
                            return;
                        }
                        _ => {}
                    }
                }
                break;
            }
        }
    }
    kit::update::<H>(|p| p.bar_show(None));
}

fn main() {
    // Where this run keeps its data, decided once, before anything is read or logged.
    if bevel_winkit::log::program_start().is_none() {
        return;
    }
    // Never Bevel95's own folder as the working folder (decisions.md, "Folder windows").
    bevel_winkit::shell::start_in_profile();
    bevel_winkit::log::started();
    bevel_winkit::panic::install(bevel_winkit::panic::close_windows_after);
    bevel_winkit::font::extra::install();
    look::dpi_aware();
    // One Outlook Express of this copy at a time: a second start brings the first one's window
    // forward (two processes could take the same new message number, or act on a list out of
    // date: the review of 2026-12-02, finding 3).
    let Some(_one) = one_at_a_time() else { return };
    let _mark = bevel_winkit::copy::mark(COPY_MARK);
    // A store call that fails inside gives the windows back with a plain message, and the queue
    // goes on (finding 4).
    off_thread::on_failure(store_failed);
    let (era, paints) = look::load();
    let settings = Settings::parse(&state_file::load(&settings_path()).text().unwrap_or_default());
    let scale = paints.scale;
    // 98's Outlook Express in every classic look for now, its frame the look's (PROVISIONAL, as Notepad).
    let mut form = MailWindow::new(era, bevel_core::mail::icon(16));
    form.tree_w = settings.tree_w;
    form.list_h = settings.list_h;
    form.status_bar = settings.status_bar;
    let (size, at) = match settings.window {
        Some((x, y, w, h)) => ((w.max(MIN_SIZE.0), h.max(MIN_SIZE.1)), Some((x, y))),
        None => (FIRST_WINDOW, None),
    };
    form.set_size(size, false);
    let maximized = settings.maximized;
    // The play mailbox: opened (made, with its welcome message, at the first start) before the window.
    match play::PlayStore::open(data_dir().join("Mail"), now) {
        Ok(store) => {
            let shared: Shared = Arc::new(Mutex::new(Box::new(store)));
            STORE.with(|s| *s.borrow_mut() = Some(shared));
        }
        Err(e) => {
            log("Outlook Express: the play mailbox could not be opened");
            OPEN_FAILED.with(|o| *o.borrow_mut() = Some(e.0.clone()));
            form.take_requests();
            form.answer(Answer::Folders(Err(e)));
        }
    }
    let kind = Kind::ResizableProgram { small: Some(bevel_core::mail::icon(16)), big: Some(bevel_core::mail::icon(32)) };
    // A first start: 98's 600 x 411 at the work area's corner; after that the window as it was.
    let place = move |w: i32, h: i32| {
        let work = look::main_screen().0;
        on_screen(at.unwrap_or((work.left, work.top)), w, h)
    };
    let Some(hwnd) = kit::open_as(kind, Mail { form, settings, scale }, paints, place) else {
        log("Outlook Express: its window could not be made");
        return;
    };
    let _ = hwnd;
    if maximized {
        kit::toggle_maximize::<Mail>();
    }
    kit::update::<Mail>(|m| {
        let asked = m.form.take_requests();
        QUEUE.with(|q| q.borrow_mut().extend(asked));
    });
    start_next();
    // Until the main window and every New Message window are closed (a message being written
    // outlives the main window, as in 98).
    let mut msg = windows_sys::Win32::UI::WindowsAndMessaging::MSG::default();
    let _session = bevel_winkit::perf::Session::start();
    while kit::hwnd::<Mail>().is_some() || !kit::windows::<compose::Compose>().is_empty() {
        // SAFETY: the standard message loop.
        unsafe {
            if windows_sys::Win32::UI::WindowsAndMessaging::GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) <= 0 {
                break;
            }
            let _event = bevel_winkit::perf::event(&msg, false);
            windows_sys::Win32::UI::WindowsAndMessaging::TranslateMessage(&msg);
            windows_sys::Win32::UI::WindowsAndMessaging::DispatchMessageW(&msg);
        }
        compose::show_titles();
    }
}
