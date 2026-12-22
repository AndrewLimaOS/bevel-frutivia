//! Windows Vista's and 7's Explorer chrome, recreated in our own
//! Explorer window (Athrio, 2026-12-22: Vista opened the 2000
//! Explorer and 7 opened Windows 11's; "Corrija o Vista e o 7 para
//! ficarem idênticos às ISOs extraídas... Faça como o explorer7 no
//! Windows 7 (e um pouco no Vista, só que com ícones e
//! comportamento do Vista) só que sem ter que mudar os arquivos do
//! sistema").
//!
//! explorer7 was studied read-only as a layout/behaviour reference:
//! it patches the real Windows 7 `explorer.exe` out of the user's
//! install.wim and hooks it into the modern shell -- binary
//! patching and injection, outside this project's rule. What is
//! recreated here is the window it produces, drawn by us: the
//! navigation bar (round Back, Forward, the breadcrumb address box
//! and the Search box), the command bar (Organize, Views and the
//! folder's own commands), the navigation pane (Vista: Favorite
//! Links and Folders; 7: Favorites, Libraries, Computer, Network),
//! the file list, and the details pane along the bottom. Icons come
//! from the user's extracted era pack when it is mounted
//! (`era_icons`); without a pack the places still read by name.
//! Geometry is the 96-DPI layout of the two Explorers as measured
//! from the reference media's resources where the media carries it
//! (caption buttons in `aero_frame`); the bar heights are the
//! Explorers' own at 96 DPI (navigation 52, command 30, details
//! 66, navigation pane 188 wide).

use crate::fb::{Framebuffer, Icon, Rect};
use crate::text::{segoe, segoe_bold};

/// Which later Explorer: Vista's or 7's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Later {
    Vista,
    Seven,
}

impl Later {
    pub fn pack_era(self) -> crate::era_assets::PackEra {
        match self {
            Later::Vista => crate::era_assets::PackEra::Vista,
            Later::Seven => crate::era_assets::PackEra::Seven,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Later::Vista => "Windows Vista",
            Later::Seven => "Windows 7",
        }
    }
}

pub const NAV_H: i32 = 52;
pub const COMMAND_H: i32 = 30;
/// Measured in the ISOs' shell32 UIFILEs (2026-12-22): the details
/// pane is 90rp in Vista and in 7's plain layouts, 53rp in 7's
/// library layouts (Documents and its kin, our default place); the
/// navigation pane is 170rp in both.
pub const DETAILS_H_VISTA: i32 = 90;
pub const DETAILS_H_SEVEN: i32 = 53;
pub const NAVPANE_W: i32 = 170;
/// The Search box's width at 96 DPI (both Explorers).
const SEARCH_W: i32 = 196;

/// Where the chrome's pieces go in a window of `size` whose frame is
/// `frame` thick and whose caption is `caption_h` high.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    pub back: Rect,
    pub forward: Rect,
    pub address: Rect,
    pub search: Rect,
    pub command: Rect,
    pub organize: Rect,
    pub views: Rect,
    pub navpane: Rect,
    pub details: Rect,
}

pub fn layout(later: Later, size: (i32, i32), frame: i32, caption_h: i32) -> Layout {
    let top = frame + caption_h + 1;
    let w = size.0;
    let back = Rect::new(frame + 6, top + 8, 34, 34);
    let forward = Rect::new(back.right() + 2, top + 13, 24, 24);
    let search = Rect::new((w - frame - 8 - SEARCH_W).max(forward.right() + 90), top + 13, SEARCH_W.min((w - frame - 8 - forward.right() - 90).max(60)), 24);
    let address = Rect::new(forward.right() + 8, top + 13, (search.x - 8 - (forward.right() + 8)).max(40), 24);
    let command = Rect::new(frame, top + NAV_H, w - 2 * frame, COMMAND_H);
    let organize = Rect::new(frame + 8, command.y + 3, 84, 24);
    let views = Rect::new(organize.right() + 4, command.y + 3, 74, 24);
    let panes_top = command.bottom();
    let details_h = match later { Later::Vista => DETAILS_H_VISTA, Later::Seven => DETAILS_H_SEVEN };
    let details = Rect::new(frame, size.1 - frame - details_h, w - 2 * frame, details_h);
    let navpane = Rect::new(frame, panes_top, NAVPANE_W.min((w - 2 * frame - 120).max(0)), (details.y - panes_top).max(0));
    Layout { back, forward, address, search, command, organize, views, navpane, details }
}

/// One navigation-pane row: a heading, or a place (its pack icon
/// name, when the pack carries one for it).
pub struct NavRow {
    pub label: &'static str,
    pub heading: bool,
    pub icon: Option<&'static str>,
}

const fn head(label: &'static str) -> NavRow {
    NavRow { label, heading: true, icon: None }
}
const fn place(label: &'static str, icon: &'static str) -> NavRow {
    NavRow { label, heading: false, icon: Some(icon) }
}

/// Vista's navigation pane: Favorite Links, then Folders.
pub const VISTA_NAV: &[NavRow] = &[
    head("Favorite Links"),
    place("Documents", "icons/folder"),
    place("Pictures", "icons/folder"),
    place("Music", "icons/folder"),
    place("Recently Changed", "icons/folder"),
    place("Searches", "icons/folder"),
    place("Public", "icons/folder"),
    head("Folders"),
    place("Desktop", "icons/folder"),
    place("Computer", "icons/my-computer"),
    place("Network", "icons/network"),
    place("Recycle Bin", "icons/recycle-bin-empty"),
];

/// 7's navigation pane: Favorites, Libraries, Computer, Network.
pub const SEVEN_NAV: &[NavRow] = &[
    head("Favorites"),
    place("Desktop", "icons/folder"),
    place("Downloads", "icons/folder"),
    place("Recent Places", "icons/folder"),
    head("Libraries"),
    place("Documents", "icons/folder"),
    place("Music", "icons/folder"),
    place("Pictures", "icons/folder"),
    place("Videos", "icons/folder"),
    place("Computer", "icons/my-computer"),
    place("Network", "icons/network"),
    place("Recycle Bin", "icons/recycle-bin-empty"),
];

pub fn nav_rows(later: Later) -> &'static [NavRow] {
    match later {
        Later::Vista => VISTA_NAV,
        Later::Seven => SEVEN_NAV,
    }
}

/// A navigation row's rectangle (22 high, headings 26 with air).
pub fn nav_row_rect(pane: Rect, index: usize, later: Later) -> Rect {
    let mut y = pane.y + 6;
    for (i, row) in nav_rows(later).iter().enumerate() {
        let h = if row.heading { 26 } else { 22 };
        if i == index {
            return Rect::new(pane.x + 4, y, (pane.w - 8).max(0), h);
        }
        y += h;
    }
    Rect::new(pane.x, y, 0, 0)
}

/// What the painter needs beyond the layout.
pub struct Look<'a> {
    pub place: &'a str,
    pub address: &'a str,
    pub address_focused: bool,
    pub search: &'a str,
    pub search_focused: bool,
    pub can_back: bool,
    pub can_forward: bool,
    pub items: usize,
    pub selected: Option<&'a str>,
    pub pressed_back: bool,
    pub pressed_forward: bool,
}

const INK: u32 = 0xFF1E_395B;
const BODY: u32 = 0xFFFF_FFFF;
const PANE_BG: u32 = 0xFFF0_F4FA;
const COMMAND_BG: u32 = 0xFFE8_EFF7;
const COMMAND_LINE: u32 = 0xFFB6_C7DB;
const DETAILS_BG: u32 = 0xFFF1_F5FB;
const BOX_LINE: u32 = 0xFF8E_A3BC;
const MUTED: u32 = 0xFF5A_6B80;
const HOT: u32 = 0xFFD9_E8FC;

fn circle(fb: &mut Framebuffer, r: Rect, fill: u32, ring: u32) {
    let (cx, cy) = (r.x + r.w / 2, r.y + r.h / 2);
    let rad = r.w / 2;
    for y in r.y..r.bottom() {
        for x in r.x..r.right() {
            let (dx, dy) = (x - cx, y - cy);
            let d2 = dx * dx + dy * dy;
            if d2 <= rad * rad {
                fb.set(x, y, if d2 > (rad - 2) * (rad - 2) { ring } else { fill });
            }
        }
    }
}

fn arrow(fb: &mut Framebuffer, cx: i32, cy: i32, back: bool, color: u32) {
    // A bold chevron: shaft and head, as the navigation buttons'.
    let dir = if back { -1 } else { 1 };
    for i in 0..9 {
        fb.fill(Rect::new(cx - dir * 6 + dir * i, cy - 1, 1, 3), color);
    }
    for i in 0..6 {
        fb.fill(Rect::new(cx + dir * (2 - i), cy - i, 2, 2), color);
        fb.fill(Rect::new(cx + dir * (2 - i), cy + i - 1, 2, 2), color);
    }
}

fn box_field(fb: &mut Framebuffer, r: Rect, focused: bool) {
    fb.fill(r, BODY);
    fb.frame(r, if focused { 0xFF3C_7FB1 } else { BOX_LINE }, if focused { 0xFF3C_7FB1 } else { BOX_LINE });
}

fn pack_icon(later: Later, name: &str, size: i32) -> Option<Icon> {
    crate::era_icons::desktop_pack_icon(later.pack_era(), name, size)
}

/// Paints the whole later chrome (everything but the file list and
/// the caption, which the window paints).
pub fn paint(fb: &mut Framebuffer, later: Later, l: &Layout, look: &Look) {
    let font = segoe(12, false);
    let bold = segoe_bold(12);
    // Navigation bar ground: the glass-tinted strip under the caption.
    let nav = Rect::new(l.back.x - 6, l.back.y - 8, fb.width, NAV_H);
    fb.fill(Rect::new(0, nav.y, fb.width, NAV_H), 0xFFDCE_9F5);
    // Back (the big round button) and Forward.
    let back_fill = if look.pressed_back { 0xFF2E_6DA4 } else if look.can_back { 0xFF3E_7CB1 } else { 0xFFB9_C9D9 };
    circle(fb, l.back, back_fill, 0xFFFE_FFFF);
    arrow(fb, l.back.x + l.back.w / 2, l.back.y + l.back.h / 2, true, BODY);
    let fwd_fill = if look.pressed_forward { 0xFF2E_6DA4 } else if look.can_forward { 0xFF3E_7CB1 } else { 0xFFB9_C9D9 };
    circle(fb, l.forward, fwd_fill, 0xFFFE_FFFF);
    arrow(fb, l.forward.x + l.forward.w / 2, l.forward.y + l.forward.h / 2, false, BODY);
    // Address box: the breadcrumb place, or the typed path while editing.
    box_field(fb, l.address, look.address_focused);
    if let Some(icon) = pack_icon(later, "icons/folder", 16) {
        fb.draw_icon(&icon, l.address.x + 4, l.address.y + 4);
    }
    let crumbs = if look.address_focused { look.address.to_string() } else { format!("{}  ›  {}", later.name(), look.place) };
    font.draw_label(fb, (l.address.x + 26, l.address.y + 5), &crumbs, l.address.w - 34, INK, false);
    // Search box.
    box_field(fb, l.search, look.search_focused);
    if look.search.is_empty() && !look.search_focused {
        font.draw_label(fb, (l.search.x + 6, l.search.y + 5), &format!("Search {}", look.place), l.search.w - 30, MUTED, true);
    } else {
        font.draw_label(fb, (l.search.x + 6, l.search.y + 5), look.search, l.search.w - 30, INK, false);
    }
    // The magnifier.
    let (mx, my) = (l.search.right() - 16, l.search.y + 6);
    circle(fb, Rect::new(mx, my, 10, 10), BODY, 0xFF3E_7CB1);
    fb.fill(Rect::new(mx + 8, my + 8, 5, 2), 0xFF3E_7CB1);
    // Command bar: Vista's fixed teal gradient with white letters
    // (measured in its shellstyle), 7's light theme ground.
    let command_ink = match later {
        Later::Vista => {
            for y in l.command.y..l.command.bottom() {
                let t = (y - l.command.y) as f32 / l.command.h.max(1) as f32;
                let mix = |a: u32, b: u32| (a as f32 + (b as f32 - a as f32) * t) as u32;
                let c = 0xFF00_0000 | (mix(4, 29) << 16) | (mix(80, 121) << 8) | mix(130, 134);
                fb.fill(Rect::new(l.command.x, y, l.command.w, 1), c);
            }
            BODY
        }
        Later::Seven => {
            fb.fill(l.command, COMMAND_BG);
            INK
        }
    };
    fb.fill(Rect::new(l.command.x, l.command.bottom() - 1, l.command.w, 1), COMMAND_LINE);
    for (r, label) in [(l.organize, "Organize"), (l.views, "Views")] {
        font.draw_label(fb, (r.x + 6, r.y + 5), label, r.w - 18, command_ink, false);
        // The little drop triangle, drawn (the stored Segoe has no ▾).
        let (tx, ty) = (r.right() - 14, r.y + 10);
        for i in 0..4 {
            fb.fill(Rect::new(tx + i, ty + i, 7 - 2 * i, 1), command_ink);
        }
    }
    let help_x = l.command.right() - 26;
    circle(fb, Rect::new(help_x, l.command.y + 5, 20, 20), 0xFF3E_7CB1, BODY);
    bold.draw_label(fb, (help_x + 7, l.command.y + 8), "?", 10, BODY, false);
    // Navigation pane.
    fb.fill(l.navpane, PANE_BG);
    fb.fill(Rect::new(l.navpane.right() - 1, l.navpane.y, 1, l.navpane.h), COMMAND_LINE);
    for (i, row) in nav_rows(later).iter().enumerate() {
        let r = nav_row_rect(l.navpane, i, later);
        if r.bottom() > l.navpane.bottom() {
            break;
        }
        if row.heading {
            bold.draw_label(fb, (r.x + 6, r.y + 6), row.label, r.w - 10, INK, false);
        } else {
            if row.label == look.place {
                fb.fill(r, HOT);
            }
            if let Some(name) = row.icon
                && let Some(icon) = pack_icon(later, name, 16)
            {
                fb.draw_icon(&icon, r.x + 14, r.y + 3);
            }
            font.draw_label(fb, (r.x + 36, r.y + 4), row.label, r.w - 40, INK, false);
        }
    }
    // Details pane.
    fb.fill(l.details, DETAILS_BG);
    fb.fill(Rect::new(l.details.x, l.details.y, l.details.w, 1), COMMAND_LINE);
    if let Some(icon) = pack_icon(later, "icons/folder", 32) {
        fb.draw_icon(&icon, l.details.x + 12, l.details.y + 16);
    }
    bold.draw_label(fb, (l.details.x + 56, l.details.y + 10), look.place, l.details.w - 70, INK, false);
    let line = match look.selected {
        Some(name) => format!("{name}  ·  {} item(s)", look.items),
        None => format!("{} item(s)", look.items),
    };
    font.draw_label(fb, (l.details.x + 56, l.details.y + 30), &line, l.details.w - 70, MUTED, false);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_fits_and_paints() {
        for later in [Later::Vista, Later::Seven] {
            let l = layout(later, (980, 640), 4, 19);
            assert!(l.back.right() < l.forward.x || l.back.right() <= l.forward.right());
            assert!(l.address.right() <= l.search.x);
            assert!(l.navpane.bottom() <= l.details.y);
            assert_eq!(l.details.bottom(), 640 - 4);
            let mut fb = Framebuffer::new(980, 640, 0xFFFF_FFFF);
            paint(
                &mut fb,
                later,
                &l,
                &Look {
                    place: "Documents",
                    address: "C:\\Users",
                    address_focused: false,
                    search: "",
                    search_focused: false,
                    can_back: true,
                    can_forward: false,
                    items: 12,
                    selected: None,
                    pressed_back: false,
                    pressed_forward: false,
                },
            );
            // The command bar and details pane painted their grounds.
            if later == Later::Seven {
                assert_eq!(fb.get(l.command.x + 2, l.command.y + 2), COMMAND_BG);
                assert_eq!(l.details.h, DETAILS_H_SEVEN);
            } else {
                assert_eq!(l.details.h, DETAILS_H_VISTA);
            }
            assert_eq!(l.navpane.w, NAVPANE_W);
            assert_eq!(fb.get(l.details.x + 2, l.details.y + 2), DETAILS_BG);
        }
    }
}
