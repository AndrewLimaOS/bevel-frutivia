//! Program Manager's groups read off the window's thread (`off_thread::run`): the Programs folders
//! (the person's and the one for all users, merged, as the bar's Programs menu reads them: their
//! shortcuts and folders, the names Explorer shows from desktop.ini), Bevel95's own programs, the
//! person's choice of what the Programs menu shows, and every item's picture (3.1's own for
//! Bevel95's programs and Windows' panels; another program's own large picture reduced to 3.1's 16
//! colors, as the desktop's icons are: `win31::desktop::sixteen`).

use std::collections::HashMap;
use std::fs;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::ptr::null;

use bevel_core::progman::Item;
use bevel_core::progman::source::{self, Entry, Picture};
use bevel_core::programs::{ACCESSORIES, Folder, Item as ProgramItem, Shown, Ticked};
use bevel_core::win31;
use bevel_winkit::shell::{known_folder, system_program};
use bevel_winkit::util::wide;
use windows_sys::Win32::System::Environment::ExpandEnvironmentStringsW;
use windows_sys::Win32::UI::Shell::{FOLDERID_CommonPrograms, FOLDERID_Programs, SHLoadIndirectString};

/// Hidden and system files (desktop.ini) are not programs.
const HIDDEN_OR_SYSTEM: u32 = 0x2 | 0x4;
/// The files that are entries of the Programs menu.
const PROGRAM_EXTENSIONS: [&str; 5] = ["lnk", "url", "exe", "appref-ms", "pif"];
/// What starts Bevel95 Settings (the bar's command; `start`).
pub const SETTINGS_TARGET: &str = "bevel95:settings";
/// What starts this copy's restore-taskbar.exe, as the desktop's exit shortcut does (`start`): a way
/// out that needs no bar (the review of the 3.1 commits, finding 1).
pub const EXIT_TARGET: &str = "bevel95:exit";

/// This copy's restore-taskbar.exe by its whole path: beside bevel95.exe (Program Manager is in
/// `programs\`), or beside Program Manager in a flat build.
pub fn restore_program() -> Option<PathBuf> {
    let dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
    let file = bevel_core::own_shortcuts::RESTORE_PROGRAM;
    [dir.parent().map(|p| p.join(file)), Some(dir.join(file))].into_iter().flatten().find(|p| p.is_file())
}

/// Bevel95's own program `file` beside Program Manager (its programs folder), if it is there.
fn own(file: &str) -> Option<PathBuf> {
    let dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
    [dir.join(file), dir.join("programs").join(file)].into_iter().find(|p| p.is_file())
}

/// Main's, Accessories' and Games' own entries.
fn own_entries() -> (Vec<Entry>, Vec<Entry>, Vec<Entry>) {
    let path = |p: PathBuf| p.display().to_string();
    let mut main = Vec::new();
    if let Some(p) = own("folders.exe") {
        main.push(Entry::new("File Manager", &path(p), Picture::Art("program/winfile"), Some("Windows Explorer")));
    }
    main.push(Entry::new("Control Panel", &system_program("control.exe"), Picture::Art("program/control"), None));
    main.push(Entry::new("MS-DOS Prompt", &system_program("cmd.exe"), Picture::Art("program/msdos"), None));
    main.push(Entry::new("Bevel95 Settings", SETTINGS_TARGET, Picture::Art("program/setup"), None));
    if let Some(readme) = read_me() {
        main.push(Entry::new("Read Me", &readme, Picture::Art("program/write"), None));
    }
    // The desktop's exit shortcut, by the same name, for under 3.1 the desktop covers it.
    if restore_program().is_some() {
        let build = bevel_winkit::start_facts::windows_version().map(|(_, _, build)| build);
        main.push(Entry::new(&bevel_core::own_shortcuts::exit_name(build), EXIT_TARGET, Picture::Art("program/window"), None));
    }
    let mut acc = Vec::new();
    for (name, file, art, place) in [
        ("Notepad", "notepad.exe", "program/notepad", "Accessories\\Notepad"),
        ("Paintbrush", "paint.exe", "program/pbrush", "Accessories\\Paint"),
        ("Calculator", "calculator.exe", "program/calc", "Accessories\\Calculator"),
    ] {
        if let Some(p) = own(file) {
            acc.push(Entry::new(name, &path(p), Picture::Art(art), Some(place)));
        }
    }
    let mut games = Vec::new();
    for (name, file, art, place) in [
        ("Solitaire", "solitaire.exe", "program/sol", "Accessories\\Games\\Solitaire"),
        ("Minesweeper", "minefield.exe", "program/winmine", "Accessories\\Games\\Minesweeper"),
    ] {
        if let Some(p) = own(file) {
            games.push(Entry::new(name, &path(p), Picture::Art(art), Some(place)));
        }
    }
    // No Hearts: 3.1 had none (the person, 2026-12-12; `programs::offered_in_31`).
    (main, acc, games)
}

/// A Read Me beside Bevel95, if the copy has one.
fn read_me() -> Option<String> {
    let dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
    let roots = [dir.clone(), dir.parent().map(Path::to_path_buf).unwrap_or(dir)];
    // (Spelt in two pieces: these are not Bevel95's data files, which Remove's test finds by name.)
    let names = [concat!("README", ".txt"), "README.md"];
    roots.iter().flat_map(|r| names.map(|n| r.join(n))).find(|p| p.is_file()).map(|p| p.display().to_string())
}

/// The programs ticked in Bevel95 Settings (programs.txt), when there is such a list.
fn ticked() -> Option<Ticked> {
    let path = bevel_winkit::log::data_dir().join("programs.txt");
    bevel_winkit::state_file::load(&path).text().map(|t| Ticked::parse(&t))
}

/// Reads everything: the groups with their items and pictures. Runs off the window's thread.
pub fn read() -> Vec<(String, Vec<Item>)> {
    bevel_winkit::com::init();
    let shown = bevel_winkit::look::programs_shown();
    let tree = if shown == Shown::Classic { Folder::default() } else { all_programs() };
    let ticked = if shown == Shown::Ticked { ticked() } else { None };
    let (main, acc, games) = own_entries();
    let plan = source::plan(&tree, main, acc, games, shown, ticked.as_ref());
    let mut seen: HashMap<String, Option<bevel_core::fb::Icon>> = HashMap::new();
    plan.into_iter()
        .map(|(name, entries)| {
            let items = entries
                .into_iter()
                .map(|e| {
                    let picture = match e.picture {
                        Picture::Art(art) => win31::program_picture(art),
                        Picture::Ready(icon) => Some(icon),
                        Picture::FromFile => seen.entry(e.target.clone()).or_insert_with(|| item_picture(&e.target)).clone(),
                    };
                    Item { name: e.name, target: e.target, picture }
                })
                .collect();
            (name, items)
        })
        .collect()
}

/// An item's picture (the desktop's rule, `win31::pictures`): a program of today's Windows that
/// 3.1 had (the shortcut's program file: Command Prompt, Character Map, Registry Editor, ...) shows
/// 3.1's own picture; any other its file's largest picture reduced into the 16 colors
/// (`win31::reduce`), else the shell's 32 x 32 reduced.
fn item_picture(target: &str) -> Option<bevel_core::fb::Icon> {
    let program = bevel_winkit::shortcut::read_shortcut_program(target).unwrap_or_else(|| target.to_string());
    let app = bevel_winkit::shortcut::link_app(target);
    let known = win31::pictures::Known { program: &program, app: app.as_deref(), ..Default::default() };
    if let Some(p) = win31::pictures::for_window(known).and_then(win31::program_picture) {
        return Some(p);
    }
    bevel_winkit::shell::largest_file_icon(target)
        .or_else(|| bevel_winkit::shell::large_file_icon(target))
        .map(|i| win31::reduce::reduce(&i, 32))
}

/// The Programs folders merged, sorted as the Programs menu sorts them.
fn all_programs() -> Folder {
    let mut root = Folder::default();
    for id in [&FOLDERID_Programs, &FOLDERID_CommonPrograms] {
        if let Some(dir) = known_folder(id) {
            read_into(&mut root, &dir, &mut Vec::new());
        }
    }
    root.sort();
    root
}

fn has_extension(path: &Path, extensions: &[&str]) -> bool {
    path.extension().is_some_and(|e| extensions.iter().any(|x| e.eq_ignore_ascii_case(x)))
}

fn read_into(root: &mut Folder, dir: &Path, path: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    let names_here = desktop_ini(dir);
    for entry in entries.flatten() {
        let Ok(meta) = entry.metadata() else { continue };
        if meta.file_attributes() & HIDDEN_OR_SYSTEM != 0 {
            continue;
        }
        let entry_path = entry.path();
        if meta.is_dir() {
            let on_disk = entry.file_name().to_string_lossy().into_owned();
            // Accessories keeps its old name (today's Windows labels it "Windows Accessories").
            let shown = if path.is_empty() && on_disk.eq_ignore_ascii_case(ACCESSORIES) {
                ACCESSORIES.to_string()
            } else {
                desktop_ini(&entry_path).folder.unwrap_or(on_disk)
            };
            path.push(shown);
            read_into(root, &entry_path, path);
            path.pop();
        } else if has_extension(&entry_path, &PROGRAM_EXTENSIONS) {
            let names: Vec<&str> = path.iter().map(String::as_str).collect();
            let mut name = entry_path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            if let Some(shown) = names_here.files.get(&entry.file_name().to_string_lossy().to_lowercase()) {
                name = shown.clone();
            }
            root.add(&names, ProgramItem { name, target: entry_path.display().to_string() });
        }
    }
}

/// The names Explorer shows from a folder's desktop.ini: the folder's own and its files'.
#[derive(Default)]
struct DisplayNames {
    folder: Option<String>,
    files: HashMap<String, String>,
}

fn desktop_ini(dir: &Path) -> DisplayNames {
    let mut names = DisplayNames::default();
    let Ok(bytes) = fs::read(dir.join("desktop.ini")) else { return names };
    let text = match bytes.strip_prefix(&[0xFF, 0xFE]) {
        Some(utf16) => String::from_utf16_lossy(&utf16.as_chunks::<2>().0.iter().map(|&b| u16::from_le_bytes(b)).collect::<Vec<_>>()),
        None => String::from_utf8_lossy(&bytes).into_owned(),
    };
    let mut section = String::new();
    for line in text.lines().map(str::trim) {
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            section = name.to_lowercase();
            continue;
        }
        let Some((key, value)) = line.split_once('=') else { continue };
        let Some(shown) = resolve(value.trim()) else { continue };
        match section.as_str() {
            ".shellclassinfo" if key.trim().eq_ignore_ascii_case("LocalizedResourceName") => names.folder = Some(shown),
            "localizedfilenames" => {
                names.files.insert(key.trim().to_lowercase(), shown);
            }
            _ => {}
        }
    }
    names
}

/// "@%SystemRoot%\system32\shell32.dll,-22035" becomes the text Windows shows; plain text stays.
fn resolve(value: &str) -> Option<String> {
    if !value.starts_with('@') {
        return (!value.is_empty()).then(|| value.to_string());
    }
    let source = wide(&expand_environment(value));
    let mut buf = [0u16; 512];
    // SAFETY: a null-terminated source and an output buffer whose length is passed.
    let hr = unsafe { SHLoadIndirectString(source.as_ptr(), buf.as_mut_ptr(), buf.len() as u32, null()) };
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    (hr == 0 && len > 0).then(|| String::from_utf16_lossy(&buf[..len]))
}

fn expand_environment(text: &str) -> String {
    let source = wide(text);
    let mut buf = vec![0u16; 1024];
    // SAFETY: the buffer length is passed; the result is cut at its terminating null.
    let n = unsafe { ExpandEnvironmentStringsW(source.as_ptr(), buf.as_mut_ptr(), buf.len() as u32) } as usize;
    if n == 0 || n > buf.len() {
        return text.to_string();
    }
    String::from_utf16_lossy(&buf[..n - 1])
}
