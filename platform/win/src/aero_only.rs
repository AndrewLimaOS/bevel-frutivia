//! What of the Windows 7 Aero series acts only under Aero (`App::aero_glass`: the 7 style, Aero on,
//! the bar at 100%). Under Windows 7 Basic, as in every other look, the bar does what it did before
//! the series came (the person's rule: Basic 7 as on main; the accepted exceptions, file search in
//! the Start menu's box, the account's own picture and the user tile's click, are not here). Each
//! decision is kept apart so that the tests can show it falls back to main's under Basic; every
//! caller passes `aero` as `App::aero_glass()` gives it, never `seven_aero` alone.

use bevel_core::paint::PointerPart;

/// One of Windows 7's bar tooltips that came with the series (main had none of them).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SevenTip {
    Start,
    Pinned(usize),
    ShowDesktop,
    TrayArrow,
}

/// The tooltip Windows 7's bar shows for the part under the pointer, if one of the series' own:
/// under Aero only (a running program's button shows its previews there, no tooltip). `None`: the
/// tooltips main had (notification icons, Quick Launch, the clock) decide.
pub fn tooltip(aero: bool, part: Option<PointerPart>) -> Option<SevenTip> {
    if !aero {
        return None;
    }
    match part? {
        PointerPart::Start => Some(SevenTip::Start),
        PointerPart::Pinned(k) => Some(SevenTip::Pinned(k)),
        PointerPart::ShowDesktop => Some(SevenTip::ShowDesktop),
        PointerPart::TrayArrow => Some(SevenTip::TrayArrow),
        _ => None,
    }
}

/// What a right-click on the bar opens (outside a notification icon, the Quick Launch band and a
/// running program's slot, which keep their own menus).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RightClick {
    /// Windows 7's Start orb's own menu.
    Orb,
    /// Windows 7's Show desktop's own menu.
    ShowDesktop,
    /// The bar's menu, with the clock's entries (`clock`); main's.
    BarMenu { clock: bool },
}

/// A right-click on the Start button (`on_start`), Show desktop, the clock or elsewhere on the
/// notification area (`on_well`): Windows 7's own menus and the clock's menu on the whole area under
/// Aero; under Basic main's bar menu, the clock's only on the clock.
pub fn right_click(aero: bool, on_start: bool, on_show_desktop: bool, on_clock: bool, on_well: bool) -> RightClick {
    match (aero, on_start, on_show_desktop) {
        (true, true, _) => RightClick::Orb,
        (true, false, true) => RightClick::ShowDesktop,
        _ => RightClick::BarMenu { clock: on_clock || (aero && on_well) },
    }
}

/// Windows 7's bar menu entries (Cascade windows, Show windows stacked, side by side, Show the
/// desktop, Task Manager...): under Aero; Basic has main's bar menu.
pub fn seven_bar_menu(aero: bool) -> bool {
    aero
}

/// What a click on Bevel95's network icon opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NetworkClick {
    /// Windows 7's network flyout.
    SevenFlyout,
    /// Windows 11's own list of Wi-Fi networks (main's).
    WindowsList,
}

/// A click on the network icon (`shift` held): Windows 7's flyout under Aero (Windows' own list with
/// Shift); main's Windows list under Basic.
pub fn network_click(aero: bool, shift: bool) -> NetworkClick {
    if aero && !shift { NetworkClick::SevenFlyout } else { NetworkClick::WindowsList }
}

/// Windows 7's own speaker and network right-click menus and its volume flyout: under Aero; Basic
/// keeps main's speaker menu, network menu and Bevel95's quicker volume control.
pub fn seven_speaker_and_network(aero: bool) -> bool {
    aero
}

/// Dragging the bar's slots into another order (kept in seven-order.txt), the order applied, and the
/// slots sliding when a pinned one goes: under Aero. Under Basic, as main: no dragging of Windows
/// 7's slots, the order as main made it.
pub fn slots_dragged(aero: bool) -> bool {
    aero
}

/// Notification icons dragged into another order or into and out of the box by Windows 7's own way
/// (`tray_drag`), the order kept, Bevel95's own icons and Windows' volume icon going into the box
/// only when dragged there: under Aero. Basic keeps main's way (an icon let go on the arrow goes into
/// the box, one let go out of the box onto the bar comes out; no order; Bevel95's icons always
/// shown).
pub fn icons_dragged(aero: bool) -> bool {
    aero
}

/// When another program hears of a left press on its notification icon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PressHeard {
    /// At the press (main's).
    AtPress,
    /// Only at the release: the press could have become a drag (`tray_drag`).
    AtRelease,
}

/// A press with the left button (`left`) on another program's notification icon: under Aero told at
/// the release (it may be dragged); under Basic, and for the other buttons, at the press, as main.
pub fn press_heard(aero: bool, left: bool) -> PressHeard {
    if aero && left { PressHeard::AtRelease } else { PressHeard::AtPress }
}

/// Programs' progress and Aero's flash drawn on their buttons, the stand-in tray pointing their
/// taskbar-list calls at the bar (`progress`): under Aero only.
pub fn progress_drawn(aero: bool) -> bool {
    aero
}

/// The box of hidden icons' cells lit under the pointer and pressed: under Aero (Basic's box as
/// main's, never lit).
pub fn box_cells_lit(aero: bool) -> bool {
    aero
}

#[cfg(test)]
mod tests {
    use super::*;

    const PARTS: [Option<PointerPart>; 7] = [
        None,
        Some(PointerPart::Start),
        Some(PointerPart::Pinned(0)),
        Some(PointerPart::ShowDesktop),
        Some(PointerPart::TrayArrow),
        Some(PointerPart::Task(0)),
        Some(PointerPart::Clock),
    ];

    /// Under Basic no tooltip of the series shows: main's tooltips decide. Under Aero the four, and
    /// none for a running program's button (its previews).
    #[test]
    fn basic_shows_mains_tooltips_only() {
        assert!(PARTS.iter().all(|&p| tooltip(false, p).is_none()));
        let aero: Vec<_> = PARTS.iter().map(|&p| tooltip(true, p)).collect();
        assert_eq!(aero, [None, Some(SevenTip::Start), Some(SevenTip::Pinned(0)), Some(SevenTip::ShowDesktop), Some(SevenTip::TrayArrow), None, None]);
    }

    /// Under Basic a right-click anywhere opens main's bar menu, the clock's entries only on the
    /// clock; under Aero the orb's and Show desktop's own menus, the clock's on the whole area.
    #[test]
    fn basic_right_click_is_mains_bar_menu() {
        for bits in 0..16u8 {
            let (start, desktop, clock, well) = (bits & 1 != 0, bits & 2 != 0, bits & 4 != 0, bits & 8 != 0);
            assert_eq!(right_click(false, start, desktop, clock, well), RightClick::BarMenu { clock });
        }
        assert_eq!(right_click(true, true, false, false, false), RightClick::Orb);
        assert_eq!(right_click(true, false, true, false, false), RightClick::ShowDesktop);
        assert_eq!(right_click(true, false, false, false, true), RightClick::BarMenu { clock: true });
        assert!(!seven_bar_menu(false) && seven_bar_menu(true));
    }

    /// Under Basic the network icon opens Windows' own list, Shift or not (main's); the speaker its
    /// quicker volume control and main's menu.
    #[test]
    fn basic_network_and_speaker_are_mains() {
        assert_eq!(network_click(false, false), NetworkClick::WindowsList);
        assert_eq!(network_click(false, true), NetworkClick::WindowsList);
        assert_eq!(network_click(true, false), NetworkClick::SevenFlyout);
        assert_eq!(network_click(true, true), NetworkClick::WindowsList);
        assert!(!seven_speaker_and_network(false) && seven_speaker_and_network(true));
    }

    /// One meaning of "Aero is on" everywhere: outside the bar's `App` (where `aero_glass` is made
    /// and the setting kept), no code decides by `seven_aero` alone; only Taskbar Properties' copy of
    /// the setting reads it.
    #[test]
    fn aero_is_decided_by_aero_glass_everywhere() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut found = Vec::new();
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|e| e != "rs") || path.ends_with("aero_only.rs") {
                continue;
            }
            let file = path.file_name().unwrap().to_string_lossy().into_owned();
            let text = std::fs::read_to_string(&path).unwrap();
            for line in text.lines().filter(|l| l.contains("app.seven_aero") && !l.trim_start().starts_with("//")) {
                found.push(format!("{file}: {}", line.trim()));
            }
        }
        let allowed = |l: &String| {
            (l.starts_with("bar.rs:") && (l.contains("fn aero_glass") || l.contains("self.seven_aero") || l.contains("app.seven_aero, app.seven_color, app.seven_transparency")))
                || l == "properties_window.rs: seven_aero: app.seven_aero,"
        };
        let other: Vec<&String> = found.iter().filter(|l| !allowed(l)).collect();
        assert!(other.is_empty(), "decided by seven_aero alone: {other:?}");
    }

    /// A switch to Windows' taskbar leaves nothing of Aero's over it: the peek's cover and the
    /// previews end before the bar hides, and the flyouts, the box and a Jump List close.
    #[test]
    fn the_switch_to_windows_taskbar_ends_the_peek_and_closes_aeros_windows() {
        let bar = include_str!("bar.rs");
        let switch = &bar[bar.find("fn show_windows_taskbar(").unwrap()..];
        let switch = &switch[..switch.find("\n}\n").unwrap()];
        let hide = switch.find("ShowWindow(bar, SW_HIDE)").unwrap();
        for call in ["crate::peek::end_now()", "crate::preview::close()", "crate::seven_network::close(false)", "volume_popup::close(false)", "crate::tray_box::close(false)", "crate::jump_list::close()"] {
            assert!(switch.find(call).is_some_and(|at| at < hide), "{call} before the bar hides");
        }
    }

    /// Under Basic no slot is dragged nor reordered, icons move only main's way, a press on another
    /// program's icon is heard at the press, no progress is drawn and the box's cells never light.
    #[test]
    fn basic_drags_presses_progress_and_box_are_mains() {
        assert!(!slots_dragged(false) && slots_dragged(true));
        assert!(!icons_dragged(false) && icons_dragged(true));
        assert_eq!(press_heard(false, true), PressHeard::AtPress);
        assert_eq!(press_heard(false, false), PressHeard::AtPress);
        assert_eq!(press_heard(true, true), PressHeard::AtRelease);
        assert_eq!(press_heard(true, false), PressHeard::AtPress);
        assert!(!progress_drawn(false) && progress_drawn(true));
        assert!(!box_cells_lit(false) && box_cells_lit(true));
    }
}
