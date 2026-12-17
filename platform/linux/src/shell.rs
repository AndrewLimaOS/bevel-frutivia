//! Input routing shared by the X11 window and its tests: which part of the bar a
//! point is over (from the `BarLayout` `paint_bar` returns), how that part is
//! named for the core's pointer state, and how the Start menu's highlight moves
//! with the arrow keys. No X11 types here, so all of it is unit-tested headless.

use bevel_core::layout::BarLayout;
use bevel_core::paint::{Menu, MenuStyle, PointerPart};

/// A part of the bar under the pointer, in the bar's own 1x pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarHit {
    Start,
    /// A task button (an index into `Bar::tasks`).
    Task(usize),
    /// A pinned program that is not running (an index into `Bar::pinned`, 7 style).
    Pinned(usize),
    /// A notification icon (an index into `Bar::tray`).
    Tray(usize),
    /// The hidden-icons arrow (7 style).
    TrayArrow,
    Clock,
    ShowDesktop,
    /// The bar itself, none of its parts.
    Empty,
}

/// The part of the bar at 1x point (x, y), as laid out by `paint_bar`. The order
/// matters where rectangles overlap: a running pinned program's slot is both its
/// pinned rectangle and its task's, and it acts as the task.
pub fn hit_bar(layout: &BarLayout, x: i32, y: i32) -> BarHit {
    if layout.start.contains(x, y) {
        return BarHit::Start;
    }
    for (i, r) in layout.tasks.iter().enumerate() {
        if r.contains(x, y) {
            return BarHit::Task(layout.first_task + i);
        }
    }
    for (i, r) in layout.pinned.iter().enumerate() {
        if r.contains(x, y) {
            return BarHit::Pinned(i);
        }
    }
    if layout.tray_arrow.is_some_and(|r| r.contains(x, y)) {
        return BarHit::TrayArrow;
    }
    for (i, r) in layout.tray.iter().enumerate() {
        if r.contains(x, y) {
            return BarHit::Tray(i);
        }
    }
    if layout.clock.contains(x, y) {
        return BarHit::Clock;
    }
    if layout.show_desktop.is_some_and(|r| r.contains(x, y)) {
        return BarHit::ShowDesktop;
    }
    BarHit::Empty
}

/// The core's name for the part under the pointer (`Bar::pointer`, the XP and 7
/// styles' hover glow). The classic looks track no pointer, as the originals did
/// not light up under it; the caller only sets this for XP/Vista/7.
pub fn pointer_part(hit: BarHit) -> Option<PointerPart> {
    match hit {
        BarHit::Start => Some(PointerPart::Start),
        BarHit::Task(i) => Some(PointerPart::Task(i)),
        BarHit::Pinned(i) => Some(PointerPart::Pinned(i)),
        BarHit::Tray(i) => Some(PointerPart::TrayIcon(i)),
        BarHit::TrayArrow => Some(PointerPart::TrayArrow),
        BarHit::Clock => Some(PointerPart::Clock),
        BarHit::ShowDesktop => Some(PointerPart::ShowDesktop),
        BarHit::Empty => None,
    }
}

/// A menu label as a person reads it: access-key marks and shortcut text removed
/// ("Sh&ut Down..." -> "Shut Down...", "&Close\tAlt+F4" -> "Close").
pub fn clean_label(label: &str) -> String {
    let text = label.split('\t').next().unwrap_or(label);
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c == '&' {
            match chars.next() {
                Some('&') => out.push('&'),
                Some(next) => out.push(next),
                None => {}
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// The highlight after one arrow-key step (`dir` +1 down, -1 up): the next
/// selectable entry, wrapping at the ends and skipping separators and (in the
/// Start menus) grayed-out entries, as `Menu::selectable` decides.
pub fn step_hover(menu: &Menu, style: MenuStyle, current: Option<usize>, dir: i32) -> Option<usize> {
    let n = menu.entries.len();
    if n == 0 {
        return None;
    }
    let start = match current {
        Some(i) => i as i32,
        None if dir > 0 => -1,
        None => n as i32,
    };
    (1..=n as i32)
        .map(|step| (start + dir * step).rem_euclid(n as i32) as usize)
        .find(|&i| menu.selectable(i, style))
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevel_core::paint::{EntryKind, MenuEntry};

    fn menu() -> Menu {
        let mut disabled = MenuEntry::item("Grayed", None);
        disabled.disabled = true;
        Menu::new(vec![
            MenuEntry::submenu("&Programs", None),
            MenuEntry::separator(),
            MenuEntry::item("&Run...", None),
            disabled,
            MenuEntry::item("Sh&ut Down...", None),
        ])
    }

    #[test]
    fn labels_read_clean() {
        assert_eq!(clean_label("Sh&ut Down..."), "Shut Down...");
        assert_eq!(clean_label("&Close\tAlt+F4"), "Close");
        assert_eq!(clean_label("Fish && Chips"), "Fish & Chips");
        assert_eq!(clean_label("All Programs"), "All Programs");
    }

    #[test]
    fn arrows_skip_separators_and_grayed_and_wrap() {
        let menu = menu();
        let style = MenuStyle::Start;
        assert_eq!(step_hover(&menu, style, None, 1), Some(0));
        assert_eq!(step_hover(&menu, style, Some(0), 1), Some(2));
        assert_eq!(step_hover(&menu, style, Some(2), 1), Some(4));
        assert_eq!(step_hover(&menu, style, Some(4), 1), Some(0));
        assert_eq!(step_hover(&menu, style, None, -1), Some(4));
        assert_eq!(step_hover(&menu, style, Some(0), -1), Some(4));
        // A popup menu highlights its grayed entries, as Windows' own menus do.
        assert_eq!(step_hover(&menu, MenuStyle::Popup, Some(2), 1), Some(3));
        assert_eq!(menu.entries[1].kind, EntryKind::Separator);
    }

    #[cfg(feature = "generic")]
    #[test]
    fn bar_points_route_to_their_parts() {
        // The real layout of the demo 95 bar and the 7 bar, hit at each part's centre.
        crate::install_art().expect("art for the test");
        for look in [crate::LOOKS[0], crate::LOOKS[5]] {
            let bar = crate::demo::bar(look);
            let (_, layout) = crate::render_bar_state(look, 640, 1, &bar);
            let centre = |r: bevel_core::fb::Rect| (r.x + r.w / 2, r.y + r.h / 2);
            let (x, y) = centre(layout.start);
            assert_eq!(hit_bar(&layout, x, y), BarHit::Start, "{}", look.slug);
            let (x, y) = centre(layout.tasks[0]);
            assert_eq!(hit_bar(&layout, x, y), BarHit::Task(layout.first_task), "{}", look.slug);
            let (x, y) = centre(layout.tray[0]);
            assert_eq!(hit_bar(&layout, x, y), BarHit::Tray(0), "{}", look.slug);
            let (x, y) = centre(layout.clock);
            assert_eq!(hit_bar(&layout, x, y), BarHit::Clock, "{}", look.slug);
            assert_eq!(hit_bar(&layout, 320, -5), BarHit::Empty, "{}", look.slug);
        }
    }
}
