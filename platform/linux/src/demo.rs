//! What still stands in for host data: the demo tray, shown only while no
//! StatusNotifier item stands (`tray` replaces it the moment one does),
//! and, for the offscreen pictures, demo tasks. Real programs come from
//! `.desktop` files (`apps`) with their real icons (`icons`), real windows
//! from the window manager (`x11`'s EWMH reading), and the clock is the
//! system's, ticking once a minute.

#[cfg(feature = "generic")]
use bevel_core::icons;
use bevel_core::paint::{Bar, Pinned, Task, TaskState};
#[cfg(feature = "generic")]
use bevel_core::status::{self, Network, Power};
#[cfg(feature = "generic")]
use bevel_core::style_pictures as sp;
use bevel_core::theme::BarStyle;
#[cfg(feature = "generic")]
use bevel_core::theme::Era;
#[cfg(feature = "generic")]
use bevel_core::window_icons::ClassicWindow;

use crate::Look;

fn task(title: &str, icon: bevel_core::fb::Icon, state: TaskState) -> Task {
    Task { title: title.into(), icon: Some(icon), state }
}

/// The local time as the classic clock shows it ("3:45 PM") and the short date the
/// 7 style's second line shows ("12/16/2026"), from libc's `localtime_r` — the one
/// system call the prototype needs, so no date crate is pulled in.
pub fn clock_and_date() -> (String, String) {
    #[repr(C)]
    struct Tm {
        tm_sec: i32,
        tm_min: i32,
        tm_hour: i32,
        tm_mday: i32,
        tm_mon: i32,
        tm_year: i32,
        tm_wday: i32,
        tm_yday: i32,
        tm_isdst: i32,
        tm_gmtoff: i64,
        tm_zone: *const std::ffi::c_char,
    }
    unsafe extern "C" {
        fn time(t: *mut i64) -> i64;
        fn localtime_r(timep: *const i64, result: *mut Tm) -> *mut Tm;
    }
    let mut tm = Tm {
        tm_sec: 0,
        tm_min: 0,
        tm_hour: 0,
        tm_mday: 1,
        tm_mon: 0,
        tm_year: 70,
        tm_wday: 0,
        tm_yday: 0,
        tm_isdst: 0,
        tm_gmtoff: 0,
        tm_zone: std::ptr::null(),
    };
    // SAFETY: plain libc calls; `tm` is a valid, fully written-out `struct tm` layout
    // for glibc/musl on 64-bit Linux, and the pointers are to live locals.
    let ok = unsafe {
        let now = time(std::ptr::null_mut());
        !localtime_r(&now, &mut tm).is_null()
    };
    if !ok {
        return ("12:00 PM".into(), "1/1/1970".into());
    }
    let (hour12, ampm) = match tm.tm_hour {
        0 => (12, "AM"),
        1..=11 => (tm.tm_hour, "AM"),
        12 => (12, "PM"),
        h => (h - 12, "PM"),
    };
    (
        format!("{hour12}:{:02} {ampm}", tm.tm_min),
        format!("{}/{}/{}", tm.tm_mon + 1, tm.tm_mday, tm.tm_year + 1900),
    )
}

/// The bar's frame for `look`: clock, date and the demo tray (replaced by
/// the real items in `tray::apply` when any stand), with
/// no tasks yet. The X11 host fills the tasks from the window manager; the
/// offscreen pictures fill them with the demo ones below.
fn base_bar(look: Look) -> Bar {
    let (clock, date) = clock_and_date();
    let mut bar = Bar { clock, clock_widest: "12:00 AM".into(), date, ..Bar::default() };
    if look.frutivia {
        // The flavor's own demo tray, drawn by code (src/frutivia.rs);
        // real StatusNotifier items replace it as on every look.
        bar.tray = crate::frutivia::demo_tray();
        bar.tray_all_shown = true;
        return bar;
    }
    #[cfg(feature = "generic")]
    {
        let net = Network { connected: true, cable: false, name: "Wi-Fi".into(), ..Network::default() };
        let power = Power { battery: true, on_ac: Some(false), percent: Some(87), ..Power::default() };
        match look.style {
            BarStyle::Classic => {
                bar.tray = vec![
                    Some(status::network_icon(look.era, &net)),
                    Some(status::power_icon(look.era, &power)),
                    Some(icons::speaker(false)),
                ];
            }
            BarStyle::Xp => {
                bar.tray = vec![
                    Some(sp::xp_network(&net)),
                    Some(status::power_icon(Era::Win2000, &power)),
                    Some(sp::xp_speaker(false)),
                ];
                bar.xp_arrow = Some(false);
            }
            BarStyle::Vista | BarStyle::Seven => {
                bar.tray = vec![
                    Some(sp::seven_network(&net, 16)),
                    Some(sp::seven_power(&power, 16)),
                    Some(sp::seven_speaker(0.5, false, 16)),
                ];
                if look.style == BarStyle::Seven {
                    bar.tray_all_shown = true;
                } else {
                    // Vista set the system's icons apart from the programs' by a gap.
                    bar.system_icons = 3;
                }
            }
            BarStyle::Win31 => unreachable!("Windows 3.1 has no taskbar; it is not in LOOKS"),
        }
    }
    bar
}

/// The demo bar for the offscreen pictures (no window manager to ask there).
pub fn bar(look: Look) -> Bar {
    let mut bar = base_bar(look);
    if look.frutivia {
        use crate::frutivia::{glyph_icon, Glyph};
        bar.tasks = vec![
            task("Files", glyph_icon(Glyph::Folder, 16), TaskState::Normal),
            task("Notes", glyph_icon(Glyph::Documents, 16), TaskState::Active),
            task("Music", glyph_icon(Glyph::Music, 16), TaskState::Normal),
        ];
        bar.big_icons = vec![
            Some(glyph_icon(Glyph::Folder, 32)),
            Some(glyph_icon(Glyph::Documents, 32)),
            Some(glyph_icon(Glyph::Music, 32)),
        ];
        bar.task_windows = vec![1, 2, 1];
        bar.pinned = vec![
            Pinned { icon: Some(glyph_icon(Glyph::Folder, 32)), task: Some(0) },
            Pinned { icon: Some(glyph_icon(Glyph::Documents, 32)), task: Some(1) },
            Pinned { icon: Some(glyph_icon(Glyph::Music, 32)), task: Some(2) },
        ];
        return bar;
    }
    #[cfg(feature = "generic")]
    match look.style {
        BarStyle::Classic => {
            bar.tasks = vec![
                task("My Computer", icons::program_group(look.era), TaskState::Normal),
                task("Notes - Text Editor", icons::tree_group(look.era), TaskState::Active),
                task("Web Browser", icons::favorites_folder(), TaskState::Normal),
            ];
        }
        BarStyle::Xp => {
            bar.tasks = vec![
                task("Notepad", sp::xp_window(ClassicWindow::Notepad, 16), TaskState::Normal),
                task("My Documents", sp::xp_window(ClassicWindow::MyDocuments, 16), TaskState::Active),
                task("Windows Explorer", sp::xp_window(ClassicWindow::Folder, 16), TaskState::Normal),
            ];
        }
        BarStyle::Vista | BarStyle::Seven => {
            let pic = |kind: ClassicWindow, n: i32| sp::seven_window(kind, n);
            bar.tasks = vec![
                task("Notepad", pic(ClassicWindow::Notepad, 16), TaskState::Normal),
                task("Windows Explorer", pic(ClassicWindow::Folder, 16), TaskState::Active),
            ];
            bar.big_icons = vec![Some(pic(ClassicWindow::Notepad, 32)), Some(pic(ClassicWindow::Folder, 32))];
            bar.task_windows = vec![1, 2];
            if look.style == BarStyle::Seven {
                bar.pinned = vec![
                    Pinned { icon: Some(pic(ClassicWindow::MyComputer, 32)), task: None },
                    Pinned { icon: Some(pic(ClassicWindow::Notepad, 32)), task: Some(0) },
                    Pinned { icon: Some(pic(ClassicWindow::Folder, 32)), task: Some(1) },
                ];
            }
        }
        BarStyle::Win31 => unreachable!("Windows 3.1 has no taskbar; it is not in LOOKS"),
    }
    bar
}

/// The live bar: real tasks (one per window the window manager lists), their
/// 32x32 pictures for the 7 style, and the pinned programs (the first real
/// programs, until pinning is a setting; clicking one launches it).
pub fn bar_with_tasks(
    look: Look,
    tasks: Vec<Task>,
    big_icons: Vec<Option<bevel_core::fb::Icon>>,
    pinned: Vec<Pinned>,
) -> Bar {
    let mut bar = base_bar(look);
    bar.task_windows = vec![1; tasks.len()];
    bar.tasks = tasks;
    bar.big_icons = big_icons;
    if look.style == BarStyle::Seven {
        bar.pinned = pinned;
    }
    bar
}

/// What each demo tray icon is called, for the click log, in `base_bar`'s
/// tray order.
pub fn tray_names(look: Look) -> &'static [&'static str] {
    let _ = look;
    &["Network", "Power", "Volume"]
}

/// The signed-in user's name for the menus (XP/Vista/7 and the
/// Frutivia flavor alike; Athrio, 2026-12-16): the person's own name
/// from the system, never the author's. `$BEVEL_LINUX_USER` when set
/// (demos and tests), else the account's real name from `/etc/passwd`'s
/// GECOS field, else the account name, else `$USER`, else an honest
/// "User". Credits and About keep Andrew Lima as the author.
pub fn user_name() -> String {
    // SAFETY: getuid is a plain libc call with no arguments.
    let uid = unsafe { getuid() };
    let passwd = std::fs::read_to_string("/etc/passwd").ok();
    resolve_user_name(
        uid,
        passwd.as_deref(),
        std::env::var("USER").ok().as_deref(),
        std::env::var("BEVEL_LINUX_USER").ok().as_deref(),
    )
}

/// `user_name`'s decision, pure: every input injected. The GECOS real
/// name is shown whole (as XP/Vista/7 showed it), with the passwd
/// convention's `&` standing for the account name capitalized; a root
/// session shows root's own name, not a stand-in.
fn resolve_user_name(uid: u32, passwd: Option<&str>, env_user: Option<&str>, override_name: Option<&str>) -> String {
    if let Some(name) = override_name.map(str::trim).filter(|n| !n.is_empty()) {
        return name.to_string();
    }
    if let Some(passwd) = passwd {
        for line in passwd.lines() {
            let fields: Vec<&str> = line.split(':').collect();
            if fields.len() >= 5 && fields[2].parse::<u32>() == Ok(uid) {
                let account = fields[0].trim();
                let gecos = fields[4].split(',').next().unwrap_or("").trim();
                if !gecos.is_empty() {
                    let mut name = String::new();
                    for ch in gecos.chars() {
                        if ch == '&' {
                            let mut chars = account.chars();
                            if let Some(first) = chars.next() {
                                name.extend(first.to_uppercase());
                                name.push_str(chars.as_str());
                            }
                        } else {
                            name.push(ch);
                        }
                    }
                    let name = name.trim().to_string();
                    if !name.is_empty() {
                        return name;
                    }
                }
                if !account.is_empty() {
                    return account.to_string();
                }
                break;
            }
        }
    }
    if let Some(user) = env_user.map(str::trim).filter(|u| !u.is_empty()) {
        return user.to_string();
    }
    "User".into()
}

#[cfg(test)]
mod user_name_tests {
    use super::resolve_user_name;

    const PASSWD: &str = "root:x:0:0:root:/root:/bin/bash\n\
        athrio:x:1000:1000:Athrio Silva,Room 1,555:/home/athrio:/bin/bash\n\
        noname:x:1001:1001::/home/noname:/bin/bash\n\
        amp:x:1002:1002:& User:/home/amp:/bin/bash\n";

    #[test]
    fn the_persons_own_name_from_the_system() {
        // The real name whole, from GECOS.
        assert_eq!(resolve_user_name(1000, Some(PASSWD), Some("ignored"), None), "Athrio Silva");
        // No real name: the account name.
        assert_eq!(resolve_user_name(1001, Some(PASSWD), None, None), "noname");
        // The passwd `&` convention.
        assert_eq!(resolve_user_name(1002, Some(PASSWD), None, None), "Amp User");
        // Root shows root, never a stand-in name.
        assert_eq!(resolve_user_name(0, Some(PASSWD), None, None), "root");
        // No passwd entry: $USER; nothing at all: an honest fallback.
        assert_eq!(resolve_user_name(1234, Some(PASSWD), Some("maria"), None), "maria");
        assert_eq!(resolve_user_name(1234, None, None, None), "User");
        assert_eq!(resolve_user_name(1234, None, Some("  "), None), "User");
        // The demo/test override wins, trimmed; empty does not.
        assert_eq!(resolve_user_name(1000, Some(PASSWD), None, Some("  Demo ")), "Demo");
        assert_eq!(resolve_user_name(1000, Some(PASSWD), None, Some("")), "Athrio Silva");
    }
}

unsafe extern "C" {
    fn getuid() -> u32;
}
