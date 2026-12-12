//! What of the Windows 7 Aero series acts only under Aero (`App::aero_glass`: the 7 style, Aero on,
//! at every size since 2026-12-12). Under Windows 7 Basic, as in every other look, the bar does what it did before
//! the series came (the person's rule: Basic 7 as on main). The accepted exceptions under Basic are
//! file search in the Start menu's box, the account's own picture, the user tile's click (none of
//! them here) and the running button's title tooltip (`tooltip`, `SevenTip::Running`: Windows 7
//! without Aero showed it; the person, 2026-12-12). Each decision is kept apart so that the tests
//! can show it falls back to main's under Basic; every caller passes `aero` as `App::aero_glass()`
//! gives it, never `seven_aero` alone.

use bevel_core::paint::PointerPart;

/// One of Windows 7's bar tooltips that came with the series (main had none of them).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SevenTip {
    Start,
    Pinned(usize),
    ShowDesktop,
    TrayArrow,
    /// A running program's button (its group): the window's title as a text tooltip. Under Basic
    /// only (Windows 7 without Aero did so); under Aero its previews show instead.
    Running(usize),
}

/// The tooltip Windows 7's bar (the 7 style; callers ask only under it) shows for the part under the
/// pointer, if one of the series' own. Under Aero: Start, a pinned program, Show desktop and the
/// arrow (a running program's button shows its previews, no tooltip). Under Basic only a running
/// program's button, its title (the fourth accepted exception). `None`: the tooltips main had
/// (notification icons, Quick Launch, the clock) decide.
pub fn tooltip(aero: bool, part: Option<PointerPart>) -> Option<SevenTip> {
    match (aero, part?) {
        (false, PointerPart::Task(t)) => Some(SevenTip::Running(t)),
        (false, _) => None,
        (true, PointerPart::Start) => Some(SevenTip::Start),
        (true, PointerPart::Pinned(k)) => Some(SevenTip::Pinned(k)),
        (true, PointerPart::ShowDesktop) => Some(SevenTip::ShowDesktop),
        (true, PointerPart::TrayArrow) => Some(SevenTip::TrayArrow),
        (true, _) => None,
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

    /// Under Basic the one tooltip of the series is a running program's button's title (the fourth
    /// accepted exception, as Windows 7 without Aero showed it); main's tooltips decide the rest.
    /// Under Aero the four, and none for a running program's button (its previews).
    #[test]
    fn basic_shows_mains_tooltips_and_the_running_buttons_title() {
        let basic: Vec<_> = PARTS.iter().map(|&p| tooltip(false, p)).collect();
        assert_eq!(basic, [None, None, None, None, None, Some(SevenTip::Running(0)), None]);
        let aero: Vec<_> = PARTS.iter().map(|&p| tooltip(true, p)).collect();
        assert_eq!(aero, [None, Some(SevenTip::Start), Some(SevenTip::Pinned(0)), Some(SevenTip::ShowDesktop), Some(SevenTip::TrayArrow), None, None]);
    }

    /// The accepted exceptions under Basic, where Basic does what the series brought: file search in
    /// the Start menu's box, the account's own picture, the user tile's click (all three outside this
    /// module, Windows 7 did them with Aero and without) and the running button's title tooltip.
    /// Every other decision here is main's under Basic (the other tests). A fifth would be the
    /// person's decision and is added here first.
    #[test]
    fn the_accepted_exceptions_under_basic() {
        let module = include_str!("aero_only.rs");
        let head = &module[..module.find("use bevel_core").unwrap()].replace("\n//!", "");
        for accepted in ["file search in the Start menu's box", "the account's own picture", "the user tile's click", "the running button's title tooltip"] {
            assert!(head.contains(accepted), "the module's head names {accepted:?}");
        }
        // The only one decided in this module: a running button's tooltip under Basic.
        let under_basic: Vec<_> = PARTS.iter().filter_map(|&p| tooltip(false, p)).collect();
        assert_eq!(under_basic, [SevenTip::Running(0)]);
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

    /// Aero is on at every size (2026-12-12: an enlarged bar has the 100% glass enlarged): the one
    /// meaning hangs on the bar style and Aero ticked, never on the bar's scale.
    #[test]
    fn aero_glass_does_not_depend_on_the_bars_scale() {
        use bevel_core::theme::BarStyle;
        assert!(crate::bar::aero_glass_of(BarStyle::Seven, true));
        assert!(!crate::bar::aero_glass_of(BarStyle::Seven, false));
        for style in [BarStyle::Classic, BarStyle::Win31, BarStyle::Xp, BarStyle::Vista] {
            assert!(!crate::bar::aero_glass_of(style, true), "{style:?}");
        }
        let bar = include_str!("bar.rs");
        for head in ["pub fn aero_glass(&self)", "fn aero_glass_of("] {
            let body = &bar[bar.find(head).unwrap()..];
            let end = ["\n    }\n", "\n}\n"].iter().filter_map(|e| body.find(e)).min().unwrap();
            let body = &body[..end];
            assert!(!body.contains("scale"), "{head} reads a scale: {body}");
        }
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
