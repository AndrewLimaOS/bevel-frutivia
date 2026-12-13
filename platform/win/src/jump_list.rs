//! Windows 7's Jump List on a slot of the bar (2026-12-09), which a right-click on a program's slot
//! opens under the 7 style's Aero look (with Shift held, the window menu still opens, as in Windows
//! 7; Windows 7 Basic keeps the window menu): the program's name starts it again, "Pin this program
//! to taskbar" makes its shortcut in Quick Launch's folder (the 7 style's pinned programs), "Unpin
//! this program from taskbar" asks, as Quick Launch's Delete does, then sends that shortcut to the
//! Recycle Bin, "Close window" / "Close all windows" closes its windows as their own Close would.
//! Every file it reads (the program's own, its lists) is read, and every item it starts is started,
//! on a thread of its own: the bar's thread never waits on a file (a network path). Laid out and painted by the core (`bevel_core::seven::jump`), in a layered
//! window that fades in as it rises and fades out as it sinks, as Windows 7's. Like the box of
//! hidden icons it takes the keyboard focus: Esc closes it, and so does a press anywhere else.
//! It wears DWM's frame and shadow over the glass behind it, read when it opens on the glass's
//! thread (the opaque colour stands in until then).

use std::cell::RefCell;
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use bevel_winkit::com::{method, release};
use windows_sys::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoTaskMemFree, CoUninitialize};
use windows_sys::Win32::UI::Shell::{BHID_EnumItems, SHCreateItemFromParsingName, SIGDN, SIGDN_DESKTOPABSOLUTEPARSING, SIGDN_NORMALDISPLAY};
use windows_sys::core::{GUID, HRESULT, PWSTR};

use bevel_core::fb::{Framebuffer, Icon, Rect};
use bevel_core::scale::Scale;
use bevel_core::seven::jump::{self, JumpLayout};
use bevel_core::seven::{flyout, overflow};
use bevel_core::window_menu::{GroupCommand, WindowCommand};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::WM_MOUSELEAVE;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VK_ESCAPE};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GW_OWNER, GetForegroundWindow, GetWindow, IsWindow, PostMessageW, SW_SHOWNOACTIVATE, SetForegroundWindow, WM_APP,
    ShowWindow, WA_INACTIVE, WM_ACTIVATE, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_RBUTTONDOWN, WM_TIMER,
    WS_EX_LAYERED, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

use crate::bar::BAR_HWND;
use crate::log::log_win32;
use crate::util::{point, take_focus, wide};
use crate::window_list;

pub const JUMP_CLASS: &str = "Bevel95JumpList";

/// The program a list is about, as the bar knows it when the list opens.
#[derive(Clone)]
pub struct Program {
    /// Its name: its pinned shortcut's, else its program file's description.
    pub name: String,
    /// Its picture (the bar's, shrunk to the list's size).
    pub icon: Option<Icon>,
    /// What its name starts: its pinned shortcut, else its program file.
    pub start: String,
    /// Its program file, when it is one (what "Pin this program to taskbar" makes a shortcut to).
    pub file: Option<String>,
    /// Its pinned shortcut, if it is pinned.
    pub pinned: Option<String>,
    /// Its windows on the bar.
    pub windows: Vec<u64>,
    /// Its slot, on the screen.
    pub slot: Rect,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Entry {
    /// One of Explorer's places (`Open::places`).
    Place(usize),
    Start,
    Pin,
    Unpin,
    Close,
}

struct Open {
    hwnd: HWND,
    program: Program,
    places: Vec<Place>,
    entries: Vec<Entry>,
    lines: Vec<(Option<Icon>, String)>,
    layout: JumpLayout,
    factor: Scale,
    /// The list's window at its place, on the screen (under Aero the shadow is round it).
    rect: Rect,
    /// Under Aero: the glass behind the window (without its reflection) and its screen.
    aero: Option<(Framebuffer, Rect)>,
    previous: HWND,
    hot: Option<usize>,
    /// The pointer is on the lit place's pin, and the press went down on it.
    pin_hot: bool,
    pin_pressed: bool,
    pressed: Option<usize>,
    tracking: bool,
    /// Opening (true) or closing, since when; `None` at rest.
    motion: Option<(bool, Instant)>,
    /// How many rows below its place the window stands now.
    sunk: i32,
    /// The picture over black and its coverage (painted again when the light moves).
    picture: Option<(Framebuffer, Vec<u8>)>,
}

/// The list's motion timer and its tick.
const MOTION: usize = 1;

thread_local! {
    static OPEN: RefCell<Option<Open>> = const { RefCell::new(None) };
}

fn with_open<R>(f: impl FnOnce(&mut Open) -> R) -> Option<R> {
    OPEN.with(|cell| cell.try_borrow_mut().ok().and_then(|mut open| open.as_mut().map(f)))
}

/// A list shows (or is closing); also true while the list's own code runs.
pub fn is_open() -> bool {
    OPEN.with(|cell| !cell.try_borrow().is_ok_and(|o| o.is_none()))
}

/// A folder of Explorer's list, from Quick access (Windows 10 and 11 keep there what Windows 7's
/// Explorer listed: the folders pinned, then those used most): its name, its desktop-absolute
/// parsing name (what opens it), whether it is pinned, its picture.
/// Any other program's: its own items (`destinations`), whose `parsing` is a recorded item's path,
/// or which start a shortcut (`link`).
#[derive(Clone)]
struct Place {
    title: String,
    name: String,
    parsing: String,
    /// Whether it is pinned, when it can be (Explorer's places only: Windows keeps no documented
    /// way to pin another program's items).
    pin: Option<bool>,
    link: Option<Vec<u8>>,
    icon: Option<Icon>,
}

/// What the reading thread found of program files (`described`): whether the path is a file, and
/// its description.
static FILES: Mutex<Vec<(String, bool, Option<String>)>> = Mutex::new(Vec::new());
/// The most program files `FILES` keeps.
const FILES_MOST: usize = 64;

/// `p` as the reading thread found its program file: not a file (nothing to pin), or named by its
/// description (`window_list::file_description`) when it is not pinned.
fn described(mut p: Program) -> Program {
    let Some(file) = p.file.clone() else { return p };
    let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, is_file, description)) = files.iter().find(|f| f.0 == file) {
        if !is_file {
            p.file = None;
        } else if let (None, Some(d)) = (&p.pinned, description) {
            p.name = d.clone();
        }
    }
    p
}

/// The program whose items were last read (`list_key`) and its items, whether a read runs, and the
/// newest program asked for meanwhile.
static PLACES: Mutex<Reads<Program, Vec<Place>>> = Mutex::new(Reads::new());

/// The places' reads, one at a time: the last one (by its program's key), whether one runs, and the
/// newest program asked for while one ran, read as soon as that one ends whatever it brought (an
/// outside review of 2026-12-12, finding 34: B asked while A's read ran was never read when A's
/// came back unchanged).
struct Reads<P, T> {
    last: Option<(String, T)>,
    busy: bool,
    wanted: Option<P>,
}

impl<P, T> Reads<P, T> {
    const fn new() -> Reads<P, T> {
        Reads { last: None, busy: false, wanted: None }
    }

    /// A read of `program` is asked for: true when it starts now; while one runs, the newest asked
    /// is kept for later (an older one waiting is replaced).
    fn ask(&mut self, program: P) -> bool {
        if self.busy {
            self.wanted = Some(program);
            return false;
        }
        self.busy = true;
        true
    }

    /// The read of `key` ended with `read`: whether it differs from the last one kept, and the
    /// program to read next (the newest asked meanwhile), whose read starts now.
    fn done(&mut self, key: String, read: T, same: impl Fn(&T, &T) -> bool) -> (bool, Option<P>) {
        let changed = !self.last.as_ref().is_some_and(|(k, was)| *k == key && same(was, &read));
        self.last = Some((key, read));
        let next = self.wanted.take();
        self.busy = next.is_some();
        (changed, next)
    }

    /// A read that could not start: none runs.
    fn not_started(&mut self) {
        self.busy = false;
    }
}
/// The list's window while one shows, for the reading thread's word (`WM_PLACES`).
static LIST: AtomicUsize = AtomicUsize::new(0);
/// The reading thread's word to the list: other places were read.
const WM_PLACES: u32 = WM_APP + 1;
/// The glass's thread's word: the glass behind the list was read (`glass_arrived`).
const WM_GLASS: u32 = WM_APP + 2;
/// Quick access, in the shell's namespace.
const QUICK_ACCESS: &str = "shell:::{679f85cb-0220-4080-b29b-5540cc05aab6}";
/// Windows 7's Jump Lists showed 10 recent or frequent items (its Start menu setting's default).
const FREQUENT_MOST: usize = 10;

/// The places last read (none before the first read), and a new read on a thread of its own, one
/// at a time: Explorer may take its time (a folder on a network). When the read brings other
/// places while Explorer's list shows, the list is built again with them.
fn places_now(program: &Program) -> Vec<Place> {
    let key = list_key(program);
    let (start, known) = {
        let Ok(mut places) = PLACES.lock() else { return Vec::new() };
        let start = places.ask(program.clone());
        (start, places.last.as_ref().filter(|(k, _)| *k == key).map(|(_, p)| p.clone()).unwrap_or_default())
    };
    if start {
        start_read(program.clone());
    }
    known
}

/// A read of `program`'s places on a thread of its own (`places_now`); when it ends, the newest
/// program asked for meanwhile is read next.
fn start_read(program: Program) {
    let key = list_key(&program);
    {
        let reader = bevel_winkit::worker::spawn("jump list places", move || {
            // The program file, read here (never on the bar's thread): a file, its description.
            let mut named = false;
            if let Some(file) = program.file.clone().filter(|f| !FILES.lock().unwrap_or_else(|e| e.into_inner()).iter().any(|k| k.0 == *f)) {
                let is_file = std::path::Path::new(&file).is_file();
                let description = is_file.then(|| window_list::file_description(&file)).flatten();
                let mut files = FILES.lock().unwrap_or_else(|e| e.into_inner());
                // At most `FILES_MOST` kept: the oldest goes (read again if asked again).
                if files.len() >= FILES_MOST {
                    files.remove(0);
                }
                files.push((file, is_file, description));
                named = true;
            }
            // SAFETY: paired on this thread; a single-threaded apartment for the shell's items.
            let read = unsafe {
                let ok = CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32) >= 0;
                let read = if is_explorer(&program) { read_places() } else { read_own(&program) };
                if ok {
                    CoUninitialize();
                }
                read
            };
            let same = |a: &Vec<Place>, b: &Vec<Place>| a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (&a.title, &a.name, &a.parsing, a.pin, &a.link) == (&b.title, &b.name, &b.parsing, b.pin, &b.link));
            let (changed, next) = PLACES.lock().map(|mut places| places.done(key, read, same)).unwrap_or((false, None));
            let list = LIST.load(Ordering::SeqCst) as HWND;
            // (The open list takes them only if they are its program's: `rebuild`.)
            if (changed || named) && !list.is_null() {
                // SAFETY: posting to the list's window from any thread; it may be gone (then it fails).
                unsafe { PostMessageW(list, WM_PLACES, 0, 0) };
            }
            // Asked for meanwhile (another program's list opened, a pin changed): read now, also
            // when this read brought nothing new.
            if let Some(next) = next {
                start_read(next);
            }
        });
        if reader.is_err() && let Ok(mut places) = PLACES.lock() {
            places.not_started();
        }
    }
}

/// Which program a read is for: its pinned shortcut, else its program file, else what it starts.
fn list_key(p: &Program) -> String {
    p.pinned.clone().or_else(|| p.file.clone()).unwrap_or_else(|| p.start.clone())
}

/// A program's own items, as Windows keeps them for its AppUserModelIDs (`app_ids`), with their
/// pictures (a shortcut's icon location, else a recorded item's own; none: the program's).
fn read_own(p: &Program) -> Vec<Place> {
    let Some(items) = crate::destinations::read(&app_ids(p)) else { return Vec::new() };
    items
        .into_iter()
        .map(|i| {
            let parsing = i.path.unwrap_or_default();
            let icon = match &i.icon_at {
                Some((file, index)) => icon_at(file, *index),
                None if !parsing.is_empty() => bevel_winkit::shell::large_file_icon(&parsing),
                None => None,
            };
            Place { title: indirect(i.title), name: indirect(i.name), parsing, pin: None, link: i.link, icon }
        })
        .collect()
}

/// A program's words as it gave them: "@file,-id" is its string resource (as Windows reads it).
fn indirect(text: String) -> String {
    if !text.starts_with('@') {
        return text;
    }
    let mut out = [0u16; 512];
    // SAFETY: a valid null-terminated string and a buffer of the size given.
    let hr = unsafe { windows_sys::Win32::UI::Shell::SHLoadIndirectString(wide(&text).as_ptr(), out.as_mut_ptr(), out.len() as u32, null_mut()) };
    if hr < 0 {
        return text;
    }
    String::from_utf16_lossy(&out[..out.iter().position(|&c| c == 0).unwrap_or(out.len())])
}

/// The picture `index` of `file` (environment variables expanded), 32 pixels.
fn icon_at(file: &str, index: i32) -> Option<Icon> {
    use windows_sys::Win32::System::Environment::ExpandEnvironmentStringsW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{DestroyIcon, HICON, PrivateExtractIconsW};
    let mut path = [0u16; 260];
    let mut icon: HICON = null_mut();
    // SAFETY: valid null-terminated strings and buffers of the sizes given; the icon is destroyed.
    unsafe {
        let n = ExpandEnvironmentStringsW(wide(file).as_ptr(), path.as_mut_ptr(), path.len() as u32);
        if n == 0 || n as usize > path.len() || PrivateExtractIconsW(path.as_ptr(), index, 32, 32, &mut icon, null_mut(), 1, 0) != 1 || icon.is_null() {
            return None;
        }
        let pixels = bevel_winkit::icon::icon_pixels_at(icon, 32);
        DestroyIcon(icon);
        pixels
    }
}

/// The AppUserModelIDs Windows may keep a program's list under, the likeliest first: its windows'
/// and its pinned shortcut's own, then those Windows makes of its program file's path (a known
/// folder's GUID for the folder's path, as Windows 7 does), then the path itself.
fn app_ids(p: &Program) -> Vec<String> {
    use windows_sys::Win32::UI::Shell::PropertiesSystem::{SHGetPropertyStoreForWindow, SHGetPropertyStoreFromParsingName};
    let mut ids = Vec::new();
    // SAFETY: each store is a fresh reference, read through `store_id` and released there.
    unsafe {
        for &w in &p.windows {
            let mut store = null_mut();
            if SHGetPropertyStoreForWindow(w as HWND, &IID_PROPERTY_STORE, &mut store) >= 0 {
                ids.extend(store_id(store));
            }
        }
        if let Some(link) = &p.pinned {
            let mut store = null_mut();
            if SHGetPropertyStoreFromParsingName(wide(link).as_ptr(), null_mut(), 0, &IID_PROPERTY_STORE, &mut store) >= 0 {
                ids.extend(store_id(store));
            }
        }
    }
    if let Some(file) = p.file.clone().or_else(|| p.pinned.as_deref().and_then(crate::seven_store::program_of)) {
        for id in KNOWN_FOLDERS {
            let guid = GUID::from_u128(id);
            if let Some(folder) = bevel_winkit::shell::known_folder(&guid)
                && let Some(rest) = file.get(..folder.as_os_str().len()).filter(|head| head.eq_ignore_ascii_case(&folder.to_string_lossy())).map(|_| &file[folder.as_os_str().len()..])
            {
                ids.push(format!("{{{:08X}-{:04X}-{:04X}-{:02X}{:02X}-{}}}{rest}", guid.data1, guid.data2, guid.data3, guid.data4[0], guid.data4[1], guid.data4[2..].iter().map(|b| format!("{b:02X}")).collect::<String>()));
            }
        }
        ids.push(file);
    }
    ids.dedup();
    ids
}

/// The known folders whose GUID stands for their path in a computed AppUserModelID: Program Files
/// (64 and 32 bits), System32, SysWOW64, Windows, the local application data, the user's programs.
const KNOWN_FOLDERS: [u128; 7] = [
    0x6D809377_6AF0_444B_8957_A3773F02200E,
    0x7C5A40EF_A0FB_4BFC_874A_C0F2E0B9FA8E,
    0x1AC14E77_02E7_4E5D_B744_2EB1AE5198B7,
    0xD65231B0_B2F1_4857_A4CE_A8E7C6EA7D27,
    0xF38BF404_1D43_42F2_9305_67DE0B28FC23,
    0xF1B32785_6FBA_4FCF_9D55_7B8E7F157091,
    0x5CD7AEE2_2219_4A67_B85D_6C9CE15660CB,
];
const IID_PROPERTY_STORE: GUID = GUID::from_u128(0x886d8eeb_8cf2_4446_8d02_cdba1dbdcf99);
/// PKEY_AppUserModel_ID.
const APP_USER_MODEL_ID: PropertyKey = PropertyKey { fmtid: GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3), pid: 5 };

/// The AppUserModelID a property store holds (a string), the store released.
///
/// # Safety
/// `store` must be a live IPropertyStore we hold a reference to.
unsafe fn store_id(store: *mut c_void) -> Option<String> {
    type GetValue = unsafe extern "system" fn(*mut c_void, *const PropertyKey, *mut [u64; 3]) -> HRESULT;
    if store.is_null() {
        return None;
    }
    let mut value = [0u64; 3];
    // SAFETY: IPropertyStore::GetValue (after IUnknown's 3: GetCount, GetAt, GetValue) into a
    // PROPVARIANT-sized buffer; a VT_LPWSTR's string is freed, other kinds hold none we read.
    unsafe {
        let got = method::<GetValue>(store, 5)(store, &APP_USER_MODEL_ID, &mut value) >= 0;
        release(store);
        let s = value[1] as *mut u16;
        if !got || value[0] & 0xFFFF != 31 || s.is_null() {
            return None;
        }
        let id = String::from_utf16_lossy(std::slice::from_raw_parts(s, (0..).take_while(|&i| *s.add(i) != 0).count()));
        CoTaskMemFree(s as *const c_void);
        (!id.is_empty()).then_some(id)
    }
}

/// The shell's name for a path or a parsing name (a recorded item's words).
pub fn shell_name(path: &str) -> Option<String> {
    let name = wide(path);
    let mut item: *mut c_void = null_mut();
    // SAFETY: the shell item's documented table; the reference and the name are freed.
    unsafe {
        if SHCreateItemFromParsingName(name.as_ptr(), null_mut(), &IID_SHELL_ITEM, &mut item) < 0 || item.is_null() {
            return None;
        }
        let mut s: PWSTR = null_mut();
        let got = method::<GetDisplayName>(item, GET_DISPLAY_NAME)(item, SIGDN_NORMALDISPLAY, &mut s) >= 0 && !s.is_null();
        release(item);
        if !got {
            return None;
        }
        let t = String::from_utf16_lossy(std::slice::from_raw_parts(s, (0..).take_while(|&i| *s.add(i) != 0).count()));
        CoTaskMemFree(s as *const c_void);
        Some(t)
    }
}

/// Runs `job` on a thread of its own in a single-threaded apartment (the shell's), so the bar's
/// thread never waits on a program's start or a file (a network path).
fn off_bar(name: &'static str, job: impl FnOnce() + Send + 'static) {
    let run = bevel_winkit::worker::spawn(name, move || {
        // SAFETY: paired on this thread.
        let ok = unsafe { CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32) } >= 0;
        job();
        if ok {
            // SAFETY: paired with the call above.
            unsafe { CoUninitialize() };
        }
    });
    if run.is_err() {
        crate::log::log(&format!("jump list: the thread {name} could not be started"));
    }
}

/// Starts a shortcut of a program's own list as the shell does (its target, arguments, folder and
/// window): saved for a moment as a file Windows opens, on a thread of its own.
fn launch_link(bytes: Vec<u8>) {
    off_bar("jump list task", move || {
        use windows_sys::Win32::UI::Shell::{SEE_MASK_NOASYNC, SHELLEXECUTEINFOW, ShellExecuteExW};
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        let file = std::env::temp_dir().join(format!("bevel95-jump-{}-{:?}.lnk", std::process::id(), std::thread::current().id()).replace(['(', ')'], ""));
        if std::fs::write(&file, &bytes).is_err() {
            crate::log::log("jump list: a task's shortcut could not be saved to start it");
            return;
        }
        let (verb, path) = (wide("open"), wide(&file.to_string_lossy()));
        let mut info = SHELLEXECUTEINFOW { cbSize: size_of::<SHELLEXECUTEINFOW>() as u32, fMask: SEE_MASK_NOASYNC, lpVerb: verb.as_ptr(), lpFile: path.as_ptr(), nShow: SW_SHOWNORMAL, ..Default::default() };
        // SAFETY: a correctly sized structure whose strings live through the call.
        let done = unsafe { ShellExecuteExW(&mut info) != 0 };
        let _ = std::fs::remove_file(&file);
        if !done {
            crate::log::log("jump list: Windows did not start a task");
        }
    });
}

type BindToHandler = unsafe extern "system" fn(*mut c_void, *mut c_void, *const GUID, *const GUID, *mut *mut c_void) -> HRESULT;
type GetDisplayName = unsafe extern "system" fn(*mut c_void, SIGDN, *mut PWSTR) -> HRESULT;
type GetAttributes = unsafe extern "system" fn(*mut c_void, u32, *mut u32) -> HRESULT;
type Next = unsafe extern "system" fn(*mut c_void, u32, *mut *mut c_void, *mut u32) -> HRESULT;
type QueryInterface = unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT;
type GetBool = unsafe extern "system" fn(*mut c_void, *const PropertyKey, *mut i32) -> HRESULT;

#[repr(C)]
struct PropertyKey {
    fmtid: GUID,
    pid: u32,
}

const IID_SHELL_ITEM: GUID = GUID::from_u128(0x43826d1e_e718_42ee_bc55_a1e261c37bfe);
const IID_SHELL_ITEM2: GUID = GUID::from_u128(0x7e9fb0d3_919f_4307_ab2e_9b1860310c93);
const IID_ENUM_SHELL_ITEMS: GUID = GUID::from_u128(0x70629033_e363_4a28_a567_0db78006e6d7);
/// System.Home.IsPinned (propsys.dll's name for it, read on Windows 11).
const IS_PINNED: PropertyKey = PropertyKey { fmtid: GUID::from_u128(0x30c8eef4_a832_41e2_ab32_e3c3ca28fd29), pid: 4 };
const SFGAO_FOLDER: u32 = 0x2000_0000;
const SFGAO_STREAM: u32 = 0x0040_0000;
/// IShellItem: BindToHandler, GetParent, GetDisplayName, GetAttributes after IUnknown's 3;
/// IShellItem2::GetBool the 13th after IShellItem's 8; IEnumShellItems::Next after IUnknown's.
const BIND_TO_HANDLER: usize = 3;
const GET_DISPLAY_NAME: usize = 5;
const GET_ATTRIBUTES: usize = 6;
const GET_BOOL: usize = 20;
const NEXT: usize = 3;

/// Quick access's folders, the pinned ones first, then at most `FREQUENT_MOST` of the others, in
/// its order (most used first). Nothing of them is logged.
fn read_places() -> Vec<Place> {
    let mut found: Vec<Place> = Vec::new();
    let name = wide(QUICK_ACCESS);
    // SAFETY: the documented shell item interfaces through their method tables, with valid
    // out-pointers; every reference obtained is released and every name the shell hands out freed.
    unsafe {
        let mut folder: *mut c_void = null_mut();
        if SHCreateItemFromParsingName(name.as_ptr(), null_mut(), &IID_SHELL_ITEM, &mut folder) < 0 || folder.is_null() {
            return found;
        }
        let mut items: *mut c_void = null_mut();
        let bound = method::<BindToHandler>(folder, BIND_TO_HANDLER)(folder, null_mut(), &BHID_EnumItems, &IID_ENUM_SHELL_ITEMS, &mut items) >= 0;
        release(folder);
        if !bound || items.is_null() {
            return found;
        }
        for _ in 0..200 {
            let (mut item, mut got) = (null_mut(), 0u32);
            if method::<Next>(items, NEXT)(items, 1, &mut item, &mut got) != 0 || got != 1 || item.is_null() {
                break;
            }
            let mut attributes = 0u32;
            let folder = method::<GetAttributes>(item, GET_ATTRIBUTES)(item, SFGAO_FOLDER | SFGAO_STREAM, &mut attributes) >= 0
                && attributes & (SFGAO_FOLDER | SFGAO_STREAM) == SFGAO_FOLDER;
            let text = |sigdn: SIGDN| {
                let mut s: PWSTR = null_mut();
                if method::<GetDisplayName>(item, GET_DISPLAY_NAME)(item, sigdn, &mut s) < 0 || s.is_null() {
                    return None;
                }
                let t = String::from_utf16_lossy(std::slice::from_raw_parts(s, (0..).take_while(|&i| *s.add(i) != 0).count()));
                CoTaskMemFree(s as *const c_void);
                Some(t)
            };
            let mut item2: *mut c_void = null_mut();
            let mut pinned = 0i32;
            if method::<QueryInterface>(item, 0)(item, &IID_SHELL_ITEM2, &mut item2) >= 0 && !item2.is_null() {
                if method::<GetBool>(item2, GET_BOOL)(item2, &IS_PINNED, &mut pinned) < 0 {
                    pinned = 0;
                }
                release(item2);
            }
            if folder && let (Some(name), Some(parsing)) = (text(SIGDN_NORMALDISPLAY), text(SIGDN_DESKTOPABSOLUTEPARSING)) {
                let title = if pinned != 0 { "Pinned" } else { "Frequent" }.to_string();
                found.push(Place { title, name, parsing, pin: Some(pinned != 0), link: None, icon: None });
            }
            release(item);
        }
        release(items);
    }
    let (mut pinned, frequent): (Vec<Place>, Vec<Place>) = found.into_iter().partition(|p| p.pin == Some(true));
    pinned.extend(frequent.into_iter().take(FREQUENT_MOST));
    // A folder gone since (Windows still lists it) gets a plain folder's picture: the temporary
    // folder's.
    let mut plain = None;
    for p in &mut pinned {
        p.icon = bevel_winkit::shell::large_file_icon(&p.parsing).or_else(|| plain.get_or_insert_with(|| bevel_winkit::shell::large_file_icon(&std::env::temp_dir().to_string_lossy())).clone());
    }
    pinned
}

/// Pins a place to Quick access, or unpins it: Windows' "pintohome" does either, whichever it is not
/// (measured on Windows 11, 2026-12-09). On a thread of its own, the places read again after.
fn toggle_pin(parsing: String, program: Program) {
    off_bar("jump list pin", move || {
        use windows_sys::Win32::UI::Shell::{SEE_MASK_NOASYNC, SHELLEXECUTEINFOW, ShellExecuteExW};
        let (verb, file) = (wide("pintohome"), wide(&parsing));
        let mut info = SHELLEXECUTEINFOW { cbSize: size_of::<SHELLEXECUTEINFOW>() as u32, fMask: SEE_MASK_NOASYNC, lpVerb: verb.as_ptr(), lpFile: file.as_ptr(), ..Default::default() };
        // SAFETY: a correctly sized structure whose strings live through the call.
        let done = unsafe { ShellExecuteExW(&mut info) != 0 };
        if !done {
            crate::log::log("jump list: Windows did not pin or unpin a place");
        }
        // Read again, after a read running now if any (it may predate the pin: `Reads` reads the
        // newest asked once it ends).
        places_now(&program);
    });
}

/// The program is Windows' File Explorer (its places are listed above its tasks).
fn is_explorer(p: &Program) -> bool {
    let file = p.file.clone().or_else(|| p.pinned.as_deref().and_then(crate::seven_store::program_of));
    file.is_some_and(|f| std::path::Path::new(&f).file_name().is_some_and(|n| n.eq_ignore_ascii_case("explorer.exe")))
}

/// The entries Windows 7 gives `p`, and their words.
fn entries_of(p: &Program) -> Vec<(Entry, String)> {
    let mut out = vec![(Entry::Start, p.name.clone())];
    match (&p.pinned, &p.file) {
        (Some(_), _) => out.push((Entry::Unpin, jump::UNPIN.into())),
        (None, Some(_)) => out.push((Entry::Pin, jump::PIN.into())),
        (None, None) => {}
    }
    match p.windows.len() {
        0 => {}
        1 => out.push((Entry::Close, jump::CLOSE_ONE.into())),
        _ => out.push((Entry::Close, jump::CLOSE_ALL.into())),
    }
    out
}

/// Opens the list of `program` over its slot (an open one goes at once), with its places or own
/// items as last read (`places_now`).
pub fn open(owner: HWND, program: Program) {
    let places = places_now(&program);
    // SAFETY: a plain query; the window is only remembered.
    let previous = unsafe { GetForegroundWindow() };
    build(owner, program, places, previous, Some((true, Instant::now())));
}

/// Explorer's list again with the places just read, where its motion has got to (`WM_PLACES`).
fn rebuild(hwnd: HWND) {
    let Some((program, previous, motion)) = with_open(|o| o.motion.is_none_or(|(opening, _)| opening).then(|| (o.program.clone(), o.previous, o.motion))).flatten() else {
        return;
    };
    let key = list_key(&program);
    let Some(places) = PLACES.lock().ok().and_then(|p| p.last.clone()).filter(|(k, _)| *k == key).map(|(_, p)| p) else {
        // Another program's read ended: this one's starts.
        places_now(&program);
        return;
    };
    // SAFETY: a plain query of our own window.
    let owner = unsafe { GetWindow(hwnd, GW_OWNER) };
    build(owner, program, places, previous, motion);
    // The entry under the pointer lights at once, not at its next move.
    let mut at = windows_sys::Win32::Foundation::POINT { x: 0, y: 0 };
    let list = LIST.load(Ordering::SeqCst) as HWND;
    // SAFETY: plain queries of the pointer and our own new window.
    if unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut at) != 0 && windows_sys::Win32::Graphics::Gdi::ScreenToClient(list, &mut at) != 0 } {
        light(with_open(|o| entry_at(o, at.x, at.y)).flatten());
    }
}

/// The list of `program` with `places` over its slot (an open one goes at once), `motion` as far as
/// given (`None`: at rest).
fn build(owner: HWND, program: Program, places: Vec<Place>, previous: HWND, motion: Option<(bool, Instant)>) {
    destroy();
    let program = described(program);
    let Some((dpi, factor, aero, bar_top, monitor, color, clear)) = crate::bar::with_app(|app| {
        Some((app.seven_menu_dpi()?, app.seven_factor(), app.aero_glass(), app.bar_top_on_screen(), app.monitor, app.seven_color, app.seven_transparency))
    })
    .flatten() else {
        return;
    };
    let screen = Rect::new(monitor.left, monitor.top, monitor.right - monitor.left, monitor.bottom - monitor.top);
    let (tasks, words): (Vec<Entry>, Vec<String>) = entries_of(&program).into_iter().unzip();
    let entries: Vec<Entry> = (0..places.len()).map(Entry::Place).chain(tasks).collect();
    let lines_of = |l: &JumpLayout| {
        let tasks = words.iter().enumerate().map(|(i, w)| {
            let k = places.len() + i;
            (if i == 0 { program.icon.clone() } else { entry_icon(entries[k], l.icons[k].w) }, w.clone())
        });
        let own = places.iter().map(|p| (p.icon.clone().or_else(|| (!p.name.is_empty()).then(|| program.icon.clone()).flatten()), p.name.clone()));
        own.chain(tasks).collect::<Vec<_>>()
    };
    let texts: Vec<&str> = words.iter().map(String::as_str).collect();
    let listed: Vec<jump::Listed> = places.iter().map(|p| (p.title.as_str(), p.name.as_str(), p.pin)).collect();
    let centre = program.slot.x + program.slot.w / 2;
    // The glass is asked once the window is made (`WM_GLASS` brings it); the opaque colour first.
    // Above size 2 the list on glass is drawn at its 1x pixels, its glass read at them, and enlarged
    // by the factor as the Basic list is (`picture`).
    let aero_place = aero.then(|| jump::layout_with(dpi, &listed, &texts, flyout::border(dpi))).map(|l| {
        let (w, h) = (factor.len(l.width), factor.len(l.height));
        let (x, y) = overflow::place(centre, bar_top - factor.len(overflow::aero_gap(dpi)), w, h, screen);
        let rect = Rect::new(x, y, w, h);
        let glass = Framebuffer::new(l.width, l.height, color.opaque());
        (l, rect, glass)
    });
    let (layout, rect, aero, factor) = match aero_place {
        Some((l, rect, glass)) => (l, rect, Some((glass, screen)), factor),
        None => {
            let l = jump::layout_with(dpi, &listed, &texts, 1);
            let (w, h) = (factor.len(l.width), factor.len(l.height));
            let (x, y) = overflow::place(centre, bar_top, w, h, screen);
            (l, Rect::new(x, y, w, h), None, factor)
        }
    };
    let lines = lines_of(&layout);
    let at = window_rect(rect, aero.is_some(), factor);
    let class = wide(JUMP_CLASS);
    // SAFETY: a registered class; owned by the bar so it stays above it.
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED,
            class.as_ptr(),
            null(),
            WS_POPUP,
            at.x,
            at.y,
            at.w,
            at.h,
            owner,
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        )
    };
    if hwnd.is_null() {
        log_win32("CreateWindowExW(Jump List)");
        return;
    }
    crate::glass::leave_out(hwnd);
    LIST.store(hwnd as usize, Ordering::SeqCst);
    let aero = aero.map(|(opaque, screen)| {
        let asked = crate::glass::glass_over(BAR_HWND.load(Ordering::SeqCst) as HWND, hwnd, WM_GLASS, rect, &monitor, color, clear, factor);
        (asked.map_or(opaque, |(g, _)| g), screen)
    });
    let shown = motion.map_or(1.0, |(opening, at)| jump::shown(opening, at.elapsed().as_secs_f32() * 1000.0));
    let sunk = factor.len(jump::sunk(dpi, shown));
    OPEN.with(|cell| {
        *cell.borrow_mut() = Some(Open {
            hwnd,
            program,
            places,
            entries,
            lines,
            layout,
            factor,
            rect,
            aero,
            previous,
            hot: None,
            pin_hot: false,
            pin_pressed: false,
            pressed: None,
            tracking: false,
            motion,
            sunk,
            picture: None,
        })
    });
    present((shown * 255.0).round() as u8);
    // SAFETY: our own window and timer.
    unsafe {
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        take_focus(hwnd);
        if motion.is_some() {
            crate::frame::start(hwnd, MOTION);
        }
    }
    crate::monitor_lines::raise();
}

/// The picture of an entry that is not the program's own: the pin, the unpin, the close.
fn entry_icon(entry: Entry, n: i32) -> Option<Icon> {
    let which = match entry {
        Entry::Unpin => 0,
        Entry::Pin => 1,
        Entry::Close => 2,
        Entry::Start | Entry::Place(_) => return None,
    };
    Some(bevel_core::style_pictures::seven_jump(which, n))
}

/// The layered window of a list at `rect`: under Aero DWM's shadow round it (enlarged by `factor`
/// with the list).
fn window_rect(rect: Rect, aero: bool, factor: Scale) -> Rect {
    if !aero {
        return rect;
    }
    crate::layered::shadowed(rect, factor)
}

/// The list closes as Windows 7's: it fades out as it sinks (a press elsewhere, Esc, an entry
/// chosen). Nothing if none is open or it is closing already.
pub fn close() {
    let started = with_open(|o| {
        if o.motion.is_some_and(|(opening, _)| !opening) {
            return None;
        }
        // Closing from where the opening got to.
        let shown = o.motion.map_or(1.0, |(_, at)| jump::shown(true, at.elapsed().as_secs_f32() * 1000.0));
        let back = (1.0 - shown).clamp(0.0, 1.0).sqrt() * jump::MOTION_MS;
        o.motion = Some((false, Instant::now() - std::time::Duration::from_secs_f32(back / 1000.0)));
        Some(o.hwnd)
    })
    .flatten();
    if let Some(hwnd) = started {
        crate::frame::start(hwnd, MOTION);
    }
}

/// The glass behind the list was read: laid behind it, painted again (at rest; moving, the next
/// step shows it).
fn glass_arrived() {
    let Some((monitor, color, clear)) = crate::bar::with_app(|app| (app.monitor, app.seven_color, app.seven_transparency)) else { return };
    let resting = with_open(|o| {
        let (_, screen) = o.aero.as_ref()?;
        let screen = *screen;
        let (g, true) = crate::glass::glass_over(BAR_HWND.load(Ordering::SeqCst) as HWND, o.hwnd, WM_GLASS, o.rect, &monitor, color, clear, o.factor)? else { return None };
        o.aero = Some((g, screen));
        o.picture = None;
        Some(o.motion.is_none())
    })
    .flatten();
    if resting == Some(true) {
        present(255);
    }
}

/// The list goes at once, without its fade.
fn destroy() {
    let Some(open) = OPEN.with(|cell| cell.try_borrow_mut().ok().and_then(|mut o| o.take())) else {
        return;
    };
    crate::glass::let_in(open.hwnd);
    let _ = LIST.compare_exchange(open.hwnd as usize, 0, Ordering::SeqCst, Ordering::SeqCst);
    // SAFETY: our own window.
    unsafe { DestroyWindow(open.hwnd) };
}

/// One step of the motion: the list shows as much of itself as the time says, that far below its
/// place; at the end of the opening it rests, at the end of the closing it goes.
fn step(hwnd: HWND) {
    let Some((opening, shown)) = with_open(|o| o.motion.map(|(opening, at)| (opening, jump::shown(opening, at.elapsed().as_secs_f32() * 1000.0)))).flatten() else {
        crate::frame::stop(hwnd, MOTION);
        return;
    };
    let done = if opening { shown >= 1.0 } else { shown <= 0.0 };
    if done && !opening {
        destroy();
        return;
    }
    with_open(|o| {
        o.sunk = o.factor.len(jump::sunk(o.layout.dpi, shown));
        if done {
            o.motion = None;
        }
    });
    present((shown * 255.0).round() as u8);
    if done {
        crate::frame::stop(hwnd, MOTION);
    }
}

/// Gives the list its picture at `alpha`, where it stands now (`Open::sunk` below its place).
fn present(alpha: u8) {
    with_open(|o| {
        let at = window_rect(o.rect, o.aero.is_some(), o.factor);
        if o.picture.is_none() {
            o.picture = Some(picture(o));
        }
        let Some((over_black, coverage)) = &o.picture else { return };
        crate::layered::present_faded(o.hwnd, Rect::new(at.x, at.y + o.sunk, over_black.width, over_black.height), over_black, coverage, alpha);
    });
}

/// The list's picture over black and its coverage: under Aero DWM's frame and shadow round the face
/// (`layered::coverage_of`), at its 1x pixels and enlarged by the factor (above size 2), under Basic
/// the face enlarged by the factor, wholly the window's.
fn picture(o: &Open) -> (Framebuffer, Vec<u8>) {
    match &o.aero {
        Some((glass, screen)) => {
            let f = o.factor;
            let small = window_rect(Rect::new(0, 0, o.layout.width, o.layout.height), true, Scale::ONE);
            let draw = |fb: &mut Framebuffer| {
                let on_screen = (f.old(o.rect.x - screen.x), f.old(o.rect.y - screen.y));
                jump::paint_aero(fb, &o.layout, &o.lines, o.hot, o.pin_hot, glass, on_screen, (f.old_cover(screen.w), f.old_cover(screen.h)));
            };
            let coverage = crate::layered::coverage_of(small.w, small.h, draw);
            let mut over_black = Framebuffer::new(small.w, small.h, 0xFF00_0000);
            draw(&mut over_black);
            crate::layered::enlarged(f, &over_black, &coverage)
        }
        None => {
            let mut fb = Framebuffer::new(o.layout.width, o.layout.height, 0xFF00_0000);
            jump::paint(&mut fb, &o.layout, &o.lines, o.hot, o.pin_hot);
            let big = o.factor.enlarge(&fb);
            let coverage = vec![255; (big.width * big.height) as usize];
            (big, coverage)
        }
    }
}

/// A point of the list's window (pixels from its corner as it stands now) in its layout's pixels;
/// `None` in the shadow.
fn in_layout(o: &Open, x: i32, y: i32) -> Option<(i32, i32)> {
    let shadow = |s: i32| o.factor.len(s);
    let (x, y) = if o.aero.is_some() { (x - shadow(flyout::SHADOW[0]), y - shadow(flyout::SHADOW[1])) } else { (x, y) };
    let (x, y) = (o.factor.old_in(x, o.layout.width), o.factor.old_in(y - o.sunk, o.layout.height));
    Rect::new(0, 0, o.layout.width, o.layout.height).contains(x, y).then_some((x, y))
}

/// The entry under a point of the window (`None`: none, or the list is closing), and whether the
/// point is on its pin (a place's).
fn entry_at(o: &Open, x: i32, y: i32) -> Option<(usize, bool)> {
    if o.motion.is_some_and(|(opening, _)| !opening) {
        return None;
    }
    let (x, y) = in_layout(o, x, y)?;
    jump::entry_at(&o.layout, x, y).map(|i| (i, jump::pin_at(&o.layout, x, y) == Some(i)))
}

/// The pointer moved over the list: the entry under it lights.
fn mouse_move(hwnd: HWND, x: i32, y: i32) {
    let arm = with_open(|o| !std::mem::replace(&mut o.tracking, true)).unwrap_or(false);
    if arm {
        let mut track = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
        // SAFETY: a correctly sized struct for our own window.
        unsafe { TrackMouseEvent(&mut track) };
    }
    let hot = with_open(|o| entry_at(o, x, y)).flatten();
    light(hot);
}

/// `hot` lights, its pin too if the pointer is on it (none: none); the list is painted again if that
/// changed.
fn light(hot: Option<(usize, bool)>) {
    let changed = with_open(|o| {
        let (entry, pin) = (hot.map(|h| h.0), hot.is_some_and(|h| h.1));
        if (o.hot, o.pin_hot) == (entry, pin) {
            return None;
        }
        (o.hot, o.pin_hot) = (entry, pin);
        o.picture = None;
        Some(o.motion.is_none())
    })
    .flatten();
    // While it moves the next step shows it.
    if changed == Some(true) {
        present(255);
    }
}

/// The left button came up on entry `i` it went down on: the list closes and the entry is done.
fn choose(i: usize) {
    let Some((entry, program, places)) = with_open(|o| Some((*o.entries.get(i)?, o.program.clone(), o.places.clone()))).flatten() else {
        return;
    };
    close();
    match entry {
        Entry::Place(k) => match (&places[k].link, is_explorer(&program), &program.file) {
            (Some(link), ..) => launch_link(link.clone()),
            // shortcut: a recorded item opens in the program itself, given as its argument (Windows
            // asks the program's registered verb); upgrade if a program takes its files otherwise.
            // A recorded path holding a quote is refused: it could end the argument and add others.
            (None, false, Some(_)) if places[k].parsing.contains('"') => crate::log::log("jump list: a recorded item with a quote in its path was not opened"),
            (None, false, Some(file)) => {
                let (file, item) = (file.clone(), places[k].parsing.clone());
                off_bar("jump list item", move || {
                    let (verb, file, args) = (wide("open"), wide(&file), wide(&format!("\"{item}\"")));
                    // SAFETY: valid null-terminated strings. The item's path is never logged.
                    if unsafe { windows_sys::Win32::UI::Shell::ShellExecuteW(null_mut(), verb.as_ptr(), file.as_ptr(), args.as_ptr(), null(), 1) } as usize <= 32 {
                        crate::log::log("jump list: Windows did not open a recorded item");
                    }
                });
            }
            _ => {
                let place = places[k].parsing.clone();
                off_bar("jump list place", move || window_list::launch(&place));
            }
        },
        Entry::Start => window_list::launch(&program.start),
        Entry::Pin => {
            if let (Some(dir), Some(file)) = (crate::quick_launch::folder(), program.file) {
                let to = file.clone();
                // Announced before the file exists; Quick Launch's folder watch then lists it.
                crate::file_ops::create_named_shortcut(dir, program.name, file, move |link| crate::seven_store::pinned_now(link, to.clone()));
            }
        }
        // Asked first, as Quick Launch's Delete asks: the shortcut goes to the Recycle Bin.
        Entry::Unpin => {
            if let Some(link) = program.pinned {
                crate::quick_launch::delete_shortcut(std::path::Path::new(&link), false);
            }
        }
        Entry::Close => match program.windows.as_slice() {
            [one] => window_list::window_command(*one as HWND, WindowCommand::Close),
            many => window_list::group_command(&many.iter().map(|&w| w as HWND).collect::<Vec<_>>(), GroupCommand::Close),
        },
    }
}

pub unsafe extern "system" fn jump_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEMOVE => {
            let (x, y) = point(lparam);
            mouse_move(hwnd, x, y);
            return 0;
        }
        WM_MOUSELEAVE => {
            with_open(|o| o.tracking = false);
            light(None);
            return 0;
        }
        WM_TIMER if wparam == MOTION => {
            step(hwnd);
            return 0;
        }
        WM_PLACES => {
            rebuild(hwnd);
            return 0;
        }
        WM_GLASS => {
            glass_arrived();
            return 0;
        }
        WM_LBUTTONDOWN | WM_RBUTTONDOWN => {
            let (x, y) = point(lparam);
            // A press in the shadow is a press elsewhere.
            if with_open(|o| in_layout(o, x, y).is_none()).unwrap_or(false) {
                close();
                return 0;
            }
            if msg == WM_LBUTTONDOWN {
                with_open(|o| (o.pressed, o.pin_pressed) = entry_at(o, x, y).map_or((None, false), |(i, pin)| (Some(i), pin)));
            }
            return 0;
        }
        WM_LBUTTONUP => {
            let (x, y) = point(lparam);
            let up = with_open(|o| {
                let (pressed, pin) = (o.pressed.take(), std::mem::take(&mut o.pin_pressed));
                let here = entry_at(o, x, y);
                // A place's pin pinned or unpinned it: the list stays, built again once read.
                match (pressed, here) {
                    (Some(p), Some((i, true))) if pin && p == i => Err(o.places.get(i).map(|p| p.parsing.clone())),
                    (Some(p), Some((i, false))) if !pin && p == i => Ok(Some(i)),
                    _ => Ok(None),
                }
            });
            let chosen = match up {
                Some(Err(Some(parsing))) => {
                    if let Some(program) = with_open(|o| o.program.clone()) {
                        toggle_pin(parsing, program);
                    }
                    None
                }
                Some(Ok(i)) => i,
                _ => None,
            };
            if let Some(i) = chosen {
                choose(i);
            }
            return 0;
        }
        WM_KEYDOWN if wparam as u16 == VK_ESCAPE => {
            let previous = with_open(|o| o.previous).unwrap_or(null_mut());
            close();
            // SAFETY: `previous` is checked to still exist.
            unsafe {
                if !previous.is_null() && IsWindow(previous) != 0 {
                    SetForegroundWindow(previous);
                }
            }
            return 0;
        }
        // Another window got the focus (a press elsewhere): the list closes.
        WM_ACTIVATE if (wparam & 0xFFFF) as u32 == WA_INACTIVE => {
            close();
            return 0;
        }
        _ => {}
    }
    // SAFETY: default handling for everything else.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An outside review of 2026-12-12, finding 34, in the order of the events: A's list opens and
    /// its read starts (slow source); B's list opens while it runs (no read can start: B is kept);
    /// A's read ends with nothing new; B's read starts then all the same, and its places are B's.
    #[test]
    fn a_list_asked_while_another_reads_is_read_next() {
        let same = |a: &Vec<&str>, b: &Vec<&str>| a == b;
        let mut reads: Reads<&str, Vec<&str>> = Reads::new();
        assert!(reads.ask("A"), "A's read starts");
        reads.done("A".into(), vec!["a1"], same);
        assert!(reads.ask("A"), "A again (cached shown meanwhile)");
        assert!(!reads.ask("B"), "B while A's runs: kept");
        let (changed, next) = reads.done("A".into(), vec!["a1"], same);
        assert!(!changed, "A unchanged: nothing to post");
        assert_eq!(next, Some("B"), "B is read next all the same");
        assert!(!reads.ask("C"), "B's read runs now");
        let (changed, next) = reads.done("B".into(), vec!["b1"], same);
        assert!(changed && reads.last == Some(("B".into(), vec!["b1"])));
        assert_eq!(next, Some("C"), "the newest asked meanwhile");
        let (_, next) = reads.done("C".into(), vec![], same);
        assert_eq!(next, None);
        assert!(reads.ask("D"), "none runs: a read starts at once");
        reads.not_started();
        assert!(reads.ask("D"), "a read that could not start leaves none running");
    }

    fn program(pinned: bool, file: bool, windows: usize) -> Program {
        Program {
            name: "Windows PowerShell".into(),
            icon: None,
            start: "C:\\x.exe".into(),
            file: file.then(|| "C:\\x.exe".into()),
            pinned: pinned.then(|| "C:\\q\\Windows PowerShell.lnk".into()),
            windows: (0..windows as u64).collect(),
            slot: Rect::new(244, 1040, 62, 40),
        }
    }

    /// Quick access read on this PC (`cargo test -p bevel95 places -- --ignored --nocapture`):
    /// counts only, nothing of the places.
    #[test]
    #[ignore]
    fn quick_access_is_read() {
        // SAFETY: paired on this thread.
        let read = unsafe {
            CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32);
            let read = read_places();
            CoUninitialize();
            read
        };
        let pinned = read.iter().filter(|p| p.pin == Some(true)).count();
        let pictures = read.iter().filter(|p| p.icon.is_some()).count();
        println!("{} places, {pinned} pinned, {pictures} with a picture", read.len());
        assert!(read.iter().all(|p| !p.name.is_empty() && !p.parsing.is_empty() && p.icon.is_some()));
    }

    // (The ignored test that pinned and unpinned a scratch folder in the person's real Quick access
    // is gone: no test changes the person's Quick access, even for a moment.)

    /// The entries Windows 7 gives a program: its name, Pin or Unpin, Close window or Close all
    /// windows while it has windows; a window with no program file cannot be pinned.
    #[test]
    fn a_program_gets_windows_7s_entries() {
        let words = |p: &Program| entries_of(p).into_iter().map(|(_, w)| w).collect::<Vec<_>>();
        assert_eq!(words(&program(false, true, 1)), ["Windows PowerShell", jump::PIN, jump::CLOSE_ONE]);
        assert_eq!(words(&program(true, true, 0)), ["Windows PowerShell", jump::UNPIN]);
        assert_eq!(words(&program(true, true, 3)), ["Windows PowerShell", jump::UNPIN, jump::CLOSE_ALL]);
        assert_eq!(words(&program(false, false, 2)), ["Windows PowerShell", jump::CLOSE_ALL]);
    }
}
