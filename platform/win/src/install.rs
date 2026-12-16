//! Bevel95 Setup: Bevel95 is one file and sets itself up (the owner's idea: copy the exe to
//! another PC and start it; the user decides how). A copy that is neither the installed one nor
//! a portable one shows the Bevel95 Setup window (`bevel_core::setup`, on the control kit):
//! - on a PC where nothing is set up: install it (copy to %LOCALAPPDATA%\Bevel95 with its
//!   programs in programs\, the two desktop shortcuts that tools\install.ps1 makes on the
//!   owner's PC, the entry in Windows' list of installed apps; since 2026-12-04 the installed bar's
//!   welcome window asks the look and the rest at its first start). A portable copy is the portable
//!   zip, unzipped (since 2026-12-03 Setup no longer makes one); the one file started in a portable
//!   copy's folder changes nothing there and says how a portable copy is updated;
//! - where Bevel95 is installed: update the installed copy with this one, just run this one (a
//!   copy as built only: the one file's programs are only inside it), or remove Bevel95 (also
//!   from the installed copy itself: `bevel95 --setup`, and from Windows' list of installed
//!   apps: `bevel95 --uninstall`).
//!
//! A copy that is not the installed one and lacks any of its eleven programs (a download that
//! stopped early has lost the one file's end and with it the programs) says so and sets nothing
//! up (`refused`).
//!
//! What a copy brings (`Bundle`): the released one file carries all eleven programs
//! (`bevel_core::package`, made by tools\release.ps1), each checked against its fingerprint
//! before anything is written; a copy as built (the developer's) takes the companions it finds
//! beside it, as before. Every file is first written beside its place under a temporary name and
//! read back; only when all are written are they put in place, so a failed install leaves the
//! old copy as it was.
//!
//! Since 0.1.12 a release's installer is Inno Setup (tools\installer\bevel95.iss; decisions.md, "The
//! installer is Inno Setup"): Inno only unpacks, and runs `prepare_install` before it copies the files
//! and `finish_install` after. The one file's code below (`Bundle::packed`, `own_art`, `ask_plainly`,
//! `PORTABLE_COPY_HERE`) is kept for 0.1.11's and older one files and a copy as built (decisions.md
//! lists what no new release reaches now).
//!
//! An identical copy of the installed program just starts the installed one. A PC set up before
//! the window existed (settings.txt but no installed program) is not asked. `cargo selftest`
//! runs the built program with BEVEL95_NO_SETUP set; BEVEL95_SETUP_TEST is the test mode
//! (`autostart::test_key`).

use std::cell::Cell;
use std::ffi::c_void;
use std::fs;
use std::os::windows::ffi::OsStringExt;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::ptr::null_mut;

use bevel_core::about::{NAME, VERSION};
use bevel_core::package;
use bevel_core::scale::scale_for_dpi;
use bevel_core::setup::{Age, Finished, Part, Setup, SetupChoice, SetupKind, SetupWindow};
use bevel_core::theme::{Depth, Era};
use windows_sys::Win32::Security::Cryptography::CryptHashCertificate2;
use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
use windows_sys::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows_sys::Win32::UI::Shell::{FOLDERID_Desktop, ShellLink};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowW, IDYES, MB_ICONINFORMATION, MB_ICONWARNING, MB_OK, MB_YESNO, MESSAGEBOX_STYLE,
};
use windows_sys::core::{GUID, HRESULT, PCWSTR};

use crate::audio::{self, method, release};
use crate::autostart::{self, RegValue};
use crate::kit::{self, Hosted};
use crate::log::{installed_dir, log, path_kind};
use crate::start_menu::{self, known_folder};
use crate::util::wide;
use crate::bar;
use bevel_winkit::state_file;

/// IID_IShellLinkW (ShObjIdl.h).
const IID_SHELL_LINK: GUID = GUID::from_u128(0x000214F9_0000_0000_C000_000000000046);
/// Method slots after IUnknown's three. IShellLinkW: GetPath, GetIDList, SetIDList,
/// GetDescription, SetDescription (7), GetWorkingDirectory, SetWorkingDirectory (9),
/// GetArguments, SetArguments (11), ..., SetPath (20). Saved by `file_ops::save_shell_link_new`.
const SET_DESCRIPTION: usize = 7;
const SET_WORKING_DIRECTORY: usize = 9;
const SET_ARGUMENTS: usize = 11;
const SET_PATH: usize = 20;

type SetText = unsafe extern "system" fn(*mut c_void, PCWSTR) -> HRESULT;

/// The desktop shortcuts on a PC of Windows build `build`: name, arguments, description, the start
/// shortcut first (`bevel_core::own_shortcuts`, the one place of their names; the same as
/// tools\install.ps1's).
pub(crate) fn shortcuts_for(build: Option<u32>) -> [(String, &'static str, &'static str); 2] {
    use bevel_core::own_shortcuts as own;
    [
        (own::START_NAME.to_string(), own::START_ARGUMENTS, own::START_TEXT),
        (own::exit_name(build), own::EXIT_ARGUMENTS, own::EXIT_TEXT),
    ]
}

/// This PC's Windows build, as Windows itself says (RtlGetVersion: not shaped by the program's
/// manifest), for the exit shortcut's name.
pub(crate) fn windows_build() -> Option<u32> {
    bevel_winkit::start_facts::windows_version().map(|(_, _, build)| build)
}

/// What the shortcut file `link` is, when it points at the program `bar`: `Some(its arguments)`;
/// `None` when it cannot be read or points elsewhere. COM must be initialized on this thread.
pub(crate) fn link_to(link: &Path, bar: &Path) -> Option<String> {
    let bytes = fs::read(link).ok()?;
    let target = start_menu::local_path(&bytes)?;
    if !same_file(Path::new(&std::ffi::OsString::from_wide(&target)), bar) {
        return None;
    }
    bevel_winkit::shortcut::arguments(&link.to_string_lossy())
}

/// The program beside the bar `bar` that gives Windows' taskbar back without any other file of
/// Bevel95's (`own_shortcuts::RESTORE_PROGRAM`, 2026-12-06), whether it is there or not.
pub(crate) fn restore_program_of(bar: &Path) -> PathBuf {
    bar.with_file_name(bevel_core::own_shortcuts::RESTORE_PROGRAM)
}

/// What a shortcut of `arguments` made for the copy whose bar is `bar` points at: the exit shortcut
/// (`EXIT_ARGUMENTS`) at restore-taskbar.exe beside the bar with no arguments when it is there, else
/// (a copy without it) at the bar with `--restore`, as before; every other shortcut at the bar.
pub(crate) fn shortcut_for(bar: &Path, arguments: &'static str) -> (PathBuf, &'static str) {
    use bevel_core::own_shortcuts as own;
    let restore = restore_program_of(bar);
    if arguments == own::EXIT_ARGUMENTS && restore.is_file() { (restore, own::RESTORE_ARGUMENTS) } else { (bar.to_path_buf(), arguments) }
}

/// Whether the shortcut file `link` is Bevel95's exit shortcut of the program `bar`, in either form
/// (judged by what it does, never by its name): it points at restore-taskbar.exe beside `bar` with
/// no arguments (since 2026-12-06), or at `bar` itself with `--restore` (every earlier install).
pub(crate) fn is_exit_link(link: &Path, bar: &Path) -> bool {
    is_old_exit_link(link, bar) || link_to(link, &restore_program_of(bar)).is_some_and(|args| bevel_core::own_shortcuts::restores(&args))
}

/// Whether the shortcut file `link` is the exit shortcut's earlier form for `bar`: `bar --restore`.
pub(crate) fn is_old_exit_link(link: &Path, bar: &Path) -> bool {
    link_to(link, bar).is_some_and(|args| bevel_core::own_shortcuts::exits(&args))
}

/// What `fit_exit_link` did to an exit shortcut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Fitted {
    /// Nothing: it already fits the copy, or it is not this copy's exit shortcut.
    Left,
    /// Pointed at restore-taskbar.exe (it was `bevel95.exe --restore`, the program is there now).
    ToProgram,
    /// Pointed back at `bevel95.exe --restore` (it started restore-taskbar.exe, which is gone: an
    /// antivirus took it, or an older install never had it), so that it is never left dead.
    ToBar,
}

impl Fitted {
    /// The log's words for a change (Bevel95's own names only).
    pub(crate) fn words(self) -> &'static str {
        match self {
            Fitted::Left => "left as it was",
            Fitted::ToProgram => "the exit shortcut now starts restore-taskbar.exe",
            Fitted::ToBar => "restore-taskbar.exe is missing: the exit shortcut starts bevel95.exe --restore again",
        }
    }
}

/// Which way the exit shortcut of the copy whose bar is `bar` must go (the review of 2026-12-06,
/// finding 4): the earlier form to the program when the program is there; the new form back to the
/// bar when the program is gone and the bar is there; otherwise left.
pub(crate) fn exit_link_change(old_form: bool, new_form: bool, program_there: bool, bar_there: bool) -> Fitted {
    match (old_form, new_form, program_there, bar_there) {
        (true, _, true, _) => Fitted::ToProgram,
        (_, true, false, true) => Fitted::ToBar,
        _ => Fitted::Left,
    }
}

/// Makes Bevel95's exit shortcut `link` of the copy whose bar is `bar` fit what the copy holds
/// (`exit_link_change`; matched by its whole target and arguments, this copy only, never by its
/// name). It is rewritten from the shortcut itself, so the person's own hotkey, icon, window style,
/// comment and working folder stay (finding 9; an icon taken from the file it pointed at follows the
/// new target): written beside it under a new name, then put in its place (never a half-written link;
/// its name, and so its place on the classic desktop, kept).
pub(crate) fn fit_exit_link(link: &Path, bar: &Path) -> Result<Fitted, String> {
    use bevel_core::own_shortcuts as own;
    let restore = restore_program_of(bar);
    let new_form = link_to(link, &restore).is_some_and(|args| own::restores(&args));
    let change = exit_link_change(is_old_exit_link(link, bar), new_form, restore.is_file(), bar.is_file());
    let (from, target, arguments) = match change {
        Fitted::Left => return Ok(Fitted::Left),
        Fitted::ToProgram => (bar.to_path_buf(), restore, own::RESTORE_ARGUMENTS),
        Fitted::ToBar => (restore, bar.to_path_buf(), own::EXIT_ARGUMENTS),
    };
    let fresh = link.with_extension("lnk.new");
    let _ = fs::remove_file(&fresh);
    let put = repoint_link(link, &fresh, &from, &target, arguments).and_then(|()| fs::rename(&fresh, link).map_err(|e| e.to_string()));
    if put.is_err() {
        let _ = fs::remove_file(&fresh);
    }
    put.map(|()| change)
}

/// IShellLinkW's slots used by `repoint_link` (after IUnknown's three): GetIconLocation (16),
/// SetIconLocation (17).
const GET_ICON_LOCATION: usize = 16;
const SET_ICON_LOCATION: usize = 17;
/// IPersistFile::Load (after IUnknown's three: GetClassID, IsDirty, Load).
const PERSIST_LOAD: usize = 5;
/// IID_IPersistFile (ObjIdl.h).
const IID_PERSIST_FILE: GUID = GUID::from_u128(0x0000010B_0000_0000_C000_000000000046);

/// The shortcut `link` read whole, pointed at `target` with `arguments`, saved as the new file
/// `fresh`. An icon location naming `from` (the file it pointed at) is moved to `target`; every other
/// setting of the shortcut is kept as it is.
fn repoint_link(link: &Path, fresh: &Path, from: &Path, target: &Path, arguments: &str) -> Result<(), String> {
    type QueryInterface = unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT;
    type Load = unsafe extern "system" fn(*mut c_void, PCWSTR, u32) -> HRESULT;
    type GetIcon = unsafe extern "system" fn(*mut c_void, *mut u16, i32, *mut i32) -> HRESULT;
    type SetIcon = unsafe extern "system" fn(*mut c_void, PCWSTR, i32) -> HRESULT;
    use windows_sys::Win32::System::Com::STGM_READ;
    let mut shell_link: *mut c_void = null_mut();
    // SAFETY: CoCreateInstance with valid GUIDs and out-pointer; every method is called through
    // IShellLinkW's or IPersistFile's documented table with valid buffers, and both references are
    // released.
    unsafe {
        let hr = CoCreateInstance(&ShellLink, null_mut(), CLSCTX_INPROC_SERVER, &IID_SHELL_LINK, &mut shell_link);
        if hr < 0 || shell_link.is_null() {
            return Err(format!("CoCreateInstance(ShellLink) 0x{hr:08X}"));
        }
        let mut persist: *mut c_void = null_mut();
        let hr = method::<QueryInterface>(shell_link, 0)(shell_link, &IID_PERSIST_FILE, &mut persist);
        if hr < 0 || persist.is_null() {
            release(shell_link);
            return Err(format!("QueryInterface(IPersistFile) 0x{hr:08X}"));
        }
        let name = wide(&link.display().to_string());
        let hr = method::<Load>(persist, PERSIST_LOAD)(persist, name.as_ptr(), STGM_READ);
        release(persist);
        if hr < 0 {
            release(shell_link);
            return Err(format!("Load 0x{hr:08X}"));
        }
        let mut icon = [0u16; 1024];
        let mut index = 0;
        let icon_from_target = method::<GetIcon>(shell_link, GET_ICON_LOCATION)(shell_link, icon.as_mut_ptr(), icon.len() as i32, &mut index) >= 0 && {
            let len = icon.iter().position(|&c| c == 0).unwrap_or(icon.len());
            len > 0 && same_file(Path::new(&String::from_utf16_lossy(&icon[..len])), from)
        };
        let set = |slot: usize, text: &str| {
            let text = wide(text);
            method::<SetText>(shell_link, slot)(shell_link, text.as_ptr())
        };
        let mut result = Ok(());
        for (slot, text, what) in [(SET_PATH, target.display().to_string(), "SetPath"), (SET_ARGUMENTS, arguments.to_string(), "SetArguments")] {
            let hr = set(slot, &text);
            if hr < 0 {
                result = Err(format!("{what} 0x{hr:08X}"));
            }
        }
        if result.is_ok() && icon_from_target {
            let text = wide(&target.display().to_string());
            let hr = method::<SetIcon>(shell_link, SET_ICON_LOCATION)(shell_link, text.as_ptr(), index);
            if hr < 0 {
                result = Err(format!("SetIconLocation 0x{hr:08X}"));
            }
        }
        if result.is_ok() {
            result = crate::file_ops::save_shell_link_new(shell_link, fresh);
        }
        release(shell_link);
        result
    }
}

/// Takes away, from `desktop`, the exit shortcuts of earlier names (`own_shortcuts::
/// earlier_exit_names`, `suffix` added: a portable copy's "(portable)") that are Bevel95's for
/// `bar`, once the one of the current name is Bevel95's too: a person never ends up with both, nor
/// with none. A shortcut of an old name that is not Bevel95's (another target, other arguments) is
/// left alone. Returns how many went.
pub(crate) fn retire_old_exit_links(desktop: &Path, bar: &Path, build: Option<u32>, suffix: &str) -> usize {
    let current = desktop.join(format!("{}{suffix}.lnk", bevel_core::own_shortcuts::exit_name(build)));
    if !is_exit_link(&current, bar) {
        return 0;
    }
    let mut gone = 0;
    for name in bevel_core::own_shortcuts::earlier_exit_names(build) {
        let old = desktop.join(format!("{name}{suffix}.lnk"));
        if is_exit_link(&old, bar) {
            match fs::remove_file(&old) {
                Ok(()) => gone += 1,
                Err(e) => log(&format!("setup: an exit shortcut of an earlier name could not be taken away ({e})")),
            }
        }
    }
    gone
}

const LEGACY_FILES: &str = include_str!("../../../tools/legacy-files.txt");

/// The files Bevel95 and its programs write into the data folder, which Remove deletes (and
/// with them gone, the folder itself goes; files the owner put there stay, and so does it).
/// docs/files.md lists the same.
const DATA_FILES: [&str; 33] = [
    "settings.txt",
    // Program Manager's groups and window (the Windows 3.1 look, `bevel_core::progman::state`).
    "progman.txt",
    // Which notification icons show (GitHub issue 13, `bevel_core::tray_choice::FILE`).
    "notification-icons.txt",
    "desktop.txt",
    "background.txt",
    "folders.txt",
    "undo.txt",
    "task-order.txt",
    "seven-order.txt",
    "often.txt",
    "style-failed.txt",
    "quick-launch.txt",
    "quick-search.txt",
    "programs.txt",
    "programs.old.txt",
    "minefield.txt",
    "solitaire.txt",
    "hearts.txt",
    "calculator.txt",
    "paint.txt",
    "notepad.txt",
    "mail.txt",
    "explorer-web.txt",
    "favorites.txt",
    "history.txt",
    "update-check.txt",
    // A portable copy's record of its own desktop shortcuts (brief 128, `portable_links::RECORD`).
    "desktop-shortcuts.txt",
    "bevel95.log",
    "bevel95.old.log",
    "run-history.txt",
    "windows-taskbar-state.txt",
    "windows-taskbar-used.txt",
    // The per-user note that a start once found Windows' taskbar hiding itself with no record
    // (`explorer::SEEN_FILE`, 2026-12-06).
    "windows-taskbar-seen.txt",
];

/// The Bevel95 Setup window.
pub struct SetupHost {
    form: SetupWindow,
}

thread_local! {
    /// What OK chose, once the window is closed.
    static ANSWER: Cell<Option<SetupChoice>> = const { Cell::new(None) };
    /// The colors the window is drawn in (the installed copy's, or True Color).
    static DEPTH: Cell<Depth> = const { Cell::new(Depth::TrueColor) };
}

impl Hosted for SetupHost {
    type F = SetupWindow;
    fn form(&self) -> &SetupWindow {
        &self.form
    }
    fn form_mut(&mut self) -> &mut SetupWindow {
        &mut self.form
    }
    fn activate(part: Part) {
        match part {
            Part::Ok => {
                let done = Cell::new(false);
                kit::update::<SetupHost>(|h| done.set(h.form.setup.ok()));
                if done.get() {
                    let answer = kit::with::<SetupHost, _>(|h| h.form.setup.chosen());
                    ANSWER.with(|a| a.set(answer));
                    kit::close::<SetupHost>();
                }
            }
            // The closing page's "Support Bevel95...": the Patreon page in the person's own
            // browser, the window stays (brief 125).
            Part::Support => crate::about_window::open_page(bevel_core::about::Part::Support),
            _ => kit::close::<SetupHost>(),
        }
    }
}

/// Decides whether this copy needs setting up and does it. Returns true when the bar should
/// run from this copy; false when this process should end (the installed copy was started,
/// Bevel95 was removed, or the window was cancelled). `forced`: `--setup`.
pub fn setup(forced: bool) -> bool {
    if std::env::var_os("BEVEL95_NO_SETUP").is_some() {
        return true;
    }
    autostart::test_key(); // a bad test name stops here, before anything is written
    let Ok(exe) = std::env::current_exe() else { return true };
    let dir = installed_dir();
    let installed = dir.join("bevel95.exe");
    let here_installed = same_file(&exe, &installed);
    // Portable as this run decided at its start, once (`log::decide_at_start`: Bevel95's own
    // settings.txt beside it, or a start flagged by a portable copy's program). Another program's
    // settings.txt does not make it portable: Setup shows as on a first run, and its Portable
    // refuses. One that could not be opened ended the program before it got here (the fourth
    // safety review of 2026-11-18, C2: it ran the installed copy instead, or offered Update).
    let portable = !here_installed && matches!(bevel_winkit::log::home(), bevel_winkit::log::Home::Portable(_));
    // An installed bevel95.exe is an installed copy, with or without a settings.txt: since 0.1.12 the
    // bar's welcome writes it at its OK, and a copy whose welcome was never confirmed must not be
    // taken for a first run and installed over without the older/newer question (the review of
    // 2026-12-05, W9).
    let installed_set_up = installed.is_file();
    if here_installed && !forced {
        return true;
    }
    // The one file in a folder that holds a portable copy (earlier versions' Setup made such
    // folders; the owner, 2026-12-03: Setup no longer does): it changes nothing there and says how a
    // portable copy is updated. Only the one file that IS that copy's bar (renamed bevel95.exe by an
    // earlier Setup's Portable, with its programs beside it) still runs as that copy.
    if portable && is_one_file(&exe) && !one_file_is_the_portable_bar(&exe) {
        log("setup: the one file was started in a folder that holds a portable copy; said how to update it, nothing was changed");
        message(bevel_core::setup::PORTABLE_COPY_HERE, MB_OK | MB_ICONINFORMATION);
        return false;
    }
    // A portable copy, or a PC set up before this window existed, runs without Setup, but never
    // the one file without its programs beside it (an outside review of 2026-11-18: it ran as a
    // bar without them): Setup shows for it instead.
    let without_setup = runs_without_setup(&exe);
    if portable && !forced && without_setup {
        return true;
    }
    if !installed_set_up && dir.join("settings.txt").is_file() && !forced && without_setup {
        return true; // set up before this window existed, without installing
    }
    // What this copy brings, checked before anything is shown or written.
    let bundle = match Bundle::of(&exe, &dir) {
        Ok(bundle) => bundle,
        Err(e) => {
            log("setup: this copy's file is damaged; nothing was changed");
            message(&format!("This copy of {NAME} is damaged ({e}).\n\nDownload it again. Nothing was changed."), MB_OK | MB_ICONWARNING);
            return false;
        }
    };
    // The one file brings its own art file: without one beside it (a download folder), Setup's
    // windows draw with that one, so they look as the installed copy's look says (XP's frame).
    if !bevel_core::art_file::available()
        && let Some(art) = &bundle.art
    {
        let _ = bevel_core::art_file::install(Box::leak(art.clone().into_boxed_slice()));
    }
    let kind = if here_installed {
        SetupKind::Installed
    } else if installed_set_up {
        let old = fs::read(&installed).unwrap_or_default();
        // (An installed copy whose art file is missing or other is not the same: Setup offers to
        // update it, which repairs it.)
        let same_art = bundle.art.as_ref().is_some_and(|art| same_bytes_as(art, &dir.join(package::ART)));
        if !forced && bundle.bar == old && same_art && bundle.programs.iter().all(|p| same_bytes_as(&p.bytes, &dir.join("programs").join(p.file))) {
            // Started again while that very build runs: starting it would show nothing (a second
            // bar ends at once), so the person is told, in the installed copy's look.
            if running_bar_is(&installed) {
                log("setup: this copy is the installed one, and its bar is already running; said so");
                let settings = bevel_core::config::parse(&state_file::read(&dir.join("settings.txt")).text().unwrap_or_default()).0;
                SETUP_STYLE.with(|s| s.set(settings.bar_style));
                say_in_look(settings.era, settings.colors, &bevel_core::setup::already_running(bevel_core::about::VERSION));
                return false;
            }
            log("setup: this copy is the installed one; starting that");
            if start(&installed, &dir) {
                return false;
            }
            return not_started_here(&bundle, &format!("{NAME} could not start its installed copy in\n{}.\n\nNothing was changed.", dir.display()));
        }
        other_copy(&bundle, age_of(&bundle, &exe, &old, &installed))
    } else {
        SetupKind::FirstRun
    };
    // A copy without all its programs sets nothing up, asks nothing and does not run as a bar
    // (a lone copy of the installed bar has already started the installed one above).
    if refused(&bundle, kind) {
        if kind != SetupKind::FirstRun {
            log("setup: this copy is incomplete (programs missing); nothing was changed");
        }
        message(bevel_core::setup::INCOMPLETE, MB_OK | MB_ICONWARNING);
        return false;
    }
    // An installed copy's window is drawn in its look and colors.
    let settings = if kind == SetupKind::FirstRun {
        bevel_core::config::Config::default()
    } else {
        bevel_core::config::parse(&state_file::read(&dir.join("settings.txt")).text().unwrap_or_default()).0
    };
    SETUP_STYLE.with(|s| s.set(settings.bar_style));
    // A first run has no place yet: every log line meanwhile, also one the windows' own code writes
    // (a window coming forward only with the input joined, `util::take_focus`), is held back until a
    // choice gives it one; Cancel drops them, so nothing is left behind (not even the folder).
    let first_run = kind == SetupKind::FirstRun;
    if first_run {
        bevel_winkit::log::hold_lines();
    }
    let answer = match ask(kind, settings.era, settings.colors) {
        Ok(answer) => answer,
        Err(Unshown) => {
            // One line per fact: `CreateWindowExW`'s own failure is logged where it failed; what
            // was then done, below.
            // A copy as built runs from where it is, as before (`not_started_here`); only the one
            // file asks plainly, and never runs as a bar from where it is.
            if !bundle.packed {
                bevel_winkit::log::write_held();
                log("setup: this copy runs from where it is without Setup");
                return true;
            }
            match ask_plainly(kind, message) {
                Some(chosen) => Some(chosen),
                None => {
                    // A first run answered No: nothing is left behind, as by Cancel.
                    bevel_winkit::log::drop_held();
                    if !first_run {
                        log("setup: the one file does not run as a bar from where it is");
                    }
                    return false;
                }
            }
        }
    };
    // (A first run logs only once it has a place: nothing is left behind by Cancel.)
    let Some(choice) = answer else {
        bevel_winkit::log::drop_held();
        if kind != SetupKind::FirstRun {
            log("setup: cancelled");
        }
        return false;
    };
    // A choice was made: the lines held back go into the log of the place it makes (Install).
    bevel_winkit::log::write_held();
    if kind != SetupKind::FirstRun {
        log(&format!("setup: {choice:?} (from {kind:?})"));
    }
    // One install, update or removal at a time (`BUSY_MUTEX`; Remove takes it itself, or leaves it to
    // the uninstaller it starts).
    let _busy = if matches!(choice, SetupChoice::Install | SetupChoice::Update) {
        match take_busy() {
            Some(busy) => busy,
            None => {
                log("setup: another install or removal of Bevel95 is running; nothing was changed");
                message(BUSY, MB_OK | MB_ICONINFORMATION);
                return false;
            }
        }
    } else {
        None
    };
    match choice {
        SetupChoice::Install => install(&exe, &bundle, &dir),
        SetupChoice::Update => update(&bundle, &dir),
        // Offered only to a copy as built (`other_copy`); the one file never runs as a bar here.
        SetupChoice::RunThisCopy => !bundle.packed,
        SetupChoice::Remove => {
            remove(&dir, here_installed);
            false
        }
    }
}

/// Whether this copy may run as a bar without Setup (a portable copy, a PC set up before Setup
/// existed): not the one file without all its programs beside it (`programs\` or flat), which
/// would be a bar without its programs. A copy as built keeps today's way.
fn runs_without_setup(exe: &Path) -> bool {
    !is_one_file(exe) || programs_beside(exe)
}

/// Whether the one file `exe`, started in a portable copy's folder, is that copy's own bar: named
/// bevel95.exe (as an earlier Setup's Portable left it when the one file was so named), with all
/// its programs beside it. Any other one file there changes nothing (`PORTABLE_COPY_HERE`).
fn one_file_is_the_portable_bar(exe: &Path) -> bool {
    exe.file_name().is_some_and(|n| n.eq_ignore_ascii_case(package::BAR)) && programs_beside(exe)
}

/// Whether the file `exe` is the released one file (a package's trailer at its end; only the
/// last bytes are read).
pub(crate) fn is_one_file(exe: &Path) -> bool {
    use std::io::{Read, Seek, SeekFrom};
    let Ok(mut f) = fs::File::open(exe) else { return false };
    let mut tail = [0u8; package::TRAILER];
    f.seek(SeekFrom::End(-(package::TRAILER as i64))).is_ok() && f.read_exact(&mut tail).is_ok() && package::is_packed(&tail)
}

/// Whether all of Bevel95's programs are beside `exe` (as the running bar finds them).
fn programs_beside(exe: &Path) -> bool {
    exe.parent().is_some_and(|dir| start_menu::companions().all(|(_, file)| start_menu::companion_file(dir, file).is_some()))
}

/// The bar's art file at `path` could not be used (`problem`): when the running program is the one
/// file, the art file it carries is used instead if it fits (the review of 2026-12-03, finding 2:
/// a portable folder holding an older art file, or the one file renamed bevel95.exe whose art file
/// went missing, showed the message every time, telling the person to run this very file). Where
/// the file beside it is missing, cut short or damaged, the one file's own is written there too,
/// so the copy's other programs start again; one of another version is left as it is (the older
/// programs beside it may be the ones it fits), and so is anything that is not Bevel95's art file.
/// True: the bar has its pictures.
pub fn own_art(problem: &bevel_core::art_file::Problem, path: &Path) -> bool {
    let Ok(exe) = std::env::current_exe() else { return false };
    if !is_one_file(&exe) {
        return false;
    }
    let Ok(data) = fs::read(&exe) else { return false };
    let art = match carried_art(&data) {
        Ok(Some(bytes)) => bytes,
        Ok(None) => return false,
        Err(e) => {
            log(&format!("the one file's own {} cannot be used ({e})", package::ART));
            return false;
        }
    };
    drop(data);
    let art: &'static [u8] = Box::leak(art.into_boxed_slice());
    if bevel_core::art_file::install(art).is_err() {
        return false;
    }
    use bevel_core::art_file::Problem;
    let repair = matches!(problem, Problem::Missing | Problem::Cut | Problem::Damaged);
    log(&format!(
        "the art file beside this one file could not be used ({}); the one file's own is used{}",
        problem_words(problem),
        if repair { ", and written in its place" } else { " (the file beside it is left as it is)" }
    ));
    if repair {
        match stage(art, path) {
            Ok(Some(temp)) => {
                let staged = Staged { name: ART_NAME, shown: package::ART.to_string(), temp, target: path.to_path_buf() };
                match commit_art(&staged) {
                    Ok(()) => log(&format!("wrote the one file's own {} beside it", package::ART)),
                    Err(e) => log(&format!("could not write the one file's own {} beside it ({e})", package::ART)),
                }
            }
            Ok(None) => {}
            Err(e) => log(&format!("could not write the one file's own {} beside it ({e})", package::ART)),
        }
    }
    true
}

/// The art file the one file `data` carries, unpacked in memory when it is carried packed (only to
/// the length this program expects: `squeeze::art_of`); `Ok(None)`: no package, or none in it. An
/// error: the one file is damaged. Not yet checked as an art file (`art_file::install` does).
fn carried_art(data: &[u8]) -> Result<Option<Vec<u8>>, String> {
    let Some(files) = package::unpack(data)? else { return Ok(None) };
    let Some((entry, stored)) = files.iter().find(|(e, _)| e.name == package::ART) else { return Ok(None) };
    bevel_winkit::squeeze::art_of(entry, stored, bevel_core::art_file::EXPECTED.len).map(Some)
}

/// A few plain words for an art file's problem, for the log.
fn problem_words(problem: &bevel_core::art_file::Problem) -> &'static str {
    use bevel_core::art_file::Problem;
    match problem {
        Problem::Missing => "missing",
        Problem::Unreadable(_) => "could not be read",
        Problem::NotOurs => "not an art file of Bevel95's",
        Problem::Cut => "cut short",
        Problem::Damaged => "damaged",
        Problem::Format(_) | Problem::OtherVersion => "another version's",
    }
}

/// Setup could not do what it was asked and nothing was changed: a copy as built runs from where
/// it is, as before; the one file never does (its programs are only inside it: an outside
/// review of 2026-11-18 found it ran as a bar without them after a failed Install). It says
/// `said` and ends.
fn not_started_here(bundle: &Bundle, said: &str) -> bool {
    if !bundle.packed {
        return true;
    }
    log("setup: the one file does not run as a bar from where it is");
    message(said, MB_OK | MB_ICONWARNING);
    false
}

/// Another copy over an installed one. Only a copy as built (its programs beside it) offers
/// "Just run this copy": the one file's programs are only inside it.
fn other_copy(bundle: &Bundle, age: Age) -> SetupKind {
    SetupKind::OtherCopy { age, can_run: !bundle.packed }
}

/// This copy against the installed one: the same build when both carry the same build stamp
/// (Setup then shows only because the installed copy is not whole: a repair, the review of
/// 2026-12-03, finding 8), else newer or older (`is_newer`).
fn age_of(bundle: &Bundle, exe: &Path, installed_bytes: &[u8], installed: &Path) -> Age {
    match (package::find_stamp(&bundle.bar), package::find_stamp(installed_bytes)) {
        (Some(a), Some(b)) if a.time != 0 && a == b => Age::Same,
        _ if is_newer(bundle, exe, installed_bytes, installed) => Age::Newer,
        _ => Age::Older,
    }
}

/// Whether Setup refuses this copy: one that is not the installed copy and lacks any of its
/// programs sets nothing up (a download that stopped early installed the bar alone).
fn refused(bundle: &Bundle, kind: SetupKind) -> bool {
    kind != SetupKind::Installed && !bundle.complete()
}

/// `bevel95 --uninstall`: what the installed-apps entry of 0.1.10 to 0.1.13 ran, kept as a thin alias
/// (decisions.md, "Bevel95 Setup", "Inno Setup's uninstaller removes the files"): the installed
/// folder's uninstaller is started when it has one; otherwise Remove without one (`remove_here`).
pub fn uninstall() {
    autostart::test_key();
    let dir = installed_dir();
    let here_installed = std::env::current_exe().is_ok_and(|exe| same_file(&exe, &dir.join("bevel95.exe")));
    log("setup: Remove (from the list of installed apps)");
    remove(&dir, here_installed);
}

/// Inno Setup's uninstaller in the installed folder, made by the installer since the release after
/// 0.1.13 (with its data file `unins000.dat` beside it). A copy installed by 0.1.12 or 0.1.13 and never
/// updated since, by Bevel95's own Setup (0.1.11 and before), or by the developer's
/// tools\install.ps1 has none.
pub(crate) const UNINSTALLER: &str = "unins000.exe";
/// The uninstaller's own record of what it removes (Inno's).
const UNINSTALLER_DATA: &str = "unins000.dat";

/// The installed folder's uninstaller, when it is there with its data file (plain files, never a link
/// to another place).
fn uninstaller_in(dir: &Path) -> Option<PathBuf> {
    let plain_file = |p: &Path| fs::symlink_metadata(p).is_ok_and(|m| m.is_file() && m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0);
    let exe = dir.join(UNINSTALLER);
    (plain_dir(dir) && plain_file(&exe) && plain_file(&dir.join(UNINSTALLER_DATA))).then_some(exe)
}

/// The uninstaller's arguments when Bevel95 or the installed-apps entry starts it: `/SILENT` skips Inno's
/// own "Are you sure" (Bevel95's own question, No the default, comes instead) and shows Inno's progress;
/// Bevel95's questions are still asked (only `/VERYSILENT`, or `/SILENT` with `/SUPPRESSMSGBOXES`, makes
/// them silent: the script's `BevelSilent`, as for the installer). Windows' own Settings run this one.
const UNINSTALLER_ASKS: &str = "/SILENT";

/// The uninstaller's arguments in the entry's QuietUninstallString (back since 2026-12-09, once the
/// silent rules were settled: settings and data kept, nothing removed while a program of the copy is
/// open, Windows' taskbar and pointers given back first): no question and no message at all.
const UNINSTALLER_QUIET: &str = "/VERYSILENT /SUPPRESSMSGBOXES";

// `--prepare-uninstall`'s answers to the uninstaller (the review of 2026-12-06, S1 and S5): every
// answer but 0 is a number no other job of Bevel95's and no older bevel95.exe returns for this
// argument (an older one, which does not know `--prepare-uninstall`, answers 2 to an unknown argument,
// and a crash 101), and 0 counts only with the answer file's `prepared` line, which only this job
// writes. So nothing an older or foreign program does is ever taken for a deliberate answer.

/// Go on (Bevel95's data, shortcuts, Start with Windows are gone; the uninstaller deletes the program
/// files and the entry). The answer file holds the `prepared` line and the closing words.
pub const UNINSTALL_PREPARED: u32 = 0;
/// The person answered No (or Cancel): nothing was removed.
pub const UNINSTALL_CANCELLED: u32 = 21;
/// Something stopped the removal before anything was removed (said, unless silent).
pub const UNINSTALL_STOPPED: u32 = 22;
/// The folder the uninstaller named is not Bevel95's own plain folder, or this is not its program:
/// nothing was done.
pub const UNINSTALL_REFUSED: u32 = 23;
/// The job was not given its folder and answer file: nothing was done.
pub const UNINSTALL_NO_ARGUMENTS: u32 = 24;
/// The answer file could not be made new (it was there, or its folder could not be written): nothing
/// was done.
pub const UNINSTALL_NO_ANSWER_FILE: u32 = 25;
/// Go on, as `UNINSTALL_PREPARED`, but the closing words could not be written into the answer file
/// (the uninstaller says the plain words).
pub const UNINSTALL_PREPARED_UNSAID: u32 = 26;
/// The answer file's line that makes a 0 count (`UNINSTALL_PREPARED`).
const UNINSTALL_PREPARED_LINE: &str = "prepared";

/// What `--prepare-uninstall` tells the uninstaller for its end: `prepared` first (only this job writes
/// it), `done <line>` for what was done (the uninstaller adds its own words after it when a program file
/// could not be deleted), `say <line>` for the notes after it (what was kept), and `warn` when they tell
/// of a failure or something to do by hand.
fn uninstall_answer(head: &str, notes: &str, warn: bool) -> PrepareAnswer {
    let mut said = PrepareAnswer::default();
    said.lines.push(UNINSTALL_PREPARED_LINE.to_string());
    said.lines.extend(head.split('\n').map(|line| format!("done {line}")));
    // (The notes begin with a blank line; the uninstaller puts one between the two parts itself.)
    let notes = notes.trim_start_matches('\n');
    if !notes.is_empty() {
        said.say(notes);
    }
    if warn {
        said.lines.push("warn".to_string());
    }
    said
}

/// `bevel95.exe --prepare-uninstall <folder> <answer file> [--silent]`, run by Inno Setup's uninstaller
/// (its `CurUninstallStepChanged(usUninstall)`, after its own start and before it deletes anything) with
/// the installed bar: everything Remove does but deleting the program files (`remove_with`,
/// `ProgramFiles::ForTheUninstaller`). Its exit code decides whether the uninstaller goes on. On the
/// way it shows its own questions and messages; the closing words, which only make sense once the
/// uninstaller has deleted the program files, go into the answer file (`say` lines, UTF-8 with a
/// byte-order mark; a `warn` line when they tell of a failure) and the uninstaller shows them at its
/// end. Silent: nothing is asked or shown; an open program of the copy stops it (see `remove_with`).
pub fn prepare_uninstall(args: &[String]) -> u32 {
    autostart::test_key(); // a bad test name stops here, before anything is written
    let silent = args.iter().any(|a| a == "--silent");
    let plain: Vec<&String> = args.iter().skip(1).filter(|a| !a.starts_with("--")).collect();
    let (Some(target), Some(answer)) = (plain.first(), plain.get(1)) else { return UNINSTALL_NO_ARGUMENTS };
    let (target, answer, dir) = (Path::new(target.as_str()), Path::new(answer.as_str()), installed_dir());
    let installed = dir.join(package::BAR);
    if folder_refused(target, &dir) || !std::env::current_exe().is_ok_and(|exe| same_file(&exe, &installed)) {
        return UNINSTALL_REFUSED;
    }
    // Made new before anything is done; a file that is there is never written over.
    if fs::OpenOptions::new().write(true).create_new(true).open(answer).is_err() {
        return UNINSTALL_NO_ANSWER_FILE;
    }
    log(&format!("setup: Remove by the uninstaller (Inno Setup's), {NAME} {VERSION}{}", if silent { ", silent" } else { "" }));
    uninstall_code(remove_with(&mut OnThisPc, &dir, silent, ProgramFiles::ForTheUninstaller), |said| said.write(answer).is_ok())
}

/// `--prepare-uninstall`'s exit code for how the removal ended; `write` puts the answer file's lines in
/// place (true when written).
fn uninstall_code(removal: Removal, write: impl FnOnce(&PrepareAnswer) -> bool) -> u32 {
    match removal {
        Removal::Cancelled => UNINSTALL_CANCELLED,
        Removal::Stopped => UNINSTALL_STOPPED,
        // (No log from here: the log file is gone.)
        Removal::Done { head, notes, warn } => {
            if write(&uninstall_answer(&head, &notes, warn)) { UNINSTALL_PREPARED } else { UNINSTALL_PREPARED_UNSAID }
        }
    }
}

/// `--prepare-install`'s answers to the installer (decisions.md, "The installer is Inno Setup"):
/// go on (nothing of the copy's was running, or only its programs, now closed or left open).
pub const PREPARED: u32 = 0;
/// Go on; the installed bar was running and was closed (Windows' taskbar given back): the installer
/// starts it again should it not get as far as `--finish-install`.
pub const PREPARED_BAR_CLOSED: u32 = 10;
/// The person chose Cancel at the question about the open programs: nothing was changed.
pub const PREPARE_CANCELLED: u32 = 1;
/// The installer cannot go on (the answer file says why, in `say` lines). Also `--finish-install`'s
/// answer when a step failed (it said what).
pub const PREPARE_CANNOT: u32 = 2;
/// The folder the installer named is not Bevel95's own plain folder (`folder_refused`): nothing was
/// written anywhere, the answer file included; the installer says why in its own words.
pub const PREPARE_REFUSED: u32 = 3;
/// `--finish-install`'s answer when a step failed: it said what (unless silent), and running the
/// installer again repairs it. The step got as far as the bar and decided about it itself (started
/// it again when the install had closed it and its art file fits; never when it does not): the
/// installer starts no bar after it (the review of 2026-12-05, W8).
pub const FINISH_FAILED: u32 = 4;
/// `--finish-install`'s answer when it stopped before the bar (it said why, unless silent): the
/// installer asks the installed bar `--art-fits` and starts it again only when that says 0. Any other
/// code that is not 0 came from a program that did not carry the step out at all (an old bar the
/// installer could not replace answers 2) and is treated the same way.
pub const FINISH_NOT_DONE: u32 = 5;

/// What `--prepare-install` tells the installer besides its exit code, in the answer file the
/// installer names (UTF-8 with a byte-order mark, which Inno's LoadStringsFromFile reads as such):
/// `left <file>` for each of the copy's programs still open (the installer leaves its file as it
/// is: that program keeps its old version, as Setup's Update did), and `say <line>` for the words
/// the installer shows when it cannot go on.
#[derive(Default)]
struct PrepareAnswer {
    lines: Vec<String>,
}

impl PrepareAnswer {
    fn say(&mut self, text: &str) {
        self.lines.extend(text.split('\n').map(|line| format!("say {line}")));
    }

    fn left(&mut self, file: &str) {
        self.lines.push(format!("left {file}"));
    }

    fn write(&self, path: &Path) -> std::io::Result<()> {
        let mut text = String::from("\u{feff}");
        for line in &self.lines {
            text.push_str(line);
            text.push_str("\r\n");
        }
        fs::write(path, text)
    }
}

/// `bevel95.exe --prepare-install <folder> <answer file> [--silent]`, run by the installer (Inno
/// Setup) from its temporary folder, with the NEW bar, before it copies any file: what Setup's Update
/// did before it put the files in place. A first install: nothing (nothing is written, not even
/// the log). Over the installed copy: its open programs asked about and closed politely
/// (`setup_close`, in the copy's look; a silent install leaves them open), the running bar closed
/// the way the exit shortcut does (Windows' taskbar given back; one still finishing a file job is
/// waited for, never ended), and the art file renamed aside (programs left open keep drawing with
/// it). Returns `PREPARED`, `PREPARED_BAR_CLOSED`, `PREPARE_CANCELLED` or `PREPARE_CANNOT`; it
/// shows no message of its own: the installer shows the answer file's words.
pub fn prepare_install(args: &[String]) -> u32 {
    autostart::test_key(); // a bad test name stops here, before anything is written
    let silent = args.iter().any(|a| a == "--silent");
    let plain: Vec<&String> = args.iter().skip(1).filter(|a| !a.starts_with("--")).collect();
    let (Some(target), Some(answer)) = (plain.first(), plain.get(1)) else { return PREPARE_CANNOT };
    let answer = Path::new(answer.as_str());
    let (target, dir) = (Path::new(target.as_str()), installed_dir());
    // A folder that is not Bevel95's own is refused before anything is written anywhere, the answer
    // file included (the review of 2026-12-04, S3): the installer says why in its own words.
    if folder_refused(target, &dir) {
        return PREPARE_REFUSED;
    }
    // The answer file is made new, before anything is closed (else the installer would not know
    // which programs were left open); the installer deleted any old one, and a file that is there
    // is never written over (S3).
    if fs::OpenOptions::new().write(true).create_new(true).open(answer).is_err() {
        return PREPARE_CANNOT;
    }
    let mut said = PrepareAnswer::default();
    // Started as another user than the one signed in (another account's password at the elevation
    // prompt): refused, nothing changed (the review of 2026-12-05, W2). An elevated start of the
    // person signed in (User Account Control off, the built-in Administrator, "Run as administrator"
    // of their own account) installs as ever, for them.
    if another_user_than_the_shells() {
        // (No log: the log's folder would be the other user's.)
        said.say(ANOTHER_USER);
        if said.write(answer).is_err() {
            log("setup: the installer's answer file could not be written");
        }
        return PREPARE_CANNOT;
    }
    let code = prepare_in(target, &dir, silent, &mut said);
    if said.write(answer).is_err() {
        log("setup: the installer's answer file could not be written");
    }
    code
}

/// Whether the folder the installer named (`target`) is refused: it must be the installed folder
/// Bevel95 knows (`dir`), and that folder and its `programs` must be plain folders where they are
/// there, never a junction or link to another place (the review of 2026-12-04, S4: as Setup's own
/// `stage` refused a redirected folder; a junction to a portable copy's folder would have had its
/// programs replaced).
fn folder_refused(target: &Path, dir: &Path) -> bool {
    if !same_file(target, dir) {
        return true;
    }
    [dir.to_path_buf(), dir.join("programs")].iter().any(|d| fs::symlink_metadata(d).is_ok() && !plain_dir(d))
}

/// What the installer says when it runs as another user than the one signed in (W2).
pub const ANOTHER_USER: &str = "Bevel95 installs for the person who is signed in. Start the installer without 'Run as administrator' or another account's password.\n\nNothing was changed.";

/// Who owns the signed-in shell (the process of `GetShellWindow`'s window) compared with this process.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ShellUser {
    /// No shell window (a session without Explorer's desktop): nothing to compare.
    NoShell,
    /// The same user as this process (elevated or not).
    Same,
    /// Another user, or a shell whose owner this process may not even read (another account's
    /// processes are closed to a standard account).
    Other,
}

/// Whether the installer is refused for running as another user (`shell`, as found).
fn refused_for(shell: ShellUser) -> bool {
    shell == ShellUser::Other
}

/// The user SID of a process's token (`process`: a handle with query rights), as bytes.
///
/// # Safety
/// `process` must be a valid process handle.
pub(crate) unsafe fn user_sid_of(process: windows_sys::Win32::Foundation::HANDLE) -> Option<Vec<u8>> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::Security::{GetLengthSid, GetTokenInformation, IsValidSid, TOKEN_QUERY, TOKEN_USER, TokenUser};
    use windows_sys::Win32::System::Threading::OpenProcessToken;
    // SAFETY: the token is opened and closed here; the buffer is sized by the first call, aligned
    // for TOKEN_USER (u64 storage), and the SID read within GetLengthSid's length.
    unsafe {
        let mut token = null_mut();
        if OpenProcessToken(process, TOKEN_QUERY, &mut token) == 0 {
            return None;
        }
        let mut len = 0u32;
        GetTokenInformation(token, TokenUser, null_mut(), 0, &mut len);
        let mut buf = vec![0u64; (len as usize).div_ceil(8).max(1)];
        let ok = GetTokenInformation(token, TokenUser, buf.as_mut_ptr().cast(), len, &mut len) != 0;
        CloseHandle(token);
        if !ok || (len as usize) < size_of::<TOKEN_USER>() {
            return None;
        }
        let sid = (*buf.as_ptr().cast::<TOKEN_USER>()).User.Sid;
        if IsValidSid(sid) == 0 {
            return None;
        }
        Some(std::slice::from_raw_parts(sid.cast::<u8>(), GetLengthSid(sid) as usize).to_vec())
    }
}

/// Compares this process's user with the signed-in shell's (`GetShellWindow`'s process).
fn shell_user() -> ShellUser {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetShellWindow, GetWindowThreadProcessId};
    // SAFETY: plain queries; the shell's process handle is closed here.
    unsafe {
        let shell = GetShellWindow();
        if shell.is_null() {
            return ShellUser::NoShell;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(shell, &mut pid);
        if pid == 0 {
            return ShellUser::NoShell;
        }
        let Some(own) = user_sid_of(GetCurrentProcess()) else { return ShellUser::NoShell };
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return ShellUser::Other;
        }
        let theirs = user_sid_of(process);
        CloseHandle(process);
        match theirs {
            Some(sid) if sid == own => ShellUser::Same,
            _ => ShellUser::Other,
        }
    }
}

/// Whether this process runs as another user than the signed-in shell's (W2).
/// The test seam of the trials (Setup's test mode only): `BEVEL95_TEST_ANOTHER_USER` makes it so.
fn another_user_than_the_shells() -> bool {
    if autostart::test_key().is_some() && std::env::var_os("BEVEL95_TEST_ANOTHER_USER").is_some() {
        return true;
    }
    refused_for(shell_user())
}

/// How long a silent install gives a running restore-taskbar.exe of the copy to end by itself (its
/// own work is bounded at about 45 s; it usually takes a second or two).
const RESTORE_PROGRAM_WAIT: std::time::Duration = std::time::Duration::from_secs(15);

/// How long the installer and Remove wait, once the bar has ended, for its watcher (restore-taskbar.exe
/// --watch) to end: it ends within milliseconds of an ordinary end of its bar (2026-12-08). A watcher
/// still restoring (its bar ended without giving Windows' taskbar back, Explorer not there: up to
/// two minutes) is then left open.
const WATCHER_WAIT: std::time::Duration = std::time::Duration::from_secs(5);

/// Waits at most `limit` for the copy's running restore-taskbar.exe (the bar's watcher, or one the
/// person started) to end by itself. True when none runs any more.
fn wait_for_restore_program(dir: &Path, limit: std::time::Duration) -> bool {
    let started = std::time::Instant::now();
    let restore = |o: &crate::setup_close::Open| o.name == crate::setup_close::RESTORE_NAME;
    while crate::setup_close::open_programs(dir).iter().any(restore) {
        if started.elapsed() >= limit {
            log("setup: restore-taskbar.exe is still open; its file is left as it is");
            return false;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    if started.elapsed() >= std::time::Duration::from_millis(100) {
        log(&format!("setup: restore-taskbar.exe ended after {} ms", started.elapsed().as_millis()));
    }
    true
}

/// `prepare_install` for the folder the installer named (`target`), which must be the installed
/// folder Bevel95 knows (`dir`: `log::installed_dir`, %LOCALAPPDATA%\Bevel95); any other is refused.
fn prepare_in(target: &Path, dir: &Path, silent: bool, said: &mut PrepareAnswer) -> u32 {
    let dir = dir.to_path_buf();
    if folder_refused(target, &dir) {
        return PREPARE_REFUSED;
    }
    let installed = dir.join(package::BAR);
    if !installed.is_file() {
        // A first install: nothing runs and nothing is written (the folder may not exist yet). An
        // art file left without its bar is set aside like any (a program may map it).
        if dir.join(package::ART).is_file()
            && let Err(e) = OldArt::move_aside(&dir)
        {
            said.say(&format!("{NAME} could not set its pictures (bevel95.dat) aside in\n{}\n({e}).\n\nNothing was changed.", dir.display()));
            return PREPARE_CANNOT;
        }
        return PREPARED;
    }
    log(&format!("setup: the installer of {NAME} {VERSION} prepares to update the installed copy{}", if silent { " (silent)" } else { "" }));
    // The copy's open programs: asked about, closed as their own close boxes would, ended only after
    // a second question (`setup_close`). Cancel changes nothing. A silent install asks nothing and
    // leaves them open: their files are left as they are and they keep their old version.
    let closed = if silent {
        // (Bevel95's own programs' plain names; never the bar's watcher: `programs_to_ask`.)
        let names: Vec<&'static str> = crate::setup_close::programs_to_ask(&dir).iter().map(|o| o.name).collect();
        if !names.is_empty() {
            log(&format!("setup: a silent install leaves the copy's open programs as they are: {}", names.join(", ")));
        }
        false
    } else {
        match close_open_programs(&dir, bevel_core::setup_close::Job::Update) {
            crate::setup_close::Outcome::Cancelled => {
                said.say(concat!("The installation was cancelled. ", bevel_core::product_name!(), "'s open programs were left as they were.\n\nNothing was changed."));
                return PREPARE_CANCELLED;
            }
            crate::setup_close::Outcome::GoOn { closed } => closed,
        }
    };
    // The bar, as the exit shortcut closes it (Windows' taskbar given back), and every other copy of
    // the installed bevel95.exe waited for: an old bar finishing a file job is never ended.
    let was_running = close_running_bar(&installed);
    let still = wait_for_copies(&installed, std::process::id(), FINISH_WAIT);
    if !still.is_empty() {
        let words = still_running_message(&still, true);
        log(&format!(
            "setup: {} copy(ies) of bevel95.exe still run ({}); the installer does not go on",
            still.len(),
            if words == STILL_FINISHING_UPDATE { "the old bar is finishing a file job" } else { "not finishing a file job" }
        ));
        if was_running {
            start_bar(&installed, &dir);
        }
        said.say(&after_closing(words, closed));
        return PREPARE_CANNOT;
    }
    // The bar's watcher (restore-taskbar.exe --watch) sees its bar end the ordinary way and ends at
    // once; a restore-taskbar.exe the person started ends by itself within seconds unless its message
    // box is open (silent: given 15 s, as before). One still there after the wait is left open below,
    // its file kept, as any open program's: the installer never meets the file in use.
    wait_for_restore_program(&dir, if silent { RESTORE_PROGRAM_WAIT } else { WATCHER_WAIT });
    // The art file the installer replaces, renamed aside (never copied: programs map it), so a
    // program left open keeps its pictures, and finds them again by its own fingerprint.
    if let Err(e) = OldArt::move_aside(&dir) {
        log(&format!("setup: the art file could not be set aside ({e}); the installer does not go on"));
        if was_running {
            start_bar(&installed, &dir);
        }
        said.say(&after_closing(&format!("{NAME} could not set its pictures (bevel95.dat) aside in\n{}\n({e}).\n\nNothing was changed.", dir.display()), closed));
        return PREPARE_CANNOT;
    }
    // What is still open now keeps its file and its old version (restore-taskbar.exe too: the
    // installer never meets one of these files in use).
    let left: Vec<&'static str> = crate::setup_close::open_programs(&dir).iter().map(|o| o.name).collect();
    for (name, file) in crate::setup_close::programs_of_a_copy() {
        if left.contains(&name) {
            said.left(file);
        }
    }
    if !left.is_empty() {
        log(&format!("setup: left as they were (open): {}", left.join(", ")));
    }
    if was_running { PREPARED_BAR_CLOSED } else { PREPARED }
}

/// `bevel95.exe --finish-install first|update [--silent] [--bar-was-running]`, run by the installer
/// with the installed bar once every file is in place: the rest of what Setup's Install and Update
/// did. No question (since 2026-12-04 the bar's first start shows its welcome, whose OK writes the
/// person's choices; a new copy gets only the defaults with the welcome's line, `welcome::installed_file`;
/// a settings.txt already there is the person's and is never changed): an install
/// from before `programs\` loses its old game, the desktop shortcuts (an earlier exit shortcut's
/// name replaced), the installed-apps entry, the old art files taken away when no program was left
/// open, and the bar started again through Explorer when the install closed it (`--bar-was-running`)
/// and its art file fits (the review of 2026-12-04, S5). Otherwise the installer's Finished page
/// offers "Start Bevel95". 0, `FINISH_FAILED` when a step failed (said in a message unless silent;
/// running the installer again repairs it), or `FINISH_NOT_DONE` when it stopped before the bar.
pub fn finish_install(args: &[String]) -> u32 {
    autostart::test_key();
    let silent = args.iter().any(|a| a == "--silent");
    let restart = args.iter().any(|a| a == "--bar-was-running");
    let update = args.get(1).is_some_and(|a| a == "update");
    let tell = |text: &str| {
        if !silent {
            message(text, MB_OK | MB_ICONWARNING);
        }
    };
    let dir = installed_dir();
    let installed = dir.join(package::BAR);
    if !std::env::current_exe().is_ok_and(|exe| same_file(&exe, &installed)) {
        tell(&format!("This step of {NAME}'s installer belongs to the installed copy in\n{}\n\nNothing was changed.", dir.display()));
        return FINISH_NOT_DONE;
    }
    // The test seam of the trials (Setup's test mode only): this step fails as a broken one would,
    // so that the installer's handling of it can be tried (the review of 2026-12-04, M1).
    if autostart::test_key().is_some() && std::env::var_os("BEVEL95_TEST_FINISH_FAILS").is_some() {
        log("setup: the finish step fails on purpose (Setup's test mode, BEVEL95_TEST_FINISH_FAILS)");
        tell(&format!("{NAME}'s last installation step failed on purpose (a trial).\n\nRun this installer again to repair it."));
        return FINISH_NOT_DONE;
    }
    let mut ok = true;
    if fs::symlink_metadata(dir.join("settings.txt")).is_ok() {
        log("setup: settings.txt is there already; the installer keeps it as it is");
    } else {
        // A new installed copy gets the defaults with the line that asks for the welcome (as the
        // portable zip's file), which the welcome's OK takes away: so an older one file's Setup (0.1.11
        // counts a copy as set up only with a settings.txt) sees an installed copy and asks before it
        // changes it, instead of installing over it as on a first run (W9).
        let path = dir.join("settings.txt");
        match state_file::change_settings(&path, |_| bevel_core::welcome::installed_file()) {
            Ok(()) => log("setup: no settings.txt yet: the defaults written with the welcome's line; the bar's first start shows its welcome"),
            Err(e) => {
                if !state_file::already_logged(&e) {
                    log(&format!("setup: settings.txt could not be written ({e}); the bar's first start shows its welcome all the same"));
                }
            }
        }
    }
    // An install from before the programs had their own folder: its old game and files go (only
    // Bevel95's own, by their fingerprints), as Setup's placing did.
    let mut lines = Vec::new();
    let programs = dir.join("programs");
    if programs.join("minefield.exe").is_file() && programs.join("bevel-help.exe").is_file() && retire_flat_game(&dir, &mut lines) {
        clean_legacy_files(&dir, LEGACY_FILES, &mut lines);
    }
    lines.iter().for_each(|line| log(line));
    make_shortcuts(&installed, &dir);
    if !write_entry(&dir) {
        ok = false;
        tell(&format!(
            "{NAME} was installed, but its entry in Windows' list of installed apps could not be written (the reason is in the log:\n{}).\n\nRun this installer again to repair it.",
            log_place()
        ));
    }
    // The art file in place must be the one this bar was built for (the installer put both in
    // place; one it could not write leaves the bar without its pictures, said here).
    let art_fits = installed_art_fits(&dir.join(package::ART), |bytes| bevel_core::art_file::check(bytes).is_ok());
    if !art_fits {
        ok = false;
        log("setup: after the installer, bevel95.dat is not the one this bar was built for; the old art files are kept and the bar is not started");
        tell(&format!("{NAME}'s pictures (bevel95.dat) were not installed completely in\n{}\n\nRun this installer again to repair it.", dir.display()));
    }
    // Programs left open by the person, or whose file the installer could not replace, keep their
    // old version and their old art file (each finds it by its own fingerprint); when there is none,
    // every old art file goes.
    // (restore-taskbar.exe reads no art file: one left open keeps none.)
    let mut left: Vec<&'static str> =
        crate::setup_close::open_programs(&dir).iter().map(|o| o.name).filter(|&n| n != crate::setup_close::RESTORE_NAME).collect();
    for name in programs_of_another_art(&dir) {
        if !left.contains(&name) {
            left.push(name);
        }
    }
    if art_fits {
        settle_old_art(&dir, &left);
    }
    log(&format!("setup: {} {} by the installer", if update { "updated" } else { "installed" }, path_kind(&installed)));
    if !silent {
        tell_left(if update { "updated" } else { "installed" }, &left);
    }
    // The bar the install closed comes back (never one whose pictures do not fit: it would only show
    // its own message about them).
    // A bar that was asked to start but shows no window within 10 s is not started a second time
    // (by this step or by the installer: W8); the person is told how to start it, should it not come.
    if restart && art_fits {
        if !start_bar(&installed, &dir) {
            ok = false;
            tell(&format!("{NAME} was installed in\n{}\nbut could not be started.\n\nStart it with the {NAME} shortcut on your desktop.", dir.display()));
        } else if bar_showed() {
            log("setup: the bar was started again through Explorer");
        } else {
            ok = false;
            tell(&format!("{NAME} was installed in\n{}\nand asked to start, but its taskbar has not shown yet.\n\nIf it does not appear, start it with the {NAME} shortcut on your desktop.", dir.display()));
        }
    }
    if ok { 0 } else { FINISH_FAILED }
}

/// Whether the art file at `path`, read whole, is good by `check` (the normal reader: length,
/// layout and the contents' fingerprint, `art_file::check`), not only by its header's (an outside
/// review of 2026-12-12, finding 39: a cut or damaged body behind a good header passed, and the old
/// art files were cleared before any program found the damage). One that cannot be read is not.
fn installed_art_fits(path: &Path, check: impl Fn(&[u8]) -> bool) -> bool {
    fs::read(path).is_ok_and(|bytes| check(&bytes))
}

/// After the bar was asked to start (`start_bar`): whether a bar window shows within 10 s. What can
/// be checked from here is only that a window of the bar's class is there (the review of 2026-12-04,
/// S5: Explorer starting is not the bar starting); in Setup's test mode beside the person's own bar
/// that window may be theirs, so the trials cannot tell the two apart.
fn bar_showed() -> bool {
    let class = wide(bar::BAR_CLASS);
    for _ in 0..100 {
        // SAFETY: a plain query with a null-terminated class name.
        if !unsafe { FindWindowW(class.as_ptr(), std::ptr::null()) }.is_null() {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    log("setup: Explorer was asked to start the bar, but no bar window showed within 10 s");
    false
}

/// The copy's programs in `dir\programs` built for another art file than this bar (their file was
/// left as it was: open, or not replaced by the installer): by the text every program carries
/// (`art_file::expected_in`). A program built before the art file (0.1.10) needs none and is not
/// named.
fn programs_of_another_art(dir: &Path) -> Vec<&'static str> {
    start_menu::companions()
        .filter(|(_, file)| {
            fs::read(dir.join("programs").join(file))
                .ok()
                .and_then(|bytes| bevel_core::art_file::expected_in(&bytes))
                .is_some_and(|e| e.fingerprint != bevel_core::art_file::EXPECTED.fingerprint)
        })
        .map(|(name, _)| name)
        .collect()
}

/// Starts the installed bar through Explorer, so that it is an ordinary program of the person's and
/// not the installer's child (decisions.md, "One installed copy"). In Setup's test mode it is started
/// directly: Explorer would start it with the person's own %LOCALAPPDATA%, where the scratch copy
/// would count as another copy and offer Setup over the person's real installed one.
fn start_bar(installed: &Path, dir: &Path) -> bool {
    if autostart::test_key().is_some() {
        return start(installed, dir);
    }
    let system = PathBuf::from(bevel_winkit::shell::system_program("explorer.exe"));
    let explorer = system.parent().and_then(|s| s.parent()).map_or_else(|| PathBuf::from("C:\\Windows\\explorer.exe"), |w| w.join("explorer.exe"));
    match std::process::Command::new(&explorer).arg(installed).current_dir(dir).spawn() {
        Ok(_) => true,
        Err(e) => {
            log(&format!("setup: could not start {} through Explorer ({e})", path_kind(installed)));
            false
        }
    }
}

/// Whether this copy is newer than the installed one: by their build stamps (the commit's
/// time), else (a copy built before the stamp) by the files' dates as before.
fn is_newer(bundle: &Bundle, exe: &Path, installed_bytes: &[u8], installed: &Path) -> bool {
    match (package::find_stamp(&bundle.bar), package::find_stamp(installed_bytes)) {
        (Some(a), Some(b)) if a.time != 0 && b.time != 0 && a.time != b.time => a.time > b.time,
        _ => {
            let dir = installed.parent().expect("an installed program has a folder");
            modified(exe) > modified(installed)
                || bundle.programs.iter().any(|p| p.date > modified(&dir.join("programs").join(p.file)))
        }
    }
}

/// Bevel95 Setup's own window could not be shown (issue 6): the window could not be created
/// (`CreateWindowExW`'s error is in the log). Its look can always be made: the letters are
/// stored in the program (brief 89).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Unshown;

thread_local! {
    /// The bar style of the copy Setup runs over (its settings.txt): under XP's, Setup's windows
    /// get XP's frame around the 2000 look (XP folder windows).
    static SETUP_STYLE: Cell<bevel_core::theme::BarStyle> = const { Cell::new(bevel_core::theme::BarStyle::Classic) };
}

/// Setup's look: the copy's look, or under XP's style the 2000 look with XP's frame.
#[cfg_attr(test, allow(dead_code))]
fn setup_look(era: Era, depth: Depth, scale: bevel_core::scale::Scale) -> bevel_winkit::kit::Look {
    match SETUP_STYLE.with(Cell::get) {
        style @ (bevel_core::theme::BarStyle::Xp | bevel_core::theme::BarStyle::Vista | bevel_core::theme::BarStyle::Seven) => {
            bevel_winkit::look::for_look_in(Era::Win2000, Depth::TrueColor, scale, style)
        }
        _ => bevel_winkit::look::for_look(era, depth, scale),
    }
}

/// Before Update or Remove (`job`) of the installed copy in `dir`: its open programs closed, after
/// asking, in its look (`setup_close::close_programs`). `Cancelled`: the person chose Cancel.
fn close_open_programs(dir: &Path, job: bevel_core::setup_close::Job) -> crate::setup_close::Outcome {
    #[cfg(test)]
    CLOSE_ASKED.with(|c| c.set(c.get() + 1));
    let settings = bevel_core::config::parse(&state_file::read(&dir.join("settings.txt")).text().unwrap_or_default()).0;
    SETUP_STYLE.with(|s| s.set(settings.bar_style));
    // Under XP's style Setup's windows wear the 2000 look inside XP's frame (`setup_look`).
    let era = if settings.bar_style == bevel_core::theme::BarStyle::Xp { Era::Win2000 } else { settings.era };
    crate::setup_close::close_programs(dir, job, era, || {
        let (_, dpi) = bevel_winkit::look::main_screen();
        setup_look(era, settings.colors, bevel_core::scale::Scale::whole(scale_for_dpi(dpi)))
    })
}

/// Shows Bevel95 Setup and waits for it. `Err`: it could not be shown; `Ok(None)`: cancelled.
fn ask(kind: SetupKind, era: Era, depth: Depth) -> Result<Option<SetupChoice>, Unshown> {
    bevel_winkit::look::dpi_aware();
    let (screen, dpi) = bevel_winkit::look::main_screen();
    let look = setup_look(era, depth, bevel_core::scale::Scale::whole(scale_for_dpi(dpi)));
    DEPTH.with(|d| d.set(depth));
    let form = SetupWindow::new(Setup::in_look(kind, era), &look.regular);
    ANSWER.with(|a| a.set(None));
    kit::open_with(SetupHost { form }, look.theme, look.regular, look.bold, look.scale, |w, h| {
        (screen.left + (screen.right - screen.left - w) / 2, screen.top + (screen.bottom - screen.top - h) / 2)
    })
    .ok_or(Unshown)?;
    kit::run_until_closed::<SetupHost>();
    Ok(ANSWER.with(Cell::take))
}

/// The closing page after a finished Update (Setup's own, not the installer's), once the installed bar has started
/// (brief 125): Setup's own window once more, in the installed copy's look, saying what was done,
/// the support line and "Support Bevel95..." beside Close. No question, no extra window; nothing
/// shows at a later start. A window that cannot be shown is left out quietly (logged).
#[cfg(not(test))]
fn closing_page(finished: Finished, era: Era, depth: Depth) {
    // Setup's test mode leaves it out, so that the probe scripts waiting for Setup to end never
    // wait for a click (the review of brief 126, 3); its pixels are the golden pictures.
    if autostart::test_key().is_some() {
        log("setup: the closing page is left out in Setup's test mode");
        return;
    }
    bevel_winkit::look::dpi_aware();
    let (screen, dpi) = bevel_winkit::look::main_screen();
    let look = setup_look(era, depth, bevel_core::scale::Scale::whole(scale_for_dpi(dpi)));
    DEPTH.with(|d| d.set(depth));
    let form = SetupWindow::new(Setup::finished(finished, era), &look.regular);
    let opened = kit::open_with(SetupHost { form }, look.theme, look.regular, look.bold, look.scale, |w, h| {
        (screen.left + (screen.right - screen.left - w) / 2, screen.top + (screen.bottom - screen.top - h) / 2)
    });
    if opened.is_none() {
        log("setup: the closing page could not be shown");
        return;
    }
    kit::run_until_closed::<SetupHost>();
    ANSWER.with(Cell::take);
}

/// The tests show no window: the page that would show is kept (`CLOSING`).
#[cfg(test)]
fn closing_page(finished: Finished, _era: Era, _depth: Depth) {
    CLOSING.with(|c| c.set(Some(finished)));
}

#[cfg(test)]
thread_local! {
    static CLOSING: Cell<Option<Finished>> = const { Cell::new(None) };
}

/// Where this run's log is, as a person can find it (said in the messages of a Setup that could
/// not be shown).
fn log_place() -> String {
    bevel_winkit::log::data_dir().join("bevel95.log").display().to_string()
}

/// Setup's own window could not be shown: the reason is in the log, always (where the window
/// failed). Setup asks through Windows' own message windows instead (a first run: "Install?" with
/// the second page's defaults; another copy over an installed one: "Update?"). Every question is Yes or No with No as the default, and a No
/// or a closed box does nothing. `None`: nothing was chosen (or could be offered); else the choice
/// with the defaults.
fn ask_plainly(kind: SetupKind, ask: impl Fn(&str, MESSAGEBOX_STYLE) -> i32) -> Option<SetupChoice> {
    // No is the button Enter presses in every question here, and closing a box is a No: only a
    // Yes ever does something (the review before 0.1.5, B1).
    use windows_sys::Win32::UI::WindowsAndMessaging::{MB_DEFBUTTON2, MB_ICONQUESTION};
    log("setup: asked through Windows' own message windows instead of its own");
    let place = log_place();
    match kind {
        SetupKind::FirstRun => {
            let install = ask(
                &format!("{NAME} Setup's own window could not be shown (the reason is in the log:\n{place}).\n\nInstall {NAME} for you on this PC?\n\nYes: install it into your user folder and start it (it then asks how it should look).\nNo: nothing is installed."),
                MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2,
            );
            // (A portable copy is the portable zip since 2026-12-03: nothing else is offered.)
            (install == IDYES).then_some(SetupChoice::Install)
        }
        SetupKind::OtherCopy { age: Age::Newer, .. } => (ask(
            &format!("{NAME} Setup's own window could not be shown (the reason is in the log:\n{place}).\n\nUpdate the installed {NAME} with this copy?\n\nYes: update it and start it (its settings are kept).\nNo: nothing is changed."),
            MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2,
        ) == IDYES)
            .then_some(SetupChoice::Update),
        // The same build over an installed copy that is not whole: offered as the repair it is.
        SetupKind::OtherCopy { age: Age::Same, .. } => (ask(
            &format!("{NAME} Setup's own window could not be shown (the reason is in the log:\n{place}).\n\nRepair the installed {NAME} from this copy?\n\nYes: repair it and start it (its settings are kept).\nNo: nothing is changed."),
            MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2,
        ) == IDYES)
            .then_some(SetupChoice::Update),
        _ => {
            ask(&format!("{NAME} Setup could not be shown.\n\nNothing was changed. The reason is in the log:\n{place}"), MB_OK | MB_ICONWARNING);
            None
        }
    }
}

/// One of the companions this copy brings.
struct Program {
    /// Its name, for the log and the messages.
    name: &'static str,
    /// Its file name in programs\.
    file: &'static str,
    bytes: Vec<u8>,
    /// Its file's date (the one file's own for a packed program), for "newer" without stamps.
    date: std::time::SystemTime,
}

/// What this copy brings: the bar and its companions, with their bytes.
struct Bundle {
    bar: Vec<u8>,
    programs: Vec<Program>,
    /// The shared art file (`package::ART`), when this copy brings one that fits it.
    art: Option<Vec<u8>>,
    /// restore-taskbar.exe, when this copy as built has it beside its bar (the portable zip's copy
    /// does; the review of 2026-12-06, finding 3). The one file never carried it.
    restore: Option<Vec<u8>>,
    /// From the one file (each checked against its fingerprint) rather than files beside it.
    packed: bool,
}

/// The shared art file's name in Setup's messages and log.
const ART_NAME: &str = "Bevel95's pictures";

impl Bundle {
    /// The one file's programs, or for a copy as built the companions found beside it (`dir`:
    /// the installed folder, whose own old flat game is never taken as a companion). An error:
    /// the one file is damaged.
    fn of(exe: &Path, dir: &Path) -> Result<Bundle, String> {
        let data = fs::read(exe).map_err(|e| format!("it cannot be read: {e}"))?;
        let date = modified(exe);
        if let Some(files) = package::unpack(&data)? {
            let bar = files[0].1.to_vec();
            let programs = start_menu::companions()
                .filter_map(|(name, file)| {
                    let (_, bytes) = files.iter().find(|(e, _)| e.name == format!("programs/{file}"))?;
                    Some(Program { name, file, bytes: bytes.to_vec(), date })
                })
                .collect();
            // The art file it brings (carried packed since 2026-12-04: unpacked in memory, only to
            // the length this program expects) must be the one its programs were built for.
            let art = match files.iter().find(|(e, _)| e.name == package::ART) {
                Some((entry, stored)) => {
                    let bytes = bevel_winkit::squeeze::art_of(entry, stored, bevel_core::art_file::EXPECTED.len)?;
                    match bevel_core::art_file::check(&bytes) {
                        Ok(_) => Some(bytes),
                        Err(_) => return Err(format!("its {} does not fit its programs", package::ART)),
                    }
                }
                None => None,
            };
            return Ok(Bundle { bar, programs, art, restore: None, packed: true });
        }
        Ok(Bundle::beside(exe, dir, data))
    }

    /// Whether this copy brings all ten companions and its art file (from the one file, or
    /// beside a copy as built).
    fn complete(&self) -> bool {
        self.art.is_some() && start_menu::companions().all(|(_, file)| self.programs.iter().any(|p| p.file == file))
    }

    /// A copy as built: the bar's bytes and the companions found beside `exe`.
    fn beside(exe: &Path, dir: &Path, data: Vec<u8>) -> Bundle {
        let from = exe.parent().expect("the running executable has a parent");
        let programs = start_menu::companions()
            .filter_map(|(name, file)| {
                let source = start_menu::companion_file(from, file)?;
                // Setup in the installed folder may find just the old game after a bar-only
                // update. Leave it in place until a replacement is supplied.
                if same_file(&source, &dir.join(file)) {
                    return None;
                }
                Some(Program { name, file, bytes: fs::read(&source).ok()?, date: modified(&source) })
            })
            .collect();
        // The art file beside it, if it fits this bar (one that does not counts as none).
        let art = fs::read(from.join(package::ART)).ok().filter(|bytes| bevel_core::art_file::check(bytes).is_ok());
        // restore-taskbar.exe beside it (not the installed folder's own, when Setup runs there).
        let restore_file = from.join(bevel_core::own_shortcuts::RESTORE_PROGRAM);
        let restore = (!same_file(&restore_file, &dir.join(bevel_core::own_shortcuts::RESTORE_PROGRAM))).then(|| fs::read(&restore_file).ok()).flatten();
        Bundle { bar: data, programs, art, restore, packed: false }
    }
}

/// A file written beside its place under a temporary name, to be put in place (`commit`) or
/// thrown away (`discard`).
struct Staged {
    name: &'static str,
    /// `bevel95.exe` or `programs/<file>`, for the log.
    shown: String,
    temp: PathBuf,
    target: PathBuf,
}

impl Staged {
    /// Renames the written copy over the old file. A running program's file cannot be
    /// replaced: the error says so and the old file stays as it was.
    fn commit(&self) -> std::io::Result<()> {
        let result = fs::rename(&self.temp, &self.target);
        if result.is_err() {
            let _ = fs::remove_file(&self.temp);
        }
        result
    }

    fn discard(&self) {
        let _ = fs::remove_file(&self.temp);
    }
}

/// Renames `from` to `to` (replacing it), tried again for a moment while a program starting just
/// then opens the file (programs open it shared for renaming, so this is rare).
fn rename_tried(from: &Path, to: &Path) -> std::io::Result<()> {
    let mut result = Err(std::io::Error::other("not tried"));
    for _ in 0..10 {
        result = fs::rename(from, to);
        if result.is_ok() {
            return result;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    result
}

/// Puts the written art file `art` in place (`rename_tried`); on a failure the written copy goes.
fn commit_art(art: &Staged) -> std::io::Result<()> {
    let result = rename_tried(&art.temp, &art.target);
    if result.is_err() {
        art.discard();
    }
    result
}

/// The new art file `art` put in place in `dir` (decisions.md, "The shared art file"): the one
/// there renamed aside first (`OldArt::move_aside`: programs may have it mapped, so it is never
/// copied over), then the new one renamed in. Err: it could not be put in place; the art file as
/// it was is where it was, and the written copy is gone.
fn place_art(dir: &Path, art: &Staged) -> std::io::Result<OldArt> {
    let old = match OldArt::move_aside(dir) {
        Ok(old) => old,
        Err(e) => {
            art.discard();
            return Err(e);
        }
    };
    if let Err(e) = commit_art(art) {
        put_back_art(dir, &old);
        return Err(e);
    }
    Ok(old)
}

/// After a failed install or update whose art file was already put in place: the art file as it
/// was renamed back over the new one (which a program started in between may have mapped), or the
/// new one taken away when there was none, so the old bar still fits its pictures. True when that
/// worked; when not, the old bar still finds its pictures under their old name (`OldArt`).
fn put_back_art(dir: &Path, old: &OldArt) -> bool {
    let target = dir.join(package::ART);
    let result = match &old.aside {
        // A disk that cannot rename over a mapped file: the new one deleted first, then renamed.
        Some(aside) => rename_tried(aside, &target).or_else(|_| fs::remove_file(&target).and_then(|()| rename_tried(aside, &target))),
        None => fs::remove_file(&target),
    };
    match result {
        Ok(()) => true,
        Err(e) => {
            log(&format!("setup: the earlier {} could not be put back ({e})", package::ART));
            false
        }
    }
}

/// The art file an Install, Update or Portable replaces: renamed aside, never copied (programs map
/// it, and a mapped file cannot be overwritten, only renamed), to the old name with its own
/// fingerprint (`bevel_core::art_file::old_file_name`). A program left as it was because it was
/// open (the review of 2026-12-03, finding 1) still starts once closed: every program whose
/// `bevel95.dat` does not fit tries the old file with its own fingerprint before it says so
/// (`bevel_winkit::art_file::load_at_start`). One name per fingerprint, so a file kept for an even
/// older program left open is never replaced by another version's.
#[derive(Default)]
struct OldArt {
    /// Where the art file in place before went (None: there was none).
    aside: Option<PathBuf>,
}

impl OldArt {
    /// Renames `dir`'s art file aside. Err: it could not be (held by a program that does not share
    /// it for renaming); nothing was changed.
    fn move_aside(dir: &Path) -> std::io::Result<OldArt> {
        use bevel_core::art_file::{self as art, format};
        let dat = dir.join(package::ART);
        match fs::symlink_metadata(&dat) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(OldArt::default()),
            Err(e) => return Err(e),
            Ok(m) if !m.is_file() || m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 => {
                return Err(std::io::Error::other("the intended file is redirected or is a directory"));
            }
            Ok(_) => {}
        }
        let mut head = Vec::with_capacity(format::HEADER);
        if let Ok(file) = fs::File::open(&dat) {
            let _ = std::io::Read::read_to_end(&mut std::io::Read::take(file, format::HEADER as u64), &mut head);
        }
        let name = format::fingerprint_in(&head).map_or_else(|| art::OLD_FILE_OTHER.to_string(), art::old_file_name);
        let target = dir.join(&name);
        match rename_tried(&dat, &target) {
            Ok(()) => Ok(OldArt { aside: Some(target) }),
            // The same name kept already (the same pictures) and mapped on a disk that cannot
            // rename over a mapped file: a name of this run's own, read by no program.
            Err(e) if fs::symlink_metadata(&target).is_ok() => {
                let own = dir.join(format!("{}{}.dat", art::OLD_FILE_START, std::process::id()));
                rename_tried(&dat, &own).map(|()| OldArt { aside: Some(own) }).map_err(|_| e)
            }
            Err(e) => Err(e),
        }
    }
}

/// At the end of an Install, Update or Portable: when no program was left as it was (`left`), every
/// old art file is taken away (`old_art_files`); else they stay for those programs.
fn settle_old_art(dir: &Path, left: &[&str]) {
    if left.is_empty() {
        drop_old_art(dir, "no program was left as it was");
    } else {
        let kept = old_art_files(dir).len();
        if kept > 0 {
            log(&format!("setup: {kept} old art file(s) kept for the {} program(s) left as they were", left.len()));
        }
    }
}

/// Every art file an update kept in `dir` (`bevel_core::art_file::is_old_file_name`; never a
/// folder; a link itself, not its target).
fn old_art_files(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else { return Vec::new() };
    let mut found: Vec<PathBuf> = entries
        .flatten()
        .filter(|e| e.file_name().to_str().is_some_and(bevel_core::art_file::is_old_file_name))
        .map(|e| e.path())
        .filter(|p| fs::symlink_metadata(p).is_ok_and(|m| !m.is_dir()))
        .collect();
    found.sort();
    found
}

/// Takes every old art file away (`old_art_files`). One a program still maps is taken away too on
/// this PC's disks (Windows removes its name at once and its bytes once the program ends); where
/// Windows refuses, it stays for the next time.
fn drop_old_art(dir: &Path, why: &str) {
    for old in old_art_files(dir) {
        let name = old.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        match fs::remove_file(&old) {
            Ok(()) => log(&format!("setup: the old art file {name} taken away ({why})")),
            Err(e) => log(&format!("setup: the old art file {name} could not be taken away ({e})")),
        }
    }
}

/// Writes `bytes` beside `target` under a temporary name and reads them back. `None`: `target`
/// holds these bytes already.
fn stage(bytes: &[u8], target: &Path) -> std::io::Result<Option<PathBuf>> {
    let parent = target.parent().expect("an installed executable has a parent");
    fs::create_dir_all(parent)?;
    if !plain_dir(parent) {
        return Err(std::io::Error::other("the destination folder is redirected"));
    }
    if fs::symlink_metadata(target).is_ok_and(|m| !m.is_file() || m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0) {
        return Err(std::io::Error::other("the intended file is redirected or is a directory"));
    }
    if same_bytes_as(bytes, target) {
        return Ok(None);
    }
    // `<file>.<pid>.tmp` (the whole name kept: bevel95.exe and bevel95.dat are staged side by side).
    let file = target.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let temp = target.with_file_name(format!("{file}.{}.tmp", std::process::id()));
    let result = fs::File::create_new(&temp).and_then(|mut file| std::io::Write::write_all(&mut file, bytes)).and_then(|()| {
        if fs::read(&temp)? == bytes { Ok(()) } else { Err(std::io::Error::other("the written copy differs")) }
    });
    match result {
        Ok(()) => Ok(Some(temp)),
        Err(e) => {
            let _ = fs::remove_file(&temp);
            Err(e)
        }
    }
}

/// Writes every companion and the shared art file (and with `bar`, the bar as `dir\bevel95.exe`)
/// beside its place. On a failure nothing stays behind: the error names what could not be written.
fn stage_all(bundle: &Bundle, dir: &Path, bar: bool) -> Result<Vec<Staged>, String> {
    let mut staged: Vec<Staged> = Vec::new();
    let bar_file = bar.then(|| (NAME, package::BAR.to_string(), bundle.bar.as_slice(), dir.join(package::BAR)));
    let art = bundle.art.as_deref().map(|bytes| (ART_NAME, package::ART.to_string(), bytes, dir.join(package::ART)));
    let restore_file = bevel_core::own_shortcuts::RESTORE_PROGRAM;
    let restore = bundle.restore.as_deref().map(|bytes| (crate::setup_close::RESTORE_NAME, restore_file.to_string(), bytes, dir.join(restore_file)));
    let programs = bundle.programs.iter().map(|p| (p.name, format!("programs/{}", p.file), p.bytes.as_slice(), dir.join("programs").join(p.file)));
    // (restore-taskbar.exe is put in place with the companions, after the bar; one that runs is left.)
    for (name, shown, bytes, target) in bar_file.into_iter().chain(art).chain(restore).chain(programs) {
        match stage(bytes, &target) {
            Ok(Some(temp)) => staged.push(Staged { name, shown, temp, target }),
            Ok(None) => {}
            Err(e) => {
                staged.iter().for_each(Staged::discard);
                return Err(format!("{name} ({e})"));
            }
        }
    }
    Ok(staged)
}

/// What putting the companions in place did.
#[derive(Default)]
struct Placed {
    lines: Vec<String>,
    /// The programs that were running and were left as they were.
    left: Vec<&'static str>,
}

/// Puts the written companions in place; then an older install's flat game and files go.
fn place_programs(staged: &[Staged], dir: &Path) -> Placed {
    let mut placed = Placed::default();
    for s in staged {
        match s.commit() {
            Ok(()) => placed.lines.push(format!("setup: installed {} ({})", s.name, s.shown)),
            Err(e) => {
                placed.lines.push(format!("setup: could not update {} ({e}); close it and retry Setup", s.name));
                placed.left.push(s.name);
            }
        }
    }
    // Older packages may omit Solitaire. Only the game and viewer that replaced
    // the original flat Minesweeper install are needed to retire that install.
    let programs = dir.join("programs");
    if programs.join("minefield.exe").is_file() && programs.join("bevel-help.exe").is_file() && retire_flat_game(dir, &mut placed.lines) {
        clean_legacy_files(dir, LEGACY_FILES, &mut placed.lines);
    }
    placed
}

/// The companions of `exe` into `dir`'s programs\ (the developer's copy and the tests); returns
/// what to write to the log.
#[cfg(test)]
fn copy_programs(exe: &Path, dir: &Path) -> Vec<String> {
    // (A test may name a bar that is not there: only its folder counts then.)
    let bundle = Bundle::of(exe, dir).unwrap_or_else(|_| Bundle::beside(exe, dir, Vec::new()));
    match stage_all(&bundle, dir, false) {
        Ok(staged) => place_programs(&staged, dir).lines,
        Err(e) => vec![format!("setup: could not write {e}; nothing was changed")],
    }
}

/// Tells the person which programs were running and keep their old version.
fn tell_left(done: &str, left: &[&str]) {
    if !left.is_empty() {
        message(
            &format!(
                "{NAME} was {done}, except for these programs, which were open and were left as they were:\n\n{}\n\n\
                 They keep their old version, which still opens. Close them and run this Setup again to update them too.",
                left.join("\n")
            ),
            MB_OK | MB_ICONINFORMATION,
        );
    }
}

/// Install: this copy goes to `dir` with its programs, the desktop shortcuts that are missing and
/// the installed-apps entry; then the installed copy starts (and shows its welcome). True if this
/// copy should run instead (copying failed).
fn install(exe: &Path, bundle: &Bundle, dir: &Path) -> bool {
    let installed = dir.join(package::BAR);
    // A failed copy: a copy as built runs from where it is (its programs are beside it); the one
    // file says nothing was changed and does not run (an outside review of 2026-11-18).
    let failed = |e: &dyn std::fmt::Display| {
        let then = if bundle.packed { "Nothing was changed." } else { "It runs from where it is." };
        message(&format!("{NAME} could not copy itself to\n{}\n({e}).\n\n{then}", dir.display()), MB_OK | MB_ICONWARNING);
        !bundle.packed
    };
    let staged = match stage_all(bundle, dir, !same_file(exe, &installed)) {
        Ok(staged) => staged,
        Err(e) => {
            log(&format!("setup: could not copy to {} ({e}); nothing was changed", path_kind(dir)));
            return failed(&e);
        }
    };
    // The art file first, then the bar (the bar never stands beside pictures that do not fit it:
    // decisions.md, "The shared art file"), the companions last (`place_in_order`).
    let placed = match place_in_order(staged, dir, 1) {
        Ok(placed) => placed,
        Err(NotPlaced::Art(e)) => {
            log(&format!("setup: could not copy to {} ({e}); nothing was changed", path_kind(&dir.join(package::ART))));
            return failed(&e);
        }
        Err(NotPlaced::Bar(e)) => {
            log(&format!("setup: could not copy to {} ({e}); nothing was changed", path_kind(&installed)));
            return failed(&e);
        }
    };
    // No settings.txt is written (since 2026-12-04): the installed bar's first start shows its
    // welcome, which writes it at its OK (`welcome_window`).
    let from = if bundle.packed { "from the one file, fingerprints checked" } else { "from the files beside it" };
    log(&format!("setup: installed as {} ({from}); the welcome asks the rest at the bar's first start", path_kind(&installed)));
    placed.lines.iter().for_each(|line| log(line));
    make_shortcuts(&installed, dir);
    write_entry(dir);
    tell_left("installed", &placed.left);
    if start(&installed, dir) {
        return false;
    }
    not_started_here(bundle, &format!("{NAME} was installed in\n{}\nbut could not be started.\n\nStart it with the {NAME} shortcut on your desktop.", dir.display()))
}

/// Why the written files could not be put in place (`place_in_order`): the copy is as it was.
#[derive(Debug)]
enum NotPlaced {
    /// The art file could not be put in place: nothing else was.
    Art(std::io::Error),
    /// The bar could not be replaced (it runs): the art file as it was came back, and no companion
    /// changed.
    Bar(std::io::Error),
}

/// The written files put in place in `dir` in the order Install and Update keep (decisions.md,
/// "The shared art file"; the review of 2026-12-03, finding 3): the art file first (the one it
/// replaces renamed aside, `place_art`), the bar right after (tried `tries` times, 300 ms apart: an
/// old bar may still be ending), the companions last; then the old art files are settled
/// (`settle_old_art`). When the art file cannot be put in place nothing else is; when the bar
/// cannot be replaced, the art file as it was comes back and the companions are left as they
/// were: the old bar still fits its pictures (and finds them under their old name should the
/// put-back fail). A companion that runs is left as it was (`Placed::left`).
fn place_in_order(staged: Vec<Staged>, dir: &Path, tries: usize) -> Result<Placed, NotPlaced> {
    let (bar, rest): (Vec<Staged>, Vec<Staged>) = staged.into_iter().partition(|s| s.shown == package::BAR);
    let (art, programs): (Vec<Staged>, Vec<Staged>) = rest.into_iter().partition(|s| s.shown == package::ART);
    let mut old_art = OldArt::default();
    if let Some(a) = art.first() {
        match place_art(dir, a) {
            Ok(old) => old_art = old,
            Err(e) => {
                bar.iter().chain(&programs).for_each(Staged::discard);
                return Err(NotPlaced::Art(e));
            }
        }
    }
    if let Some(b) = bar.first() {
        let mut result = Err(std::io::Error::other("not tried"));
        for i in 0..tries.max(1) {
            if i > 0 {
                std::thread::sleep(std::time::Duration::from_millis(300)); // the old one may still be ending
            }
            result = fs::rename(&b.temp, &b.target);
            if result.is_ok() {
                break;
            }
        }
        if let Err(e) = result {
            b.discard();
            programs.iter().for_each(Staged::discard);
            if !art.is_empty() {
                put_back_art(dir, &old_art);
            }
            return Err(NotPlaced::Bar(e));
        }
    }
    let mut placed = place_programs(&programs, dir);
    if !art.is_empty() {
        placed.lines.insert(0, format!("setup: installed {ART_NAME} ({})", package::ART));
    }
    // (restore-taskbar.exe reads no art file: left open, it keeps none.)
    let reads_art: Vec<&str> = placed.left.iter().copied().filter(|&n| n != crate::setup_close::RESTORE_NAME).collect();
    settle_old_art(dir, &reads_art);
    Ok(placed)
}

/// Update: everything is written beside its place first; then the running bar (if any)
/// closes, the files are put in place, and the installed copy starts. A companion that is
/// running keeps its old version, and Setup says so.
fn update(bundle: &Bundle, dir: &Path) -> bool {
    let installed = dir.join(package::BAR);
    // Everything is written beside its place FIRST: that needs no program closed, and when it fails
    // no program was closed for an update that cannot happen (the review of 2026-12-03, finding 1).
    let staged = match stage_all(bundle, dir, true) {
        Ok(staged) => staged,
        Err(e) => {
            log(&format!("setup: could not write the new files ({e}); nothing was changed"));
            message(&format!("{NAME} could not write the new version into\n{}\n({e}).\n\nNothing was changed.", dir.display()), MB_OK | MB_ICONWARNING);
            return false;
        }
    };
    // Then the copy's open programs (Paint, Notepad, ...): asked about, closed as their own close
    // boxes would, and ended only after a second question (`setup_close`). Cancel changes nothing
    // (the written files go); one still open afterwards keeps its old version, as before. A failure
    // after this point says that the programs were closed (`after_closing`).
    let closed = match close_open_programs(dir, bevel_core::setup_close::Job::Update) {
        crate::setup_close::Outcome::Cancelled => {
            staged.iter().for_each(Staged::discard);
            return false;
        }
        crate::setup_close::Outcome::GoOn { closed } => closed,
    };
    let was_running = close_running_bar(&installed);
    // An old bar whose windows are gone but which is still finishing a copy or move of the
    // owner's files (decisions.md, "File jobs outlive their window") cannot be replaced, and is
    // never ended by force: nothing is changed, and Setup says so. Its place is free, so the bar
    // that was running (the old version) is started again meanwhile.
    let still = wait_for_copies(&installed, std::process::id(), FINISH_WAIT);
    if !still.is_empty() {
        staged.iter().for_each(Staged::discard);
        let said = still_running_message(&still, true);
        log(&format!(
            "setup: {} copy(ies) of bevel95.exe still run ({}); nothing was changed",
            still.len(),
            if said == STILL_FINISHING_UPDATE { "the old bar is finishing a file job" } else { "not finishing a file job" }
        ));
        if was_running {
            start(&installed, dir);
        }
        message(&after_closing(said, closed), MB_OK | MB_ICONINFORMATION);
        return false;
    }
    // The closed bar's watcher ends at once; one still there is left with its file (2026-12-08).
    wait_for_restore_program(dir, WATCHER_WAIT);
    // The art file first, the bar right after, the companions last (decisions.md, "The shared art
    // file"): no bar runs now (it was closed and waited for), and a program that starts in the
    // milliseconds between finds a file that does not fit it and says so (or its own under the old
    // name); a running game mapped its file when it started and keeps reading its own old bytes.
    // If the bar cannot be replaced, the old art file is put back, so the old bar still fits its
    // pictures. The one replaced is renamed aside first, for a companion left open (`place_in_order`).
    let placed = match place_in_order(staged, dir, 10) {
        Ok(placed) => placed,
        Err(not) => {
            let (what, e) = match &not {
                NotPlaced::Art(e) => (dir.join(package::ART), e),
                NotPlaced::Bar(e) => (installed.clone(), e),
            };
            log(&format!("setup: could not replace {} ({e}); nothing was changed", path_kind(&what)));
            if was_running {
                start(&installed, dir);
            }
            message(&after_closing(&format!("{NAME} could not replace\n{}\n({e}).\n\nNothing was changed.", what.display()), closed), MB_OK | MB_ICONWARNING);
            return false;
        }
    };
    placed.lines.iter().for_each(|line| log(line));
    make_shortcuts(&installed, dir);
    write_entry(dir);
    log(&format!(
        "setup: updated {} ({})",
        path_kind(&installed),
        if bundle.packed { "from the one file, fingerprints checked" } else { "from the files beside it" }
    ));
    tell_left("updated", &placed.left);
    if start(&installed, dir) {
        let settings = bevel_core::config::parse(&state_file::read(&dir.join("settings.txt")).text().unwrap_or_default()).0;
        closing_page(Finished::Updated, settings.era, settings.colors);
        return false;
    }
    not_started_here(bundle, &format!("{NAME} was updated in\n{}\nbut could not be started.\n\nStart it with the {NAME} shortcut on your desktop.", dir.display()))
}

/// The installed-apps entry's Publisher: the project's public name, the one on its releases (and the
/// installer's `AppPublisher`). An update rewrites it over an older entry's.
pub const PUBLISHER: &str = "madkmedia";

/// The installed-apps entry's key (under HKEY_CURRENT_USER).
fn entry_key() -> String {
    autostart::base_key() + "\\Uninstall\\Bevel95"
}

/// What the installed-apps entry holds for an installed copy in `dir`.
fn entry_values(dir: &Path, size_kb: u32) -> Vec<(&'static str, RegValue)> {
    let exe = dir.join(package::BAR);
    [
        ("DisplayName", RegValue::Text(NAME.to_string())),
        ("DisplayVersion", RegValue::Text(VERSION.to_string())),
        ("Publisher", RegValue::Text(PUBLISHER.to_string())),
        ("DisplayIcon", RegValue::Text(format!("{},0", exe.display()))),
        ("InstallLocation", RegValue::Text(dir.display().to_string())),
    ]
    .into_iter()
    .chain(uninstall_strings(dir, uninstaller_in(dir).is_some()))
    .chain([
        ("NoModify", RegValue::Number(1)),
        ("NoRepair", RegValue::Number(1)),
        ("EstimatedSize", RegValue::Number(size_kb)),
    ])
    .collect()
}

/// The entry's Uninstall commands for the copy in `dir`: Inno Setup's uninstaller when the copy has one
/// (`with_uninstaller`; the installer made it), `UninstallString` asking Bevel95's question
/// (`UNINSTALLER_ASKS`) and `QuietUninstallString` without any (`UNINSTALLER_QUIET`: tools that remove
/// programs without questions, such as Windows' package manager, run that one, and without it they run
/// the asking one). A silent removal keeps the person's settings and data, removes nothing while one of
/// the copy's programs is open (exit code 1), and gives Windows' taskbar and pointers back first
/// (`remove_with`; 2026-12-09). Else the old `"bevel95.exe" --uninstall`, Remove without an
/// uninstaller (`remove_here`), and no quiet command.
fn uninstall_strings(dir: &Path, with_uninstaller: bool) -> Vec<(&'static str, RegValue)> {
    if with_uninstaller {
        let uninstaller = dir.join(UNINSTALLER);
        vec![
            ("UninstallString", RegValue::Text(format!("\"{}\" {UNINSTALLER_ASKS}", uninstaller.display()))),
            ("QuietUninstallString", RegValue::Text(format!("\"{}\" {UNINSTALLER_QUIET}", uninstaller.display()))),
        ]
    } else {
        vec![("UninstallString", RegValue::Text(format!("\"{}\" --uninstall", dir.join(package::BAR).display())))]
    }
}

/// The installed programs' size in KB (Windows shows it in its list).
fn installed_size_kb(dir: &Path) -> u32 {
    let size = |p: PathBuf| fs::metadata(p).map(|m| m.len()).unwrap_or(0);
    let bytes = size(dir.join(package::BAR))
        + size(dir.join(package::ART))
        + start_menu::companions().map(|(_, file)| size(dir.join("programs").join(file))).sum::<u64>();
    bytes.div_ceil(1024).min(u64::from(u32::MAX)) as u32
}

/// Writes (or refreshes) the entry in Windows' list of installed apps for the copy in `dir`. True
/// when it was written.
fn write_entry(dir: &Path) -> bool {
    let values = entry_values(dir, installed_size_kb(dir));
    // A copy without the uninstaller has no quiet command: one an earlier entry held is taken away
    // (it would name an uninstaller that is not there). With it, the value is written below.
    if !values.iter().any(|(n, _)| *n == "QuietUninstallString")
        && let Err(e) = autostart::delete_value(&entry_key(), "QuietUninstallString")
    {
        log(&format!("setup: the installed-apps entry's QuietUninstallString could not be removed: {e}"));
    }
    match autostart::write_values(&entry_key(), &values) {
        Ok(()) => {
            log(&format!("setup: the installed-apps entry was written (version {VERSION})"));
            true
        }
        Err(e) => {
            log(&format!("setup: the installed-apps entry could not be written: {e}"));
            false
        }
    }
}

/// Takes the installed-apps entry away, if it is the one of the copy in `dir`.
fn remove_entry(dir: &Path) {
    let key = entry_key();
    let Some(location) = autostart::read_text(&key, "InstallLocation") else { return };
    if !same_file(Path::new(&location), dir) {
        log("setup: the installed-apps entry names another folder; it was left");
        return;
    }
    match autostart::delete_key(&key) {
        Ok(()) => log("setup: the installed-apps entry was removed"),
        Err(e) => log(&format!("setup: the installed-apps entry could not be removed: {e}")),
    }
}

/// Where the desktop shortcuts go: the desktop, or in the test mode a Desktop folder beside the
/// installed folder.
pub(crate) fn desktop_dir() -> Option<PathBuf> {
    if autostart::test_key().is_some() {
        let dir = installed_dir().parent()?.join("Desktop");
        fs::create_dir_all(&dir).ok()?;
        return Some(dir);
    }
    known_folder(&FOLDERID_Desktop)
}

fn plain_dir(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.is_dir() && m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0)
}

/// Only the earlier Bevel95 game should be retired, even if someone has another
/// program with this name. These identifiers are present across its old builds.
fn is_flat_game(path: &Path) -> bool {
    let Ok(metadata) = fs::symlink_metadata(path) else { return false };
    if !metadata.is_file() || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 || metadata.len() > 32 * 1024 * 1024 {
        return false;
    }
    let Ok(data) = fs::read(path) else { return false };
    data.starts_with(b"MZ") && ["BEVEL95_MINEFIELD_SEED", "Bevel95Window", "minefield.txt"].iter()
        .all(|id| data.windows(id.len()).any(|w| w == id.as_bytes()))
}

fn retire_flat_game(dir: &Path, lines: &mut Vec<String>) -> bool {
    let file = dir.join("minefield.exe");
    if !plain_dir(dir) { return false; }
    if file.is_file() && let Err(e) = fs::File::open(&file) {
        lines.push(format!("setup: could not check the old game ({e}); its files were kept"));
        return false;
    }
    if is_flat_game(&file) && let Err(e) = fs::remove_file(file) {
        lines.push(format!("setup: old game still in use ({e}); close it and retry Setup"));
        return false;
    }
    true
}

/// Remove just the copies installed by earlier builds, even when Setup is running
/// on another computer with no reference cache. Other files in these folders stay.
fn clean_legacy_files(dir: &Path, manifest: &str, lines: &mut Vec<String>) {
    if !plain_dir(dir) {
        return;
    }
    for entry in manifest.lines() {
        let mut fields = entry.split_ascii_whitespace();
        let name = fields.next().unwrap();
        let expected_len: u64 = fields.next().unwrap().parse().unwrap();
        let expected_hash = fields.next().unwrap();
        let file = dir.join(name);
        let parent = file.parent().unwrap();
        if !parent.ancestors().take_while(|p| *p != dir).all(plain_dir) {
            continue;
        }
        let Ok(m) = fs::symlink_metadata(&file) else { continue };
        if !m.is_file() || m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 || m.len() != expected_len {
            continue;
        }
        let result = (|| -> std::io::Result<()> {
            let mut data = fs::read(&file)?;
            if data.len() as u64 != expected_len {
                return Ok(());
            }
            if name.ends_with(".chw") {
                // HTML Help stamps these two fields when generating the Win98 keyword index.
                data[16..20].fill(0);
                data[358..366].fill(0);
            }
            let mut hash = [0u8; 32];
            let mut size = hash.len() as u32;
            // SAFETY: data and hash cover their stated lengths. SHA256 is NUL-terminated.
            let ok = unsafe {
                CryptHashCertificate2(windows_sys::w!("SHA256"), 0, std::ptr::null(), data.as_ptr(), data.len() as u32,
                    hash.as_mut_ptr(), &mut size)
            };
            if ok == 0 {
                return Err(std::io::Error::last_os_error());
            }
            if hash.iter().map(|b| format!("{b:02X}")).collect::<String>() == expected_hash {
                fs::remove_file(&file)?;
                for folder in parent.ancestors().take_while(|p| *p != dir) {
                    let _ = fs::remove_dir(folder); // succeeds only if now empty
                }
            }
            Ok(())
        })();
        if let Err(e) = result {
            lines.push(format!("setup: could not clean old file {name} ({e})"));
        }
    }
}

/// Opening these files for write fails if a running game or viewer is using its image.
/// Keep the handles until removal so another launch cannot slip in after this check.
fn removable_programs(dir: &Path) -> std::io::Result<Vec<(PathBuf, fs::File)>> {
    use std::os::windows::fs::OpenOptionsExt;
    use windows_sys::Win32::Storage::FileSystem::{FILE_SHARE_DELETE, FILE_SHARE_READ};
    let programs = dir.join("programs");
    let mut files = Vec::new();
    if plain_dir(&programs) {
        for (_, name) in start_menu::companions() {
            let path = programs.join(name);
            if fs::symlink_metadata(&path).is_ok_and(|m| m.is_file() && m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0) {
                files.push(path);
            }
        }
    }
    let previous = dir.join("minefield.exe");
    if is_flat_game(&previous) {
        files.push(previous);
    }
    files.into_iter().map(|path| {
        let handle = fs::OpenOptions::new().write(true).share_mode(FILE_SHARE_READ | FILE_SHARE_DELETE).open(&path)
            .map_err(|e| std::io::Error::new(e.kind(), format!("{} ({e})", path.display())))?;
        Ok((path, handle))
    }).collect()
}

/// Remove's own question: Yes or No, with No the default, so that a stray Enter (or two, after the
/// focus starts on Remove in Setup's page) removes nothing (the review of 2026-12-03, finding 8).
const REMOVE_QUESTION: MESSAGEBOX_STYLE = MB_YESNO | MB_ICONWARNING | windows_sys::Win32::UI::WindowsAndMessaging::MB_DEFBUTTON2;

/// Remove from any of its ways in (Windows' list of installed apps through `--uninstall`, Setup's
/// Remove page): the installed folder's uninstaller when it has one (Inno Setup's: it runs
/// `--prepare-uninstall`, which asks the questions, then deletes the program files), started and left
/// to do it; otherwise Remove without an uninstaller (`remove_here`). Nothing here deletes or schedules
/// the deletion of the running program itself.
fn remove(dir: &Path, here_installed: bool) {
    if let Some(uninstaller) = uninstaller_in(dir) {
        // Started without a shell, from the temporary folder (never with the installed folder as its
        // working folder, which would hold it); this process ends at once, so the uninstaller's
        // `--prepare-uninstall` does not wait for it.
        match std::process::Command::new(&uninstaller).arg(UNINSTALLER_ASKS).current_dir(std::env::temp_dir()).spawn() {
            Ok(_) => log("setup: Remove: the installed folder's uninstaller was started; it asks the questions"),
            Err(e) => {
                log(&format!("setup: Remove: the installed folder's uninstaller could not be started ({e}); nothing was removed"));
                message(
                    &format!("{NAME}'s uninstaller could not be started ({e}):\n{}\n\nNothing was removed.", uninstaller.display()),
                    MB_OK | MB_ICONWARNING,
                );
            }
        }
        return;
    }
    remove_here(dir, here_installed);
}

/// Remove without an uninstaller: a copy installed by 0.1.12 or 0.1.13 and never updated, by Bevel95's
/// own Setup, or by tools\install.ps1. Everything Remove does, the program files too, except the
/// running program itself: Bevel95 never deletes itself and never leaves a process behind to do it.
/// When this program is the installed one, it says that its folder can now be deleted and opens that
/// folder with bevel95.exe selected, once the message is closed.
fn remove_here(dir: &Path, here_installed: bool) {
    log("setup: Remove without an uninstaller (none in the installed folder)");
    let Some(_busy) = take_busy() else {
        log("setup: Remove: another install or removal of Bevel95 is running; nothing was removed");
        message(BUSY, MB_OK | MB_ICONINFORMATION);
        return;
    };
    let Removal::Done { head, notes, warn } = remove_with(&mut OnThisPc, dir, false, ProgramFiles::Here { here_installed }) else { return };
    message(&format!("{head}{notes}"), if warn { MB_OK | MB_ICONWARNING } else { MB_OK | MB_ICONINFORMATION });
    if here_installed && dir.join(package::BAR).exists() {
        show_left_program(dir);
    }
}

/// Opens the installed folder in Explorer with bevel95.exe selected (Remove without an uninstaller, by
/// the installed program itself): the person deletes it. Not in Setup's test mode.
fn show_left_program(dir: &Path) {
    if autostart::test_key().is_some() {
        return;
    }
    let system = PathBuf::from(bevel_winkit::shell::system_program("explorer.exe"));
    let explorer = system.parent().and_then(|s| s.parent()).map_or_else(|| PathBuf::from("C:\\Windows\\explorer.exe"), |w| w.join("explorer.exe"));
    use std::os::windows::process::CommandExt;
    let _ = std::process::Command::new(explorer).raw_arg(select_argument(&dir.join(package::BAR))).spawn();
}

/// Explorer's argument that opens the folder of `file` with `file` selected, in Explorer's own
/// documented form `/select,"<path>"`, passed as it is (`raw_arg`): Rust's own quoting would put the
/// quotes around the whole argument when the path has a space (`"/select,D:\Some Folder\..."`),
/// which Explorer does not take as a selection (the review of 2026-12-06, S4).
fn select_argument(file: &Path) -> String {
    format!("/select,\"{}\"", file.display())
}

/// The name of the one lock that lets only one install, update or removal of Bevel95 run at a time
/// for the signed-in person (the review of 2026-12-06): taken by the installer and the uninstaller
/// (`tools/installer/bevel95.iss`, `BusyMutex`) and by Bevel95's own Setup's Install and Update and
/// Remove without an uninstaller. Not by `--prepare-install`, `--finish-install` or
/// `--prepare-uninstall`: they run inside the installer or uninstaller that holds it.
pub(crate) const BUSY_MUTEX: &str = "Bevel95.InstallOrRemove";

/// What is said when another install, update or removal holds the lock.
pub const BUSY: &str = "Another installation or removal of Bevel95 is running just now. Let it finish, then try again.\n\nNothing was changed.";

/// The lock `BUSY_MUTEX`, held until dropped.
pub(crate) struct Busy(windows_sys::Win32::Foundation::HANDLE);

impl Drop for Busy {
    fn drop(&mut self) {
        // SAFETY: a handle this program opened and still owns.
        unsafe { windows_sys::Win32::Foundation::CloseHandle(self.0) };
    }
}

/// Takes the lock: `None` when another install, update or removal holds it. When Windows refuses the
/// lock itself, the job goes on as before the lock existed (logged).
pub(crate) fn take_busy() -> Option<Option<Busy>> {
    use windows_sys::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError};
    let name = crate::util::wide(BUSY_MUTEX);
    // SAFETY: a null-terminated name; the handle is kept in `Busy` or closed here.
    unsafe {
        let h = windows_sys::Win32::System::Threading::CreateMutexW(std::ptr::null(), 0, name.as_ptr());
        if h.is_null() {
            crate::log::log_win32("CreateMutexW(the install-or-remove lock); going on without it");
            return Some(None);
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            CloseHandle(h);
            return None;
        }
        Some(Some(Busy(h)))
    }
}

/// How a removal ended (`remove_with`).
#[derive(Debug, PartialEq, Eq)]
enum Removal {
    /// The person answered No to Remove's question, or Cancel to the open programs': nothing was
    /// removed (open programs may have been closed by then, as they chose).
    Cancelled,
    /// Something stopped it before anything was removed (an open program, the browser, a bar still
    /// finishing a file job, another copy's bar, the folder not a plain one): said (unless silent),
    /// and a bar it had closed was started again.
    Stopped,
    /// Removed: the closing words to show, what was done (`head`) and the notes after it (`notes`:
    /// what was kept); `warn`: they tell of something that failed or must be done by hand.
    Done { head: String, notes: String, warn: bool },
}

/// What a removal does with the program files (bevel95.exe, bevel95.dat and the old art files beside
/// it, the programs in `programs\`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ProgramFiles {
    /// Left for Inno Setup's uninstaller, which deletes them after `--prepare-uninstall` (its
    /// `[UninstallDelete]`). Only an old game of the time before `programs\` (by its own marks) goes
    /// here: the uninstaller does not know it.
    ForTheUninstaller,
    /// No uninstaller: deleted here, but bevel95.exe only when it is not this very program
    /// (`here_installed` false); the installed-apps entry goes here too.
    Here { here_installed: bool },
}

/// What a removal meets outside the folder, and what it asks: the seam of the tests (`OnThisPc` is the
/// real one).
trait Removing {
    /// A question or a message (Windows' own box).
    fn ask(&mut self, text: &str, style: MESSAGEBOX_STYLE) -> i32;
    /// The copy's open programs: asked about, closed politely (`setup_close`).
    fn close_programs(&mut self, dir: &Path) -> crate::setup_close::Outcome;
    /// The copy's programs open now (their plain names), without asking.
    fn open_programs(&mut self, dir: &Path) -> Vec<&'static str>;
    fn browser_open(&mut self, dir: &Path) -> bool;
    /// Closes the running bar if it is `installed` (Windows' taskbar given back, `--restore`); whether
    /// it ran.
    fn close_bar(&mut self, installed: &Path) -> bool;
    /// The other copies of `installed` still running after the wait.
    fn copies_left(&mut self, installed: &Path) -> Vec<u32>;
    fn start_bar(&mut self, installed: &Path, dir: &Path);
    fn other_bar(&mut self) -> bool;
    /// Windows' taskbar setting put back from the record (`explorer::restore_before_remove`).
    fn restore(&mut self, dir: &Path) -> crate::explorer::Restored;
    fn start_with_windows_off(&mut self, installed: &Path);
    fn remove_entry(&mut self, dir: &Path);
    /// Bevel95's own desktop shortcuts to `installed`.
    fn own_shortcuts(&mut self, installed: &Path) -> Vec<PathBuf>;
    fn log(&mut self, line: &str);
}

/// The removal on this PC (Setup's test mode keeps it to the scratch place: the registry key, the
/// desktop folder, a stand-in taskbar).
struct OnThisPc;

impl Removing for OnThisPc {
    fn ask(&mut self, text: &str, style: MESSAGEBOX_STYLE) -> i32 {
        message(text, style)
    }
    fn close_programs(&mut self, dir: &Path) -> crate::setup_close::Outcome {
        close_open_programs(dir, bevel_core::setup_close::Job::Remove)
    }
    fn open_programs(&mut self, dir: &Path) -> Vec<&'static str> {
        // (Never the bar's watcher: it ends with the bar, `copies_left`.)
        crate::setup_close::programs_to_ask(dir).iter().map(|o| o.name).collect()
    }
    fn browser_open(&mut self, dir: &Path) -> bool {
        browser_open(dir)
    }
    fn close_bar(&mut self, installed: &Path) -> bool {
        close_running_bar(installed)
    }
    fn copies_left(&mut self, installed: &Path) -> Vec<u32> {
        let started = std::time::Instant::now();
        let left = wait_for_copies(installed, std::process::id(), REMOVE_WAIT);
        if left.is_empty() {
            log(&format!("setup: Remove waited {} ms for the bar to end", started.elapsed().as_millis()));
            // Its watcher (restore-taskbar.exe --watch) ends at once after it (2026-12-08); one still
            // there keeps its file, which Remove then names as not removed.
            if let Some(dir) = installed.parent() {
                wait_for_restore_program(dir, WATCHER_WAIT);
            }
        }
        left
    }
    fn start_bar(&mut self, installed: &Path, dir: &Path) {
        if start_bar(installed, dir) {
            log("setup: Remove stopped; the bar it had closed was started again");
        }
    }
    fn other_bar(&mut self) -> bool {
        crate::explorer::other_bar_running()
    }
    fn restore(&mut self, dir: &Path) -> crate::explorer::Restored {
        let restored = crate::explorer::restore_before_remove(dir);
        // Looked at, as every restore is since 2026-12-06 (never in Setup's test mode, whose taskbar
        // is a stand-in): the log says what was seen.
        if autostart::test_key().is_none() {
            log(&format!("setup: Remove: Windows' taskbar: {}", bevel_core::taskbar_report::words(crate::explorer::look_now(restored))));
        }
        restored
    }
    fn start_with_windows_off(&mut self, installed: &Path) {
        if autostart::points_to(installed) {
            autostart::set(false);
        }
    }
    fn remove_entry(&mut self, dir: &Path) {
        remove_entry(dir);
    }
    fn own_shortcuts(&mut self, installed: &Path) -> Vec<PathBuf> {
        let Some(desktop) = desktop_dir() else { return Vec::new() };
        audio::init();
        own_links_on(&desktop, installed, windows_build())
    }
    fn log(&mut self, line: &str) {
        log(line);
    }
}

/// The data files a silent removal keeps (the person's settings, scores and lists, as a silent
/// uninstall should): every one but the log and the per-user taskbar files, which are Bevel95's own
/// bookkeeping.
fn kept_when_silent() -> Vec<&'static str> {
    DATA_FILES.iter().copied().filter(|name| !matches!(*name, "bevel95.log" | "bevel95.old.log") && !name.starts_with("windows-taskbar-")).collect()
}

/// Remove: the installed programs' data, state, Bevel95's own shortcuts, Start with Windows and (for
/// `ProgramFiles::Here`) the program files and the installed-apps entry. Directory removal is
/// nonrecursive, so any files the person added stay in place; the two exceptions are `Web data` and
/// `Mail`, removed whole only after the person answered Yes.
///
/// Every place something is deleted: the desktop shortcuts that are Bevel95's own (`own_shortcuts`);
/// for `Here`, the programs in `programs\`, bevel95.dat, the old art files, `programs\` if empty, and
/// bevel95.exe and the folder when this is not that program; for `ForTheUninstaller`, only an old flat
/// game; `Mail\` and `Web data\` after a Yes; the files of earlier versions by their fingerprints
/// (`clean_legacy_files`), a cut-short save's temporary files, and the data files of `DATA_FILES`
/// (`clear_data`). The registry: the Run value (only when it points at this copy) and, for `Here`, the
/// installed-apps entry (only when it names this folder).
///
/// `silent` (the uninstaller's /VERYSILENT): nothing is asked or shown; the question is taken as Yes,
/// the questions about `Web data` and `Mail` as their default No; an open program of the copy (it
/// cannot be asked to close) stops the removal before anything is removed, so the uninstaller ends
/// with a failure instead of leaving a copy half removed; the person's data files are kept
/// (`kept_when_silent`).
fn remove_with(w: &mut dyn Removing, dir: &Path, silent: bool, files: ProgramFiles) -> Removal {
    let tell = |w: &mut dyn Removing, text: &str, style: MESSAGEBOX_STYLE| {
        if !silent {
            w.ask(text, style);
        }
    };
    let question = format!(
        "Remove Bevel95 from this computer?\n\n\
         This removes the installed programs, their shortcuts, settings, game scores and logs from\n{}",
        dir.display()
    );
    if !silent && w.ask(&question, REMOVE_QUESTION) != IDYES {
        w.log("setup: Remove: the person answered No; nothing was removed");
        return Removal::Cancelled;
    }
    if !plain_dir(dir) {
        w.log("setup: Remove: the installed folder is missing or redirected; nothing was removed");
        tell(w, concat!("The installed folder is missing or redirected. Setup could not remove ", bevel_core::product_name!(), "."), MB_OK | MB_ICONWARNING);
        return Removal::Stopped;
    }
    // The copy's open programs: asked about, closed politely, ended only after a second question
    // (`setup_close`). Cancel: nothing is removed. One still open afterwards stops Remove below, as
    // before. A refusal after this point says that the programs were closed (`after_closing`; the
    // review of 2026-12-03, finding 1). Silent: nothing can be asked, so an open one stops it.
    let closed = if silent {
        let open = w.open_programs(dir);
        if !open.is_empty() {
            w.log(&format!("setup: a silent Remove found the copy's programs open ({}); nothing was removed", open.join(", ")));
            return Removal::Stopped;
        }
        false
    } else {
        match w.close_programs(dir) {
            crate::setup_close::Outcome::Cancelled => {
                w.log("setup: Remove: Cancel at the open programs; nothing was removed");
                return Removal::Cancelled;
            }
            crate::setup_close::Outcome::GoOn { closed } => closed,
        }
    };
    // An open web browser (its program and the web engine's helper programs hold its file and its
    // data): nothing is removed (brief 124, R6).
    if w.browser_open(dir) {
        w.log("setup: Remove found Internet Explorer open; nothing was removed");
        tell(w, &after_closing(BROWSER_OPEN_REMOVE, closed), MB_OK | MB_ICONINFORMATION);
        return Removal::Stopped;
    }
    let held = match removable_programs(dir) {
        Ok(files) => files,
        Err(e) => {
            w.log("setup: Remove found one of the copy's programs in use; nothing was removed");
            let then = if closed { format!("\n\n{AFTER_CLOSING_REMOVE}") } else { String::new() };
            tell(w, &format!("Setup cannot remove this program:\n{e}\n\nClose this program and try Remove again.{then}"), MB_OK | MB_ICONWARNING);
            return Removal::Stopped;
        }
    };
    // The web engine's data: taken away only after asking, in plain words, what it holds (it keeps
    // the person signed in to sites). Without a yes it stays, and with it the folder.
    use windows_sys::Win32::UI::WindowsAndMessaging::{MB_DEFBUTTON2, MB_ICONQUESTION};
    let web_data = dir.join(WEB_DATA);
    let has_web_data = plain_dir(&web_data);
    // (No is the default: nothing of the person's goes by a stray Enter, nor by a silent removal)
    let take_web_data = has_web_data && !silent && w.ask(&web_data_question(dir), MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2) == IDYES;
    // Outlook Express's play mailbox: the same rule as the web data (asked, No the default; without
    // a yes it stays, and with it the folder).
    let mail_data = dir.join(MAIL_DATA);
    let has_mail = plain_dir(&mail_data);
    let take_mail = has_mail && !silent && w.ask(&mail_question(dir), MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2) == IDYES;
    // The bar, closed the way the exit shortcut closes it (`--restore`: Windows' taskbar given back
    // and looked at). Every other copy of the installed program is waited for first: a process of it
    // that writes a last log line after the deletion left a new bevel95.log, and with it the folder
    // (the real Remove of 2026-11-17, then the watchdog's line); then the bar's watcher
    // (restore-taskbar.exe, which writes nothing), so its file is free.
    let installed = dir.join(package::BAR);
    let was_running = w.close_bar(&installed);
    let still_running = w.copies_left(&installed);
    if !still_running.is_empty() {
        // The bar's windows are gone, but it is still finishing a copy or move of the person's files
        // (it holds the mark that says so), or another copy did not end: it is never ended by force,
        // and nothing is removed. The bar that was closed comes back (its place is free).
        let said = still_running_message(&still_running, false);
        w.log(&format!(
            "setup: Remove: {} other copy(ies) of bevel95.exe still running ({}); nothing was removed",
            still_running.len(),
            if said == STILL_FINISHING_REMOVE { "an old bar finishing a file job" } else { "not finishing a file job" }
        ));
        if was_running {
            w.start_bar(&installed, dir);
        }
        tell(w, &after_closing(said, closed), MB_OK | MB_ICONINFORMATION);
        return Removal::Stopped;
    }
    // Another copy's bar (a portable one) still holds the taskbar: nothing is removed until it is
    // closed (the review of 2026-12-03, C1).
    if w.other_bar() {
        w.log("setup: Remove found another copy's bar running; nothing was removed");
        tell(w, &after_closing(OTHER_BAR_REMOVE, closed), MB_OK | MB_ICONINFORMATION);
        return Removal::Stopped;
    }
    // From here on things are removed. Windows' taskbar setting is put back from the record FIRST,
    // also when no bar ran (a power cut, a bar and watchdog both killed), and the record goes only
    // once that took (the audit of 2026-12-02, finding 1: it was deleted unread, and the taskbar
    // stayed auto-hidden for good).
    let kept_record = match w.restore(dir) {
        crate::explorer::Restored::Kept { why, autohide } => {
            w.log(&format!("setup: Remove could not put Windows' taskbar setting back ({why:?}); its record is kept"));
            Some(autohide)
        }
        crate::explorer::Restored::PutBack => {
            w.log("setup: Remove put Windows' taskbar setting back from its record");
            None
        }
        crate::explorer::Restored::Nothing => None,
    };
    w.start_with_windows_off(&installed);
    if matches!(files, ProgramFiles::Here { .. }) {
        w.remove_entry(dir);
    }
    let mut errors = Vec::new();
    let remove_file = |path: &Path, errors: &mut Vec<String>| {
        if let Err(e) = fs::remove_file(path) && e.kind() != std::io::ErrorKind::NotFound {
            errors.push(format!("{} ({e})", path.display()));
        }
    };
    for link in w.own_shortcuts(&installed) {
        remove_file(&link, &mut errors);
    }
    let flat_game = dir.join("minefield.exe");
    for (file, _handle) in held {
        // (`removable_programs` lists only Bevel95's own programs and an old game it knows by its marks.)
        if matches!(files, ProgramFiles::Here { .. }) || file == flat_game {
            remove_file(&file, &mut errors);
        }
    }
    if matches!(files, ProgramFiles::Here { .. }) {
        // The shared art file (no program of this copy runs now: `removable_programs` refused else; a
        // mapped one would be taken away too, its bytes going once that program ends).
        remove_file(&dir.join(package::ART), &mut errors);
        // The way back without Bevel95's program (2026-12-06; Inno's uninstaller deletes it by its
        // [UninstallDelete] when there is one).
        remove_file(&restore_program_of(&installed), &mut errors);
        // And every one an update kept for a program left open then (`old_art_files`).
        for old in old_art_files(dir) {
            remove_file(&old, &mut errors);
        }
        if plain_dir(&dir.join("programs")) {
            let _ = fs::remove_dir(dir.join("programs"));
        }
    }
    if silent {
        w.log("setup: a silent Remove keeps the person's settings and data files");
    }
    // From here on nothing may write the log: its file is among the data files deleted last
    // (brief 130: a log line after it made a new bevel95.log, and the folder stayed).
    if take_mail {
        match remove_web_data(&mail_data) {
            Ok(()) => w.log("setup: Outlook Express's play mailbox (Mail) was removed, as the person answered"),
            Err(e) => errors.push(format!("{} ({e})", mail_data.display())),
        }
    } else if has_mail {
        w.log(if silent { "setup: Outlook Express's play mailbox (Mail) was kept (silent)" } else { "setup: Outlook Express's play mailbox (Mail) was kept, as the person answered" });
    }
    let mut keep: Vec<&str> = if silent { kept_when_silent() } else { Vec::new() };
    if kept_record.is_some() {
        keep.push(RECORD);
    }
    clear_data(dir, has_web_data, take_web_data, &keep, &mut errors, &mut |line| w.log(line));
    if let ProgramFiles::Here { here_installed: false } = files {
        remove_file(&installed, &mut errors);
        let _ = fs::remove_dir(dir);
    }
    let left_self = files == ProgramFiles::Here { here_installed: true };
    let (head, notes) = closing_words(dir, &errors, has_web_data && !take_web_data, has_mail && !take_mail, kept_record, left_self);
    Removal::Done { head, notes, warn: !errors.is_empty() || kept_record.is_some() }
}

/// Remove's closing words, in two parts: what was done (removed, or which files could not be; when the
/// installed program removed the rest itself, `left_self`, that its own file stays for the person to
/// delete), and the notes after it (each beginning with a blank line): what was kept and why.
fn closing_words(dir: &Path, errors: &[String], kept_web: bool, kept_mail: bool, kept_record: Option<bool>, left_self: bool) -> (String, String) {
    let head = if !errors.is_empty() {
        format!("Setup could not remove every file:\n{}", errors.join("\n"))
    } else if left_self {
        format!(
            "{NAME} was removed from this computer, all but its own program file, which cannot delete itself while it \
             runs:\n{}\n\nOnce you close this message, its folder opens: delete bevel95.exe there (or the whole \
             {NAME} folder).",
            dir.join(package::BAR).display()
        )
    } else {
        concat!(bevel_core::product_name!(), " was removed from this computer.").to_string()
    };
    let mut words = String::new();
    if kept_web {
        words += &format!("\n\nThe web browser's data (the folder \"{WEB_DATA}\") was kept in\n{}\nDelete that folder to forget it.", dir.display());
    }
    if kept_mail {
        words += &format!("\n\nOutlook Express's play mailbox (the folder \"{MAIL_DATA}\") was kept in\n{}\nDelete that folder to forget it.", dir.display());
    }
    if let Some(autohide) = kept_record {
        words += &format!("\n\n{}", kept_record_words(dir, autohide));
    }
    (head, words)
}

/// Remove's last deletions in the data folder, in an order that leaves it empty when everything
/// goes: the web engine's data first (after the person's answer, which is logged then), old files
/// of earlier versions and a cut-short save's temporary files, and the data files last, the log
/// among them. `log` is the log (a stand-in in the tests): it is never called once the data files
/// are being deleted, so no line makes a new bevel95.log in a folder that should go (brief 130).
fn clear_data(dir: &Path, has_web_data: bool, take_web_data: bool, keep: &[&str], errors: &mut Vec<String>, log: &mut dyn FnMut(&str)) {
    let web_data = dir.join(WEB_DATA);
    if take_web_data {
        match remove_web_data(&web_data) {
            Ok(()) => log("setup: the web browser's data (Web data) was removed, as the person answered"),
            Err(e) => errors.push(format!("{} ({e})", web_data.display())),
        }
    } else if has_web_data {
        log("setup: the web browser's data (Web data) was kept, as the person answered");
    }
    clean_legacy_files(dir, LEGACY_FILES, errors);
    // A save cut short left its temporary file (its own names only, a minute old): it goes too, so
    // the folder can go. (It logs what it cleared: still before the log file goes.)
    state_file::clear_leftovers(dir, std::time::Duration::from_secs(60));
    for name in DATA_FILES.iter().filter(|name| !keep.contains(name)) {
        let file = dir.join(name);
        if fs::symlink_metadata(&file).is_ok_and(|m| m.is_file() && m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0)
            && let Err(e) = fs::remove_file(&file)
            && e.kind() != std::io::ErrorKind::NotFound
        {
            errors.push(format!("{} ({e})", file.display()));
        }
    }
}

/// The record of Windows' taskbar setting (`explorer.rs`): kept by Remove when the setting could
/// not be put back from it.
const RECORD: &str = "windows-taskbar-state.txt";

/// Remove's words when the taskbar's record had to be kept: what to do by hand, and why the
/// folder stays.
fn kept_record_words(dir: &Path, autohide: bool) -> String {
    format!(
        "{}\n\nThe record of your own taskbar setting was kept in\n{}\nso that folder stays. Delete it once the taskbar \
         is as you want it.",
        crate::explorer::by_hand(autohide),
        dir.display()
    )
}

/// The web engine's data folder (brief 124, R6).
const WEB_DATA: &str = state_file::WEB_DATA;
/// Outlook Express's play mailbox (decisions.md, "Outlook Express").
const MAIL_DATA: &str = state_file::MAIL_DATA;

/// Remove's question about the play mailbox, in plain words: what the folder holds.
fn mail_question(dir: &Path) -> String {
    format!(
        "Also delete Outlook Express's play mailbox?\n\n\
         The folder \"{MAIL_DATA}\" in\n{}\nholds the messages of {}'s Outlook Express: its welcome message and \
         every message you wrote, saved as a draft or put in the Outbox there (no real mail: nothing was sent \
         or received).\n\n\
         Yes deletes it. No keeps it (and with it the {} folder).",
        dir.display(),
        NAME,
        NAME
    )
}

/// Remove's words while the web browser is open (PROVISIONAL: Bevel95's own).
const BROWSER_OPEN_REMOVE: &str = concat!(
    "Internet Explorer (",
    bevel_core::product_name!(),
    "'s web browser) is open. It and Windows' web engine use its files while it is open.\n\nNothing was removed. \
     Close every Internet Explorer window and run Remove again."
);

/// Remove's words while another copy of Bevel95 (a portable one) runs its taskbar (PROVISIONAL:
/// Bevel95's own; the review of 2026-12-03, C1).
const OTHER_BAR_REMOVE: &str = concat!(
    "Another copy of ",
    bevel_core::product_name!(),
    " is running its taskbar.\n\nNothing was removed. Close that copy and run Remove again."
);

/// Remove's question about the web engine's data, in plain words: what the folder holds.
fn web_data_question(dir: &Path) -> String {
    format!(
        "Also delete what the web browser kept?\n\n\
         The folder \"{WEB_DATA}\" in\n{}\nholds what Windows' web engine kept of the sites visited with \
         {}'s Internet Explorer: the browser's history of pages and downloads, its cookies (they keep you \
         signed in to sites), its cache and the sites' own stored data.\n\n\
         Yes deletes it. No keeps it (and with it the {} folder).",
        dir.display(),
        NAME,
        NAME
    )
}

/// Whether a window of the copy's web browser (`programs\explorer-web.exe` in `dir`) is open now.
fn browser_open(dir: &Path) -> bool {
    !wait_for_copies(&dir.join("programs").join("explorer-web.exe"), std::process::id(), std::time::Duration::ZERO).is_empty()
}

/// Deletes the web engine's data folder, after the yes. The engine's helper programs end a moment
/// after the browser's last window: a folder still held is tried again for about five seconds. Only
/// a plain folder (never one that leads elsewhere) is deleted.
fn remove_web_data(folder: &Path) -> std::io::Result<()> {
    if !plain_dir(folder) {
        return Ok(());
    }
    let mut result = Ok(());
    for _ in 0..20 {
        result = fs::remove_dir_all(folder);
        if result.is_ok() || !folder.exists() {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    result
}

/// How long Remove waits for the bar and its watchdog to end. A copy still running after it is,
/// as a rule, an old bar finishing a file job (`still_running_message` tells): nothing is removed
/// then.
const REMOVE_WAIT: std::time::Duration = std::time::Duration::from_secs(5);

/// How long Update waits for the old bar to end before it says the bar is still finishing a job.
const FINISH_WAIT: std::time::Duration = std::time::Duration::from_secs(10);

/// Setup's words when the old bar is still finishing a copy or move (PROVISIONAL: Bevel95's own).
const STILL_FINISHING_UPDATE: &str = concat!(
    bevel_core::product_name!(),
    " is still finishing a copy or move of your files that was started before this update (Windows' progress \
     window shows how far it is), so its program cannot be replaced yet.\n\nNothing was changed. Run this Setup \
     again once the copy or move has finished."
);
const STILL_FINISHING_REMOVE: &str = concat!(
    bevel_core::product_name!(),
    " is still finishing a copy or move of your files (Windows' progress window shows how far it is). Windows' \
     taskbar is back meanwhile.\n\nNothing was removed. Run Remove again once the copy or move has finished."
);
/// Setup's words when another copy of the installed program still runs and is not finishing a
/// file job (PROVISIONAL: Bevel95's own).
const STILL_RUNNING_UPDATE: &str = concat!(
    "Another copy of ",
    bevel_core::product_name!(),
    "'s program is still running and did not end, so it cannot be replaced.\n\nNothing was changed. Restart the \
     computer, or end it in Task Manager, and run this Setup again."
);
const STILL_RUNNING_REMOVE: &str = concat!(
    "Another copy of ",
    bevel_core::product_name!(),
    "'s program is still running and did not end, so it cannot be removed.\n\nNothing was removed. Restart the \
     computer, or end it in Task Manager, and run Remove again."
);

/// Setup's words for a failure that came after it closed the copy's open programs (`closed`): they
/// never say that nothing was changed, but that the programs were closed and nothing else was (the
/// review of 2026-12-03, finding 1). Without `closed` the words are as they were.
fn after_closing(text: &str, closed: bool) -> String {
    if !closed {
        return text.to_string();
    }
    text.replace("Nothing was changed.", AFTER_CLOSING_UPDATE).replace("Nothing was removed.", AFTER_CLOSING_REMOVE)
}

/// What replaces "Nothing was changed." once Setup closed the copy's open programs (PROVISIONAL:
/// Bevel95's own).
const AFTER_CLOSING_UPDATE: &str = concat!("Setup closed ", bevel_core::product_name!(), "'s open programs; nothing else was changed.");
/// What replaces "Nothing was removed." then.
const AFTER_CLOSING_REMOVE: &str = concat!("Setup closed ", bevel_core::product_name!(), "'s open programs, but nothing was removed.");

/// What Setup says when another copy of the installed bevel95.exe still runs after its wait:
/// "still finishing a copy or move" only when one of them holds the mark of a bar finishing its
/// file jobs (`jobs::is_finishing`); otherwise that a copy did not end (the second safety review
/// of 2026-11-18, B1: it said "finishing a copy" for any copy that still ran).
fn still_running_message(pids: &[u32], update: bool) -> &'static str {
    match (pids.iter().any(|&pid| bevel_winkit::jobs::is_finishing(pid)), update) {
        (true, true) => STILL_FINISHING_UPDATE,
        (true, false) => STILL_FINISHING_REMOVE,
        (false, true) => STILL_RUNNING_UPDATE,
        (false, false) => STILL_RUNNING_REMOVE,
    }
}

/// Waits, at most `limit`, until no process other than `except` runs the program file `image`.
/// Returns the process numbers of those that still run when the wait ends (none: all ended). A
/// process whose file cannot be asked (another user's, or one that ended meanwhile) is not
/// counted.
fn wait_for_copies(image: &Path, except: u32, limit: std::time::Duration) -> Vec<u32> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE, WAIT_OBJECT_0, WAIT_TIMEOUT};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
    };
    use windows_sys::Win32::System::Threading::{
        OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
        QueryFullProcessImageNameW, WaitForSingleObject,
    };
    let Some(file_name) = image.file_name().map(|n| n.to_string_lossy().to_lowercase()) else { return Vec::new() };
    let deadline = std::time::Instant::now() + limit;
    let mut handles = Vec::new();
    // SAFETY: a process snapshot walked with a correctly sized entry and closed after use; each
    // process handle is asked for its file with a sized buffer, waited on and closed.
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            crate::log::log_win32("setup: CreateToolhelp32Snapshot");
            return Vec::new();
        }
        let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(snapshot, &mut entry) != 0;
        while more {
            let len = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(entry.szExeFile.len());
            let name = String::from_utf16_lossy(&entry.szExeFile[..len]).to_lowercase();
            if entry.th32ProcessID != except && name == file_name {
                let process = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, 0, entry.th32ProcessID);
                if !process.is_null() {
                    // Asked on the open handle, so a number used again by another program is not
                    // mistaken for one of ours.
                    let mut buf = vec![0u16; 1024];
                    let mut size = buf.len() as u32;
                    let ours = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut size) != 0
                        && same_file(Path::new(&String::from_utf16_lossy(&buf[..size as usize])), image);
                    if ours {
                        handles.push((process, entry.th32ProcessID));
                    } else {
                        CloseHandle(process);
                    }
                }
            }
            more = Process32NextW(snapshot, &mut entry) != 0;
        }
        CloseHandle(snapshot);
        let mut running = Vec::new();
        for (process, pid) in handles {
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            match WaitForSingleObject(process, left.as_millis().min(u32::MAX as u128 - 1) as u32) {
                WAIT_OBJECT_0 => {}
                WAIT_TIMEOUT => running.push(pid),
                _ => crate::log::log_win32("setup: WaitForSingleObject"),
            }
            CloseHandle(process);
        }
        running
    }
}

/// Closes a running bar (Windows' taskbar comes back) the way the desktop shortcut "Restore
/// Windows taskbar" does, and waits for it.
fn close_running_bar(installed: &Path) -> bool {
    if running_bar_is(installed) {
        return std::process::Command::new(installed).arg("--restore").status().is_ok_and(|status| status.success());
    }
    false
}

/// Whether the bar running now (its window) is the program file `installed`.
fn running_bar_is(installed: &Path) -> bool {
    let class = wide(bar::BAR_CLASS);
    // SAFETY: a valid class name.
    let window = unsafe { FindWindowW(class.as_ptr(), std::ptr::null()) };
    !window.is_null() && same_file(Path::new(&crate::window_list::program_path(window)), installed)
}

/// Shows the look's own message box (`confirm::show_message`: the look's frame, text and OK) in
/// the middle of the main screen and waits until it is gone.
#[cfg(not(test))]
fn say_in_look(era: Era, depth: Depth, text: &str) {
    use bevel_winkit::confirm::{self, MessageHost, Place};
    bevel_winkit::look::dpi_aware();
    let (screen, dpi) = bevel_winkit::look::main_screen();
    let look = setup_look(era, depth, bevel_core::scale::Scale::whole(scale_for_dpi(dpi)));
    confirm::show_message(Place { look, era, kind: kit::Kind::Tool, work: screen }, NAME, text);
    kit::run_until_closed::<MessageHost>();
}

/// The tests show no window: what it would say is kept (`SAID`), as if OK was pressed.
#[cfg(test)]
fn say_in_look(_era: Era, _depth: Depth, text: &str) {
    SAID.with(|s| s.borrow_mut().push(text.to_string()));
}

/// Starts the installed copy; true if it started.
fn start(installed: &Path, dir: &Path) -> bool {
    start_with(installed, dir, &[])
}

/// Starts the bar `bar` with `args`; true if it started.
fn start_with(installed: &Path, dir: &Path, args: &[&str]) -> bool {
    match std::process::Command::new(installed).args(args).current_dir(dir).spawn() {
        Ok(_) => true,
        Err(e) => {
            log(&format!("setup: could not start {} ({e})", path_kind(installed)));
            false
        }
    }
}

/// Makes the desktop shortcuts that are missing, pointing at `installed`, and takes away the exit
/// shortcut of an earlier name ("Restore Windows taskbar") once the current one is there.
fn make_shortcuts(installed: &Path, dir: &Path) {
    let Some(desktop) = desktop_dir() else { return };
    audio::init();
    make_shortcuts_on(&desktop, installed, dir, windows_build());
}

/// `make_shortcuts` on the desktop folder `desktop` for Windows build `build`.
fn make_shortcuts_on(desktop: &Path, installed: &Path, dir: &Path, build: Option<u32>) {
    let mut made = Vec::new();
    for (k, (name, arguments, description)) in shortcuts_for(build).into_iter().enumerate() {
        let link = desktop.join(format!("{name}.lnk"));
        if link.exists() {
            // An exit shortcut of the earlier form (`bevel95.exe --restore`, an install before
            // restore-taskbar.exe) now points at it; one that starts a restore-taskbar.exe that is
            // gone points back at bevel95.exe --restore; anything else of that name is left.
            if k == 1 {
                match fit_exit_link(&link, installed) {
                    Ok(Fitted::Left) => {}
                    Ok(done) => log(&format!("setup: {}", done.words())),
                    Err(what) => log(&format!("setup: the exit shortcut could not be fitted to this copy ({what}); it is left as it was")),
                }
            }
            continue;
        }
        let (target, arguments) = shortcut_for(installed, arguments);
        match save_shortcut(&link, &target, arguments, description, dir) {
            Ok(()) => made.push(if k == 0 { "start" } else { "exit" }),
            Err(what) => log(&format!("setup: the {} shortcut was not made ({what})", if k == 0 { "start" } else { "exit" })),
        }
    }
    log(&format!("setup: desktop shortcuts made: {made:?}"));
    let gone = retire_old_exit_links(desktop, installed, build, "");
    if gone > 0 {
        log(&format!("setup: {gone} exit shortcut(s) of an earlier name replaced by the current one"));
    }
}

/// At the installed copy's start, on a thread of its own: its exit shortcut (of every name it has
/// had) fitted to what the folder holds now (`fit_exit_link`: back to `bevel95.exe --restore` when
/// restore-taskbar.exe is gone, to the program when it is there again; the review of 2026-12-06,
/// finding 4). Nothing for a portable copy (`portable_links::follow_at_start` does its own).
pub fn fit_exit_link_at_start() {
    if crate::log::is_portable_run() {
        return;
    }
    let installed = installed_dir().join(bevel_core::package::BAR);
    if !std::env::current_exe().is_ok_and(|exe| same_file(&exe, &installed)) {
        return;
    }
    let spawned = bevel_winkit::worker::spawn("exit shortcut", move || {
        let Some(desktop) = desktop_dir() else { return };
        audio::init();
        fit_exit_links_on(&desktop, &installed, windows_build());
    });
    if spawned.is_err() {
        log("start: could not start the thread that looks at the exit shortcut");
    }
}

/// Whether the desktop holds an exit shortcut of the copy whose bar is `bar` now (either form, any of
/// its names, a portable copy's " (portable)" names too), for the welcome's line (the review of
/// 2026-12-06, finding 10). COM is made usable on this thread.
pub(crate) fn exit_link_on_desktop(bar: &Path) -> bool {
    let Some(desktop) = desktop_dir() else { return false };
    audio::init();
    exit_link_in(&desktop, bar, windows_build())
}

fn exit_link_in(desktop: &Path, bar: &Path, build: Option<u32>) -> bool {
    bevel_core::own_shortcuts::exit_names(build)
        .iter()
        .flat_map(|n| [format!("{n}.lnk"), format!("{n} (portable).lnk")])
        .any(|file| is_exit_link(&desktop.join(file), bar))
}

/// `fit_exit_link` for the exit shortcut of every name on `desktop` (only those of the copy whose
/// bar is `bar`). Returns how many were changed.
fn fit_exit_links_on(desktop: &Path, bar: &Path, build: Option<u32>) -> usize {
    let mut changed = 0;
    for name in bevel_core::own_shortcuts::exit_names(build) {
        let link = desktop.join(format!("{name}.lnk"));
        if !link.is_file() {
            continue;
        }
        match fit_exit_link(&link, bar) {
            Ok(Fitted::Left) => {}
            Ok(done) => {
                log(&format!("start: {}", done.words()));
                changed += 1;
            }
            Err(what) => log(&format!("start: the exit shortcut could not be fitted to this copy ({what})")),
        }
    }
    changed
}

/// Bevel95's own shortcuts to `installed` on `desktop`, for Remove: the start shortcut when it
/// points at `installed`, and the exit shortcut of every name it has had (`own_shortcuts::
/// exit_names`) in either form (`is_exit_link`: restore-taskbar.exe beside `installed`, or
/// `installed` with `--restore`). Nothing else of that name.
fn own_links_on(desktop: &Path, installed: &Path, build: Option<u32>) -> Vec<PathBuf> {
    let start = desktop.join(format!("{}.lnk", bevel_core::own_shortcuts::START_NAME));
    let mut links: Vec<PathBuf> = link_to(&start, installed).map(|_| start).into_iter().collect();
    for name in bevel_core::own_shortcuts::exit_names(build) {
        let link = desktop.join(format!("{name}.lnk"));
        if is_exit_link(&link, installed) {
            links.push(link);
        }
    }
    links
}

/// Whether the file at `path` holds exactly `bytes`.
fn same_bytes_as(bytes: &[u8], path: &Path) -> bool {
    fs::metadata(path).is_ok_and(|m| m.is_file() && m.len() == bytes.len() as u64) && fs::read(path).is_ok_and(|b| b == bytes)
}

/// When a file was last written (its copy's date), for "newer" and "older".
fn modified(p: &Path) -> std::time::SystemTime {
    fs::metadata(p).and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH)
}
/// Whether two paths name the same file (the second may not exist yet).
pub(crate) fn same_file(a: &Path, b: &Path) -> bool {
    let canonical = |p: &Path| -> Option<PathBuf> {
        fs::canonicalize(p).ok().or_else(|| Some(fs::canonicalize(p.parent()?).ok()?.join(p.file_name()?)))
    };
    match (canonical(a), canonical(b)) {
        (Some(a), Some(b)) => a.as_os_str().eq_ignore_ascii_case(b.as_os_str()),
        _ => false,
    }
}

/// A plain message box (Windows' own look: it comes before any Bevel95 window exists).
#[cfg(not(test))]
fn message(text: &str, style: MESSAGEBOX_STYLE) -> i32 {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MB_SETFOREGROUND, MessageBoxW};
    let (text, title) = (wide(text), wide(NAME));
    // SAFETY: valid null-terminated strings.
    unsafe { MessageBoxW(null_mut(), text.as_ptr(), title.as_ptr(), style | MB_SETFOREGROUND) }
}

thread_local! {
    /// The tests' stand-in for the message boxes: what was said.
    #[cfg(test)]
    static SAID: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
    /// The tests: how often Setup came to the copy's open programs (`close_open_programs`).
    #[cfg(test)]
    static CLOSE_ASKED: Cell<u32> = const { Cell::new(0) };
}

/// The tests show no message box: what it would say is kept (`SAID`), as if OK was pressed.
#[cfg(test)]
fn message(text: &str, _style: MESSAGEBOX_STYLE) -> i32 {
    SAID.with(|s| s.borrow_mut().push(text.to_string()));
    windows_sys::Win32::UI::WindowsAndMessaging::IDOK
}

/// Writes a shortcut (.lnk) with Windows' own ShellLink object. COM must be initialized.
pub(crate) fn save_shortcut(link: &Path, target: &Path, arguments: &str, description: &str, dir: &Path) -> Result<(), String> {
    let mut shell_link: *mut c_void = null_mut();
    // SAFETY: CoCreateInstance with valid GUIDs and out-pointer; every method is called through
    // IShellLinkW's or IPersistFile's documented table, and both references are released.
    unsafe {
        let hr = CoCreateInstance(&ShellLink, null_mut(), CLSCTX_INPROC_SERVER, &IID_SHELL_LINK, &mut shell_link);
        if hr < 0 || shell_link.is_null() {
            return Err(format!("CoCreateInstance(ShellLink) 0x{hr:08X}"));
        }
        let set = |slot: usize, text: &str| {
            let text = wide(text);
            method::<SetText>(shell_link, slot)(shell_link, text.as_ptr())
        };
        let mut result = Ok(());
        for (slot, text, what) in [
            (SET_PATH, target.display().to_string(), "SetPath"),
            (SET_ARGUMENTS, arguments.to_string(), "SetArguments"),
            (SET_WORKING_DIRECTORY, dir.display().to_string(), "SetWorkingDirectory"),
            (SET_DESCRIPTION, description.to_string(), "SetDescription"),
        ] {
            let hr = set(slot, &text);
            if hr < 0 {
                result = Err(format!("{what} 0x{hr:08X}"));
            }
        }
        // Saved as a new file only: anything already under that name is never written over.
        if result.is_ok() {
            result = crate::file_ops::save_shell_link_new(shell_link, link);
        }
        release(shell_link);
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An outside review of 2026-12-12, finding 39: an art file whose header is the expected one but
    /// whose body was cut or damaged does not pass the check after the installer (the old check read
    /// the header's fingerprint only), so the old art files are kept and the bar is not started. A
    /// made-up art file in a scratch folder; nothing is installed.
    #[test]
    fn a_damaged_art_file_behind_a_good_header_does_not_pass() {
        use bevel_core::art_file::format;
        // Two pictures of 8 bytes each after the index (each entry: place and length).
        let mut contents: Vec<u8> = [32u64, 8, 40, 8].iter().flat_map(|v| v.to_le_bytes()).collect();
        contents.extend(1u8..=16);
        let good = format::file("test", 2, &contents);
        let expected = format::fingerprint(&contents);
        let check = |bytes: &[u8]| format::read(bytes, expected, 2).is_ok();
        let dir = std::env::temp_dir().join(format!("bevel95-art-check-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("art-test.bin");
        fs::write(&path, &good).unwrap();
        assert!(installed_art_fits(&path, check), "a good file");
        let mut damaged = good.clone();
        *damaged.last_mut().unwrap() ^= 0xFF;
        fs::write(&path, &damaged).unwrap();
        assert_eq!(format::fingerprint_in(&damaged), Some(expected), "its header is still the expected one (the old check passed)");
        assert!(!installed_art_fits(&path, check), "a damaged body");
        fs::write(&path, &good[..good.len() - 10]).unwrap();
        assert!(!installed_art_fits(&path, check), "a cut body");
        assert!(!installed_art_fits(&dir.join("none.bin"), check), "no file");
        let _ = fs::remove_dir_all(&dir);
    }

    /// Issue 6 and the review before 0.1.5 (B1): when Setup's own window cannot be shown, a first
    /// run is asked "Install?" (Yes installs with the defaults; since 2026-12-03 nothing else is
    /// offered after its No); every other answer, and a closed box (IDCANCEL, or 0 when the box
    /// itself fails), does nothing. Every question is Yes/No with No the default
    /// button. An update is offered for a newer copy only; a look that could not be made offers
    /// nothing (the bar could not draw either) but says where the log is.
    #[test]
    fn a_setup_that_cannot_be_shown_asks_plainly() {
        use windows_sys::Win32::UI::WindowsAndMessaging::{IDCANCEL, IDNO, MB_DEFBUTTON2};
        let asked = std::cell::RefCell::new(Vec::<(String, MESSAGEBOX_STYLE)>::new());
        // Answers the questions in turn with `ids` (and with No after them).
        let answering = |ids: &'static [i32]| {
            let asked = &asked;
            move |text: &str, style: MESSAGEBOX_STYLE| {
                let mut a = asked.borrow_mut();
                a.push((text.to_string(), style));
                ids.get(a.len() - 1).copied().unwrap_or(IDNO)
            }
        };
        let run = |kind: SetupKind, ids: &'static [i32]| {
            asked.borrow_mut().clear();
            let chosen = ask_plainly(kind, answering(ids));
            (chosen, asked.borrow().len())
        };
        let first = SetupKind::FirstRun;
        assert_eq!(run(first, &[IDYES]), (Some(SetupChoice::Install), 1), "Yes to Install: installed, nothing more asked");
        // Since 2026-12-03 no portable copy is offered after the No (the portable zip is one).
        assert_eq!(run(first, &[IDNO, IDYES]), (None, 1), "No: nothing, and nothing more asked");
        assert_eq!(run(first, &[IDCANCEL]), (None, 1), "the box closed: nothing");
        assert_eq!(run(first, &[0]), (None, 1), "the box failed: nothing");
        let newer = SetupKind::OtherCopy { age: Age::Newer, can_run: false };
        assert_eq!(run(newer, &[IDYES]), (Some(SetupChoice::Update), 1));
        assert_eq!(run(newer, &[IDNO]), (None, 1));
        assert_eq!(run(newer, &[IDCANCEL]), (None, 1));
        assert_eq!(run(SetupKind::OtherCopy { age: Age::Older, can_run: false }, &[IDYES]), (None, 1), "an older copy: nothing offered");
        // The same build over a copy that is not whole: offered as a repair (finding 8).
        assert_eq!(run(SetupKind::OtherCopy { age: Age::Same, can_run: false }, &[IDYES]), (Some(SetupChoice::Update), 1));
        assert!(asked.borrow()[0].0.contains("Repair the installed"), "{}", asked.borrow()[0].0);
        // Every question: Yes or No only, No pressed by Enter; the words say what each does.
        let check = || {
            for (text, style) in asked.borrow().iter() {
                // The button set is the style's lowest four bits (MB_TYPEMASK).
                assert!(style & 0xF == MB_YESNO && style & 0xF00 == MB_DEFBUTTON2, "{text}");
                assert!(text.contains("Yes:") && text.contains("No: nothing"), "{text}");
            }
        };
        run(first, &[IDNO]);
        check();
        run(newer, &[IDNO]);
        check();
    }

    /// The one file started again while that very build runs tells so (the owner, 2026-11-18):
    /// the bar running is told by its window's program file. Only read: a file elsewhere is never
    /// the running bar; and when a bar runs on this PC, its own file is.
    #[test]
    fn the_running_bar_is_told_by_its_file() {
        let elsewhere = std::env::temp_dir().join(format!("bevel95-not-running-{}", std::process::id())).join("bevel95.exe");
        assert!(!running_bar_is(&elsewhere));
        let class = wide(bar::BAR_CLASS);
        // SAFETY: a valid class name.
        let window = unsafe { FindWindowW(class.as_ptr(), std::ptr::null()) };
        let file = if window.is_null() { String::new() } else { crate::window_list::program_path(window) };
        if !file.is_empty() {
            assert!(running_bar_is(Path::new(&file)), "the running bar's own file");
        }
        assert_eq!(bevel_core::setup::already_running("0.1.0"), "Bevel95 0.1.0 is already installed and running.");
        say_in_look(Era::Win2000, Depth::TrueColor, "said");
        assert_eq!(SAID.with(|s| s.borrow().last().cloned()), Some("said".to_string()));
    }

    /// The owner, 2026-12-03: Setup no longer makes portable copies. The one file in a portable
    /// copy's folder runs only when it IS that copy's bar (named bevel95.exe by an earlier Setup's
    /// Portable, with all its programs beside it); any other one file there changes nothing and
    /// says how a portable copy is updated (`PORTABLE_COPY_HERE`).
    #[test]
    fn the_one_file_in_a_portable_folder_runs_only_as_that_copys_bar() {
        let root = std::env::temp_dir().join(format!("bevel95-portable-one-file-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let programs: Vec<(&str, &[u8])> = start_menu::companions().map(|(_, f)| (f, b"MZ".as_slice())).collect();
        let packed = package::pack(b"MZ bar", &programs);
        let downloaded = root.join("Bevel95-0.1.10.exe");
        let renamed = root.join("bevel95.exe");
        fs::write(&downloaded, &packed).unwrap();
        fs::write(&renamed, &packed).unwrap();
        // Without its programs beside it, neither runs as the copy's bar.
        assert!(!one_file_is_the_portable_bar(&downloaded) && !one_file_is_the_portable_bar(&renamed));
        fs::create_dir_all(root.join("programs")).unwrap();
        for (file, bytes) in &programs {
            fs::write(root.join("programs").join(file), bytes).unwrap();
        }
        assert!(one_file_is_the_portable_bar(&renamed), "the one file renamed bevel95.exe with its programs: that copy's bar");
        assert!(!one_file_is_the_portable_bar(&downloaded), "a downloaded one file beside a portable copy: it changes nothing");
        assert!(bevel_core::setup::PORTABLE_COPY_HERE.contains("unzip the new portable zip"));
        fs::remove_dir_all(&root).unwrap();
    }

    /// An outside review of 2026-11-18: the one file never runs as a bar without its programs.
    /// A failed Install says nothing was changed and does not run it (it said "It runs from where
    /// it is" and ran a bar without programs); a copy as built keeps that way. Without Setup (a
    /// portable folder, a PC set up before Setup) the one file runs only with its programs beside
    /// it. Tried on a scratch folder under private\probes\codex2 whose writing is denied.
    #[test]
    fn the_one_file_never_runs_as_a_bar_after_a_failed_setup() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..\\..\\private\\probes\\codex2\\unit\\Bevel95 test setup");
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let program = |file: &'static str| Program { name: file, file, bytes: b"MZ".to_vec(), date: std::time::SystemTime::now() };
        let programs: Vec<(&str, &[u8])> = start_menu::companions().map(|(_, f)| (f, b"MZ".as_slice())).collect();
        // Without Setup: the one file alone does not run; with its programs beside it, it does; a
        // copy as built alone as before.
        let one = root.join("Bevel95-test.exe");
        fs::write(&one, package::pack(b"MZ bar", &programs)).unwrap();
        let built = root.join("Bevel95 test built.exe");
        fs::write(&built, b"MZ as built").unwrap();
        assert!(is_one_file(&one) && !is_one_file(&built));
        assert!(!runs_without_setup(&one), "the one file without its programs: Setup shows");
        assert!(runs_without_setup(&built), "a copy as built: as before");
        fs::create_dir_all(root.join("programs")).unwrap();
        for (file, bytes) in &programs {
            fs::write(root.join("programs").join(file), bytes).unwrap();
        }
        assert!(runs_without_setup(&one), "its programs beside it: it runs");
        // A failed Install into a folder whose writing is denied.
        let dir = root.join("Bevel95 test denied");
        fs::create_dir_all(&dir).unwrap();
        let icacls = |args: &[&str]| {
            let ok = bevel_winkit::quiet::command(bevel_winkit::shell::system_program("icacls.exe")).arg(&dir).args(args).stdout(std::process::Stdio::null()).status();
            assert!(ok.is_ok_and(|s| s.success()), "icacls {args:?}");
        };
        icacls(&["/deny", "*S-1-1-0:(WD,AD)"]);
        let denied = fs::File::create_new(dir.join("Bevel95 test probe.txt")).is_err();
        let mut results = Vec::new();
        if denied {
            // (Only with the writing really denied: else Install would go on to the desktop's
            // shortcuts and the registry.)
            for packed in [true, false] {
                let bundle = Bundle { bar: b"MZ bar".to_vec(), programs: start_menu::companions().map(|(_, f)| program(f)).collect(), art: None, restore: None, packed };
                SAID.with(|s| s.borrow_mut().clear());
                let runs = install(&one, &bundle, &dir);
                results.push((packed, runs, SAID.with(|s| s.borrow().clone()), fs::read_dir(&dir).map(|d| d.count()).unwrap_or(99)));
            }
        }
        icacls(&["/remove:d", "*S-1-1-0"]);
        assert!(denied, "the scratch folder's writing was denied");
        for (packed, runs, said, files) in results {
            assert_eq!(files, 0, "nothing was written");
            assert_eq!(said.len(), 1);
            if packed {
                assert!(!runs, "the one file does not run as a bar");
                assert!(said[0].ends_with("Nothing was changed.") && !said[0].contains("runs from where it is"), "{}", said[0]);
            } else {
                assert!(runs, "a copy as built runs from where it is, as before");
                assert!(said[0].ends_with("It runs from where it is."));
            }
        }
        // Setup's other ways out for the one file: a message, no bar; a copy as built: as before.
        let bundle = |packed| Bundle { bar: Vec::new(), programs: Vec::new(), art: None, restore: None, packed };
        SAID.with(|s| s.borrow_mut().clear());
        assert!(!not_started_here(&bundle(true), "Bevel95 Setup could not be shown.\n\nNothing was changed."));
        assert!(not_started_here(&bundle(false), "not said"));
        assert_eq!(SAID.with(|s| s.borrow().clone()), ["Bevel95 Setup could not be shown.\n\nNothing was changed."]);
        let _ = fs::remove_dir_all(&root);
    }

    /// Every data file named in the source of the bar and its programs is one that Remove
    /// deletes (programs.txt and programs.old.txt were missing, so the folder stayed), and
    /// docs/files.md (the list that was the README's "Files it uses" until 0.1.8) names each of
    /// them.
    #[test]
    fn remove_knows_every_data_file() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut dirs = vec![root.join("platform/win/src"), root.join("platform/winkit/src")];
        dirs.extend(fs::read_dir(root.join("programs")).unwrap().flatten().map(|e| e.path().join("src")));
        let mut named = std::collections::BTreeSet::new();
        while let Some(dir) = dirs.pop() {
            for entry in fs::read_dir(&dir).into_iter().flatten().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    dirs.push(path);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    let text = fs::read_to_string(&path).unwrap();
                    // Each string of plain letters that ends in .txt or .log.
                    for end in [".txt\"", ".log\""] {
                        for (at, _) in text.match_indices(end) {
                            let before = &text[..at];
                            let start = before.rfind(|c: char| !(c.is_ascii_alphanumeric() || "-_.".contains(c)));
                            if let Some(start) = start.filter(|&s| before[s..].starts_with('"')) {
                                named.insert(text[start + 1..at + end.len() - 1].to_string());
                            }
                        }
                    }
                }
            }
        }
        // Not data files: a shortcut's target in a test, and the end of "bevel95.old.log"
        // (the log is renamed with that extension), and the extension of the desktop's New Text
        // Document; and a live test's record (`winkit::elevate`), written only by a scratch portable
        // copy, never by an installed one.
        for other in ["notes.txt", "old.log", ".txt", "elevation-test.txt"] {
            named.remove(other);
        }
        assert!(named.contains("programs.txt") && named.contains("programs.old.txt"), "{named:?}");
        let missing: Vec<&String> = named.iter().filter(|name| !DATA_FILES.contains(&name.as_str())).collect();
        assert!(missing.is_empty(), "Remove would leave {missing:?} behind");
        let list = fs::read_to_string(root.join("docs/files.md")).unwrap();
        for name in DATA_FILES {
            assert!(list.contains(&format!("`{name}`")), "docs/files.md does not name {name}");
        }
        // The state files whose save leftovers are cleared are all Bevel95's own data files.
        for own in state_file::OWN_FILES {
            assert!(DATA_FILES.contains(&own), "{own} is cleared after a save but not in Remove's list");
        }
    }

    /// Remove's wait for the bar and its watchdog, on a throwaway program: a copy of cmd.exe in
    /// a scratch folder, started twice (one ends after about a second, one stays until ended),
    /// stands for the installed bevel95.exe.
    #[test]
    fn the_browser_s_data_is_named_in_the_question_and_goes_only_when_asked() {
        // Brief 124, R6: the question names what the folder holds; an open browser (its program
        // running from the copy's programs folder) is seen; the folder, once the yes is given, goes
        // whole, and an absent one is no fault.
        let dir = std::env::temp_dir().join(format!("bevel95-web-data-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("programs")).unwrap();
        let q = web_data_question(&dir);
        for words in ["Web data", "history", "cookies", "signed in", "cache", "Yes deletes it", "No keeps it"] {
            assert!(q.contains(words), "{words}");
        }
        assert!(!browser_open(&dir), "no browser: nothing open");
        let system = PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join(r"System32\cmd.exe");
        let browser = dir.join("programs").join("explorer-web.exe");
        fs::copy(&system, &browser).unwrap();
        let mut running = bevel_winkit::quiet::command(&browser).args(["/c", "ping -n 30 127.0.0.1 >nul"]).spawn().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(150));
        assert!(browser_open(&dir), "a window of it open: Remove refuses");
        running.kill().unwrap();
        let _ = running.wait();
        assert!(!browser_open(&dir));
        let web = dir.join(WEB_DATA);
        fs::create_dir_all(web.join("EBWebView").join("Default")).unwrap();
        fs::write(web.join("EBWebView").join("Default").join("History"), b"made up").unwrap();
        remove_web_data(&web).unwrap();
        assert!(!web.exists());
        remove_web_data(&web).unwrap();
        let _ = fs::remove_dir_all(&dir);
    }

    /// Brief 130: Remove's last deletions leave nothing behind. The stand-in log writes into the
    /// folder's own bevel95.log, as the real log of an installed copy does: with Yes to the web
    /// browser's data the folder is empty afterwards (before, the line about Web data came after the
    /// log file was deleted and made it again); with No only Web data stays.
    #[test]
    fn remove_logs_nothing_after_the_log_file_goes() {
        for take in [true, false] {
            let dir = std::env::temp_dir().join(format!("bevel95-clear-data-test-{}-{take}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(dir.join(WEB_DATA).join("EBWebView")).unwrap();
            fs::write(dir.join(WEB_DATA).join("EBWebView").join("History"), b"made up").unwrap();
            for name in ["bevel95.log", "settings.txt", "folders.txt", "update-check.txt"] {
                fs::write(dir.join(name), b"x\n").unwrap();
            }
            let log_file = dir.join("bevel95.log");
            let mut lines = Vec::new();
            let mut log = |line: &str| {
                use std::io::Write;
                let mut f = fs::OpenOptions::new().create(true).append(true).open(&log_file).unwrap();
                writeln!(f, "{line}").unwrap();
                lines.push(line.to_string());
            };
            let mut errors = Vec::new();
            clear_data(&dir, true, take, &[], &mut errors, &mut log);
            assert!(errors.is_empty(), "{errors:?}");
            assert_eq!(lines.len(), 1, "the answer about Web data is logged once");
            let left: Vec<String> = fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
            if take {
                assert!(left.is_empty(), "Yes: the folder is empty and can go: {left:?}");
            } else {
                assert_eq!(left, [WEB_DATA], "No: only the web browser's data stays");
            }
            let _ = fs::remove_dir_all(&dir);
        }
    }

    /// Remove with a record of Windows' taskbar setting that could not be put back (the audit of
    /// 2026-12-02, finding 1): the record stays, everything else goes; the words say what to do.
    /// (The restore itself is tested through the seam in `explorer::tests`, never on Windows'
    /// own taskbar.)
    #[test]
    fn remove_keeps_a_record_it_could_not_put_back() {
        let dir = std::env::temp_dir().join(format!("bevel95-kept-record-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        for name in [RECORD, "settings.txt", "bevel95.log"] {
            fs::write(dir.join(name), b"0\n").unwrap();
        }
        let mut errors = Vec::new();
        clear_data(&dir, false, false, &[RECORD], &mut errors, &mut |_| {});
        assert!(errors.is_empty(), "{errors:?}");
        let left: Vec<String> = fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        assert_eq!(left, [RECORD]);
        assert!(DATA_FILES.contains(&RECORD));
        let words = kept_record_words(&dir, false);
        assert!(words.contains("Taskbar behaviors") && words.contains("untick"), "{words}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn remove_waits_for_other_copies() {
        use std::time::{Duration, Instant};
        let dir = std::env::temp_dir().join(format!("bevel95-wait-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let system = PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join(r"System32\cmd.exe");
        let copy = dir.join("waittest.exe");
        fs::copy(&system, &copy).unwrap();
        // Upper bounds on the clock only on request (BEVEL95_TIMED=1): a busy PC must not fail the
        // default run (brief 104); the lower bound cannot be broken by a slow PC and stays.
        let timed = std::env::var_os("BEVEL95_TIMED").is_some();
        // Nothing runs it yet: no wait at all.
        let start = Instant::now();
        assert!(wait_for_copies(&copy, std::process::id(), Duration::from_secs(5)).is_empty());
        assert!(!timed || start.elapsed() < Duration::from_millis(500));
        // A copy that ends by itself after about a second is waited for.
        let mut short = bevel_winkit::quiet::command(&copy).args(["/c", "ping -n 2 127.0.0.1 >nul"]).spawn().unwrap();
        std::thread::sleep(Duration::from_millis(100));
        let start = Instant::now();
        assert!(wait_for_copies(&copy, std::process::id(), Duration::from_secs(5)).is_empty());
        assert!(short.try_wait().unwrap().is_some(), "the wait returned before the copy ended");
        assert!(!timed || start.elapsed() < Duration::from_secs(4));
        // One that does not end: the wait stops at its limit and names the one that still runs;
        // the one named as the exception is not waited for.
        let mut long = bevel_winkit::quiet::command(&copy).args(["/c", "ping -n 30 127.0.0.1 >nul"]).spawn().unwrap();
        std::thread::sleep(Duration::from_millis(100));
        let start = Instant::now();
        let still = wait_for_copies(&copy, std::process::id(), Duration::from_millis(700));
        assert_eq!(still, [long.id()]);
        let took = start.elapsed();
        assert!(took >= Duration::from_millis(650) && (!timed || took < Duration::from_secs(3)), "{took:?}");
        // It is not finishing a file job (it holds no such mark): Setup says it did not end, never
        // that a copy or move of files is being finished (the second safety review of 2026-11-18,
        // B1). A process with the mark (this test's own) is finishing one.
        assert_eq!(still_running_message(&still, true), STILL_RUNNING_UPDATE);
        assert_eq!(still_running_message(&still, false), STILL_RUNNING_REMOVE);
        bevel_winkit::jobs::mark_finishing();
        let with_mark = [long.id(), std::process::id()];
        assert_eq!(still_running_message(&with_mark, true), STILL_FINISHING_UPDATE);
        assert_eq!(still_running_message(&with_mark, false), STILL_FINISHING_REMOVE);
        let start = Instant::now();
        assert!(wait_for_copies(&copy, long.id(), Duration::from_secs(5)).is_empty());
        assert!(!timed || start.elapsed() < Duration::from_millis(500));
        // Another program's file of the same name elsewhere is not ours.
        let other = dir.join("other");
        fs::create_dir_all(&other).unwrap();
        assert!(wait_for_copies(&other.join("waittest.exe"), std::process::id(), Duration::from_millis(300)).is_empty());
        long.kill().unwrap();
        long.wait().unwrap();
        let _ = short.wait();
        fs::remove_dir_all(&dir).unwrap();
    }

    /// Once Setup closed the copy's open programs, no failure says that nothing was changed: every
    /// such message says the programs were closed and nothing else was (the review of 2026-12-03,
    /// finding 1). Without programs closed, the words are as they were.
    #[test]
    fn a_failure_after_closing_programs_says_they_were_closed() {
        let replace = format!("{NAME} could not replace\nC:\\x\n(e).\n\nNothing was changed.");
        for text in [STILL_FINISHING_UPDATE, STILL_FINISHING_REMOVE, STILL_RUNNING_UPDATE, STILL_RUNNING_REMOVE, BROWSER_OPEN_REMOVE, OTHER_BAR_REMOVE, &replace] {
            assert!(text.contains("Nothing was changed.") || text.contains("Nothing was removed."), "{text}");
            assert_eq!(after_closing(text, false), text);
            let said = after_closing(text, true);
            assert!(!said.contains("Nothing was"), "{said}");
            assert!(said.contains("Setup closed Bevel95's open programs"), "{said}");
        }
        assert!(after_closing(STILL_RUNNING_UPDATE, true).contains("nothing else was changed."));
        assert!(after_closing(STILL_RUNNING_REMOVE, true).contains("but nothing was removed."));
    }

    /// Update writes the new files before it comes to the open programs: when that fails, no
    /// program is asked about or closed, and "Nothing was changed." is true (the review of
    /// 2026-12-03, finding 1).
    #[test]
    fn update_closes_no_program_when_writing_fails() {
        let dir = std::env::temp_dir().join(format!("bevel95-update-stage-first-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        // "programs" is a file here: nothing can be written into it.
        fs::write(dir.join("programs"), b"not a folder").unwrap();
        let bundle = Bundle {
            bar: b"MZ bar".to_vec(),
            programs: start_menu::companions().map(|(name, file)| Program { name, file, bytes: format!("MZ {file}").into_bytes(), date: std::time::SystemTime::UNIX_EPOCH }).collect(),
            art: None,
            restore: None,
            packed: true,
        };
        SAID.with(|s| s.borrow_mut().clear());
        let asked = CLOSE_ASKED.with(Cell::get);
        assert!(!update(&bundle, &dir));
        assert_eq!(CLOSE_ASKED.with(Cell::get), asked, "the open programs were never come to");
        let said = SAID.with(|s| s.borrow().clone());
        assert!(said.len() == 1 && said[0].contains("could not write the new version") && said[0].ends_with("Nothing was changed."), "{said:?}");
        assert!(!dir.join(package::BAR).exists(), "nothing was left behind");
        fs::remove_dir_all(&dir).unwrap();
    }

    /// A removal's world for the tests: answers in turn (then OK), and what was done outside the
    /// folder, in order.
    struct Fake {
        answers: Vec<i32>,
        asked: Vec<String>,
        close: crate::setup_close::Outcome,
        open: Vec<&'static str>,
        browser: bool,
        bar_ran: bool,
        left: Vec<u32>,
        other: bool,
        restored: crate::explorer::Restored,
        shortcuts: Vec<PathBuf>,
        done: Vec<&'static str>,
    }

    impl Fake {
        fn new(answers: &[i32]) -> Fake {
            Fake {
                answers: answers.to_vec(),
                asked: Vec::new(),
                close: crate::setup_close::Outcome::GoOn { closed: false },
                open: Vec::new(),
                browser: false,
                bar_ran: true,
                left: Vec::new(),
                other: false,
                restored: crate::explorer::Restored::PutBack,
                shortcuts: Vec::new(),
                done: Vec::new(),
            }
        }
    }

    impl Removing for Fake {
        fn ask(&mut self, text: &str, _style: MESSAGEBOX_STYLE) -> i32 {
            self.asked.push(text.to_string());
            if self.answers.is_empty() { windows_sys::Win32::UI::WindowsAndMessaging::IDOK } else { self.answers.remove(0) }
        }
        fn close_programs(&mut self, _dir: &Path) -> crate::setup_close::Outcome {
            self.done.push("asked about the open programs");
            self.close
        }
        fn open_programs(&mut self, _dir: &Path) -> Vec<&'static str> {
            self.open.clone()
        }
        fn browser_open(&mut self, _dir: &Path) -> bool {
            self.browser
        }
        fn close_bar(&mut self, _installed: &Path) -> bool {
            self.done.push("closed the bar");
            self.bar_ran
        }
        fn copies_left(&mut self, _installed: &Path) -> Vec<u32> {
            self.left.clone()
        }
        fn start_bar(&mut self, _installed: &Path, _dir: &Path) {
            self.done.push("started the bar");
        }
        fn other_bar(&mut self) -> bool {
            self.other
        }
        fn restore(&mut self, _dir: &Path) -> crate::explorer::Restored {
            self.done.push("restored");
            self.restored
        }
        fn start_with_windows_off(&mut self, _installed: &Path) {
            self.done.push("start with Windows off");
        }
        fn remove_entry(&mut self, _dir: &Path) {
            self.done.push("entry removed");
        }
        fn own_shortcuts(&mut self, _installed: &Path) -> Vec<PathBuf> {
            self.shortcuts.clone()
        }
        fn log(&mut self, _line: &str) {}
    }

    /// A scratch installed copy: the programs, the art files, data files, a taskbar record, Web data,
    /// Mail, a file of the person's own (`mine`), and a desktop shortcut standing for Bevel95's own.
    fn scratch_copy(name: &str, mine: bool) -> (PathBuf, PathBuf) {
        let root = std::env::temp_dir().join(format!("bevel95-remove-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let dir = root.join("Bevel95");
        fs::create_dir_all(dir.join("programs")).unwrap();
        fs::create_dir_all(dir.join(WEB_DATA).join("EBWebView")).unwrap();
        fs::create_dir_all(dir.join(MAIL_DATA).join("Inbox")).unwrap();
        fs::create_dir_all(root.join("Desktop")).unwrap();
        for file in [package::BAR, package::ART, "bevel95.old.0123456789abcdef.dat", UNINSTALLER, UNINSTALLER_DATA] {
            fs::write(dir.join(file), b"MZ").unwrap();
        }
        for (_, file) in start_menu::companions() {
            fs::write(dir.join("programs").join(file), b"MZ").unwrap();
        }
        for file in ["settings.txt", "minefield.txt", "bevel95.log", RECORD, "windows-taskbar-seen.txt"] {
            fs::write(dir.join(file), b"x\n").unwrap();
        }
        fs::write(dir.join(WEB_DATA).join("EBWebView").join("History"), b"made up").unwrap();
        fs::write(dir.join(MAIL_DATA).join("Inbox").join("1.mail"), b"made up").unwrap();
        if mine {
            fs::write(dir.join("mine.doc"), b"the person's own").unwrap();
        }
        fs::write(root.join("Desktop").join("Bevel95.lnk"), b"link").unwrap();
        (root, dir)
    }

    fn names_in(dir: &Path) -> Vec<String> {
        let mut n: Vec<String> = fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        n.sort();
        n
    }

    /// Remove's decisions (decisions.md, "Bevel95 Setup": Inno Setup's uninstaller removes the files),
    /// through the seam: every No and Cancel removes nothing and closes no bar; a bar finishing a file
    /// job stops it (the bar started again); the browser open stops it; for the uninstaller the program
    /// files and Inno's own stay (it deletes them), Bevel95's data, shortcuts and Start with Windows go,
    /// the entry is left for it; the person's own file stays, and with it the folder.
    #[test]
    fn remove_asks_before_anything_and_leaves_the_program_files_to_the_uninstaller() {
        use crate::setup_close::Outcome;
        use windows_sys::Win32::UI::WindowsAndMessaging::IDNO;
        let everything = |dir: &Path| (names_in(dir), names_in(&dir.join("programs")));
        // No to Remove's question: nothing at all.
        let (root, dir) = scratch_copy("no", true);
        let before = everything(&dir);
        let mut w = Fake::new(&[IDNO]);
        assert_eq!(remove_with(&mut w, &dir, false, ProgramFiles::ForTheUninstaller), Removal::Cancelled);
        assert_eq!(w.asked.len(), 1);
        assert!(w.asked[0].starts_with("Remove Bevel95 from this computer?"));
        assert!(w.done.is_empty(), "{:?}", w.done);
        assert_eq!(everything(&dir), before);
        // Cancel at the open programs: nothing removed, no bar closed.
        let mut w = Fake::new(&[IDYES]);
        w.close = Outcome::Cancelled;
        assert_eq!(remove_with(&mut w, &dir, false, ProgramFiles::ForTheUninstaller), Removal::Cancelled);
        assert_eq!(w.done, ["asked about the open programs"]);
        assert_eq!(everything(&dir), before);
        // The browser open: stopped, said, nothing removed.
        let mut w = Fake::new(&[IDYES]);
        w.browser = true;
        assert_eq!(remove_with(&mut w, &dir, false, ProgramFiles::ForTheUninstaller), Removal::Stopped);
        assert_eq!(w.asked.last().unwrap(), BROWSER_OPEN_REMOVE);
        assert!(!w.done.contains(&"closed the bar"));
        assert_eq!(everything(&dir), before);
        // The old bar still finishing a file job (it holds the mark): stopped after the questions, the
        // bar it closed started again, nothing removed, the programs' closing said.
        bevel_winkit::jobs::mark_finishing();
        let mut w = Fake::new(&[IDYES, IDYES, IDYES]);
        w.close = Outcome::GoOn { closed: true };
        w.left = vec![std::process::id()];
        assert_eq!(remove_with(&mut w, &dir, false, ProgramFiles::ForTheUninstaller), Removal::Stopped);
        assert_eq!(w.done, ["asked about the open programs", "closed the bar", "started the bar"]);
        assert_eq!(w.asked.last().unwrap(), &after_closing(STILL_FINISHING_REMOVE, true));
        assert_eq!(everything(&dir), before);
        // Another copy's bar: stopped, nothing removed.
        let mut w = Fake::new(&[IDYES]);
        w.other = true;
        assert_eq!(remove_with(&mut w, &dir, false, ProgramFiles::ForTheUninstaller), Removal::Stopped);
        assert_eq!(everything(&dir), before);
        // Yes, No to the web browser's data, Yes to the mailbox: for the uninstaller.
        let mut w = Fake::new(&[IDYES, IDNO, IDYES]);
        w.shortcuts = vec![root.join("Desktop").join("Bevel95.lnk")];
        let Removal::Done { head, notes, warn } = remove_with(&mut w, &dir, false, ProgramFiles::ForTheUninstaller) else { panic!() };
        assert_eq!(w.asked.len(), 3, "{:?}", w.asked);
        assert!(w.asked[1].contains("Web data") && w.asked[2].contains("play mailbox"));
        assert_eq!(w.done, ["asked about the open programs", "closed the bar", "restored", "start with Windows off"], "no entry: the uninstaller removes it last");
        assert_eq!(head, "Bevel95 was removed from this computer.");
        assert!(notes.contains("\"Web data\") was kept") && !notes.contains("mailbox"), "{notes}");
        assert!(!warn);
        let mut kept = vec![package::ART, package::BAR, "bevel95.old.0123456789abcdef.dat", "mine.doc", "programs", UNINSTALLER_DATA, UNINSTALLER, WEB_DATA];
        kept.sort();
        assert_eq!(names_in(&dir), kept, "the program files and Inno's are the uninstaller's to delete");
        assert_eq!(names_in(&dir.join("programs")).len(), start_menu::companions().count());
        assert!(names_in(&root.join("Desktop")).is_empty(), "Bevel95's own shortcut went");
        // What the uninstaller is told for its end.
        let said = uninstall_answer(&head, &notes, warn).lines;
        assert_eq!(said[0], "prepared", "only this job's answer counts (S1)");
        assert_eq!(said[1], "done Bevel95 was removed from this computer.");
        assert!(said[2].starts_with("say The web browser's data") && !said.contains(&"warn".to_string()), "{said:?}");
        fs::remove_dir_all(&root).unwrap();
    }

    /// Remove without an uninstaller (a copy installed by 0.1.12 or 0.1.13, Bevel95's own Setup, or
    /// tools\install.ps1): the program files go too and the entry, but never the running program
    /// itself: the installed program says its own file is left and its folder can be deleted. Another
    /// program (a one file's Setup) removes bevel95.exe and the folder.
    #[test]
    fn remove_without_an_uninstaller_never_deletes_the_running_program() {
        for here_installed in [true, false] {
            let (root, dir) = scratch_copy(&format!("here-{here_installed}"), false);
            fs::remove_file(dir.join(UNINSTALLER)).unwrap();
            fs::remove_file(dir.join(UNINSTALLER_DATA)).unwrap();
            let mut w = Fake::new(&[IDYES, IDYES, IDYES]);
            let Removal::Done { head, notes, warn } = remove_with(&mut w, &dir, false, ProgramFiles::Here { here_installed }) else { panic!() };
            assert!(w.done.contains(&"entry removed"));
            assert!(notes.is_empty() && !warn, "{notes}");
            if here_installed {
                assert_eq!(names_in(&dir), [package::BAR], "only the running program is left");
                assert!(head.contains("all but its own program file") && head.contains("its folder opens"), "{head}");
            } else {
                assert!(!dir.exists(), "{:?}", names_in(&dir));
                assert_eq!(head, "Bevel95 was removed from this computer.");
            }
            fs::remove_dir_all(&root).unwrap();
        }
    }

    /// A silent removal (the uninstaller's /VERYSILENT): asks and says nothing; with a program of the
    /// copy open it removes nothing (the uninstaller then ends with a failure); otherwise it keeps the
    /// person's data files and folders (their questions' No) and removes the log and the taskbar's
    /// per-user files. A record that could not be put back is kept, and said.
    #[test]
    fn a_silent_removal_asks_nothing_and_keeps_the_persons_data() {
        let (root, dir) = scratch_copy("silent", false);
        let mut w = Fake::new(&[]);
        w.open = vec!["Calculator"];
        assert_eq!(remove_with(&mut w, &dir, true, ProgramFiles::ForTheUninstaller), Removal::Stopped);
        assert!(w.asked.is_empty() && w.done.is_empty(), "{:?} {:?}", w.asked, w.done);
        let mut w = Fake::new(&[]);
        assert!(matches!(remove_with(&mut w, &dir, true, ProgramFiles::ForTheUninstaller), Removal::Done { .. }));
        assert!(w.asked.is_empty(), "{:?}", w.asked);
        assert!(!w.done.contains(&"asked about the open programs"));
        let names = names_in(&dir);
        for kept in ["settings.txt", "minefield.txt", WEB_DATA, MAIL_DATA] {
            assert!(names.contains(&kept.to_string()), "{kept}: {names:?}");
        }
        for gone in ["bevel95.log", RECORD, "windows-taskbar-seen.txt"] {
            assert!(!names.contains(&gone.to_string()), "{gone}");
        }
        fs::remove_dir_all(&root).unwrap();
        // A record that could not be put back stays, and the words say what to do by hand.
        let (root, dir) = scratch_copy("kept-record", false);
        let mut w = Fake::new(&[IDYES, IDYES, IDYES]);
        w.restored = crate::explorer::Restored::Kept { why: crate::explorer::Kept::NoTaskbar, autohide: false };
        let Removal::Done { notes, warn, .. } = remove_with(&mut w, &dir, false, ProgramFiles::ForTheUninstaller) else { panic!() };
        assert!(warn && notes.contains("Taskbar behaviors"), "{notes}");
        assert!(dir.join(RECORD).exists());
        fs::remove_dir_all(&root).unwrap();
    }

    /// Remove's own question: Yes or No, No the default (the review of 2026-12-03, finding 8).
    #[test]
    fn removes_question_defaults_to_no() {
        use windows_sys::Win32::UI::WindowsAndMessaging::MB_DEFBUTTON2;
        assert_eq!(REMOVE_QUESTION & 0xF, MB_YESNO);
        assert_eq!(REMOVE_QUESTION & 0xF00, MB_DEFBUTTON2);
    }

    #[test]
    fn shortcuts_are_written() {
        audio::init();
        let dir = std::env::temp_dir().join(format!("bevel95-shortcut-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let link = dir.join("Exit Bevel95 - Return to Windows 11.lnk");
        let target = std::env::current_exe().unwrap();
        save_shortcut(&link, &target, "--restore", "test", &dir).unwrap();
        let bytes = fs::read(&link).unwrap();
        assert!(is_exit_link(&link, &target), "read back as the exit shortcut");
        assert_eq!(link_to(&link, &target).as_deref(), Some("--restore"));
        fs::remove_dir_all(&dir).unwrap();
        // a shell link header, and the arguments stored as Unicode text
        assert_eq!(bytes[0], 0x4C);
        let arguments: Vec<u8> = "--restore".encode_utf16().flat_map(u16::to_le_bytes).collect();
        assert!(bytes.windows(arguments.len()).any(|w| w == arguments));
    }

    /// The exit shortcut starts restore-taskbar.exe (2026-12-06) when the copy has it: a fresh
    /// desktop gets the new form; an update over an install with the earlier form (`bevel95.exe
    /// --restore`) rewrites it in place; a shortcut of that name pointing elsewhere stays byte for
    /// byte; Remove finds either form when it points at this copy and no other; a copy without the
    /// program keeps the earlier form. All on scratch folders.
    #[test]
    fn the_exit_shortcut_starts_restore_taskbar_in_both_forms() {
        use bevel_core::own_shortcuts::RESTORE_PROGRAM;
        audio::init();
        let root = std::env::temp_dir().join(format!("bevel95-restore-shortcut-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let (desktop, dir) = (root.join("Desktop"), root.join("Installed"));
        fs::create_dir_all(&desktop).unwrap();
        fs::create_dir_all(&dir).unwrap();
        let installed = dir.join("bevel95.exe");
        let restore = dir.join(RESTORE_PROGRAM);
        fs::write(&installed, b"MZ installed").unwrap();
        let elsewhere = root.join("Elsewhere");
        fs::create_dir_all(&elsewhere).unwrap();
        fs::write(elsewhere.join(RESTORE_PROGRAM), b"MZ another copy's").unwrap();
        let eleven = desktop.join("Exit Bevel95 - Return to Windows 11.lnk");
        let clear = || {
            for e in fs::read_dir(&desktop).unwrap().flatten() {
                fs::remove_file(e.path()).unwrap();
            }
        };
        // A copy without restore-taskbar.exe: the earlier form, as before.
        assert_eq!(shortcut_for(&installed, "--restore"), (installed.clone(), "--restore"));
        make_shortcuts_on(&desktop, &installed, &dir, Some(26200));
        assert!(is_old_exit_link(&eleven, &installed));
        // With it: a fresh desktop gets the new form.
        fs::write(&restore, b"MZ restore").unwrap();
        clear();
        assert_eq!(shortcut_for(&installed, "--restore"), (restore.clone(), ""));
        assert_eq!(shortcut_for(&installed, ""), (installed.clone(), ""), "the start shortcut is the bar's");
        make_shortcuts_on(&desktop, &installed, &dir, Some(26200));
        assert_eq!(link_to(&eleven, &restore).as_deref(), Some(""));
        assert!(is_exit_link(&eleven, &installed) && !is_old_exit_link(&eleven, &installed));
        assert_eq!(own_links_on(&desktop, &installed, Some(26200)), [desktop.join("Bevel95.lnk"), eleven.clone()]);
        // An update over the earlier form: rewritten in place, one exit shortcut, a second run changes nothing.
        clear();
        save_shortcut(&desktop.join("Bevel95.lnk"), &installed, "", "old", &dir).unwrap();
        save_shortcut(&eleven, &installed, "--restore", "old", &dir).unwrap();
        make_shortcuts_on(&desktop, &installed, &dir, Some(26200));
        assert_eq!(link_to(&eleven, &restore).as_deref(), Some(""), "now the new form");
        let names: Vec<_> = fs::read_dir(&desktop).unwrap().flatten().map(|e| e.file_name()).collect();
        assert_eq!(names.len(), 2, "{names:?}: no .new file left");
        let once = fs::read(&eleven).unwrap();
        make_shortcuts_on(&desktop, &installed, &dir, Some(26200));
        assert_eq!(fs::read(&eleven).unwrap(), once);
        // An update over a desktop with the earlier name in the earlier form: the old one goes.
        clear();
        save_shortcut(&desktop.join("Restore Windows taskbar.lnk"), &installed, "--restore", "old", &dir).unwrap();
        make_shortcuts_on(&desktop, &installed, &dir, Some(26200));
        assert!(!desktop.join("Restore Windows taskbar.lnk").exists() && is_exit_link(&eleven, &installed));
        // Decoys of that name stay byte for byte, and Remove leaves them: another copy's program, our
        // program with arguments, another program with --restore.
        let other = root.join("other.exe");
        fs::write(&other, b"MZ other").unwrap();
        for (target, args) in [(elsewhere.join(RESTORE_PROGRAM), ""), (restore.clone(), "--restore"), (other.clone(), "--restore")] {
            clear();
            save_shortcut(&eleven, &target, args, "theirs", &root).unwrap();
            let theirs = fs::read(&eleven).unwrap();
            make_shortcuts_on(&desktop, &installed, &dir, Some(26200));
            assert_eq!(fs::read(&eleven).unwrap(), theirs, "{target:?} {args:?}: byte for byte");
            assert_eq!(own_links_on(&desktop, &installed, Some(26200)), [desktop.join("Bevel95.lnk")], "{target:?} {args:?}");
        }
        // The program gone while the bar is there (the review of 2026-12-06, finding 4): Setup and the
        // start point the new form back at bevel95.exe --restore, and to the program when it is back.
        clear();
        save_shortcut(&eleven, &restore, "", "ours", &dir).unwrap();
        fs::remove_file(&restore).unwrap();
        make_shortcuts_on(&desktop, &installed, &dir, Some(26200));
        assert!(is_old_exit_link(&eleven, &installed), "never left dead");
        fs::write(&restore, b"MZ restore").unwrap();
        assert_eq!(fit_exit_links_on(&desktop, &installed, Some(26200)), 1);
        assert_eq!(link_to(&eleven, &restore).as_deref(), Some(""), "the program is back");
        fs::remove_file(&restore).unwrap();
        assert_eq!(fit_exit_links_on(&desktop, &installed, Some(26200)), 1);
        assert!(is_old_exit_link(&eleven, &installed));
        assert_eq!(fit_exit_links_on(&desktop, &installed, Some(26200)), 0, "a second look changes nothing");
        // Another copy's new form whose program is gone is never touched.
        clear();
        let gone = elsewhere.join("gone").join(RESTORE_PROGRAM);
        fs::create_dir_all(gone.parent().unwrap()).unwrap();
        fs::write(&gone, b"MZ").unwrap();
        save_shortcut(&eleven, &gone, "", "theirs", &root).unwrap();
        fs::remove_file(&gone).unwrap();
        let theirs = fs::read(&eleven).unwrap();
        assert_eq!(fit_exit_links_on(&desktop, &installed, Some(26200)), 0);
        assert_eq!(fs::read(&eleven).unwrap(), theirs, "another copy's: byte for byte");
        // Remove finds the new form also when the program itself is gone (an antivirus took it).
        clear();
        fs::write(&restore, b"MZ restore").unwrap();
        save_shortcut(&eleven, &restore, "", "ours", &dir).unwrap();
        fs::remove_file(&restore).unwrap();
        fs::remove_file(&installed).unwrap();
        assert_eq!(fit_exit_links_on(&desktop, &installed, Some(26200)), 0, "with the bar gone too, nothing to point at");
        assert_eq!(own_links_on(&desktop, &installed, Some(26200)), std::slice::from_ref(&eleven));
        fs::remove_dir_all(&root).unwrap();
    }

    /// The welcome's line shows only when this copy's exit shortcut is on the desktop (finding 10):
    /// none, another copy's, ours in either form, a portable copy's " (portable)" name.
    #[test]
    fn the_welcome_line_needs_the_exit_shortcut_there() {
        use bevel_core::own_shortcuts::RESTORE_PROGRAM;
        audio::init();
        let root = std::env::temp_dir().join(format!("bevel95-welcome-exit-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let (desktop, dir, other) = (root.join("Desktop"), root.join("Copy"), root.join("Other"));
        for d in [&desktop, &dir, &other] {
            fs::create_dir_all(d).unwrap();
        }
        let bar = dir.join("bevel95.exe");
        fs::write(&bar, b"MZ").unwrap();
        fs::write(dir.join(RESTORE_PROGRAM), b"MZ").unwrap();
        fs::write(other.join(RESTORE_PROGRAM), b"MZ").unwrap();
        let build = Some(26200);
        let eleven = desktop.join("Exit Bevel95 - Return to Windows 11.lnk");
        assert!(!exit_link_in(&desktop, &bar, build), "no shortcut");
        save_shortcut(&eleven, &other.join(RESTORE_PROGRAM), "", "theirs", &other).unwrap();
        assert!(!exit_link_in(&desktop, &bar, build), "another copy's");
        fs::remove_file(&eleven).unwrap();
        save_shortcut(&eleven, &dir.join(RESTORE_PROGRAM), "", "ours", &dir).unwrap();
        assert!(exit_link_in(&desktop, &bar, build));
        fs::remove_file(&eleven).unwrap();
        save_shortcut(&eleven, &bar, "--restore", "ours", &dir).unwrap();
        assert!(exit_link_in(&desktop, &bar, build), "the earlier form");
        fs::remove_file(&eleven).unwrap();
        save_shortcut(&desktop.join("Exit Bevel95 - Return to Windows 11 (portable).lnk"), &dir.join(RESTORE_PROGRAM), "", "ours", &dir).unwrap();
        assert!(exit_link_in(&desktop, &bar, build), "a portable copy's name");
        fs::remove_dir_all(&root).unwrap();
    }

    /// Which way an exit shortcut goes (finding 4): every row.
    #[test]
    fn the_exit_shortcut_follows_what_the_copy_holds() {
        use Fitted::*;
        for (old, new, program, bar, want) in [
            (true, false, true, true, ToProgram),
            (true, false, true, false, ToProgram),
            (true, false, false, true, Left),
            (false, true, false, true, ToBar),
            (false, true, false, false, Left),
            (false, true, true, true, Left),
            (false, false, true, true, Left),
            (false, false, false, true, Left),
        ] {
            assert_eq!(exit_link_change(old, new, program, bar), want, "{old} {new} {program} {bar}");
        }
    }

    /// Rewriting an exit shortcut keeps the person's own hotkey, window style, comment and icon
    /// (finding 9); an icon taken from the file it pointed at follows the new target.
    #[test]
    fn rewriting_the_exit_shortcut_keeps_the_persons_settings() {
        type SetHotkey = unsafe extern "system" fn(*mut c_void, u16) -> HRESULT;
        type SetShowCmd = unsafe extern "system" fn(*mut c_void, i32) -> HRESULT;
        type SetIcon = unsafe extern "system" fn(*mut c_void, PCWSTR, i32) -> HRESULT;
        type GetHotkey = unsafe extern "system" fn(*mut c_void, *mut u16) -> HRESULT;
        type GetShowCmd = unsafe extern "system" fn(*mut c_void, *mut i32) -> HRESULT;
        type GetIcon = unsafe extern "system" fn(*mut c_void, *mut u16, i32, *mut i32) -> HRESULT;
        type QueryInterface = unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT;
        type Load = unsafe extern "system" fn(*mut c_void, PCWSTR, u32) -> HRESULT;
        use bevel_core::own_shortcuts::RESTORE_PROGRAM;
        audio::init();
        let root = std::env::temp_dir().join(format!("bevel95-exit-keeps-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let dir = root.join("Installed");
        fs::create_dir_all(&dir).unwrap();
        let (bar, restore) = (dir.join("bevel95.exe"), dir.join(RESTORE_PROGRAM));
        fs::write(&bar, b"MZ bar").unwrap();
        fs::write(&restore, b"MZ restore").unwrap();
        let other_icon = root.join("mine.ico");
        fs::write(&other_icon, b"icon").unwrap();
        // Reads a link's hotkey, window style and icon.
        let read = |link: &Path| unsafe {
            let mut sl: *mut c_void = null_mut();
            assert!(CoCreateInstance(&ShellLink, null_mut(), CLSCTX_INPROC_SERVER, &IID_SHELL_LINK, &mut sl) >= 0);
            let mut pf: *mut c_void = null_mut();
            assert!(method::<QueryInterface>(sl, 0)(sl, &IID_PERSIST_FILE, &mut pf) >= 0);
            let name = wide(&link.display().to_string());
            assert!(method::<Load>(pf, PERSIST_LOAD)(pf, name.as_ptr(), 0) >= 0);
            release(pf);
            let (mut key, mut show, mut index) = (0u16, 0i32, 0i32);
            let mut icon = [0u16; 1024];
            method::<GetHotkey>(sl, 12)(sl, &mut key);
            method::<GetShowCmd>(sl, 14)(sl, &mut show);
            method::<GetIcon>(sl, GET_ICON_LOCATION)(sl, icon.as_mut_ptr(), icon.len() as i32, &mut index);
            release(sl);
            let len = icon.iter().position(|&c| c == 0).unwrap();
            (key, show, String::from_utf16_lossy(&icon[..len]), index)
        };
        // Makes `link` as `bar --restore` with a hotkey, minimized, and the icon `icon`.
        let make = |link: &Path, target: &Path, args: &str, icon: &Path| unsafe {
            let mut sl: *mut c_void = null_mut();
            assert!(CoCreateInstance(&ShellLink, null_mut(), CLSCTX_INPROC_SERVER, &IID_SHELL_LINK, &mut sl) >= 0);
            for (slot, text) in [(SET_PATH, target.display().to_string()), (SET_ARGUMENTS, args.to_string()), (SET_DESCRIPTION, "mine".to_string())] {
                let t = wide(&text);
                method::<SetText>(sl, slot)(sl, t.as_ptr());
            }
            method::<SetHotkey>(sl, 13)(sl, 0x0645);
            method::<SetShowCmd>(sl, 15)(sl, 7);
            let i = wide(&icon.display().to_string());
            method::<SetIcon>(sl, SET_ICON_LOCATION)(sl, i.as_ptr(), 2);
            crate::file_ops::save_shell_link_new(sl, link).unwrap();
            release(sl);
        };
        let link = root.join("Exit.lnk");
        // The person's own icon: kept as it is.
        make(&link, &bar, "--restore", &other_icon);
        assert_eq!(fit_exit_link(&link, &bar), Ok(Fitted::ToProgram));
        assert_eq!(link_to(&link, &restore).as_deref(), Some(""));
        let (key, show, icon, index) = read(&link);
        assert_eq!((key, show, index), (0x0645, 7, 2));
        assert!(same_file(Path::new(&icon), &other_icon), "{icon}");
        assert_eq!(bevel_winkit::shortcut::arguments(&link.to_string_lossy()).as_deref(), Some(""));
        // An icon taken from the file it pointed at follows the new target, both ways.
        fs::remove_file(&link).unwrap();
        make(&link, &bar, "--restore", &bar);
        assert_eq!(fit_exit_link(&link, &bar), Ok(Fitted::ToProgram));
        assert!(same_file(Path::new(&read(&link).2), &restore));
        fs::remove_file(&restore).unwrap();
        assert_eq!(fit_exit_link(&link, &bar), Ok(Fitted::ToBar));
        let (key, show, icon, _) = read(&link);
        assert_eq!((key, show), (0x0645, 7));
        assert!(same_file(Path::new(&icon), &bar), "{icon}");
        assert!(is_old_exit_link(&link, &bar));
        let names: Vec<_> = fs::read_dir(&root).unwrap().flatten().map(|e| e.file_name()).collect();
        assert!(!names.iter().any(|n| n.to_string_lossy().ends_with(".new")), "{names:?}");
        fs::remove_dir_all(&root).unwrap();
    }

    /// The exit shortcut's new name (the owner, 2026-12-03): a fresh desktop gets "Bevel95" and "Exit
    /// Bevel95 - Return to Windows 11" (10 on Windows 10); an update over a desktop with Bevel95's
    /// "Restore Windows taskbar" leaves exactly one exit shortcut, of the new name; an old-named
    /// shortcut that is not Bevel95's (another target, or no `--restore`) is left byte for byte; a PC
    /// moved from Windows 10 to 11 gets the 11 name; Remove finds every name's shortcut that is
    /// Bevel95's and no other. All on scratch folders.
    #[test]
    fn the_exit_shortcut_of_an_earlier_name_is_replaced_and_no_other() {
        audio::init();
        let root = std::env::temp_dir().join(format!("bevel95-exit-shortcut-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let (desktop, dir) = (root.join("Desktop"), root.join("Installed"));
        fs::create_dir_all(&desktop).unwrap();
        fs::create_dir_all(&dir).unwrap();
        let installed = dir.join("bevel95.exe");
        fs::write(&installed, b"MZ installed").unwrap();
        let other = root.join("other.exe");
        fs::write(&other, b"MZ other").unwrap();
        let names = || {
            let mut n: Vec<String> = fs::read_dir(&desktop).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
            n.sort();
            n
        };
        let clear = || {
            for e in fs::read_dir(&desktop).unwrap().flatten() {
                fs::remove_file(e.path()).unwrap();
            }
        };
        let (eleven, ten, old) = ("Exit Bevel95 - Return to Windows 11.lnk", "Exit Bevel95 - Return to Windows 10.lnk", "Restore Windows taskbar.lnk");

        // A fresh install.
        make_shortcuts_on(&desktop, &installed, &dir, Some(26200));
        assert_eq!(names(), ["Bevel95.lnk", eleven]);
        assert_eq!(link_to(&desktop.join("Bevel95.lnk"), &installed).as_deref(), Some(""));
        assert!(is_exit_link(&desktop.join(eleven), &installed));

        // An update over an older install: its "Restore Windows taskbar" goes, one exit shortcut stays.
        clear();
        save_shortcut(&desktop.join("Bevel95.lnk"), &installed, "", "old", &dir).unwrap();
        save_shortcut(&desktop.join(old), &installed, "--restore", "old", &dir).unwrap();
        make_shortcuts_on(&desktop, &installed, &dir, Some(26200));
        assert_eq!(names(), ["Bevel95.lnk", eleven]);
        make_shortcuts_on(&desktop, &installed, &dir, Some(26200));
        assert_eq!(names(), ["Bevel95.lnk", eleven], "a second run changes nothing");

        // An old-named shortcut that is not Bevel95's stays as it is: another program's, or one to the
        // bar without --restore.
        for args in ["--restore", ""] {
            clear();
            let target = if args.is_empty() { &installed } else { &other };
            save_shortcut(&desktop.join(old), target, args, "theirs", &root).unwrap();
            let theirs = fs::read(desktop.join(old)).unwrap();
            make_shortcuts_on(&desktop, &installed, &dir, Some(26200));
            assert_eq!(names(), ["Bevel95.lnk", eleven, old], "{args:?}");
            assert_eq!(fs::read(desktop.join(old)).unwrap(), theirs, "{args:?}: byte for byte");
            assert_eq!(own_links_on(&desktop, &installed, Some(26200)), [desktop.join("Bevel95.lnk"), desktop.join(eleven)], "{args:?}");
        }

        // Windows 10, then the same PC on Windows 11.
        clear();
        make_shortcuts_on(&desktop, &installed, &dir, Some(19045));
        assert_eq!(names(), ["Bevel95.lnk", ten]);
        make_shortcuts_on(&desktop, &installed, &dir, Some(26200));
        assert_eq!(names(), ["Bevel95.lnk", eleven]);

        // The current name taken by a file that is not Bevel95's: the old one is kept (never none).
        clear();
        fs::write(desktop.join(eleven), b"not a shortcut").unwrap();
        save_shortcut(&desktop.join(old), &installed, "--restore", "old", &dir).unwrap();
        make_shortcuts_on(&desktop, &installed, &dir, Some(26200));
        assert_eq!(names(), ["Bevel95.lnk", eleven, old]);

        // Remove: every name's that is Bevel95's (both, should an older Setup have left both).
        clear();
        save_shortcut(&desktop.join(old), &installed, "--restore", "old", &dir).unwrap();
        save_shortcut(&desktop.join(eleven), &installed, "--restore", "new", &dir).unwrap();
        save_shortcut(&desktop.join("Bevel95.lnk"), &other, "", "theirs", &root).unwrap();
        let mut found = own_links_on(&desktop, &installed, Some(26200));
        found.sort();
        assert_eq!(found, [desktop.join(eleven), desktop.join(old)], "the start shortcut to another program is not Bevel95's");
        let _ = fs::remove_dir_all(&root);
    }

    /// A file that is already under a desktop shortcut's name (one that appeared after Setup
    /// looked) is never written over: the shortcut is not made.
    #[test]
    fn a_shortcut_is_never_written_over_a_file() {
        audio::init();
        let dir = std::env::temp_dir().join(format!("bevel95-shortcut-over-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let link = dir.join("Bevel95.lnk");
        fs::write(&link, b"not Bevel95's").unwrap();
        let target = std::env::current_exe().unwrap();
        let r = save_shortcut(&link, &target, "", "test", &dir);
        let bytes = fs::read(&link).unwrap();
        fs::remove_dir_all(&dir).unwrap();
        assert!(r.is_err(), "not made");
        assert_eq!(bytes, b"not Bevel95's", "the file there is untouched");
    }

    #[test]
    fn upgrading_a_flat_install_keeps_data_and_retires_the_old_game_only_after_copy() {
        use std::os::windows::fs::OpenOptionsExt;
        // The application-container temp directory disallows renaming a file to .exe.
        // Exercise the same atomic replacement as Setup in Cargo's writable build area.
        let base = std::env::current_exe().unwrap().with_file_name(format!("bevel95-programs-test-{}", std::process::id()));
        let (from, to) = (base.join("from"), base.join("to"));
        fs::create_dir_all(from.join("programs")).unwrap();
        fs::create_dir_all(&to).unwrap();
        fs::write(from.join("bevel95.exe"), b"bar").unwrap();
        let source = from.join("bevel95.exe");
        let old = to.join("minefield.exe");
        fs::write(&old, b"MZ old executable: BEVEL95_MINEFIELD_SEED Bevel95Window minefield.txt").unwrap();
        fs::write(to.join("settings.txt"), b"portable settings").unwrap();
        fs::write(to.join("minefield.txt"), b"scores").unwrap();
        // A lone bar is a supported install. An existing working game stays where it is.
        assert!(copy_programs(&source, &to).is_empty());
        assert!(old.is_file());
        fs::write(from.join("programs/minefield.exe"), b"new game").unwrap();
        fs::write(from.join("programs/bevel-help.exe"), b"viewer").unwrap();
        fs::create_dir_all(from.join("Help/Win98")).unwrap();
        fs::write(from.join("Help/Win98/winmine.chm"), b"book").unwrap();
        fs::create_dir_all(from.join("minesweeper-assets")).unwrap();
        fs::write(from.join("minesweeper-assets/tick.wav"), b"tick").unwrap();
        // A running root game cannot be retired. New companions can still be installed.
        let locked = fs::OpenOptions::new().read(true).share_mode(1).open(&old).unwrap();
        let lines = copy_programs(&source, &to);
        assert!(lines.iter().any(|s| s.contains("old game still in use")), "{lines:?}");
        assert!(old.is_file());
        drop(locked);
        assert_eq!(fs::read(to.join("programs/minefield.exe")).unwrap(), b"new game");
        assert_eq!(fs::read(to.join("programs/bevel-help.exe")).unwrap(), b"viewer");
        assert!(!to.join("Help").exists() && !to.join("minesweeper-assets").exists());
        assert!(copy_programs(&source, &to).is_empty());
        assert!(!old.exists());
        assert_eq!(fs::read(to.join("settings.txt")).unwrap(), b"portable settings");
        assert_eq!(fs::read(to.join("minefield.txt")).unwrap(), b"scores");
        // An unrelated executable and a customized book with the old names must survive.
        fs::write(&old, b"MZ unrelated").unwrap();
        fs::create_dir_all(to.join("Help/Win98")).unwrap();
        let custom_book = to.join("Help/Win98/winmine.chm");
        fs::write(&custom_book, vec![0u8; 60_000]).unwrap();
        assert!(copy_programs(&to.join("bevel95.exe"), &to).is_empty());
        assert!(old.is_file());
        assert!(custom_book.is_file());
        assert!(from.join("Help/Win98/winmine.chm").is_file());
        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn solitaire_install_and_update_preserve_player_data_and_the_running_game() {
        use std::os::windows::fs::OpenOptionsExt;
        let base = std::env::current_exe().unwrap().with_file_name(format!("bevel95-solitaire-install-test-{}", std::process::id()));
        let (from, to) = (base.join("from"), base.join("to"));
        fs::create_dir_all(from.join("programs")).unwrap();
        fs::create_dir_all(&to).unwrap();
        let bar = from.join("bevel95.exe");
        let solitaire = from.join("programs/solitaire.exe");
        let installed = to.join("programs/solitaire.exe");
        let settings = to.join("solitaire.txt");
        fs::write(&bar, b"bar").unwrap();
        fs::write(&solitaire, b"first build").unwrap();
        fs::write(from.join("solitaire.txt"), b"another player's options").unwrap();
        assert_eq!(copy_programs(&bar, &to), ["setup: installed Solitaire (programs/solitaire.exe)"]);
        assert_eq!(fs::read(&installed).unwrap(), b"first build");
        assert!(!settings.exists());
        fs::write(&settings, b"my settings").unwrap();

        fs::write(&solitaire, b"second build").unwrap();
        let running = fs::OpenOptions::new().read(true).share_mode(1).open(&installed).unwrap();
        assert!(copy_programs(&bar, &to).iter().any(|line| line.contains("could not update Solitaire")));
        assert!(removable_programs(&to).is_err());
        assert_eq!(fs::read(&installed).unwrap(), b"first build");
        drop(running);
        assert_eq!(copy_programs(&bar, &to), ["setup: installed Solitaire (programs/solitaire.exe)"]);
        assert_eq!(fs::read(&installed).unwrap(), b"second build");
        fs::remove_file(solitaire).unwrap();
        assert!(copy_programs(&bar, &to).is_empty());
        assert!(installed.is_file());
        assert_eq!(fs::read(settings).unwrap(), b"my settings");
        fs::remove_dir_all(&base).unwrap();
    }

    /// Bevel95's own Setup from a copy as built (the portable zip's, started with `--setup` or
    /// without its settings.txt: reachable by a stranger) carries restore-taskbar.exe beside the bar
    /// (the review of 2026-12-06, finding 3); one running is left as it was and named; a copy
    /// without it brings none, and Setup in the installed folder never takes its own for new.
    #[test]
    fn setup_from_a_copy_as_built_carries_restore_taskbar() {
        use bevel_core::own_shortcuts::RESTORE_PROGRAM;
        use std::os::windows::fs::OpenOptionsExt;
        let base = std::env::current_exe().unwrap().with_file_name(format!("bevel95-restore-setup-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let (from, to) = (base.join("from"), base.join("to"));
        fs::create_dir_all(from.join("programs")).unwrap();
        fs::create_dir_all(&to).unwrap();
        let bar = from.join("bevel95.exe");
        fs::write(&bar, b"bar").unwrap();
        // Without it beside the bar: none is brought.
        assert!(copy_programs(&bar, &to).is_empty());
        assert!(!to.join(RESTORE_PROGRAM).exists());
        fs::write(from.join(RESTORE_PROGRAM), b"first restore").unwrap();
        assert_eq!(copy_programs(&bar, &to), [format!("setup: installed Restore Windows taskbar ({RESTORE_PROGRAM})")]);
        assert_eq!(fs::read(to.join(RESTORE_PROGRAM)).unwrap(), b"first restore");
        // Running (held without sharing): left as it was, named among the programs left.
        fs::write(from.join(RESTORE_PROGRAM), b"second restore").unwrap();
        let running = fs::OpenOptions::new().read(true).share_mode(1).open(to.join(RESTORE_PROGRAM)).unwrap();
        assert!(copy_programs(&bar, &to).iter().any(|l| l.contains("could not update Restore Windows taskbar")));
        drop(running);
        assert_eq!(fs::read(to.join(RESTORE_PROGRAM)).unwrap(), b"first restore");
        assert_eq!(copy_programs(&bar, &to).len(), 1);
        assert_eq!(fs::read(to.join(RESTORE_PROGRAM)).unwrap(), b"second restore");
        // Setup run in the installed folder itself: its own restore-taskbar.exe is not brought again.
        fs::write(to.join("bevel95.exe"), b"bar").unwrap();
        assert!(Bundle::beside(&to.join("bevel95.exe"), &to, Vec::new()).restore.is_none());
        fs::remove_dir_all(&base).unwrap();
    }

    /// The one file: its programs come from inside it, checked, and go where an installed copy
    /// has them; a running companion is left as it was and named; a failure part way through
    /// writing leaves every old file as it was and no temporary file behind.
    #[test]
    fn the_one_file_unpacks_into_the_installed_layout() {
        use std::os::windows::fs::OpenOptionsExt;
        let base = std::env::current_exe().unwrap().with_file_name(format!("bevel95-one-file-test-{}", std::process::id()));
        let (download, to) = (base.join("download"), base.join("to"));
        fs::create_dir_all(&download).unwrap();
        let companions: Vec<(&str, &str)> = start_menu::companions().collect();
        let files: Vec<(String, Vec<u8>)> = companions.iter().map(|(_, f)| (f.to_string(), format!("MZ {f} 1").into_bytes())).collect();
        let list: Vec<(&str, &[u8])> = files.iter().map(|(f, b)| (f.as_str(), b.as_slice())).collect();
        let one = download.join("Bevel95-0.1.0.exe");
        fs::write(&one, package::pack_with_art(b"MZ bar 1", &list, Some(test_art()))).unwrap();
        let bundle = Bundle::of(&one, &to).unwrap();
        assert!(bundle.packed);
        assert_eq!(bundle.bar, b"MZ bar 1", "the bar is the front part only");
        assert_eq!(bundle.programs.len(), 11, "all eleven companions");
        assert_eq!(bundle.art.as_deref(), Some(test_art()), "and the shared art file");
        let staged = stage_all(&bundle, &to, true).unwrap();
        assert_eq!(staged.len(), 13, "the bar, the art file and the eleven companions");
        assert_eq!(staged.iter().filter(|s| s.shown == package::ART && s.target == to.join("bevel95.dat")).count(), 1);
        for s in &staged {
            s.commit().unwrap();
        }
        assert_eq!(fs::read(to.join("bevel95.exe")).unwrap(), b"MZ bar 1");
        assert_eq!(fs::read(to.join("bevel95.dat")).unwrap(), test_art(), "beside the bar");
        for (_, file) in &companions {
            assert_eq!(fs::read(to.join("programs").join(file)).unwrap(), format!("MZ {file} 1").into_bytes());
        }
        // The same again: nothing to write.
        assert!(stage_all(&bundle, &to, true).unwrap().is_empty());

        // A newer one file while Solitaire runs: everything else is updated, Solitaire is named.
        let files: Vec<(String, Vec<u8>)> = companions.iter().map(|(_, f)| (f.to_string(), format!("MZ {f} 2").into_bytes())).collect();
        let list: Vec<(&str, &[u8])> = files.iter().map(|(f, b)| (f.as_str(), b.as_slice())).collect();
        fs::write(&one, package::pack(b"MZ bar 2", &list)).unwrap();
        let bundle = Bundle::of(&one, &to).unwrap();
        let running = fs::OpenOptions::new().read(true).share_mode(1).open(to.join("programs/solitaire.exe")).unwrap();
        let staged = stage_all(&bundle, &to, false).unwrap();
        let placed = place_programs(&staged, &to);
        assert_eq!(placed.left, ["Solitaire"]);
        assert_eq!(fs::read(to.join("programs/solitaire.exe")).unwrap(), b"MZ solitaire.exe 1");
        assert_eq!(fs::read(to.join("programs/calculator.exe")).unwrap(), b"MZ calculator.exe 2");
        drop(running);

        // A program that cannot be written (its place is a folder): nothing changes at all.
        fs::write(&one, package::pack(b"MZ bar 3", &list)).unwrap();
        let bundle = Bundle::of(&one, &to).unwrap();
        fs::remove_file(to.join("programs/minefield.exe")).unwrap();
        fs::create_dir(to.join("programs/minefield.exe")).unwrap();
        assert!(stage_all(&bundle, &to, true).is_err());
        assert_eq!(fs::read(to.join("bevel95.exe")).unwrap(), b"MZ bar 1");
        let leftovers: Vec<_> = fs::read_dir(&to).unwrap().chain(fs::read_dir(to.join("programs")).unwrap()).flatten()
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp")).collect();
        assert!(leftovers.is_empty(), "{leftovers:?}");

        // A damaged one file is refused before anything is written.
        let mut bytes = fs::read(&one).unwrap();
        bytes[3] ^= 1;
        fs::write(&one, bytes).unwrap();
        assert!(Bundle::of(&one, &to).err().is_some_and(|e| e.contains("fingerprint")));
        // A one file whose art file is whole but not its programs' (another version's): refused.
        let other = bevel_core::art_file::format::file("x", 1, &bevel_core::art_file::format::contents(&[b"other pictures"]));
        fs::write(&one, package::pack_with_art(b"MZ bar 4", &list, Some(&other))).unwrap();
        assert!(Bundle::of(&one, &to).err().is_some_and(|e| e.contains("bevel95.dat does not fit")));
        fs::remove_dir_all(&base).unwrap();
    }

    /// The release's one file carries its art file packed (decisions.md, "The shared art file",
    /// 2026-12-04): Setup unpacks it in memory, checks it as before and installs the UNPACKED bytes
    /// (the installed bevel95.dat is as before, mapped by every program). Each damage of the packed
    /// art file is "damaged", and nothing is written.
    #[test]
    fn the_one_file_carries_its_art_file_packed() {
        use bevel_winkit::squeeze;
        let base = std::env::current_exe().unwrap().with_file_name(format!("bevel95-packed-art-test-{}", std::process::id()));
        let (download, to) = (base.join("download"), base.join("to"));
        fs::create_dir_all(&download).unwrap();
        let companions: Vec<(&str, &str)> = start_menu::companions().collect();
        let files: Vec<(String, Vec<u8>)> = companions.iter().map(|(_, f)| (f.to_string(), format!("MZ {f} 1").into_bytes())).collect();
        let list: Vec<(&str, &[u8])> = files.iter().map(|(f, b)| (f.as_str(), b.as_slice())).collect();
        let packed = squeeze::pack(test_art(), squeeze::method()).unwrap();
        let expected = test_art().len() as u64;
        let one = download.join("Bevel95-0.1.11.exe");
        let whole = package::pack_with_packed_art(b"MZ bar 1", &list, &packed, expected);
        assert!(whole.len() < test_art().len() / 2, "the one file is smaller than its art file unpacked");
        fs::write(&one, &whole).unwrap();
        let bundle = Bundle::of(&one, &to).unwrap();
        assert!(bundle.packed && bundle.complete());
        assert!(bundle.art.as_deref() == Some(test_art()), "unpacked in memory, the art file itself");
        let staged = stage_all(&bundle, &to, true).unwrap();
        for s in &staged {
            s.commit().unwrap();
        }
        assert!(fs::read(to.join("bevel95.dat")).unwrap() == test_art(), "installed unpacked, as before");
        assert!(bevel_core::art_file::check(&fs::read(to.join("bevel95.dat")).unwrap()).is_ok());
        // The one file running as a bar (`own_art`) finds the same art file inside itself.
        assert!(carried_art(&whole).unwrap().as_deref() == Some(test_art()));
        assert_eq!(carried_art(b"MZ a program as built").unwrap(), None);
        assert_eq!(carried_art(&package::pack(b"MZ bar", &list)).unwrap(), None, "a package without one");

        // Each damage: refused as damaged before anything is written, by Setup and by the bar.
        let installed = fs::read(to.join("bevel95.dat")).unwrap();
        let damaged_by = |bytes: Vec<u8>, what: &str| {
            assert!(carried_art(&bytes).is_err() || bevel_core::art_file::check(&carried_art(&bytes).unwrap().unwrap()).is_err(), "{what}: the bar");
            fs::write(&one, bytes).unwrap();
            let e = Bundle::of(&one, &to).err().unwrap_or_else(|| panic!("{what}: taken"));
            assert!(!e.is_empty(), "{what}");
            e
        };
        let mut flipped = whole.clone();
        let at = 8 + list.iter().map(|(_, b)| b.len()).sum::<usize>() + packed.len() / 2;
        flipped[at] ^= 0x10;
        assert!(damaged_by(flipped, "a flipped byte").contains("fingerprint"));
        let mut bad = packed.clone();
        bad[packed.len() / 3] ^= 0x10;
        damaged_by(package::pack_with_packed_art(b"MZ bar 1", &list, &bad, expected), "a flipped byte past the fingerprint");
        damaged_by(package::pack_with_packed_art(b"MZ bar 1", &list, &packed[..packed.len() - 777], expected), "truncated packed bytes");
        for claimed in [expected - 1, expected + 1, u64::MAX, 1 << 40] {
            let e = damaged_by(package::pack_with_packed_art(b"MZ bar 1", &list, &packed, claimed), "another length claimed");
            assert!(e.contains("would unpack to"), "{claimed}: {e}");
        }
        // Cut short (a download that stopped): no trailer, so not the one file at all.
        fs::write(&one, &whole[..whole.len() - 3]).unwrap();
        assert!(!Bundle::of(&one, &to).unwrap().packed);
        // Nothing was written by any of them.
        assert!(fs::read(to.join("bevel95.dat")).unwrap() == installed);
        let leftovers: Vec<_> = fs::read_dir(&to).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().ends_with(".tmp")).collect();
        assert!(leftovers.is_empty(), "{leftovers:?}");
        fs::remove_dir_all(&base).unwrap();
    }

    /// The shared art file for the tests: this source's, made by the one place that makes it.
    fn test_art() -> &'static [u8] {
        static ART: std::sync::LazyLock<Vec<u8>> = std::sync::LazyLock::new(|| bevel_core::art_file::build("0.1.10 test 0"));
        &ART
    }

    /// An art file of another version (a whole one, with its own fingerprint in its header).
    fn version_art(n: u32) -> Vec<u8> {
        let pictures = format!("version {n}'s pictures").into_bytes();
        bevel_core::art_file::format::file(&format!("0.1.{n} test 0"), 1, &bevel_core::art_file::format::contents(&[&pictures]))
    }

    /// Where an update keeps the art file `bytes` (by the fingerprint in its header).
    fn kept_as(dir: &Path, bytes: &[u8]) -> PathBuf {
        dir.join(bevel_core::art_file::old_file_name(bevel_core::art_file::format::fingerprint_in(bytes).unwrap()))
    }

    /// Install and Update put the art file in place before the bar, renaming the one there aside
    /// (never copying over it); when the bar then cannot be replaced, the art file as it was comes
    /// back (or the new one goes, when there was none), so the old bar keeps pictures that fit it.
    /// The installed size counts it.
    #[test]
    fn the_art_file_goes_before_the_bar_and_comes_back_on_a_failure() {
        let base = std::env::current_exe().unwrap().with_file_name(format!("bevel95-art-file-setup-test-{}", std::process::id()));
        let to = base.join("installed");
        fs::create_dir_all(to.join("programs")).unwrap();
        let bundle = Bundle { bar: b"MZ bar".to_vec(), programs: Vec::new(), art: Some(test_art().to_vec()), restore: None, packed: true };
        // Over an older art file.
        let older = version_art(9);
        fs::write(to.join("bevel95.dat"), &older).unwrap();
        let staged = stage_all(&bundle, &to, true).unwrap();
        let art = staged.iter().find(|s| s.shown == package::ART).unwrap();
        assert!(art.temp.to_string_lossy().ends_with(&format!("bevel95.dat.{}.tmp", std::process::id())), "its own temporary name beside the bar's");
        let old = place_art(&to, art).unwrap();
        assert_eq!(fs::read(to.join("bevel95.dat")).unwrap(), test_art());
        assert_eq!(old.aside.as_deref(), Some(kept_as(&to, &older).as_path()));
        assert_eq!(fs::read(kept_as(&to, &older)).unwrap(), older, "renamed aside under its own fingerprint");
        assert!(put_back_art(&to, &old));
        assert_eq!(fs::read(to.join("bevel95.dat")).unwrap(), older, "the old one is back");
        assert!(old_art_files(&to).is_empty(), "nothing kept: it is back in its place");
        staged.iter().for_each(Staged::discard);
        // Where there was none, the new one goes again.
        fs::remove_file(to.join("bevel95.dat")).unwrap();
        let staged = stage_all(&bundle, &to, false).unwrap();
        let old = place_art(&to, staged.iter().find(|s| s.shown == package::ART).unwrap()).unwrap();
        assert!(old.aside.is_none());
        assert!(put_back_art(&to, &old));
        assert!(!to.join("bevel95.dat").exists());
        staged.iter().for_each(Staged::discard);
        // A file that is not an art file of this layout is renamed aside too, under a name no
        // program reads, and comes back the same way.
        fs::write(to.join("bevel95.dat"), b"not an art file").unwrap();
        let staged = stage_all(&bundle, &to, false).unwrap();
        let old = place_art(&to, staged.iter().find(|s| s.shown == package::ART).unwrap()).unwrap();
        assert_eq!(old.aside.as_deref(), Some(to.join(bevel_core::art_file::OLD_FILE_OTHER).as_path()));
        assert!(put_back_art(&to, &old));
        assert_eq!(fs::read(to.join("bevel95.dat")).unwrap(), b"not an art file");
        fs::remove_file(to.join("bevel95.dat")).unwrap();
        let leftovers: Vec<_> = fs::read_dir(&to).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().ends_with(".tmp")).collect();
        assert!(leftovers.is_empty(), "{leftovers:?}");
        // Windows' list of installed apps counts it.
        fs::write(to.join("bevel95.exe"), vec![0u8; 2048]).unwrap();
        fs::write(to.join("bevel95.dat"), vec![0u8; 4096]).unwrap();
        assert_eq!(installed_size_kb(&to), 6);
        fs::remove_dir_all(&base).unwrap();
    }

    /// Install and Update put their files in place in one order (`place_in_order`; finding 3 of
    /// the review of 2026-12-03), and an open program left as it was keeps the replaced art file
    /// under its old name (finding 1), which the next run that leaves nothing behind takes away. A
    /// bar that cannot be replaced brings the old art file back and leaves the companions; an art
    /// file that cannot be put in place is told as what it is, and nothing else is put in place.
    #[test]
    fn the_order_is_kept_and_an_open_program_keeps_its_art_file() {
        use std::os::windows::fs::OpenOptionsExt;
        let base = std::env::current_exe().unwrap().with_file_name(format!("bevel95-place-art-test-{}", std::process::id()));
        let folder = base.join("installed");
        fs::create_dir_all(folder.join("programs")).unwrap();
        let dat = folder.join("bevel95.dat");
        let bundle = |n: u32, art: &[u8]| Bundle {
            bar: format!("MZ bar {n}").into_bytes(),
            programs: start_menu::companions().map(|(name, file)| Program { name, file, bytes: format!("MZ {file} {n}").into_bytes(), date: std::time::SystemTime::UNIX_EPOCH }).collect(),
            art: Some(art.to_vec()),
            restore: None,
            packed: true,
        };
        let companion = |file: &str| fs::read(folder.join("programs").join(file)).unwrap();
        // Version 1 in place, with another version's art file.
        let v1 = version_art(1);
        let old = kept_as(&folder, &v1);
        let first = bundle(1, &v1);
        place_in_order(stage_all(&first, &folder, true).unwrap(), &folder, 1).unwrap();
        assert_eq!(fs::read(&dat).unwrap(), v1);
        assert!(!old.exists(), "nothing was left behind, so no old art file");

        // Version 2 while Solitaire is open: everything else goes in, the old art file is kept.
        let second = bundle(2, test_art());
        let open = fs::OpenOptions::new().read(true).share_mode(1).open(folder.join("programs/solitaire.exe")).unwrap();
        let placed = place_in_order(stage_all(&second, &folder, true).unwrap(), &folder, 1).unwrap();
        assert_eq!(placed.left, ["Solitaire"]);
        assert!(placed.lines[0].contains("bevel95.dat"), "{:?}", placed.lines);
        assert!(!placed.left.contains(&ART_NAME), "the art file is never among the programs left open");
        assert_eq!(fs::read(&dat).unwrap(), test_art());
        assert_eq!(fs::read(&old).unwrap(), v1, "kept for the open Solitaire, renamed aside under its fingerprint");
        assert_eq!(fs::read(folder.join("bevel95.exe")).unwrap(), b"MZ bar 2");
        assert_eq!(companion("solitaire.exe"), b"MZ solitaire.exe 1");
        assert_eq!(companion("calculator.exe"), b"MZ calculator.exe 2");
        drop(open);
        // Again once Solitaire is closed: it is updated, and the old art file goes.
        let placed = place_in_order(stage_all(&second, &folder, true).unwrap(), &folder, 1).unwrap();
        assert!(placed.left.is_empty());
        assert_eq!(companion("solitaire.exe"), b"MZ solitaire.exe 2");
        assert!(!old.exists(), "no program was left behind: taken away");

        // Version 3 while the bar runs (its file cannot be replaced): the art file as it was comes
        // back, and no companion changes.
        let third = bundle(3, &version_art(3));
        let running = fs::OpenOptions::new().read(true).share_mode(1).open(folder.join("bevel95.exe")).unwrap();
        let not = place_in_order(stage_all(&third, &folder, true).unwrap(), &folder, 1).err().unwrap();
        assert!(matches!(not, NotPlaced::Bar(_)), "{not:?}");
        drop(running);
        assert_eq!(fs::read(&dat).unwrap(), test_art(), "the old bar's art file is back");
        assert!(old_art_files(&folder).is_empty(), "put back, so nothing is kept");
        assert_eq!(fs::read(folder.join("bevel95.exe")).unwrap(), b"MZ bar 2");
        assert_eq!(companion("calculator.exe"), b"MZ calculator.exe 2");

        // The art file held so that it cannot be replaced: told as what it is, nothing else goes in.
        let held = fs::OpenOptions::new().read(true).share_mode(1).open(&dat).unwrap();
        let not = place_in_order(stage_all(&third, &folder, true).unwrap(), &folder, 1).err().unwrap();
        drop(held);
        assert!(matches!(not, NotPlaced::Art(_)), "{not:?}");
        assert_eq!(fs::read(&dat).unwrap(), test_art());
        assert_eq!(fs::read(folder.join("bevel95.exe")).unwrap(), b"MZ bar 2");
        assert_eq!(companion("calculator.exe"), b"MZ calculator.exe 2");
        assert!(old_art_files(&folder).is_empty());
        let leftovers: Vec<_> = fs::read_dir(&folder).unwrap().chain(fs::read_dir(folder.join("programs")).unwrap()).flatten()
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp")).collect();
        assert!(leftovers.is_empty(), "{leftovers:?}");
        fs::remove_dir_all(&base).unwrap();
    }

    /// Updates while programs have the art file mapped (decisions.md, "The shared art file", the
    /// mapped file of 2026-12-03): the new file goes in while the old one stays mapped, and the
    /// running program keeps reading its old bytes; a roll-back works with mappings of both open;
    /// a file kept for an even older program left open is never replaced by another version's; a
    /// program left open finds its own file again by its fingerprint; and once nothing is left
    /// open the kept files go, mapped or not.
    #[test]
    fn updates_with_the_art_file_mapped() {
        use bevel_winkit::art_file::Mapped;
        use std::os::windows::fs::OpenOptionsExt;
        let base = std::env::current_exe().unwrap().with_file_name(format!("bevel95-mapped-art-test-{}", std::process::id()));
        let folder = base.join("portable");
        fs::create_dir_all(folder.join("programs")).unwrap();
        let dat = folder.join("bevel95.dat");
        let bundle = |n: u32, art: &[u8]| Bundle {
            bar: format!("MZ bar {n}").into_bytes(),
            programs: start_menu::companions().map(|(name, file)| Program { name, file, bytes: format!("MZ {file} {n}").into_bytes(), date: std::time::SystemTime::UNIX_EPOCH }).collect(),
            art: Some(art.to_vec()),
            restore: None,
            packed: true,
        };
        let (v1, v2, v3) = (version_art(1), test_art().to_vec(), version_art(3));
        place_in_order(stage_all(&bundle(1, &v1), &folder, true).unwrap(), &folder, 1).unwrap();
        // Version 1's Solitaire runs: its program file open, the art file mapped.
        let solitaire = || fs::OpenOptions::new().read(true).share_mode(1).open(folder.join("programs/solitaire.exe")).unwrap();
        let open = solitaire();
        let first = Mapped::open(&dat).unwrap();
        // Version 2 goes in under it.
        let placed = place_in_order(stage_all(&bundle(2, &v2), &folder, true).unwrap(), &folder, 1).unwrap();
        assert_eq!(placed.left, ["Solitaire"]);
        assert_eq!(fs::read(&dat).unwrap(), v2);
        assert!(first.bytes() == v1.as_slice(), "the running Solitaire keeps its own bytes");
        assert_eq!(fs::read(kept_as(&folder, &v1)).unwrap(), v1);
        // Version 2's bar maps the new file; version 3 cannot replace the bar: rolled back with
        // both mapped.
        let second = Mapped::open(&dat).unwrap();
        let running = fs::OpenOptions::new().read(true).share_mode(1).open(folder.join("bevel95.exe")).unwrap();
        assert!(place_in_order(stage_all(&bundle(3, &v3), &folder, true).unwrap(), &folder, 1).is_err());
        drop(running);
        assert_eq!(fs::read(&dat).unwrap(), v2, "version 2's art file is back");
        assert!(first.bytes() == v1.as_slice() && second.bytes() == v2.as_slice());
        assert_eq!(old_art_files(&folder), [kept_as(&folder, &v1)], "version 1's kept file is still there, for the open Solitaire");
        // Version 3 goes in; Solitaire (version 1) still open: version 2's file is kept beside
        // version 1's, which is not touched.
        let placed = place_in_order(stage_all(&bundle(3, &v3), &folder, true).unwrap(), &folder, 1).unwrap();
        assert_eq!(placed.left, ["Solitaire"]);
        assert_eq!(fs::read(&dat).unwrap(), v3);
        let mut kept = vec![kept_as(&folder, &v1), kept_as(&folder, &v2)];
        kept.sort();
        assert_eq!(old_art_files(&folder), kept);
        assert_eq!(fs::read(kept_as(&folder, &v1)).unwrap(), v1);
        assert!(first.bytes() == v1.as_slice() && second.bytes() == v2.as_slice());
        // A program of version 2 (this test's own fingerprint) started now finds its own file.
        assert_eq!(bevel_winkit::art_file::load_either(&dat), Ok(()));
        // Solitaire closed; the same version again: nothing is left, so the kept files go, though
        // both are still mapped (by the two programs still running).
        drop(open);
        let placed = place_in_order(stage_all(&bundle(3, &v3), &folder, true).unwrap(), &folder, 1).unwrap();
        assert!(placed.left.is_empty());
        assert!(old_art_files(&folder).is_empty());
        assert!(first.bytes() == v1.as_slice() && second.bytes() == v2.as_slice(), "the running programs still read their bytes");
        drop((first, second));
        fs::remove_dir_all(&base).unwrap();
    }

    /// A download that stopped early: the one file without its last bytes has no trailer, so it
    /// reads as a copy as built with no programs beside it. Setup refuses it (it would have
    /// installed the bar alone and said it worked), and so it does any copy lacking one of the
    /// seven; the one file whole, a copy as built with all seven beside it and the installed copy
    /// itself go on. The one file over an installed copy cannot run where it is.
    #[test]
    fn setup_refuses_a_cut_one_file() {
        let base = std::env::current_exe().unwrap().with_file_name(format!("bevel95-cut-file-test-{}", std::process::id()));
        let (download, built, dir) = (base.join("download"), base.join("built"), base.join("installed"));
        fs::create_dir_all(&download).unwrap();
        fs::create_dir_all(&built).unwrap();
        let companions: Vec<(&str, &str)> = start_menu::companions().collect();
        let files: Vec<(String, Vec<u8>)> = companions.iter().map(|(_, f)| (f.to_string(), format!("MZ {f}").into_bytes())).collect();
        let list: Vec<(&str, &[u8])> = files.iter().map(|(f, b)| (f.as_str(), b.as_slice())).collect();
        let whole = package::pack_with_art(b"MZ the bar", &list, Some(test_art()));
        let one = download.join("Bevel95-0.1.0.exe");
        let kind = |bundle: &Bundle| other_copy(bundle, Age::Newer);

        fs::write(&one, &whole).unwrap();
        let bundle = Bundle::of(&one, &dir).unwrap();
        assert!(bundle.complete() && !refused(&bundle, SetupKind::FirstRun));
        assert_eq!(kind(&bundle), SetupKind::OtherCopy { age: Age::Newer, can_run: false }, "the one file cannot run where it is");

        // Cut anywhere: inside the trailer, inside the index, inside a program, at the bar's end.
        for cut in [5, 40, whole.len() - 12, whole.len() - 10] {
            fs::write(&one, &whole[..whole.len() - cut]).unwrap();
            let bundle = Bundle::of(&one, &dir).unwrap();
            assert!(!bundle.packed && !bundle.complete(), "cut {cut}");
            assert!(refused(&bundle, SetupKind::FirstRun), "cut {cut}: a first run sets nothing up");
            assert!(refused(&bundle, SetupKind::OtherCopy { age: Age::Newer, can_run: true }), "cut {cut}: nor an update");
        }

        // A package listing only some of the seven.
        fs::write(&one, package::pack_with_art(b"MZ the bar", &list[..4], Some(test_art()))).unwrap();
        assert!(refused(&Bundle::of(&one, &dir).unwrap(), SetupKind::FirstRun));
        // All its programs but no art file (an older package's layout): refused too.
        fs::write(&one, package::pack(b"MZ the bar", &list)).unwrap();
        assert!(refused(&Bundle::of(&one, &dir).unwrap(), SetupKind::FirstRun));

        // A copy as built: refused with any program missing, not with all seven beside it.
        let bar = built.join("bevel95.exe");
        fs::write(&bar, b"MZ the bar").unwrap();
        for (i, (_, file)) in companions.iter().enumerate() {
            assert!(refused(&Bundle::of(&bar, &dir).unwrap(), SetupKind::FirstRun), "{i} of seven beside it");
            fs::write(built.join(file), format!("MZ {file}")).unwrap();
        }
        // All the programs, but no art file beside them, or one that does not fit: refused.
        assert!(refused(&Bundle::of(&bar, &dir).unwrap(), SetupKind::FirstRun), "no art file beside it");
        fs::write(built.join("bevel95.dat"), &test_art()[..test_art().len() - 1]).unwrap();
        assert!(refused(&Bundle::of(&bar, &dir).unwrap(), SetupKind::FirstRun), "a cut art file beside it");
        fs::write(built.join("bevel95.dat"), test_art()).unwrap();
        let bundle = Bundle::of(&bar, &dir).unwrap();
        assert!(bundle.complete() && !refused(&bundle, SetupKind::FirstRun));
        assert_eq!(kind(&bundle), SetupKind::OtherCopy { age: Age::Newer, can_run: true });

        // The installed copy itself (its `--setup`, to remove it) is never refused.
        let lone = Bundle { bar: b"MZ".to_vec(), programs: Vec::new(), art: None, restore: None, packed: false };
        assert!(refused(&lone, SetupKind::FirstRun) && !refused(&lone, SetupKind::Installed));
        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn the_installed_apps_entry_names_bevel95() {
        let dir = Path::new("C:\\Users\\someone\\AppData\\Local\\Bevel95");
        let values = entry_values(dir, 15_000);
        let text = |name: &str| match values.iter().find(|(n, _)| *n == name) {
            Some((_, RegValue::Text(t))) => t.clone(),
            _ => panic!("{name}"),
        };
        assert_eq!(text("DisplayName"), NAME);
        assert_eq!(text("Publisher"), "madkmedia", "the project's public name, as on its releases");
        // The same as the installer's own (Inno's AppPublisher).
        assert!(include_str!("../../../tools/installer/bevel95.iss").lines().any(|l| l.trim_end() == format!("AppPublisher={PUBLISHER}")));
        assert_eq!(text("DisplayVersion"), VERSION);
        // (No uninstaller in that made-up folder: the old command, Remove without an uninstaller.)
        assert_eq!(text("UninstallString"), "\"C:\\Users\\someone\\AppData\\Local\\Bevel95\\bevel95.exe\" --uninstall");
        assert!(!values.iter().any(|(n, _)| *n == "QuietUninstallString"));
        assert_eq!(text("DisplayIcon"), "C:\\Users\\someone\\AppData\\Local\\Bevel95\\bevel95.exe,0");
        assert!(values.iter().any(|(n, v)| *n == "EstimatedSize" && matches!(v, RegValue::Number(15_000))));
        assert_eq!(entry_key(), "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Bevel95");
        // A copy the installer made has Inno Setup's uninstaller: the entry runs it, /SILENT (Bevel95's own
        // question instead of Inno's), and its quiet command /VERYSILENT /SUPPRESSMSGBOXES (2026-12-09:
        // tools that remove programs without questions run that one).
        let with = uninstall_strings(dir, true);
        let of = |name: &str| match with.iter().find(|(n, _)| *n == name) {
            Some((_, RegValue::Text(t))) => t.clone(),
            _ => panic!("{name}"),
        };
        assert_eq!(of("UninstallString"), "\"C:\\Users\\someone\\AppData\\Local\\Bevel95\\unins000.exe\" /SILENT");
        assert_eq!(of("QuietUninstallString"), "\"C:\\Users\\someone\\AppData\\Local\\Bevel95\\unins000.exe\" /VERYSILENT /SUPPRESSMSGBOXES");
        assert_eq!(with.len(), 2);
        assert_eq!(uninstall_strings(dir, false).len(), 1, "without the uninstaller: no quiet command");
        // write_entry deletes a quiet command only when it writes none (a copy without the uninstaller).
        let source = include_str!("install.rs");
        let write_entry_body = source.split("fn write_entry(").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(write_entry_body.contains("if !values.iter().any(|(n, _)| *n == \"QuietUninstallString\")\n        && let Err(e) = autostart::delete_value(&entry_key(), \"QuietUninstallString\")"));
        // On disk: only with both of Inno's files is there an uninstaller.
        let scratch = std::env::temp_dir().join(format!("bevel95-uninstaller-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&scratch);
        fs::create_dir_all(&scratch).unwrap();
        assert!(uninstaller_in(&scratch).is_none());
        fs::write(scratch.join(UNINSTALLER), b"MZ").unwrap();
        assert!(uninstaller_in(&scratch).is_none(), "without its data file");
        fs::write(scratch.join(UNINSTALLER_DATA), b"data").unwrap();
        assert_eq!(uninstaller_in(&scratch), Some(scratch.join(UNINSTALLER)));
        fs::remove_dir_all(&scratch).unwrap();
    }

    /// S4: Explorer gets `/select,"<path>"` as one raw argument, also for a path with spaces; and the
    /// command line it is given holds exactly that after the program's name.
    #[test]
    fn explorer_selects_the_program_also_in_a_folder_with_spaces() {
        let file = Path::new("D:\\Some Folder\\AppData\\Local\\Bevel95\\bevel95.exe");
        assert_eq!(select_argument(file), "/select,\"D:\\Some Folder\\AppData\\Local\\Bevel95\\bevel95.exe\"");
        assert_eq!(select_argument(Path::new("C:\\B\\bevel95.exe")), "/select,\"C:\\B\\bevel95.exe\"");
        let source = include_str!("install.rs");
        assert!(source.contains(".raw_arg(select_argument(&dir.join(package::BAR)))"));
        assert!(!source.contains(concat!(".arg(format!(\"/select", ",")), "no quoted-whole argument is left");
    }

    /// S1, S5: `--prepare-uninstall`'s answers are numbers no other job and no older bevel95.exe gives
    /// for that argument (2: an unknown argument; 101: a crash; 0: an older program that ended early),
    /// each cause has its own, and a 0 counts only with the answer file's `prepared` line.
    #[test]
    fn the_uninstall_answers_cannot_be_mistaken() {
        let codes = [UNINSTALL_CANCELLED, UNINSTALL_STOPPED, UNINSTALL_REFUSED, UNINSTALL_NO_ARGUMENTS, UNINSTALL_NO_ANSWER_FILE, UNINSTALL_PREPARED_UNSAID];
        for (i, code) in codes.iter().enumerate() {
            assert!(!codes[..i].contains(code), "{code} twice");
            let others = [0, 1, 2, 3, 4, 5, 9, 10, 95, 101, bevel_core::taskbar_watch::GAVE_BACK, PREPARED, PREPARED_BAR_CLOSED, PREPARE_CANCELLED, PREPARE_CANNOT, PREPARE_REFUSED, FINISH_FAILED, FINISH_NOT_DONE];
            assert!(!others.contains(code), "{code} is another job's or an older program's");
        }
        assert_eq!(UNINSTALL_PREPARED, 0);
        // The answer file: `prepared` first, then the closing words; a file that could not be written
        // still goes on, with its own code.
        let mut lines = Vec::new();
        let done = Removal::Done { head: "Bevel95 was removed from this computer.".into(), notes: "\n\nkept".into(), warn: true };
        assert_eq!(uninstall_code(done, |a| { lines = a.lines.clone(); true }), UNINSTALL_PREPARED);
        assert_eq!(lines, ["prepared", "done Bevel95 was removed from this computer.", "say kept", "warn"]);
        let done = Removal::Done { head: "x".into(), notes: String::new(), warn: false };
        assert_eq!(uninstall_code(done, |_| false), UNINSTALL_PREPARED_UNSAID);
        assert_eq!(uninstall_code(Removal::Cancelled, |_| panic!("nothing written")), UNINSTALL_CANCELLED);
        assert_eq!(uninstall_code(Removal::Stopped, |_| panic!("nothing written")), UNINSTALL_STOPPED);
        // Missing arguments and an answer file that cannot be made are their own causes.
        assert_eq!(prepare_uninstall(&["--prepare-uninstall".into()]), UNINSTALL_NO_ARGUMENTS);
        assert_eq!(prepare_uninstall(&["--prepare-uninstall".into(), "C:\\only-one".into()]), UNINSTALL_NO_ARGUMENTS);
    }

    /// One install, update or removal at a time: a second taker of the lock is told no while the
    /// first holds it, and may take it once the first lets go.
    #[test]
    fn one_install_or_removal_at_a_time() {
        let first = take_busy().expect("free at first").expect("Windows gives the lock");
        assert!(take_busy().is_none(), "held: a second one is refused");
        drop(first);
        assert!(take_busy().is_some_and(|b| b.is_some()), "free again");
        assert!(BUSY.contains("Nothing was changed"));
    }

    #[test]
    fn a_stamped_copy_is_compared_by_its_build() {
        let stamped = |time: &str| package::stamp_text("0.1.0", "abc", time).into_bytes();
        let bundle = |bar: Vec<u8>| Bundle { bar, programs: Vec::new(), art: None, restore: None, packed: true };
        let exe = std::env::current_exe().unwrap();
        // The commit's time decides, whatever the files' dates say.
        assert!(is_newer(&bundle(stamped("200")), &exe, &stamped("100"), &exe));
        assert!(!is_newer(&bundle(stamped("100")), &exe, &stamped("200"), &exe));
        // Without a stamp on one side, the dates (here the same file: not newer).
        assert!(!is_newer(&bundle(b"MZ".to_vec()), &exe, &stamped("100"), &exe));
        // The same stamp is the same build: a repair, whatever the dates say (finding 8).
        assert_eq!(age_of(&bundle(stamped("100")), &exe, &stamped("100"), &exe), Age::Same);
        assert_eq!(age_of(&bundle(stamped("200")), &exe, &stamped("100"), &exe), Age::Newer);
        assert_eq!(age_of(&bundle(stamped("100")), &exe, &stamped("200"), &exe), Age::Older);
        // An unknown commit time (0) is no proof of the same build.
        assert_ne!(age_of(&bundle(stamped("0")), &exe, &stamped("0"), &exe), Age::Same);
    }

    #[test]
    fn same_file_ignores_case() {
        let exe = std::env::current_exe().unwrap();
        let upper = PathBuf::from(exe.display().to_string().to_uppercase());
        assert!(same_file(&exe, &upper));
        assert!(!same_file(&exe, &exe.with_file_name("surely-not-here.exe")));
    }

    /// 0.1.12: the installer's script (tools/installer/bevel95.iss) carries exactly Bevel95's
    /// programs: the bar and the art file in the folder, every companion in programs\, each left as
    /// it is while it is open; no data file; Inno closes nothing and writes no entry or uninstaller
    /// of its own; its exit codes are these.
    #[test]
    fn the_installer_script_carries_every_program() {
        let iss = include_str!("../../../tools/installer/bevel95.iss");
        let files: Vec<&str> = iss.lines().filter(|l| l.starts_with("Source: ")).collect();
        assert_eq!(files.len(), 3 + start_menu::companions().count());
        // The art file first, then the bar (Setup's order), never skipped (the bar is closed and the
        // art file set aside by then); a companion skipped while it is left open. Nothing is taken
        // away again by Inno's roll-back of a failed install (it deleted the new art file and left
        // the new bar, in a trial): what was put in place stays a pair that fits.
        assert_eq!(files[0], r#"Source: "bevel95.dat"; DestDir: "{app}"; Flags: ignoreversion uninsneveruninstall; BeforeInstall: WaitForFile('bevel95.dat')"#);
        assert_eq!(files[1], r#"Source: "bevel95.exe"; DestDir: "{app}"; Flags: ignoreversion uninsneveruninstall; BeforeInstall: WaitForFile('bevel95.exe')"#);
        // The way back without bevel95.exe (2026-12-06), beside it in the folder; left as it is while
        // it is open, like a companion (the review of 2026-12-06, finding 2).
        assert_eq!(files[2], r#"Source: "restore-taskbar.exe"; DestDir: "{app}"; Flags: ignoreversion uninsneveruninstall; Check: NotLeftOpen('restore-taskbar.exe'); BeforeInstall: WaitForFile('restore-taskbar.exe')"#);
        assert!(crate::setup_close::programs_of_a_copy().contains(&(crate::setup_close::RESTORE_NAME, "restore-taskbar.exe")), "among the open programs");
        assert_eq!(bevel_core::own_shortcuts::RESTORE_PROGRAM, "restore-taskbar.exe");
        for (_, file) in start_menu::companions() {
            let line = format!(
                r#"Source: "{file}"; DestDir: "{{app}}\programs"; Flags: ignoreversion uninsneveruninstall; Check: NotLeftOpen('{file}'); BeforeInstall: WaitForFile('programs\{file}')"#
            );
            assert!(files.contains(&line.as_str()), "{line}");
        }
        assert!(files.iter().all(|l| !l.contains(".txt") && !l.contains('*')), "no data file, no wildcard");
        // The uninstaller deletes exactly the program files, then the two folders if empty: never a
        // data file, never a whole folder, never a wildcard. The old art files go before, by name
        // (`DeleteOldArtFiles`, `IsOldArtName`: the core's `is_old_file_name`; an outside review of
        // 2026-12-12, finding 15: the wildcard bevel95.old.*.dat took a copy the person kept).
        let deletes: Vec<&str> = iss.split("\n[UninstallDelete]\n").nth(1).unwrap().split("\n[").next().unwrap().lines().filter(|l| !l.starts_with(';') && !l.trim().is_empty()).collect();
        assert!(deletes.iter().all(|l| !l.contains('*') && !l.contains('?')), "no wildcard");
        assert!(iss.contains("    usUninstall:\n      begin\n        PrepareUninstall;\n        DeleteOldArtFiles;\n      end;"));
        for named in ["bevel95.old.dat", "bevel95.old.<16 hex digits>.dat", "bevel95.old.<1 to 10 digits>.dat", "bevel95.old.other.dat"] {
            assert!(iss.contains(named), "{named}");
        }
        assert!(iss.contains("Hex := Length(Middle) = 16;") && iss.contains("Digits := (Length(Middle) >= 1) and (Length(Middle) <= 10);"));
        let mut expected = vec![
            r#"Type: files; Name: "{app}\bevel95.exe""#.to_string(),
            r#"Type: files; Name: "{app}\bevel95.dat""#.to_string(),
            r#"Type: files; Name: "{app}\restore-taskbar.exe""#.to_string(),
        ];
        expected.extend(start_menu::companions().map(|(_, file)| format!(r#"Type: files; Name: "{{app}}\programs\{file}""#)));
        expected.push(r#"Type: dirifempty; Name: "{app}\programs""#.to_string());
        expected.push(r#"Type: dirifempty; Name: "{app}""#.to_string());
        assert_eq!(deletes, expected);
        // The uninstaller's checks of program files left over name every program too.
        for (_, file) in start_menu::companions() {
            assert!(iss.contains(&format!("NoteIfLeft(Result, 'programs\\{file}');")), "{file}");
        }
        assert!(iss.contains("NoteIfLeft(Result, 'restore-taskbar.exe');"));
        assert!(iss.contains("'--prepare-uninstall \"'") && iss.contains("        PrepareUninstall;\n") && iss.contains("usPostUninstall: AfterTheFiles;"));
        // The review of 2026-12-06. M1: a missing program, or one that cannot start, leads to the
        // question (No the default; silent: No) after the folder test, never to a dead end. S1: 0 counts
        // only with the answer's "prepared" line; an older program's 2 has its own words. S3: program
        // files left keep the entry, never with a quiet command. One install or removal at a time.
        assert!(iss.contains("ProgramNotRun('Bevel95''s own program is missing (an antivirus may have removed it)');"));
        assert!(iss.contains("mbConfirmation, MB_YESNO or MB_DEFBUTTON2) <> IDYES then") && iss.contains("run the Bevel95 installer again"));
        assert!(iss.contains("  if not IsOwnFolder then\n  begin\n    TellUninstall(NotOwnFolderWords, mbError);\n    Abort;\n  end;\n  if BevelSilent then\n  begin"));
        assert!(iss.contains("ExpandConstant('{%LOCALAPPDATA|{localappdata}}\\Bevel95')"), "the same folder as DefaultDirName");
        assert!(iss.contains("if UninstallAnswer[I] = 'prepared' then") && iss.contains(&format!("'{UNINSTALL_PREPARED_LINE}'")));
        assert!(iss.contains("  OlderProgram = 2;") && iss.contains("Run the Bevel95 installer again to bring it up to date, then uninstall."));
        assert!(iss.contains("procedure KeepEntryForLeftFiles;") && iss.contains("'\" --uninstall'") && !iss.contains("RegWriteStringValue(HKCU, EntryKey, 'QuietUninstallString'"));
        assert!(iss.contains(&format!("BusyMutex = '{BUSY_MUTEX}';")) && iss.contains("function InitializeSetup: Boolean;\nbegin\n  Result := TakeBusy;") && iss.contains("function InitializeUninstall: Boolean;\nbegin\n  Result := TakeBusy;"));
        assert!(iss.contains(&format!("Result := '{}';", BUSY.replace("\n\n", "' + #13#10#13#10 + '"))), "the same words on both sides");
        assert!(iss.contains(r"Result := 'Software\Microsoft\Windows\CurrentVersion\Uninstall\Bevel95';"));
        assert_eq!(entry_key(), "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Bevel95");
        // M1 after the person's decision of 2026-12-06: Yes also removes Bevel95's own desktop
        // shortcuts (every name they have had, as Remove's own_links_on) and Start with Windows (the
        // same value and keys as autostart.rs), only when they point at this copy.
        assert!(iss.contains(&format!("RemoveOwnLink(Result, '{}', False);", bevel_core::own_shortcuts::START_NAME)));
        for name in bevel_core::own_shortcuts::exit_names(None) {
            assert!(iss.contains(&format!("RemoveOwnLink(Result, '{name}', True);")), "{name}");
        }
        assert!(iss.contains(&format!("(Trim(Args) <> '{}')", bevel_core::own_shortcuts::EXIT_ARGUMENTS)));
        // Both forms of the exit shortcut (2026-12-06): restore-taskbar.exe with no arguments too.
        assert!(iss.contains(&format!(
            "ToRestore := ExitShortcut and (CompareText(Target, ExpandConstant('{{app}}\\{}')) = 0);",
            bevel_core::own_shortcuts::RESTORE_PROGRAM
        )));
        assert!(iss.contains(&format!("(ToRestore and (Trim(Args) <> '{}'))", bevel_core::own_shortcuts::RESTORE_ARGUMENTS)));
        assert!(iss.contains("  RunValue = 'Bevel95';"));
        assert!(iss.contains(r"Result := 'Software\Microsoft\Windows\CurrentVersion\Run';"));
        assert!(iss.contains(r"Result := 'Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run';"));
        assert!(iss.contains("  if FilesOnly then\n    FilesOnlyLeft := OwnShortcutsOff + StartWithWindowsOff;"));
        for setting in [
            "PrivilegesRequired=lowest",
            "DefaultDirName={%LOCALAPPDATA|{localappdata}}\\Bevel95",
            "UsePreviousAppDir=no",
            "DisableDirPage=yes",
            "Uninstallable=yes",
            "CreateUninstallRegKey=no",
            "CloseApplications=no",
            "RestartApplications=no",
        ] {
            assert!(iss.lines().any(|l| l == setting), "{setting}");
        }
        assert!(!iss.contains("\n[Registry]") && !iss.contains("\n[Icons]") && !iss.contains("\n[InstallDelete]"));
        // One [Run] entry: the Finished page's "Start Bevel95", never as the installer's child
        // (Explorer starts it), never under a silent install.
        let run: Vec<&str> = iss.split("\n[Run]\n").nth(1).unwrap().split("\n[").next().unwrap().lines().filter(|l| !l.starts_with(';') && !l.trim().is_empty()).collect();
        assert_eq!(run, [r#"Filename: "{code:StartFile}"; Parameters: "{code:StartParams}"; WorkingDir: "{app}"; Description: "Start Bevel95"; Flags: postinstall nowait skipifsilent; Check: StartOffered"#]);
        assert!(iss.contains("Result := ExpandConstant('{win}\\explorer.exe');"));
        for (name, code) in [
            ("Prepared", PREPARED),
            ("PreparedBarClosed", PREPARED_BAR_CLOSED),
            ("PrepareCancelled", PREPARE_CANCELLED),
            ("PrepareCannot", PREPARE_CANNOT),
            ("PrepareRefused", PREPARE_REFUSED),
            ("FinishFailedCode", FINISH_FAILED),
            ("FinishNotDone", FINISH_NOT_DONE),
            ("UninstallPrepared", UNINSTALL_PREPARED),
            ("UninstallCancelled", UNINSTALL_CANCELLED),
            ("UninstallStopped", UNINSTALL_STOPPED),
            ("UninstallRefused", UNINSTALL_REFUSED),
            ("UninstallNoArguments", UNINSTALL_NO_ARGUMENTS),
            ("UninstallNoAnswerFile", UNINSTALL_NO_ANSWER_FILE),
            ("UninstallPreparedUnsaid", UNINSTALL_PREPARED_UNSAID),
        ] {
            assert!(iss.contains(&format!("  {name} = {code};")), "{name}");
        }
        assert!(iss.contains(&format!("BarClass = '{}';", bar::BAR_CLASS)));
        assert!(iss.contains("'--prepare-install \"'") && iss.contains("'--finish-install update'") && iss.contains("'--finish-install first'"));
        // The review of 2026-12-05, W2: no elevated start is refused by the script (UAC off and the
        // built-in Administrator could never install); the prepare step refuses another user only.
        assert!(!iss.contains("IsAdmin"), "no IsAdmin test is left in the script");
        // W8 and S5: after a finish step no bar is started unless the step stopped before the bar
        // and the installed bar says its art file fits; never after FinishFailedCode.
        assert!(iss.contains("'--art-fits'"));
        // Every start of the bar by the script (four: a crashed prepare step, a finish step that did
        // not get as far as the bar, an install given up after the bar was closed, and a crashed
        // --prepare-uninstall after it closed the bar) asks it first.
        assert_eq!(iss.matches("StartBar;").count(), 2, "StartBar is called in one place only");
        assert!(iss.contains("procedure StartBarIfItFits;\nbegin\n  if InstalledBarFits then\n    StartBar;\nend;"));
        assert_eq!(iss.matches("StartBarIfItFits;").count(), 5, "the procedure and its four calls");
        // The review of 2026-12-04: a finish that failed is never reported as installed and gives a
        // non-zero exit code (M1, M2); /SILENT with /SUPPRESSMSGBOXES is silent for Bevel95's own
        // steps too (S1).
        assert!(iss.contains("function GetCustomSetupExitCode: Integer;") && iss.contains("    if Code <> 0 then\n    begin\n      FinishFailed := True;"));
        assert!(iss.contains("HasParam('/VERYSILENT') or (HasParam('/SILENT') and HasParam('/SUPPRESSMSGBOXES'))"));
        assert!(iss.contains("#ifdef SetupIcon\n"));
        // 2026-12-08 (a person's antivirus blocked every unpacked copy): when Windows refuses to start
        // Bevel95's program, Exec's ResultCode is Windows' error. Every waited start of it goes through
        // RunBevel (the prepare, finish and prepare-uninstall steps; --art-fits only logs), whose seam
        // is dead outside Bevel95's test mode; the codes are Windows' own.
        use windows_sys::Win32::Foundation::{ERROR_ACCESS_DENIED, ERROR_FILE_NOT_FOUND, ERROR_VIRUS_INFECTED};
        assert!(iss.contains(&format!("  ErrorFileNotFound = {ERROR_FILE_NOT_FOUND};")));
        assert!(iss.contains(&format!("  ErrorAccessDenied = {ERROR_ACCESS_DENIED};")));
        assert!(iss.contains(&format!("  ErrorVirusInfected = {ERROR_VIRUS_INFECTED};")));
        assert_eq!(iss.matches("ewWaitUntilTerminated").count(), 2, "RunBevel and --art-fits only");
        assert_eq!(iss.matches("RunBevel(").count(), 4, "the function and its three calls");
        assert!(iss.contains("  if GetEnv('BEVEL95_SETUP_TEST') <> '' then\n    Fake := GetEnv('BEVEL95_TEST_START_FAILS');"));
        assert_eq!(iss.matches("BEVEL95_TEST_START_FAILS").count(), 3, "read in one place only (and named in a comment and the log)");
        assert_eq!(iss.matches("if Code = ErrorVirusInfected then").count(), 3, "each of the three places");
        assert_eq!(iss.matches("else if MaybeRemoved(Code) then").count(), 3, "each of the three places");
        // Before the files nothing was changed; after them that would not be true.
        assert!(iss.contains("', or use the portable zip from the same download page instead.' + #13#10#13#10 + 'Nothing was changed.'"));
        assert!(iss.contains("'Bevel95''s program could not be started: it is missing or blocked just after it was unpacked."));
        assert!(iss.contains("SuppressibleMsgBox('The new files are in place, but Bevel95 could not be started.' + #13#10#13#10 + VirusWords"));
        assert!(iss.contains("SuppressibleMsgBox('The new files are in place, but Bevel95 could not be started: its program is missing or blocked just after it was copied."));
        assert_eq!(iss.matches("Nothing was changed.").count(), 6, "BUSY, and the prepare step's: cannot, refused, its general one and the two new cases");
    }

    /// W2: only another user than the signed-in shell's is refused; the same user, elevated or not
    /// (User Account Control off, the built-in Administrator), and a session without a shell window
    /// install. This test runs as the signed-in person (or, on GitHub's runner, with no shell).
    #[test]
    fn only_another_user_is_refused() {
        assert!(refused_for(ShellUser::Other));
        assert!(!refused_for(ShellUser::Same));
        assert!(!refused_for(ShellUser::NoShell));
        assert_ne!(shell_user(), ShellUser::Other, "this test's own user is the shell's, or there is no shell");
        assert!(ANOTHER_USER.contains("Run as administrator") && ANOTHER_USER.contains("Nothing was changed"));
    }

    /// `--prepare-install` takes only the installed folder it knows; on a first install it does
    /// nothing and writes nothing (not even the folder); over a copy it sets the art file aside under
    /// its fingerprint (the scratch copy's bar does not run, no program of it is open). Its answer
    /// file is UTF-8 with a byte-order mark, one `say` line a paragraph line.
    #[test]
    fn preparing_the_install_takes_only_the_installed_folder() {
        let base = std::env::current_exe().unwrap().with_file_name(format!("bevel95-prepare-install-test-{}", std::process::id()));
        let dir = base.join("Bevel95");
        // Another folder: refused, nothing written anywhere (the installer has its own words for it;
        // the review of 2026-12-04, S3), the answer file neither.
        let mut said = PrepareAnswer::default();
        assert_eq!(prepare_in(&base.join("Elsewhere"), &dir, false, &mut said), PREPARE_REFUSED);
        assert!(said.lines.is_empty(), "{:?}", said.lines);
        assert!(!base.exists(), "nothing written");
        let answer = std::env::temp_dir().join(format!("bevel95-prepare-answer-test-{}", std::process::id()));
        fs::write(&answer, b"someone's file").unwrap();
        let args: Vec<String> = ["--prepare-install", &base.join("Elsewhere").display().to_string(), &answer.display().to_string()].map(String::from).to_vec();
        assert_eq!(prepare_install(&args), PREPARE_REFUSED);
        assert_eq!(fs::read(&answer).unwrap(), b"someone's file", "a refused call writes nothing, not the answer file either");
        let _ = fs::remove_file(&answer);
        // A first install (%LOCALAPPDATA% is there, Bevel95's folder not yet): nothing to do, nothing written.
        fs::create_dir_all(&base).unwrap();
        let mut said = PrepareAnswer::default();
        assert_eq!(prepare_in(&dir, &dir, true, &mut said), PREPARED);
        assert!(said.lines.is_empty() && !dir.exists());
        // Over a copy: the art file renamed aside, by its fingerprint; nothing left open.
        fs::create_dir_all(dir.join("programs")).unwrap();
        fs::write(dir.join("bevel95.exe"), b"MZ bar").unwrap();
        let older = version_art(9);
        fs::write(dir.join("bevel95.dat"), &older).unwrap();
        fs::write(dir.join("settings.txt"), "# Bevel95 settings\n").unwrap();
        let mut said = PrepareAnswer::default();
        assert_eq!(prepare_in(&dir.join("."), &dir, false, &mut said), PREPARED);
        assert!(said.lines.is_empty(), "{:?}", said.lines);
        assert!(!dir.join("bevel95.dat").exists());
        assert_eq!(fs::read(kept_as(&dir, &older)).unwrap(), older);
        assert_eq!(fs::read_to_string(dir.join("settings.txt")).unwrap(), "# Bevel95 settings\n", "settings untouched");
        // The answer file.
        let mut said = PrepareAnswer::default();
        said.left("calculator.exe");
        said.say("One.\n\nTwo.");
        let file = base.join("prepare-answer");
        said.write(&file).unwrap();
        assert_eq!(fs::read(&file).unwrap(), "\u{feff}left calculator.exe\r\nsay One.\r\nsay \r\nsay Two.\r\n".as_bytes());
        // A redirected folder (a junction to another place, such as a portable copy's) is refused,
        // as Setup's own `stage` refused it (S4); so is a redirected programs folder.
        let other = base.join("Portable copy");
        fs::create_dir_all(&other).unwrap();
        let link = base.join("Linked");
        let made = bevel_winkit::quiet::command("cmd.exe").args(["/c", "mklink", "/J"]).arg(&link).arg(&other).stdout(std::process::Stdio::null()).status();
        assert!(made.is_ok_and(|s| s.success()), "a junction made");
        assert!(folder_refused(&link, &link), "the folder itself redirected");
        assert!(!folder_refused(&dir, &dir), "a plain folder");
        fs::remove_dir_all(dir.join("programs")).unwrap();
        let made = bevel_winkit::quiet::command("cmd.exe").args(["/c", "mklink", "/J"]).arg(dir.join("programs")).arg(&other).stdout(std::process::Stdio::null()).status();
        assert!(made.is_ok_and(|s| s.success()));
        assert!(folder_refused(&dir, &dir), "its programs folder redirected");
        let mut said = PrepareAnswer::default();
        assert_eq!(prepare_in(&dir, &dir, true, &mut said), PREPARE_REFUSED);
        fs::remove_dir(dir.join("programs")).unwrap();
        fs::remove_dir(&link).unwrap();
        fs::remove_dir_all(&base).unwrap();
    }
}
