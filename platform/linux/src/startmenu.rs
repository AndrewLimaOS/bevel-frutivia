//! The Start menu of each look, fed with the system's real programs
//! (`apps::DesktopApp` from `.desktop` files) instead of demo data, and what
//! choosing each entry does. The menus are still the core's own constructors
//! (`start::menu`, `xp_start::menu_in`, `seven_start::vista_menu`,
//! `seven_start::menu`); this module only decides which real programs stand
//! where the demo ones stood, and maps every entry back to an action through
//! the core's own `item_at`/`entry_at` answers, so the mapping cannot drift
//! from the painting.
//!
//! Program pictures are each app's real icon (freedesktop icon-theme
//! lookup + PNG decoding, `crate::icons`), with the core's generic
//! folder/program picture standing in when the theme has no PNG for it
//! (SVG-only icons included; see README).

#[cfg(feature = "generic")]
use bevel_core::config::StartOptions;
#[cfg(feature = "generic")]
use bevel_core::fb::Icon;
#[cfg(feature = "generic")]
use bevel_core::icons;
#[cfg(feature = "generic")]
use bevel_core::paint::{Menu, MenuEntry, MenuStyle};
#[cfg(feature = "generic")]
use bevel_core::style_pictures as sp;
#[cfg(feature = "generic")]
use bevel_core::text::escape_access_keys;
#[cfg(feature = "generic")]
use bevel_core::theme::BarStyle;
#[cfg(feature = "generic")]
use bevel_core::window_icons::ClassicWindow;
#[cfg(feature = "generic")]
use bevel_core::{seven_start, start, xp_start};

#[cfg(feature = "generic")]
use crate::apps::DesktopApp;
#[cfg(feature = "generic")]
use crate::{demo, Look};

/// What choosing a menu entry does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MenuAction {
    /// Launch `apps[i]`.
    Launch(usize),
    /// Open the Programs / All Programs cascade with every real program.
    Programs,
    /// A fixed entry of the era (Documents, Control Panel, Shut Down, ...):
    /// its Linux meaning is `crate::actions` (real file manager, settings
    /// and power commands of the running desktop).
    Fixed(String),
    /// Hide/show the bar itself (the Frutivia menu's visible toggle; the
    /// global shortcut is Super+Alt+B on X11, the launcher elsewhere).
    ToggleBar,
    /// Open the ISO request at any time (Athrio, 2026-12-21; generic flavors).
    AddIsos,
    /// A separator or grayed row: nothing.
    None,
}

/// The bar's right-click menu (generic flavors): Add ISOs at any time, and
/// the bar's hide toggle.
#[cfg(feature = "generic")]
pub fn context_menu() -> (Menu, Vec<MenuAction>) {
    let menu = Menu::new(vec![
        MenuEntry::item(bevel_core::iso_request::ADD_ISOS_LABEL, None),
        MenuEntry::separator(),
        MenuEntry::item("Hide bar", None),
    ]);
    (menu, vec![MenuAction::AddIsos, MenuAction::None, MenuAction::ToggleBar])
}

/// How many XP pinned programs stand above the line (XP pinned Internet and
/// E-mail there; the first real programs take their place until pinning is a
/// setting of its own).
#[cfg(feature = "generic")]
const XP_PINNED: usize = 2;
/// The most entries one cascade shows before it ends in a grayed
/// "(+N more...)" row: the classic and XP cascades column-break, but a menu
/// wider than the screen helps nobody, and the 7 popup does not column-break
/// at all. Scrolling/search is the honest later answer (README).
#[cfg(feature = "generic")]
const CASCADE_MAX: usize = 60;

/// A real program's picture at `size`: its own icon from the theme when
/// there is one, else the core's generic one for the look. The classic
/// looks scale by nearest pixel, XP and later smoothly.
#[cfg(feature = "generic")]
fn program_icon(look: Look, app: &DesktopApp, size: i32) -> Option<Icon> {
    if let Some(icon) = crate::icons::program_icon(app.icon.as_deref(), size, look.style != BarStyle::Classic) {
        return Some(icon);
    }
    if look.frutivia {
        return Some(crate::frutivia::generic_icon(size));
    }
    Some(match look.style {
        BarStyle::Classic => {
            if size > 16 {
                icons::program_group(look.era)
            } else {
                icons::tree_group(look.era)
            }
        }
        BarStyle::Xp => sp::xp_window(ClassicWindow::Folder, size),
        BarStyle::Vista | BarStyle::Seven => sp::seven_window(ClassicWindow::Folder, size),
        BarStyle::Win31 => return None,
    })
}

#[cfg(feature = "generic")]
fn named(look: Look, apps: &[DesktopApp], size: i32) -> Vec<(String, Option<Icon>)> {
    apps.iter().map(|a| (escape_access_keys(&a.name), program_icon(look, a, size))).collect()
}

/// The root Start menu for `look` with the real programs in it, its style,
/// and one action per entry. `room` is the height above the bar in 1x
/// pixels, as the XP/Vista/7 constructors take it.
#[cfg(feature = "generic")]
pub fn root_menu(look: Look, apps: &[DesktopApp], room: i32) -> (Menu, MenuStyle, Vec<MenuAction>) {
    let user = demo::user_name();
    match look.style {
        BarStyle::Classic => {
            let opts = StartOptions::default();
            let pack_era = bevel_core::era_assets::PackEra::of(look.era, look.style);
            let menu = start::menu(look.era, opts, &user, |e| {
                let name = match e {
                    start::StartEntry::Settings => Some("icons/control-panel"),
                    start::StartEntry::Programs => Some("icons/folder"),
                    _ => None,
                };
                name.and_then(|n| crate::era_pack::picture(pack_era, n))
                    .or_else(|| icons::start_icon(look.era, e))
            });
            let actions = (0..menu.entries.len())
                .map(|i| match start::entry_at(look.era, opts, i) {
                    Some(start::StartEntry::Programs) => MenuAction::Programs,
                    Some(entry) => MenuAction::Fixed(crate::shell::clean_label(&start::label(entry, look.era, &user))),
                    None => MenuAction::None,
                })
                .collect();
            (menu, MenuStyle::Start, actions)
        }
        BarStyle::Xp => {
            let pinned = named(look, &apps[..apps.len().min(XP_PINNED)], 32);
            let often = named(look, &apps[apps.len().min(XP_PINNED)..], 32);
            let menu = xp_start::menu_in(&user, &pinned, &often, room);
            let actions = (0..menu.entries.len())
                .map(|i| match xp_start::item_at(&menu, i) {
                    Some(xp_start::Item::Pinned(k)) => MenuAction::Launch(k),
                    Some(xp_start::Item::Often(k)) => MenuAction::Launch(XP_PINNED.min(apps.len()) + k),
                    Some(xp_start::Item::AllPrograms) => MenuAction::Programs,
                    Some(_) => MenuAction::Fixed(crate::shell::clean_label(&menu.entries[i].label)),
                    None => MenuAction::None,
                })
                .collect();
            (menu, MenuStyle::XpStart, actions)
        }
        BarStyle::Vista | BarStyle::Seven => {
            let programs = named(look, apps, 32);
            let menu = if look.style == BarStyle::Vista {
                seven_start::vista_menu(&user, &programs, room, false)
            } else {
                seven_start::menu(&user, &programs, room, bevel_core::seven::Dpi::default())
            };
            let actions = (0..menu.entries.len())
                .map(|i| match seven_start::item_at(&menu, i) {
                    Some(seven_start::Item::Program(k)) => MenuAction::Launch(k),
                    Some(seven_start::Item::AllPrograms) => MenuAction::Programs,
                    Some(_) => MenuAction::Fixed(crate::shell::clean_label(&menu.entries[i].label)),
                    None => MenuAction::None,
                })
                .collect();
            (menu, MenuStyle::SevenStart, actions)
        }
        BarStyle::Win31 => unreachable!("Windows 3.1 has no taskbar; it is not in LOOKS"),
    }
}

/// The Programs / All Programs cascade: every real program, sorted as
/// `apps::load` sorted them, in the look's cascade style (classic `Cascade`,
/// XP's fold-out `XpCascade`, the 7 popup for Vista/7). Longer than
/// `CASCADE_MAX`, it ends in a grayed "(+N more...)" row rather than running
/// off the screen; with no programs at all, a grayed "(Empty)", as the
/// originals showed an empty folder.
#[cfg(feature = "generic")]
pub fn programs_menu(look: Look, apps: &[DesktopApp]) -> (Menu, MenuStyle, Vec<MenuAction>) {
    let style = match look.style {
        BarStyle::Classic => MenuStyle::Cascade,
        BarStyle::Xp => MenuStyle::XpCascade,
        BarStyle::Vista | BarStyle::Seven => MenuStyle::SevenPopup,
        BarStyle::Win31 => unreachable!("Windows 3.1 has no taskbar; it is not in LOOKS"),
    };
    let mut entries = Vec::new();
    let mut actions = Vec::new();
    for (i, app) in apps.iter().take(CASCADE_MAX).enumerate() {
        entries.push(MenuEntry::item(&escape_access_keys(&app.name), program_icon(look, app, 16)));
        actions.push(MenuAction::Launch(i));
    }
    if apps.len() > CASCADE_MAX {
        let mut more = MenuEntry::item(&format!("(+{} more...)", apps.len() - CASCADE_MAX), None);
        more.disabled = true;
        entries.push(more);
        actions.push(MenuAction::None);
    }
    if entries.is_empty() {
        let mut empty = MenuEntry::item("(Empty)", None);
        empty.disabled = true;
        entries.push(empty);
        actions.push(MenuAction::None);
    }
    let mut menu = Menu::new(entries);
    if look.style == BarStyle::Vista {
        menu.vista = true;
    }
    (menu, style, actions)
}
