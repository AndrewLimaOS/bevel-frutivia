//! Windows 7's Start menu search (`bevel_core::seven::search`): what it finds. Programs (the Start
//! menu's own Programs tree, as Quick Search lists it, `find`) and Control Panel's items are found
//! at once on the menu's thread; files through Windows Search (the shell's search folder,
//! `search-ms:`, over the indexed locations), on one thread of their own a moment after the last
//! key, with their groups and pictures, the menu told when they are in (`WM_SEARCH_FILES`).

use std::ffi::c_void;
use std::ptr::null_mut;
use std::sync::{Condvar, Mutex};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use bevel_core::seven::search::{self, Group, Hit, Kind};
use bevel_core::theme::Era;
use windows_sys::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::UI::Shell::Common::ITEMIDLIST;
use windows_sys::Win32::UI::Shell::{
    FOLDERID_CommonStartMenu, FOLDERID_Documents, FOLDERID_Music, FOLDERID_Pictures, FOLDERID_StartMenu, FOLDERID_Videos, ILCombine,
    ILFree, SHBindToObject, SHCONTF_FOLDERS, SHCONTF_NONFOLDERS, SHParseDisplayName, SIGDN_FILESYSPATH, SIGDN_NORMALDISPLAY,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};
use windows_sys::core::{GUID, HRESULT};

use crate::log::log;

/// Posted to the Start menu's window when files were found: wParam the search's number.
pub const WM_SEARCH_FILES: u32 = WM_APP + 2;

/// After the last key, the files are looked for this much later (PROVISIONAL: Windows 7 shows
/// them about 120 ms after a key, its programs' with them).
const DEBOUNCE: Duration = Duration::from_millis(100);

/// At most this many files are counted for a header (PROVISIONAL: Windows 7 counts them all).
const MOST_COUNTED: usize = 1000;

/// One file found: its path and its name as Explorer shows it.
#[derive(Clone, Debug)]
pub struct Found {
    pub path: String,
    pub name: String,
}

static ASKED: AtomicU64 = AtomicU64::new(0);
static FOUND: Mutex<Option<(u64, String, Vec<Group>)>> = Mutex::new(None);

/// The newest search the files' thread is to do (its number, text, the menu's window, the look
/// for the pictures); keys typed while it works only replace it.
struct Wanted {
    asked: u64,
    text: String,
    hwnd: usize,
    era: Era,
}

/// The files' thread: `None` until it is started, then whether it is running.
static WANTED: Mutex<(bool, Option<Wanted>)> = Mutex::new((false, None));
static WAKE: Condvar = Condvar::new();

/// The programs of `programs` (the Programs tree's, `find::programs`, with Bevel95's commands:
/// `find::with_commands`) that `text` finds as Windows 7 does (a word of the name begins with it;
/// a command as Quick Search finds it, by its words too), those started most often (`often`, their
/// targets) first, then Quick Search's order; each with its picture from `picture`.
pub fn programs(programs: &[bevel_core::find::Program], text: &str, often: &[String], picture: &mut impl FnMut(&str) -> Option<bevel_core::fb::Icon>) -> Group {
    let mut found: Vec<&bevel_core::find::Program> =
        bevel_core::find::find(programs, text).into_iter().map(|i| &programs[i]).filter(|p| p.command.is_some() || search::begins_word(&p.name, text)).collect();
    found.sort_by_key(|p| often.iter().position(|t| t.eq_ignore_ascii_case(&p.target)).unwrap_or(usize::MAX));
    let total = found.len();
    let hits = found.iter().take(search::MAX_HITS).map(|p| Hit { name: p.name.clone(), icon: picture(&p.target), target: p.target.clone() }).collect();
    Group { kind: Kind::Programs, total, hits }
}

/// Control Panel's items `text` finds, each with `icon`.
pub fn control_panel(text: &str, icon: Option<bevel_core::fb::Icon>) -> Group {
    let found = search::control_panel(text);
    let hits = found.iter().take(search::MAX_HITS).map(|(n, t)| Hit { name: n.to_string(), icon: icon.clone(), target: t.to_string() }).collect();
    Group { kind: Kind::ControlPanel, total: found.len(), hits }
}

/// Looks for the files `text` finds, a moment from now on the files' thread (one for every
/// search, started the first time; a newer search makes it give up); `hwnd` hears when they are in.
pub fn files(hwnd: HWND, text: &str, era: Era) {
    let asked = ASKED.fetch_add(1, Ordering::SeqCst) + 1;
    let Ok(mut wanted) = WANTED.lock() else { return };
    wanted.1 = Some(Wanted { asked, text: text.to_string(), hwnd: hwnd as usize, era });
    if !wanted.0 {
        match bevel_winkit::worker::spawn("start menu search", look) {
            Ok(_) => wanted.0 = true,
            Err(e) => log(&format!("start menu search: could not start looking for files: {e}")),
        }
    }
    WAKE.notify_one();
}

/// The files' thread: each newest search in turn, after `DEBOUNCE`, found, grouped and pictured.
fn look() {
    bevel_winkit::com::init();
    loop {
        let w = {
            let Ok(mut wanted) = WANTED.lock() else { return };
            loop {
                if let Some(w) = wanted.1.take() {
                    break w;
                }
                let Ok(next) = WAKE.wait(wanted) else { return };
                wanted = next;
            }
        };
        std::thread::sleep(DEBOUNCE);
        if ASKED.load(Ordering::SeqCst) != w.asked {
            continue;
        }
        let found = query(&w.text, w.asked);
        if ASKED.load(Ordering::SeqCst) != w.asked {
            continue;
        }
        let groups = file_groups(&found, &mut |path| crate::start_menu::file_icon(w.era, path));
        if let Ok(mut slot) = FOUND.lock() {
            *slot = Some((w.asked, w.text, groups));
        }
        // SAFETY: posting to the menu's window (a stale handle just fails).
        unsafe { PostMessageW(w.hwnd as HWND, WM_SEARCH_FILES, w.asked as WPARAM, 0 as LPARAM) };
    }
}

/// No search is wanted any more (the text was cleared, the menu closed).
pub fn cancel() {
    ASKED.fetch_add(1, Ordering::SeqCst);
}

/// The files' groups found for search `asked`, if they are still the newest, with the text they
/// are for.
pub fn take(asked: u64) -> Option<(String, Vec<Group>)> {
    let mut slot = FOUND.lock().ok()?;
    match slot.take() {
        Some((n, text, found)) if n == asked && ASKED.load(Ordering::SeqCst) == asked => Some((text, found)),
        _ => None,
    }
}

/// The files' groups (`search::kind_of`, by their names or their library), each file's picture
/// from `picture`.
fn file_groups(found: &[Found], picture: &mut impl FnMut(&str) -> Option<bevel_core::fb::Icon>) -> Vec<Group> {
    let libraries: Vec<(Kind, String)> = [(Kind::Documents, &FOLDERID_Documents), (Kind::Music, &FOLDERID_Music), (Kind::Pictures, &FOLDERID_Pictures), (Kind::Videos, &FOLDERID_Videos)]
        .iter()
        .filter_map(|(k, id)| Some((*k, bevel_winkit::shell::known_folder(id)?.display().to_string())))
        .collect();
    let mut groups: Vec<Group> = Vec::new();
    for f in found {
        let folder = !f.path.contains('.') || std::path::Path::new(&f.path).is_dir();
        let kind = search::kind_of(&f.path, folder, &libraries);
        let i = match groups.iter().position(|g| g.kind == kind) {
            Some(i) => i,
            None => {
                groups.push(Group { kind, total: 0, hits: Vec::new() });
                groups.len() - 1
            }
        };
        let g = &mut groups[i];
        g.total += 1;
        if g.hits.len() < search::MAX_HITS {
            g.hits.push(Hit { name: f.name.clone(), icon: picture(&f.path), target: f.path.clone() });
        }
    }
    groups
}

/// `text` as a `search-ms:` query's value (percent-encoded).
pub fn encoded(text: &str) -> String {
    text.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// Explorer's search window for `text`: over the indexed locations (Windows 7's "See more
/// results"), or one group's (its header): the Start menu's programs, Control Panel, or one kind of
/// file (Windows 7 opened its own "Start Menu Search Results in ..." windows: PROVISIONAL).
pub fn search_window(text: &str, kind: Option<Kind>) -> String {
    let q = encoded(text);
    let folder = |id: &GUID| bevel_winkit::shell::known_folder(id).map(|d| format!("&crumb=location:{}", encoded(&d.display().to_string())));
    match kind {
        Some(Kind::Programs) => format!("search-ms:query={q}{}{}", folder(&FOLDERID_StartMenu).unwrap_or_default(), folder(&FOLDERID_CommonStartMenu).unwrap_or_default()),
        Some(Kind::ControlPanel) => format!("search-ms:query={q}&crumb=location:shell%3A%3A%3A%7B26EE0668-A00A-44D7-9371-BEB064C98683%7D"),
        Some(k @ (Kind::Documents | Kind::Music | Kind::Pictures | Kind::Videos)) => {
            let kind = match k {
                Kind::Documents => "document",
                Kind::Music => "music",
                Kind::Pictures => "picture",
                _ => "video",
            };
            format!("search-ms:query={}", encoded(&format!("{text} kind:{kind}")))
        }
        _ => format!("search-ms:query={q}"),
    }
}

/// IID_IShellFolder (shobjidl_core.h) and the method slots used.
const IID_SHELL_FOLDER: GUID = GUID::from_u128(0x000214E6_0000_0000_C000_000000000046);
const ENUM_OBJECTS_SLOT: usize = 4;
const NEXT_SLOT: usize = 3;
type EnumObjects = unsafe extern "system" fn(*mut c_void, HWND, u32, *mut *mut c_void) -> HRESULT;
type Next = unsafe extern "system" fn(*mut c_void, u32, *mut *mut ITEMIDLIST, *mut u32) -> HRESULT;

/// Windows Search's files for `text` over the indexed locations (the shell's search folder), up to
/// `MOST_COUNTED`, leaving out the Start menu's own shortcuts (the Programs group has them); gives
/// up as soon as a newer search than `asked` is wanted.
fn query(text: &str, asked: u64) -> Vec<Found> {
    let skip: Vec<String> = [&FOLDERID_StartMenu, &FOLDERID_CommonStartMenu]
        .iter()
        .filter_map(|id| Some(bevel_winkit::shell::known_folder(id)?.display().to_string().to_lowercase() + "\\"))
        .collect();
    let address = bevel_winkit::util::wide(&format!("search-ms:query={}", encoded(text)));
    let mut found = Vec::new();
    // SAFETY: documented shell calls with valid pointers; every item list the shell hands out is
    // freed (ILFree, CoTaskMemFree) and every COM reference released; the two methods are called
    // through their documented places in the method tables.
    unsafe {
        let mut root: *mut ITEMIDLIST = null_mut();
        let hr = SHParseDisplayName(address.as_ptr(), null_mut(), &mut root, 0, null_mut());
        if hr != 0 || root.is_null() {
            log(&format!("start menu search: Windows Search could not be asked (error {hr:#x})"));
            return found;
        }
        let mut folder: *mut c_void = null_mut();
        if SHBindToObject(null_mut(), root, null_mut(), &IID_SHELL_FOLDER, &mut folder) != 0 || folder.is_null() {
            ILFree(root);
            return found;
        }
        let mut list: *mut c_void = null_mut();
        let flags = (SHCONTF_FOLDERS | SHCONTF_NONFOLDERS) as u32;
        if bevel_winkit::com::method::<EnumObjects>(folder, ENUM_OBJECTS_SLOT)(folder, null_mut(), flags, &mut list) == 0 && !list.is_null() {
            let next = bevel_winkit::com::method::<Next>(list, NEXT_SLOT);
            while found.len() < MOST_COUNTED && ASKED.load(Ordering::SeqCst) == asked {
                let (mut child, mut fetched): (*mut ITEMIDLIST, u32) = (null_mut(), 0);
                if next(list, 1, &mut child, &mut fetched) != 0 || child.is_null() {
                    break;
                }
                let full = ILCombine(root, child);
                CoTaskMemFree(child as *const c_void);
                if full.is_null() {
                    continue;
                }
                let path = crate::apps::name_of(full, SIGDN_FILESYSPATH);
                let name = crate::apps::name_of(full, SIGDN_NORMALDISPLAY);
                ILFree(full);
                if let (Some(path), Some(name)) = (path, name)
                    && !skip.iter().any(|s| path.to_lowercase().starts_with(s))
                {
                    found.push(Found { path, name });
                }
            }
            bevel_winkit::com::release(list);
        }
        bevel_winkit::com::release(folder);
        ILFree(root);
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queries_are_encoded() {
        assert_eq!(encoded("a b&c"), "a%20b%26c");
        assert!(search_window("x", None).starts_with("search-ms:query=x"));
        assert_eq!(search_window("x", Some(Kind::Music)), "search-ms:query=x%20kind%3Amusic");
    }
}
