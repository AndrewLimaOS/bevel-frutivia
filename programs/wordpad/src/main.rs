//! WordPad's Windows side. The document, its RTF reader/writer and the window
//! are `bevel_core::wordpad`; this host owns files (Windows' Open and Save As
//! windows through `bevel_winkit::file_window`, off the window's thread),
//! the clipboard, and the question before unsaved work is lost. RTF files
//! open and save as RTF; `.txt` files as plain text, as the classic program
//! did. A file argument opens that file.
#![windows_subsystem = "windows"]

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::ptr::null_mut;

use bevel_core::wordpad::{self, Command, Document, Part, WordPadWindow};
use bevel_winkit::file_window::{self, Ask};
use bevel_winkit::kit::{self, Hosted, Kind};
use bevel_winkit::log::log;
use bevel_winkit::{look, menu, off_thread};
use bevel_winkit::util::wide;
use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromRect};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetWindowRect, MB_ICONERROR, MB_ICONINFORMATION, MB_ICONQUESTION, MB_OK, MB_YESNOCANCEL, MessageBoxW, SW_MINIMIZE,
    ShowWindow,
};

/// What to do once the document is saved (or the person said not to save).
#[derive(Clone, Copy, PartialEq, Eq)]
enum After {
    Nothing,
    New,
    Open,
    Exit,
}

thread_local! {
    /// A file window or a read/write is in flight: commands wait.
    static BUSY: Cell<bool> = const { Cell::new(false) };
    static OWN_HWND: Cell<HWND> = const { Cell::new(null_mut()) };
}

struct Pad {
    form: WordPadWindow,
    /// The file being edited, whole path; `None` is a new document.
    path: Option<PathBuf>,
}

impl Hosted for Pad {
    type F = WordPadWindow;

    fn form(&self) -> &WordPadWindow {
        &self.form
    }
    fn form_mut(&mut self) -> &mut WordPadWindow {
        &mut self.form
    }
    fn activate(part: Part) {
        match part {
            Part::Minimize => {
                if let Some(hwnd) = kit::hwnd::<Pad>() {
                    // SAFETY: our own window.
                    unsafe { ShowWindow(hwnd, SW_MINIMIZE) };
                }
            }
            Part::Close => leave_then(After::Exit),
            Part::Menu(first) => menu_bar(first),
            Part::Icon => menu::track_window::<Pad>(Part::Icon, |form| form.era(), false, false),
            Part::Ask(command) => run(command),
            _ => {}
        }
    }
    fn request_close() {
        leave_then(After::Exit);
    }
    fn created(hwnd: HWND) {
        OWN_HWND.with(|own| own.set(hwnd));
    }
    fn query_end_session(&mut self) -> bool {
        if !self.form.modified() {
            return true;
        }
        // Unsaved work: not yet, and the save question is asked (as Notepad
        // does it: Windows shows WordPad is holding the session end).
        let hwnd = OWN_HWND.with(Cell::get);
        if !hwnd.is_null() {
            // SAFETY: our own window; the question opens when it comes back.
            unsafe { windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(hwnd, windows_sys::Win32::UI::WindowsAndMessaging::WM_CLOSE, 0, 0) };
        }
        log("WordPad: Windows asked to end with unsaved work; the question was asked first");
        false
    }
    fn look_changed() {
        let (era, paints) = look::load();
        kit::with::<Pad, _>(|pad| pad.form.set_era(era));
        kit::set_program_icons::<Pad>(&wordpad::program_icon(16), &wordpad::program_icon(32));
        kit::retheme_with::<Pad>(paints, |w, h, now| on_screen((now.left, now.top), w, h));
    }
}

fn owner() -> HWND {
    kit::hwnd::<Pad>().unwrap_or(null_mut())
}

fn tell(message: &str, icon: u32) {
    // SAFETY: our own window (or none) and terminated strings.
    unsafe { MessageBoxW(owner(), wide(message).as_ptr(), wide("WordPad").as_ptr(), MB_OK | icon) };
}

fn hold(on: bool) {
    BUSY.with(|busy| busy.set(on));
    if let Some(hwnd) = kit::hwnd::<Pad>() {
        // SAFETY: our own window.
        unsafe { EnableWindow(hwnd, i32::from(!on)) };
    }
}

fn busy() -> bool {
    BUSY.with(Cell::get)
}

fn run(command: Command) {
    if busy() {
        return;
    }
    // What the form owns (editing, formatting, undo, view) it does itself.
    let handled = kit::with::<Pad, _>(|pad| pad.form.command(command)).unwrap_or(false);
    if handled {
        kit::update::<Pad>(|_| {});
        return;
    }
    match command {
        Command::New => leave_then(After::New),
        Command::Open => leave_then(After::Open),
        Command::Save => save_then(After::Nothing, false),
        Command::SaveAs => save_then(After::Nothing, true),
        Command::Exit => leave_then(After::Exit),
        Command::Cut => {
            let text = kit::with::<Pad, _>(|pad| pad.form.cut_text()).flatten();
            if let Some(text) = text {
                bevel_winkit::clipboard::set_text(owner(), &text);
                kit::update::<Pad>(|_| {});
            }
        }
        Command::Copy => {
            if let Some(text) = kit::with::<Pad, _>(|pad| pad.form.copy_text()).flatten() {
                bevel_winkit::clipboard::set_text(owner(), &text);
            }
        }
        Command::Paste => {
            if let Some(text) = kit::clipboard_text() {
                kit::update::<Pad>(|pad| pad.form.paste_text(&text));
            }
        }
        Command::About => tell(
            "WordPad\n\nBevel Frutivia's recreation of the classic word processor. \
             It reads and writes RTF and plain text; no Microsoft code or assets.",
            MB_ICONINFORMATION,
        ),
        _ => {}
    }
}

fn menu_bar(first: usize) {
    let menu = menu::MenuBar {
        count: wordpad::MENUS.len(),
        title_rect: WordPadWindow::title_rect,
        menu: |form, title| (form.era(), form.menu(title)),
        show_menu: WordPadWindow::show_menu,
        back_to_bar: WordPadWindow::back_to_bar,
        reached_by_keyboard: WordPadWindow::reached_by_keyboard,
        selection: None,
    };
    if let Some(choice) = menu::track_bar::<Pad>(first, menu)
        && let Some(command) = kit::with::<Pad, _>(|pad| pad.form.command_at(choice.title, choice.row)).flatten()
    {
        run(command);
    }
}

/// The classic question before unsaved work is lost, then `after`.
fn leave_then(after: After) {
    if busy() {
        return;
    }
    let modified = kit::with::<Pad, _>(|pad| pad.form.modified()).unwrap_or(false);
    if !modified {
        go(after);
        return;
    }
    let name = kit::with::<Pad, _>(|pad| {
        pad.path
            .as_ref()
            .and_then(|path| path.file_name().map(|name| name.to_string_lossy().into_owned()))
            .unwrap_or_else(|| "Document".to_string())
    })
    .unwrap_or_else(|| "Document".to_string());
    let message = wide(&format!("Save changes to {name}?"));
    // SAFETY: our own window and terminated strings.
    let answer = unsafe { MessageBoxW(owner(), message.as_ptr(), wide("WordPad").as_ptr(), MB_YESNOCANCEL | MB_ICONQUESTION) };
    match answer {
        6 => save_then(after, false), // IDYES
        7 => go(after),               // IDNO
        _ => {}                       // Cancel: stay.
    }
}

fn go(after: After) {
    match after {
        After::Nothing => {}
        After::New => {
            kit::update::<Pad>(|pad| {
                pad.path = None;
                pad.form.set_document(Document::new(), None);
            });
        }
        After::Open => open_window(),
        After::Exit => kit::close::<Pad>(),
    }
}

fn ask(title: &str, name: &str, extension: Option<&str>) -> Option<Ask> {
    let hwnd = kit::hwnd::<Pad>()?;
    let mut rect = RECT::default();
    // SAFETY: our own window and a valid out-pointer.
    unsafe { GetWindowRect(hwnd, &mut rect) };
    let folder = kit::with::<Pad, _>(|pad| {
        pad.path
            .as_ref()
            .and_then(|path| path.parent().map(|dir| dir.to_string_lossy().into_owned()))
    })
    .flatten();
    Some(Ask {
        title: title.to_string(),
        kinds: vec![
            ("Rich Text Format (*.rtf)".to_string(), "*.rtf".to_string()),
            ("Text Documents (*.txt)".to_string(), "*.txt".to_string()),
            ("All Files (*.*)".to_string(), "*.*".to_string()),
        ],
        folder,
        name: name.to_string(),
        extension: extension.map(str::to_string),
        over: rect,
    })
}

fn open_window() {
    let Some(ask) = ask("Open", "", None) else { return };
    hold(true);
    let started = off_thread::run("wordpad open window", move || file_window::open(&ask), |chosen| match chosen {
        Some(path) => read_file(PathBuf::from(path)),
        None => hold(false),
    });
    if !started {
        hold(false);
    }
}

/// Reads `path` (RTF by content or extension, else plain text) into the window.
fn read_file(path: PathBuf) {
    hold(true);
    let reading = path.clone();
    let started = off_thread::run(
        "wordpad read",
        move || std::fs::read(&reading).map(|bytes| (bytes, reading)),
        |result| {
            hold(false);
            match result {
                Ok((bytes, path)) => {
                    let is_rtf = bytes.starts_with(b"{\\rtf")
                        || path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("rtf"));
                    let doc = if is_rtf {
                        match Document::from_rtf(&bytes) {
                            Ok(doc) => doc,
                            Err(error) => {
                                log("WordPad: an RTF file could not be read");
                                tell(&format!("This file could not be opened as RTF.\n\n{error}"), MB_ICONERROR);
                                return;
                            }
                        }
                    } else {
                        Document::from_plain_text(&decode_text(&bytes))
                    };
                    let name = path.file_name().map(|name| name.to_string_lossy().into_owned());
                    kit::update::<Pad>(|pad| {
                        pad.path = Some(path);
                        pad.form.set_document(doc, name);
                    });
                }
                Err(error) => {
                    log("WordPad: a file could not be read");
                    tell(&format!("This file could not be opened.\n\n{error}"), MB_ICONERROR);
                }
            }
        },
    );
    if !started {
        hold(false);
    }
}

/// Plain text as WordPad met it: UTF-8 (with or without BOM), UTF-16 with a
/// BOM, else Windows-1252 bytes widened one by one.
fn decode_text(bytes: &[u8]) -> String {
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        let units: Vec<u16> = rest.as_chunks::<2>().0.iter().map(|pair| u16::from_le_bytes(*pair)).collect();
        return String::from_utf16_lossy(&units);
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        let units: Vec<u16> = rest.as_chunks::<2>().0.iter().map(|pair| u16::from_be_bytes(*pair)).collect();
        return String::from_utf16_lossy(&units);
    }
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    match std::str::from_utf8(bytes) {
        Ok(text) => text.to_string(),
        Err(_) => bytes.iter().map(|&byte| byte as char).collect(),
    }
}

/// Save (asking for a name when there is none, or always for Save As), then
/// `after`. The format follows the extension: `.txt` is plain text, anything
/// else RTF.
fn save_then(after: After, save_as: bool) {
    let path = kit::with::<Pad, _>(|pad| pad.path.clone()).flatten();
    match path {
        Some(path) if !save_as => write_file(path, after),
        _ => {
            let name = path
                .as_ref()
                .and_then(|path| path.file_name().map(|name| name.to_string_lossy().into_owned()))
                .unwrap_or_else(|| "Document.rtf".to_string());
            let Some(ask) = ask("Save As", &name, Some("rtf")) else { return };
            hold(true);
            let started = off_thread::run("wordpad save window", move || file_window::save(&ask), move |chosen| match chosen {
                Some(path) => write_file(PathBuf::from(path), after),
                None => hold(false),
            });
            if !started {
                hold(false);
            }
        }
    }
}

fn write_file(path: PathBuf, after: After) {
    let Some(bytes) = kit::with::<Pad, _>(|pad| {
        if path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("txt")) {
            let mut text = pad.form.doc.to_plain_text().replace('\n', "\r\n");
            if !text.is_empty() {
                text.push_str("\r\n");
            }
            text.into_bytes()
        } else {
            pad.form.doc.to_rtf().into_bytes()
        }
    }) else {
        hold(false);
        return;
    };
    hold(true);
    let writing = path.clone();
    let started = off_thread::run(
        "wordpad write",
        move || {
            bevel_winkit::document::write_document(&writing, &bytes).map_err(|refusal| {
                use bevel_winkit::document::Refusal;
                match refusal {
                    Refusal::ReadOnly => "the file is read-only".to_string(),
                    Refusal::SeveralNames => "the file has more than one name (hard links)".to_string(),
                    Refusal::BadName => "Windows cannot keep that file name".to_string(),
                    Refusal::Failed(code) => format!("Windows refused the write (error {})", code.unwrap_or(0)),
                    Refusal::Parted { old, new } => {
                        format!("saving went wrong part way; copies are kept beside it as {old} and {new}")
                    }
                }
            })
        },
        move |result| {
            hold(false);
            match result {
                Ok(()) => {
                    let name = path.file_name().map(|name| name.to_string_lossy().into_owned());
                    kit::update::<Pad>(|pad| {
                        pad.path = Some(path);
                        pad.form.mark_saved(name);
                    });
                    go(after);
                }
                Err(why) => {
                    log("WordPad: a file could not be written");
                    tell(&format!("This file could not be saved.\n\n{why}"), MB_ICONERROR);
                }
            }
        },
    );
    if !started {
        hold(false);
    }
}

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
    let Some(args) = bevel_winkit::log::program_start() else {
        return;
    };
    bevel_winkit::shell::start_in_profile();
    bevel_winkit::log::started();
    bevel_winkit::panic::install(bevel_winkit::panic::close_windows_after);
    bevel_winkit::font::extra::install();
    look::dpi_aware();
    let (era, paints) = look::load();
    let kind = Kind::Program { small: Some(wordpad::program_icon(16)), big: Some(wordpad::program_icon(32)) };
    let work = look::main_screen().0;
    let centered = |w: i32, h: i32| {
        on_screen((work.left + (work.right - work.left - w) / 2, work.top + (work.bottom - work.top - h) / 2), w, h)
    };
    if kit::open_as(kind, Pad { form: WordPadWindow::new(era), path: None }, paints, centered).is_none() {
        log("WordPad: its window could not be made");
        return;
    }
    if let Some(file) = args.first() {
        let path = Path::new(file);
        if path.is_file() {
            read_file(path.to_path_buf());
        } else {
            log("WordPad: the file named on the command line was not found");
            tell(&format!("{file} was not found."), MB_ICONERROR);
        }
    }
    kit::run_until_closed::<Pad>();
}
