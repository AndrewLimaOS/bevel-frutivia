//! The bar's demo data: what a real Linux host will one day fill from the window
//! manager (the window list), StatusNotifier (the tray) and the clock. The titles are
//! made up; the pictures are the core's own, as the Windows bar hands them over.

use bevel_core::icons;
use bevel_core::paint::{Bar, Pinned, Task, TaskState};
use bevel_core::status::{self, Network, Power};
use bevel_core::style_pictures as sp;
use bevel_core::theme::{BarStyle, Era};
use bevel_core::window_icons::ClassicWindow;

use crate::Look;

fn task(title: &str, icon: bevel_core::fb::Icon, state: TaskState) -> Task {
    Task { title: title.into(), icon: Some(icon), state }
}

/// The local time as the classic clock shows it ("3:45 PM") and the short date the
/// 7 style's second line shows ("12/16/2026"), from libc's `localtime_r` — the one
/// system call the prototype needs, so no date crate is pulled in.
fn clock_and_date() -> (String, String) {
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

pub fn bar(look: Look) -> Bar {
    let (clock, date) = clock_and_date();
    let net = Network { connected: true, cable: false, name: "Wi-Fi".into(), ..Network::default() };
    let power = Power { battery: true, on_ac: Some(false), percent: Some(87), ..Power::default() };
    let mut bar = Bar { clock, clock_widest: "12:00 AM".into(), date, ..Bar::default() };
    match look.style {
        BarStyle::Classic => {
            let era = look.era;
            bar.tasks = vec![
                task("My Computer", icons::program_group(era), TaskState::Normal),
                task("Notes - Text Editor", icons::tree_group(era), TaskState::Active),
                task("Web Browser", icons::favorites_folder(), TaskState::Normal),
            ];
            bar.tray = vec![
                Some(status::network_icon(era, &net)),
                Some(status::power_icon(era, &power)),
                Some(icons::speaker(false)),
            ];
        }
        BarStyle::Xp => {
            bar.tasks = vec![
                task("Notepad", sp::xp_window(ClassicWindow::Notepad, 16), TaskState::Normal),
                task("My Documents", sp::xp_window(ClassicWindow::MyDocuments, 16), TaskState::Active),
                task("Windows Explorer", sp::xp_window(ClassicWindow::Folder, 16), TaskState::Normal),
            ];
            bar.tray = vec![
                Some(sp::xp_network(&net)),
                Some(status::power_icon(Era::Win2000, &power)),
                Some(sp::xp_speaker(false)),
            ];
            bar.xp_arrow = Some(false);
        }
        BarStyle::Vista | BarStyle::Seven => {
            let seven = look.style == BarStyle::Seven;
            let pic = |kind: ClassicWindow, n: i32| sp::seven_window(kind, n);
            bar.tasks = vec![
                task("Notepad", pic(ClassicWindow::Notepad, 16), TaskState::Normal),
                task("Windows Explorer", pic(ClassicWindow::Folder, 16), TaskState::Active),
            ];
            bar.big_icons = vec![Some(pic(ClassicWindow::Notepad, 32)), Some(pic(ClassicWindow::Folder, 32))];
            bar.task_windows = vec![1, 2];
            if seven {
                bar.pinned = vec![
                    Pinned { icon: Some(pic(ClassicWindow::MyComputer, 32)), task: None },
                    Pinned { icon: Some(pic(ClassicWindow::Notepad, 32)), task: Some(0) },
                    Pinned { icon: Some(pic(ClassicWindow::Folder, 32)), task: Some(1) },
                ];
                bar.tray = vec![
                    Some(sp::seven_network(&net, 16)),
                    Some(sp::seven_power(&power, 16)),
                    Some(sp::seven_speaker(0.5, false, 16)),
                ];
                bar.tray_all_shown = true;
            } else {
                bar.tray = vec![
                    Some(sp::seven_network(&net, 16)),
                    Some(sp::seven_power(&power, 16)),
                    Some(sp::seven_speaker(0.5, false, 16)),
                ];
                // Vista set the system's icons apart from the programs' by a gap.
                bar.system_icons = 3;
            }
        }
        BarStyle::Win31 => unreachable!("Windows 3.1 has no taskbar; it is not in LOOKS"),
    }
    bar
}

/// The signed-in user the demo Start menus name. A real host reads it from the
/// system account; the prototype signs Andrew in.
pub const USER: &str = "Andrew";

/// What each demo tray icon is called, for the click log, in `bar`'s tray order.
pub fn tray_names(look: Look) -> &'static [&'static str] {
    let _ = look;
    &["Network", "Power", "Volume"]
}

/// The demo Start menu for a look, and its style: the same constructors the
/// Windows flavor opens with (`start::menu`, `xp_start::menu_in`,
/// `seven_start::vista_menu`, `seven_start::menu`), fed demo programs instead of
/// the shell's. `room` is the height above the bar in 1x pixels; the XP, Vista
/// and 7 menus shorten themselves to it, as the originals did on short screens.
pub fn start_menu(look: Look, room: i32) -> (bevel_core::paint::Menu, bevel_core::paint::MenuStyle) {
    use bevel_core::config::StartOptions;
    use bevel_core::paint::MenuStyle;
    use bevel_core::{icons, seven_start, start, xp_start};
    match look.style {
        BarStyle::Classic => (
            start::menu(look.era, StartOptions::default(), USER, |e| icons::start_icon(look.era, e)),
            MenuStyle::Start,
        ),
        BarStyle::Xp => {
            let pic = |kind| Some(sp::xp_window(kind, 32));
            let pinned = vec![
                ("Internet".to_string(), pic(ClassicWindow::Folder)),
                ("E-mail".to_string(), pic(ClassicWindow::Notepad)),
            ];
            let often = vec![
                ("Notepad".to_string(), pic(ClassicWindow::Notepad)),
                ("My Documents".to_string(), pic(ClassicWindow::MyDocuments)),
                ("Windows Explorer".to_string(), pic(ClassicWindow::Folder)),
                ("My Computer".to_string(), pic(ClassicWindow::MyComputer)),
            ];
            (xp_start::menu_in(USER, &pinned, &often, room), MenuStyle::XpStart)
        }
        BarStyle::Vista | BarStyle::Seven => {
            let pic = |kind| Some(sp::seven_window(kind, 32));
            let programs = vec![
                ("Notepad".to_string(), pic(ClassicWindow::Notepad)),
                ("Windows Explorer".to_string(), pic(ClassicWindow::Folder)),
                ("My Computer".to_string(), pic(ClassicWindow::MyComputer)),
                ("My Documents".to_string(), pic(ClassicWindow::MyDocuments)),
            ];
            if look.style == BarStyle::Vista {
                (seven_start::vista_menu(USER, &programs, room, false), MenuStyle::SevenStart)
            } else {
                (seven_start::menu(USER, &programs, room, bevel_core::seven::Dpi::default()), MenuStyle::SevenStart)
            }
        }
        BarStyle::Win31 => unreachable!("Windows 3.1 has no taskbar; it is not in LOOKS"),
    }
}
