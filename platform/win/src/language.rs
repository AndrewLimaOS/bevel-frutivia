//! Windows' input languages, for Windows 7's language button on the bar (the language bar docked
//! in the taskbar, as Windows 7 shows it while there is more than one): the list
//! (GetKeyboardLayoutList), the window in front's language (its thread's layout), the names from
//! the locale tables, and the switch (WM_INPUTLANGCHANGEREQUEST, as the language bar asks it).

use std::ptr::null_mut;
use std::sync::Mutex;

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::Globalization::{GetLocaleInfoW, LOCALE_SABBREVLANGNAME, LOCALE_SENGLISHDISPLAYNAME};
use windows_sys::Win32::System::Registry::{HKEY, HKEY_LOCAL_MACHINE, KEY_READ, RegCloseKey, RegEnumKeyExW, RegOpenKeyExW};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetKeyboardLayout, GetKeyboardLayoutList};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId, PostMessageW, WM_INPUTLANGCHANGEREQUEST};

use crate::quick_launch::reg_string;
use crate::util::wide;

/// A keyboard layout's language (its low word, a LANGID; as an LCID, the default sort).
fn language_of(hkl: isize) -> u32 {
    (hkl as usize & 0xFFFF) as u32
}

/// Every keyboard layout (an HKL) of every input language, in Windows' order.
pub fn layouts() -> Vec<isize> {
    // SAFETY: the first call asks how many there are, the second fills a buffer that long.
    unsafe {
        let mut list = vec![null_mut(); GetKeyboardLayoutList(0, null_mut()).max(0) as usize];
        let n = GetKeyboardLayoutList(list.len() as i32, list.as_mut_ptr());
        list.truncate(n.max(0) as usize);
        list.into_iter().map(|h| h as isize).collect()
    }
}

/// A layout's entry in the language menu: its language's name ("French (France)"), and after it
/// the layout's when its language has several among `all` ("English (United States) - French").
// shortcut: one menu for languages and layouts, where Windows 7 adds a second button (the
// keyboard's) for a language with several layouts; upgrade when that button is measured.
pub fn menu_name(hkl: isize, all: &[isize]) -> String {
    if all.iter().filter(|&&h| language_of(h) == language_of(hkl)).count() > 1 {
        format!("{} - {}", long_name(hkl), layout_name(hkl))
    } else {
        long_name(hkl)
    }
}

const LAYOUTS_KEY: &str = "SYSTEM\\CurrentControlSet\\Control\\Keyboard Layouts";

/// A layout's name as English Windows 7 lists it ("French", "US"): its "Layout Text" under its
/// registry name (its KLID: the HKL's high word, "0000040C"; an IME's, the whole HKL; a variant's,
/// high word Fxxx, the layout whose "Layout Id" is the low three digits).
pub fn layout_name(hkl: isize) -> String {
    let device = (hkl as usize >> 16) & 0xFFFF;
    let klid = match device & 0xF000 {
        0xF000 => {
            let id = format!("{:04x}", device & 0x0FFF);
            subkeys(LAYOUTS_KEY).into_iter().find(|k| {
                reg_string(HKEY_LOCAL_MACHINE, &format!("{LAYOUTS_KEY}\\{k}"), "Layout Id").is_some_and(|v| v.eq_ignore_ascii_case(&id))
            })
        }
        0xE000 => Some(format!("{:08X}", hkl as usize & 0xFFFF_FFFF)),
        _ => Some(format!("{device:08X}")),
    };
    klid.and_then(|k| reg_string(HKEY_LOCAL_MACHINE, &format!("{LAYOUTS_KEY}\\{k}"), "Layout Text")).unwrap_or_else(|| long_name(hkl))
}

/// The names of the keys under HKEY_LOCAL_MACHINE\`key`.
fn subkeys(key: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut open: HKEY = null_mut();
    // SAFETY: a null-terminated name and an out-handle, closed below; each name into a buffer of
    // its length in characters.
    unsafe {
        if RegOpenKeyExW(HKEY_LOCAL_MACHINE, wide(key).as_ptr(), 0, KEY_READ, &mut open) != 0 {
            return out;
        }
        for i in 0.. {
            let mut name = [0u16; 256];
            let mut len = name.len() as u32;
            if RegEnumKeyExW(open, i, name.as_mut_ptr(), &mut len, null_mut(), null_mut(), null_mut(), null_mut()) != 0 {
                break;
            }
            out.push(String::from_utf16_lossy(&name[..len as usize]));
        }
        RegCloseKey(open);
    }
    out
}

/// The input language of the window in front (its thread's keyboard layout).
pub fn current() -> isize {
    // SAFETY: plain queries; no window in front gives thread 0, this thread's layout.
    unsafe { GetKeyboardLayout(GetWindowThreadProcessId(GetForegroundWindow(), null_mut())) as isize }
}

fn locale_text(hkl: isize, what: u32) -> String {
    let mut buf = [0u16; 128];
    // SAFETY: the buffer and its length in characters.
    let n = unsafe { GetLocaleInfoW(language_of(hkl), what, buf.as_mut_ptr(), buf.len() as i32) };
    // (n counts the closing nul; 0 is a failure)
    String::from_utf16_lossy(&buf[..(n.max(1) - 1) as usize])
}

/// The button's letters as Windows 7 shows them: the first two of the language's abbreviated
/// name (FRA, ENU, DEU, NOR: FR, EN, DE, NO).
pub fn short_name(hkl: isize) -> String {
    locale_text(hkl, LOCALE_SABBREVLANGNAME).chars().take(2).collect()
}

/// The language's name in the menu, as English Windows 7 lists it ("French (France)").
pub fn long_name(hkl: isize) -> String {
    locale_text(hkl, LOCALE_SENGLISHDISPLAYNAME)
}

/// The button's letters while Windows has more than one keyboard layout (languages, or layouts of
/// one language); none with only one (the button then does not show, as in Windows 7).
pub fn label() -> Option<String> {
    (layouts().len() > 1).then(|| short_name(current()))
}

/// Switches `window` (the window that was in front when the menu opened) to the language `hkl`.
pub fn switch(window: HWND, hkl: isize) {
    // SAFETY: a message posted to any window; the window's own default handling switches.
    unsafe { PostMessageW(window, WM_INPUTLANGCHANGEREQUEST, 0, hkl) };
}

/// The letters the bar's last look found (`changed`).
static SEEN: Mutex<Option<String>> = Mutex::new(None);

/// Whether the button's letters changed since the last look (the bar then paints again).
pub fn changed() -> bool {
    let now = label();
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    if *seen == now {
        return false;
    }
    *seen = now;
    true
}
