//! Finding the windows that belong on the taskbar, and what the bar needs to show them:
//! title, program (for grouping), app name and icon. Also what a click does to them.

use std::collections::{HashMap, HashSet};
use std::ffi::c_void;
use std::path::Path;
use std::ptr::{null, null_mut};
use std::sync::OnceLock;

use bevel_core::fb::Icon;
use bevel_core::tasks::WindowInfo;
use bevel_core::window_icons::{self, Places};
use bevel_core::bar_menu::Arrange;
use bevel_core::window_menu::{GroupCommand, WindowCommand, WindowState};
use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::UI::Shell::Common::ITEMIDLIST;
use windows_sys::Win32::UI::Shell::{
    FOLDERID_ComputerFolder, FOLDERID_ControlPanelFolder, FOLDERID_Documents, FOLDERID_RecycleBinFolder,
    SHGFI_DISPLAYNAME, SHGFI_PIDL, SHGetKnownFolderIDList, SHParseDisplayName,
};
use windows_sys::core::GUID;
use windows_sys::Win32::Foundation::{CloseHandle, ERROR_ACCESS_DENIED, GetLastError, HWND, LPARAM};
use windows_sys::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows_sys::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
use windows_sys::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows_sys::Win32::UI::Shell::{SHFILEINFOW, SHGFI_ICON, SHGFI_SMALLICON, SHGetFileInfoW, ShellExecuteW};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CS_NOCLOSE, CascadeWindows, DestroyIcon, EnumWindows, GetWindowPlacement, IsHungAppWindow, SetWindowPlacement, WINDOWPLACEMENT, GA_ROOTOWNER, GCL_STYLE, GCLP_HICON,
    GCLP_HICONSM, GW_OWNER, GWL_EXSTYLE, GWL_STYLE, GetAncestor, GetClassLongPtrW, GetClassNameW, GetForegroundWindow,
    GetWindow, GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, HICON,
    ICON_BIG,
    ICON_SMALL, ICON_SMALL2, IsIconic, IsWindow, IsWindowVisible, IsZoomed, MDITILE_HORIZONTAL, MDITILE_VERTICAL, PostMessageW,
    SC_CLOSE, SC_MAXIMIZE, SC_MINIMIZE, SC_MOVE, SC_RESTORE, SC_SIZE, SMTO_ABORTIFHUNG, SW_MINIMIZE, SW_RESTORE,
    SHOW_WINDOW_CMD, SW_SHOWNORMAL, SendMessageTimeoutW, SetForegroundWindow, ShowWindowAsync, TileWindows, WM_GETICON,
    WM_SYSCOMMAND, WS_EX_APPWINDOW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_THICKFRAME,
};
use windows_sys::core::BOOL;

use crate::log::log;
use crate::util::{Forward, bring_forward, wide};

/// Every window that belongs on the taskbar, oldest-looking first. Windows' own rule: it is
/// visible, not cloaked (Windows cloaks suspended apps and windows on other virtual
/// desktops), has a title, and is either marked as an app window or is neither owned by
/// another window nor a tool window.
pub fn taskbar_windows() -> Vec<HWND> {
    let mut all: Vec<HWND> = Vec::new();
    // SAFETY: `collect` only pushes into the Vec passed through `lparam`, which outlives the call.
    unsafe { EnumWindows(Some(collect), &mut all as *mut Vec<HWND> as LPARAM) };
    // EnumWindows lists front to back; reversed, the window used longest ago comes first.
    all.into_iter().rev().filter(|&h| belongs_on_taskbar(h)).collect()
}

unsafe extern "system" fn collect(hwnd: HWND, lparam: LPARAM) -> BOOL {
    // SAFETY: `lparam` is the &mut Vec<HWND> given to EnumWindows above.
    let all = unsafe { &mut *(lparam as *mut Vec<HWND>) };
    all.push(hwnd);
    1
}

pub(crate) fn belongs_on_taskbar(hwnd: HWND) -> bool {
    // The classic desktop never does, and asking it for its title would wait for its thread,
    // which Explorer's can hold up (`desktop.rs`); nor do the Monitor Lines (brief 102).
    if crate::desktop::is_ours(hwnd) || crate::monitor_lines::is_ours(hwnd) || crate::orb_cap::is_ours(hwnd) {
        return false;
    }
    // SAFETY: read-only queries; all accept any window handle.
    unsafe {
        if IsWindowVisible(hwnd) == 0 || GetWindowTextLengthW(hwnd) == 0 {
            return false;
        }
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
        let owned = !GetWindow(hwnd, GW_OWNER).is_null();
        if ex & WS_EX_APPWINDOW == 0 && (owned || ex & (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE) != 0) {
            return false;
        }
    }
    // The desktop itself is a visible, titled window too.
    !is_cloaked(hwnd) && !matches!(class_name(hwnd).as_str(), "Progman" | "WorkerW")
}

pub fn is_cloaked(hwnd: HWND) -> bool {
    let mut cloaked: u32 = 0;
    // SAFETY: a 4-byte out-buffer, as DWMWA_CLOAKED needs.
    let hr =
        unsafe { DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED as u32, (&mut cloaked as *mut u32).cast::<c_void>(), 4) };
    hr == 0 && cloaked != 0
}

pub fn class_name(hwnd: HWND) -> String {
    let mut buf = [0u16; 256];
    // SAFETY: the buffer length is passed.
    let n = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) }.max(0) as usize;
    String::from_utf16_lossy(&buf[..n])
}

/// A window's title. (For other programs' windows Windows answers this itself, so a hung
/// program cannot make the bar hang.)
pub fn title(hwnd: HWND) -> String {
    // SAFETY: the buffer is one longer than the reported length, which is passed.
    unsafe {
        let len = GetWindowTextLengthW(hwnd).max(0) as usize;
        let mut buf = vec![0u16; len + 1];
        let n = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32).max(0) as usize;
        String::from_utf16_lossy(&buf[..n.min(len)])
    }
}

/// The program behind a window: full path and display name ("Notepad").
#[derive(Clone, Debug, Default)]
pub struct Program {
    pub path: String,
    pub name: String,
}

/// Program lookups, cached per process (it reads the program file's version information).
#[derive(Default)]
pub struct Programs {
    by_pid: HashMap<u32, Program>,
}

impl Programs {
    pub fn of(&mut self, hwnd: HWND) -> Program {
        let pid = process_id(hwnd);
        self.by_pid
            .entry(pid)
            .or_insert_with(|| {
                let path = process_path(pid).unwrap_or_default();
                let name = file_description(&path).unwrap_or_else(|| {
                    Path::new(&path).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
                });
                Program { path, name }
            })
            .clone()
    }

    /// Forgets processes that no longer have taskbar windows (their ids get reused).
    pub fn keep_only(&mut self, windows: &[HWND]) {
        let alive: HashSet<u32> = windows.iter().map(|&h| process_id(h)).collect();
        self.by_pid.retain(|pid, _| alive.contains(pid));
    }
}

fn process_id(hwnd: HWND) -> u32 {
    let mut pid = 0;
    // SAFETY: a valid out-pointer.
    unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
    pid
}

/// The full path of the program a window belongs to ("" if Windows will not say).
pub fn program_path(hwnd: HWND) -> String {
    process_path(process_id(hwnd)).unwrap_or_default()
}

/// A window as the log may show it: its kind in Bevel95's own words (`kind_of`) and its program's
/// file name, never its title or class (no private text in the log).
pub fn describe(hwnd: HWND) -> String {
    let path = program_path(hwnd);
    let exe = path.rsplit(['\\', '/']).next().filter(|s| !s.is_empty()).unwrap_or("an unknown program");
    format!("{} ({exe})", kind_of(hwnd))
}

/// The kind of a window as the log may say it, in Bevel95's own words from a fixed list: never
/// its class, which can carry another program's name (WPF's `HwndWrapper[<program>;..]`; the
/// review of brief 90, R5).
pub fn kind_of(hwnd: HWND) -> &'static str {
    if hwnd.is_null() {
        return "no window";
    }
    if !exists(hwnd) {
        return "a window that is gone";
    }
    if is_own(hwnd) {
        return "one of Bevel95's windows";
    }
    window_kind(&class_name(hwnd))
}

/// `kind_of` by a window's class (Windows' own classes; anything else is another program's).
fn window_kind(class: &str) -> &'static str {
    match class {
        "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "NotifyIconOverflowWindow" | "TopLevelWindowForOverflowXamlIsland" => {
            "Windows' own taskbar"
        }
        "Windows.UI.Core.CoreWindow" | "Shell_LightDismissOverlay" | "StartMenuSizingFrame" | "XamlExplorerHostIslandWindow" => {
            "Windows' own Start or one of its panels"
        }
        "Progman" | "WorkerW" | "SHELLDLL_DefView" => "Windows' own desktop",
        "#32768" => "a menu",
        "#32770" => "a dialog box",
        "tooltips_class32" => "a tooltip",
        "ApplicationFrameWindow" => "a Store app's window",
        "ConsoleWindowClass" | "PseudoConsoleWindow" => "a console window",
        "" => "a window without a class",
        _ => "another program's window",
    }
}

/// A window's Store-app identity ("<package family>!<app>"), if it has one: the window's own
/// (`shell::window_app_id`: also a frame window hosting a Store app), else its process's when the
/// process runs from a package (today's Notepad and Paint). Never the title.
pub fn app_id(hwnd: HWND) -> Option<String> {
    use windows_sys::Win32::Storage::Packaging::Appx::GetApplicationUserModelId;
    if let Some(id) = bevel_winkit::shell::window_app_id(hwnd as isize) {
        return Some(id);
    }
    let pid = process_id(hwnd);
    // SAFETY: the handle is closed after use; the buffer's length is passed in and out.
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return None;
        }
        let mut buf = vec![0u16; 256];
        let mut len = buf.len() as u32;
        let r = GetApplicationUserModelId(process, &mut len, buf.as_mut_ptr());
        CloseHandle(process);
        if r != 0 {
            return None;
        }
        let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        (n > 0).then(|| String::from_utf16_lossy(&buf[..n]))
    }
}

fn process_path(pid: u32) -> Option<String> {
    // SAFETY: the handle is closed after use; the buffer size is passed in and out.
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return None;
        }
        let mut buf = vec![0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut len);
        CloseHandle(process);
        (ok != 0).then(|| String::from_utf16_lossy(&buf[..len as usize]))
    }
}

/// The "File description" from a program file's version information ("Google Chrome").
pub fn file_description(path: &str) -> Option<String> {
    if path.is_empty() {
        return None;
    }
    let file = wide(path);
    // SAFETY: buffers sized as Windows reports; VerQueryValueW returns pointers into `data`,
    // which are only read while `data` is alive.
    unsafe {
        let size = GetFileVersionInfoSizeW(file.as_ptr(), null_mut());
        if size == 0 {
            return None;
        }
        let mut data = vec![0u8; size as usize];
        if GetFileVersionInfoW(file.as_ptr(), 0, size, data.as_mut_ptr().cast()) == 0 {
            return None;
        }
        let mut value: *mut c_void = null_mut();
        let mut len = 0u32;
        let translation = wide("\\VarFileInfo\\Translation");
        let (language, code_page) =
            if VerQueryValueW(data.as_ptr().cast(), translation.as_ptr(), &mut value, &mut len) != 0 && len >= 4 {
                let pair = value as *const u16;
                (*pair, *pair.add(1))
            } else {
                (0x0409, 0x04B0) // US English, Unicode: the usual default
            };
        let key = wide(&format!("\\StringFileInfo\\{language:04x}{code_page:04x}\\FileDescription"));
        if VerQueryValueW(data.as_ptr().cast(), key.as_ptr(), &mut value, &mut len) == 0 || len == 0 {
            return None;
        }
        let text = String::from_utf16_lossy(std::slice::from_raw_parts(value as *const u16, len as usize));
        let text = text.trim_end_matches('\0').trim();
        (!text.is_empty()).then(|| text.to_string())
    }
}

/// What the bar's grouping needs to know about a window (`flashing` is filled in later).
pub fn window_info(hwnd: HWND, programs: &mut Programs) -> WindowInfo {
    let program = programs.of(hwnd);
    let exe = Path::new(&program.path).file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
    let (class, raw_title) = (class_name(hwnd), title(hwnd));
    // The place File Explorer's window shows, asked of its shell view off this thread
    // (`explorer_place`); the kind and the name come from it in any language, the title only until
    // it is read.
    let place = (exe.eq_ignore_ascii_case("explorer.exe") && class == "CabinetWClass")
        .then(|| crate::explorer_place::place_of(hwnd, &raw_title))
        .flatten();
    let classic = window_icons::classify(&exe, &class, &raw_title, places(), place.as_ref());
    let title = window_icons::classic_title(&exe, &class, &raw_title, places(), place.as_ref());
    let (group, app_name) = if exe.eq_ignore_ascii_case("ApplicationFrameHost.exe") {
        // Modern apps (Settings, Calculator, ...) all run inside this one helper program;
        // tell them apart by title rather than lumping them together.
        (format!("frame:{title}"), title.clone())
    } else if program.path.is_empty() {
        (format!("class:{class}"), title.clone())
    } else {
        bevel_core::tasks::button_of(program.path.to_lowercase(), program.name, classic)
    };
    WindowInfo { id: hwnd as u64, title, group, app_name, flashing: false, classic }
}

/// The names Explorer shows for the places that have a classic picture of their own (in this
/// Windows' language), read once.
fn places() -> &'static Places {
    static PLACES: OnceLock<Places> = OnceLock::new();
    PLACES.get_or_init(|| {
        let mut places = Places::default();
        if let Some(path) = crate::start_menu::known_folder(&FOLDERID_Documents) {
            let path = path.display().to_string();
            places.documents.extend(path_display_name(&path));
            places.documents.push(path);
        }
        places.my_computer.extend(known_folder_name(&FOLDERID_ComputerFolder));
        // Windows 11's Home, where File Explorer opens (it has no known-folder id).
        places.my_computer.extend(parsed_name("::{F874310E-B6B7-47DC-BC84-B9E6B38F5903}"));
        places.recycle_bin.extend(known_folder_name(&FOLDERID_RecycleBinFolder));
        places.control_panel.extend(known_folder_name(&FOLDERID_ControlPanelFolder));
        // Control Panel's category view, beside its list of all items.
        places.control_panel.extend(parsed_name("::{26EE0668-A00A-44D7-9371-BEB064C98683}"));
        log(&format!(
            "classic icons go to these places (names known, not logged): documents {}, my computer {}, recycle bin {}, control panel {}",
            places.documents.len(),
            places.my_computer.len(),
            places.recycle_bin.len(),
            places.control_panel.len()
        ));
        places
    })
}

/// `places` for the ignored tests of `explorer_place`.
#[cfg(test)]
pub(crate) fn places_for_tests() -> &'static Places {
    places()
}

/// The name Explorer shows for a file or folder.
fn path_display_name(path: &str) -> Option<String> {
    let path = wide(path);
    let mut info = SHFILEINFOW::default();
    // SAFETY: a null-terminated path and a correctly sized out-struct.
    let ok = unsafe { SHGetFileInfoW(path.as_ptr(), 0, &mut info, size_of::<SHFILEINFOW>() as u32, SHGFI_DISPLAYNAME) };
    (ok != 0).then(|| text_of(&info.szDisplayName))
}

/// The name Explorer shows for a known folder that is not a folder on disk (This PC, ...).
fn known_folder_name(id: &GUID) -> Option<String> {
    let mut list: *mut ITEMIDLIST = null_mut();
    // SAFETY: a valid id and out-pointer; `list_name` frees the list.
    unsafe { (SHGetKnownFolderIDList(id, 0, null_mut(), &mut list) == 0).then(|| list_name(list)).flatten() }
}

/// The name Explorer shows for a shell parsing name such as "::{CLSID}".
fn parsed_name(parsing_name: &str) -> Option<String> {
    let name = wide(parsing_name);
    let (mut list, mut attributes): (*mut ITEMIDLIST, u32) = (null_mut(), 0);
    // SAFETY: a null-terminated name and valid out-pointers; `list_name` frees the list.
    unsafe {
        (SHParseDisplayName(name.as_ptr(), null_mut(), &mut list, 0, &mut attributes) == 0)
            .then(|| list_name(list))
            .flatten()
    }
}

/// # Safety
/// `list` is null or an item list from the shell, which is freed here.
unsafe fn list_name(list: *mut ITEMIDLIST) -> Option<String> {
    if list.is_null() {
        return None;
    }
    let mut info = SHFILEINFOW::default();
    let flags = SHGFI_PIDL | SHGFI_DISPLAYNAME;
    // SAFETY: with SHGFI_PIDL the first argument is the item list; the out-struct is sized.
    let ok = unsafe { SHGetFileInfoW(list as *const u16, 0, &mut info, size_of::<SHFILEINFOW>() as u32, flags) };
    // SAFETY: the shell allocated the list with the COM allocator.
    unsafe { CoTaskMemFree(list as *const c_void) };
    (ok != 0).then(|| text_of(&info.szDisplayName))
}

fn text_of(buf: &[u16]) -> String {
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len])
}

/// The window's 16×16 icon as pixels: its own small icon, else its class's, else the
/// program file's.
pub fn icon(hwnd: HWND, program_path: &str) -> Option<Icon> {
    let own = icon_read(hwnd, program_path)?;
    // Today's picture: converted for the old style once (`bevel_core::icon_style`; a picture of the
    // old kind, as Bevel95's own windows', is left alone). Its largest: the window's own large
    // picture, else the program file's.
    use bevel_core::icon_style::{Live, prepare};
    Some(prepare(Live::from_windows(own), || {
        let big = window_big_icon(hwnd).filter(|b| b.width > 16).or_else(|| {
            use windows_sys::Win32::UI::Shell::SHGFI_SYSICONINDEX;
            shell_file_info(program_path, SHGFI_SYSICONINDEX).and_then(|info| bevel_winkit::shell::biggest_at(info.iIcon))
        });
        big.map(Live::from_windows)
    }))
    // A program of the icon pack (`bevel_core::icon_pack`): its windows show the pack's picture.
    .map(|icon| bevel_core::icon_pack::mark(icon, program_path))
}

fn icon_read(hwnd: HWND, program_path: &str) -> Option<Icon> {
    if let Some(handle) = window_icon(hwnd) {
        return icon_pixels(handle); // the window's own icon: not ours to destroy
    }
    let path = wide(program_path);
    let mut info = SHFILEINFOW::default();
    // SAFETY: a correctly sized out-struct; the icon we get is ours to destroy.
    unsafe {
        SHGetFileInfoW(path.as_ptr(), 0, &mut info, size_of::<SHFILEINFOW>() as u32, SHGFI_ICON | SHGFI_SMALLICON);
        if info.hIcon.is_null() {
            return None;
        }
        let pixels = icon_pixels(info.hIcon);
        DestroyIcon(info.hIcon);
        pixels
    }
}

/// What the shell says about `path` (SHGetFileInfo with `flags`): a file by its path; a
/// Store-style app (`programs::APP_PREFIX` and its ID, brief 123: it has no file) by its place among
/// the shell's own things, an item list, as `start_menu` asks for the Programs menu's small
/// pictures. `None` when the shell does not know it.
fn shell_file_info(path: &str, flags: u32) -> Option<SHFILEINFOW> {
    let wide_path = wide(path);
    let mut info = SHFILEINFOW::default();
    let size = size_of::<SHFILEINFOW>() as u32;
    // SAFETY: a null-terminated name and a correctly sized out-struct; the item list the shell
    // makes is freed again. Whatever the flags put into `info` (an icon) is the caller's.
    unsafe {
        if !path.starts_with(bevel_core::programs::APP_PREFIX) {
            return (SHGetFileInfoW(wide_path.as_ptr(), 0, &mut info, size, flags) != 0).then_some(info);
        }
        let mut id: *mut ITEMIDLIST = null_mut();
        if SHParseDisplayName(wide_path.as_ptr(), null_mut(), &mut id, 0, null_mut()) != 0 || id.is_null() {
            return None;
        }
        let ok = SHGetFileInfoW(id as *const u16, 0, &mut info, size, flags | SHGFI_PIDL) != 0;
        windows_sys::Win32::UI::Shell::ILFree(id);
        ok.then_some(info)
    }
}

/// The shell's 32×32 picture of a file (a program, a shortcut: without the shortcut's arrow;
/// Windows 7's slots, brief 114: a real 32×32, never a doubled 16×16). Read only on the Windows 7
/// store's own thread (`seven_store`), never on the bar's.
pub fn read_big_icon(path: &str) -> Option<Icon> {
    if path.is_empty() {
        return None;
    }
    let info = shell_file_info(path, SHGFI_ICON | windows_sys::Win32::UI::Shell::SHGFI_LARGEICON)?;
    // SAFETY: the icon we got is ours to destroy.
    unsafe {
        if info.hIcon.is_null() {
            None
        } else {
            // At its own size (the screen's scale: 48 at 150%), then averaged down to 32: drawn
            // straight at 32 it was shrunk crudely (the owner, 2026-11-25).
            let native = bevel_winkit::icon::icon_size(info.hIcon).unwrap_or(32).clamp(32, 256);
            let pixels = bevel_winkit::icon::icon_pixels_at(info.hIcon, native).map(|i| i.downscaled(32));
            DestroyIcon(info.hIcon);
            pixels
        }
    }
}

/// The shell's picture of a file at exactly `size`×`size` (XP's and 7's live pictures at every
/// size: the owner, 2026-11-25, "2x looks great. 1x still isn't what I'd expect": today's programs
/// ship a careless small picture and a careful large one): the file's largest real picture, the
/// system's 256×256 list's, else its 48×48 one's (only for `size` up to 48), shrunk by averaging,
/// its soft edges kept. `None` when the file has no picture larger than `size` asks (a program whose
/// largest is smaller: the shell puts it in the corner of the larger list's square), so its own
/// picture stays. Read only on the Windows 7 store's own thread (`seven_store`).
pub fn read_icon_at(path: &str, size: i32) -> Option<Icon> {
    use windows_sys::Win32::UI::Shell::{SHGFI_SYSICONINDEX, SHIL_EXTRALARGE, SHIL_JUMBO};
    if path.is_empty() || !(1..=256).contains(&size) {
        return None;
    }
    // With SHGFI_SYSICONINDEX only the index is filled.
    let info = shell_file_info(path, SHGFI_SYSICONINDEX)?;
    let large = list_picture(info.iIcon, SHIL_JUMBO, 256, 48);
    let large = large.or_else(|| if size <= 48 { list_picture(info.iIcon, SHIL_EXTRALARGE, 48, 32) } else { None });
    large.map(|icon| icon.downscaled(size))
}

/// Windows' own picture of a program with none of its own, at `size` (the shell's for a made-up
/// "x.exe", SHGFI_USEFILEATTRIBUTES: no file is looked at), from its largest list, averaged
/// down. Read on the Windows 7 store's own thread (`seven_store::DEFAULT_PROGRAM`).
pub fn read_default_program_icon(size: i32) -> Option<Icon> {
    use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_NORMAL;
    use windows_sys::Win32::UI::Shell::{SHGFI_SYSICONINDEX, SHGFI_USEFILEATTRIBUTES, SHIL_EXTRALARGE, SHIL_JUMBO};
    if !(1..=256).contains(&size) {
        return None;
    }
    let probe = wide("x.exe");
    let mut info = SHFILEINFOW::default();
    // SAFETY: a null-terminated name and a correctly sized out-struct; with SYSICONINDEX only the
    // index is filled, nothing to free.
    let ok = unsafe {
        SHGetFileInfoW(probe.as_ptr(), FILE_ATTRIBUTE_NORMAL, &mut info, size_of::<SHFILEINFOW>() as u32, SHGFI_USEFILEATTRIBUTES | SHGFI_SYSICONINDEX)
    };
    if ok == 0 {
        return None;
    }
    let large = list_picture(info.iIcon, SHIL_JUMBO, 256, 48).or_else(|| list_picture(info.iIcon, SHIL_EXTRALARGE, 48, 32));
    large.map(|icon| icon.downscaled(size))
}

/// Picture `index` of the system's image list `list_kind` (`native` square), `None` when only its
/// top-left fallback square holds anything (a smaller picture in the corner, possibly DPI-scaled).
fn list_picture(index: i32, list_kind: u32, native: i32, smaller: i32) -> Option<Icon> {
    use windows_sys::Win32::UI::Controls::{HIMAGELIST, ILD_TRANSPARENT, ImageList_GetIcon};
    use windows_sys::Win32::UI::Shell::SHGetImageList;
    /// IImageList's interface id.
    const IID_IMAGE_LIST: windows_sys::core::GUID = windows_sys::core::GUID::from_u128(0x46eb5926_582e_4017_9fdf_e8998daa0950);
    let info_icon = index;
    let mut list: *mut c_void = null_mut();
    // SAFETY: a valid interface id and out-pointer; the reference is released below. An
    // IImageList pointer is the image list's handle (documented).
    let icon = unsafe {
        if SHGetImageList(list_kind as i32, &IID_IMAGE_LIST, &mut list) < 0 || list.is_null() {
            return None;
        }
        let handle = ImageList_GetIcon(list as HIMAGELIST, info_icon, ILD_TRANSPARENT);
        bevel_winkit::com::release(list);
        if handle.is_null() {
            return None;
        }
        let pixels = bevel_winkit::icon::icon_pixels_at(handle, native);
        DestroyIcon(handle);
        pixels?
    };
    if is_padded_small_icon(&icon, smaller) {
        return None;
    }
    Some(icon)
}

fn is_padded_small_icon(icon: &Icon, smaller: i32) -> bool {
    // Issue 25: Bambu Studio's shortcut at 125% desktop DPI supplied 60x60 artwork in the
    // top-left corner of the 256x256 jumbo canvas, not a true large picture. The old 48px
    // cutoff accepted it and reduced its visible artwork to about 10x10 at a 40px final size.
    // PROVISIONAL heuristic: detect DPI-scaled fallbacks up to half the jumbo canvas. Keep
    // the existing cutoff for smaller lists, and keep large or intentionally centred artwork.
    let corner = if icon.width >= 128 { smaller.max(icon.width / 2) } else { smaller };
    (0..icon.height)
        .flat_map(|y| (0..icon.width).map(move |x| (x, y)))
        .filter(|&(x, y)| x >= corner || y >= corner)
        .all(|(x, y)| icon.pixels[(y * icon.width + x) as usize] >> 24 == 0)
}

/// A window's own large picture at its own size (32×32 mostly; larger where the program gives
/// one), for XP's task buttons above size 1 and 7's slots of a window whose program file has no
/// picture (the owner, 2026-11-25). Asked with the same 50 ms patience as its small one.
pub fn window_big_icon(hwnd: HWND) -> Option<Icon> {
    let mut result = 0usize;
    // SAFETY: asking another program for its icon, giving up after 50 ms if it hangs.
    let ok = unsafe { SendMessageTimeoutW(hwnd, WM_GETICON, ICON_BIG as usize, 0, SMTO_ABORTIFHUNG, 50, &mut result) };
    let handle = if ok != 0 && result != 0 {
        result as HICON
    } else {
        // SAFETY: a read-only query.
        let class = unsafe { GetClassLongPtrW(hwnd, GCLP_HICON) };
        if class == 0 {
            return None;
        }
        class as HICON
    };
    // The window's own icon: not ours to destroy.
    let size = bevel_winkit::icon::icon_size(handle)?.clamp(16, 256);
    bevel_winkit::icon::icon_pixels_at(handle, size)
}

/// A window's small picture drawn `size` square (the one its title bar shows: Windows 7's preview
/// of the window shows it at the screen's small icon size).
pub fn small_icon_at(hwnd: HWND, size: i32) -> Option<Icon> {
    // The window's own icon: not ours to destroy.
    bevel_winkit::icon::icon_pixels_at(window_icon(hwnd)?, size)
}

fn window_icon(hwnd: HWND) -> Option<HICON> {
    for kind in [ICON_SMALL2, ICON_SMALL, ICON_BIG] {
        let mut result = 0usize;
        // SAFETY: asking another program for its icon, giving up after 50 ms if it hangs.
        let ok = unsafe { SendMessageTimeoutW(hwnd, WM_GETICON, kind as usize, 0, SMTO_ABORTIFHUNG, 50, &mut result) };
        if ok != 0 && result != 0 {
            return Some(result as HICON);
        }
    }
    for index in [GCLP_HICONSM, GCLP_HICON] {
        // SAFETY: a read-only query.
        let handle = unsafe { GetClassLongPtrW(hwnd, index) };
        if handle != 0 {
            return Some(handle as HICON);
        }
    }
    None
}

/// Drawn on black and on white; the difference gives each pixel's transparency (shared with the
/// folder windows: `bevel_winkit::icon`).
pub use bevel_winkit::icon::icon_pixels;

/// The taskbar window that is in front: the foreground window, or the window that owns it
/// (a dialog's main window).
pub fn active_window() -> HWND {
    // SAFETY: read-only queries.
    unsafe {
        let window = GetForegroundWindow();
        if window.is_null() { window } else { GetAncestor(window, GA_ROOTOWNER) }
    }
}

/// The window is one of the bar's own process (a menu of Bevel95's, the volume control).
pub fn is_own(hwnd: HWND) -> bool {
    let mut pid = 0;
    // SAFETY: any window handle and a valid out-pointer; a plain query.
    unsafe {
        windows_sys::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId(hwnd, &mut pid) != 0
            && pid == windows_sys::Win32::System::Threading::GetCurrentProcessId()
    }
}

/// The foreground window itself (not its owner, unlike `active_window`).
pub fn foreground() -> HWND {
    // SAFETY: a read-only query.
    unsafe { GetForegroundWindow() }
}

/// The window is minimized now.
pub fn is_minimized(hwnd: HWND) -> bool {
    // SAFETY: a read-only query that accepts any handle.
    unsafe { IsIconic(hwnd) != 0 }
}

/// The window still exists.
pub fn exists(hwnd: HWND) -> bool {
    // SAFETY: a read-only query that accepts any handle.
    unsafe { IsWindow(hwnd) != 0 }
}

/// Brings a window to the front, restoring it if minimized (clicking its button).
pub fn activate(hwnd: HWND) {
    // SAFETY: calls on another program's window; ShowWindowAsync never waits for it.
    unsafe {
        if IsIconic(hwnd) != 0 {
            show_async(hwnd, SW_RESTORE);
        }
    }
    // Windows can refuse SetForegroundWindow; then our input is joined to the window in
    // front for one call, as for our own menus (`util::bring_forward`).
    match bring_forward(hwnd) {
        Forward::Direct => {}
        Forward::Joined => log(&format!(
            "SetForegroundWindow refused at first for {}; it worked with the input joined",
            kind_of(hwnd)
        )),
        Forward::Refused => log(&format!("SetForegroundWindow refused for {}, also with the input joined", kind_of(hwnd))),
    }
}

/// Minimizes a window (clicking the button of the window already in front).
pub fn minimize(hwnd: HWND) {
    // SAFETY: as above.
    unsafe { show_async(hwnd, SW_MINIMIZE) };
}

/// Minimizes (SW_MINIMIZE) or restores (SW_RESTORE) a window without waiting for it. Windows
/// refuses this for the windows of programs running as administrator (Task Manager), but lets
/// their own Minimize and Restore commands through, as RetroBar sends them; those go instead.
/// (Maximize is refused either way; Move and Size were not tried.)
///
/// # Safety
/// Any window handle; nothing waits for the other program.
unsafe fn show_async(hwnd: HWND, how: SHOW_WINDOW_CMD) {
    // SAFETY: as above.
    unsafe {
        if ShowWindowAsync(hwnd, how) == 0 {
            let command = if how == SW_MINIMIZE { SC_MINIMIZE } else { SC_RESTORE };
            PostMessageW(hwnd, WM_SYSCOMMAND, command as usize, 0);
        }
    }
}

/// What a window allows now, for its menu's grayed-out entries.
pub fn window_state(hwnd: HWND) -> WindowState {
    // SAFETY: read-only queries; all accept any window handle.
    unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32;
        let class_style = GetClassLongPtrW(hwnd, GCL_STYLE) as u32;
        WindowState {
            minimized: IsIconic(hwnd) != 0,
            maximized: IsZoomed(hwnd) != 0,
            resizable: style & WS_THICKFRAME != 0,
            has_minimize_box: style & WS_MINIMIZEBOX != 0,
            has_maximize_box: style & WS_MAXIMIZEBOX != 0,
            closable: class_style & CS_NOCLOSE == 0,
        }
    }
}

/// Carries out a window menu entry the way Windows' own menu does: as a system command sent
/// to the window, so the program can handle it its own way (asking to save before closing,
/// say). Every command but Minimize brings the window to the front first: Move and Size work
/// with the arrow keys, and a "save changes?" question should show. Called while one of our
/// menus still has the focus, which is what lets us hand it over.
pub fn window_command(hwnd: HWND, command: WindowCommand) {
    let sc = match command {
        WindowCommand::Restore => SC_RESTORE,
        WindowCommand::Move => SC_MOVE,
        WindowCommand::Size => SC_SIZE,
        WindowCommand::Minimize => SC_MINIMIZE,
        WindowCommand::Maximize => SC_MAXIMIZE,
        WindowCommand::Close => SC_CLOSE,
    };
    // SAFETY: calls on another program's window; PostMessageW never waits for it.
    unsafe {
        if command != WindowCommand::Minimize && SetForegroundWindow(hwnd) == 0 {
            log(&format!("SetForegroundWindow refused for {}", describe(hwnd)));
        }
        if PostMessageW(hwnd, WM_SYSCOMMAND, sc as usize, 0) == 0 {
            let why = if GetLastError() == ERROR_ACCESS_DENIED {
                " (Windows refuses most commands to programs running as administrator)"
            } else {
                ""
            };
            log(&format!("could not send {command:?} to {}{why}", describe(hwnd)));
        }
    }
}

/// Carries out a group menu entry on all the windows of a button.
pub fn group_command(windows: &[HWND], command: GroupCommand) {
    let count = windows.len() as u32;
    // SAFETY: the handle array outlives each call and its length is passed; the rest are
    // posted messages that never wait for the other program.
    unsafe {
        match command {
            GroupCommand::Cascade | GroupCommand::TileHorizontally | GroupCommand::TileVertically => {
                // Minimized windows would be left out: restore them first.
                for &hwnd in windows {
                    if IsIconic(hwnd) != 0 {
                        show_async(hwnd, SW_RESTORE);
                    }
                }
                let arranged = match command {
                    GroupCommand::Cascade => CascadeWindows(null_mut(), 0, null(), count, windows.as_ptr()),
                    GroupCommand::TileHorizontally => {
                        TileWindows(null_mut(), MDITILE_HORIZONTAL, null(), count, windows.as_ptr())
                    }
                    _ => TileWindows(null_mut(), MDITILE_VERTICAL, null(), count, windows.as_ptr()),
                };
                if arranged == 0 {
                    log(&format!("{command:?}: Windows arranged none of {count} windows"));
                }
            }
            GroupCommand::Minimize => {
                for &hwnd in windows {
                    PostMessageW(hwnd, WM_SYSCOMMAND, SC_MINIMIZE as usize, 0);
                }
            }
            GroupCommand::Close => {
                for &hwnd in windows {
                    PostMessageW(hwnd, WM_SYSCOMMAND, SC_CLOSE as usize, 0);
                }
            }
        }
    }
}

/// An arrangement, with where each window was before it.
type Arranged = (Arrange, Vec<(u64, WINDOWPLACEMENT)>);

thread_local! {
    /// Windows 7's last arrangement of the bar's windows (its menu's Cascade windows, Show windows
    /// stacked or side by side): its Undo puts them back.
    static ARRANGED: std::cell::RefCell<Option<Arranged>> = const { std::cell::RefCell::new(None) };
}

/// The arrangement Windows 7's Undo would put back (`arrange`), if any.
pub fn arranged() -> Option<Arrange> {
    ARRANGED.with(|a| a.borrow().as_ref().map(|a| a.0))
}

/// Windows 7's bar menu: the bar's windows cascaded, stacked or side by side, where each was kept
/// for Undo. Minimized ones stay so, as Windows 7 left them; a hung one is left out (arranging
/// waits on each window).
pub fn arrange(windows: &[u64], how: Arrange) {
    // SAFETY: plain queries on window handles (a closed one is refused, not touched).
    let usable = |h: HWND| unsafe { IsWindow(h) != 0 && IsIconic(h) == 0 && IsHungAppWindow(h) == 0 };
    let handles: Vec<HWND> = windows.iter().map(|&w| w as HWND).filter(|&h| usable(h)).collect();
    let kept = handles
        .iter()
        .filter_map(|&h| {
            let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
            // SAFETY: a correctly sized structure for a window just checked.
            (unsafe { GetWindowPlacement(h, &mut p) } != 0).then_some((h as u64, p))
        })
        .collect();
    let count = handles.len() as u32;
    // SAFETY: the handle array outlives each call and its length is passed.
    let done = unsafe {
        match how {
            Arrange::Cascade => CascadeWindows(null_mut(), 0, null(), count, handles.as_ptr()),
            Arrange::Stacked => TileWindows(null_mut(), MDITILE_HORIZONTAL, null(), count, handles.as_ptr()),
            Arrange::SideBySide => TileWindows(null_mut(), MDITILE_VERTICAL, null(), count, handles.as_ptr()),
        }
    };
    if done == 0 {
        log(&format!("{how:?} (the bar's menu): Windows arranged none of {count} windows"));
    }
    ARRANGED.with(|a| *a.borrow_mut() = Some((how, kept)));
}

/// Windows 7's Undo: each window arranged put back where it was (one closed or hung since is left
/// out).
pub fn undo_arrange() {
    let Some((_, kept)) = ARRANGED.with(|a| a.borrow_mut().take()) else {
        return;
    };
    for (w, p) in kept {
        let h = w as HWND;
        // SAFETY: a structure GetWindowPlacement filled, for a window checked just before.
        unsafe {
            if IsWindow(h) != 0 && IsHungAppWindow(h) == 0 && SetWindowPlacement(h, &p) == 0 {
                log("Undo (the bar's menu): a window could not be put back");
            }
        }
    }
}

/// Whether every one of these windows is minimized, and there is one (Show the desktop's doing):
/// Windows 7's bar menu then offers Show open windows.
pub fn all_minimized(windows: &[u64]) -> bool {
    // SAFETY: a plain query (false for a closed window).
    !windows.is_empty() && windows.iter().all(|&w| unsafe { IsIconic(w as HWND) } != 0)
}

/// Starts another copy of a program (middle-click on its button), a Windows page or a web
/// address (a failure is logged).
pub fn launch(path: &str) {
    start(path);
}

/// One of Windows' own programs with Bevel95's own arguments. A failure logs the program's kind
/// only, never the arguments (the fifth round, item 7: no part of any argument in the log).
pub fn launch_with(program: &str, params: &str) {
    let (verb, file, args) = (wide("open"), wide(program), wide(params));
    // SAFETY: valid null-terminated strings.
    let result = unsafe { ShellExecuteW(null_mut(), verb.as_ptr(), file.as_ptr(), args.as_ptr(), null(), SW_SHOWNORMAL) };
    if result as usize <= 32 {
        log(&format!("could not start {} with arguments (ShellExecute error {})", crate::log::typed_kind(program), result as usize));
    }
}

/// `launch`, telling whether Windows took it.
pub fn start(path: &str) -> bool {
    let (verb, file) = (wide("open"), wide(path));
    // One of a portable copy's own programs is told where its data is (`log::flag_for`).
    let flag = crate::log::flag_for(std::path::Path::new(path)).map(wide);
    let params = flag.as_ref().map_or(null(), |f| f.as_ptr());
    // SAFETY: valid null-terminated strings.
    let result = unsafe { ShellExecuteW(null_mut(), verb.as_ptr(), file.as_ptr(), params, null(), SW_SHOWNORMAL) };
    if result as usize <= 32 {
        log(&format!("could not start {} (ShellExecute error {})", crate::log::typed_kind(path), result as usize));
        return false;
    }
    true
}

/// `launch` from a thread that ends right after: ShellExecuteExW with SEE_MASK_NOASYNC, so the call
/// returns only once Windows has started it (the review of 2026-12-02, finding 9: a plain
/// ShellExecuteW may hand the start to work that dies with the thread).
pub fn launch_and_wait(path: &str) {
    use windows_sys::Win32::UI::Shell::{SEE_MASK_NOASYNC, SHELLEXECUTEINFOW, ShellExecuteExW};
    let (verb, file) = (wide("open"), wide(path));
    let flag = crate::log::flag_for(std::path::Path::new(path)).map(wide);
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOASYNC,
        lpVerb: verb.as_ptr(),
        lpFile: file.as_ptr(),
        lpParameters: flag.as_ref().map_or(null(), |f| f.as_ptr()),
        nShow: SW_SHOWNORMAL,
        ..Default::default()
    };
    // SAFETY: a correctly sized structure whose strings live through the call.
    if unsafe { ShellExecuteExW(&mut info) } == 0 {
        log(&format!("could not start {} (ShellExecuteEx error {})", crate::log::typed_kind(path), std::io::Error::last_os_error().raw_os_error().unwrap_or(0)));
    }
}

/// `bevel95 --list-windows`: writes what the bar would show to the log, for diagnosis.
pub fn log_all() {
    let mut programs = Programs::default();
    let windows = taskbar_windows();
    log("--list-windows: the lines below hold window titles and program names (asked for on purpose; the rest of the log never does)");
    log(&format!("--list-windows: {} taskbar windows", windows.len()));
    for hwnd in windows {
        let info = window_info(hwnd, &mut programs);
        let program = programs.of(hwnd);
        let has_icon = icon(hwnd, &program.path).is_some();
        log(&format!(
            "  \"{}\" | app \"{}\" | group {} | icon {} | class {} | classic picture {:?}",
            info.title,
            info.app_name,
            info.group,
            if has_icon { "yes" } else { "no" },
            class_name(hwnd),
            info.classic
        ));
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::window_kind;

    fn test_icon(side: i32, artwork: bevel_core::fb::Rect) -> bevel_core::fb::Icon {
        let mut icon = bevel_core::fb::Icon { width: side, height: side, pixels: vec![0; (side * side) as usize] };
        for y in artwork.y..artwork.bottom() {
            for x in artwork.x..artwork.right() {
                icon.pixels[(y * side + x) as usize] = 0xFFFFFFFF;
            }
        }
        icon
    }

    #[test]
    fn dpi_scaled_fallbacks_are_not_jumbo_artwork() {
        use bevel_core::fb::Rect;
        for side in [16, 32, 48, 60, 72, 96, 128] {
            let icon = test_icon(256, Rect::new(0, 0, side, side));
            assert!(super::is_padded_small_icon(&icon, 48), "{side}px fallback on a 256px canvas");
        }
    }

    #[test]
    fn large_and_centred_jumbo_artwork_is_kept() {
        use bevel_core::fb::Rect;
        for artwork in [Rect::new(0, 0, 256, 256), Rect::new(98, 98, 60, 60)] {
            assert!(!super::is_padded_small_icon(&test_icon(256, artwork), 48));
        }
        // Even a faint pixel outside the fallback corner is real artwork, on either axis.
        for (x, y) in [(128, 0), (0, 128)] {
            let mut icon = test_icon(256, Rect::new(0, 0, 60, 60));
            icon.pixels[(y * 256 + x) as usize] = 0x01000000;
            assert!(!super::is_padded_small_icon(&icon, 48));
        }
    }

    #[test]
    fn the_extra_large_list_keeps_its_existing_fallback_cutoff() {
        use bevel_core::fb::Rect;
        assert!(super::is_padded_small_icon(&test_icon(48, Rect::new(0, 0, 32, 32)), 32));
        assert!(!super::is_padded_small_icon(&test_icon(48, Rect::new(0, 0, 48, 48)), 32));
        assert!(!super::is_padded_small_icon(&test_icon(48, Rect::new(8, 8, 32, 32)), 32));
    }

    /// The owner, 2026-11-25: a program's true picture at each final size (Notepad has one up
    /// to 256), its soft edges and see-through corners kept; a file that is not there has none.
    /// Held by the tests that read the shell's large pictures (here and `seven_store`'s): read at
    /// the same moment from two threads of a test run, the shell's jumbo list sometimes gives none.
    pub(crate) static SHELL_PICTURES: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[test]
    fn a_programs_picture_at_its_final_size() {
        let _one_at_a_time = SHELL_PICTURES.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        bevel_winkit::com::init();
        let notepad = bevel_winkit::shell::system_program("notepad.exe");
        for size in [16, 24, 28, 32, 48, 56, 64, 96] {
            let icon = super::read_icon_at(&notepad, size).unwrap_or_else(|| panic!("{size}"));
            assert_eq!((icon.width, icon.height), (size, size));
            assert_eq!(icon.pixels[0] >> 24, 0, "a see-through corner at {size}");
            assert!(icon.pixels.iter().any(|p| (1..255).contains(&(p >> 24))), "soft edges at {size}");
        }
        assert!(super::read_icon_at("C:\\nothing here\\Some program.exe", 64).is_none());
    }

    /// The owner, 2026-11-25 ("1x still isn't what I'd expect"): a picture for the eye, never run by
    /// default: programs of this PC (no file of the owner's), the shell's own 32 and 16 beside the
    /// ones shrunk from the large picture, on 7's button face and on white, six times enlarged.
    /// Writes private/probes/win7/icons-1x-compare.bmp.
    #[test]
    #[ignore = "writes a comparison picture for the eye; run it on request"]
    fn compare_small_pictures() {
        use bevel_core::fb::{Framebuffer, Icon};
        bevel_winkit::com::init();
        // As the bar runs: aware of the screen's scale (its shell pictures come at that scale).
        // SAFETY: plain call for this thread.
        unsafe {
            windows_sys::Win32::UI::HiDpi::SetThreadDpiAwarenessContext(windows_sys::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)
        };
        {
            use windows_sys::Win32::UI::Shell::{SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON, SHGetFileInfoW};
            let w = super::wide(&bevel_winkit::shell::system_program("notepad.exe"));
            let mut info = SHFILEINFOW::default();
            // SAFETY: a sized out-struct; the icon is ours to destroy.
            unsafe {
                SHGetFileInfoW(w.as_ptr(), 0, &mut info, size_of::<SHFILEINFOW>() as u32, SHGFI_ICON | SHGFI_LARGEICON);
                println!("the shell's large picture as the bar gets it: {:?}", bevel_winkit::icon::icon_size(info.hIcon));
                windows_sys::Win32::UI::WindowsAndMessaging::DestroyIcon(info.hIcon);
            }
        }
        let windows = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
        let candidates = [
            bevel_winkit::shell::system_program("notepad.exe"),
            format!("{windows}\\explorer.exe"),
            bevel_winkit::shell::system_program("taskmgr.exe"),
            bevel_winkit::shell::system_program("cmd.exe"),
            "C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe".into(),
            "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe".into(),
            "C:\\Program Files\\Mozilla Firefox\\firefox.exe".into(),
        ];
        let programs: Vec<String> = candidates.into_iter().filter(|p| std::path::Path::new(p).exists()).collect();
        let small = |path: &str| -> Option<Icon> {
            use windows_sys::Win32::UI::Shell::{SHFILEINFOW, SHGFI_ICON, SHGFI_SMALLICON, SHGetFileInfoW};
            let w = super::wide(path);
            let mut info = SHFILEINFOW::default();
            // SAFETY: a correctly sized out-struct; the icon we get is ours to destroy.
            unsafe {
                SHGetFileInfoW(w.as_ptr(), 0, &mut info, size_of::<SHFILEINFOW>() as u32, SHGFI_ICON | SHGFI_SMALLICON);
                if info.hIcon.is_null() {
                    return None;
                }
                let p = bevel_winkit::icon::icon_pixels_at(info.hIcon, 16);
                windows_sys::Win32::UI::WindowsAndMessaging::DestroyIcon(info.hIcon);
                p
            }
        };
        let from_list = |path: &str, kind: u32, native: i32, smaller: i32, size: i32| -> Option<Icon> {
            use windows_sys::Win32::UI::Shell::{SHFILEINFOW, SHGFI_SYSICONINDEX, SHGetFileInfoW};
            let w = super::wide(path);
            let mut info = SHFILEINFOW::default();
            // SAFETY: a correctly sized out-struct.
            unsafe { SHGetFileInfoW(w.as_ptr(), 0, &mut info, size_of::<SHFILEINFOW>() as u32, SHGFI_SYSICONINDEX) };
            super::list_picture(info.iIcon, kind, native, smaller).map(|i| i.downscaled(size))
        };
        use windows_sys::Win32::UI::Shell::{SHIL_EXTRALARGE, SHIL_JUMBO};
        const CELL: i32 = 40;
        // On the face: the shell's 32, 256 shrunk to 32, 48 shrunk to 32, the shell's 16, 256 and
        // 48 shrunk to 16; the same on white.
        let columns = 12;
        let mut fb = Framebuffer::new(CELL * columns, CELL * programs.len() as i32, 0xFFFF_FFFF);
        for (row, p) in programs.iter().enumerate() {
            let pics = [
                super::read_big_icon(p),
                from_list(p, SHIL_JUMBO, 256, 48, 32),
                from_list(p, SHIL_EXTRALARGE, 48, 32, 32),
                small(p),
                from_list(p, SHIL_JUMBO, 256, 48, 16),
                from_list(p, SHIL_EXTRALARGE, 48, 32, 16),
            ];
            for (half, bg) in [0xFFAE_C5DFu32, 0xFFFF_FFFF].into_iter().enumerate() {
                for (k, pic) in pics.iter().enumerate() {
                    let (x, y) = ((half * 6 + k) as i32 * CELL, row as i32 * CELL);
                    fb.fill(bevel_core::fb::Rect::new(x, y, CELL, CELL), bg);
                    if let Some(pic) = pic {
                        fb.draw_icon(pic, x + (CELL - pic.width) / 2, y + (CELL - pic.height) / 2);
                    }
                }
            }
        }
        let big = bevel_core::scale::upscale(&fb, 6);
        // A 24-bit bottom-up BMP (no encoder needed).
        let (w, h) = (big.width, big.height);
        let stride = ((w * 3 + 3) / 4) * 4;
        let mut out = Vec::new();
        let size = 54 + stride * h;
        out.extend_from_slice(b"BM");
        out.extend_from_slice(&(size as u32).to_le_bytes());
        out.extend_from_slice(&[0, 0, 0, 0, 54, 0, 0, 0, 40, 0, 0, 0]);
        out.extend_from_slice(&(w as u32).to_le_bytes());
        out.extend_from_slice(&(h as u32).to_le_bytes());
        out.extend_from_slice(&[1, 0, 24, 0]);
        out.extend_from_slice(&[0; 24]);
        for y in (0..h).rev() {
            let mut line: Vec<u8> = (0..w).flat_map(|x| { let c = big.get(x, y); [c as u8, (c >> 8) as u8, (c >> 16) as u8] }).collect();
            line.resize(stride as usize, 0);
            out.extend_from_slice(&line);
        }
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..\\..\\private\\probes\\win7");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("icons-1x-compare.bmp"), out).unwrap();
        println!("{} programs", programs.len());
    }

    /// The log says a window's kind from a fixed list, never its class (the review of brief 90,
    /// R5): a class that carries a program's name comes out as "another program's window".
    #[test]
    fn a_windows_kind_is_said_in_bevel95s_words() {
        assert_eq!(window_kind("Shell_TrayWnd"), "Windows' own taskbar");
        assert_eq!(window_kind("Windows.UI.Core.CoreWindow"), "Windows' own Start or one of its panels");
        assert_eq!(window_kind("Progman"), "Windows' own desktop");
        assert_eq!(window_kind("HwndWrapper[SomeProgram;;0f1e2d3c]"), "another program's window");
        assert_eq!(window_kind("Chrome_WidgetWin_1"), "another program's window");
    }
}
