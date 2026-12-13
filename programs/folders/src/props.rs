//! The classic Properties window of files and folders (`bevel_core::file_props`), hosted here for
//! the folder windows and for the desktop, which hands its items over (`file_props::ARG`). Several
//! may be open at once, one per item (or set of items): asking again brings the open one forward.
//! Each is a window of its own with a task button, as the originals were.
//!
//! What it shows is read off the program's thread (`file_props::read_one`, `read_several`); a
//! folder's contents are counted on a thread of their own that stops when the window closes. OK and
//! Apply change only what the person changed, on a counted file job, each item checked first to be
//! the one the window opened for; a rename (2000's name box) goes through the folder windows' own
//! rename (`file_ops::rename_checked`: the same refusals, the same Undo step). What happened is told
//! exactly (`plan::tell`), also after the window was closed (a message of its own then).
//!
//! The repairs after the review of 2026-12-07 (decisions.md, "File and folder Properties"): a
//! handed-over path is routed again here (`file_props::handed`); an item that cannot be read gets
//! a message and Windows' own window; the window stays busy until its rename has ended; one
//! reading per set of items at a time (`OPENING`).

use std::cell::{Cell, RefCell};
use std::path::Path;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use bevel_core::desktop::ItemKind;
use bevel_core::file_props::plan::{self, NameEnd, Outcome};
use bevel_core::file_props::{Asked, Counted, FileProps, Part, Step, Subject, words};
use bevel_winkit::confirm;
use bevel_winkit::file_ops::{self, RenameEnd, Target};
use bevel_winkit::file_props::{self as props, Handed, ItemProof};
use bevel_winkit::kit::{self, Hosted, Kind};
use bevel_winkit::log::log;
use bevel_winkit::util::{Private, wide};
use windows_sys::Win32::Foundation::{HWND, LPARAM};
use windows_sys::Win32::System::Threading::GetCurrentProcessId;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetWindowThreadProcessId, IsIconic, IsWindowVisible, KillTimer, PostMessageW, SW_RESTORE, SetForegroundWindow,
    SetTimer, SetWindowTextW, ShowWindow,
};

/// Told to the program's hidden window: something read or done for a Properties window
/// (wparam: what, below).
pub(crate) static WM_PROPS: Private = Private::new("Bevel95.Folders.Props");
const READ: usize = 0;
const COUNTED: usize = 1;
const APPLIED: usize = 2;
const RENAMED: usize = 3;
const WARNING_ANSWERED: usize = 4;

/// One Properties window.
pub(crate) struct PropsHost {
    form: FileProps,
    /// Which items it is for (their paths, in lower case): asking again finds it.
    key: String,
    /// Each item's proof, taken when it was read: nothing is done to another item.
    proofs: Vec<(String, ItemProof)>,
    /// Set when the window closes: its count stops.
    stop: Arc<AtomicBool>,
    /// The count so far, written by its thread.
    counted: Arc<Mutex<Option<Counted>>>,
}

impl Hosted for PropsHost {
    type F = FileProps;
    fn form(&self) -> &FileProps {
        &self.form
    }
    fn form_mut(&mut self) -> &mut FileProps {
        &mut self.form
    }
    fn activate(part: Part) {
        activated(part);
    }
    fn closed(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

/// What a reading thread found for a window.
struct Read {
    keys: bool,
    subject: Subject,
    proofs: Vec<(String, ItemProof)>,
    /// What is to be counted (a folder's, or several items').
    count: Vec<String>,
}

/// What one reading ended with: the window's items (`key`), shortcut files found among them
/// (Windows' own window), and the window's reading, or the items and Windows' error number when
/// they could not be read (None: nothing left for Bevel95's window).
struct Reading {
    key: String,
    theirs: Vec<Target>,
    outcome: Option<Result<Read, (Items, u32)>>,
}

/// Items asked for: each its path and its name as shown.
type Items = Vec<(String, String)>;

/// A rename waiting for the look's warning about its extension.
struct Waiting {
    hwnd: HWND,
    steps: Vec<Step>,
    close: bool,
    kept: bool,
}

/// Readings finished and not handled yet.
static READ_DONE: Mutex<Vec<Reading>> = Mutex::new(Vec::new());
/// Readings still running (the program stays while one runs).
static READING: AtomicUsize = AtomicUsize::new(0);
/// The items (`key_of`) being read for a window not open yet: a second request for them while
/// they are read opens no second window (checked and filled under this one lock).
static OPENING: Mutex<Vec<String>> = Mutex::new(Vec::new());
/// OK and Apply jobs and renames asked and not told yet: the program stays until each is told,
/// also after its window closed (the review of 2026-12-07, finding 7).
static IN_FLIGHT: AtomicUsize = AtomicUsize::new(0);

/// What OK and Apply did, back on the window's thread.
struct Applied {
    w: usize,
    title: String,
    /// The items' attribute words now, read off the disk.
    now: Vec<(String, u32)>,
    outcome: Outcome,
    /// The rename still to do (after every attribute change went well), with the item's proof.
    rename: Option<(Target, String, ItemProof)>,
    close: bool,
    /// A folder's Read-only change was left out (the window says so).
    kept: bool,
    /// The one item's path and name as shown (the messages' name for it).
    single: Option<(String, String)>,
}
static APPLY_DONE: Mutex<Vec<Applied>> = Mutex::new(Vec::new());

/// A rename ended, back on the window's thread.
struct Renamed {
    w: usize,
    title: String,
    old: String,
    typed: String,
    end: RenameEnd,
    outcome: Outcome,
    kept: bool,
    single: Option<(String, String)>,
}
static RENAME_DONE: Mutex<Vec<Renamed>> = Mutex::new(Vec::new());

thread_local! {
    /// A rename waiting for the look's warning about its extension.
    static WARNING: RefCell<Option<Waiting>> = const { RefCell::new(None) };
    /// Windows' own Properties window was asked for (it runs on the shell's threads in this
    /// program, which must not end under it): until when it may still come, and the thread's
    /// timer that wakes the message loop to look again.
    static SHEET: Cell<Option<(Instant, usize)>> = const { Cell::new(None) };
}

/// How long Windows' own Properties window, once asked for, has to show before the program may
/// end without it.
const SHEET_PATIENCE: Duration = Duration::from_secs(10);

/// A Properties window is open, being read, or has something still to tell; or Windows' own
/// Properties window asked for here is open (the program stays meanwhile).
pub(crate) fn alive() -> bool {
    reading()
        || !kit::windows::<PropsHost>().is_empty()
        || IN_FLIGHT.load(Ordering::SeqCst) > 0
        // A message told after its window closed (folder windows' own messages close with them).
        || !kit::windows::<confirm::MessageHost>().is_empty()
        || sheet_kept()
}

/// A window is still being read.
pub(crate) fn reading() -> bool {
    READING.load(Ordering::SeqCst) > 0 || READ_DONE.lock().is_ok_and(|r| !r.is_empty())
}

fn post(what: usize, extra: isize) {
    let hub = super::HUB_FOR_THREADS.load(Ordering::SeqCst);
    // SAFETY: posting to the program's own hidden window.
    unsafe { PostMessageW(hub as HWND, WM_PROPS.id(), what, extra) };
}

fn key_of(items: &[(String, String)]) -> String {
    let mut ids: Vec<String> = items.iter().map(|(id, _)| id.to_lowercase()).collect();
    ids.sort();
    ids.join("\n")
}

/// Windows' own Properties window for `targets` (in this program: it stays while that is open).
fn windows_own(targets: &[Target]) {
    if targets.is_empty() {
        return;
    }
    file_ops::properties(targets);
    // SAFETY: a timer of this thread (no window): it only wakes the message loop every second,
    // so that `alive` is asked again.
    let timer = unsafe { SetTimer(null_mut(), 0, 1_000, None) };
    SHEET.with(|s| {
        if let Some((_, old)) = s.get() {
            // SAFETY: the thread's own timer.
            unsafe { KillTimer(null_mut(), old) };
        }
        s.set(Some((Instant::now() + SHEET_PATIENCE, timer)));
    });
}

/// Whether Windows' own Properties window asked for here may still come or is open.
fn sheet_kept() -> bool {
    SHEET.with(|s| match s.get() {
        None => false,
        Some((until, timer)) => {
            if Instant::now() < until || windows_sheet_open() {
                return true;
            }
            // SAFETY: the thread's own timer.
            unsafe { KillTimer(null_mut(), timer) };
            s.set(None);
            false
        }
    })
}

/// A dialog window of Windows' (class "#32770": its Properties sheets, its messages) shows in
/// this program.
fn windows_sheet_open() -> bool {
    unsafe extern "system" fn each(hwnd: HWND, found: LPARAM) -> i32 {
        let mut pid = 0u32;
        let mut class = [0u16; 16];
        // SAFETY: plain queries of a window Windows hands the callback; buffers of the lengths given.
        unsafe {
            GetWindowThreadProcessId(hwnd, &mut pid);
            if pid == GetCurrentProcessId() && IsWindowVisible(hwnd) != 0 {
                let n = GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32).max(0) as usize;
                if String::from_utf16_lossy(&class[..n]) == "#32770" {
                    *(found as *mut bool) = true;
                    return 0;
                }
            }
        }
        1
    }
    let mut found = false;
    // SAFETY: the callback above, given a pointer to `found`, which outlives the call.
    unsafe { EnumWindows(Some(each), &mut found as *mut bool as LPARAM) };
    found
}

/// Properties of `targets` (files and folders: `file_props::route` chose them) from a folder window.
pub(crate) fn open_targets(targets: Vec<Target>, by_keyboard: bool) {
    open(targets.into_iter().map(|t| (t.id, t.name)).collect(), by_keyboard);
}

/// Opens the window of `items` (each its path and name as shown), or brings its open one forward.
/// The routing test is made again here (a hand-over can come from any program): what is no item
/// of Bevel95's window goes to Windows' own window, or nowhere (logged without the path).
pub(crate) fn open(items: Vec<(String, String)>, by_keyboard: bool) {
    let mut ours = Vec::new();
    let mut theirs = Vec::new();
    for (id, name) in items {
        match props::handed(&id) {
            Handed::Ours => ours.push((id, name)),
            Handed::Windows(kind) => theirs.push(Target { id, name, kind }),
            Handed::Dropped => log("Properties: an item handed over is no path of a disk; nothing opens for it"),
        }
    }
    if !theirs.is_empty() {
        log("Properties: items handed over that are no files or folders of Bevel95's window; Windows' own window");
        windows_own(&theirs);
    }
    if ours.is_empty() {
        return;
    }
    let key = key_of(&ours);
    {
        let Ok(mut opening) = OPENING.lock() else { return };
        for hwnd in kit::windows::<PropsHost>() {
            if kit::scope::<PropsHost, _>(hwnd, || kit::with::<PropsHost, _>(|h| h.key == key)).unwrap_or(false) {
                // SAFETY: our own window.
                unsafe {
                    if IsIconic(hwnd) != 0 {
                        ShowWindow(hwnd, SW_RESTORE);
                    }
                    SetForegroundWindow(hwnd);
                }
                return;
            }
        }
        if opening.contains(&key) {
            // Being read for its window just now: that one window comes.
            return;
        }
        opening.push(key.clone());
    }
    let Some((era, look)) = super::the_look() else {
        forget_opening(&key);
        return;
    };
    let depth = look.theme.depth;
    READING.fetch_add(1, Ordering::SeqCst);
    let reader_key = key.clone();
    let started = std::thread::Builder::new().name("properties reader".into()).spawn(move || {
        bevel_winkit::com::init();
        // Shortcut files (a folder of such a name is a folder) are Windows' own.
        let (shortcuts, rest): (Items, Items) =
            ours.into_iter().partition(|(id, _)| props::attributes_now(id).is_some_and(|a| props::is_shortcut_file(id, a)));
        let theirs: Vec<Target> = shortcuts.into_iter().map(|(id, name)| Target { id, name, kind: ItemKind::File }).collect();
        let outcome = match rest.len() {
            0 => None,
            1 => Some(
                props::read_one(&rest[0].0, &rest[0].1, era, depth)
                    .map(|(facts, proof)| {
                        let count = if facts.folder { vec![facts.id.clone()] } else { Vec::new() };
                        Read { keys: by_keyboard, proofs: vec![(facts.id.clone(), proof)], subject: Subject::One(Box::new(facts)), count }
                    })
                    .map_err(|e| (rest.clone(), e)),
            ),
            _ => Some(
                props::read_several(&rest, era, depth)
                    .map(|(several, proofs)| {
                        let ids: Vec<String> = several.items.iter().map(|i| i.0.clone()).collect();
                        Read { keys: by_keyboard, proofs: ids.iter().cloned().zip(proofs).collect(), subject: Subject::Several(Box::new(several)), count: ids }
                    })
                    .map_err(|e| (rest.clone(), e)),
            ),
        };
        READ_DONE.lock().map(|mut d| d.push(Reading { key: reader_key, theirs, outcome })).ok();
        READING.fetch_sub(1, Ordering::SeqCst);
        post(READ, 0);
    });
    if let Err(e) = started {
        READING.fetch_sub(1, Ordering::SeqCst);
        forget_opening(&key);
        log(&format!("Properties: could not start reading ({e})"));
    }
}

fn forget_opening(key: &str) {
    if let Ok(mut o) = OPENING.lock() {
        o.retain(|k| k != key);
    }
}

/// The hidden window heard `WM_PROPS`.
pub(crate) fn message(what: usize, extra: isize) {
    match what {
        READ => {
            let done = READ_DONE.lock().map(|mut d| std::mem::take(&mut *d)).unwrap_or_default();
            for r in done {
                forget_opening(&r.key);
                if !r.theirs.is_empty() {
                    log("Properties: a shortcut file among the items; Windows' own window for it");
                    windows_own(&r.theirs);
                }
                match r.outcome {
                    Some(Ok(read)) => open_window(r.key, read),
                    Some(Err((items, code))) => cannot_read(&items, code),
                    None => {}
                }
            }
        }
        COUNTED => {
            for hwnd in kit::windows::<PropsHost>() {
                kit::scope::<PropsHost, _>(hwnd, || {
                    let c = kit::with::<PropsHost, _>(|h| h.counted.lock().ok().and_then(|mut c| c.take())).flatten();
                    if let Some(c) = c {
                        kit::update::<PropsHost>(|h| h.form.counted = Some(c));
                    }
                });
            }
        }
        APPLIED => applied(),
        RENAMED => renamed(),
        WARNING_ANSWERED => warning_answered(extra != 0),
        _ => {}
    }
}

/// The items could not be read (a path Windows cannot take, such as one longer than 260
/// characters; gone meanwhile): the person is told, with Windows' words, and Windows' own window
/// opens for them instead (the fallback that always works; the review of 2026-12-07, finding 9).
fn cannot_read(items: &[(String, String)], code: u32) {
    log(&format!("Properties: the item could not be read (error {code}); Windows' own window instead"));
    let first = items.first().map(|(id, n)| if n.is_empty() { file_name(id) } else { n.clone() }).unwrap_or_default();
    show(null_mut(), &words::title(&first, items.len() > 1), &words::cannot_read_message(&props::error_words(code)));
    let targets: Vec<Target> = items.iter().map(|(id, name)| Target { id: id.clone(), name: name.clone(), kind: ItemKind::File }).collect();
    windows_own(&targets);
}

fn open_window(key: String, r: Read) {
    let Some((era, look)) = super::the_look() else { return };
    let stop = Arc::new(AtomicBool::new(false));
    let counted = Arc::new(Mutex::new(None));
    let form = FileProps::new(era, r.subject, r.keys);
    let n = kit::windows::<PropsHost>().len() as i32;
    let work = super::work_area(None);
    let scale = look.scale;
    let host = PropsHost { form, key, proofs: r.proofs, stop: stop.clone(), counted: counted.clone() };
    // Cascaded from the screen's top left, as Explorer placed its sheets (88, 110, 132 ...).
    let step = scale.at(88 + 22 * (n % 12));
    let opened = kit::open_another(Kind::Program { small: None, big: None }, host, look, |_, _| (work.left + step, work.top + step));
    if opened.is_none() {
        log("Properties: the window could not open");
        return;
    }
    if !r.count.is_empty() {
        let paths = r.count;
        let started = std::thread::Builder::new().name("properties count".into()).spawn(move || {
            props::count(&paths, &stop, |c| {
                if let Ok(mut slot) = counted.lock() {
                    *slot = Some(c);
                }
                post(COUNTED, 0);
            });
        });
        if let Err(e) = started {
            log(&format!("Properties: could not start counting ({e})"));
        }
    }
}

fn file_name(id: &str) -> String {
    Path::new(id).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| id.to_string())
}

/// Tells the person `text`: in the look's message box above the window `hwnd` while it is open,
/// else in a message box of its own (a failure after the window was closed is still told; the
/// review of 2026-12-07, finding 7).
fn show(hwnd: HWND, title: &str, text: &str) {
    let Some((era, look)) = super::the_look() else { return };
    let open = !hwnd.is_null() && kit::windows::<PropsHost>().contains(&hwnd);
    let place = if open {
        confirm::Place { look, era, kind: Kind::Owned { owner: hwnd }, work: super::work_area(Some(hwnd)) }
    } else {
        confirm::Place { look, era, kind: Kind::Owned { owner: null_mut() }, work: super::work_area(None) }
    };
    confirm::show_message(place, title, text);
}

fn message_box(hwnd: HWND, text: &str) {
    let title = kit::scope::<PropsHost, _>(hwnd, || kit::with::<PropsHost, _>(|h| h.form.title_text())).unwrap_or_default();
    show(hwnd, &title, text);
}

/// A button of the window.
fn activated(part: Part) {
    let Some(hwnd) = kit::hwnd::<PropsHost>() else { return };
    let asked = kit::with::<PropsHost, _>(|h| h.form.asked(part)).flatten();
    match asked {
        Some(Asked::Close) => kit::close::<PropsHost>(),
        Some(Asked::NotBuilt(name)) => message_box(hwnd, &words::not_yet(name)),
        Some(Asked::Apply { steps, close, kept }) => apply(hwnd, steps, close, kept),
        None => {}
    }
}

/// OK (`close`) or Apply: the rename's checks first (as the folder windows' rename: a name Windows
/// cannot take is refused with the look's message; a changed extension asks the look's question),
/// then the steps.
fn apply(hwnd: HWND, steps: Vec<Step>, close: bool, kept: bool) {
    let rename = steps.iter().find_map(|s| match s {
        Step::Rename { id, to } => Some((id.clone(), to.clone())),
        _ => None,
    });
    if let Some((id, typed)) = &rename {
        if bevel_core::rename_warning::bad_name(typed) {
            if let Some(place) = super::confirm_place(hwnd) {
                confirm::bad_name(place, || {});
            }
            return;
        }
        let (shown, folder) = kit::with::<PropsHost, _>(|h| match &h.form.subject {
            Subject::One(f) => (f.shown.clone(), f.folder),
            Subject::Several(_) => (String::new(), false),
        })
        .unwrap_or_default();
        let old = Path::new(id);
        let old_name = old.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let new_name = file_ops::new_file_name(old, &shown, typed, folder);
        if bevel_core::rename_warning::warns(&old_name, &new_name, folder, file_ops::known_type) {
            // Another rename's question is open (a folder window's, another Properties window's):
            // this Apply waits, the window as it is (an outside review of 2026-12-12, finding 29).
            if confirm::rename_warning_waiting() || WARNING.with(|w| w.borrow().as_ref().is_some_and(|w| w.hwnd != hwnd)) {
                log("Properties: another rename's question is open; this Apply waits");
                return;
            }
            let Some((era, look)) = super::the_look() else { return };
            WARNING.with(|w| *w.borrow_mut() = Some(Waiting { hwnd, steps, close, kept }));
            let keys = kit::with::<PropsHost, _>(|h| h.form.keys).unwrap_or(false);
            confirm::ask_rename(look, era, Kind::Owned { owner: hwnd }, super::work_area(Some(hwnd)), keys, |yes| {
                post(WARNING_ANSWERED, isize::from(yes));
            });
            return;
        }
    }
    carry_out(hwnd, steps, close, kept);
}

fn warning_answered(yes: bool) {
    let Some(Waiting { hwnd, steps, close, kept }) = WARNING.with(|w| w.borrow_mut().take()) else { return };
    if !kit::windows::<PropsHost>().contains(&hwnd) {
        return;
    }
    if yes {
        kit::scope::<PropsHost, _>(hwnd, || carry_out(hwnd, steps, close, kept));
    } else {
        // No: the window stays as it is, the name box with the name typed.
        bevel_winkit::util::take_focus(hwnd);
    }
}

/// Carries out the steps on a counted file job: the attribute changes, each item checked first;
/// then (back here) the rename. Nothing at all when nothing changed; a folder's Read-only change
/// left out is told (`kept`).
fn carry_out(hwnd: HWND, steps: Vec<Step>, close: bool, kept: bool) {
    let Some((proofs, title, items, single)) = kit::with::<PropsHost, _>(|h| {
        let single = match &h.form.subject {
            Subject::One(f) => Some((f.id.clone(), f.shown.clone())),
            Subject::Several(_) => None,
        };
        (h.proofs.clone(), h.form.title_text(), h.form.items(), single)
    }) else {
        return;
    };
    let rename = steps.iter().find_map(|s| match s {
        Step::Rename { id, to } => Some((id.clone(), to.clone())),
        _ => None,
    });
    let attrs: Vec<Step> = steps.into_iter().filter(|s| matches!(s, Step::Attributes { .. })).collect();
    if attrs.is_empty() && rename.is_none() {
        if kept {
            // Nothing to write: the box shows the item's bit again, and the window says why.
            kit::update::<PropsHost>(|h| {
                let now = h.form.items();
                h.form.applied_now(&now, None);
            });
            show(hwnd, &title, words::FOLDER_READ_ONLY);
        } else if close {
            kit::close::<PropsHost>();
        }
        return;
    }
    kit::update::<PropsHost>(|h| h.form.busy = true);
    let rename_target = rename.and_then(|(id, typed)| {
        let (shown, folder) = match &single {
            Some((_, shown)) => (shown.clone(), items.first().is_some_and(|i| i.1 & plan::FOLDER != 0)),
            None => (String::new(), false),
        };
        let proof = proofs.iter().find(|(i, _)| *i == id).map(|p| p.1)?;
        Some((Target { id, name: shown, kind: if folder { ItemKind::Folder } else { ItemKind::File } }, typed, proof))
    });
    let w = hwnd as usize;
    IN_FLIGHT.fetch_add(1, Ordering::SeqCst);
    let started = file_ops::on_thread("properties", move || {
        // Every item on its own: one gone or refused does not stop the others (finding 2).
        let outcome = plan::carry_out(attrs, |s| {
            let Step::Attributes { id, from, to } = s else { return Ok(()) };
            match proofs.iter().find(|(i, _)| i == id) {
                Some((_, proof)) => props::set_attributes(id, *from, *to, proof),
                None => Err(plan::GONE),
            }
        });
        // The words as they now are, read off the disk (as after any file operation).
        let now: Vec<(String, u32)> = items.iter().filter_map(|(id, _)| props::attributes_now(id).map(|a| (id.clone(), a))).collect();
        let done = Applied { w, title, now, outcome, rename: rename_target, close, kept, single };
        APPLY_DONE.lock().map(|mut d| d.push(done)).ok();
        post(APPLIED, 0);
    });
    if !started {
        IN_FLIGHT.fetch_sub(1, Ordering::SeqCst);
        kit::update::<PropsHost>(|h| h.form.busy = false);
    }
}

/// The name a message gives the item `id`: the one item's name as shown, else its file name.
fn name_in(single: &Option<(String, String)>, id: &str) -> String {
    match single {
        Some((one, shown)) if one == id && !shown.is_empty() => shown.clone(),
        _ => file_name(id),
    }
}

fn applied() {
    let done = APPLY_DONE.lock().map(|mut d| std::mem::take(&mut *d)).unwrap_or_default();
    for a in done {
        IN_FLIGHT.fetch_sub(1, Ordering::SeqCst);
        let hwnd = a.w as HWND;
        let open = kit::windows::<PropsHost>().contains(&hwnd);
        if open {
            kit::scope::<PropsHost, _>(hwnd, || kit::update::<PropsHost>(|h| h.form.applied_now(&a.now, None)));
        }
        match a.rename {
            // A rename only after every attribute change went well; the item is checked again on
            // the rename's own thread, and the window stays busy until it has ended (finding 6).
            Some((target, typed, proof)) if a.outcome.failed.is_empty() => {
                if open {
                    kit::scope::<PropsHost, _>(hwnd, || kit::update::<PropsHost>(|h| h.form.busy = true));
                }
                IN_FLIGHT.fetch_add(1, Ordering::SeqCst);
                let (w, title, outcome, kept, single, old, name) = (a.w, a.title.clone(), a.outcome.clone(), a.kept, a.single.clone(), target.id.clone(), typed.clone());
                file_ops::rename_checked(target, typed, move |id| props::same_item(id, &proof), move |end| {
                    let r = Renamed { w, title, old, typed: name, end, outcome, kept, single };
                    RENAME_DONE.lock().map(|mut d| d.push(r)).ok();
                    post(RENAMED, 0);
                });
                // OK closes the window once the rename has started (it is told without it).
                if a.close && open {
                    kit::scope::<PropsHost, _>(hwnd, kit::close::<PropsHost>);
                }
            }
            rename => {
                let end = if rename.is_some() { NameEnd::NotTried } else { NameEnd::NotAsked };
                match plan::tell(&a.outcome, end, a.kept, |id| name_in(&a.single, id), props::error_words) {
                    // Something to tell: the window stays (OK too), showing what is now true.
                    Some(text) => show(hwnd, &a.title, &text),
                    None if a.close && open => kit::scope::<PropsHost, _>(hwnd, kit::close::<PropsHost>),
                    None => {}
                }
            }
        }
    }
}

fn renamed() {
    let done = RENAME_DONE.lock().map(|mut d| std::mem::take(&mut *d)).unwrap_or_default();
    for r in done {
        IN_FLIGHT.fetch_sub(1, Ordering::SeqCst);
        let hwnd = r.w as HWND;
        if kit::windows::<PropsHost>().contains(&hwnd) {
            kit::scope::<PropsHost, _>(hwnd, || match &r.end {
                RenameEnd::Renamed(new_id) => {
                    let proof = props::proof_of(new_id);
                    let attrs = props::attributes_now(new_id).unwrap_or(0);
                    kit::update::<PropsHost>(|h| {
                        if let Some(p) = proof {
                            h.proofs.retain(|(i, _)| *i != r.old);
                            h.proofs.push((new_id.clone(), p));
                        }
                        h.key = new_id.to_lowercase();
                        h.form.applied_now(&[(r.old.clone(), attrs)], Some((new_id.clone(), r.typed.clone())));
                    });
                    let title = kit::with::<PropsHost, _>(|h| h.form.title_text()).unwrap_or_default();
                    let t = wide(&title);
                    // SAFETY: our own window and a null-terminated title (its task button follows).
                    unsafe { SetWindowTextW(hwnd, t.as_ptr()) };
                }
                _ => kit::update::<PropsHost>(|h| h.form.busy = false),
            });
        }
        let end = match &r.end {
            RenameEnd::Gone => NameEnd::Gone(r.old.clone()),
            // Renamed, or Windows' own message told why not.
            _ => NameEnd::Told,
        };
        if let Some(text) = plan::tell(&r.outcome, end, r.kept, |id| name_in(&r.single, id), props::error_words) {
            show(hwnd, &r.title, &text);
        }
    }
}
